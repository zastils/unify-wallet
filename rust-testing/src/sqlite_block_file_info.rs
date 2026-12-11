//! Persistent `CBlockFileInfo` + `FindBlockPos` / `FindUndoPos` testing in
//! SQLite. NOT original LevelDB `blocks/index`, disk-space preallocation,
//! `FlushBlockFile`, `fKnown` recovery, or original-chain migration.

use rusqlite::{params, Connection, OptionalExtension};

use crate::disk_io::{BlockFileInfo, DiskBlockPos, MAX_BLOCKFILE_SIZE};

#[derive(Debug)]
pub enum BlockFileInfoError {
    Db(rusqlite::Error),
    Serialize(crate::serialize::SerializeError),
}
impl From<rusqlite::Error> for BlockFileInfoError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Db(e)
    }
}
impl From<crate::serialize::SerializeError> for BlockFileInfoError {
    fn from(e: crate::serialize::SerializeError) -> Self {
        Self::Serialize(e)
    }
}

pub struct SqliteBlockFileInfoStore {
    conn: Connection,
}

impl SqliteBlockFileInfoStore {
    pub fn open_in_memory() -> Result<Self, BlockFileInfoError> {
        let conn = Connection::open_in_memory()?;
        let store = Self { conn };
        store.init()?;
        Ok(store)
    }
    fn init(&self) -> Result<(), BlockFileInfoError> {
        self.conn.execute_batch("PRAGMA synchronous=FULL; CREATE TABLE IF NOT EXISTS block_file_info(n_file INTEGER PRIMARY KEY NOT NULL,value BLOB NOT NULL); CREATE TABLE IF NOT EXISTS block_file_meta(key TEXT PRIMARY KEY NOT NULL,value BLOB NOT NULL);")?;
        Ok(())
    }

    /// Original `CBlockTreeDB::ReadBlockFileInfo`. `nFile`, original `f` key,
    /// original `CBlockFileInfo` serialization, no original LevelDB.
    pub fn read_block_file_info(
        &self,
        n_file: i32,
    ) -> Result<Option<BlockFileInfo>, BlockFileInfoError> {
        let raw: Option<Vec<u8>> = self
            .conn
            .query_row(
                "SELECT value FROM block_file_info WHERE n_file=?1",
                params![n_file],
                |r| r.get(0),
            )
            .optional()?;
        match raw {
            Some(raw) => Ok(Some(BlockFileInfo::deserialize(&raw)?)),
            None => Ok(None),
        }
    }
    /// Original `CBlockTreeDB::WriteBlockFileInfo`. `nFile`, original `f` key,
    /// original `CBlockFileInfo` serialization.
    pub fn write_block_file_info(
        &mut self,
        n_file: i32,
        info: &BlockFileInfo,
    ) -> Result<(), BlockFileInfoError> {
        let tx = self.conn.transaction()?;
        set_file_info_tx(&tx, n_file, info)?;
        tx.commit()?;
        Ok(())
    }
    /// Original `CBlockTreeDB::ReadLastBlockFile`. Original key `l`, value int.
    pub fn read_last_block_file(&self) -> Result<Option<i32>, BlockFileInfoError> {
        let raw: Option<Vec<u8>> = self
            .conn
            .query_row("SELECT value FROM block_file_meta WHERE key='l'", [], |r| {
                r.get(0)
            })
            .optional()?;
        match raw {
            Some(raw) => {
                let array: [u8; 4] = raw
                    .try_into()
                    .map_err(|_| crate::serialize::SerializeError::Overflow)?;
                Ok(Some(i32::from_le_bytes(array)))
            }
            None => Ok(None),
        }
    }
    /// Original `CBlockTreeDB::WriteLastBlockFile`. Original key `l`, value int.
    pub fn write_last_block_file(&mut self, n_file: i32) -> Result<(), BlockFileInfoError> {
        let tx = self.conn.transaction()?;
        tx.execute("INSERT INTO block_file_meta(key,value) VALUES('l',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![n_file.to_le_bytes().as_slice()])?;
        tx.commit()?;
        Ok(())
    }

    /// `FindBlockPos`, non-`fKnown`, original in-memory update testing against
    /// SQLite persistence. No disk-space preallocation / raw append / `FlushBlockFile`.
    pub fn find_block_pos(
        &mut self,
        n_add_size: u32,
        n_height: u32,
        n_time: u64,
    ) -> Result<DiskBlockPos, BlockFileInfoError> {
        self.find_block_pos_internal(n_add_size, n_height, n_time)
    }
    /// Original `FindBlockPos(...,fKnown=true)`. `pos_in` supplies known
    /// `nFile` + record-start `nPos`. `nPos` is not changed by `FindBlockPos`;
    /// original `CBlock::WriteToDisk` would later change it to payload-start.
    pub fn find_block_pos_known(
        &mut self,
        pos_in: DiskBlockPos,
        n_add_size: u32,
        n_height: u32,
        n_time: u64,
    ) -> Result<DiskBlockPos, BlockFileInfoError> {
        let n_file = pos_in.n_file;
        let tx = self.conn.transaction()?;
        let mut n_last_block_file = n_last_block_file_tx(&tx)?;
        let mut info = if n_last_block_file != n_file {
            n_last_block_file = n_file;
            read_file_info_tx(&tx, n_file)?.unwrap_or_default()
        } else {
            read_file_info_tx(&tx, n_last_block_file)?.unwrap_or_default()
        };
        info.n_size += n_add_size;
        info.add_block(n_height, n_time);
        set_meta_i32_tx(&tx, "l", n_last_block_file)?;
        set_file_info_tx(&tx, n_last_block_file, &info)?;
        tx.commit()?;
        Ok(pos_in)
    }
    fn find_block_pos_internal(
        &mut self,
        n_add_size: u32,
        n_height: u32,
        n_time: u64,
    ) -> Result<DiskBlockPos, BlockFileInfoError> {
        let tx = self.conn.transaction()?;
        let mut n_last_block_file = n_last_block_file_tx(&tx)?;
        let mut info = read_file_info_tx(&tx, n_last_block_file)?.unwrap_or_default();
        while info.n_size.saturating_add(n_add_size) >= MAX_BLOCKFILE_SIZE {
            n_last_block_file += 1;
            info = BlockFileInfo::default();
        }
        let pos = DiskBlockPos::new(n_last_block_file, info.n_size);
        info.n_size += n_add_size;
        info.add_block(n_height, n_time);
        set_meta_i32_tx(&tx, "l", n_last_block_file)?;
        set_file_info_tx(&tx, n_last_block_file, &info)?;
        tx.commit()?;
        Ok(pos)
    }

    /// `FindUndoPos` persistent testing. `nFile`, `nAddSize`, `nPos`,
    /// `nUndoSize`, `nLastBlockFile`, `CBlockFileInfo`. No disk-space
    /// preallocation. Original `FlushBlockFile`, `CBlockTreeDB`, LevelDB error
    /// propagation in original `state.Abort` are testing simplifications.
    pub fn find_undo_pos(
        &mut self,
        n_file: i32,
        n_add_size: u32,
    ) -> Result<DiskBlockPos, BlockFileInfoError> {
        let tx = self.conn.transaction()?;
        let mut pos = DiskBlockPos::new(n_file, 0);
        let n_last_block_file = n_last_block_file_tx(&tx)?;
        let mut info = if n_file == n_last_block_file {
            read_file_info_tx(&tx, n_last_block_file)?.unwrap_or_default()
        } else {
            read_file_info_tx(&tx, n_file)?.unwrap_or_default()
        };
        pos.n_pos = info.n_undo_size;
        info.n_undo_size += n_add_size;
        set_file_info_tx(&tx, n_file, &info)?;
        tx.commit()?;
        Ok(pos)
    }
}

fn n_last_block_file_tx(tx: &rusqlite::Transaction<'_>) -> Result<i32, BlockFileInfoError> {
    let raw: Option<Vec<u8>> = tx
        .query_row("SELECT value FROM block_file_meta WHERE key='l'", [], |r| {
            r.get(0)
        })
        .optional()?;
    match raw {
        Some(raw) => {
            let array: [u8; 4] = raw
                .try_into()
                .map_err(|_| crate::serialize::SerializeError::Overflow)?;
            Ok(i32::from_le_bytes(array))
        }
        None => Ok(0),
    }
}
fn read_file_info_tx(
    tx: &rusqlite::Transaction<'_>,
    n_file: i32,
) -> Result<Option<BlockFileInfo>, BlockFileInfoError> {
    let raw: Option<Vec<u8>> = tx
        .query_row(
            "SELECT value FROM block_file_info WHERE n_file=?1",
            params![n_file],
            |r| r.get(0),
        )
        .optional()?;
    match raw {
        Some(raw) => Ok(Some(BlockFileInfo::deserialize(&raw)?)),
        None => Ok(None),
    }
}
fn set_file_info_tx(
    tx: &rusqlite::Transaction<'_>,
    n_file: i32,
    info: &BlockFileInfo,
) -> Result<(), BlockFileInfoError> {
    tx.execute("INSERT INTO block_file_info(n_file,value) VALUES(?1,?2) ON CONFLICT(n_file) DO UPDATE SET value=excluded.value",params![n_file,info.serialize()])?;
    Ok(())
}
fn set_meta_i32_tx(
    tx: &rusqlite::Transaction<'_>,
    key: &str,
    value: i32,
) -> Result<(), BlockFileInfoError> {
    tx.execute("INSERT INTO block_file_meta(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,value.to_le_bytes().as_slice()])?;
    Ok(())
}

/// Original `LoadBlockIndexDB` block-file restoration. `ReadLastBlockFile`
/// leaves current `nLastBlockFile` unchanged if key `l` is absent.
/// `ReadBlockFileInfo(nLastBlockFile, infoLastBlockFile)` reads key `f` +
/// `nFile`; absent key leaves `infoLastBlockFile` unchanged. Original key `l`,
/// `f`, `CBlockFileInfo`, `nSize`, `nUndoSize`, `nBlocks`, `nHeightFirst`,
/// `nHeightLast`, `nTimeFirst`, `nTimeLast`, `nLastBlockFile`. No disk-space
/// reservation, `FlushBlockFile`, `fKnown`, `nBestInvalidWork`, `nBestHeight`,
/// `nBestChainWork`, `hashBestChain`, `pindexBest`, original `LoadBlockIndexDB`
/// replay, or original LevelDB recovery.
pub fn restore_block_file_info(
    store: &SqliteBlockFileInfoStore,
    n_last_block_file: &mut i32,
    info_last_block_file: &mut BlockFileInfo,
) -> Result<(), BlockFileInfoError> {
    if let Some(n_file) = store.read_last_block_file()? {
        *n_last_block_file = n_file;
    }
    if let Some(info) = store.read_block_file_info(*n_last_block_file)? {
        *info_last_block_file = info;
    }
    Ok(())
}
