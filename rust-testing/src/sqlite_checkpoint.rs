//! Atomic SQLite synchronized-checkpoint testing. Fresh testing databases only.
//! Checkpoint keys are injected generated keys in tests; no original checkpoint
//! key, canonical checkpoint message, or original `txleveldb` data is used.

use std::collections::BTreeMap;

use rusqlite::{params, Connection, OptionalExtension};

use crate::checkpoint_message::{
    CheckpointBlockIndex, SyncCheckpoint, UnsignedSyncCheckpoint, CP_ADVISORY, CP_PERMISSIVE,
    CP_STRICT,
};
use crate::serialize::{Hash32, SerializeError};

pub const STRICT: u32 = CP_STRICT;
pub const ADVISORY: u32 = CP_ADVISORY;
pub const PERMISSIVE: u32 = CP_PERMISSIVE;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CheckpointMode {
    #[default]
    Strict,
    Advisory,
    Permissive,
}
pub type CheckpointsMode = CheckpointMode;
impl CheckpointMode {
    pub fn original_number(self) -> u32 {
        match self {
            Self::Strict => STRICT,
            Self::Advisory => ADVISORY,
            Self::Permissive => PERMISSIVE,
        }
    }
    pub fn original_name(self) -> &'static str {
        match self {
            Self::Strict => "strict",
            Self::Advisory => "advisory",
            Self::Permissive => "permissive",
        }
    }
    pub fn from_original_name(value: &str) -> Self {
        match value {
            "advisory" => Self::Advisory,
            "permissive" => Self::Permissive,
            _ => Self::Strict,
        }
    }
    pub fn from_original_number(value: u32) -> Self {
        match value {
            ADVISORY => Self::Advisory,
            PERMISSIVE => Self::Permissive,
            _ => Self::Strict,
        }
    }
}

#[derive(Debug)]
pub enum SqliteCheckpointError {
    Db(rusqlite::Error),
    Serialize(SerializeError),
    InjectedWriteFailure,
}
impl From<rusqlite::Error> for SqliteCheckpointError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Db(e)
    }
}
impl From<SerializeError> for SqliteCheckpointError {
    fn from(e: SerializeError) -> Self {
        Self::Serialize(e)
    }
}

/// Original `ValidateSyncCheckpoint`, plus explicit access to original
/// `hashInvalidCheckpoint` side effects. Returns true only for a **new**
/// descendant checkpoint. Older checkpoint `false` results do not imply
/// conflict. Missing blocks return false. Success doesn't clear
/// `hashInvalidCheckpoint`, matching original.
pub fn validate_sync_checkpoint_tracking_invalid(
    chain: &[CheckpointBlockIndex],
    hash_sync_checkpoint: &Hash32,
    hash_checkpoint: &Hash32,
    hash_invalid_checkpoint: &mut Hash32,
) -> bool {
    let Some(pindex_sync_id) = chain.iter().position(|b| &b.hash == hash_sync_checkpoint) else {
        return false;
    };
    let Some(pindex_checkpoint_recv_id) = chain.iter().position(|b| &b.hash == hash_checkpoint)
    else {
        return false;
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
        let Some(id) = current else {
            return false;
        };
        if chain[id].hash != *hash_checkpoint {
            *hash_invalid_checkpoint = hash_checkpoint.clone();
            return false;
        }
        return false;
    }
    let mut current = Some(pindex_checkpoint_recv_id);
    while let Some(id) = current {
        let pindex = &chain[id];
        if pindex.n_height <= pindex_sync.n_height {
            break;
        }
        current = pindex.prev;
    }
    let Some(id) = current else {
        return false;
    };
    if chain[id].hash != *hash_sync_checkpoint {
        *hash_invalid_checkpoint = hash_checkpoint.clone();
        return false;
    }
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckpointFailure {
    BeforeCommit,
}

pub struct SqliteCheckpointStore {
    conn: Connection,
}

impl SqliteCheckpointStore {
    pub fn open_in_memory(initial_checkpoint: Hash32) -> Result<Self, SqliteCheckpointError> {
        let conn = Connection::open_in_memory()?;
        let mut store = Self { conn };
        store.init()?;
        store.set_initial(initial_checkpoint)?;
        Ok(store)
    }
    fn init(&self) -> Result<(), SqliteCheckpointError> {
        self.conn.execute_batch("PRAGMA synchronous=FULL; CREATE TABLE IF NOT EXISTS checkpoint_meta(key TEXT PRIMARY KEY NOT NULL,value BLOB NOT NULL);")?;
        Ok(())
    }
    fn set_initial(&mut self, initial_checkpoint: Hash32) -> Result<(), SqliteCheckpointError> {
        let tx = self.conn.transaction()?;
        set_meta_tx(&tx, "hashSyncCheckpoint", initial_checkpoint.0.as_slice())?;
        set_meta_tx(
            &tx,
            "checkpointMessage",
            &SyncCheckpoint::set_null().serialize(),
        )?;
        set_meta_tx(&tx, "hashPendingCheckpoint", Hash32::ZERO.0.as_slice())?;
        set_meta_tx(
            &tx,
            "checkpointMessagePending",
            &SyncCheckpoint::set_null().serialize(),
        )?;
        set_meta_tx(&tx, "hashInvalidCheckpoint", Hash32::ZERO.0.as_slice())?;
        set_meta_tx(
            &tx,
            "checkpointMode",
            &CheckpointMode::Strict.original_number().to_le_bytes(),
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn hash_sync_checkpoint(&self) -> Result<Hash32, SqliteCheckpointError> {
        hash_meta(&self.conn, "hashSyncCheckpoint")
    }
    pub fn checkpoint_message(&self) -> Result<SyncCheckpoint, SqliteCheckpointError> {
        checkpoint_meta(&self.conn, "checkpointMessage")
    }
    pub fn hash_pending_checkpoint(&self) -> Result<Hash32, SqliteCheckpointError> {
        hash_meta(&self.conn, "hashPendingCheckpoint")
    }
    pub fn checkpoint_message_pending(&self) -> Result<SyncCheckpoint, SqliteCheckpointError> {
        checkpoint_meta(&self.conn, "checkpointMessagePending")
    }
    pub fn hash_invalid_checkpoint(&self) -> Result<Hash32, SqliteCheckpointError> {
        hash_meta(&self.conn, "hashInvalidCheckpoint")
    }
    pub fn checkpoint_mode(&self) -> Result<CheckpointMode, SqliteCheckpointError> {
        let raw = meta_conn(&self.conn, "checkpointMode")?.ok_or(SerializeError::Overflow)?;
        let array: [u8; 4] = raw.try_into().map_err(|_| SerializeError::Overflow)?;
        Ok(CheckpointMode::from_original_number(u32::from_le_bytes(
            array,
        )))
    }
    pub fn set_checkpoint_mode(
        &mut self,
        mode: CheckpointMode,
    ) -> Result<(), SqliteCheckpointError> {
        let tx = self.conn.transaction()?;
        set_meta_tx(&tx, "checkpointMode", &mode.original_number().to_le_bytes())?;
        tx.commit()?;
        Ok(())
    }

    /// Original `Checkpoints::WriteSyncCheckpoint`. SQLite `TxnBegin`,
    /// conditional update, `TxnCommit` / `TxnAbort`; original in-memory
    /// `hashSyncCheckpoint` is changed only after successful commit. `INSERT OR
    /// REPLACE`, not checkpoint mutation, happens inside transaction.
    pub fn write_sync_checkpoint(
        &mut self,
        hash_checkpoint: &Hash32,
    ) -> Result<(), SqliteCheckpointError> {
        self.write_sync_checkpoint_injected(hash_checkpoint, None)
    }
    pub fn write_sync_checkpoint_injected(
        &mut self,
        hash_checkpoint: &Hash32,
        injected_failure: Option<CheckpointFailure>,
    ) -> Result<(), SqliteCheckpointError> {
        let tx = self.conn.transaction()?;
        set_meta_tx(&tx, "hashSyncCheckpoint", hash_checkpoint.0.as_slice())?;
        if injected_failure == Some(CheckpointFailure::BeforeCommit) {
            return Err(SqliteCheckpointError::InjectedWriteFailure);
        }
        tx.commit()?;
        Ok(())
    }

    /// Original `CSyncCheckpoint::ProcessSyncCheckpoint`, generated-key
    /// verification injected. `set_best_chain` represents original
    /// `SetBestChain(state,pindexCheckpoint)`, called only if checkpoint
    /// exists and `!pindexCheckpoint->IsInMainChain`. `pfrom` relay omitted.
    pub fn process_sync_checkpoint<F>(
        &mut self,
        checkpoint: &SyncCheckpoint,
        pubkey: &[u8],
        chain: &[CheckpointBlockIndex],
        set_best_chain: F,
    ) -> Result<bool, SqliteCheckpointError>
    where
        F: FnOnce(&Hash32) -> bool,
    {
        self.process_sync_checkpoint_injected(checkpoint, pubkey, chain, set_best_chain, None)
    }
    pub fn process_sync_checkpoint_injected<F>(
        &mut self,
        checkpoint: &SyncCheckpoint,
        pubkey: &[u8],
        chain: &[CheckpointBlockIndex],
        set_best_chain: F,
        injected_failure: Option<CheckpointFailure>,
    ) -> Result<bool, SqliteCheckpointError>
    where
        F: FnOnce(&Hash32) -> bool,
    {
        let Some(unsigned) = checkpoint.check_signature_and_extract(pubkey) else {
            return Ok(false);
        };
        let hash_checkpoint = unsigned.hash_checkpoint;
        let Some(pindex_checkpoint_id) = chain.iter().position(|b| b.hash == hash_checkpoint)
        else {
            let tx = self.conn.transaction()?;
            set_meta_tx(&tx, "hashPendingCheckpoint", hash_checkpoint.0.as_slice())?;
            set_meta_tx(&tx, "checkpointMessagePending", &checkpoint.serialize())?;
            tx.commit()?;
            return Ok(false);
        };
        let hash_sync = self.hash_sync_checkpoint()?;
        let mut hash_invalid = self.hash_invalid_checkpoint()?;
        let valid = validate_sync_checkpoint_tracking_invalid(
            chain,
            &hash_sync,
            &hash_checkpoint,
            &mut hash_invalid,
        );

        if hash_invalid != self.hash_invalid_checkpoint()? {
            let tx = self.conn.transaction()?;
            set_meta_tx(&tx, "hashInvalidCheckpoint", hash_invalid.0.as_slice())?;
            tx.commit()?;
        }

        if !valid {
            return Ok(false);
        }
        let needs_set_best_chain = !chain[pindex_checkpoint_id].on_main_chain;
        if needs_set_best_chain {
            if !set_best_chain(&hash_checkpoint) {
                let tx = self.conn.transaction()?;
                set_meta_tx(&tx, "hashInvalidCheckpoint", hash_checkpoint.0.as_slice())?;
                tx.commit()?;
                return Ok(false);
            }
        } else { /* FnOnce closure need not run. */
        }
        // `write_sync_checkpoint` preserves checkpoint disk transaction; in
        // process checkpoint original also commits checkpoint message + pending
        // clearing only after successful `WriteSyncCheckpoint`. We persist
        // checkpoint + message + pending atomically in testing SQLite.
        let tx = self.conn.transaction()?;
        set_meta_tx(&tx, "hashSyncCheckpoint", hash_checkpoint.0.as_slice())?;
        set_meta_tx(&tx, "checkpointMessage", &checkpoint.serialize())?;
        set_meta_tx(&tx, "hashPendingCheckpoint", Hash32::ZERO.0.as_slice())?;
        set_meta_tx(
            &tx,
            "checkpointMessagePending",
            &SyncCheckpoint::set_null().serialize(),
        )?;
        if injected_failure == Some(CheckpointFailure::BeforeCommit) {
            return Err(SqliteCheckpointError::InjectedWriteFailure);
        }
        tx.commit()?;
        Ok(true)
    }

    /// Original `Checkpoints::AcceptPendingSyncCheckpoint`. `set_best_chain`
    /// runs first if needed, matching original; checkpoint + message + pending
    /// clearing in testing SQLite are atomic. Original disk `SetBestChain`
    /// atomicity is separate and not claimed.
    pub fn accept_pending_sync_checkpoint<F>(
        &mut self,
        chain: &[CheckpointBlockIndex],
        set_best_chain: F,
    ) -> Result<bool, SqliteCheckpointError>
    where
        F: FnOnce(&Hash32) -> bool,
    {
        self.accept_pending_sync_checkpoint_injected(chain, set_best_chain, None)
    }
    pub fn accept_pending_sync_checkpoint_injected<F>(
        &mut self,
        chain: &[CheckpointBlockIndex],
        set_best_chain: F,
        injected_failure: Option<CheckpointFailure>,
    ) -> Result<bool, SqliteCheckpointError>
    where
        F: FnOnce(&Hash32) -> bool,
    {
        let hash_pending = self.hash_pending_checkpoint()?;
        if hash_pending == Hash32::ZERO {
            return Ok(false);
        }
        let Some(pindex_checkpoint_id) = chain.iter().position(|b| b.hash == hash_pending) else {
            return Ok(false);
        };
        let hash_sync = self.hash_sync_checkpoint()?;
        let mut hash_invalid = self.hash_invalid_checkpoint()?;
        let valid = validate_sync_checkpoint_tracking_invalid(
            chain,
            &hash_sync,
            &hash_pending,
            &mut hash_invalid,
        );
        let invalid_changed = hash_invalid != self.hash_invalid_checkpoint()?;
        let invalid_value = hash_invalid.clone();
        if !valid {
            let tx = self.conn.transaction()?;
            set_meta_tx(&tx, "hashPendingCheckpoint", Hash32::ZERO.0.as_slice())?;
            set_meta_tx(
                &tx,
                "checkpointMessagePending",
                &SyncCheckpoint::set_null().serialize(),
            )?;
            if invalid_changed {
                set_meta_tx(&tx, "hashInvalidCheckpoint", invalid_value.0.as_slice())?;
            }
            tx.commit()?;
            return Ok(false);
        }
        let checkpoint_message_pending = self.checkpoint_message_pending()?;
        if !chain[pindex_checkpoint_id].on_main_chain && !set_best_chain(&hash_pending) {
            let tx = self.conn.transaction()?;
            set_meta_tx(&tx, "hashInvalidCheckpoint", hash_pending.0.as_slice())?;
            tx.commit()?;
            return Ok(false);
        }
        let tx = self.conn.transaction()?;
        set_meta_tx(&tx, "hashSyncCheckpoint", hash_pending.0.as_slice())?;
        set_meta_tx(
            &tx,
            "checkpointMessage",
            &checkpoint_message_pending.serialize(),
        )?;
        set_meta_tx(&tx, "hashPendingCheckpoint", Hash32::ZERO.0.as_slice())?;
        set_meta_tx(
            &tx,
            "checkpointMessagePending",
            &SyncCheckpoint::set_null().serialize(),
        )?;
        if injected_failure == Some(CheckpointFailure::BeforeCommit) {
            return Err(SqliteCheckpointError::InjectedWriteFailure);
        }
        tx.commit()?;
        Ok(true)
    }

    pub fn snapshot(&self) -> Result<BTreeMap<String, Vec<u8>>, SqliteCheckpointError> {
        let mut out = BTreeMap::new();
        let mut stmt = self.conn.prepare("SELECT key,value FROM checkpoint_meta")?;
        for row in stmt.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?))
        })? {
            let (key, value) = row?;
            out.insert(key, value);
        }
        Ok(out)
    }
}

fn set_meta_tx(
    tx: &rusqlite::Transaction<'_>,
    key: &str,
    value: &[u8],
) -> Result<(), rusqlite::Error> {
    tx.execute("INSERT INTO checkpoint_meta(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,value])?;
    Ok(())
}
fn meta_conn(conn: &Connection, key: &str) -> Result<Option<Vec<u8>>, SqliteCheckpointError> {
    Ok(conn
        .query_row(
            "SELECT value FROM checkpoint_meta WHERE key=?1",
            params![key],
            |r| r.get(0),
        )
        .optional()?)
}
fn hash_meta(conn: &Connection, key: &str) -> Result<Hash32, SqliteCheckpointError> {
    let raw = meta_conn(conn, key)?.ok_or(SerializeError::Overflow)?;
    let array: [u8; 32] = raw.try_into().map_err(|_| SerializeError::Overflow)?;
    Ok(Hash32::from_wire_bytes(array))
}
fn checkpoint_meta(conn: &Connection, key: &str) -> Result<SyncCheckpoint, SqliteCheckpointError> {
    let raw = meta_conn(conn, key)?.ok_or(SerializeError::Overflow)?;
    Ok(SyncCheckpoint::deserialize(&raw)?)
}

pub fn generated_checkpoint(
    hash_checkpoint: Hash32,
    secret_key: &[u8; 32],
) -> (SyncCheckpoint, Vec<u8>) {
    let secret = secp256k1::SecretKey::from_slice(secret_key).expect("generated test key");
    let secp = secp256k1::Secp256k1::new();
    let public = secp256k1::PublicKey::from_secret_key(&secp, &secret);
    let unsigned = UnsignedSyncCheckpoint {
        n_version: 1,
        hash_checkpoint,
    };
    let vch_msg = unsigned.serialize();
    let digest = crate::hash::double_sha256(&vch_msg);
    let msg = secp256k1::Message::from_digest(digest);
    let vch_sig = secp.sign_ecdsa(&msg, &secret).serialize_der().to_vec();
    (
        SyncCheckpoint {
            unsigned,
            vch_msg,
            vch_sig,
        },
        public.serialize().to_vec(),
    )
}
