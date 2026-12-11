//! Fresh-testing-only atomic SQLite reorg testing.
//!
//! NOT original LevelDB, original raw `blk*.dat` + `rev*.dat`, checkpoint
//! message validation, checkpoint scheduling, chainwork, mempool, wallet,
//! crash recovery, or original-chain migration.

use std::collections::BTreeMap;

use rusqlite::{params, Connection, OptionalExtension};

use crate::block::Block;
use crate::chain::{BlockUndo, CoinsView};
use crate::checkpoint_message::SyncCheckpoint;
use crate::serialize::{Hash32, Reader, SerializeError, Writer};
use crate::transaction::StreamOptions;
use crate::undo::{block_undo_checksum, from_chain_undo, serialize_block_undo, to_chain_undo};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectedBlockUndo {
    pub block: Block,
    pub undo: BlockUndo,
    /// Original `CBlockUndo::WriteToDisk` checksum `hashBlock`, which original
    /// `ConnectBlock` sets to `pindex->pprev->GetBlockHash()`.
    pub undo_checksum_hash: Hash32,
}

impl ConnectedBlockUndo {
    pub fn new(block: Block, undo: BlockUndo, undo_checksum_hash: Hash32) -> Self {
        Self {
            block,
            undo,
            undo_checksum_hash,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckpointUpdate {
    pub hash_sync_checkpoint: Hash32,
    pub checkpoint_message: SyncCheckpoint,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StakeModifierUpdate {
    pub n_stake_modifier: u64,
    pub n_stake_modifier_checksum: u32,
    pub n_stake_modifier_height: i32,
    pub n_stake_modifier_time: i64,
    pub n_flags: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReorgFailure {
    AfterCoins,
    AfterBlock,
    AfterUndo,
    AfterCheckpoint,
    AfterStakeModifier,
    BeforeCommit,
}

#[derive(Debug)]
pub enum SqliteReorgError {
    Db(rusqlite::Error),
    Serialize(SerializeError),
    Injected(ReorgFailure),
}

impl From<rusqlite::Error> for SqliteReorgError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Db(error)
    }
}
impl From<SerializeError> for SqliteReorgError {
    fn from(error: SerializeError) -> Self {
        Self::Serialize(error)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReorgSnapshot {
    pub meta: BTreeMap<String, Vec<u8>>,
    pub blocks: BTreeMap<Hash32, Vec<u8>>,
    pub undo: BTreeMap<Hash32, (Vec<u8>, Hash32)>,
}

pub struct SqliteReorgStore {
    conn: Connection,
}

impl SqliteReorgStore {
    pub fn open_in_memory() -> Result<Self, SqliteReorgError> {
        let conn = Connection::open_in_memory()?;
        let store = Self { conn };
        store.init()?;
        Ok(store)
    }

    fn init(&self) -> Result<(), SqliteReorgError> {
        self.conn.execute_batch(
            "PRAGMA foreign_keys = ON;\n\
             PRAGMA synchronous = FULL;\n\
             CREATE TABLE IF NOT EXISTS reorg_meta(\
               key TEXT PRIMARY KEY NOT NULL,value BLOB NOT NULL);\n\
             CREATE TABLE IF NOT EXISTS reorg_blocks(\
               hash BLOB PRIMARY KEY NOT NULL CHECK(length(hash)=32),raw BLOB NOT NULL);\n\
             CREATE TABLE IF NOT EXISTS reorg_undo(\
               hash BLOB PRIMARY KEY NOT NULL CHECK(length(hash)=32),\
               payload BLOB NOT NULL,checksum BLOB NOT NULL CHECK(length(checksum)=32));",
        )?;
        Ok(())
    }

    pub fn set_initial(
        &mut self,
        view: &CoinsView,
        checkpoint: &CheckpointUpdate,
        stake: &StakeModifierUpdate,
    ) -> Result<(), SqliteReorgError> {
        let chainstate = encode_coins_view(view);
        let tx = self.conn.transaction()?;
        set_meta_tx(&tx, "chainstate", &chainstate)?;
        set_meta_tx(
            &tx,
            "hashSyncCheckpoint",
            checkpoint.hash_sync_checkpoint.0.as_slice(),
        )?;
        set_meta_tx(
            &tx,
            "checkpointMessage",
            &checkpoint.checkpoint_message.serialize(),
        )?;
        set_stake_meta_tx(&tx, stake)?;
        tx.commit()?;
        Ok(())
    }

    /// Persist an already in-memory reorganized `CoinsView`, connected raw
    /// blocks + `CBlockUndo`, checkpoint, and stake-modifier state in ONE
    /// SQLite transaction. Injected failure after any stage returns `Err`;
    /// transaction drop + SQLite rollback restores every table.
    pub fn persist_reorg_atomic(
        &mut self,
        reorganized_view: &CoinsView,
        connected: &[ConnectedBlockUndo],
        checkpoint: &CheckpointUpdate,
        stake: &StakeModifierUpdate,
        injected_failure: Option<ReorgFailure>,
    ) -> Result<(), SqliteReorgError> {
        let coins_serialized = encode_coins_view(reorganized_view);
        let mut undo_rows = Vec::new();
        for item in connected {
            let hash = item.block.hash();
            let raw = item.block.serialize(StreamOptions::DISK_CURRENT);
            let undo_serialized = serialize_block_undo(&from_chain_undo(&item.undo));
            let checksum = block_undo_checksum(&item.undo_checksum_hash, &undo_serialized);
            undo_rows.push((hash, raw, undo_serialized, checksum));
        }

        let tx = self.conn.transaction()?;
        set_meta_tx(&tx, "chainstate", &coins_serialized)?;
        inject(injected_failure, ReorgFailure::AfterCoins)?;

        for (hash, raw, _, _) in &undo_rows {
            tx.execute(
                "INSERT INTO reorg_blocks(hash,raw) VALUES(?1,?2)",
                params![hash.0.as_slice(), raw],
            )?;
        }
        inject(injected_failure, ReorgFailure::AfterBlock)?;

        for (hash, _, undo, checksum) in &undo_rows {
            tx.execute(
                "INSERT INTO reorg_undo(hash,payload,checksum) VALUES(?1,?2,?3)",
                params![hash.0.as_slice(), undo, checksum.0.as_slice()],
            )?;
        }
        inject(injected_failure, ReorgFailure::AfterUndo)?;

        set_meta_tx(
            &tx,
            "hashSyncCheckpoint",
            checkpoint.hash_sync_checkpoint.0.as_slice(),
        )?;
        set_meta_tx(
            &tx,
            "checkpointMessage",
            &checkpoint.checkpoint_message.serialize(),
        )?;
        inject(injected_failure, ReorgFailure::AfterCheckpoint)?;

        set_stake_meta_tx(&tx, stake)?;
        inject(injected_failure, ReorgFailure::AfterStakeModifier)?;
        inject(injected_failure, ReorgFailure::BeforeCommit)?;
        tx.commit()?;
        Ok(())
    }

    pub fn coins_view(&self) -> Result<CoinsView, SqliteReorgError> {
        match meta_conn(&self.conn, "chainstate")? {
            Some(raw) => Ok(decode_coins_view(&raw)?),
            None => Ok(CoinsView::new()),
        }
    }
    pub fn hash_sync_checkpoint(&self) -> Result<Option<Hash32>, SqliteReorgError> {
        match meta_conn(&self.conn, "hashSyncCheckpoint")? {
            Some(raw) => {
                let array: [u8; 32] = raw.try_into().map_err(|_| SerializeError::Overflow)?;
                Ok(Some(Hash32::from_wire_bytes(array)))
            }
            None => Ok(None),
        }
    }
    pub fn checkpoint_message(&self) -> Result<Option<SyncCheckpoint>, SqliteReorgError> {
        match meta_conn(&self.conn, "checkpointMessage")? {
            Some(raw) => Ok(Some(SyncCheckpoint::deserialize(&raw)?)),
            None => Ok(None),
        }
    }
    pub fn n_stake_modifier(&self) -> Result<Option<u64>, SqliteReorgError> {
        Ok(read_le_meta::<8>(&self.conn, "nStakeModifier")?.map(u64::from_le_bytes))
    }
    pub fn n_stake_modifier_checksum(&self) -> Result<Option<u32>, SqliteReorgError> {
        Ok(read_le_meta::<4>(&self.conn, "nStakeModifierChecksum")?.map(u32::from_le_bytes))
    }
    pub fn n_stake_modifier_height(&self) -> Result<Option<i32>, SqliteReorgError> {
        Ok(read_le_meta::<4>(&self.conn, "nStakeModifierHeight")?.map(i32::from_le_bytes))
    }
    pub fn n_stake_modifier_time(&self) -> Result<Option<i64>, SqliteReorgError> {
        Ok(read_le_meta::<8>(&self.conn, "nStakeModifierTime")?.map(i64::from_le_bytes))
    }
    pub fn n_flags(&self) -> Result<Option<u32>, SqliteReorgError> {
        Ok(read_le_meta::<4>(&self.conn, "nFlags")?.map(u32::from_le_bytes))
    }
    pub fn block_count(&self) -> Result<u32, SqliteReorgError> {
        Ok(self
            .conn
            .query_row("SELECT count(*) FROM reorg_blocks", [], |r| r.get(0))?)
    }
    pub fn undo_count(&self) -> Result<u32, SqliteReorgError> {
        Ok(self
            .conn
            .query_row("SELECT count(*) FROM reorg_undo", [], |r| r.get(0))?)
    }
    /// Persist a `SetBestChain` outcome (reorganized view + every connected
    /// block's fresh `CBlockUndo`) in ONE SQLite transaction, reusing
    /// [`Self::persist_reorg_atomic`]'s all-or-nothing stages.
    pub fn persist_set_best_chain_atomic(
        &mut self,
        outcome: &crate::chain::ReorgOutcome,
        checkpoint: &CheckpointUpdate,
        stake: &StakeModifierUpdate,
        injected_failure: Option<ReorgFailure>,
    ) -> Result<(), SqliteReorgError> {
        let connected: Vec<ConnectedBlockUndo> = outcome
            .connected
            .iter()
            .map(|c| {
                ConnectedBlockUndo::new(
                    c.block.clone(),
                    c.undo.clone(),
                    c.undo_checksum_hash.clone(),
                )
            })
            .collect();
        self.persist_reorg_atomic(
            &outcome.view,
            &connected,
            checkpoint,
            stake,
            injected_failure,
        )
    }

    /// `CBlock::ReadFromDisk` testing equivalent: deserialize the stored raw
    /// block (`SER_DISK`, current client version).
    pub fn read_block(&self, hash: &Hash32) -> Result<Option<Block>, SqliteReorgError> {
        match self.raw_block(hash)? {
            Some(raw) => Ok(Some(Block::deserialize(&raw, StreamOptions::DISK_CURRENT)?)),
            None => Ok(None),
        }
    }

    /// `CBlockUndo::ReadFromDisk` testing equivalent: verify the stored
    /// checksum against `undo_checksum_hash` (`pindex->pprev->GetBlockHash()`)
    /// and convert back to the in-memory chain undo `DisconnectBlock` needs.
    pub fn read_undo(
        &self,
        hash: &Hash32,
        undo_checksum_hash: &Hash32,
    ) -> Result<Option<BlockUndo>, SqliteReorgError> {
        let row: Option<(Vec<u8>, Vec<u8>)> = self
            .conn
            .query_row(
                "SELECT payload,checksum FROM reorg_undo WHERE hash=?1",
                params![hash.0.as_slice()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        match row {
            Some((payload, checksum)) => {
                let stored: [u8; 32] = checksum
                    .as_slice()
                    .try_into()
                    .map_err(|_| SerializeError::Overflow)?;
                let stored = Hash32::from_wire_bytes(stored);
                if stored != block_undo_checksum(undo_checksum_hash, &payload) {
                    return Err(SerializeError::ChecksumMismatch.into());
                }
                let serial = crate::undo::deserialize_block_undo(&payload)?;
                Ok(Some(to_chain_undo(&serial)))
            }
            None => Ok(None),
        }
    }

    pub fn raw_block(&self, hash: &Hash32) -> Result<Option<Vec<u8>>, SqliteReorgError> {
        Ok(self
            .conn
            .query_row(
                "SELECT raw FROM reorg_blocks WHERE hash=?1",
                params![hash.0.as_slice()],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn snapshot(&self) -> Result<ReorgSnapshot, SqliteReorgError> {
        let mut meta = BTreeMap::new();
        let mut stmt = self.conn.prepare("SELECT key,value FROM reorg_meta")?;
        for row in stmt.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?))
        })? {
            let (key, value) = row?;
            meta.insert(key, value);
        }
        let mut blocks = BTreeMap::new();
        let mut stmt = self.conn.prepare("SELECT hash,raw FROM reorg_blocks")?;
        for row in stmt.query_map([], |r| {
            Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, Vec<u8>>(1)?))
        })? {
            let (hash, raw) = row?;
            let array: [u8; 32] = hash.try_into().map_err(|_| SerializeError::Overflow)?;
            blocks.insert(Hash32::from_wire_bytes(array), raw);
        }
        let mut undo = BTreeMap::new();
        let mut stmt = self
            .conn
            .prepare("SELECT hash,payload,checksum FROM reorg_undo")?;
        for row in stmt.query_map([], |r| {
            Ok((
                r.get::<_, Vec<u8>>(0)?,
                r.get::<_, Vec<u8>>(1)?,
                r.get::<_, Vec<u8>>(2)?,
            ))
        })? {
            let (hash, payload, checksum) = row?;
            let h: [u8; 32] = hash.try_into().map_err(|_| SerializeError::Overflow)?;
            let c: [u8; 32] = checksum.try_into().map_err(|_| SerializeError::Overflow)?;
            undo.insert(
                Hash32::from_wire_bytes(h),
                (payload, Hash32::from_wire_bytes(c)),
            );
        }
        Ok(ReorgSnapshot { meta, blocks, undo })
    }

    pub fn verify_undo_checksum(
        &self,
        hash: &Hash32,
        undo_checksum_hash: &Hash32,
    ) -> Result<bool, SqliteReorgError> {
        match self
            .conn
            .query_row(
                "SELECT payload,checksum FROM reorg_undo WHERE hash=?1",
                params![hash.0.as_slice()],
                |r| Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, Vec<u8>>(1)?)),
            )
            .optional()?
        {
            Some((payload, checksum)) => {
                let array: [u8; 32] = checksum.try_into().map_err(|_| SerializeError::Overflow)?;
                let stored = Hash32::from_wire_bytes(array);
                Ok(stored == block_undo_checksum(undo_checksum_hash, &payload))
            }
            None => Ok(false),
        }
    }
}

fn inject(actual: Option<ReorgFailure>, stage: ReorgFailure) -> Result<(), SqliteReorgError> {
    if actual == Some(stage) {
        Err(SqliteReorgError::Injected(stage))
    } else {
        Ok(())
    }
}
fn set_meta_tx(
    tx: &rusqlite::Transaction<'_>,
    key: &str,
    value: &[u8],
) -> Result<(), rusqlite::Error> {
    tx.execute("INSERT INTO reorg_meta(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,value])?;
    Ok(())
}
fn set_stake_meta_tx(
    tx: &rusqlite::Transaction<'_>,
    stake: &StakeModifierUpdate,
) -> Result<(), rusqlite::Error> {
    set_meta_tx(tx, "nStakeModifier", &stake.n_stake_modifier.to_le_bytes())?;
    set_meta_tx(
        tx,
        "nStakeModifierChecksum",
        &stake.n_stake_modifier_checksum.to_le_bytes(),
    )?;
    set_meta_tx(
        tx,
        "nStakeModifierHeight",
        &stake.n_stake_modifier_height.to_le_bytes(),
    )?;
    set_meta_tx(
        tx,
        "nStakeModifierTime",
        &stake.n_stake_modifier_time.to_le_bytes(),
    )?;
    set_meta_tx(tx, "nFlags", &stake.n_flags.to_le_bytes())?;
    Ok(())
}
fn meta_conn(conn: &Connection, key: &str) -> Result<Option<Vec<u8>>, SqliteReorgError> {
    Ok(conn
        .query_row(
            "SELECT value FROM reorg_meta WHERE key=?1",
            params![key],
            |r| r.get(0),
        )
        .optional()?)
}
fn read_le_meta<const N: usize>(
    conn: &Connection,
    key: &str,
) -> Result<Option<[u8; N]>, SqliteReorgError> {
    match meta_conn(conn, key)? {
        Some(raw) => {
            let array: [u8; N] = raw.try_into().map_err(|_| SerializeError::Overflow)?;
            Ok(Some(array))
        }
        None => Ok(None),
    }
}

/// Testing SQLite encoding, not original `CCoins` LevelDB serialization.
pub fn encode_coins_view(view: &CoinsView) -> Vec<u8> {
    let mut w = Writer::new();
    w.i32(view.best_height);
    w.bool(view.best_block.is_some());
    if let Some(hash) = &view.best_block {
        w.hash32(hash);
    }
    w.u32(view.cache_coins.len() as u32);
    for (txid, coins) in &view.cache_coins {
        w.hash32(txid);
        w.bool(coins.f_coin_base);
        w.bool(coins.f_coin_stake);
        w.i32(coins.n_height);
        w.i32(coins.n_version);
        w.i64(coins.n_time);
        w.u32(coins.vout.len() as u32);
        for out in &coins.vout {
            w.i64(out.value);
            w.u32(out.script_pub_key.len() as u32);
            w.write(&out.script_pub_key);
        }
    }
    w.bytes
}
pub fn decode_coins_view(data: &[u8]) -> Result<CoinsView, SerializeError> {
    let mut r = Reader::new(data);
    let best_height = r.i32()?;
    let has_best = r.bool()?;
    let best_block = if has_best { Some(r.hash32()?) } else { None };
    let count = r.u32()?;
    let mut cache_coins = BTreeMap::new();
    for _ in 0..count {
        let txid = r.hash32()?;
        let f_coin_base = r.bool()?;
        let f_coin_stake = r.bool()?;
        let n_height = r.i32()?;
        let n_version = r.i32()?;
        let n_time = r.i64()?;
        let vout_count = r.u32()?;
        let mut vout = Vec::new();
        for _ in 0..vout_count {
            let value = r.i64()?;
            let len = r.u32()? as usize;
            let script_pub_key = r.read(len)?.to_vec();
            vout.push(crate::transaction::TxOut::new(value, script_pub_key));
        }
        cache_coins.insert(
            txid,
            crate::chain::Coins {
                f_coin_base,
                f_coin_stake,
                n_time,
                n_height,
                n_version,
                vout,
            },
        );
    }
    r.finish()?;
    Ok(CoinsView {
        cache_coins,
        best_block,
        best_height,
    })
}
