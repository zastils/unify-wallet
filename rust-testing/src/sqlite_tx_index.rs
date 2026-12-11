//! `CDiskTxPos`, `CDiskBlockPos`, `nTxOffset`, `CBlockTreeDB::ReadTxIndex`,
//! `CBlockTreeDB::WriteTxIndex`, `CBlockTreeDB::WriteTxIndex` atomic batch,
//! `CBlockTreeDB::ReadTxIndex`, `GetTransaction`, `CBlockHeader`, `CTransaction`.
//! Fresh testing SQLite only; NOT original `txleveldb` `'t'`, `t`, `txleveldb`,
//! `CDiskTxPos`, original LevelDB key/value migration, `mempool`, `fTxIndex`,
//! `fAllowSlow`, `hashBlock`, `pindexSlow`, or original-chain replay.

use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};

use crate::block::BlockHeader;
use crate::disk_io::{blk_file_path, DiskBlockPos, DiskTxPos};
use crate::serialize::{Hash32, Reader, SerializeError};
use crate::transaction::{StreamOptions, Transaction};

#[derive(Debug)]
pub enum TxIndexError {
    Db(rusqlite::Error),
    Io(std::io::Error),
    Serialize(SerializeError),
    InvalidPosition,
    HashMismatch,
    Injected,
}
impl From<rusqlite::Error> for TxIndexError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Db(e)
    }
}
impl From<std::io::Error> for TxIndexError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}
impl From<SerializeError> for TxIndexError {
    fn from(e: SerializeError) -> Self {
        Self::Serialize(e)
    }
}

pub struct SqliteTxIndexStore {
    conn: Connection,
}
impl SqliteTxIndexStore {
    pub fn open_in_memory() -> Result<Self, TxIndexError> {
        let conn = Connection::open_in_memory()?;
        let store = Self { conn };
        store.init()?;
        Ok(store)
    }
    fn init(&self) -> Result<(), TxIndexError> {
        self.conn.execute_batch("PRAGMA synchronous=FULL; CREATE TABLE IF NOT EXISTS tx_index(txid BLOB PRIMARY KEY NOT NULL CHECK(length(txid)=32),n_file INTEGER NOT NULL,n_pos INTEGER NOT NULL,n_tx_offset INTEGER NOT NULL);")?;
        Ok(())
    }
    /// Original `CBlockTreeDB::ReadTxIndex`; original key `'t' + txid`; original
    /// `CDiskTxPos`. `nFile`, `nPos`, `nTxOffset`.
    pub fn read_tx_index(&self, txid: &Hash32) -> Result<Option<DiskTxPos>, TxIndexError> {
        let raw: Option<(i32, u32, u32)> = self
            .conn
            .query_row(
                "SELECT n_file,n_pos,n_tx_offset FROM tx_index WHERE txid=?1",
                params![txid.0.as_slice()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        match raw {
            Some((n_file, n_pos, n_tx_offset)) => Ok(Some(DiskTxPos::new(
                DiskBlockPos::new(n_file, n_pos),
                n_tx_offset,
            ))),
            None => Ok(None),
        }
    }
    /// Original `CBlockTreeDB::WriteTxIndex`. Atomic SQLite batch, original
    /// `CLevelDBBatch`, `WriteBatch`, key `'t'`, `CDiskTxPos`. No original
    /// LevelDB `txleveldb`.
    pub fn write_tx_index(&mut self, entries: &[(Hash32, DiskTxPos)]) -> Result<(), TxIndexError> {
        self.write_tx_index_injected(entries, false)
    }
    /// Original `CLevelDBBatch` atomicity testing: injected failure before
    /// `WriteBatch`, already queued batch writes are discarded / rolled back.
    pub fn write_tx_index_injected(
        &mut self,
        entries: &[(Hash32, DiskTxPos)],
        injected_failure: bool,
    ) -> Result<(), TxIndexError> {
        let tx = self.conn.transaction()?;
        let split = entries.len() / 2;
        let sql = "INSERT INTO tx_index(txid,n_file,n_pos,n_tx_offset) VALUES(?1,?2,?3,?4) ON CONFLICT(txid) DO UPDATE SET n_file=excluded.n_file,n_pos=excluded.n_pos,n_tx_offset=excluded.n_tx_offset";
        for (txid, pos) in entries.iter().take(split) {
            tx.execute(
                sql,
                params![
                    txid.0.as_slice(),
                    pos.block_pos.n_file,
                    pos.block_pos.n_pos,
                    pos.n_tx_offset
                ],
            )?;
        }
        if injected_failure {
            return Err(TxIndexError::Injected);
        }
        for (txid, pos) in entries.iter().skip(split) {
            tx.execute(
                sql,
                params![
                    txid.0.as_slice(),
                    pos.block_pos.n_file,
                    pos.block_pos.n_pos,
                    pos.n_tx_offset
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}

/// Original `GetTransaction(hash, txOut, hashBlock, fAllowSlow)`, testing
/// equivalent. Order: mempool hit (returns zero `hashBlock`, original leaves
/// `hashBlock` untouched) -> `fTxIndex` disk path via
/// [`get_transaction_from_disk`] -> `fAllowSlow` slow scan supplied by caller
/// (original resolves height via coins DB, `FindBlockByHeight`, reads block,
/// scans `vtx`). Returns `None` when not found anywhere.
pub type SlowLookup<'a> = &'a dyn Fn(&Hash32) -> Option<(Transaction, Hash32)>;

#[allow(clippy::too_many_arguments)]
pub fn get_transaction(
    mempool: &crate::chain::TestingMempool,
    store: &SqliteTxIndexStore,
    blocks_dir: &Path,
    f_tx_index: bool,
    hash: &Hash32,
    f_allow_slow: bool,
    slow_lookup: Option<SlowLookup<'_>>,
) -> Result<Option<(Transaction, Hash32)>, TxIndexError> {
    if let Some(tx) = mempool.lookup(hash) {
        return Ok(Some((tx.clone(), Hash32::ZERO)));
    }
    if f_tx_index {
        if let Some(pos) = store.read_tx_index(hash)? {
            let (tx, hash_block) = get_transaction_from_disk(blocks_dir, hash, &pos)?;
            return Ok(Some((tx, hash_block)));
        }
    }
    if f_allow_slow {
        if let Some(lookup) = slow_lookup {
            if let Some(found) = lookup(hash) {
                return Ok(Some(found));
            }
        }
    }
    Ok(None)
}

/// Original `GetTransaction` `fTxIndex` raw-disk path. `pos.nPos` points at
/// `CBlockHeader`, `nTxOffset` relative to just after header. Reads original
/// `CBlockHeader`, seeks `nTxOffset`, reads `CTransaction`, verifies txid,
/// returns transaction + `hashBlock`. No `mempool`, `fAllowSlow`, `pindexSlow`.
pub fn get_transaction_from_disk(
    blocks_dir: &Path,
    txid: &Hash32,
    pos: &DiskTxPos,
) -> Result<(Transaction, Hash32), TxIndexError> {
    if pos.block_pos.n_file < 0 {
        return Err(TxIndexError::InvalidPosition);
    }
    let path = blk_file_path(blocks_dir, pos.block_pos.n_file);
    let mut file = std::fs::File::open(path)?;
    use std::io::{Read, Seek, SeekFrom};
    let payload_pos = pos.block_pos.n_pos;
    file.seek(SeekFrom::Start(payload_pos as u64))?;
    let mut header_bytes = [0u8; 80];
    file.read_exact(&mut header_bytes)?;
    let header = BlockHeader::read_header(&mut Reader::new(&header_bytes))?;
    let hash_block = header.hash();
    let skip = pos.n_tx_offset as u64;
    file.seek(SeekFrom::Current(skip as i64))?;
    let mut raw = Vec::new();
    file.read_to_end(&mut raw)?;
    let mut reader = Reader::new(&raw);
    let tx = Transaction::read_from(&mut reader, StreamOptions::DISK_CURRENT)?;
    if tx.hash() != *txid {
        return Err(TxIndexError::HashMismatch);
    }
    Ok((tx, hash_block))
}
