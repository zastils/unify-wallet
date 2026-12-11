use std::collections::BTreeMap;

use unify_rust_testing::chain::Coins;
use unify_rust_testing::serialize::Hash32;
use unify_rust_testing::sqlite_coins_view::SqliteCoinsView;
use unify_rust_testing::transaction::TxOut;

fn h(n: u32) -> Hash32 {
    let mut raw = [0u8; 32];
    raw[..4].copy_from_slice(&n.to_le_bytes());
    Hash32::from_wire_bytes(raw)
}

fn coins() -> Coins {
    Coins {
        f_coin_base: true,
        f_coin_stake: false,
        n_time: 1234,
        vout: vec![
            TxOut::new(1, vec![1]),
            TxOut::null(),
            TxOut::new(2, vec![2]),
        ],
        n_height: 5,
        n_version: 4,
    }
}

#[test]
fn original_ccoinsviewdb_get_set_have_best_and_pruned() {
    let mut db = SqliteCoinsView::open_in_memory().unwrap();
    let txid = h(1);
    assert_eq!(db.get_coins(&txid).unwrap(), None);
    assert!(!db.have_coins(&txid).unwrap());
    assert_eq!(db.get_best_block().unwrap(), None);

    let value = coins();
    db.set_coins(&txid, &value).unwrap();
    assert!(db.have_coins(&txid).unwrap());
    assert_eq!(db.get_coins(&txid).unwrap(), Some(value.clone()));
    let read = db.get_coins(&txid).unwrap().unwrap();
    assert!(read.f_coin_base);
    assert!(!read.f_coin_stake);
    assert_eq!(read.n_time, 1234);
    assert_eq!(read.n_height, 5);
    assert_eq!(read.n_version, 4);
    assert_eq!(read.vout, value.vout);

    // Original `IsPruned`; `BatchWriteCoins` erases `'c' + txid`.
    let mut pruned = Coins::empty();
    pruned.vout = vec![TxOut::null(), TxOut::null()];
    assert!(pruned.is_pruned());
    db.set_coins(&txid, &pruned).unwrap();
    assert!(!db.have_coins(&txid).unwrap());
    assert_eq!(db.get_coins(&txid).unwrap(), None);

    let best = h(99);
    db.set_best_block(Some(&best)).unwrap();
    assert_eq!(db.get_best_block().unwrap(), Some(best.clone()));
    let replacement = h(100);
    db.set_best_block(Some(&replacement)).unwrap();
    assert_eq!(db.get_best_block().unwrap(), Some(replacement));
}

#[test]
fn original_ccoinsviewdb_batch_write_atomic_multiple_coins_and_best_block() {
    let mut db = SqliteCoinsView::open_in_memory().unwrap();
    let existing = h(1);
    let mut existing_coins = coins();
    existing_coins.vout = vec![TxOut::new(1, vec![1])];
    db.set_coins(&existing, &existing_coins).unwrap();
    db.set_best_block(Some(&h(50))).unwrap();

    let mut map = BTreeMap::new();
    let mut a = coins();
    a.vout = vec![TxOut::new(1, vec![1])];
    let mut b = coins();
    b.f_coin_base = false;
    b.f_coin_stake = true;
    b.vout = vec![TxOut::empty(), TxOut::new(1, vec![1])]; // `vout[0].IsEmpty`, but output available so not `IsPruned`
    let mut pruned = Coins::empty();
    pruned.vout = vec![TxOut::null()];
    map.insert(h(2), a.clone());
    map.insert(h(3), b.clone());
    map.insert(h(4), pruned.clone()); // erase `'c' + txid`
    map.insert(existing.clone(), pruned); // remove existing

    let best = h(77);
    db.batch_write(&map, Some(&best)).unwrap();
    assert!(db.have_coins(&h(2)).unwrap());
    assert!(db.have_coins(&h(3)).unwrap());
    assert!(!db.have_coins(&h(4)).unwrap());
    assert!(!db.have_coins(&existing).unwrap());
    assert_eq!(db.get_coins(&h(2)).unwrap(), Some(a));
    assert_eq!(db.get_coins(&h(3)).unwrap(), Some(b));
    assert_eq!(db.get_best_block().unwrap(), Some(best));

    // `pindex=NULL` leaves `'B'` unchanged; map still processed.
    let mut map = BTreeMap::new();
    let mut c = coins();
    c.vout = vec![TxOut::new(1, vec![])];
    map.insert(h(9), c.clone());
    let previous_best = db.get_best_block().unwrap();
    db.batch_write(&map, None).unwrap();
    assert_eq!(db.get_best_block().unwrap(), previous_best);
    assert_eq!(db.get_coins(&h(9)).unwrap(), Some(c));
}

fn h32(n: u32) -> Hash32 {
    let mut raw = [0u8; 32];
    raw[..4].copy_from_slice(&n.to_le_bytes());
    Hash32::from_wire_bytes(raw)
}

#[test]
fn original_ccoins_serialize_unserialize_mask_pruned_and_cleanup() {
    use unify_rust_testing::transaction::TxOut;

    // Pruned (all null / empty): original assert fires -> None.
    assert_eq!(Coins::empty().serialize_original(), None);
    let mut pruned = Coins::empty();
    pruned.vout = vec![TxOut::null(), TxOut::null()];
    assert_eq!(pruned.serialize_original(), None);
    assert_eq!(pruned.serialize_size_original(), None);

    // First null, second present: fSecond path, mask code 0.
    let mut c = Coins::empty();
    c.f_coin_base = true;
    c.n_time = 1234;
    c.n_height = 5;
    c.n_version = 4;
    c.vout = vec![TxOut::null(), TxOut::new(10, vec![0x51])];
    let bytes = c.serialize_original().unwrap();
    assert_eq!(Some(bytes.len()), c.serialize_size_original());
    let back = Coins::deserialize_original(&bytes).unwrap();
    assert_eq!(back, c);

    // Many outputs with holes beyond index 1: mask bytes + cleanup of
    // trailing nulls on deserialize.
    let mut c2 = Coins::empty();
    c2.f_coin_stake = true;
    c2.n_time = 99;
    c2.n_height = 7;
    c2.n_version = 3;
    c2.vout = vec![
        TxOut::null(),
        TxOut::null(),
        TxOut::new(1, vec![1]),
        TxOut::null(),
        TxOut::new(2, vec![2]),
        TxOut::null(),
        TxOut::null(),
        TxOut::null(),
        TxOut::null(),
        TxOut::null(),
        TxOut::null(),
        TxOut::new(3, vec![3]),
        TxOut::null(),
        TxOut::null(),
    ];
    assert_eq!(c2.calc_mask_size(), (2, 2)); // bytes covering idx2.. and idx10..
    let bytes2 = c2.serialize_original().unwrap();
    let back2 = Coins::deserialize_original(&bytes2).unwrap();
    // Cleanup drops trailing nulls (idx12,13 beyond last present idx11).
    assert_eq!(back2.vout.len(), 12);
    assert_eq!(back2.vout[11], TxOut::new(3, vec![3]));
    assert!(back2.f_coin_stake);
    assert!(!back2.f_coin_base);
    assert_eq!(back2.n_time, 99);
    assert_eq!(back2.n_height, 7);
    assert_eq!(back2.n_version, 3);
    // Roundtrip stable after cleanup.
    assert_eq!(back2.serialize_original().unwrap(), bytes2);

    // Truncated / trailing data rejected.
    assert!(Coins::deserialize_original(&bytes2[..bytes2.len() - 1]).is_err());
    let mut trailing = bytes2.clone();
    trailing.push(0);
    assert!(Coins::deserialize_original(&trailing).is_err());
}

#[test]
fn original_ccoinsviewdb_get_stats_counts_sizes_amounts_and_ordered_hash() {
    let mut db = SqliteCoinsView::open_in_memory().unwrap();
    let mut a = Coins::empty();
    a.f_coin_base = true;
    a.n_time = 10;
    a.n_height = 3;
    a.n_version = 4;
    a.vout = vec![
        TxOut::new(100, vec![1]),
        TxOut::null(),
        TxOut::new(50, vec![2]),
    ];
    let mut b = Coins::empty();
    b.n_time = 11;
    b.n_height = 4;
    b.n_version = 4;
    b.vout = vec![TxOut::null(), TxOut::new(7, vec![3])];

    // Insert in reverse wire order; stats iterate in wire-byte txid order.
    db.set_coins(&h32(2), &b).unwrap();
    db.set_coins(&h32(1), &a).unwrap();
    let best = h32(9);
    let stats = db.get_stats(Some((best.clone(), 42))).unwrap();
    assert_eq!(stats.n_height, 42);
    assert_eq!(stats.hash_block, best);
    assert_eq!(stats.n_transactions, 2);
    assert_eq!(stats.n_transaction_outputs, 3);
    assert_eq!(stats.n_total_amount, 100 + 50 + 7);
    let expected_size = (32 + a.serialize_size_original().unwrap() as u64)
        + (32 + b.serialize_size_original().unwrap() as u64);
    assert_eq!(stats.n_serialized_size, expected_size);
    assert_ne!(stats.hash_serialized, Hash32::ZERO);

    // Insertion order does not change the serialized hash.
    let mut db2 = SqliteCoinsView::open_in_memory().unwrap();
    db2.set_coins(&h32(1), &a).unwrap();
    db2.set_coins(&h32(2), &b).unwrap();
    assert_eq!(db2.get_stats(Some((best.clone(), 42))).unwrap(), stats);

    // Empty store: zero counts, hash of empty stream.
    let empty = SqliteCoinsView::open_in_memory().unwrap();
    let s0 = empty.get_stats(None).unwrap();
    assert_eq!(s0.n_transactions, 0);
    assert_eq!(s0.n_total_amount, 0);
    assert_eq!(
        s0.hash_serialized,
        Hash32(unify_rust_testing::hash::double_sha256(&[]))
    );
}

#[test]
fn original_ccoinsviewdb_stored_bytes_are_original_ccoins_serialization() {
    let mut db = SqliteCoinsView::open_in_memory().unwrap();
    let txid = h32(7);
    let value = coins();
    let expected = value.serialize_original().unwrap();
    db.set_coins(&txid, &value).unwrap();
    let read = db.get_coins(&txid).unwrap().unwrap();
    assert_eq!(read.serialize_original().unwrap(), expected);
    assert_eq!(read, value);
}

#[test]
fn original_ccoinsviewcache_fetch_set_flush_and_best_block_caching() {
    use unify_rust_testing::sqlite_coins_view::CoinsViewCache;

    let mut base = SqliteCoinsView::open_in_memory().unwrap();
    let txid = h32(1);
    let value = coins();
    base.set_coins(&txid, &value).unwrap();
    base.set_best_block(Some(&h32(9))).unwrap();

    let mut cache = CoinsViewCache::new(&mut base);
    // Miss in cache, fetch from base populates cache.
    assert!(!cache.have_coins(&h32(99)).unwrap());
    assert_eq!(cache.get_cache_size(), 0);
    assert_eq!(cache.get_coins(&txid).unwrap(), Some(value.clone()));
    assert_eq!(cache.get_cache_size(), 1);
    // Mutate through cache reference.
    cache.get_coins_mut(&txid).unwrap().unwrap().n_height = 77;
    assert_eq!(cache.get_coins(&txid).unwrap().unwrap().n_height, 77);
    // Base unchanged until Flush.
    assert_eq!(
        cache.base.get_coins(&txid).unwrap().unwrap().n_height,
        value.n_height
    );

    // Best block cached from base on first GetBestBlock.
    assert_eq!(cache.get_best_block().unwrap(), Some(h32(9)));
    // SetBestBlock overrides cache only.
    cache.set_best_block(Some(h32(10)));
    assert_eq!(cache.get_best_block().unwrap(), Some(h32(10)));
    assert_eq!(cache.base.get_best_block().unwrap(), Some(h32(9)));

    // BatchWrite into cache (tip assigned), then Flush persists + clears.
    let mut map = std::collections::BTreeMap::new();
    let mut extra = coins();
    extra.n_height = 3;
    map.insert(h32(2), extra.clone());
    cache.batch_write(&map, Some(&h32(11)));
    assert_eq!(cache.get_cache_size(), 2);
    cache.flush().unwrap();
    assert_eq!(cache.get_cache_size(), 0);
    assert_eq!(cache.base.get_coins(&txid).unwrap().unwrap().n_height, 77);
    assert_eq!(cache.base.get_coins(&h32(2)).unwrap(), Some(extra));
    assert_eq!(cache.base.get_best_block().unwrap(), Some(h32(11)));
}

#[test]
fn original_ccoinsviewmempool_base_first_then_pool_with_mempool_height() {
    use unify_rust_testing::chain::TestingMempool;
    use unify_rust_testing::sqlite_coins_view::{CoinsViewMemPool, MEMPOOL_HEIGHT};
    use unify_rust_testing::transaction::OutPoint;
    use unify_rust_testing::transaction::{Transaction, TxIn, TxOut};

    let mut view = unify_rust_testing::chain::CoinsView::new();
    let base_coins = coins();
    view.set_coins(h32(1), base_coins.clone());

    let mut pool_tx = Transaction::new();
    pool_tx.version = 4;
    pool_tx.time = 10;
    pool_tx
        .vin
        .push(TxIn::new(OutPoint::new(h32(50), 0), vec![1], u32::MAX));
    pool_tx.vout.push(TxOut::new(5, vec![1]));
    let pool_hash = pool_tx.hash();

    let mut pool = TestingMempool::new();
    pool.add_unchecked(pool_hash.clone(), pool_tx.clone());

    let mp_view = CoinsViewMemPool::new(&view, &pool);
    // Base wins for base txid.
    assert_eq!(mp_view.get_coins(&h32(1)), Some(base_coins));
    // Pool-only tx appears with MEMPOOL_HEIGHT.
    let got = mp_view.get_coins(&pool_hash).unwrap();
    assert_eq!(got.n_height, MEMPOOL_HEIGHT);
    assert_eq!(got.n_version, 4);
    assert_eq!(got.vout, pool_tx.vout);
    assert!(mp_view.have_coins(&pool_hash));
    assert!(mp_view.have_coins(&h32(1)));
    assert!(!mp_view.have_coins(&h32(99)));
    assert_eq!(mp_view.get_coins(&h32(99)), None);
}
