use unify_rust_testing::block::Block;
use unify_rust_testing::disk_io::{
    append_block_to_disk, block_disk_tx_positions, compact_size_len, BlockFileAllocator,
    DiskBlockPos, DiskTxPos,
};
use unify_rust_testing::serialize::Hash32;
use unify_rust_testing::sqlite_tx_index::*;
use unify_rust_testing::transaction::{OutPoint, StreamOptions, Transaction, TxIn, TxOut};

fn sample_tx(seed: u8) -> Transaction {
    let mut tx = Transaction::new();
    tx.version = 4;
    tx.time = 10;
    tx.vin
        .push(TxIn::new(OutPoint::null(), vec![seed, 1], u32::MAX));
    tx.vout.push(TxOut::new(1, vec![0x51, seed]));
    tx
}

fn sample_block() -> Block {
    let mut block = Block::new();
    block.header.version = 3;
    block.transactions = vec![sample_tx(1), sample_tx(2), sample_tx(3)];
    block
}

fn tmp_dir() -> std::path::PathBuf {
    tmp_dir_named("")
}
fn tmp_dir_named(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "unify-rust-disk-tx-test-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn original_connect_block_disk_tx_positions_offsets_and_txids() {
    let block = sample_block();
    let block_pos = DiskBlockPos::new(0, 8);
    let positions = block_disk_tx_positions(block_pos.clone(), &block);
    assert_eq!(positions.len(), 3);
    let mut n_tx_offset = compact_size_len(3) as u32;
    for (i, (txid, pos)) in positions.iter().enumerate() {
        assert_eq!(*txid, block.transactions[i].hash());
        assert_eq!(pos.block_pos, block_pos);
        assert_eq!(pos.n_tx_offset, n_tx_offset);
        n_tx_offset += block.transactions[i].serialized_size(StreamOptions::DISK_CURRENT) as u32;
    }
    assert_eq!(
        n_tx_offset,
        block
            .transactions
            .iter()
            .map(|tx| tx.serialized_size(StreamOptions::DISK_CURRENT))
            .sum::<usize>() as u32
            + compact_size_len(3) as u32
    );
}

#[test]
fn sqlite_tx_index_read_write_and_get_transaction_from_disk() {
    let dir = tmp_dir();
    let block = sample_block();
    let mut allocator = BlockFileAllocator::default();
    let block_pos = append_block_to_disk(&dir, &mut allocator, &block, 0, 0).unwrap();
    let mut db = SqliteTxIndexStore::open_in_memory().unwrap();
    let positions = block_disk_tx_positions(block_pos, &block);
    db.write_tx_index(&positions).unwrap();
    for (i, (txid, pos)) in positions.iter().enumerate() {
        let read_pos = db.read_tx_index(txid).unwrap().unwrap();
        assert_eq!(read_pos, *pos);
        let (tx, hash_block) = get_transaction_from_disk(&dir, txid, &read_pos).unwrap();
        assert_eq!(tx, block.transactions[i]);
        assert_eq!(hash_block, block.hash());
    }
    let replacement = DiskTxPos::new(DiskBlockPos::new(1, 2), 3);
    let txid = block.transactions[0].hash();
    db.write_tx_index(&[(txid.clone(), replacement.clone())])
        .unwrap();
    assert_eq!(db.read_tx_index(&txid).unwrap(), Some(replacement));
    assert!(db.read_tx_index(&Hash32::ZERO).unwrap().is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn original_generated_disk_tx_pos_sequence_byte_for_byte_txids_and_sizes() {
    let original = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/disk_tx_pos_sequence_original.txt"
    ))
    .unwrap();
    let original_first = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/disk_tx_pos_original.hex"
    ))
    .unwrap();
    let mut original_txids = Vec::new();
    let mut original_offsets = Vec::new();
    let mut original_sizes = Vec::new();
    let mut original_serialized = Vec::new();
    for line in original.lines() {
        if let Some(rest) = line.strip_prefix("serialized_pos=") {
            original_serialized.push(rest.to_string());
            continue;
        }
        for field in line.split(' ') {
            if let Some(v) = field.strip_prefix("txid=") {
                original_txids.push(v.to_string());
            }
            if let Some(v) = field.strip_prefix("nTxOffset=") {
                original_offsets.push(v.parse::<u32>().unwrap());
            }
            if let Some(v) = field.strip_prefix("serialized_size=") {
                original_sizes.push(v.parse::<usize>().unwrap());
            }
        }
    }
    let mut block = sample_block();
    block.transactions.clear(); // Rebuild original txs matching original helper.
    for seed in [1u8, 2, 3] {
        let mut tx = Transaction::new();
        tx.version = 4;
        tx.time = 10;
        tx.lock_time = 0;
        tx.vin
            .push(TxIn::new(OutPoint::null(), vec![seed, 1], u32::MAX));
        tx.vout.push(TxOut::new(1, vec![0x51, seed]));
        block.transactions.push(tx);
    }
    let positions = block_disk_tx_positions(DiskBlockPos::new(0, 8), &block);
    let actual_offsets = positions
        .iter()
        .map(|(_, p)| p.n_tx_offset)
        .collect::<Vec<_>>();
    let actual_txids = positions
        .iter()
        .map(|(txid, _)| txid.to_display_hex())
        .collect::<Vec<_>>();
    let actual_sizes = block
        .transactions
        .iter()
        .map(|tx| tx.serialized_size(StreamOptions::DISK_CURRENT))
        .collect::<Vec<_>>();
    assert_eq!(actual_offsets, original_offsets);
    assert_eq!(actual_txids, original_txids);
    assert_eq!(actual_sizes, original_sizes);
    let actual_serialized = positions
        .iter()
        .map(|(_, p)| {
            unify_rust_testing::serialize::hex_encode(
                &unify_rust_testing::disk_io::serialize_disk_tx_pos(p).unwrap(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(actual_serialized, original_serialized);
    assert_eq!(original_first.trim(), original_serialized[0]);
}

#[test]
fn original_write_tx_index_atomic_batch_injected_failure_rolls_back() {
    let mut db = SqliteTxIndexStore::open_in_memory().unwrap();
    let entries = vec![
        (
            Hash32::from_wire_bytes([1; 32]),
            DiskTxPos::new(DiskBlockPos::new(0, 8), 1),
        ),
        (
            Hash32::from_wire_bytes([2; 32]),
            DiskTxPos::new(DiskBlockPos::new(0, 8), 69),
        ),
        (
            Hash32::from_wire_bytes([3; 32]),
            DiskTxPos::new(DiskBlockPos::new(0, 8), 137),
        ),
    ];
    let result = db.write_tx_index_injected(&entries, true);
    assert!(matches!(result, Err(TxIndexError::Injected)));
    for (txid, _) in &entries {
        assert!(db.read_tx_index(txid).unwrap().is_none());
    }
    db.write_tx_index(&entries).unwrap();
    for (txid, pos) in &entries {
        assert_eq!(db.read_tx_index(txid).unwrap(), Some(pos.clone()));
    }
}

#[test]
fn original_get_transaction_mempool_txindex_slow_and_misses() {
    use unify_rust_testing::chain::TestingMempool;

    let dir = tmp_dir_named("gettx");
    let block = sample_block();
    let mut allocator = BlockFileAllocator::default();
    let block_pos = append_block_to_disk(&dir, &mut allocator, &block, 0, 0).unwrap();
    let mut db = SqliteTxIndexStore::open_in_memory().unwrap();
    let positions = block_disk_tx_positions(block_pos, &block);
    db.write_tx_index(&positions).unwrap();

    let txid0 = block.transactions[0].hash();
    let txid1 = block.transactions[1].hash();

    // Mempool hit wins even with fTxIndex on; hashBlock zero (original untouched).
    let mut pool = TestingMempool::new();
    let mut pool_tx = block.transactions[1].clone();
    pool_tx.vout[0].value = 999;
    let pool_txid = pool_tx.hash();
    pool.add_unchecked(pool_txid.clone(), pool_tx.clone());
    let (got, hb) = get_transaction(&pool, &db, &dir, true, &pool_txid, false, None)
        .unwrap()
        .unwrap();
    assert_eq!(got, pool_tx);
    assert_eq!(hb, Hash32::ZERO);

    // TxIndex disk path.
    let (got, hb) = get_transaction(&pool, &db, &dir, true, &txid0, false, None)
        .unwrap()
        .unwrap();
    assert_eq!(got, block.transactions[0]);
    assert_eq!(hb, block.hash());

    // fTxIndex off + no slow -> not found even though indexed.
    assert_eq!(
        get_transaction(&pool, &db, &dir, false, &txid0, false, None).unwrap(),
        None
    );

    // Slow lookup supplies block scan result when index misses / is disabled.
    let slow = |hash: &Hash32| {
        block
            .transactions
            .iter()
            .find(|t| &t.hash() == hash)
            .map(|t| (t.clone(), block.hash()))
    };
    let (got, hb) = get_transaction(&pool, &db, &dir, false, &txid1, true, Some(&slow))
        .unwrap()
        .unwrap();
    assert_eq!(got, block.transactions[1]);
    assert_eq!(hb, block.hash());
    // Slow disabled -> None.
    assert_eq!(
        get_transaction(&pool, &db, &dir, false, &txid1, false, Some(&slow)).unwrap(),
        None
    );
    // Unknown hash everywhere -> None.
    assert_eq!(
        get_transaction(&pool, &db, &dir, true, &Hash32::ZERO, true, Some(&slow)).unwrap(),
        None
    );
    std::fs::remove_dir_all(dir).unwrap();
}
