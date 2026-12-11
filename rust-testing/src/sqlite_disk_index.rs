//! `CDiskBlockIndex` reading + writing + `CBlockIndex` reconstruction testing.
//! SQLite testing only; NOT original LevelDB `blocks/index`, `CBigNum` in-memory
//! chain state already in `CBlockIndex`, `mempool`, checkpoint `SetBestChain`,
//! `nChainWork` original replay, or chain recovery.

use std::collections::{BTreeMap, BTreeSet};

use num_bigint::{BigInt, Sign};
use num_traits::{One, Signed, Zero};
use rusqlite::{params, Connection, OptionalExtension};

use crate::block::{Block, BlockHeader};
use crate::checkpoint::genesis_hash;
use crate::disk_index::{
    deserialize_disk_block_index, disk_block_index_get_hash, serialize_disk_block_index,
    DiskBlockIndex, BLOCK_FAILED_CHILD, BLOCK_FAILED_MASK, BLOCK_FAILED_VALID, BLOCK_HAVE_DATA,
    BLOCK_HAVE_UNDO, BLOCK_VALID_MASK, BLOCK_VALID_TRANSACTIONS,
};
use crate::disk_io::{BlockFileInfo, DiskBlockPos};
use crate::proof_of_work::set_compact;
use crate::serialize::{Hash32, SerializeError};
use crate::stake_modifier::{
    compute_next_stake_modifier, get_stake_modifier_checksum, StakeBlockIndex,
    BLOCK_PROOF_OF_STAKE, BLOCK_STAKE_ENTROPY, BLOCK_STAKE_MODIFIER,
};
use crate::transaction::OutPoint;

#[derive(Debug)]
pub enum DiskIndexError {
    Db(rusqlite::Error),
    Serialize(SerializeError),
    Reconstruction(String),
}
impl From<rusqlite::Error> for DiskIndexError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Db(e)
    }
}
impl From<SerializeError> for DiskIndexError {
    fn from(e: SerializeError) -> Self {
        Self::Serialize(e)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReconstructedBlockIndex {
    // original `CBlockIndex`, including memory-only fields after `LoadBlockIndexDB`.
    pub phash_block: Hash32,
    pub hash_prev: Option<Hash32>,
    pub pnext: Option<Hash32>,
    pub pprev: Option<Hash32>,
    pub n_height: i32,
    pub n_mint: i64,
    pub n_money_supply: i64,
    pub n_flags: u32,
    pub n_stake_modifier: u64,
    pub n_stake_modifier_checksum: u32,
    pub hash_proof: Hash32,
    pub prevout_stake: OutPoint,
    pub n_stake_time: u32,
    pub n_file: i32,
    pub n_data_pos: u32,
    pub n_undo_pos: u32,
    pub n_chain_work: Hash32,
    pub n_chain_tx: u32,
    pub n_status: u32,
    pub n_tx: u32,
    pub n_version: i32,
    pub hash_merkle_root: Hash32,
    pub n_time: u32,
    pub n_bits: u32,
    pub n_nonce: u32,
    pub hash_block: Hash32,
}
impl ReconstructedBlockIndex {
    /// Original `CBlockIndex::GetBlockHash`. Returns `*phashBlock`; testing
    /// constructors leave `hash_block=ZERO` until original callers assign the
    /// key, matching original `phashBlock=NULL` responsibility.
    pub fn get_block_hash(&self) -> Hash32 {
        self.hash_block.clone()
    }

    /// Original `CBlockIndex::CheckIndex`. Original returns `true`; original
    /// Scrypt proof-of-work verification in `CheckIndex` is commented out.
    pub fn check_index(&self) -> bool {
        true
    }

    pub fn placeholder(hash: Hash32) -> Self {
        Self {
            phash_block: hash.clone(),
            hash_block: hash.clone(),
            hash_prev: None,
            pnext: None,
            pprev: None,
            n_height: 0,
            n_mint: 0,
            n_money_supply: 0,
            n_flags: 0,
            n_stake_modifier: 0,
            n_stake_modifier_checksum: 0,
            hash_proof: Hash32::ZERO,
            prevout_stake: OutPoint::null(),
            n_stake_time: 0,
            n_file: 0,
            n_data_pos: 0,
            n_undo_pos: 0,
            n_chain_work: Hash32::ZERO,
            n_chain_tx: 0,
            n_status: 0,
            n_tx: 0,
            n_version: 0,
            hash_merkle_root: Hash32::ZERO,
            n_time: 0,
            n_bits: 0,
            n_nonce: 0,
        }
    }

    /// Original `CBlockIndex::CBlockIndex(CBlock& block)`. Header fields are
    /// copied; all other original constructor fields remain zero/null. For a
    /// proof-of-stake block, original `prevoutStake` + `nStakeTime` come from
    /// `vtx[1].vin[0].prevout` + `vtx[1].nTime`, and `BLOCK_PROOF_OF_STAKE` is
    /// set. `phashBlock` / `pprev` / `pnext` are not assigned by this original
    /// constructor; `hash_block` is `ZERO` here because original would use a
    /// null `phashBlock`, while `InsertBlockIndex` / `AddToBlockIndex` supplies
    /// the key before `GetBlockHash()` is called. `CBlock::hashPrevBlock` is not
    /// copied; original uses `pprev`, not the incoming block header.
    pub fn from_block(block: &Block) -> Self {
        let mut p = Self::placeholder(Hash32::ZERO);
        p.n_version = block.header.version;
        p.hash_merkle_root = block.header.merkle_root.clone();
        p.n_time = block.header.time;
        p.n_bits = block.header.bits;
        p.n_nonce = block.header.nonce;

        if block.is_proof_of_stake() {
            p.set_proof_of_stake();
            p.prevout_stake = block.transactions[1].vin[0].prevout.clone();
            p.n_stake_time = block.transactions[1].time;
        } else {
            p.prevout_stake = OutPoint::null();
            p.n_stake_time = 0;
        }
        p
    }

    /// Original `CBlockIndex::GetBlockHeader`. `hashPrevBlock` comes from
    /// `pprev->GetBlockHash()` when `pprev` is set, otherwise zero.
    pub fn get_block_header(&self) -> BlockHeader {
        BlockHeader {
            version: self.n_version,
            prev_block: self.pprev.clone().unwrap_or(Hash32::ZERO),
            merkle_root: self.hash_merkle_root.clone(),
            time: self.n_time,
            bits: self.n_bits,
            nonce: self.n_nonce,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BlockIndexReconstruction {
    pub map_block_index: BTreeMap<Hash32, ReconstructedBlockIndex>,
    pub set_block_index_valid: BTreeSet<Hash32>,
    pub set_stake_seen: BTreeSet<(OutPoint, u32)>,
    pub pindex_genesis_block: Option<Hash32>,
    pub pindex_best: Option<Hash32>,
    pub hash_best_chain: Option<Hash32>,
    pub n_best_height: i32,
    pub n_best_chain_work: Hash32,
    pub pindex_slow: Option<Hash32>,
}

/// Original `CDiskBlockIndex::CDiskBlockIndex(CBlockIndex* pindex)`, restricted
/// to testing `DiskBlockIndex`, which models original `CDiskBlockIndex`
/// disk-serialized fields. Copy `CBlockIndex` + `hashPrev`; `hashPrev =
/// pprev ? pprev->GetBlockHash() : 0`. Original construction also copies
/// memory-only inherited fields, but this `DiskBlockIndex` output has no slots
/// for `nChainWork`, `nChainTx`, `nStakeModifierChecksum`, `pnext`, or
/// `phashBlock`; those are not claimed. `nHeight` is preserved.
pub fn disk_block_index_from_block_index(pindex: &ReconstructedBlockIndex) -> DiskBlockIndex {
    let hash_prev = pindex.pprev.clone().unwrap_or(Hash32::ZERO);
    DiskBlockIndex {
        n_height: pindex.n_height,
        n_status: pindex.n_status,
        n_tx: pindex.n_tx,
        n_file: pindex.n_file,
        n_data_pos: pindex.n_data_pos,
        n_undo_pos: pindex.n_undo_pos,
        hash_prev: hash_prev.clone(),
        n_mint: pindex.n_mint,
        n_money_supply: pindex.n_money_supply,
        n_flags: pindex.n_flags,
        n_stake_modifier: pindex.n_stake_modifier,
        hash_proof: pindex.hash_proof.clone(),
        prevout_stake: pindex.prevout_stake.clone(),
        n_stake_time: pindex.n_stake_time,
        header: BlockHeader {
            version: pindex.n_version,
            prev_block: hash_prev,
            merkle_root: pindex.hash_merkle_root.clone(),
            time: pindex.n_time,
            bits: pindex.n_bits,
            nonce: pindex.n_nonce,
        },
    }
}

/// Original `CBlock::AddToBlockIndex`, testing in-memory checkpoint. `CBlock`;
/// `CDiskBlockPos pos` (`nFile`,`nPos`); `hashProof`. Construct original
/// `CBlockIndex(CBlock&)`, set `phashBlock`, `pprev`, `nHeight`, `nTx`,
/// `nChainWork`, `nChainTx`, `nMint`, `nMoneySupply`, `nFlags`, `nVersion`,
/// `nStakeModifier`, `nStakeModifierChecksum`, `hashProof`, `prevoutStake`,
/// `nStakeTime`, `nStatus`, `nFile`, `nDataPos`, `nUndoPos`. Original `nVersion`,
/// `nBits`, `nTime`, `nNonce`, `hashMerkleRoot`, `hashPrevBlock`, `vtx`;
/// `IsProofOfStake`, `GetStakeEntropyBit`, `GetBlockWork`, `getuint256`,
/// `ComputeNextStakeModifier`, `SetStakeModifier`, `GetStakeModifierChecksum`,
/// `CheckStakeModifierCheckpoints`, `setBlockIndexValid`, `setStakeSeen`. `nUndoPos=0`;
/// `nStatus=BLOCK_VALID_TRANSACTIONS|BLOCK_HAVE_DATA`. `nTx=vtx.size()`. `nPos`
/// maps to `nDataPos`. Original `hash==hashGenesisBlock`, `hashPrevBlock`,
/// `mapBlockIndex`, `pindexPrev`, `pindexNew->phashBlock`. Duplicate rejected.
///
/// **Not implemented:** original `CBlockTreeDB::WriteBlockIndex`, `ConnectBestBlock`,
/// `Flush`, `UpdatedTransaction`, `hashPrevBestCoinBase`, relay, `CValidationState`,
/// `state.DoS`, `state.Invalid`, `state.Abort`, disk, original `FindBlockPos`,
/// original chain replay. Original `CDiskBlockIndex(CBlockIndex*)` serialization
/// conversion remains `disk_block_index_from_block_index` +
/// `full_disk_block_index_from_block_index`.
pub fn add_to_block_index(
    map_block_index: &mut BTreeMap<Hash32, ReconstructedBlockIndex>,
    set_block_index_valid: &mut BTreeSet<Hash32>,
    set_stake_seen: &mut BTreeSet<(OutPoint, u32)>,
    block: &Block,
    pos: DiskBlockPos,
    hash_proof: Hash32,
) -> Result<Hash32, DiskIndexError> {
    let hash = block.hash();
    if map_block_index.contains_key(&hash) {
        return Err(DiskIndexError::Reconstruction(
            "block already exists".into(),
        ));
    }

    let pindex_prev_key = if map_block_index.contains_key(&block.header.prev_block) {
        Some(block.header.prev_block.clone())
    } else {
        None
    };

    let mut pindex_new = ReconstructedBlockIndex::from_block(block);
    pindex_new.phash_block = hash.clone();
    pindex_new.hash_block = hash.clone();
    pindex_new.pprev = pindex_prev_key.clone();
    pindex_new.pnext = None;
    pindex_new.hash_prev = pindex_prev_key.clone();

    let pindex_prev = pindex_prev_key
        .as_ref()
        .and_then(|key| map_block_index.get(key));
    pindex_new.n_height = pindex_prev.map(|p| p.n_height + 1).unwrap_or(0);
    pindex_new.n_tx = block.transactions.len() as u32;

    let prev_chain_work = pindex_prev
        .map(|p| p.n_chain_work.clone())
        .unwrap_or(Hash32::ZERO);
    let n_chain_work = hash_to_bigint(&prev_chain_work) + get_block_work(block.header.bits);
    pindex_new.n_chain_work = bigint_to_hash(&n_chain_work);

    if !pindex_new.set_stake_entropy_bit(block.stake_entropy_bit()) {
        return Err(DiskIndexError::Reconstruction(
            "SetStakeEntropyBit failed".into(),
        ));
    }
    pindex_new.hash_proof = hash_proof.clone();

    // Original `ComputeNextStakeModifier(pindexPrev,nStakeModifier,
    // fGeneratedStakeModifier)`. Convert original `CBlockIndex` chain to testing
    // `StakeBlockIndex`; `pindexPrev=NULL` means original `nStakeModifier=0`,
    // `fGeneratedStakeModifier=true`.
    let mut stake_modifier = 0u64;
    let mut generated_stake_modifier = true;
    if let Some(prev_key) = pindex_prev_key.clone() {
        let (chain, prev_index) = reconstructed_stake_chain(map_block_index, &prev_key);
        let result = compute_next_stake_modifier(&chain, prev_index).map_err(|e| {
            DiskIndexError::Reconstruction(format!("ComputeNextStakeModifier failed: {e:?}"))
        })?;
        stake_modifier = result.stake_modifier;
        generated_stake_modifier = result.generated_stake_modifier;
    }
    pindex_new.set_stake_modifier(stake_modifier, generated_stake_modifier);

    let prev_checksum = pindex_prev.map(|p| p.n_stake_modifier_checksum);
    pindex_new.n_stake_modifier_checksum = get_stake_modifier_checksum(
        prev_checksum,
        pindex_new.n_flags,
        pindex_new.is_proof_of_stake(),
        &pindex_new.hash_proof,
        pindex_new.n_stake_modifier,
    );
    if !crate::checkpoint::check_stake_modifier_checkpoint(
        pindex_new.n_height,
        pindex_new.n_stake_modifier_checksum as u64,
    ) {
        return Err(DiskIndexError::Reconstruction(
            "rejected by stake modifier checkpoint".into(),
        ));
    }

    pindex_new.n_chain_tx = pindex_prev.map(|p| p.n_chain_tx).unwrap_or(0) + pindex_new.n_tx;
    pindex_new.n_file = pos.n_file;
    pindex_new.n_data_pos = pos.n_pos;
    pindex_new.n_undo_pos = 0;
    pindex_new.n_status = BLOCK_VALID_TRANSACTIONS | BLOCK_HAVE_DATA;

    let is_proof_of_stake = pindex_new.is_proof_of_stake();
    let prevout_stake = pindex_new.prevout_stake.clone();
    let n_stake_time = pindex_new.n_stake_time;

    map_block_index.insert(hash.clone(), pindex_new);
    set_block_index_valid.insert(hash.clone());
    if is_proof_of_stake {
        set_stake_seen.insert((prevout_stake, n_stake_time));
    }
    Ok(hash)
}

/// Original `CBlock::AddToBlockIndex`, in-memory + original
/// `CBlockTreeDB::WriteBlockIndex(CDiskBlockIndex(pindexNew))` + `Flush`, without
/// `ConnectBestBlock`, relay, `UpdatedTransaction`, `hashPrevBestCoinBase`, or
/// other original `AddToBlockIndex` side effects. `CBlockTreeDB`, `CDiskBlockIndex`,
/// key `'b'+GetBlockHash`; testing SQLite key `hash`; serialization.
/// `FindBlockPos`, `CBlock::WriteToDisk` supply `pos` separately.
#[allow(clippy::too_many_arguments)]
pub fn add_to_block_index_with_disk_store(
    map_block_index: &mut BTreeMap<Hash32, ReconstructedBlockIndex>,
    set_block_index_valid: &mut BTreeSet<Hash32>,
    set_stake_seen: &mut BTreeSet<(OutPoint, u32)>,
    store: &mut SqliteDiskBlockIndexStore,
    block: &Block,
    pos: DiskBlockPos,
    hash_proof: Hash32,
) -> Result<Hash32, DiskIndexError> {
    let key = add_to_block_index(
        map_block_index,
        set_block_index_valid,
        set_stake_seen,
        block,
        pos,
        hash_proof,
    )?;
    let pindex_new = map_block_index
        .get(&key)
        .expect("add_to_block_index inserted key");
    store.write_block_index_from_block_index(pindex_new)?;
    store.flush()?; // original `pblocktree->Flush`; `ConnectBestBlock` separate
    Ok(key)
}

fn reconstructed_stake_chain(
    map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
    pindex_prev_key: &Hash32,
) -> (Vec<StakeBlockIndex>, Option<usize>) {
    let mut keys = Vec::new();
    let mut current = Some(pindex_prev_key.clone());
    while let Some(key) = current {
        let Some(block) = map_block_index.get(&key) else {
            break;
        };
        keys.push(key.clone());
        current = block.pprev.clone();
    }
    keys.reverse();

    let mut key_to_index = BTreeMap::new();
    for (i, key) in keys.iter().enumerate() {
        key_to_index.insert(key.clone(), i);
    }
    let mut chain = Vec::with_capacity(keys.len());
    for key in keys {
        let p = &map_block_index[&key];
        let prev = p.pprev.as_ref().and_then(|k| key_to_index.get(k).copied());
        chain.push(StakeBlockIndex {
            hash: key,
            prev,
            height: p.n_height,
            time: p.n_time as i64,
            hash_proof: p.hash_proof.clone(),
            flags: p.n_flags,
            stake_modifier: p.n_stake_modifier,
            stake_entropy_bit: p.get_stake_entropy_bit(),
        });
    }
    let prev_index = if chain.is_empty() {
        None
    } else {
        Some(chain.len() - 1)
    };
    (chain, prev_index)
}

/// Original `CDiskBlockIndex::CDiskBlockIndex(CBlockIndex* pindex)`, complete
/// inherited testing conversion. `CDiskBlockIndex` adds `hashPrev`; original
/// construction copies every `CBlockIndex` field then sets `hashPrev = pprev ?
/// pprev->GetBlockHash() : 0`. This testing `ReconstructedBlockIndex` output has
/// `hash_prev=Some(prev_hash)` when `pprev` is set, `hash_prev=None` (original
/// `hashPrev=0`) when `pprev` is null; `hashPrev=0` on original disk reading
/// reconstructs `pprev=NULL`. Incoming `hash_prev` is replaced by `pprev`.
pub fn full_disk_block_index_from_block_index(
    pindex: &ReconstructedBlockIndex,
) -> ReconstructedBlockIndex {
    let mut out = pindex.clone();
    out.hash_prev = pindex.pprev.clone();
    out
}

pub fn get_block_work(n_bits: u32) -> BigInt {
    let bn_target = set_compact(n_bits);
    if bn_target <= BigInt::zero() {
        BigInt::zero()
    } else {
        let one = BigInt::one();
        (one.clone() << 256) / (bn_target + one)
    }
}
pub fn get_block_work_hash(n_bits: u32) -> Hash32 {
    bigint_to_hash_mod_256(&get_block_work(n_bits))
}
fn bigint_to_hash_mod_256(value: &BigInt) -> Hash32 {
    let modulus: BigInt = BigInt::one() << 256;
    let mut positive = if value.sign() == Sign::Minus {
        value + modulus.clone()
    } else {
        value.clone()
    };
    if value.sign() != Sign::Minus {
        positive %= modulus;
    }
    let (_, mut bytes) = positive.abs().to_bytes_le();
    bytes.resize(32, 0);
    bytes.truncate(32);
    let mut out = [0; 32];
    out.copy_from_slice(&bytes);
    Hash32::from_wire_bytes(out)
}

/// Original `uint256` numeric value used for `nBestInvalidWork`. `nChainWork`
/// and `nBestChainWork` are raw 32-byte little-endian numeric `uint256`.
fn hash_to_bigint(value: &Hash32) -> BigInt {
    BigInt::from_bytes_le(Sign::Plus, &value.0)
}
fn bigint_to_hash(value: &BigInt) -> Hash32 {
    let modulus: BigInt = BigInt::one() << 256;
    let mut positive = value.clone();
    if positive.sign() == Sign::Minus {
        positive += modulus.clone();
    } else {
        positive %= modulus;
    }
    let (_, mut bytes) = positive.abs().to_bytes_le();
    bytes.resize(32, 0);
    bytes.truncate(32);
    let mut out = [0; 32];
    out.copy_from_slice(&bytes);
    Hash32::from_wire_bytes(out)
}

/// Original `CBigNum::getvch()` for nonnegative `CBigNum`. Original OpenSSL
/// `BN_bn2mpi`, strip 4-byte length, reverse big-endian magnitude to
/// little-endian, retain trailing zero when original leading zero was inserted
/// to suppress negative-sign interpretation. Zero returns empty.
pub fn cbignum_getvch_positive(value: &BigInt) -> Vec<u8> {
    if value.is_zero() {
        return Vec::new();
    }
    let (_, mut bytes) = value.abs().to_bytes_be();
    if bytes[0] & 0x80 != 0 {
        bytes.insert(0, 0);
    }
    bytes.reverse();
    bytes
}
/// Original `CBigNum::Serialize`, which calls `Serialize(getvch())`, for
/// nonnegative `CBigNum`; original `CompactSize`, vector bytes.
pub fn cbignum_serialize_positive(value: &BigInt) -> Vec<u8> {
    let bytes = cbignum_getvch_positive(value);
    let mut w = crate::serialize::Writer::new();
    w.bytes(&bytes);
    w.bytes
}
/// Original `CBigNum::setvch` + `Unserialize`, nonnegative `CBigNum`.
pub fn cbignum_setvch_positive(vch: &[u8]) -> BigInt {
    let mut reversed = vch.to_vec();
    reversed.reverse();
    BigInt::from_bytes_be(Sign::Plus, &reversed)
}
pub fn cbignum_deserialize_positive(data: &[u8]) -> Result<BigInt, DiskIndexError> {
    let mut r = crate::serialize::Reader::new(data);
    let bytes = r.bytes()?;
    r.finish()?;
    Ok(cbignum_setvch_positive(&bytes))
}

/// Original `nBestInvalidWork > nBestChainWork + (pindexBest->GetBlockWork() * 6).getuint256()`
/// warning. `pindex_best=false` returns false. `pindex_best_n_bits` is original
/// `pindexBest->nBits`; `pindexBest->GetBlockWork()`. `n_best_invalid_work`,
/// `n_best_chain_work`, `n_chain_work`, `nMint`, original `uint256`.
pub fn invalid_longer_chain_warning(
    n_best_invalid_work: &Hash32,
    n_best_chain_work: &Hash32,
    pindex_best_n_bits: u32,
    pindex_best: bool,
) -> bool {
    if !pindex_best {
        return false;
    }
    let six_block_work = bigint_to_hash(&(get_block_work(pindex_best_n_bits) * 6));
    let threshold =
        bigint_to_hash(&(hash_to_bigint(n_best_chain_work) + hash_to_bigint(&six_block_work)));
    hash_to_bigint(n_best_invalid_work) > hash_to_bigint(&threshold)
}

/// Original `nMinDiskSpace = 52428800` (50 MiB).
pub const N_MIN_DISK_SPACE: u64 = 52_428_800;

/// Original `CheckDiskSpace(nAdditionalBytes)`, with
/// `filesystem::space(GetDataDir()).available` injected as `n_free_bytes_available`.
/// Returns `(ok, abort_message)`; original returns `AbortNode("Error: Disk
/// space is low!")` -> `false` when free `< nMinDiskSpace + nAdditionalBytes`.
/// Addition wraps like original unsigned `uint64`.
pub fn check_disk_space_with_free(
    n_free_bytes_available: u64,
    n_additional_bytes: u64,
) -> (bool, Option<String>) {
    if n_free_bytes_available < N_MIN_DISK_SPACE.wrapping_add(n_additional_bytes) {
        (false, Some("Error: Disk space is low!".to_string()))
    } else {
        (true, None)
    }
}

/// Original `FormatVersion`.
pub fn format_version(n_version: i32) -> String {
    if n_version % 100 == 0 {
        format!(
            "{}.{}.{}",
            n_version / 1_000_000,
            (n_version / 10_000) % 100,
            (n_version / 100) % 100
        )
    } else {
        format!(
            "{}.{}.{}.{}",
            n_version / 1_000_000,
            (n_version / 10_000) % 100,
            (n_version / 100) % 100,
            n_version % 100
        )
    }
}

/// Original `FormatSubVersion`: `/name:version(comments; joined)/`.
pub fn format_sub_version(name: &str, n_client_version: i32, comments: &[String]) -> String {
    let mut s = format!("/{name}:{}", format_version(n_client_version));
    if !comments.is_empty() {
        s.push_str(&format!("({})", comments.join("; ")));
    }
    s.push('/');
    s
}

/// Original `CLIENT_NAME` (`"Satoshi"`, version.cpp) and client version
/// `1.3.0.5` packed `1030005`; original `PROTOCOL_VERSION = 80100`.
pub const CLIENT_NAME: &str = "Satoshi";
pub const CLIENT_VERSION_PACKED: i32 = 1_030_005;

/// Original `CAlert` unsigned fields used by the pure predicates.
/// Signature verification / relay networking not implemented.
/// Original `pszMainKey` / `pszTestKey` (public alert keys, alert.cpp).
pub const PSZ_MAIN_KEY: &str = "04a0b0c1f1bcb431b6d8e886885d454fc252a404c6af42cb48410d319bf9445ba12bffaa625889204a243dd25a8cdd4e4f8db058f07332aa91187cc012182549cc";
pub const PSZ_TEST_KEY: &str = "04c4b8aaab8e324069ef6914da7545de371e577860fa5dc2ee88112cbc53fd04848de440d663a63b314d0c6b74bcd9e98d0450522501ea78585c9c7104f132ff73";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AlertCore {
    pub n_version: i32,
    pub n_relay_until: i64,
    pub n_expiration: i64,
    pub n_id: i32,
    pub n_cancel: i32,
    pub set_cancel: std::collections::BTreeSet<i32>,
    pub n_min_ver: i32,
    pub n_max_ver: i32,
    pub set_sub_ver: std::collections::BTreeSet<String>,
    pub n_priority: i32,
    pub str_status_bar: String,
    pub str_comment: String,
    pub str_reserved: String,
    /// Original `vchMsg` bytes hashed by `CAlert::GetHash()` (SHA256d).
    pub vch_msg: Vec<u8>,
    /// Original `vchSig` DER signature over SHA256d(`vchMsg`).
    pub vch_sig: Vec<u8>,
}
impl AlertCore {
    pub fn is_null(&self) -> bool {
        self.n_expiration == 0
    }
    pub fn is_in_effect(&self, adjusted_time: i64) -> bool {
        adjusted_time < self.n_expiration
    }
    pub fn cancels(&self, alert: &AlertCore, adjusted_time: i64) -> bool {
        if !self.is_in_effect(adjusted_time) {
            return false;
        }
        alert.n_id <= self.n_cancel || self.set_cancel.contains(&alert.n_id)
    }
    pub fn applies_to(&self, n_version: i32, str_sub_ver_in: &str, adjusted_time: i64) -> bool {
        self.is_in_effect(adjusted_time)
            && self.n_min_ver <= n_version
            && n_version <= self.n_max_ver
            && (self.set_sub_ver.is_empty() || self.set_sub_ver.contains(str_sub_ver_in))
    }
    pub fn applies_to_me(&self, adjusted_time: i64) -> bool {
        self.applies_to(
            crate::serialize::PROTOCOL_VERSION,
            &format_sub_version(CLIENT_NAME, CLIENT_VERSION_PACKED, &[]),
            adjusted_time,
        )
    }
    /// Original `CUnsignedAlert` serialization, in field order:
    /// `nVersion`, `nRelayUntil`, `nExpiration`, `nID`, `nCancel`,
    /// `setCancel`, `nMinVer`, `nMaxVer`, `setSubVer`, `nPriority`,
    /// `strComment`, `strStatusBar`, `strReserved`.
    pub fn serialize_unsigned(&self) -> Vec<u8> {
        let mut w = crate::serialize::Writer::new();
        w.i32(self.n_version);
        w.i64(self.n_relay_until);
        w.i64(self.n_expiration);
        w.i32(self.n_id);
        w.i32(self.n_cancel);
        w.compact_size(self.set_cancel.len() as u64);
        for n in &self.set_cancel {
            w.i32(*n);
        }
        w.i32(self.n_min_ver);
        w.i32(self.n_max_ver);
        w.compact_size(self.set_sub_ver.len() as u64);
        for s in &self.set_sub_ver {
            w.bytes(s.as_bytes());
        }
        w.i32(self.n_priority);
        w.bytes(self.str_comment.as_bytes());
        w.bytes(self.str_status_bar.as_bytes());
        w.bytes(self.str_reserved.as_bytes());
        w.bytes
    }
    pub fn deserialize_unsigned(data: &[u8]) -> Result<Self, crate::serialize::SerializeError> {
        let mut r = crate::serialize::Reader::new(data);
        let n_version = r.i32()?;
        let n_relay_until = r.i64()?;
        let n_expiration = r.i64()?;
        let n_id = r.i32()?;
        let n_cancel = r.i32()?;
        let n_cancel_count = r.compact_size()? as usize;
        let mut set_cancel = std::collections::BTreeSet::new();
        for _ in 0..n_cancel_count {
            set_cancel.insert(r.i32()?);
        }
        let n_min_ver = r.i32()?;
        let n_max_ver = r.i32()?;
        let sub_count = r.compact_size()? as usize;
        let mut set_sub_ver = std::collections::BTreeSet::new();
        for _ in 0..sub_count {
            let raw = r.bytes()?;
            set_sub_ver.insert(String::from_utf8_lossy(&raw).into_owned());
        }
        let n_priority = r.i32()?;
        let raw_comment = r.bytes()?;
        let str_comment = String::from_utf8_lossy(&raw_comment).into_owned();
        let raw_status = r.bytes()?;
        let str_status_bar = String::from_utf8_lossy(&raw_status).into_owned();
        let raw_reserved = r.bytes()?;
        let str_reserved = String::from_utf8_lossy(&raw_reserved).into_owned();
        r.finish()?;
        Ok(Self {
            n_version,
            n_relay_until,
            n_expiration,
            n_id,
            n_cancel,
            set_cancel,
            n_min_ver,
            n_max_ver,
            set_sub_ver,
            n_priority,
            str_status_bar,
            str_comment,
            str_reserved,
            vch_msg: data.to_vec(),
            vch_sig: Vec::new(),
        })
    }
    /// Original `CAlert::CheckSignature` with an injected public key:
    /// verify `vchSig` over SHA256d(`vchMsg`), then unserialize `vchMsg`.
    pub fn check_signature_with_pubkey(&self, pubkey_bytes: &[u8]) -> bool {
        let secp = secp256k1::Secp256k1::verification_only();
        let Ok(public_key) = secp256k1::PublicKey::from_slice(pubkey_bytes) else {
            return false;
        };
        let digest = crate::hash::double_sha256(&self.vch_msg);
        let message = secp256k1::Message::from_digest(digest);
        let Ok(signature) = secp256k1::ecdsa::Signature::from_der_lax(&self.vch_sig) else {
            return false;
        };
        let verified = secp.verify_ecdsa(&message, &signature, &public_key).is_ok() || {
            let mut normalized = signature;
            normalized.normalize_s();
            secp.verify_ecdsa(&message, &normalized, &public_key)
                .is_ok()
        };
        verified && Self::deserialize_unsigned(&self.vch_msg).is_ok()
    }
    /// Original `CAlert::CheckSignature`: `pszTestKey` on testnet, else
    /// `pszMainKey` (embedded original public keys).
    pub fn check_signature(&self, f_test_net: bool) -> bool {
        let hex = if f_test_net {
            PSZ_TEST_KEY
        } else {
            PSZ_MAIN_KEY
        };
        match crate::serialize::hex_decode(hex) {
            Ok(bytes) => self.check_signature_with_pubkey(&bytes),
            Err(_) => false,
        }
    }
    /// Original `CAlert` serialization: `vchMsg` vector + `vchSig` vector.
    pub fn serialize(&self) -> Vec<u8> {
        let mut w = crate::serialize::Writer::new();
        w.bytes(&self.vch_msg);
        w.bytes(&self.vch_sig);
        w.bytes
    }
    pub fn deserialize(data: &[u8]) -> Result<Self, crate::serialize::SerializeError> {
        let mut r = crate::serialize::Reader::new(data);
        let vch_msg = r.bytes()?;
        let vch_sig = r.bytes()?;
        r.finish()?;
        let mut alert = Self::deserialize_unsigned(&vch_msg)?;
        alert.vch_sig = vch_sig;
        Ok(alert)
    }
    /// Original `CAlert::GetHash()`: SHA256d over `vchMsg`.
    pub fn get_hash(&self) -> Hash32 {
        Hash32(crate::hash::double_sha256(&self.vch_msg))
    }
    /// Convert to the `GetWarnings` entry shape at `adjusted_time`.
    pub fn to_entry(&self, adjusted_time: i64) -> AlertEntry {
        AlertEntry {
            applies_to_me: self.applies_to_me(adjusted_time),
            n_priority: self.n_priority,
            str_status_bar: self.str_status_bar.clone(),
        }
    }
}

/// Original `SanitizeString` (util.cpp): keep only
/// `a-zA-Z0-9 .,;_/:?@` bytes, drop everything else.
pub fn sanitize_string(s: &str) -> String {
    s.chars()
        .filter(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, ' ' | '.' | ',' | ';' | '_' | '/' | ':' | '?' | '@')
        })
        .collect()
}

/// Original `-alertnotify` command construction (not executed): only when
/// the alert applies to me and the template is non-empty; `%s` replaced
/// (all occurrences) with the single-quoted sanitized status bar.
pub fn alertnotify_command(
    template: &str,
    str_status_bar: &str,
    applies_to_me: bool,
) -> Option<String> {
    if !applies_to_me || template.is_empty() {
        return None;
    }
    let safe_status = format!("'{}'", sanitize_string(str_status_bar));
    Some(template.replace("%s", &safe_status))
}

/// Original `CAlert::ProcessAlert` outcome (signature result injected;
/// UI `-alertnotify` execution not implemented).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcessAlertRejection {
    BadSignature,
    Expired,
    ReservedIdInvalidShape,
    AlreadyCancelled,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessAlertOutcome {
    pub accepted: bool,
    pub rejection: Option<ProcessAlertRejection>,
    pub cancelled_ids: Vec<i32>,
    pub expired_ids: Vec<i32>,
    pub applies_to_me: bool,
    pub inserted_hash: Option<Hash32>,
}
/// Original `mapAlerts` processing: signature gate, expiry, reserved
/// `nID == INT_MAX` shape, cancel/expire sweep, already-cancelled check,
/// insert keyed by `GetHash()`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TestingAlertStore {
    pub map_alerts: std::collections::BTreeMap<Hash32, AlertCore>,
}
impl TestingAlertStore {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn process_alert(
        &mut self,
        alert: &AlertCore,
        adjusted_time: i64,
        signature_valid: bool,
    ) -> ProcessAlertOutcome {
        let reject = |reason| ProcessAlertOutcome {
            accepted: false,
            rejection: Some(reason),
            cancelled_ids: Vec::new(),
            expired_ids: Vec::new(),
            applies_to_me: false,
            inserted_hash: None,
        };
        if !signature_valid {
            return reject(ProcessAlertRejection::BadSignature);
        }
        if !alert.is_in_effect(adjusted_time) {
            return reject(ProcessAlertRejection::Expired);
        }
        let max_int = i32::MAX;
        if alert.n_id == max_int
            && !(alert.n_expiration == max_int as i64
                && alert.n_cancel == max_int - 1
                && alert.n_min_ver == 0
                && alert.n_max_ver == max_int
                && alert.set_sub_ver.is_empty()
                && alert.n_priority == max_int
                && alert.str_status_bar == "URGENT: Alert key compromised, upgrade required")
        {
            return reject(ProcessAlertRejection::ReservedIdInvalidShape);
        }

        let mut cancelled_ids = Vec::new();
        let mut expired_ids = Vec::new();
        let existing_hashes: Vec<Hash32> = self.map_alerts.keys().cloned().collect();
        for hash in existing_hashes {
            let existing = self.map_alerts[&hash].clone();
            if alert.cancels(&existing, adjusted_time) {
                cancelled_ids.push(existing.n_id);
                self.map_alerts.remove(&hash);
            } else if !existing.is_in_effect(adjusted_time) {
                expired_ids.push(existing.n_id);
                self.map_alerts.remove(&hash);
            }
        }
        for existing in self.map_alerts.values() {
            if existing.cancels(alert, adjusted_time) {
                return ProcessAlertOutcome {
                    accepted: false,
                    rejection: Some(ProcessAlertRejection::AlreadyCancelled),
                    cancelled_ids,
                    expired_ids,
                    applies_to_me: false,
                    inserted_hash: None,
                };
            }
        }
        let hash = alert.get_hash();
        self.map_alerts.insert(hash.clone(), alert.clone());
        ProcessAlertOutcome {
            accepted: true,
            rejection: None,
            cancelled_ids,
            expired_ids,
            applies_to_me: alert.applies_to_me(adjusted_time),
            inserted_hash: Some(hash),
        }
    }
    /// Original `ProcessAlert` including `CheckSignature` with the embedded
    /// main/test alert public key.
    pub fn process_alert_checked(
        &mut self,
        alert: &AlertCore,
        adjusted_time: i64,
        f_test_net: bool,
    ) -> ProcessAlertOutcome {
        self.process_alert(alert, adjusted_time, alert.check_signature(f_test_net))
    }
    /// Original `CAlert::RelayTo(CNode*)` decision, without networking:
    /// not in effect -> false (no insert). Otherwise insert hash into
    /// `peer_known` **before** condition check (original `setKnown.insert`
    /// semantics: already-known -> false; newly known but no condition met
    /// -> false and hash stays known). Push condition:
    /// `AppliesTo(node) || AppliesToMe() || adjusted < nRelayUntil`.
    pub fn relay_to(
        alert: &AlertCore,
        peer_known: &mut std::collections::BTreeSet<Hash32>,
        node_version: i32,
        node_sub_ver: &str,
        adjusted_time: i64,
    ) -> bool {
        if !alert.is_in_effect(adjusted_time) {
            return false;
        }
        if !peer_known.insert(alert.get_hash()) {
            return false;
        }
        alert.applies_to(node_version, node_sub_ver, adjusted_time)
            || alert.applies_to_me(adjusted_time)
            || adjusted_time < alert.n_relay_until
    }

    pub fn entries(&self, adjusted_time: i64) -> Vec<AlertEntry> {
        self.map_alerts
            .values()
            .map(|a| a.to_entry(adjusted_time))
            .collect()
    }
}

/// Original alert entry fields used by `GetWarnings`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlertEntry {
    pub applies_to_me: bool,
    pub n_priority: i32,
    pub str_status_bar: String,
}

/// Original `GetWarnings(strFor)`. Priority ladder: pre-release (0),
/// `strMiscWarning` (1000), invalid longer chain (2000), invalid checkpoint
/// (3000), alerts (only replace when `alert.nPriority > nPriority`, status bar
/// only). `"rpc"` also carries `"test"` under `-testsafemode`. Unknown
/// `str_for` returns `"error"` (original `assert` in debug builds).
pub fn get_warnings(
    str_for: &str,
    f_test_safe_mode: bool,
    client_version_is_release: bool,
    str_misc_warning: &str,
    invalid_longer_chain: bool,
    hash_invalid_checkpoint_nonzero: bool,
    alerts: &[AlertEntry],
) -> String {
    let mut n_priority = 0i32;
    let mut str_status_bar = String::new();
    let mut str_rpc = String::new();

    if f_test_safe_mode {
        str_rpc = "test".to_string();
    }
    if !client_version_is_release {
        str_status_bar =
            "This is a pre-release test build - use at your own risk - do not use for mining or merchant applications"
                .to_string();
    }
    if !str_misc_warning.is_empty() {
        n_priority = 1000;
        str_status_bar = str_misc_warning.to_string();
    }
    if invalid_longer_chain {
        n_priority = 2000;
        let msg = "Warning: Displayed transactions may not be correct! You may need to upgrade, or other nodes may need to upgrade.";
        str_status_bar = msg.to_string();
        str_rpc = msg.to_string();
    }
    if hash_invalid_checkpoint_nonzero {
        n_priority = 3000;
        let msg = "WARNING: Invalid checkpoint found! Displayed transactions may not be correct! You may need to upgrade, or notify developers.";
        str_status_bar = msg.to_string();
        str_rpc = msg.to_string();
    }
    for alert in alerts {
        if alert.applies_to_me && alert.n_priority > n_priority {
            n_priority = alert.n_priority;
            str_status_bar = alert.str_status_bar.clone();
        }
    }

    match str_for {
        "statusbar" => str_status_bar,
        "rpc" => str_rpc,
        _ => "error".to_string(),
    }
}

/// Original `InvalidChainFound`. `pindex_new_chain_work`, `n_best_invalid_work`
/// `nBestInvalidWork`, `nBestChainWork`, `nChainWork`. Only writes
/// `CBlockTreeDB::WriteBestInvalidWork(CBigNum(nBestInvalidWork))` if incoming
/// `nChainWork > nBestInvalidWork`. Original `uiInterface.NotifyBlocksChanged`
/// and printing are not implemented. No `CBlockIndex::nStatus` mutation here;
/// `InvalidBlockFound` sets `BLOCK_FAILED_VALID` + `BLOCK_FAILED_CHILD`. Original
/// `InvalidBlockFound` itself sets `BLOCK_FAILED_VALID`; original separate
/// `ConnectBestBlock` marks descendants `BLOCK_FAILED_CHILD`.
pub fn invalid_chain_found(
    store: &mut SqliteDiskBlockIndexStore,
    pindex_new_chain_work: &Hash32,
    n_best_invalid_work: &mut Hash32,
    n_best_chain_work: &Hash32,
    pindex_best_n_bits: u32,
    pindex_best: bool,
) -> Result<bool, DiskIndexError> {
    if hash_to_bigint(pindex_new_chain_work) > hash_to_bigint(n_best_invalid_work) {
        *n_best_invalid_work = pindex_new_chain_work.clone();
        store.write_best_invalid_work(n_best_invalid_work)?;
    }
    Ok(invalid_longer_chain_warning(
        n_best_invalid_work,
        n_best_chain_work,
        pindex_best_n_bits,
        pindex_best,
    ))
}

/// Original `CBlockIndexWorkComparator::operator()`. `nChainWork`, `GetBlockHash`;
/// returns true iff `pa` sorts before `pb`. Original `uint256` numeric ordering:
/// lower `nChainWork` first; at equal work, higher block hash sorts first.
/// Work + hash tie returns false. Original numeric `uint256` ordering, not raw
/// byte-lexicographic `Hash32` ordering.
pub fn block_index_work_comparator(
    pa: &ReconstructedBlockIndex,
    pb: &ReconstructedBlockIndex,
) -> bool {
    let pa_work = hash_to_bigint(&pa.n_chain_work);
    let pb_work = hash_to_bigint(&pb.n_chain_work);
    if pa_work > pb_work {
        return false;
    }
    if pa_work < pb_work {
        return true;
    }

    let pa_hash = hash_to_bigint(&pa.hash_block);
    let pb_hash = hash_to_bigint(&pb.hash_block);
    if pa_hash < pb_hash {
        return false;
    }
    if pa_hash > pb_hash {
        return true;
    }
    false
}

/// Original `ConnectBestBlock` candidate-selection output, before any reorg.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConnectBestBlockSelection {
    /// Original `setBlockIndexValid.rend()`; return `true`, nothing to do.
    NoCandidate,
    /// Original `pindexNewBest == pindexBest`; return `true`.
    AlreadyBest(Hash32),
    /// Original `pindexBest && pindexNewBest->nChainWork == nBestChainWork`;
    /// return `true`, nothing to do.
    EqualWork(Hash32),
    /// Original `pindexNewBest`; caller runs original `ConnectBestBlock`
    /// ancestry + `DisconnectBlock` + `ConnectBlock`, or failure handling.
    Candidate(Hash32),
}

/// Original `ConnectBestBlock` selection. `setBlockIndexValid`, `pindexBest`,
/// `nBestChainWork`, `CBlockIndexWorkComparator`, `nChainWork`, `GetBlockHash`.
/// Original uses `setBlockIndexValid.rbegin()`, i.e. highest `nChainWork`; at
/// equal work original `CBlockIndexWorkComparator` orders higher hash first and
/// `rbegin` picks lower hash, but original `ConnectBestBlock` returns early when
/// `nChainWork==nBestChainWork`, so no equal-work reorg occurs. `pindexBest`
/// returns `AlreadyBest`; `pindexBest==NULL`. Original `nBestHeight`,
/// `nBestInvalidWork`, `hashBestChain`, `nBestHeight`, `nBestChainWork`.
pub fn connect_best_block_candidate(
    map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
    set_block_index_valid: &BTreeSet<Hash32>,
    pindex_best: Option<&Hash32>,
    n_best_chain_work: &Hash32,
) -> ConnectBestBlockSelection {
    let mut candidates = Vec::new();
    for key in set_block_index_valid {
        if let Some(pindex) = map_block_index.get(key) {
            candidates.push(pindex);
        }
    }
    candidates.sort_by(|pa, pb| {
        if block_index_work_comparator(pa, pb) {
            std::cmp::Ordering::Less
        } else if block_index_work_comparator(pb, pa) {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    });

    let Some(pindex_new_best) = candidates.last().copied() else {
        return ConnectBestBlockSelection::NoCandidate;
    };
    let key = pindex_new_best.hash_block.clone();
    if pindex_best == Some(&key) {
        return ConnectBestBlockSelection::AlreadyBest(key);
    }
    if pindex_best.is_some()
        && hash_to_bigint(&pindex_new_best.n_chain_work) == hash_to_bigint(n_best_chain_work)
    {
        return ConnectBestBlockSelection::EqualWork(key);
    }
    ConnectBestBlockSelection::Candidate(key)
}

/// Original `SetBestChain` reorg planning output, before reading blocks or
/// mutating coins. `pfork`, `vDisconnect`, `vConnect`. No reorg side effects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetBestChainPlan {
    pub pfork: Option<Hash32>,
    pub v_disconnect: Vec<Hash32>,
    pub v_connect: Vec<Hash32>,
}

/// Original `SetBestChain`. Find `pfork`; `vDisconnect`; `vConnect`. Original
/// finds `pfork` by equal `nHeight`, `pprev`, current `pindexBest`. `vDisconnect`
/// walks `pindexBest` to `pfork`; `vConnect` walks `pindexNew` to `pfork`,
/// reversed. `pindexNew`, `pindexBest`, `nHeight`, `pprev`. No `CBlock` reads,
/// `DisconnectBlock`, `ConnectBlock`, `CBlockUndo`, `CBlockIndex::pnext`, disk,
/// checkpoint, wallet, mempool, `nBestHeight`, `nBestChainWork`, `hashBestChain`,
/// `pindexBest`, `nBestInvalidWork`, `InvalidBlockFound`.
pub fn set_best_chain_plan(
    map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
    pindex_best: Option<&Hash32>,
    pindex_new: &Hash32,
) -> SetBestChainPlan {
    let mut pfork = pindex_best.cloned();
    let mut plonger = Some(pindex_new.clone());

    while pfork.is_some() && pfork != plonger {
        while n_height(map_block_index, plonger.as_ref())
            > n_height(map_block_index, pfork.as_ref())
        {
            plonger = plonger
                .as_ref()
                .and_then(|key| map_block_index.get(key))
                .and_then(|p| p.pprev.clone());
        }
        if pfork == plonger {
            break;
        }
        pfork = pfork
            .as_ref()
            .and_then(|key| map_block_index.get(key))
            .and_then(|p| p.pprev.clone());
    }

    let mut v_disconnect = Vec::new();
    let mut current = pindex_best.cloned();
    while current != pfork {
        let Some(key) = current.clone() else {
            break;
        };
        v_disconnect.push(key.clone());
        current = map_block_index.get(&key).and_then(|p| p.pprev.clone());
    }

    let mut v_connect = Vec::new();
    let mut current = Some(pindex_new.clone());
    while current != pfork {
        let Some(key) = current.clone() else {
            break;
        };
        v_connect.push(key.clone());
        current = map_block_index.get(&key).and_then(|p| p.pprev.clone());
    }
    v_connect.reverse();

    SetBestChainPlan {
        pfork,
        v_disconnect,
        v_connect,
    }
}

fn n_height(
    map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
    key: Option<&Hash32>,
) -> i32 {
    key.and_then(|key| map_block_index.get(key))
        .map(|p| p.n_height)
        .unwrap_or(0)
}

/// Original `ConnectBestBlock` planning output: candidate + `vAttach`. No reorg
/// side effects. `v_attach` empty unless original `ConnectBestBlockCandidate`
/// returns `Candidate`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectBestBlockPlan {
    pub selection: ConnectBestBlockSelection,
    pub v_attach: Vec<Hash32>,
}

/// Original `ConnectBestBlock`, testing candidate + `vAttach`. `setBlockIndexValid`,
/// `pindexBest`, `nBestChainWork`. `CBlockIndexWorkComparator`. No `SetBestChain`.
pub fn connect_best_block_plan(
    map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
    set_block_index_valid: &BTreeSet<Hash32>,
    pindex_best: Option<&Hash32>,
    n_best_chain_work: &Hash32,
) -> ConnectBestBlockPlan {
    let selection = connect_best_block_candidate(
        map_block_index,
        set_block_index_valid,
        pindex_best,
        n_best_chain_work,
    );
    let v_attach = match &selection {
        ConnectBestBlockSelection::Candidate(pindex_new_best) => {
            connect_best_block_v_attach(map_block_index, pindex_best, pindex_new_best)
        }
        _ => Vec::new(),
    };
    ConnectBestBlockPlan {
        selection,
        v_attach,
    }
}

/// Original `ConnectBestBlock`, testing `vAttach` + `SetBestChain` plans.
/// Candidate + `vAttach`. `SetBestChain`. `pindexBest`. `nBestChainWork`.
/// Original calls `SetBestChain(state,pindexSwitch)` for each `vAttach`, in
/// order; `pindex->pnext` updates from each original `SetBestChain`. No actual
/// `SetBestChain`, reorg, disk, `nBestChainWork` updates.
pub fn connect_best_block_set_best_chain_plans(
    map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
    set_block_index_valid: &BTreeSet<Hash32>,
    pindex_best: Option<&Hash32>,
    n_best_chain_work: &Hash32,
) -> Vec<SetBestChainPlan> {
    let attach = connect_best_block_plan(
        map_block_index,
        set_block_index_valid,
        pindex_best,
        n_best_chain_work,
    )
    .v_attach;
    let mut working = map_block_index.clone();
    let mut current_best = pindex_best.cloned();
    let mut plans = Vec::new();

    for pindex_switch in attach {
        let plan = set_best_chain_plan(&working, current_best.as_ref(), &pindex_switch);
        // Original `SetBestChain` updates `pnext` on disconnect + connect before
        // returning; testing plan sequencing tracks `pnext` in `working`.
        for key in &plan.v_disconnect {
            if let Some(pprev_hash) = working.get(key).and_then(|p| p.pprev.clone()) {
                if let Some(prev) = working.get_mut(&pprev_hash) {
                    prev.pnext = None;
                }
            }
        }
        for key in &plan.v_connect {
            if let Some(pprev_hash) = working.get(key).and_then(|p| p.pprev.clone()) {
                if let Some(prev) = working.get_mut(&pprev_hash) {
                    prev.pnext = Some(key.clone());
                }
            }
        }
        current_best = Some(pindex_switch);
        plans.push(plan);
    }
    plans
}

/// Original `ConnectBestBlock` `vAttach` construction. `pindexNewBest`;
/// `pindexBest`, `nChainWork`, `pprev`, `pnext`, `nHeight`, `nChainWork`.
/// Walk `pindexTest=pindexNewBest` `pprev`; add `pindexTest` when `pindexBest
/// ==NULL` or `pindexTest->nChainWork > pindexBest->nChainWork`; stop when
/// `pprev==NULL` or `pnext != NULL`; reverse `vAttach`. `setBlockIndexValid`;
/// `nBestChainWork`. **Not implemented:** original `BLOCK_FAILED_MASK`
/// mutation / `InvalidChainFound`, `SetBestChain`, `nBestHeight`.
pub fn connect_best_block_v_attach(
    map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
    pindex_best: Option<&Hash32>,
    pindex_new_best: &Hash32,
) -> Vec<Hash32> {
    let n_best_chain_work = pindex_best
        .and_then(|key| map_block_index.get(key))
        .map(|p| p.n_chain_work.clone());
    let mut v_attach = Vec::new();
    let mut pindex_test = Some(pindex_new_best.clone());

    while let Some(key) = pindex_test.clone() {
        let Some(pindex_test_block) = map_block_index.get(&key) else {
            break;
        };

        // Original `BLOCK_FAILED_MASK`, `InvalidChainFound`, `pindexFailed`
        // handling omitted; valid `setBlockIndexValid` members are used.
        if pindex_best.is_none()
            || match n_best_chain_work.clone() {
                Some(best_work) => {
                    hash_to_bigint(&pindex_test_block.n_chain_work) > hash_to_bigint(&best_work)
                }
                None => true,
            }
        {
            v_attach.push(key.clone());
        }

        if pindex_test_block.pprev.is_none() || pindex_test_block.pnext.is_some() {
            v_attach.reverse();
            return v_attach;
        }
        pindex_test = pindex_test_block.pprev.clone();
    }
    v_attach.reverse();
    v_attach
}

/// Original `CBlockTreeDB::ReadFlag` / `WriteFlag`. `std::make_pair('F',name)`.
/// `CDataStream` key `F` + `CompactSize(name.len())` + name. `name`.
fn flag_key(name: &str) -> Vec<u8> {
    let mut key = Vec::with_capacity(1 + name.len() + 5);
    key.push(b'F');
    let mut len = crate::serialize::Writer::new();
    len.compact_size(name.len() as u64);
    key.extend_from_slice(&len.bytes);
    key.extend_from_slice(name.as_bytes());
    key
}

/// Original `CBlockLocator`. `vHave`; `Set(pindex)`: push hash, step back
/// `nStep`, `nStep*=2` once `vHave.size()>10`, finally push `hashGenesisBlock`
/// (duplicating genesis when the walk already ended there). Testing map is
/// `mapBlockIndex`; genesis hash supplied by caller.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BlockLocator {
    pub v_have: Vec<Hash32>,
}
impl BlockLocator {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn is_null(&self) -> bool {
        self.v_have.is_empty()
    }
    pub fn set_from_pindex(
        &mut self,
        map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
        mut pindex: Option<Hash32>,
        genesis_hash: &Hash32,
    ) {
        self.v_have.clear();
        let mut n_step: i32 = 1;
        while let Some(key) = pindex.clone() {
            let Some(block) = map_block_index.get(&key) else {
                break;
            };
            self.v_have.push(block.get_block_hash());
            let mut next = block.pprev.clone();
            for _ in 1..n_step {
                next = next
                    .as_ref()
                    .and_then(|k| map_block_index.get(k))
                    .and_then(|p| p.pprev.clone());
                if next.is_none() {
                    break;
                }
            }
            pindex = next;
            if self.v_have.len() > 10 {
                n_step *= 2;
            }
        }
        self.v_have.push(genesis_hash.clone());
    }
    /// Original `GetDistanceBack`. `nDistance`, `nStep`; `nStep*=2` when
    /// `nDistance>10` (checked after increment, inside the loop).
    pub fn get_distance_back(
        &self,
        map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
        pindex_best: Option<&Hash32>,
    ) -> i32 {
        let mut n_distance = 0i32;
        let mut n_step = 1i32;
        for hash in &self.v_have {
            if let Some(block) = map_block_index.get(hash) {
                if block.is_in_main_chain(pindex_best) {
                    return n_distance;
                }
            }
            n_distance += n_step;
            if n_distance > 10 {
                n_step *= 2;
            }
        }
        n_distance
    }
    pub fn get_block_index(
        &self,
        map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
        pindex_best: Option<&Hash32>,
        pindex_genesis_block: Option<&Hash32>,
    ) -> Option<Hash32> {
        for hash in &self.v_have {
            if let Some(block) = map_block_index.get(hash) {
                if block.is_in_main_chain(pindex_best) {
                    return Some(hash.clone());
                }
            }
        }
        pindex_genesis_block.cloned()
    }
    /// Original `CBlockLocator` serialization: unless `SER_GETHASH`, write
    /// stream `nVersion` (testing stream version), then `vHave` vector
    /// (`CompactSize` count + raw `uint256` hashes).
    pub fn serialize(&self, n_version: i32, ser_get_hash: bool) -> Vec<u8> {
        let mut w = crate::serialize::Writer::new();
        if !ser_get_hash {
            w.i32(n_version);
        }
        w.compact_size(self.v_have.len() as u64);
        for hash in &self.v_have {
            w.hash32(hash);
        }
        w.bytes
    }
    pub fn deserialize(
        data: &[u8],
        ser_get_hash: bool,
    ) -> Result<Self, crate::serialize::SerializeError> {
        let mut r = crate::serialize::Reader::new(data);
        if !ser_get_hash {
            let _ = r.i32()?;
        }
        let count = r.compact_size()? as usize;
        let mut v_have = Vec::with_capacity(count);
        for _ in 0..count {
            v_have.push(r.hash32()?);
        }
        r.finish()?;
        Ok(Self { v_have })
    }
    /// Original `CBlockLocator::GetBlockHash`: first locator hash present in
    /// `mapBlockIndex` and in main chain, else genesis hash.
    pub fn get_block_hash(
        &self,
        map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
        pindex_best: Option<&Hash32>,
        genesis_hash: &Hash32,
    ) -> Hash32 {
        for hash in &self.v_have {
            if let Some(block) = map_block_index.get(hash) {
                if block.is_in_main_chain(pindex_best) {
                    return hash.clone();
                }
            }
        }
        genesis_hash.clone()
    }
    pub fn get_height(
        &self,
        map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
        pindex_best: Option<&Hash32>,
        pindex_genesis_block: Option<&Hash32>,
    ) -> i32 {
        self.get_block_index(map_block_index, pindex_best, pindex_genesis_block)
            .and_then(|key| map_block_index.get(&key))
            .map(|p| p.n_height)
            .unwrap_or(0)
    }
}

/// Original `SetBestChain` tail (after `pindexBest`/`nBestHeight` updates):
/// wallet `::SetBestChain(locator)` gate, `nTimeBestReceived = GetTime()`,
/// `nTransactionsUpdated++`, and the last-100-blocks upgrade warning.
/// `-blocknotify` thread + `printf` not implemented.
#[derive(Clone, Debug, PartialEq)]
pub struct SetBestChainTail {
    pub blocknotify_command: Option<String>,
    pub f_verification_progress: f64,
    pub locator_update: bool,
    pub locator: BlockLocator,
    pub n_time_best_received: i64,
    pub n_transactions_updated_delta: u64,
    pub n_upgraded: i32,
    pub str_misc_warning: Option<String>,
}
pub fn set_best_chain_tail(
    map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
    pindex_new: &Hash32,
    genesis_hash: &Hash32,
    f_is_initial_download: bool,
    f_test_net: bool,
    blocknotify_template: &str,
) -> SetBestChainTail {
    let n_height = map_block_index
        .get(pindex_new)
        .map(|p| p.n_height)
        .unwrap_or(0);
    let locator_update = n_height % 20160 == 0 || (!f_is_initial_download && n_height % 144 == 0);
    let mut locator = BlockLocator::new();
    if locator_update {
        locator.set_from_pindex(map_block_index, Some(pindex_new.clone()), genesis_hash);
    }

    let mut n_upgraded = 0i32;
    if !f_is_initial_download {
        // Original `CBlock::CURRENT_VERSION` is 3.
        let mut current = Some(pindex_new.clone());
        for _ in 0..100 {
            let Some(key) = current.clone() else { break };
            let Some(block) = map_block_index.get(&key) else {
                break;
            };
            if block.n_version > crate::block::CURRENT_BLOCK_VERSION {
                n_upgraded += 1;
            }
            current = block.pprev.clone();
        }
    }
    let str_misc_warning = if n_upgraded > 50 {
        Some("Warning: This version is obsolete, upgrade required!".to_string())
    } else {
        None
    };

    let pindex_new_progress = map_block_index
        .get(pindex_new)
        .map(|p| (p.n_chain_tx as i64, p.n_time as i64));
    // Original `-blocknotify`: `!fIsInitialDownload && !strCmd.empty()`,
    // `boost::replace_all(strCmd, "%s", hashBestChain.GetHex())`, run on a
    // thread. Testing returns the substituted command; it is not executed.
    let blocknotify_command = if !f_is_initial_download && !blocknotify_template.is_empty() {
        Some(blocknotify_template.replace("%s", &pindex_new.to_display_hex()))
    } else {
        None
    };
    SetBestChainTail {
        blocknotify_command,
        f_verification_progress: crate::checkpoint::guess_verification_progress_current(
            pindex_new_progress,
            f_test_net,
        ),
        locator_update,
        locator,
        n_time_best_received: crate::time::get_time(),
        n_transactions_updated_delta: 1,
        n_upgraded,
        str_misc_warning,
    }
}

/// Original `FindBlockByHeight` statics (`pblockindexFBBHLast`). Testing
/// state replaces the file-static cache.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FindBlockByHeightState {
    pub pblockindex_fbbh_last: Option<Hash32>,
}
impl FindBlockByHeightState {
    pub fn new() -> Self {
        Self::default()
    }
    /// Original algorithm: start from genesis when `nHeight < nBestHeight/2`,
    /// else from best; switch to cached last-found block when strictly
    /// closer; walk `pprev` down / `pnext` up to the exact height. Returns
    /// `None` when the walk leaves the chain (original dereferences null).
    pub fn find_block_by_height(
        &mut self,
        map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
        pindex_best: &Hash32,
        pindex_genesis_block: &Hash32,
        n_height: i32,
        n_best_height: i32,
    ) -> Option<Hash32> {
        let mut pblockindex = if n_height < n_best_height / 2 {
            pindex_genesis_block.clone()
        } else {
            pindex_best.clone()
        };
        if let Some(last) = self.pblockindex_fbbh_last.clone() {
            let start_height = map_block_index.get(&pblockindex)?.n_height;
            let last_height = map_block_index.get(&last)?.n_height;
            if (n_height as i64 - start_height as i64).abs()
                > (n_height as i64 - last_height as i64).abs()
            {
                pblockindex = last;
            }
        }
        let mut current_height = map_block_index.get(&pblockindex)?.n_height;
        while current_height > n_height {
            pblockindex = map_block_index.get(&pblockindex)?.pprev.clone()?;
            current_height = map_block_index.get(&pblockindex)?.n_height;
        }
        while current_height < n_height {
            pblockindex = map_block_index.get(&pblockindex)?.pnext.clone()?;
            current_height = map_block_index.get(&pblockindex)?.n_height;
        }
        self.pblockindex_fbbh_last = Some(pblockindex.clone());
        Some(pblockindex)
    }
}

/// Original `SetBestChain`, in-memory `pnext`, `pindexBest`, `hashBestChain`,
/// `nBestHeight`, `nBestChainWork`. Apply original `vDisconnect` + `vConnect`
/// `pnext`, `pindexBest`, `nHeight`, `nChainWork`, `hash`, `hashBestChain`.
/// `pindexBest`. `nBestHeight`. `nBestChainWork`. `pindexSlow`. Original
/// `nBestInvalidWork`, checkpoint, `nStakeModifier*`, disk. `pindex_new`.
pub fn apply_set_best_chain(reconstruction: &mut BlockIndexReconstruction, pindex_new: &Hash32) {
    let plan = set_best_chain_plan(
        &reconstruction.map_block_index,
        reconstruction.pindex_best.as_ref(),
        pindex_new,
    );

    for key in &plan.v_disconnect {
        if let Some(pprev_hash) = reconstruction
            .map_block_index
            .get(key)
            .and_then(|p| p.pprev.clone())
        {
            if let Some(prev) = reconstruction.map_block_index.get_mut(&pprev_hash) {
                prev.pnext = None;
            }
        }
    }
    for key in &plan.v_connect {
        if let Some(pprev_hash) = reconstruction
            .map_block_index
            .get(key)
            .and_then(|p| p.pprev.clone())
        {
            if let Some(prev) = reconstruction.map_block_index.get_mut(&pprev_hash) {
                prev.pnext = Some(key.clone());
            }
        }
    }

    let (n_height, n_chain_work) = reconstruction
        .map_block_index
        .get(pindex_new)
        .map(|p| (p.n_height, p.n_chain_work.clone()))
        .unwrap_or((0, Hash32::ZERO));
    reconstruction.pindex_best = Some(pindex_new.clone());
    reconstruction.hash_best_chain = Some(pindex_new.clone());
    reconstruction.n_best_height = n_height;
    reconstruction.n_best_chain_work = n_chain_work;
    reconstruction.pindex_slow = None; // original `pblockindexFBBHLast=NULL`
}

/// Original `ConnectBestBlock`, testing with original `BLOCK_FAILED_MASK`,
/// `InvalidChainFound`, `InvalidBlockFound`-style `nStatus`, `nBestInvalidWork`.
/// `pindexNewBest`. `pindexTest`. `pindexFailed`. `vAttach`. `nChainWork`.
/// `nBestChainWork`. `pindexBest`. `nBits`. `pprev`. `pnext`. `setBlockIndexValid`.
/// On failed `pindexTest`, `mark_failed_chain`, original `InvalidChainFound`,
/// `nBestInvalidWork`, `nBestChainWork`, `pindexBest`, `nBits`, original
/// `CBlockTreeDB::WriteBlockIndex`. `nStatus`. Returns `true`.
pub fn apply_connect_best_block_checked(
    reconstruction: &mut BlockIndexReconstruction,
    store: &mut SqliteDiskBlockIndexStore,
    n_best_invalid_work: &mut Hash32,
) -> Result<bool, DiskIndexError> {
    let pindex_best = reconstruction.pindex_best.clone();
    let pindex_new_best = match connect_best_block_candidate(
        &reconstruction.map_block_index,
        &reconstruction.set_block_index_valid.clone(),
        pindex_best.as_ref(),
        &reconstruction.n_best_chain_work,
    ) {
        ConnectBestBlockSelection::NoCandidate
        | ConnectBestBlockSelection::AlreadyBest(_)
        | ConnectBestBlockSelection::EqualWork(_) => return Ok(true),
        ConnectBestBlockSelection::Candidate(key) => key,
    };

    let pindex_new_best_chain_work = reconstruction
        .map_block_index
        .get(&pindex_new_best)
        .map(|p| p.n_chain_work.clone())
        .unwrap_or(Hash32::ZERO);
    let pindex_best_n_bits = pindex_best
        .as_ref()
        .and_then(|key| reconstruction.map_block_index.get(key))
        .map(|p| p.n_bits)
        .unwrap_or(0);
    let n_best_chain_work = reconstruction.n_best_chain_work.clone();

    let mut v_attach = Vec::new();
    let mut pindex_test = Some(pindex_new_best.clone());
    while let Some(key) = pindex_test.clone() {
        let Some(pindex_test_block) = reconstruction.map_block_index.get(&key) else {
            break;
        };

        if pindex_test_block.n_status & BLOCK_FAILED_MASK != 0 {
            mark_failed_chain(reconstruction, store, &pindex_new_best, &key)?;
            invalid_chain_found(
                store,
                &pindex_new_best_chain_work,
                n_best_invalid_work,
                &n_best_chain_work,
                pindex_best_n_bits,
                pindex_best.is_some(),
            )?;
            return Ok(true); // original `break`, then `ConnectBestBlock` loop restarts
        }

        if pindex_best.is_none()
            || hash_to_bigint(&pindex_test_block.n_chain_work) > hash_to_bigint(&n_best_chain_work)
        {
            v_attach.push(key.clone());
        }

        if pindex_test_block.pprev.is_none() || pindex_test_block.pnext.is_some() {
            v_attach.reverse();
            for pindex_switch in v_attach {
                apply_set_best_chain(reconstruction, &pindex_switch);
            }
            return Ok(true);
        }
        pindex_test = pindex_test_block.pprev.clone();
    }
    Ok(true)
}

/// Original `InvalidBlockFound`. `pindex`. `nStatus |= BLOCK_FAILED_VALID`;
/// original `CBlockTreeDB::WriteBlockIndex(CDiskBlockIndex(pindex))`;
/// `setBlockIndexValid.erase(pindex)`; original `InvalidChainFound(pindex)`;
/// if `pindex->pnext`, original `ConnectBestBlock`. Original `nChainWork`;
/// `nBestInvalidWork`, `nBestChainWork`, `pindexBest`, `nBits`, `CValidationState`.
/// `pindexNew`, `nBestInvalidWork`, `nBestChainWork`, `pindexBest`. Returns
/// original `ConnectBestBlock` result when `pindex->pnext`, otherwise `true`.
/// **Not implemented:** original `nStatus` `BLOCK_FAILED_CHILD`, `ConnectBestBlock`
/// `BLOCK_FAILED_MASK`, original reorg `ConnectBlock`/`DisconnectBlock`, `CValidationState`.
pub fn invalid_block_found(
    reconstruction: &mut BlockIndexReconstruction,
    store: &mut SqliteDiskBlockIndexStore,
    pindex_key: &Hash32,
    n_best_invalid_work: &mut Hash32,
) -> Result<bool, DiskIndexError> {
    let pindex_new_chain_work;
    let pindex_new_has_pnext;
    {
        let Some(pindex) = reconstruction.map_block_index.get_mut(pindex_key) else {
            return Err(DiskIndexError::Reconstruction("pindex null".into()));
        };
        pindex.n_status |= BLOCK_FAILED_VALID;
        pindex_new_chain_work = pindex.n_chain_work.clone();
        pindex_new_has_pnext = pindex.pnext.is_some();
    }

    if let Some(pindex) = reconstruction.map_block_index.get(pindex_key) {
        store.write_block_index_from_block_index(pindex)?;
    }
    reconstruction.set_block_index_valid.remove(pindex_key);

    let pindex_best = reconstruction.pindex_best.clone();
    let pindex_best_n_bits = pindex_best
        .as_ref()
        .and_then(|key| reconstruction.map_block_index.get(key))
        .map(|p| p.n_bits)
        .unwrap_or(0);
    let n_best_chain_work = reconstruction.n_best_chain_work.clone();
    invalid_chain_found(
        store,
        &pindex_new_chain_work,
        n_best_invalid_work,
        &n_best_chain_work,
        pindex_best_n_bits,
        pindex_best.is_some(),
    )?;

    if pindex_new_has_pnext {
        let set_block_index_valid = reconstruction.set_block_index_valid.clone();
        return Ok(apply_connect_best_block(
            reconstruction,
            &set_block_index_valid,
        ));
    }
    Ok(true)
}

/// Original `ConnectBestBlock` failed-block branch. `pindexNewBest`; `pindexTest`;
/// `pindexFailed=pindexNewBest`. Walk `pprev` until `pindexTest`, `nStatus |=
/// BLOCK_FAILED_CHILD`, `setBlockIndexValid.erase`, original
/// `CBlockTreeDB::WriteBlockIndex(CDiskBlockIndex(pindexFailed))`. Original
/// `InvalidChainFound`. No `BLOCK_FAILED_VALID`, `nBestInvalidWork`, `nChainWork`.
/// `nStatus`. `nBestInvalidWork`. Returns `true` when original `ConnectBestBlock`
/// would `break` after `InvalidChainFound`.
pub fn mark_failed_chain(
    reconstruction: &mut BlockIndexReconstruction,
    store: &mut SqliteDiskBlockIndexStore,
    pindex_new_best: &Hash32,
    pindex_test: &Hash32,
) -> Result<(), DiskIndexError> {
    let mut pindex_failed = pindex_new_best.clone();
    while pindex_failed != *pindex_test {
        if let Some(pindex) = reconstruction.map_block_index.get_mut(&pindex_failed) {
            pindex.n_status |= BLOCK_FAILED_CHILD;
        }
        reconstruction.set_block_index_valid.remove(&pindex_failed);
        if let Some(pindex) = reconstruction.map_block_index.get(&pindex_failed) {
            store.write_block_index_from_block_index(pindex)?;
        }
        let next = reconstruction
            .map_block_index
            .get(&pindex_failed)
            .and_then(|p| p.pprev.clone());
        let Some(next) = next else {
            break; // original `assert(pindexFailed)`; testing stops at root
        };
        pindex_failed = next;
    }
    Ok(())
}

/// Original `ConnectBestBlock`, testing in-memory full selection + `SetBestChain`
/// application. `setBlockIndexValid`. `pindexBest`. `nBestChainWork`.
/// `nChainWork`. `CBlockIndexWorkComparator`. Returns `true`. No `ConnectBlock`
/// or `DisconnectBlock`. See `chain::connect_best_block`. `vAttach`.
/// `pindexNewBest`. `pindexSwitch`.
pub fn apply_connect_best_block(
    reconstruction: &mut BlockIndexReconstruction,
    set_block_index_valid: &BTreeSet<Hash32>,
) -> bool {
    let pindex_best = reconstruction.pindex_best.clone();
    match connect_best_block_candidate(
        &reconstruction.map_block_index,
        set_block_index_valid,
        pindex_best.as_ref(),
        &reconstruction.n_best_chain_work,
    ) {
        ConnectBestBlockSelection::NoCandidate
        | ConnectBestBlockSelection::AlreadyBest(_)
        | ConnectBestBlockSelection::EqualWork(_) => true,
        ConnectBestBlockSelection::Candidate(pindex_new_best) => {
            let v_attach = connect_best_block_v_attach(
                &reconstruction.map_block_index,
                pindex_best.as_ref(),
                &pindex_new_best,
            );
            for pindex_switch in v_attach {
                apply_set_best_chain(reconstruction, &pindex_switch);
            }
            true
        }
    }
}

/// Original `CBlockTreeDB::WriteBlockIndex`. Original key `'b' + GetBlockHash`;
/// original `CDiskBlockIndex`. SQLite testing key `hash`, value raw original
/// `CDiskBlockIndex` serialization. No LevelDB.
pub struct SqliteDiskBlockIndexStore {
    conn: Connection,
}
impl SqliteDiskBlockIndexStore {
    pub fn open_in_memory() -> Result<Self, DiskIndexError> {
        let conn = Connection::open_in_memory()?;
        let store = Self { conn };
        store.init()?;
        Ok(store)
    }
    fn init(&self) -> Result<(), DiskIndexError> {
        self.conn.execute_batch("PRAGMA synchronous=FULL; CREATE TABLE IF NOT EXISTS disk_block_index(hash BLOB PRIMARY KEY NOT NULL CHECK(length(hash)=32),value BLOB NOT NULL); CREATE TABLE IF NOT EXISTS disk_block_index_meta(key TEXT PRIMARY KEY NOT NULL,value BLOB NOT NULL);")?;
        Ok(())
    }
    pub fn write_block_index(&mut self, index: &DiskBlockIndex) -> Result<(), DiskIndexError> {
        let hash = disk_block_index_get_hash(index);
        let value = serialize_disk_block_index(index)?;
        let tx = self.conn.transaction()?;
        tx.execute("INSERT INTO disk_block_index(hash,value) VALUES(?1,?2) ON CONFLICT(hash) DO UPDATE SET value=excluded.value",params![hash.0.as_slice(),value])?;
        tx.commit()?;
        Ok(())
    }
    /// Original `CBlockTreeDB::WriteBlockIndex(CDiskBlockIndex(pindex))`. Testing
    /// `ReconstructedBlockIndex`, original `CDiskBlockIndex(CBlockIndex*)`,
    /// original key `'b' + GetBlockHash`, original serialization.
    pub fn write_block_index_from_block_index(
        &mut self,
        pindex: &ReconstructedBlockIndex,
    ) -> Result<(), DiskIndexError> {
        let disk = disk_block_index_from_block_index(pindex);
        self.write_block_index(&disk)
    }
    /// Original `CBlockTreeDB::Flush`. Testing SQLite writes are committed in
    /// each transaction; `PRAGMA synchronous=FULL`. No separate write cache.
    /// No original LevelDB `Flush`, `CLevelDBBatch`, or disk-space reservation.
    pub fn flush(&mut self) -> Result<(), DiskIndexError> {
        Ok(())
    }
    /// Original `CBlockTreeDB::Sync`. Testing SQLite writes are already
    /// committed per transaction; `PRAGMA synchronous=FULL`. No original
    /// LevelDB sync or disk-space reservation.
    pub fn sync(&mut self) -> Result<(), DiskIndexError> {
        Ok(())
    }
    /// Original `CBlockTreeDB::Erase`, block-index key `'b' + GetBlockHash`;
    /// testing SQLite key `hash`. `Erase`. No original LevelDB key `b`, `R`, `F`,
    /// `I`, `l`, `f`, `t`, checkpoint keys, or batch erasure.
    pub fn erase_block_index(&mut self, hash: &Hash32) -> Result<(), DiskIndexError> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM disk_block_index WHERE hash=?1",
            params![hash.0.as_slice()],
        )?;
        tx.commit()?;
        Ok(())
    }
    /// Original `CBlockTreeDB::Erase`, flag key `std::pair<char,name>`. Original
    /// `F`, `F + CompactSize + name`, `txindex`; testing SQLite key `F...`.
    pub fn erase_flag(&mut self, name: &str) -> Result<(), DiskIndexError> {
        let key = flag_key(name);
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM disk_block_index_meta WHERE key=?1",
            params![key],
        )?;
        tx.commit()?;
        Ok(())
    }
    /// Original `CBlockTreeDB::Erase`, meta key `name`; testing SQLite key.
    /// Original `R`, `I`, `l`, `f`, checkpoint keys depending original key. Use
    /// `erase_flag` for original `F` keys.
    pub fn erase_meta(&mut self, name: &str) -> Result<(), DiskIndexError> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM disk_block_index_meta WHERE key=?1",
            params![name],
        )?;
        tx.commit()?;
        Ok(())
    }
    /// Original `CBlockTreeDB::ReadBestInvalidWork`. Original key `I`;
    /// original `CBigNum`, `nBestInvalidWork`. SQLite testing value is original
    /// serialized `CBigNum`; missing key reads zero.
    pub fn read_best_invalid_work(&self) -> Result<Option<Hash32>, DiskIndexError> {
        let raw: Option<Vec<u8>> = self
            .conn
            .query_row(
                "SELECT value FROM disk_block_index_meta WHERE key='I'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        match raw {
            Some(raw) => {
                let value = cbignum_deserialize_positive(&raw)?;
                Ok(Some(bigint_to_hash(&value)))
            }
            None => Ok(None),
        }
    }
    /// Original `CBlockTreeDB::WriteBestInvalidWork`. Original key `I`;
    /// original `CBigNum`, `nBestInvalidWork`. Original `CBigNum::Serialize`
    /// `getvch` + `CompactSize`. Input `nBestInvalidWork` numeric `uint256`.
    pub fn write_best_invalid_work(
        &mut self,
        n_best_invalid_work: &Hash32,
    ) -> Result<(), DiskIndexError> {
        let value = cbignum_serialize_positive(&hash_to_bigint(n_best_invalid_work));
        let tx = self.conn.transaction()?;
        tx.execute("INSERT INTO disk_block_index_meta(key,value) VALUES('I',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![value])?;
        tx.commit()?;
        Ok(())
    }

    /// Original `CBlockTreeDB::ReadReindexing`. Original key `R`, original value
    /// `'1'` written by `WriteReindexing`, `Exists('R')`, original return
    /// `true`; original `fReindexing` is ORed with `fReindex` in
    /// `LoadBlockIndexDB`. SQLite testing key `R`. `name`, `F`, `'0'`, `'1'`.
    pub fn read_reindexing(&self, f_reindexing: &mut bool) -> Result<bool, DiskIndexError> {
        let raw: Option<Vec<u8>> = self
            .conn
            .query_row(
                "SELECT value FROM disk_block_index_meta WHERE key='R'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        *f_reindexing = *f_reindexing || raw.is_some();
        Ok(true)
    }
    /// Original `CBlockTreeDB::WriteReindexing`. Original key `R`, value `'1'`
    /// (`char`, byte `0x31`); `Erase('R')` when false. Original key `F`, value
    /// `'1'` / `'0'`, `name`, `fTxIndex`, `txindex`. SQLite testing key `R`.
    pub fn write_reindexing(&mut self, f_reindexing: bool) -> Result<(), DiskIndexError> {
        let tx = self.conn.transaction()?;
        if f_reindexing {
            tx.execute("INSERT INTO disk_block_index_meta(key,value) VALUES('R',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![vec![b'1']])?;
        } else {
            tx.execute("DELETE FROM disk_block_index_meta WHERE key='R'", [])?;
        }
        tx.commit()?;
        Ok(())
    }
    /// Original `CBlockTreeDB::ReadFlag`. Original key `F`, `name`, value `'1'`
    /// or `'0'`, output `fValue = ch == '1'`, return whether key was read.
    /// Original `std::pair<char,name>`, key `F` + `CompactSize(name.len())` +
    /// original `name`, not testing `F:name`. `fValue`.
    pub fn read_flag(&self, name: &str) -> Result<Option<bool>, DiskIndexError> {
        let key = flag_key(name);
        let raw: Option<Vec<u8>> = self
            .conn
            .query_row(
                "SELECT value FROM disk_block_index_meta WHERE key=?1",
                params![key],
                |r| r.get(0),
            )
            .optional()?;
        match raw {
            Some(raw) => Ok(Some(raw.first().copied() == Some(b'1'))),
            None => Ok(None),
        }
    }
    /// Original `CBlockTreeDB::WriteFlag`. Original key `F`, `name`, value
    /// `'1'` if `fValue`, else `'0'`. `fValue`, `name`, `fTxIndex`, `txindex`.
    pub fn write_flag(&mut self, name: &str, f_value: bool) -> Result<(), DiskIndexError> {
        let key = flag_key(name);
        let value = vec![if f_value { b'1' } else { b'0' }];
        let tx = self.conn.transaction()?;
        tx.execute("INSERT INTO disk_block_index_meta(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,value])?;
        tx.commit()?;
        Ok(())
    }

    pub fn read_block_index(
        &self,
        hash: &Hash32,
    ) -> Result<Option<DiskBlockIndex>, DiskIndexError> {
        let raw: Option<Vec<u8>> = self
            .conn
            .query_row(
                "SELECT value FROM disk_block_index WHERE hash=?1",
                params![hash.0.as_slice()],
                |r| r.get(0),
            )
            .optional()?;
        match raw {
            Some(raw) => Ok(Some(deserialize_disk_block_index(&raw)?)),
            None => Ok(None),
        }
    }
    pub fn load_block_index_guts(&self) -> Result<Vec<DiskBlockIndex>, DiskIndexError> {
        let mut out = Vec::new();
        let mut stmt = self.conn.prepare("SELECT value FROM disk_block_index")?;
        for row in stmt.query_map([], |r| r.get::<_, Vec<u8>>(0))? {
            let raw = row?;
            out.push(deserialize_disk_block_index(&raw)?);
        }
        Ok(out)
    }
}

/// Original `InsertBlockIndex`. `hash==0` returns `None`; otherwise insert a
/// placeholder `CBlockIndex` if absent. Returns key.
fn insert_block_index(
    map: &mut BTreeMap<Hash32, ReconstructedBlockIndex>,
    hash: Hash32,
) -> Option<Hash32> {
    if hash == Hash32::ZERO {
        return None;
    }
    map.entry(hash.clone())
        .or_insert_with(|| ReconstructedBlockIndex::placeholder(hash.clone()));
    Some(hash)
}

/// Original `CBlockTreeDB::LoadBlockIndexGuts` + `LoadBlockIndexDB`.
pub fn reconstruct_block_index(
    disk_indexes: &[DiskBlockIndex],
    pindex_best_hash: Option<Hash32>,
) -> Result<BlockIndexReconstruction, DiskIndexError> {
    let mut map = BTreeMap::new();
    let mut pindex_genesis_block = None;
    for diskindex in disk_indexes {
        let hash = disk_block_index_get_hash(diskindex);
        let key = insert_block_index(&mut map, hash.clone())
            .ok_or_else(|| DiskIndexError::Reconstruction("zero current hash".into()))?;
        let pprev = if diskindex.hash_prev == Hash32::ZERO {
            None
        } else {
            insert_block_index(&mut map, diskindex.hash_prev.clone())
        };
        let entry = map.get_mut(&key).unwrap();
        entry.hash_block = hash.clone();
        entry.phash_block = hash.clone();
        entry.pprev = pprev;
        entry.hash_prev = if diskindex.hash_prev == Hash32::ZERO {
            None
        } else {
            Some(diskindex.hash_prev.clone())
        };
        entry.n_height = diskindex.n_height;
        entry.n_file = diskindex.n_file;
        entry.n_data_pos = diskindex.n_data_pos;
        entry.n_undo_pos = diskindex.n_undo_pos;
        entry.n_version = diskindex.header.version;
        entry.hash_merkle_root = diskindex.header.merkle_root.clone();
        entry.n_time = diskindex.header.time;
        entry.n_bits = diskindex.header.bits;
        entry.n_nonce = diskindex.header.nonce;
        entry.n_status = diskindex.n_status;
        entry.n_tx = diskindex.n_tx;
        entry.n_mint = diskindex.n_mint;
        entry.n_money_supply = diskindex.n_money_supply;
        entry.n_flags = diskindex.n_flags;
        entry.n_stake_modifier = diskindex.n_stake_modifier;
        entry.hash_proof = diskindex.hash_proof.clone();
        entry.prevout_stake = diskindex.prevout_stake.clone();
        entry.n_stake_time = diskindex.n_stake_time;
        // Original `LoadBlockIndexGuts`: `if (!pindexNew->CheckIndex()) return error(...)`.
        // Our `check_index` always returns true, matching original (Scrypt check commented out).
        if !entry.check_index() {
            return Err(DiskIndexError::Reconstruction("CheckIndex failed".into()));
        }
        if pindex_genesis_block.is_none() && hash == genesis_hash() {
            pindex_genesis_block = Some(hash);
        }
    }
    let mut ordered_keys = map.keys().cloned().collect::<Vec<_>>();
    ordered_keys.sort_by_key(|hash| (map[hash].n_height, hash.clone()));
    let mut chain_work = BTreeMap::<Hash32, BigInt>::new();
    let mut chain_tx = BTreeMap::<Hash32, u32>::new();
    let mut checksums = BTreeMap::<Hash32, u32>::new();
    let mut set_block_index_valid = BTreeSet::new();
    let mut set_stake_seen = BTreeSet::new();
    for key in ordered_keys {
        let (
            n_height,
            n_bits,
            n_tx,
            n_flags,
            n_stake_modifier,
            hash_proof,
            n_status,
            pprev,
            n_mint,
            n_money_supply,
            prevout_stake,
            n_stake_time,
            hash_block,
        ) = {
            let p = &map[&key];
            (
                p.n_height,
                p.n_bits,
                p.n_tx,
                p.n_flags,
                p.n_stake_modifier,
                p.hash_proof.clone(),
                p.n_status,
                p.pprev.clone(),
                p.n_mint,
                p.n_money_supply,
                p.prevout_stake.clone(),
                p.n_stake_time,
                p.hash_block.clone(),
            )
        };
        let _ = (n_mint, n_money_supply);
        let prev_chain_work = pprev
            .as_ref()
            .and_then(|p| chain_work.get(p).cloned())
            .unwrap_or_else(BigInt::zero);
        let prev_chain_tx = pprev
            .as_ref()
            .and_then(|p| chain_tx.get(p).copied())
            .unwrap_or(0);
        let prev_checksum = pprev.as_ref().and_then(|p| checksums.get(p).copied());
        let n_chain_work = prev_chain_work + get_block_work(n_bits);
        let n_chain_tx = prev_chain_tx + n_tx;
        let n_stake_modifier_checksum = get_stake_modifier_checksum(
            prev_checksum,
            n_flags,
            n_flags & BLOCK_PROOF_OF_STAKE != 0,
            &hash_proof,
            n_stake_modifier,
        );
        let n_chain_work_hash = bigint_to_hash_mod_256(&n_chain_work);
        let checkpoint_ok = crate::checkpoint::check_stake_modifier_checkpoint(
            n_height,
            n_stake_modifier_checksum as u64,
        );
        if !checkpoint_ok {
            return Err(DiskIndexError::Reconstruction(format!(
                "stake modifier checkpoint failed at height {n_height}"
            )));
        }
        if (n_status & BLOCK_VALID_MASK) >= BLOCK_VALID_TRANSACTIONS
            && (n_status & BLOCK_FAILED_MASK) == 0
        {
            set_block_index_valid.insert(key.clone());
        }
        if n_flags & BLOCK_PROOF_OF_STAKE != 0 {
            set_stake_seen.insert((prevout_stake.clone(), n_stake_time));
        }
        chain_work.insert(key.clone(), n_chain_work);
        chain_tx.insert(key.clone(), n_chain_tx);
        checksums.insert(key.clone(), n_stake_modifier_checksum);
        let p = map.get_mut(&key).unwrap();
        p.n_chain_work = n_chain_work_hash;
        p.n_chain_tx = n_chain_tx;
        p.n_stake_modifier_checksum = n_stake_modifier_checksum;
        let _ = hash_block;
    }
    let mut pindex_best = None;
    let mut hash_best_chain = None;
    let mut n_best_height = 0;
    let mut n_best_chain_work = Hash32::ZERO;
    if let Some(best_hash) = pindex_best_hash {
        if map.contains_key(&best_hash) {
            hash_best_chain = Some(best_hash.clone());
            pindex_best = Some(best_hash.clone());
            if let Some(best) = map.get(&best_hash) {
                n_best_height = best.n_height;
                n_best_chain_work = best.n_chain_work.clone();
            }
            let mut current = Some(best_hash.clone());
            while let Some(hash) = current {
                let pprev = map.get(&hash).and_then(|p| p.pprev.clone());
                if let Some(prev_hash) = pprev.clone() {
                    if let Some(prev) = map.get_mut(&prev_hash) {
                        prev.pnext = Some(hash.clone());
                    }
                }
                if pprev.is_none() {
                    break;
                }
                current = pprev;
            }
        }
    }
    Ok(BlockIndexReconstruction {
        map_block_index: map,
        set_block_index_valid,
        set_stake_seen,
        pindex_genesis_block,
        pindex_best,
        hash_best_chain,
        n_best_height,
        n_best_chain_work,
        pindex_slow: None,
    })
}

pub const N_MEDIAN_TIME_SPAN: i32 = 11; // original `CBlockIndex::nMedianTimeSpan`

impl ReconstructedBlockIndex {
    /// Original `CBlockIndex::GetBlockPos`. `nFile`, `nDataPos`, `nPos`,
    /// `nStatus & BLOCK_HAVE_DATA`; returns null `CDiskBlockPos` if no data.
    pub fn get_block_pos(&self) -> DiskBlockPos {
        if self.n_status & BLOCK_HAVE_DATA != 0 {
            DiskBlockPos::new(self.n_file, self.n_data_pos)
        } else {
            DiskBlockPos::default()
        }
    }
    /// Original `CBlockIndex::GetUndoPos`. `nFile`, `nUndoPos`, `nPos`,
    /// `nStatus & BLOCK_HAVE_UNDO`; returns null `CDiskBlockPos` if no undo.
    pub fn get_undo_pos(&self) -> DiskBlockPos {
        if self.n_status & BLOCK_HAVE_UNDO != 0 {
            DiskBlockPos::new(self.n_file, self.n_undo_pos)
        } else {
            DiskBlockPos::default()
        }
    }
    pub fn get_block_time(&self) -> i64 {
        self.n_time as i64
    }
    pub fn is_proof_of_work(&self) -> bool {
        self.n_flags & BLOCK_PROOF_OF_STAKE == 0
    }
    pub fn is_proof_of_stake(&self) -> bool {
        self.n_flags & BLOCK_PROOF_OF_STAKE != 0
    }
    pub fn set_proof_of_stake(&mut self) {
        self.n_flags |= BLOCK_PROOF_OF_STAKE;
    }
    pub fn get_stake_entropy_bit(&self) -> u32 {
        (self.n_flags & BLOCK_STAKE_ENTROPY) >> 1
    }
    /// Original `SetStakeEntropyBit`; rejects `nEntropyBit > 1`. Original
    /// `nFlags |= (nEntropyBit ? BLOCK_STAKE_ENTROPY : 0)`, which does not
    /// clear `BLOCK_STAKE_ENTROPY` when passed `0`.
    pub fn set_stake_entropy_bit(&mut self, n_entropy_bit: u32) -> bool {
        if n_entropy_bit > 1 {
            return false;
        }
        if n_entropy_bit == 1 {
            self.n_flags |= BLOCK_STAKE_ENTROPY;
        }
        true
    }
    pub fn generated_stake_modifier(&self) -> bool {
        self.n_flags & BLOCK_STAKE_MODIFIER != 0
    }
    /// Original `SetStakeModifier`; `nStakeModifier`; `BLOCK_STAKE_MODIFIER`
    /// is ORed when `fGeneratedStakeModifier`, not cleared when false.
    pub fn set_stake_modifier(&mut self, n_modifier: u64, f_generated_stake_modifier: bool) {
        self.n_stake_modifier = n_modifier;
        if f_generated_stake_modifier {
            self.n_flags |= BLOCK_STAKE_MODIFIER;
        }
    }
    /// Original `IsInMainChain`: `pnext || this==pindexBest`.
    pub fn is_in_main_chain(&self, pindex_best: Option<&Hash32>) -> bool {
        self.pnext.is_some() || pindex_best == Some(&self.hash_block)
    }
    /// Original `GetBlockWork`. `nBits`. Verified `CBigNum`, `nChainWork`.
    pub fn get_block_work(&self) -> BigInt {
        get_block_work(self.n_bits)
    }
}

/// Original `CBlockIndex::GetMedianTimePast`. Last `nMedianTimeSpan` blocks
/// including current, `nTime`, `pprev`, sorted, median. `pindex==NULL` stops.
pub fn get_median_time_past(
    map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
    start: &Hash32,
) -> i64 {
    let mut pindex = Some(start.clone());
    let mut pmedian = Vec::new();
    let mut i = 0;
    while let Some(hash) = pindex {
        if i >= N_MEDIAN_TIME_SPAN {
            break;
        }
        let Some(block) = map_block_index.get(&hash) else {
            break;
        };
        pmedian.push(block.n_time);
        pindex = block.pprev.clone();
        i += 1;
    }
    pmedian.sort();
    if pmedian.is_empty() {
        0
    } else {
        pmedian[pmedian.len() / 2] as i64
    }
}
// Original uses `pbegin[(pend-pbegin)/2]`; adjust empty + count carefully in test.

/// Original `CBlockIndex::GetMedianTime`. Walk `nMedianTimeSpan/2` `pnext`
/// links; if `pnext==NULL`, return current `GetBlockTime`; else
/// `GetMedianTimePast`. `nMedianTimeSpan=11`.
pub fn get_median_time(
    map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
    start: &Hash32,
) -> i64 {
    let mut pindex = start.clone();
    for _ in 0..(N_MEDIAN_TIME_SPAN / 2) {
        let Some(block) = map_block_index.get(&pindex) else {
            return 0;
        };
        match block.pnext.clone() {
            Some(next) => pindex = next,
            None => return block.get_block_time(),
        }
    }
    get_median_time_past(map_block_index, &pindex)
}

/// Original `CBlockIndex::IsSuperMajority`. Scan at most `n_to_check` blocks
/// including `pstart`, walking `pprev`, counting original `nVersion >=
/// min_version`. Stop once `n_found == n_required`; stop on `pstart == NULL`;
/// return `n_found >= n_required`. Original unsigned `nRequired`, `nToCheck`;
/// `nRequired=0` returns true; `nToCheck=0` returns true only when no blocks are
/// required. `min_version`, `nVersion`, `nRequired`, `nToCheck`.
pub fn is_super_majority(
    map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
    min_version: i32,
    pstart: Option<&Hash32>,
    n_required: u32,
    n_to_check: u32,
) -> bool {
    let mut n_found = 0u32;
    let mut current = pstart.cloned();
    let mut i = 0u32;
    while i < n_to_check && n_found < n_required {
        let Some(hash) = current else {
            break;
        };
        let Some(block) = map_block_index.get(&hash) else {
            break;
        };
        if block.n_version >= min_version {
            n_found += 1;
        }
        current = block.pprev.clone();
        i += 1;
    }
    n_found >= n_required
}

/// Original `LoadBlockIndexDB` reindex + transaction-index flag restoration.
/// `fReindexing`, `fReindex`, `fTxIndex`, `txindex`. Original `ReadReindexing`
/// returns `true`, `fReindexing` read from key `R`, `fReindex |= fReindexing`.
/// `ReadFlag("txindex",fTxIndex)` leaves `fTxIndex` unchanged if key `F` +
/// `txindex` is missing; if present, output `fValue = ch == '1'`.
pub fn load_block_index_db_flags(
    store: &SqliteDiskBlockIndexStore,
    f_reindex: &mut bool,
    f_tx_index: &mut bool,
) -> Result<(), DiskIndexError> {
    let mut f_reindexing = false;
    store.read_reindexing(&mut f_reindexing)?;
    *f_reindex |= f_reindexing;
    if let Some(f_value) = store.read_flag("txindex")? {
        *f_tx_index = f_value;
    }
    Ok(())
}

/// Original `LoadBlockIndexDB` best-chain restoration. `pindexBest` comes from
/// `pcoinsTip->GetBestBlock`; if null return leaving `hashBestChain`,
/// `nBestHeight`, `nBestChainWork`, `pindexBest`, `pnext`, `hashBestChain`
/// restoration disabled. `pindexBest`, `pprev`, `pnext`, `nHeight`, `nChainWork`,
/// `nChainTx`, `nBestHeight`, `nBestChainWork`, `nBestChainWork`, `hashBestChain`,
/// `nBestHeight`, `nChainWork`, `nBestInvalidWork`, `nBestChainWork`. Original
/// `pindexGenesisBlock`, `pindexSlow`, `pblockindexFBBHLast`, `nBestInvalidWork`
/// separately restored. `nBestHeight`, `nBestChainWork`, `hashBestChain`.
pub fn restore_best_chain_state(
    reconstruction: &mut BlockIndexReconstruction,
    pindex_best: Option<Hash32>,
) {
    let Some(best_hash) = pindex_best else {
        return;
    };
    if !reconstruction.map_block_index.contains_key(&best_hash) {
        return;
    }
    reconstruction.pindex_best = Some(best_hash.clone());
    reconstruction.hash_best_chain = Some(best_hash.clone());
    if let Some(best) = reconstruction.map_block_index.get(&best_hash) {
        reconstruction.n_best_height = best.n_height;
        reconstruction.n_best_chain_work = best.n_chain_work.clone();
    }
    let mut current = Some(best_hash.clone());
    while let Some(hash) = current {
        let pprev = reconstruction
            .map_block_index
            .get(&hash)
            .and_then(|p| p.pprev.clone());
        if let Some(prev_hash) = pprev.clone() {
            if let Some(prev) = reconstruction.map_block_index.get_mut(&prev_hash) {
                prev.pnext = Some(hash.clone());
            }
        }
        if pprev.is_none() {
            break;
        }
        current = pprev;
    }
}

/// Original `LoadBlockIndexDB` composed restore, in original order:
/// `LoadBlockIndexGuts` + sorted-height chainwork/checksum/valid-set
/// (in [`reconstruct_block_index`]) -> block-file info (`ReadLastBlockFile` +
/// `ReadBlockFileInfo`, absent keys leave caller values) ->
/// `ReadBestInvalidWork` (absent = 0) -> reindexing/txindex flags ->
/// `pcoinsTip->GetBestBlock()` best-chain restoration. Testing SQLite only.
pub struct LoadBlockIndexDbOutcome {
    pub reconstruction: BlockIndexReconstruction,
    pub f_reindex: bool,
    pub f_tx_index: bool,
    pub n_best_invalid_work: Hash32,
}
pub fn load_block_index_db(
    disk_store: &SqliteDiskBlockIndexStore,
    block_file_store: Option<&crate::sqlite_block_file_info::SqliteBlockFileInfoStore>,
    coins_best_block: Option<Hash32>,
    mut f_reindex: bool,
    mut f_tx_index: bool,
    n_last_block_file: &mut i32,
    info_last_block_file: &mut BlockFileInfo,
) -> Result<LoadBlockIndexDbOutcome, DiskIndexError> {
    let disk_indexes = disk_store.load_block_index_guts()?;
    let mut reconstruction = reconstruct_block_index(&disk_indexes, coins_best_block.clone())?;

    if let Some(store) = block_file_store {
        crate::sqlite_block_file_info::restore_block_file_info(
            store,
            n_last_block_file,
            info_last_block_file,
        )
        .map_err(|e| DiskIndexError::Reconstruction(format!("ReadBlockFileInfo: {e:?}")))?;
    }

    let n_best_invalid_work = read_best_invalid_work_or_zero(disk_store)?;
    load_block_index_db_flags(disk_store, &mut f_reindex, &mut f_tx_index)?;
    restore_best_chain_state(&mut reconstruction, coins_best_block);

    Ok(LoadBlockIndexDbOutcome {
        reconstruction,
        f_reindex,
        f_tx_index,
        n_best_invalid_work,
    })
}

/// Original `UnloadBlockIndex`: clear `mapBlockIndex` + `setBlockIndexValid`,
/// null genesis/best/hash-best, zero `nBestHeight`/`nBestChainWork`/
/// `nBestInvalidWork`. Original leaves `setStakeSeen` and
/// `pblockindexFBBHLast` untouched.
pub fn unload_block_index(
    reconstruction: &mut BlockIndexReconstruction,
    n_best_invalid_work: &mut Hash32,
) {
    reconstruction.map_block_index.clear();
    reconstruction.set_block_index_valid.clear();
    reconstruction.pindex_genesis_block = None;
    reconstruction.n_best_height = 0;
    reconstruction.n_best_chain_work = Hash32::ZERO;
    *n_best_invalid_work = Hash32::ZERO;
    reconstruction.hash_best_chain = None;
    reconstruction.pindex_best = None;
}

/// Original `nBestInvalidWork`, OK if it doesn't exist. Original key `I`,
/// `CBigNum`, `nBestInvalidWork`, `nBestChainWork`, `nBestHeight`,
/// `nBestChainWork`, `hashBestChain`, `nChainWork`, `nChainTx`. `CBigNum`
/// `getuint256`, original missing key reads `nBestInvalidWork=0`.
pub fn read_best_invalid_work_or_zero(
    store: &SqliteDiskBlockIndexStore,
) -> Result<Hash32, DiskIndexError> {
    Ok(store.read_best_invalid_work()?.unwrap_or(Hash32::ZERO))
}

#[cfg(test)]
mod original_blocktree_key_value_tests {
    use super::*;

    #[test]
    fn original_reindexing_and_flag_keys_and_values() {
        let mut db = SqliteDiskBlockIndexStore::open_in_memory().unwrap();

        db.write_reindexing(true).unwrap();
        let value: Vec<u8> = db
            .conn
            .query_row(
                "SELECT value FROM disk_block_index_meta WHERE key='R'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(value, b"1".to_vec()); // original `R key=52 value=31`; key `R`
        db.write_reindexing(false).unwrap();
        let exists: bool = db
            .conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM disk_block_index_meta WHERE key='R')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(!exists); // original `R` erased when false

        db.write_flag("txindex", true).unwrap();
        let key = flag_key("txindex");
        assert_eq!(key, vec![b'F', 7, b't', b'x', b'i', b'n', b'd', b'e', b'x']);
        assert_eq!(
            key.iter().map(|b| format!("{b:02x}")).collect::<String>(),
            "46077478696e646578"
        ); // original `F key=...`
        let db_value: Vec<u8> = db
            .conn
            .query_row(
                "SELECT value FROM disk_block_index_meta WHERE key=?1",
                params![key],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(db_value, b"1".to_vec()); // original `F` + `'1'`; key `F key=...`

        db.write_flag("txindex", false).unwrap();
        let db_value: Vec<u8> = db
            .conn
            .query_row(
                "SELECT value FROM disk_block_index_meta WHERE key=?1",
                params![key],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(db_value, b"0".to_vec()); // original `F` + `'0'`
    }
}
