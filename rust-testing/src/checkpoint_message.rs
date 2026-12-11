//! Original Unify `CUnsignedSyncCheckpoint`, `CSyncCheckpoint`, hardened +
//! synchronized checkpoint checks. Checkpoint keys are injected for tests;
//! no original checkpoint private/public key material is embedded.

use crate::hash::double_sha256;
use crate::proof_of_stake::N_STAKE_MIN_AGE_SECONDS;
use crate::serialize::{Hash32, Reader, SerializeError, Writer};
use crate::transaction::COINBASE_MATURITY;

pub const N_CHECKPOINT_SPAN: i32 = 10;
pub const CP_STRICT: u32 = 0;
pub const CP_ADVISORY: u32 = 1;
pub const CP_PERMISSIVE: u32 = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnsignedSyncCheckpoint {
    pub n_version: i32,
    pub hash_checkpoint: Hash32,
}
impl UnsignedSyncCheckpoint {
    pub fn new() -> Self {
        Self {
            n_version: 1,
            hash_checkpoint: Hash32::ZERO,
        }
    }
    pub fn serialize(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.i32(self.n_version);
        w.hash32(&self.hash_checkpoint);
        w.bytes
    }
    pub fn deserialize(data: &[u8]) -> Result<Self, SerializeError> {
        let mut r = Reader::new(data);
        let n_version = r.i32()?;
        let hash_checkpoint = r.hash32()?;
        r.finish()?;
        Ok(Self {
            n_version,
            hash_checkpoint,
        })
    }
}
impl Default for UnsignedSyncCheckpoint {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncCheckpoint {
    pub unsigned: UnsignedSyncCheckpoint,
    pub vch_msg: Vec<u8>,
    pub vch_sig: Vec<u8>,
}
impl SyncCheckpoint {
    pub fn new() -> Self {
        Self {
            unsigned: UnsignedSyncCheckpoint::new(),
            vch_msg: Vec::new(),
            vch_sig: Vec::new(),
        }
    }
    pub fn set_null() -> Self {
        Self::new()
    }
    pub fn is_null(&self) -> bool {
        self.unsigned.hash_checkpoint == Hash32::ZERO
    }
    pub fn serialize(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.bytes(&self.vch_msg);
        w.bytes(&self.vch_sig);
        w.bytes
    }
    pub fn deserialize(data: &[u8]) -> Result<Self, SerializeError> {
        let mut r = Reader::new(data);
        let vch_msg = r.bytes()?;
        let vch_sig = r.bytes()?;
        r.finish()?;
        Ok(Self {
            unsigned: UnsignedSyncCheckpoint::new(),
            vch_msg,
            vch_sig,
        })
    }

    pub fn hash(&self) -> Hash32 {
        Hash32(double_sha256(&self.serialize()))
    }
    pub fn check_signature_with_pubkey(&self, pubkey: &[u8]) -> bool {
        if !verify_ecdsa_raw_digest(&double_sha256(&self.vch_msg), &self.vch_sig, pubkey) {
            return false;
        }
        match UnsignedSyncCheckpoint::deserialize(&self.vch_msg) {
            Ok(unsigned) => {
                /* original verifies then replaces inner fields */
                let _ = unsigned;
                true
            }
            Err(_) => false,
        }
    }
    pub fn check_signature_and_extract(&self, pubkey: &[u8]) -> Option<UnsignedSyncCheckpoint> {
        if !verify_ecdsa_raw_digest(&double_sha256(&self.vch_msg), &self.vch_sig, pubkey) {
            return None;
        }
        UnsignedSyncCheckpoint::deserialize(&self.vch_msg).ok()
    }
}
impl Default for SyncCheckpoint {
    fn default() -> Self {
        Self::new()
    }
}

fn verify_ecdsa_raw_digest(digest: &[u8; 32], signature_der: &[u8], pubkey_bytes: &[u8]) -> bool {
    let secp = secp256k1::Secp256k1::verification_only();
    let public_key = match secp256k1::PublicKey::from_slice(pubkey_bytes) {
        Ok(k) => k,
        Err(_) => return false,
    };
    let message = secp256k1::Message::from_digest(*digest);
    let signature = match secp256k1::ecdsa::Signature::from_der_lax(signature_der) {
        Ok(s) => s,
        Err(_) => return false,
    };
    if secp.verify_ecdsa(&message, &signature, &public_key).is_ok() {
        return true;
    }
    let mut normalized = signature;
    normalized.normalize_s();
    secp.verify_ecdsa(&message, &normalized, &public_key)
        .is_ok()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckpointBlockIndex {
    pub hash: Hash32,
    pub prev: Option<usize>,
    pub n_height: i32,
    pub n_time: i64,
    pub on_main_chain: bool,
}
impl CheckpointBlockIndex {
    pub fn is_in_main_chain(&self) -> bool {
        self.on_main_chain
    }
}

pub fn check_sync(
    chain: &[CheckpointBlockIndex],
    hash_sync_checkpoint: &Hash32,
    pindex_prev: usize,
    hash_block: &Hash32,
) -> bool {
    check_sync_with_mode(
        chain,
        hash_sync_checkpoint,
        pindex_prev,
        hash_block,
        CP_STRICT,
    )
}
pub fn check_sync_with_mode(
    chain: &[CheckpointBlockIndex],
    hash_sync_checkpoint: &Hash32,
    pindex_prev: usize,
    hash_block: &Hash32,
    mode: u32,
) -> bool {
    if mode == CP_PERMISSIVE {
        return true;
    }
    check_sync_inner(chain, hash_sync_checkpoint, pindex_prev, hash_block)
}
fn check_sync_inner(
    chain: &[CheckpointBlockIndex],
    hash_sync_checkpoint: &Hash32,
    pindex_prev: usize,
    hash_block: &Hash32,
) -> bool {
    let n_height = chain[pindex_prev].n_height + 1;
    let pindex_sync_id = match chain.iter().position(|b| &b.hash == hash_sync_checkpoint) {
        Some(id) => id,
        None => return false,
    };
    let pindex_sync = &chain[pindex_sync_id];
    if n_height > pindex_sync.n_height {
        let mut current = Some(pindex_prev);
        while let Some(id) = current {
            let pindex = &chain[id];
            if pindex.n_height <= pindex_sync.n_height {
                break;
            }
            current = pindex.prev;
        }
        let id = match current {
            Some(id) => id,
            None => return false,
        };
        let pindex = &chain[id];
        if pindex.n_height < pindex_sync.n_height || pindex.hash != *hash_sync_checkpoint {
            return false;
        }
    }
    if n_height == pindex_sync.n_height && hash_block != hash_sync_checkpoint {
        return false;
    }
    if n_height < pindex_sync.n_height && !chain.iter().any(|b| &b.hash == hash_block) {
        return false;
    }
    true
}

pub fn validate_sync_checkpoint(
    chain: &[CheckpointBlockIndex],
    hash_sync_checkpoint: &Hash32,
    hash_checkpoint: &Hash32,
) -> bool {
    let pindex_sync_id = match chain.iter().position(|b| &b.hash == hash_sync_checkpoint) {
        Some(id) => id,
        None => return false,
    };
    let pindex_checkpoint_recv_id = match chain.iter().position(|b| &b.hash == hash_checkpoint) {
        Some(id) => id,
        None => return false,
    };
    let pindex_sync = &chain[pindex_sync_id];
    let pindex_checkpoint_recv = &chain[pindex_checkpoint_recv_id];
    if pindex_checkpoint_recv.n_height <= pindex_sync.n_height {
        let mut current = Some(pindex_sync_id);
        while let Some(id) = current {
            let pindex = &chain[id];
            if pindex.n_height <= pindex_checkpoint_recv.n_height {
                break;
            }
            current = pindex.prev;
        }
        let id = match current {
            Some(id) => id,
            None => return false,
        };
        if chain[id].hash != *hash_checkpoint {
            return false;
        }
        return false; // original: ignore older checkpoint
    }
    let mut current = Some(pindex_checkpoint_recv_id);
    while let Some(id) = current {
        let pindex = &chain[id];
        if pindex.n_height <= pindex_sync.n_height {
            break;
        }
        current = pindex.prev;
    }
    let id = match current {
        Some(id) => id,
        None => return false,
    };
    chain[id].hash == *hash_sync_checkpoint
}

/// Original `WantedByOrphan`. `map_orpan_blocks`: testing orphan map
/// `block hash -> hashPrevBlock`. Walk back to the first block in the orphan
/// chain; return its `hashPrevBlock`. Orphan missing from map returns zero
/// (original callers guarantee presence).
pub fn wanted_by_orphan(
    map_orphan_blocks: &std::collections::BTreeMap<Hash32, Hash32>,
    orphan_block: &Hash32,
) -> Hash32 {
    let mut current = orphan_block.clone();
    loop {
        let Some(prev) = map_orphan_blocks.get(&current) else {
            return if current == *orphan_block {
                Hash32::ZERO
            } else {
                current
            };
        };
        if !map_orphan_blocks.contains_key(prev) {
            return prev.clone();
        }
        current = prev.clone();
    }
}

/// Original `GetOrphanRoot`: work back to the first block in the orphan
/// chain (`map` = hash -> `hashPrevBlock`); return that block's hash.
pub fn get_orphan_root(
    map_orphan_blocks: &std::collections::BTreeMap<Hash32, Hash32>,
    orphan_block: &Hash32,
) -> Hash32 {
    let mut current = orphan_block.clone();
    while let Some(prev) = map_orphan_blocks.get(&current) {
        if !map_orphan_blocks.contains_key(prev) {
            break;
        }
        current = prev.clone();
    }
    current
}

/// Original `WantedByPendingSyncCheckpoint`. `hash_pending_checkpoint=None`
/// is original `hashPendingCheckpoint == 0`. `map_orphan_blocks` is the
/// testing orphan map (`hash -> hashPrevBlock`).
pub fn wanted_by_pending_sync_checkpoint(
    hash_pending_checkpoint: Option<&Hash32>,
    hash_block: &Hash32,
    map_orphan_blocks: &std::collections::BTreeMap<Hash32, Hash32>,
) -> bool {
    let Some(pending) = hash_pending_checkpoint else {
        return false;
    };
    if *pending == Hash32::ZERO {
        return false;
    }
    if hash_block == pending {
        return true;
    }
    if map_orphan_blocks.contains_key(pending)
        && *hash_block == wanted_by_orphan(map_orphan_blocks, pending)
    {
        return true;
    }
    false
}

/// Original `AskForPendingSyncCheckpoint` decision (no networking):
/// `pfrom` present, `hashPendingCheckpoint != 0`, pending not in
/// `mapBlockIndex`, pending not in `mapOrphanBlocks` -> `AskFor(MSG_BLOCK)`.
pub fn should_ask_for_pending_sync_checkpoint(
    pfrom_present: bool,
    hash_pending_checkpoint: Option<&Hash32>,
    chain: &[CheckpointBlockIndex],
    map_orphan_blocks: &std::collections::BTreeMap<Hash32, Hash32>,
) -> bool {
    if !pfrom_present {
        return false;
    }
    let Some(pending) = hash_pending_checkpoint else {
        return false;
    };
    if *pending == Hash32::ZERO {
        return false;
    }
    if chain.iter().any(|b| &b.hash == pending) {
        return false;
    }
    if map_orphan_blocks.contains_key(pending) {
        return false;
    }
    true
}

pub fn auto_select_sync_checkpoint(
    chain: &[CheckpointBlockIndex],
    pindex_best: usize,
    n_target_spacing: i64,
) -> Hash32 {
    let pindex_best_id = pindex_best;
    let best = &chain[pindex_best_id];
    let mut current = Some(pindex_best_id);
    let pindex_best_time = best.n_time;
    let pindex_best_height = best.n_height;
    while let Some(id) = current {
        let pindex = &chain[id];
        if pindex.prev.is_none() {
            return pindex.hash.clone();
        }
        if !(pindex.n_time + N_CHECKPOINT_SPAN as i64 * n_target_spacing > pindex_best_time
            || pindex.n_height + N_CHECKPOINT_SPAN > pindex_best_height)
        {
            return pindex.hash.clone();
        }
        current = pindex.prev;
    }
    chain[pindex_best_id].hash.clone()
}

pub fn is_mature_sync_checkpoint(
    chain: &[CheckpointBlockIndex],
    hash_sync_checkpoint: &Hash32,
    n_best_height: i32,
    adjusted_time: i64,
) -> bool {
    let pindex_sync = match chain.iter().find(|b| &b.hash == hash_sync_checkpoint) {
        Some(p) => p,
        None => return false,
    };
    n_best_height >= pindex_sync.n_height + COINBASE_MATURITY
        || pindex_sync.n_time + N_STAKE_MIN_AGE_SECONDS < adjusted_time
}

/// Original `SendSyncCheckpoint` signing half: build
/// `CUnsignedSyncCheckpoint` (`nVersion=1`, `hashCheckpoint`), serialize as
/// `vchMsg`, sign SHA256d(`vchMsg`) with the injected master private key.
/// Empty/invalid key -> `None` (original `error(...)` paths). Injected
/// generated keys only in tests; no original private key material.
pub fn sign_sync_checkpoint(
    hash_checkpoint: &Hash32,
    secret_key_bytes: &[u8],
) -> Option<SyncCheckpoint> {
    if secret_key_bytes.is_empty() {
        return None;
    }
    let secret = secp256k1::SecretKey::from_slice(secret_key_bytes).ok()?;
    let unsigned = UnsignedSyncCheckpoint {
        n_version: 1,
        hash_checkpoint: hash_checkpoint.clone(),
    };
    let vch_msg = unsigned.serialize();
    let secp = secp256k1::Secp256k1::new();
    let digest = double_sha256(&vch_msg);
    let message = secp256k1::Message::from_digest(digest);
    let vch_sig = secp.sign_ecdsa(&message, &secret).serialize_der().to_vec();
    Some(SyncCheckpoint {
        unsigned,
        vch_msg,
        vch_sig,
    })
}

/// Original `CSyncCheckpoint::strMasterPrivKey` holding (testing only;
/// injected keys, never original private key material).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheckpointPrivKeyState {
    pub str_master_priv_key: Vec<u8>,
}
impl CheckpointPrivKeyState {
    pub fn new() -> Self {
        Self::default()
    }
    /// Original `SetCheckpointPrivKey`: parse key, `IsValid`, test-sign the
    /// genesis checkpoint (`fTestNet ? hashGenesisBlockTestNet :
    /// hashGenesisBlock` — identical hash in original), and only then store.
    /// Returns false without storing on any failure. Genesis hash supplied by
    /// caller (mainnet/testnet genesis are the same hash in original).
    pub fn set_checkpoint_priv_key(&mut self, privkey_bytes: &[u8], genesis_hash: &Hash32) -> bool {
        let Ok(secret) = secp256k1::SecretKey::from_slice(privkey_bytes) else {
            return false;
        };
        // Test-sign genesis checkpoint exactly like original.
        if sign_sync_checkpoint(genesis_hash, &secret.secret_bytes()).is_none() {
            return false;
        }
        self.str_master_priv_key = privkey_bytes.to_vec();
        true
    }
    pub fn is_set(&self) -> bool {
        !self.str_master_priv_key.is_empty()
    }
}

/// Original `CSyncCheckpoint::RelayTo(CNode*)` decision (no networking):
/// returns true iff `pnode->hashCheckpointKnown != hashCheckpoint`, setting
/// it (original then `PushMessage("checkpoint", *this)`).
pub fn checkpoint_relay_to(
    peer_hash_checkpoint_known: &mut Option<Hash32>,
    hash_checkpoint: &Hash32,
) -> bool {
    if peer_hash_checkpoint_known.as_ref() != Some(hash_checkpoint) {
        *peer_hash_checkpoint_known = Some(hash_checkpoint.clone());
        return true;
    }
    false
}

/// Original `SendSyncCheckpoint` outcome (testing): sign, process, relay
/// decision. Relay happens only when processing returns the accepted path
/// (original `ProcessSyncCheckpoint` true after `WriteSyncCheckpoint`);
/// networking `RelayTo` per node is not performed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SendSyncCheckpointOutcome {
    pub checkpoint: SyncCheckpoint,
    pub process: ProcessCheckpointOutcome,
    pub relayed: bool,
}
pub fn send_sync_checkpoint(
    hash_checkpoint: &Hash32,
    secret_key_bytes: &[u8],
    pubkey_bytes: &[u8],
    chain: &[CheckpointBlockIndex],
    hash_sync_checkpoint: &Hash32,
) -> Option<SendSyncCheckpointOutcome> {
    let checkpoint = sign_sync_checkpoint(hash_checkpoint, secret_key_bytes)?;
    let process =
        process_sync_checkpoint_with_chain(&checkpoint, pubkey_bytes, chain, hash_sync_checkpoint);
    let relayed = matches!(process, ProcessCheckpointOutcome::Accepted { .. });
    Some(SendSyncCheckpointOutcome {
        checkpoint,
        process,
        relayed,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProcessCheckpointOutcome {
    Pending {
        hash_pending_checkpoint: Hash32,
        checkpoint_message_pending: SyncCheckpoint,
    },
    Accepted {
        needs_set_best_chain: bool,
        hash_checkpoint: Hash32,
    },
    Rejected,
}
pub fn process_sync_checkpoint_with_chain(
    checkpoint: &SyncCheckpoint,
    pubkey: &[u8],
    chain: &[CheckpointBlockIndex],
    hash_sync_checkpoint: &Hash32,
) -> ProcessCheckpointOutcome {
    let Some(unsigned) = checkpoint.check_signature_and_extract(pubkey) else {
        return ProcessCheckpointOutcome::Rejected;
    };
    let hash_checkpoint = unsigned.hash_checkpoint.clone();
    if !chain.iter().any(|b| b.hash == hash_checkpoint) {
        return ProcessCheckpointOutcome::Pending {
            hash_pending_checkpoint: hash_checkpoint.clone(),
            checkpoint_message_pending: checkpoint.clone(),
        };
    }
    if !validate_sync_checkpoint(chain, hash_sync_checkpoint, &hash_checkpoint) {
        return ProcessCheckpointOutcome::Rejected;
    }
    let needs_set_best_chain = match chain.iter().find(|b| b.hash == hash_checkpoint) {
        Some(p) => !p.is_in_main_chain(),
        None => false,
    };
    ProcessCheckpointOutcome::Accepted {
        needs_set_best_chain,
        hash_checkpoint,
    }
}
