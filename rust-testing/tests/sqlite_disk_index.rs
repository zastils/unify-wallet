use num_bigint::{BigInt, Sign};
use unify_rust_testing::disk_index::*;
use unify_rust_testing::proof_of_work::{get_compact, proof_of_work_limit_value};
use unify_rust_testing::serialize::Hash32;
use unify_rust_testing::sqlite_disk_index::*;
use unify_rust_testing::stake_modifier::{BLOCK_PROOF_OF_STAKE, BLOCK_STAKE_MODIFIER};
use unify_rust_testing::transaction::OutPoint;

fn h(n: u8) -> Hash32 {
    Hash32::from_wire_bytes([n; 32])
}

fn disk(height: i32, n_flags: u32, n_bits: u32) -> DiskBlockIndex {
    let mut index = DiskBlockIndex::new();
    index.n_height = height;
    index.n_status = BLOCK_VALID_SCRIPTS | BLOCK_HAVE_DATA | BLOCK_HAVE_UNDO;
    index.n_tx = 1;
    index.n_file = 1;
    index.n_data_pos = 456;
    index.n_undo_pos = 789;
    index.header.version = 3;
    index.hash_prev = Hash32::ZERO;
    index.header.merkle_root = h(2);
    index.header.time = 1_497_449_710;
    index.header.bits = n_bits;
    index.header.nonce = 99;
    index.n_mint = 12345;
    index.n_money_supply = 123456789;
    index.n_flags = n_flags;
    index.n_stake_modifier = 0xaabbccdd11223344;
    index.hash_proof = h(3);
    index.prevout_stake = OutPoint::new(h(4), 7);
    index.n_stake_time = 123;
    index
}

fn original_fields_match(index: &DiskBlockIndex, restored: &ReconstructedBlockIndex) {
    let hash = disk_block_index_get_hash(index);
    assert_eq!(restored.phash_block, hash);
    assert_eq!(restored.hash_block, hash);
    assert_eq!(restored.pprev, None);
    assert_eq!(restored.hash_prev, None);
    assert_eq!(restored.n_height, index.n_height);
    assert_eq!(restored.n_file, index.n_file);
    assert_eq!(restored.n_data_pos, index.n_data_pos);
    assert_eq!(restored.n_undo_pos, index.n_undo_pos);
    assert_eq!(restored.n_version, index.header.version);
    assert_eq!(restored.hash_merkle_root, index.header.merkle_root);
    assert_eq!(restored.n_time, index.header.time);
    assert_eq!(restored.n_bits, index.header.bits);
    assert_eq!(restored.n_nonce, index.header.nonce);
    assert_eq!(restored.n_status, index.n_status);
    assert_eq!(restored.n_tx, index.n_tx);
    assert_eq!(restored.n_mint, index.n_mint);
    assert_eq!(restored.n_money_supply, index.n_money_supply);
    assert_eq!(restored.n_flags, index.n_flags);
    assert_eq!(restored.n_stake_modifier, index.n_stake_modifier);
    assert_eq!(restored.hash_proof, index.hash_proof);
    if index.is_proof_of_stake() {
        assert_eq!(restored.prevout_stake, index.prevout_stake);
        assert_eq!(restored.n_stake_time, index.n_stake_time);
    }
}

#[test]
fn original_disk_block_index_store_and_reconstruction_pow_pos() {
    let n_bits = get_compact(&proof_of_work_limit_value());
    let mut pow = disk(1, BLOCK_STAKE_MODIFIER, n_bits);
    pow.prevout_stake = OutPoint::null();
    pow.n_stake_time = 0;
    let pos = disk(1, BLOCK_STAKE_MODIFIER | BLOCK_PROOF_OF_STAKE, n_bits);
    for index in [pow, pos] {
        let mut store = SqliteDiskBlockIndexStore::open_in_memory().unwrap();
        let hash = disk_block_index_get_hash(&index);
        store.write_block_index(&index).unwrap();
        let read = store.read_block_index(&hash).unwrap().unwrap();
        assert_eq!(read, index);
        let loaded = store.load_block_index_guts().unwrap();
        assert_eq!(loaded, vec![index.clone()]);
        let reconstructed = reconstruct_block_index(&loaded, Some(hash.clone())).unwrap();
        let restored = reconstructed.map_block_index.get(&hash).unwrap();
        original_fields_match(&index, restored);
        assert_eq!(
            restored.n_chain_work,
            get_block_work_hash(index.header.bits)
        );
        let chainwork = BigInt::from_bytes_le(Sign::Plus, &restored.n_chain_work.0);
        assert_eq!(chainwork, get_block_work(index.header.bits));
        assert_eq!(restored.n_chain_tx, index.n_tx);
        let checksum = unify_rust_testing::stake_modifier::get_stake_modifier_checksum(
            None,
            index.n_flags,
            index.is_proof_of_stake(),
            &index.hash_proof,
            index.n_stake_modifier,
        );
        assert_eq!(restored.n_stake_modifier_checksum, checksum);
        assert_eq!(reconstructed.pindex_best, Some(hash.clone()));
        assert_eq!(reconstructed.hash_best_chain, Some(hash.clone()));
        assert_eq!(reconstructed.n_best_height, index.n_height);
        assert_eq!(reconstructed.n_best_chain_work, restored.n_chain_work);
        assert_eq!(
            reconstructed.set_block_index_valid,
            std::collections::BTreeSet::from([hash.clone()])
        );
        if index.is_proof_of_stake() {
            assert_eq!(
                reconstructed.set_stake_seen,
                std::collections::BTreeSet::from([(
                    index.prevout_stake.clone(),
                    index.n_stake_time
                )])
            );
        }
    }
}

#[test]
fn original_disk_block_index_reconstruct_pprev_pnext_and_chainwork_chain_tx() {
    let n_bits = get_compact(&proof_of_work_limit_value());
    let mut h1 = disk(1, BLOCK_STAKE_MODIFIER, n_bits);
    h1.hash_prev = Hash32::ZERO;
    h1.n_tx = 1;
    let hash1 = disk_block_index_get_hash(&h1);
    let mut h2 = disk(2, BLOCK_STAKE_MODIFIER, n_bits);
    h2.hash_prev = hash1.clone();
    h2.n_tx = 2;
    let hash2 = disk_block_index_get_hash(&h2);
    let mut h3 = disk(3, BLOCK_STAKE_MODIFIER, n_bits);
    h3.hash_prev = hash2.clone();
    h3.n_tx = 3;
    let hash3 = disk_block_index_get_hash(&h3);
    let reconstructed = reconstruct_block_index(&[h1, h2, h3], Some(hash3.clone())).unwrap();
    let p1 = reconstructed.map_block_index.get(&hash1).unwrap();
    let p2 = reconstructed.map_block_index.get(&hash2).unwrap();
    let p3 = reconstructed.map_block_index.get(&hash3).unwrap();
    assert_eq!(p1.pnext, Some(hash2.clone()));
    assert_eq!(p2.pprev, Some(hash1.clone()));
    assert_eq!(p2.pnext, Some(hash3.clone()));
    assert_eq!(p3.pprev, Some(hash2.clone()));
    assert_eq!(p3.pnext, None);
    let work = get_block_work(n_bits);
    assert_eq!(BigInt::from_bytes_le(Sign::Plus, &p1.n_chain_work.0), work);
    assert_eq!(
        BigInt::from_bytes_le(Sign::Plus, &p2.n_chain_work.0),
        work.clone() * 2
    );
    assert_eq!(
        BigInt::from_bytes_le(Sign::Plus, &p3.n_chain_work.0),
        work.clone() * 3
    );
    assert_eq!(p1.n_chain_tx, 1);
    assert_eq!(p2.n_chain_tx, 3);
    assert_eq!(p3.n_chain_tx, 6);
    assert_eq!(reconstructed.n_best_height, 3);
    assert_eq!(reconstructed.n_best_chain_work, p3.n_chain_work);
}

#[test]
fn original_generated_get_block_work_display_hex() {
    let actual = get_block_work_hash(504365055).to_display_hex();
    let original = "0000000000000000000000000000000000000000000000000000000000100001";
    println!("actual={actual}");
    assert_eq!(actual, original);
}

#[test]
fn original_generated_cbignum_serialization_positive_vector() {
    let raw = h(0);
    let _ = raw;
    let mut raw32 = [0; 32];
    raw32.fill(1);
    let value = BigInt::from_bytes_le(Sign::Plus, &raw32);
    let serialized = cbignum_serialize_positive(&value);
    let actual = unify_rust_testing::serialize::hex_encode(&serialized);
    let original = "200101010101010101010101010101010101010101010101010101010101010101";
    println!("actual={actual}");
    assert_eq!(actual, original);
    assert_eq!(cbignum_deserialize_positive(&serialized).unwrap(), value);
    let small = cbignum_serialize_positive(&BigInt::from(12345));
    assert_eq!(unify_rust_testing::serialize::hex_encode(&small), "023930");
    assert_eq!(
        cbignum_deserialize_positive(&small).unwrap(),
        BigInt::from(12345)
    );
    let zero = cbignum_serialize_positive(&BigInt::from(0));
    assert_eq!(zero, vec![0]);
    assert_eq!(
        cbignum_deserialize_positive(&zero).unwrap(),
        BigInt::from(0)
    );
}

fn numeric_hash(n: u32) -> Hash32 {
    let mut raw = [0; 32];
    raw[..4].copy_from_slice(&n.to_le_bytes());
    Hash32::from_wire_bytes(raw)
}

#[test]
fn original_n_best_invalid_work_persistence_and_invalid_chain_found_update() {
    let mut store = SqliteDiskBlockIndexStore::open_in_memory().unwrap();
    assert_eq!(store.read_best_invalid_work().unwrap(), None);
    let work = numeric_hash(1);
    store.write_best_invalid_work(&work).unwrap();
    assert_eq!(store.read_best_invalid_work().unwrap(), Some(work.clone()));
    let mut best_invalid = work.clone();
    let n_best_chain_work = numeric_hash(0);
    let pindex_best_n_bits = 0x1d00ffff;
    let incoming = work.clone();
    let result = invalid_chain_found(
        &mut store,
        &incoming,
        &mut best_invalid,
        &n_best_chain_work,
        pindex_best_n_bits,
        true,
    )
    .unwrap();
    let _ = result;
    let higher = numeric_hash(2);
    let result = invalid_chain_found(
        &mut store,
        &higher,
        &mut best_invalid,
        &n_best_chain_work,
        pindex_best_n_bits,
        true,
    )
    .unwrap();
    assert_eq!(best_invalid, higher);
    assert_eq!(store.read_best_invalid_work().unwrap(), Some(higher));
    let _ = result;
}

fn hash_from_bigint_test(value: BigInt) -> Hash32 {
    let mut raw = [0; 32];
    let (_, mut bytes) = value.to_bytes_le();
    bytes.resize(32, 0);
    bytes.truncate(32);
    raw.copy_from_slice(&bytes);
    Hash32::from_wire_bytes(raw)
}

#[test]
fn original_invalid_longer_chain_warning_threshold() {
    let n_bits = get_compact(&proof_of_work_limit_value());
    let block_work = get_block_work(n_bits);
    let n_best_chain_work_value = BigInt::from(10);
    let threshold: BigInt = n_best_chain_work_value.clone() + block_work.clone() * 6;
    let n_best_chain_work = hash_from_bigint_test(n_best_chain_work_value);
    let invalid = hash_from_bigint_test(threshold.clone() + 1);
    let invalid_low = hash_from_bigint_test(threshold.clone() - 1);
    assert!(!invalid_longer_chain_warning(
        &invalid_low,
        &n_best_chain_work,
        n_bits,
        true
    ));
    assert!(invalid_longer_chain_warning(
        &invalid,
        &n_best_chain_work,
        n_bits,
        true
    ));
    assert!(!invalid_longer_chain_warning(
        &invalid,
        &n_best_chain_work,
        n_bits,
        false
    ));
}

#[test]
fn original_invalid_longer_chain_warning_uint256_truncation() {
    let n_bits = get_compact(&BigInt::from(1));
    let work = get_block_work(n_bits);
    let modulus: BigInt = BigInt::from(1) << 256;
    let truncated_six_work = hash_from_bigint_test(work.clone() * 6 % modulus.clone());
    assert_eq!(truncated_six_work, Hash32::ZERO); // `(GetBlockWork()*6).getuint256()` wraps `2^256`.
    let n_best_chain_work = numeric_hash(10);
    let invalid = numeric_hash(11);
    let invalid_low = numeric_hash(10);
    assert!(!invalid_longer_chain_warning(
        &invalid_low,
        &n_best_chain_work,
        n_bits,
        true
    ));
    assert!(invalid_longer_chain_warning(
        &invalid,
        &n_best_chain_work,
        n_bits,
        true
    ));
}

#[test]
fn original_block_tree_reindexing_and_flags_persistence() {
    let mut store = SqliteDiskBlockIndexStore::open_in_memory().unwrap();
    let mut reindexing = false;
    assert!(store.read_reindexing(&mut reindexing).unwrap());
    assert!(!reindexing);
    store.write_reindexing(true).unwrap();
    reindexing = false;
    assert!(store.read_reindexing(&mut reindexing).unwrap());
    assert!(reindexing);
    store.write_reindexing(false).unwrap();
    reindexing = false;
    store.read_reindexing(&mut reindexing).unwrap();
    assert!(!reindexing);
    store.write_reindexing(true).unwrap();
    assert_eq!(store.read_flag("txindex").unwrap(), None);
    store.write_flag("txindex", true).unwrap();
    assert_eq!(store.read_flag("txindex").unwrap(), Some(true));
    store.write_flag("txindex", false).unwrap();
    assert_eq!(store.read_flag("txindex").unwrap(), Some(false));
    store.write_flag("other", true).unwrap();
    assert_eq!(store.read_flag("other").unwrap(), Some(true));
    let original = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/block_tree_flags_original.txt"
    ))
    .unwrap();
    assert!(
        original.contains("R key=52 value=31"),
        "original output={original}"
    );
    assert!(
        original.contains("F key=46077478696e646578 value=30"),
        "original output={original}"
    );
}

#[test]
fn original_load_block_index_db_reindexing_ftxindex_restoration() {
    let mut store = SqliteDiskBlockIndexStore::open_in_memory().unwrap();
    let mut f_reindex = false;
    let mut f_tx_index = false;
    load_block_index_db_flags(&store, &mut f_reindex, &mut f_tx_index).unwrap();
    assert!(!f_reindex);
    assert!(!f_tx_index);
    store.write_reindexing(true).unwrap();
    store.write_flag("txindex", true).unwrap();
    load_block_index_db_flags(&store, &mut f_reindex, &mut f_tx_index).unwrap();
    assert!(f_reindex);
    assert!(f_tx_index);
    let mut store = SqliteDiskBlockIndexStore::open_in_memory().unwrap();
    let mut f_reindex = true;
    let mut f_tx_index = true;
    load_block_index_db_flags(&store, &mut f_reindex, &mut f_tx_index).unwrap();
    assert!(f_reindex);
    assert!(f_tx_index);
    store.write_flag("txindex", false).unwrap();
    let mut f_reindex = false;
    let mut f_tx_index = true;
    load_block_index_db_flags(&store, &mut f_reindex, &mut f_tx_index).unwrap();
    assert!(!f_tx_index);
}

#[test]
fn original_load_block_index_db_restore_best_chain_state_and_n_best_invalid_work() {
    let n_bits = get_compact(&proof_of_work_limit_value());
    let mut h1 = disk(1, BLOCK_STAKE_MODIFIER, n_bits);
    h1.hash_prev = Hash32::ZERO;
    let hash1 = disk_block_index_get_hash(&h1);
    let mut h2 = disk(2, BLOCK_STAKE_MODIFIER, n_bits);
    h2.hash_prev = hash1.clone();
    let hash2 = disk_block_index_get_hash(&h2);
    let mut reconstructed = reconstruct_block_index(&[h1, h2], None).unwrap();
    assert_eq!(reconstructed.pindex_best, None);
    restore_best_chain_state(&mut reconstructed, Some(hash2.clone()));
    let p1 = reconstructed.map_block_index.get(&hash1).unwrap();
    let p2 = reconstructed.map_block_index.get(&hash2).unwrap();
    assert_eq!(reconstructed.pindex_best, Some(hash2.clone()));
    assert_eq!(reconstructed.hash_best_chain, Some(hash2.clone()));
    assert_eq!(reconstructed.n_best_height, 2);
    assert_eq!(reconstructed.n_best_chain_work, p2.n_chain_work);
    assert_eq!(p1.pnext, Some(hash2.clone()));
    assert_eq!(p2.pprev, Some(hash1.clone()));
    let mut store = SqliteDiskBlockIndexStore::open_in_memory().unwrap();
    assert_eq!(
        read_best_invalid_work_or_zero(&store).unwrap(),
        Hash32::ZERO
    );
    let invalid = numeric_hash(123);
    store.write_best_invalid_work(&invalid).unwrap();
    assert_eq!(read_best_invalid_work_or_zero(&store).unwrap(), invalid);
    let mut reconstructed = reconstruct_block_index(&[], None).unwrap();
    restore_best_chain_state(&mut reconstructed, None);
    assert_eq!(reconstructed.pindex_best, None);
    assert_eq!(reconstructed.hash_best_chain, None);
    assert_eq!(reconstructed.n_best_height, 0);
    assert_eq!(reconstructed.n_best_chain_work, Hash32::ZERO);
}

#[test]
fn original_cblocktreedb_erase_block_index_and_meta() {
    let mut db = SqliteDiskBlockIndexStore::open_in_memory().unwrap();
    let hash = Hash32::from_wire_bytes([3; 32]);
    let mut p = ReconstructedBlockIndex::placeholder(hash.clone());
    p.hash_block = hash.clone();
    let disk = disk_block_index_from_block_index(&p);
    let key = unify_rust_testing::disk_index::disk_block_index_get_hash(&disk);
    db.write_block_index(&disk).unwrap();
    assert!(db.read_block_index(&key).unwrap().is_some());
    db.erase_block_index(&key).unwrap();
    assert!(db.read_block_index(&key).unwrap().is_none());
    db.erase_block_index(&key).unwrap(); // original `Erase` missing key no-op

    db.write_reindexing(true).unwrap();
    assert!(db.read_reindexing(&mut false).unwrap());
    let mut f_reindexing = false;
    db.read_reindexing(&mut f_reindexing).unwrap();
    assert!(f_reindexing);
    db.erase_meta("R").unwrap();
    let mut f_reindexing = true;
    db.read_reindexing(&mut f_reindexing).unwrap();
    assert!(f_reindexing); // read ORs into incoming; check key absence separately
    let mut f_reindexing = false;
    db.read_reindexing(&mut f_reindexing).unwrap();
    assert!(!f_reindexing);

    db.write_flag("txindex", true).unwrap();
    assert_eq!(db.read_flag("txindex").unwrap(), Some(true));
    db.erase_flag("txindex").unwrap(); // original `F` + `CompactSize` + `txindex`
    assert_eq!(db.read_flag("txindex").unwrap(), None);
}

#[test]
fn original_invalid_block_found_failed_valid_erase_invalid_chain_and_conditional_reorg() {
    let mut rec = ReconstructedBlockIndex::placeholder(h(1)); // placeholder
    let mut reconstruction = BlockIndexReconstruction::default();
    let key = h(1);
    rec.hash_block = key.clone();
    rec.n_height = 1;
    rec.n_chain_work = h(5);
    rec.n_bits = 0x1d00ffff;
    rec.pprev = None;
    rec.pnext = None;
    rec.n_status = BLOCK_VALID_TRANSACTIONS;
    reconstruction.map_block_index.insert(key.clone(), rec);
    reconstruction.pindex_best = Some(key.clone());
    reconstruction.hash_best_chain = Some(key.clone());
    reconstruction.n_best_height = 1;
    reconstruction.n_best_chain_work = h(5);
    reconstruction.set_block_index_valid.insert(key.clone());

    let mut db = SqliteDiskBlockIndexStore::open_in_memory().unwrap();
    let mut n_best_invalid_work = Hash32::ZERO;
    let ok =
        invalid_block_found(&mut reconstruction, &mut db, &key, &mut n_best_invalid_work).unwrap();
    assert!(ok);
    let p = &reconstruction.map_block_index[&key];
    assert_eq!(p.n_status & BLOCK_FAILED_VALID, BLOCK_FAILED_VALID); // original `nStatus |=`
    assert!(!reconstruction.set_block_index_valid.contains(&key)); // `setBlockIndexValid.erase`
    assert_eq!(n_best_invalid_work, h(5)); // `InvalidChainFound`, `pindexNew->nChainWork`
    let disk = disk_block_index_from_block_index(p);
    let db_key = unify_rust_testing::disk_index::disk_block_index_get_hash(&disk);
    let read = db.read_block_index(&db_key).unwrap().unwrap();
    assert_eq!(read.n_status & BLOCK_FAILED_VALID, BLOCK_FAILED_VALID); // `CBlockTreeDB::WriteBlockIndex(CDiskBlockIndex(pindex))`

    // Original `nBestInvalidWork` only increases; lower incoming `nChainWork` doesn't reduce.
    reconstruction
        .map_block_index
        .get_mut(&key)
        .unwrap()
        .n_chain_work = h(1);
    invalid_block_found(&mut reconstruction, &mut db, &key, &mut n_best_invalid_work).unwrap();
    assert_eq!(n_best_invalid_work, h(5));
}

#[test]
fn original_connect_best_block_failed_branch_marks_descendants_failed_child_erases_writes() {
    let mut reconstruction = BlockIndexReconstruction::default();
    let mut put = |n: u8, pprev: Option<u8>, height: i32| {
        let key = h(n);
        let mut p = ReconstructedBlockIndex::placeholder(key.clone());
        p.pprev = pprev.map(h);
        p.n_height = height;
        p.n_status = BLOCK_VALID_TRANSACTIONS;
        reconstruction.map_block_index.insert(key.clone(), p);
        key
    };
    let root = put(0, None, 0);
    let a1 = put(1, Some(0), 1); // failed branch
    let a2 = put(2, Some(1), 2);
    let a3 = put(3, Some(2), 3); // `pindexNewBest`
    let other = put(4, Some(0), 1); // other valid branch
    drop(put);
    for key in [
        root.clone(),
        a1.clone(),
        a2.clone(),
        a3.clone(),
        other.clone(),
    ] {
        reconstruction.set_block_index_valid.insert(key);
    }
    let mut db = SqliteDiskBlockIndexStore::open_in_memory().unwrap();

    mark_failed_chain(&mut reconstruction, &mut db, &a3, &root).unwrap();
    // Original failed branch `pindexFailed=pindexNewBest`, walk `pprev` until
    // `pindexTest`, mark `BLOCK_FAILED_CHILD`, erase `setBlockIndexValid`, write.
    assert_eq!(
        reconstruction.map_block_index[&a1].n_status & BLOCK_FAILED_CHILD,
        BLOCK_FAILED_CHILD
    );
    assert_eq!(
        reconstruction.map_block_index[&a2].n_status & BLOCK_FAILED_CHILD,
        BLOCK_FAILED_CHILD
    );
    assert_eq!(
        reconstruction.map_block_index[&a3].n_status & BLOCK_FAILED_CHILD,
        BLOCK_FAILED_CHILD
    );
    assert_eq!(
        reconstruction.map_block_index[&root].n_status & BLOCK_FAILED_CHILD,
        0 // `pindexFailed` stops at `pindexTest`
    );
    assert_eq!(
        reconstruction.map_block_index[&other].n_status & BLOCK_FAILED_CHILD,
        0 // unaffected other branch
    );
    assert!(!reconstruction.set_block_index_valid.contains(&a1));
    assert!(!reconstruction.set_block_index_valid.contains(&a2));
    assert!(!reconstruction.set_block_index_valid.contains(&a3));
    assert!(reconstruction.set_block_index_valid.contains(&other));
    assert!(reconstruction.set_block_index_valid.contains(&root)); // `root` `pindexTest`, not erased
}

#[test]
fn original_apply_connect_best_block_checked_failed_mask_marks_invalid_chain_and_invalid_chain_found(
) {
    let mut reconstruction = BlockIndexReconstruction::default();
    let mut put = |n: u8, pprev: Option<u8>, height: i32, work: u32, n_status: u32| {
        let key = h(n);
        let mut p = ReconstructedBlockIndex::placeholder(key.clone());
        p.pprev = pprev.map(h);
        p.pnext = None;
        p.n_height = height;
        p.n_chain_work = h(work as u8);
        p.n_status = n_status;
        p.n_bits = 0x1d00ffff;
        reconstruction.map_block_index.insert(key.clone(), p);
        key
    };
    let root = put(0, None, 0, 1, BLOCK_VALID_TRANSACTIONS);
    let failed = put(
        1,
        Some(0),
        1,
        3,
        BLOCK_VALID_TRANSACTIONS | BLOCK_FAILED_VALID,
    ); // `BLOCK_FAILED_MASK`
    let new = put(2, Some(1), 2, 4, BLOCK_VALID_TRANSACTIONS);
    drop(put);
    reconstruction.map_block_index.get_mut(&root).unwrap().pnext = None;
    reconstruction.pindex_best = Some(root.clone());
    reconstruction.hash_best_chain = Some(root.clone());
    reconstruction.n_best_height = 0;
    reconstruction.n_best_chain_work = h(1);
    reconstruction.set_block_index_valid.insert(root.clone());
    reconstruction.set_block_index_valid.insert(failed.clone());
    reconstruction.set_block_index_valid.insert(new.clone());

    let mut db = SqliteDiskBlockIndexStore::open_in_memory().unwrap();
    let mut n_best_invalid_work = Hash32::ZERO;
    let ok =
        apply_connect_best_block_checked(&mut reconstruction, &mut db, &mut n_best_invalid_work)
            .unwrap();
    assert!(ok);
    // `pindexNewBest=new`; `pindexTest=failed`; mark `pindexFailed=new`
    // `BLOCK_FAILED_CHILD`, `pindexFailed=pindexFailed->pprev`, stop at `failed`.
    assert_eq!(
        reconstruction.map_block_index[&new].n_status & BLOCK_FAILED_CHILD,
        BLOCK_FAILED_CHILD
    );
    assert!(!reconstruction.set_block_index_valid.contains(&new));
    // `failed` already `BLOCK_FAILED_MASK`, but `mark_failed_chain` ORs
    // `BLOCK_FAILED_CHILD` on `pindexFailed=new`, not on `pindexTest=failed`.
    assert_eq!(n_best_invalid_work, h(4)); // `InvalidChainFound`, `pindexNewBest->nChainWork`
    assert_eq!(reconstruction.pindex_best, Some(root.clone())); // no `SetBestChain`
}

#[test]
fn original_load_block_index_db_composed_restore_all_pieces() {
    use unify_rust_testing::disk_index::DiskBlockIndex;
    use unify_rust_testing::disk_io::BlockFileInfo;
    use unify_rust_testing::proof_of_work::{get_compact, proof_of_work_limit_value};
    use unify_rust_testing::sqlite_block_file_info::SqliteBlockFileInfoStore;

    let limit_bits = get_compact(&proof_of_work_limit_value());
    let mk_disk = |prev: Hash32, height: i32| {
        let mut d = DiskBlockIndex::new();
        d.n_height = height;
        d.hash_prev = prev;
        d.n_status = BLOCK_VALID_TRANSACTIONS;
        d.n_tx = 2;
        d.header.bits = limit_bits;
        d.header.time = 100 + height as u32;
        d
    };
    let a = mk_disk(Hash32::ZERO, 1);
    let a_hash = disk_block_index_get_hash(&a);
    let b = mk_disk(a_hash.clone(), 2);
    let b_hash = disk_block_index_get_hash(&b);

    let mut disk_store = SqliteDiskBlockIndexStore::open_in_memory().unwrap();
    disk_store.write_block_index(&a).unwrap();
    disk_store.write_block_index(&b).unwrap();
    disk_store.write_best_invalid_work(&h(77)).unwrap();
    disk_store.write_reindexing(true).unwrap();
    disk_store.write_flag("txindex", true).unwrap();

    let mut file_store = SqliteBlockFileInfoStore::open_in_memory().unwrap();
    let info = BlockFileInfo {
        n_size: 999,
        ..Default::default()
    };
    file_store.write_last_block_file(3).unwrap();
    file_store.write_block_file_info(3, &info).unwrap();

    let mut n_last = -1;
    let mut info_last = BlockFileInfo::default();
    let out = load_block_index_db(
        &disk_store,
        Some(&file_store),
        Some(b_hash.clone()),
        false,
        false,
        &mut n_last,
        &mut info_last,
    )
    .unwrap();
    assert_eq!(n_last, 3);
    assert_eq!(info_last.n_size, 999);
    assert_eq!(out.n_best_invalid_work, h(77));
    assert!(out.f_reindex);
    assert!(out.f_tx_index);
    let rec = &out.reconstruction;
    assert_eq!(rec.pindex_best, Some(b_hash.clone()));
    assert_eq!(rec.hash_best_chain, Some(b_hash.clone()));
    assert_eq!(rec.n_best_height, 2);
    assert_eq!(rec.map_block_index[&a_hash].pnext, Some(b_hash.clone()));
    assert_eq!(rec.map_block_index[&b_hash].n_chain_tx, 4); // a(2) + b(2)

    // No coins best block -> no best restoration; absent keys leave inputs.
    let empty_disk = SqliteDiskBlockIndexStore::open_in_memory().unwrap();
    let mut n_last2 = 7;
    let mut info2 = BlockFileInfo {
        n_size: 55,
        ..Default::default()
    };
    let out2 = load_block_index_db(
        &empty_disk,
        None,
        None,
        true,
        true,
        &mut n_last2,
        &mut info2,
    )
    .unwrap();
    assert_eq!(out2.reconstruction.pindex_best, None);
    assert_eq!(out2.reconstruction.n_best_height, 0);
    assert_eq!(out2.n_best_invalid_work, Hash32::ZERO);
    assert!(out2.f_reindex && out2.f_tx_index); // inputs preserved
    assert_eq!(n_last2, 7);
    assert_eq!(info2.n_size, 55);
}
