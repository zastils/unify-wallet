//! Testing `CCoinsViewDB`, SQLite backed, storing original `CCoins`
//! serialization values. **Not original LevelDB `chainstate`,
//! original `CBlockTreeDB`, reorg, wallet,
//! `CBlockIndex`, `nBestHeight`, `nBestChainWork`, `hashBestChain`,
//! `pindexBest`, checkpoint, `CBlockUndo`, `CBlock` persistence. Fresh testing
//! databases only; never point at original `~/.unifyV2`.

use std::collections::BTreeMap;

use rusqlite::{params, Connection, OptionalExtension};

use crate::chain::Coins;
use crate::serialize::{Hash32, SerializeError};

#[derive(Debug)]
pub enum CoinsViewDbError {
    Db(rusqlite::Error),
    Serialize(SerializeError),
}
impl From<rusqlite::Error> for CoinsViewDbError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Db(e)
    }
}
impl From<SerializeError> for CoinsViewDbError {
    fn from(e: SerializeError) -> Self {
        Self::Serialize(e)
    }
}

/// Original `CCoinsStats` fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoinsStats {
    pub n_height: i32,
    pub hash_block: Hash32,
    pub n_transactions: u64,
    pub n_transaction_outputs: u64,
    pub n_serialized_size: u64,
    pub n_total_amount: i64,
    pub hash_serialized: Hash32,
}

/// Original `CCoinsViewDB`. Original key `'c' + txid`, value `CCoins`;
/// original `'B'` best block. Testing key `txid`, value testing serialization;
/// `best_block`. `BatchWrite`. `GetCoins`, `SetCoins`, `HaveCoins`, `GetBestBlock`,
/// `SetBestBlock`. `CLevelDBBatch`, `BatchWriteCoins`, `BatchWriteHashBestChain`.
pub struct SqliteCoinsView {
    conn: Connection,
}

impl SqliteCoinsView {
    pub fn open_in_memory() -> Result<Self, CoinsViewDbError> {
        let conn = Connection::open_in_memory()?;
        let store = Self { conn };
        store.init()?;
        Ok(store)
    }
    fn init(&self) -> Result<(), CoinsViewDbError> {
        self.conn.execute_batch(
            "PRAGMA synchronous=FULL; CREATE TABLE IF NOT EXISTS coins(txid BLOB PRIMARY KEY NOT NULL CHECK(length(txid)=32),value BLOB NOT NULL); CREATE TABLE IF NOT EXISTS coins_meta(key TEXT PRIMARY KEY NOT NULL,value BLOB NOT NULL);",
        )?;
        Ok(())
    }

    /// Original `CCoinsViewDB::GetCoins`. `txid`. Original key `'c' + txid`.
    pub fn get_coins(&self, txid: &Hash32) -> Result<Option<Coins>, CoinsViewDbError> {
        let raw: Option<Vec<u8>> = self
            .conn
            .query_row(
                "SELECT value FROM coins WHERE txid=?1",
                params![txid.0.as_slice()],
                |r| r.get(0),
            )
            .optional()?;
        match raw {
            Some(raw) => Ok(Some(decode_coins(&raw)?)),
            None => Ok(None),
        }
    }

    /// Original `CCoinsViewDB::SetCoins`. `Coins::IsPruned` erases `'c' + txid`;
    /// otherwise writes value. Original `BatchWriteCoins`. `nTime`, `nHeight`,
    /// `nVersion`, `fCoinBase`, `fCoinStake`, `vout`.
    pub fn set_coins(&mut self, txid: &Hash32, coins: &Coins) -> Result<(), CoinsViewDbError> {
        let tx = self.conn.transaction()?;
        if coins.is_pruned() {
            tx.execute(
                "DELETE FROM coins WHERE txid=?1",
                params![txid.0.as_slice()],
            )?;
        } else {
            let value = encode_coins(coins);
            tx.execute(
                "INSERT INTO coins(txid,value) VALUES(?1,?2) ON CONFLICT(txid) DO UPDATE SET value=excluded.value",
                params![txid.0.as_slice(), value],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Original `CCoinsViewDB::HaveCoins`. Key existence, not output
    /// `IsAvailable`. Original key `'c' + txid`.
    pub fn have_coins(&self, txid: &Hash32) -> Result<bool, CoinsViewDbError> {
        let exists: bool = self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM coins WHERE txid=?1)",
            params![txid.0.as_slice()],
            |r| r.get(0),
        )?;
        Ok(exists)
    }

    /// Original `CCoinsViewDB::GetBestBlock`. Original key `'B'`; absent key
    /// returns `NULL`. Testing returns `None`. `hashBestChain`. No `mapBlockIndex`
    /// lookup / `pindexBest`.
    pub fn get_best_block(&self) -> Result<Option<Hash32>, CoinsViewDbError> {
        let raw: Option<Vec<u8>> = self
            .conn
            .query_row("SELECT value FROM coins_meta WHERE key='B'", [], |r| {
                r.get(0)
            })
            .optional()?;
        match raw {
            Some(raw) => {
                // Original value is exactly 32 raw `uint256` bytes; testing
                // rejects malformed data instead of silently padding.
                if raw.len() != 32 {
                    return Err(SerializeError::UnexpectedEnd {
                        needed: 32,
                        remaining: raw.len(),
                    }
                    .into());
                }
                let mut raw32 = [0u8; 32];
                raw32.copy_from_slice(&raw);
                Ok(Some(Hash32::from_wire_bytes(raw32)))
            }
            None => Ok(None),
        }
    }

    /// Original `CCoinsViewDB::SetBestBlock`. `pindex->GetBlockHash`. Original
    /// key `'B'`, raw `uint256`. `pindexBest`.
    pub fn set_best_block(&mut self, pindex: Option<&Hash32>) -> Result<(), CoinsViewDbError> {
        let Some(pindex) = pindex else {
            let tx = self.conn.transaction()?;
            tx.execute("DELETE FROM coins_meta WHERE key='B'", [])?;
            tx.commit()?;
            return Ok(());
        };
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO coins_meta(key,value) VALUES('B',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![pindex.0.as_slice()],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Original `CCoinsViewDB::BatchWrite`. `mapCoins`, `pindex`, `CLevelDBBatch`;
    /// original `BatchWriteCoins`, `BatchWriteHashBestChain`; atomic SQLite
    /// transaction. Pruned coins erase `'c' + txid`; non-pruned write. If
    /// `pindex` is null, leave `'B'` unchanged. `nHeight`. `nVersion`. `nTime`.
    pub fn batch_write(
        &mut self,
        map_coins: &BTreeMap<Hash32, Coins>,
        pindex: Option<&Hash32>,
    ) -> Result<(), CoinsViewDbError> {
        let tx = self.conn.transaction()?;
        for (txid, coins) in map_coins {
            if coins.is_pruned() {
                tx.execute(
                    "DELETE FROM coins WHERE txid=?1",
                    params![txid.0.as_slice()],
                )?;
            } else {
                let value = encode_coins(coins);
                tx.execute(
                    "INSERT INTO coins(txid,value) VALUES(?1,?2) ON CONFLICT(txid) DO UPDATE SET value=excluded.value",
                    params![txid.0.as_slice(), value],
                )?;
            }
        }
        if let Some(pindex) = pindex {
            tx.execute(
                "INSERT INTO coins_meta(key,value) VALUES('B',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                params![pindex.0.as_slice()],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Original `pcoinsTip->Flush()` / `CBlockTreeDB::Flush` parity point in
    /// `SetBestChain`. Testing writes commit per transaction
    /// (`PRAGMA synchronous=FULL`); no write cache to flush. No original
    /// LevelDB `Flush`.
    pub fn flush(&mut self) -> Result<(), CoinsViewDbError> {
        Ok(())
    }
    /// Original `pblocktree->Sync()` parity point. See [`Self::flush`].
    pub fn sync(&mut self) -> Result<(), CoinsViewDbError> {
        Ok(())
    }

    /// Original `CCoinsViewDB::GetStats` over stored (non-pruned) entries in
    /// LevelDB key order (`'c' + wire txid`, i.e. wire-byte order — our
    /// `BTreeMap<Hash32>` order). `best` supplies original
    /// `GetBestBlock()->GetBlockHash()` + `nHeight`; `None` yields zero
    /// hash/height (original dereferences null there). Serialized sizes use
    /// original `CCoins` serialization lengths.
    pub fn get_stats(&self, best: Option<(Hash32, i32)>) -> Result<CoinsStats, CoinsViewDbError> {
        let (map, _) = self.snapshot()?;
        let mut stats = CoinsStats {
            n_height: best.as_ref().map(|b| b.1).unwrap_or(0),
            hash_block: best.map(|b| b.0).unwrap_or(Hash32::ZERO),
            n_transactions: 0,
            n_transaction_outputs: 0,
            n_serialized_size: 0,
            n_total_amount: 0,
            hash_serialized: Hash32::ZERO,
        };
        let mut ss = Vec::new();
        for (txid, coins) in &map {
            ss.extend_from_slice(&txid.0);
            ss.extend(crate::undo::varint_bytes(coins.n_version as i64 as u64));
            ss.push(if coins.f_coin_base { b'c' } else { b'n' });
            ss.extend(crate::undo::varint_bytes(coins.n_height as i64 as u64));
            stats.n_transactions += 1;
            for (i, out) in coins.vout.iter().enumerate() {
                if !out.is_null() {
                    stats.n_transaction_outputs += 1;
                    ss.extend(crate::undo::varint_bytes((i + 1) as u64));
                    ss.extend(out.value.to_le_bytes());
                    let mut script_w = crate::serialize::Writer::new();
                    script_w.bytes(&out.script_pub_key);
                    ss.extend(script_w.bytes);
                    stats.n_total_amount += out.value;
                }
            }
            let value_size = coins.serialize_size_original().unwrap_or(0) as u64;
            stats.n_serialized_size += 32 + value_size;
            ss.extend(crate::undo::varint_bytes(0));
        }
        stats.hash_serialized = Hash32(crate::hash::double_sha256(&ss));
        Ok(stats)
    }

    /// Testing snapshot. Not original `CCoinsStats`.
    pub fn snapshot(&self) -> Result<(BTreeMap<Hash32, Coins>, Option<Hash32>), CoinsViewDbError> {
        let mut stmt = self.conn.prepare("SELECT txid,value FROM coins")?;
        let mut map = BTreeMap::new();
        for row in stmt.query_map([], |r| {
            let txid: Vec<u8> = r.get(0)?;
            let value: Vec<u8> = r.get(1)?;
            Ok((txid, value))
        })? {
            let (txid, value) = row?;
            let mut id = [0u8; 32];
            if txid.len() == 32 {
                id.copy_from_slice(&txid);
            }
            map.insert(Hash32::from_wire_bytes(id), decode_coins(&value)?);
        }
        Ok((map, self.get_best_block()?))
    }
}

/// Original `MEMPOOL_HEIGHT`.
pub const MEMPOOL_HEIGHT: i32 = 0x7FFF_FFFF;

/// Original `CCoinsViewCache` over [`SqliteCoinsView`]: `cacheCoins` map +
/// `pindexTip`. `GetCoins`/`HaveCoins` fetch from base into cache on miss;
/// `Flush` batch-writes cache + tip to base and clears cache only on success.
/// Testing returns clones instead of references/iterators.
pub struct CoinsViewCache<'a> {
    pub base: &'a mut SqliteCoinsView,
    pub cache_coins: BTreeMap<Hash32, Coins>,
    pub pindex_tip: Option<Hash32>,
}
impl<'a> CoinsViewCache<'a> {
    pub fn new(base: &'a mut SqliteCoinsView) -> Self {
        Self {
            base,
            cache_coins: BTreeMap::new(),
            pindex_tip: None,
        }
    }
    fn fetch_coins(&mut self, txid: &Hash32) -> Result<bool, CoinsViewDbError> {
        if self.cache_coins.contains_key(txid) {
            return Ok(true);
        }
        match self.base.get_coins(txid)? {
            Some(coins) => {
                self.cache_coins.insert(txid.clone(), coins);
                Ok(true)
            }
            None => Ok(false),
        }
    }
    pub fn get_coins(&mut self, txid: &Hash32) -> Result<Option<Coins>, CoinsViewDbError> {
        if !self.fetch_coins(txid)? {
            return Ok(None);
        }
        Ok(self.cache_coins.get(txid).cloned())
    }
    pub fn get_coins_mut(&mut self, txid: &Hash32) -> Result<Option<&mut Coins>, CoinsViewDbError> {
        if !self.fetch_coins(txid)? {
            return Ok(None);
        }
        Ok(self.cache_coins.get_mut(txid))
    }
    pub fn set_coins(&mut self, txid: Hash32, coins: Coins) {
        self.cache_coins.insert(txid, coins);
    }
    pub fn have_coins(&mut self, txid: &Hash32) -> Result<bool, CoinsViewDbError> {
        self.fetch_coins(txid)
    }
    pub fn get_best_block(&mut self) -> Result<Option<Hash32>, CoinsViewDbError> {
        if self.pindex_tip.is_none() {
            self.pindex_tip = self.base.get_best_block()?;
        }
        Ok(self.pindex_tip.clone())
    }
    pub fn set_best_block(&mut self, pindex: Option<Hash32>) {
        self.pindex_tip = pindex;
    }
    pub fn batch_write(&mut self, map_coins: &BTreeMap<Hash32, Coins>, pindex: Option<&Hash32>) {
        for (txid, coins) in map_coins {
            self.cache_coins.insert(txid.clone(), coins.clone());
        }
        self.pindex_tip = pindex.cloned();
    }
    pub fn flush(&mut self) -> Result<(), CoinsViewDbError> {
        let f_ok = self
            .base
            .batch_write(&self.cache_coins.clone(), self.pindex_tip.as_ref());
        if f_ok.is_ok() {
            self.cache_coins.clear();
        }
        f_ok
    }
    pub fn get_cache_size(&self) -> usize {
        self.cache_coins.len()
    }
}

/// Original `CCoinsViewMemPool`: base view first, then mempool transactions
/// as `CCoins(tx, MEMPOOL_HEIGHT)`. Does not check spendings by pool txs.
pub struct CoinsViewMemPool<'a> {
    pub base: &'a crate::chain::CoinsView,
    pub mempool: &'a crate::chain::TestingMempool,
}
impl<'a> CoinsViewMemPool<'a> {
    pub fn new(
        base: &'a crate::chain::CoinsView,
        mempool: &'a crate::chain::TestingMempool,
    ) -> Self {
        Self { base, mempool }
    }
    pub fn get_coins(&self, txid: &Hash32) -> Option<Coins> {
        if let Some(coins) = self.base.get_coins(txid) {
            return Some(coins.clone());
        }
        self.mempool
            .lookup(txid)
            .map(|tx| Coins::new(tx, MEMPOOL_HEIGHT))
    }
    pub fn have_coins(&self, txid: &Hash32) -> bool {
        self.mempool.exists(txid) || self.base.have_coins(txid)
    }
}

/// Stored value is the original `CCoins` serialization (same bytes
/// `CCoinsViewDB` writes to LevelDB under `'c' + txid`). Callers only store
/// non-pruned coins (`set_coins`/`batch_write` erase pruned first), for
/// which `serialize_original` is always `Some`.
fn encode_coins(coins: &Coins) -> Vec<u8> {
    coins
        .serialize_original()
        .expect("non-pruned CCoins must serialize")
}

fn decode_coins(data: &[u8]) -> Result<Coins, CoinsViewDbError> {
    Ok(Coins::deserialize_original(data)?)
}

#[cfg(test)]
mod original_atomic_tests {
    use super::*;

    fn h(n: u32) -> Hash32 {
        let mut raw = [0u8; 32];
        raw[..4].copy_from_slice(&n.to_le_bytes());
        Hash32::from_wire_bytes(raw)
    }

    fn test_coins() -> Coins {
        Coins {
            f_coin_base: true,
            f_coin_stake: false,
            n_time: 1,
            vout: vec![crate::transaction::TxOut::new(1, vec![1])],
            n_height: 1,
            n_version: 4,
        }
    }

    #[test]
    fn original_ccoinsviewdb_batch_write_injected_failure_rolls_back_all() {
        let mut db = SqliteCoinsView::open_in_memory().unwrap();
        let mut preexisting = test_coins();
        preexisting.vout = vec![crate::transaction::TxOut::new(5, vec![5])];
        db.set_coins(&h(50), &preexisting).unwrap();
        db.set_best_block(Some(&h(51))).unwrap();
        let before = db.snapshot().unwrap();

        let key = h(2);
        let key_hex = key.0.iter().map(|b| format!("{b:02x}")).collect::<String>();
        db.conn
            .execute_batch(&format!(
                "CREATE TRIGGER injected_coins_failure BEFORE INSERT ON coins WHEN NEW.txid=X'{key_hex}' BEGIN SELECT RAISE(FAIL,'injected'); END;"
            ))
            .unwrap();

        let mut map = BTreeMap::new();
        let mut a = test_coins();
        a.vout = vec![crate::transaction::TxOut::new(1, vec![1])];
        let mut b = test_coins();
        b.f_coin_base = false;
        b.f_coin_stake = true;
        b.vout = vec![crate::transaction::TxOut::new(2, vec![2])];
        map.insert(h(1), a); // `BTreeMap` order: h1 before h2
        map.insert(h(2), b); // injected failure after h1 would have been written

        let result = db.batch_write(&map, Some(&h(99)));
        assert!(result.is_err());
        assert_eq!(db.snapshot().unwrap(), before); // exact rollback, no partial h1 + no `'B'`
    }
}
