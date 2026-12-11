//! SQLite testing persistence. SQLite replaces testing storage only; it does
//! NOT replace original LevelDB chainstate or raw blocks for consensus tests.
//! Raw payloads remain in original serialization; no consensus field is
//! silently re-encoded as SQL JSON.

use rusqlite::{params, Connection, OptionalExtension, Result};

use crate::serialize::Hash32;

pub struct SqliteBlockStore {
    conn: Connection,
}

impl SqliteBlockStore {
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let store = Self { conn };
        store.init()?;
        Ok(store)
    }

    pub fn open(path: impl AsRef<std::path::Path>) -> Result<Self> {
        let conn = Connection::open(path)?;
        let store = Self { conn };
        store.init()?;
        Ok(store)
    }

    fn init(&self) -> Result<()> {
        self.conn.execute_batch(
            r#"
            PRAGMA foreign_keys = ON;
            PRAGMA synchronous = FULL;

            CREATE TABLE IF NOT EXISTS raw_blocks (
                hash        BLOB NOT NULL PRIMARY KEY CHECK(length(hash) = 32),
                raw         BLOB NOT NULL,
                height      INTEGER,
                prev_hash   BLOB CHECK(prev_hash IS NULL OR length(prev_hash) = 32)
            );

            CREATE TABLE IF NOT EXISTS checkpoints (
                height      INTEGER NOT NULL PRIMARY KEY,
                hash        BLOB NOT NULL CHECK(length(hash) = 32)
            );

            CREATE TABLE IF NOT EXISTS chain_meta (
                key         TEXT NOT NULL PRIMARY KEY,
                value       TEXT NOT NULL
            );
            "#,
        )
    }

    pub fn insert_raw_block(&mut self, hash: &Hash32, raw: &[u8]) -> Result<()> {
        self.conn.execute(
            "INSERT INTO raw_blocks(hash, raw) VALUES (?1, ?2)",
            params![hash.as_bytes().as_slice(), raw],
        )?;
        Ok(())
    }

    pub fn raw_block(&self, hash: &Hash32) -> Result<Option<Vec<u8>>> {
        self.conn
            .query_row(
                "SELECT raw FROM raw_blocks WHERE hash = ?1",
                params![hash.as_bytes().as_slice()],
                |row| row.get(0),
            )
            .optional()
    }

    pub fn write_sync_checkpoint(&mut self, hash_checkpoint: &Hash32) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO chain_meta(key,value) VALUES('hashSyncCheckpoint',?1)",
            params![hash_checkpoint.to_display_hex()],
        )?;
        Ok(())
    }

    pub fn read_sync_checkpoint(&self) -> Result<Option<Hash32>> {
        let value: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM chain_meta WHERE key='hashSyncCheckpoint'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        match value {
            Some(hex) => Hash32::from_display_hex(&hex).map(Some).map_err(|_| {
                rusqlite::Error::InvalidColumnType(
                    0,
                    "checkpoint hash".into(),
                    rusqlite::types::Type::Text,
                )
            }),
            None => Ok(None),
        }
    }

    /// Atomic test operation. Both raw block insertion and checkpoint insertion
    /// commit or roll back together. `INSERT`, not `REPLACE`, intentionally
    /// lets tests inject checkpoint conflicts and verify rollback.
    pub fn insert_block_and_checkpoint(
        &mut self,
        hash: &Hash32,
        raw: &[u8],
        checkpoint_height: i32,
        checkpoint_hash: &Hash32,
    ) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO raw_blocks(hash, raw) VALUES (?1, ?2)",
            params![hash.as_bytes().as_slice(), raw],
        )?;
        tx.execute(
            "INSERT INTO checkpoints(height, hash) VALUES (?1, ?2)",
            params![checkpoint_height, checkpoint_hash.as_bytes().as_slice()],
        )?;
        tx.commit()
    }

    pub fn checkpoint(&self, height: i32) -> Result<Option<Hash32>> {
        let bytes: Option<Vec<u8>> = self
            .conn
            .query_row(
                "SELECT hash FROM checkpoints WHERE height = ?1",
                params![height],
                |row| row.get(0),
            )
            .optional()?;
        match bytes {
            Some(bytes) => {
                let array: [u8; 32] = bytes.try_into().map_err(|_| {
                    rusqlite::Error::InvalidColumnType(
                        0,
                        "checkpoint hash".into(),
                        rusqlite::types::Type::Blob,
                    )
                })?;
                Ok(Some(Hash32::from_wire_bytes(array)))
            }
            None => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_original_bytes_roundtrip() {
        let mut db = SqliteBlockStore::open_in_memory().unwrap();
        let hash = Hash32::from_wire_bytes([7; 32]);
        let raw = vec![0, 1, 2, 0xff, 0xfd, 0, 3];
        db.insert_raw_block(&hash, &raw).unwrap();
        assert_eq!(db.raw_block(&hash).unwrap(), Some(raw));
    }

    #[test]
    fn block_and_checkpoint_are_atomic_on_commit() {
        let mut db = SqliteBlockStore::open_in_memory().unwrap();
        let hash = Hash32::from_wire_bytes([1; 32]);
        let checkpoint = Hash32::from_wire_bytes([2; 32]);
        db.insert_block_and_checkpoint(&hash, &[3, 4], 5000, &checkpoint)
            .unwrap();
        assert_eq!(db.raw_block(&hash).unwrap(), Some(vec![3, 4]));
        assert_eq!(db.checkpoint(5000).unwrap(), Some(checkpoint));
    }

    #[test]
    fn block_and_checkpoint_rollback_together_on_conflict() {
        let mut db = SqliteBlockStore::open_in_memory().unwrap();
        let other_hash = Hash32::from_wire_bytes([9; 32]);
        let checkpoint = Hash32::from_wire_bytes([2; 32]);
        // Existing checkpoint makes second INSERT fail after raw_blocks insert.
        db.insert_block_and_checkpoint(&other_hash, &[9], 5000, &checkpoint)
            .unwrap();

        let failed_hash = Hash32::from_wire_bytes([3; 32]);
        let conflicting_checkpoint = Hash32::from_wire_bytes([4; 32]);
        let result =
            db.insert_block_and_checkpoint(&failed_hash, &[5, 6], 5000, &conflicting_checkpoint);
        assert!(result.is_err());
        assert_eq!(db.raw_block(&failed_hash).unwrap(), None);
        assert_eq!(db.checkpoint(5000).unwrap(), Some(checkpoint));
    }
}
