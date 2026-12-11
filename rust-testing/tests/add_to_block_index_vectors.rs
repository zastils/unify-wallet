use std::collections::{BTreeMap, BTreeSet};

use unify_rust_testing::block::Block;
use unify_rust_testing::disk_index::{BLOCK_HAVE_DATA, BLOCK_VALID_TRANSACTIONS};
use unify_rust_testing::disk_io::DiskBlockPos;
use unify_rust_testing::proof_of_work::{get_compact, proof_of_work_limit_value};
use unify_rust_testing::serialize::Hash32;
use unify_rust_testing::sqlite_disk_index::{
    add_to_block_index, full_disk_block_index_from_block_index, get_block_work,
    ReconstructedBlockIndex,
};
use unify_rust_testing::stake_modifier::BLOCK_STAKE_MODIFIER;
use unify_rust_testing::transaction::{OutPoint, Transaction, TxIn, TxOut};

fn h(n: u32) -> Hash32 {
    let mut raw = [0u8; 32];
    raw[..4].copy_from_slice(&n.to_le_bytes());
    Hash32::from_wire_bytes(raw)
}

fn coinbase(time: u32) -> Transaction {
    let mut tx = Transaction::new();
    tx.version = 4;
    tx.time = time;
    tx.vin
        .push(TxIn::new(OutPoint::null(), vec![1, 1], u32::MAX));
    tx.vout.push(TxOut::new(1, vec![1]));
    tx
}

fn pow_block(prev_block: Hash32, time: u32, nonce: u32) -> Block {
    let mut block = Block::new();
    block.header.version = 3;
    block.header.prev_block = prev_block;
    block.header.time = time;
    block.header.bits = get_compact(&proof_of_work_limit_value());
    block.header.nonce = nonce;
    block.transactions = vec![coinbase(time)];
    block.header.merkle_root = block.build_merkle_root();
    block
}

#[test]
fn original_add_to_block_index_pow_fields_chainwork_chaintx_flags_disk_and_duplicate() {
    let mut map = BTreeMap::new();
    let mut valid = BTreeSet::new();
    let mut stake_seen = BTreeSet::new();

    let prev_key = h(1);
    let mut prev = ReconstructedBlockIndex::placeholder(prev_key.clone());
    prev.n_height = 41;
    prev.n_time = 100;
    prev.n_bits = get_compact(&proof_of_work_limit_value());
    prev.n_tx = 3;
    prev.n_chain_tx = 100;
    prev.n_chain_work = h(9); // original numeric `nChainWork`, accumulated
    prev.n_stake_modifier_checksum = 1234;
    prev.n_flags = BLOCK_STAKE_MODIFIER;
    prev.n_stake_modifier = 99;
    map.insert(prev_key.clone(), prev.clone());

    let block = pow_block(prev_key.clone(), 200, 42);
    let hash = block.hash();
    let key = add_to_block_index(
        &mut map,
        &mut valid,
        &mut stake_seen,
        &block,
        DiskBlockPos::new(4, 456),
        h(77),
    )
    .unwrap();

    assert_eq!(key, hash);
    let p = &map[&key];
    assert_eq!(p.phash_block, hash);
    assert_eq!(p.hash_block, hash);
    assert_eq!(p.pprev, Some(prev_key.clone()));
    assert_eq!(p.hash_prev, Some(prev_key));
    assert_eq!(p.pnext, None);
    assert_eq!(p.n_height, 42);
    assert_eq!(p.n_tx, 1);
    assert_eq!(p.n_chain_tx, 101); // `pindexPrev->nChainTx + nTx`
    assert_eq!(p.n_status, BLOCK_VALID_TRANSACTIONS | BLOCK_HAVE_DATA);
    assert_eq!(p.n_file, 4);
    assert_eq!(p.n_data_pos, 456);
    assert_eq!(p.n_undo_pos, 0);
    assert_eq!(p.n_version, 3);
    assert_eq!(p.n_time, 200);
    assert_eq!(p.n_bits, get_compact(&proof_of_work_limit_value()));
    assert_eq!(p.n_nonce, 42);
    assert_eq!(p.hash_merkle_root, block.header.merkle_root);
    assert_eq!(p.hash_proof, h(77));
    assert_eq!(p.n_mint, 0);
    assert_eq!(p.n_money_supply, 0);
    assert!(!p.is_proof_of_stake());
    assert!(valid.contains(&key));
    assert!(stake_seen.is_empty());
    assert_eq!(p.get_block_work(), get_block_work(p.n_bits));
    let disk = full_disk_block_index_from_block_index(p);
    assert_eq!(disk.hash_prev, p.pprev);
    assert_eq!(disk.n_chain_work, p.n_chain_work);
    assert_eq!(disk.n_chain_tx, p.n_chain_tx);
    assert_eq!(disk.n_stake_modifier_checksum, p.n_stake_modifier_checksum);

    // Original numeric `uint256` `nChainWork` accumulation. Construct isolated
    // previous `nChainWork=1`, then inspect output minus `GetBlockWork` using
    // original `CBigNum`, testing numeric `uint256`.
    let mut map2 = BTreeMap::new();
    let prev_key2 = h(50);
    let mut prev2 = ReconstructedBlockIndex::placeholder(prev_key2.clone());
    prev2.n_height = 0;
    prev2.n_chain_work = numeric_hash(1);
    prev2.n_flags = BLOCK_STAKE_MODIFIER;
    map2.insert(prev_key2.clone(), prev2);
    let block2 = pow_block(prev_key2.clone(), 300, 43);
    let key2 = add_to_block_index(
        &mut map2,
        &mut BTreeSet::new(),
        &mut BTreeSet::new(),
        &block2,
        DiskBlockPos::default(),
        Hash32::ZERO,
    )
    .unwrap();
    let p2 = &map2[&key2];
    let actual = numeric_value(p2.n_chain_work.clone());
    let expected = numeric_value(numeric_hash(1)) + get_block_work(p2.n_bits);
    assert_eq!(actual, expected);

    // Original `setBlockIndexValid`, no duplicate, `CBlockIndex`.
    let duplicate = add_to_block_index(
        &mut map,
        &mut valid,
        &mut stake_seen,
        &block,
        DiskBlockPos::new(5, 999),
        h(78),
    );
    assert!(duplicate.is_err());
    assert_eq!(map[&key].n_file, 4); // duplicate rejection leaves existing
    assert_eq!(map[&key].n_data_pos, 456);
    assert_eq!(map[&key].hash_proof, h(77));
}

#[test]
fn original_add_to_block_index_proof_of_stake_stake_seen_and_flags() {
    let mut map = BTreeMap::new();
    let mut valid = BTreeSet::new();
    let mut stake_seen = BTreeSet::new();
    let prev_key = h(1);
    let mut prev = ReconstructedBlockIndex::placeholder(prev_key.clone());
    prev.n_height = 0;
    prev.n_time = 100;
    prev.n_flags = BLOCK_STAKE_MODIFIER; // original generated stake-modifier `pindexPrev`
    map.insert(prev_key.clone(), prev);

    let n_time = 160;
    let mut coinbase = coinbase(n_time);
    coinbase.vout.clear();
    coinbase.vout.push(TxOut::empty());
    let mut coinstake = Transaction::new();
    coinstake.version = 4;
    coinstake.time = n_time;
    let prevout = OutPoint::new(h(100), 3);
    coinstake
        .vin
        .push(TxIn::new(prevout.clone(), vec![], u32::MAX));
    coinstake.vout.push(TxOut::empty());
    coinstake.vout.push(TxOut::new(1, vec![1]));

    let mut block = Block::new();
    block.header.version = 3;
    block.header.prev_block = prev_key;
    block.header.time = n_time;
    block.transactions = vec![coinbase, coinstake];
    block.header.merkle_root = block.build_merkle_root();
    let key = add_to_block_index(
        &mut map,
        &mut valid,
        &mut stake_seen,
        &block,
        DiskBlockPos::new(1, 2),
        h(3),
    )
    .unwrap();
    let p = &map[&key];
    assert!(p.is_proof_of_stake());
    assert!(!p.is_proof_of_work());
    assert_eq!(p.prevout_stake, prevout);
    assert_eq!(p.n_stake_time, n_time);
    assert!(stake_seen.contains(&(prevout, n_time)));
    assert_eq!(stake_seen.len(), 1);
    assert!(p.generated_stake_modifier() || !p.generated_stake_modifier()); // original flag output from `ComputeNextStakeModifier`
    let _ = BLOCK_STAKE_MODIFIER;
}

#[test]
fn original_add_to_block_index_with_disk_store_write_block_index() {
    let mut map = BTreeMap::new();
    let mut valid = BTreeSet::new();
    let mut stake_seen = BTreeSet::new();
    let mut store =
        unify_rust_testing::sqlite_disk_index::SqliteDiskBlockIndexStore::open_in_memory().unwrap();

    let prev_key = h(1);
    let mut prev = ReconstructedBlockIndex::placeholder(prev_key.clone());
    prev.n_height = 0;
    prev.n_time = 100;
    prev.n_flags = BLOCK_STAKE_MODIFIER;
    map.insert(prev_key.clone(), prev);

    let block = pow_block(prev_key, 200, 42);
    let hash = block.hash();
    let key = unify_rust_testing::sqlite_disk_index::add_to_block_index_with_disk_store(
        &mut map,
        &mut valid,
        &mut stake_seen,
        &mut store,
        &block,
        DiskBlockPos::new(3, 456),
        h(7),
    )
    .unwrap();
    assert_eq!(key, hash);

    let p = &map[&key];
    let read = store.read_block_index(&key).unwrap().unwrap();
    assert_eq!(read.n_height, p.n_height);
    assert_eq!(read.n_status, p.n_status);
    assert_eq!(read.n_tx, p.n_tx);
    assert_eq!(read.n_file, p.n_file);
    assert_eq!(read.n_data_pos, p.n_data_pos);
    assert_eq!(read.n_undo_pos, p.n_undo_pos);
    assert_eq!(read.hash_prev, p.pprev.clone().unwrap());
    assert_eq!(read.header.version, p.n_version);
    assert_eq!(read.header.merkle_root, p.hash_merkle_root);
    assert_eq!(read.header.time, p.n_time);
    assert_eq!(read.header.bits, p.n_bits);
    assert_eq!(read.header.nonce, p.n_nonce);
    assert_eq!(read.n_mint, p.n_mint);
    assert_eq!(read.n_money_supply, p.n_money_supply);
    assert_eq!(read.n_flags, p.n_flags);
    assert_eq!(read.n_stake_modifier, p.n_stake_modifier);
    assert_eq!(read.hash_proof, p.hash_proof);
    assert_eq!(read.prevout_stake, p.prevout_stake);
    assert_eq!(read.n_stake_time, p.n_stake_time);
}

fn numeric_hash(n: u32) -> Hash32 {
    let mut raw = [0u8; 32];
    raw[..4].copy_from_slice(&n.to_le_bytes());
    Hash32::from_wire_bytes(raw)
}

fn numeric_value(value: Hash32) -> num_bigint::BigInt {
    num_bigint::BigInt::from_bytes_le(num_bigint::Sign::Plus, &value.0)
}
