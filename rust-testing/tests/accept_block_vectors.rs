use unify_rust_testing::block::Block;
use unify_rust_testing::chain::{accept_block, ChainError};
use unify_rust_testing::checkpoint_message::{CP_ADVISORY, CP_PERMISSIVE, CP_STRICT};
use unify_rust_testing::difficulty::N_TARGET_SPACING;
use unify_rust_testing::proof_of_work::proof_of_work_limit_value;
use unify_rust_testing::serialize::Hash32;
use unify_rust_testing::sqlite_disk_index::ReconstructedBlockIndex;
use unify_rust_testing::transaction::{OutPoint, Transaction, TxIn, TxOut};

fn proof_limit_compact() -> u32 {
    unify_rust_testing::proof_of_work::get_compact(&proof_of_work_limit_value())
}

fn prev_key() -> Hash32 {
    Hash32::from_wire_bytes([1; 32])
}

fn map_with_prev(
    n_height: i32,
    n_time: u32,
) -> std::collections::BTreeMap<Hash32, ReconstructedBlockIndex> {
    let key = prev_key();
    let mut p = ReconstructedBlockIndex::placeholder(key.clone());
    p.n_height = n_height;
    p.n_time = n_time;
    p.n_bits = proof_limit_compact();
    let mut map = std::collections::BTreeMap::new();
    map.insert(key, p);
    map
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

fn valid_pow_block(
    map: &std::collections::BTreeMap<Hash32, ReconstructedBlockIndex>,
    n_height: i32,
) -> Block {
    let n_time = map[&prev_key()].n_time + 60;
    let mut block = Block::new();
    block.header.version = 3;
    block.header.prev_block = prev_key();
    block.header.time = n_time;
    block.header.bits = 0;
    block.transactions = vec![coinbase(n_time)];
    let pindex_prev_key = prev_key();
    block.header.bits = unify_rust_testing::difficulty::get_next_work_required(
        map,
        Some(&pindex_prev_key),
        &block.header,
        false,
        n_height - 1,
        N_TARGET_SPACING,
    );
    block.header.merkle_root = block.build_merkle_root();
    block
}

fn run_accept(
    block: &Block,
    map: &std::collections::BTreeMap<Hash32, ReconstructedBlockIndex>,
    checkpoint_mode: u32,
    cp_satisfies: bool,
    last_checkpoint_height: Option<i32>,
) -> unify_rust_testing::chain::Result<unify_rust_testing::chain::AcceptBlockOutput> {
    accept_block(
        block,
        map,
        10_000,
        false,
        true,
        false,
        None,
        None,
        false,
        map[&prev_key()].n_height,
        N_TARGET_SPACING,
        checkpoint_mode,
        cp_satisfies,
        last_checkpoint_height,
    )
}

#[test]
fn original_accept_block_pre_disk_checks_pow_success_and_failures() {
    let map = map_with_prev(0, 100);
    let block = valid_pow_block(&map, 1);
    let out = run_accept(&block, &map, CP_STRICT, true, None).unwrap();
    assert_eq!(out.n_height, 1);
    assert_eq!(out.hash_proof, block.get_pow_hash());
    assert_eq!(out.str_misc_warning, None);

    // Original `CBlock::CheckBlock`, `CBlock::CheckTransaction`, Merkle.
    let mut bad = block.clone();
    bad.header.merkle_root = Hash32::ZERO;
    assert!(run_accept(&bad, &map, CP_STRICT, true, None).is_err());
    let mut bad = block.clone();
    bad.transactions[0].vout[0].value = -1;
    assert!(run_accept(&bad, &map, CP_STRICT, true, None).is_err());
    let mut bad = block.clone();
    bad.transactions.push(bad.transactions[0].clone());
    bad.header.merkle_root = bad.build_merkle_root();
    assert!(matches!(
        run_accept(&bad, &map, CP_STRICT, true, None),
        Err(ChainError::CheckBlock(_))
    ));
}

#[test]
fn original_accept_block_prev_difficulty_timestamp_final_checkpoint() {
    let map = map_with_prev(0, 100);
    let block = valid_pow_block(&map, 1);

    let mut bad = block.clone();
    let key = h_nonexistent();
    bad.header.prev_block = key;
    assert!(matches!(
        run_accept(&bad, &map, CP_STRICT, true, None),
        Err(ChainError::CheckBlock(msg)) if msg == "prev block not found"
    ));

    let mut bad = block.clone();
    bad.header.bits = bad.header.bits.wrapping_add(1);
    assert!(matches!(
        run_accept(&bad, &map, CP_STRICT, true, None),
        Err(ChainError::CheckBlock(msg)) if msg == "incorrect proof-of-work/stake"
    ));

    let mut bad = block.clone();
    bad.header.time = 100;
    // Rebuild merkle not relevant; `CheckBlock` doesn't include header; accept timestamp fails.
    assert!(matches!(
        run_accept(&bad, &map, CP_STRICT, true, None),
        Err(ChainError::CheckBlock(msg)) if msg == "block timestamp too early"
    ));

    let mut bad = block.clone();
    bad.transactions[0] = Transaction::new();
    let mut tx = coinbase(bad.header.time);
    tx.vin[0].sequence = 0;
    bad.transactions[0] = tx;
    bad.header.merkle_root = bad.build_merkle_root();
    // `nLockTime=0`, so `IsFinal` true; test non-final with lock time.
    bad.transactions[0].lock_time = 1;
    bad.transactions[0].vin[0].sequence = 0;
    bad.header.merkle_root = bad.build_merkle_root();
    assert!(matches!(
        run_accept(&bad, &map, CP_STRICT, true, None),
        Err(ChainError::CheckBlock(msg)) if msg == "non-final transaction"
    ));
}

#[test]
fn original_accept_block_checkpoint_modes_last_checkpoint_and_advisory_warning() {
    let map = map_with_prev(0, 100);
    let block = valid_pow_block(&map, 1);

    assert!(matches!(
        run_accept(&block, &map, CP_STRICT, false, None),
        Err(ChainError::CheckBlock(msg)) if msg == "rejected by synchronized checkpoint"
    ));

    let out = run_accept(&block, &map, CP_ADVISORY, false, None).unwrap();
    assert_eq!(
        out.str_misc_warning.as_deref(),
        Some("WARNING: syncronized checkpoint violation detected, but skipped!")
    );

    let out = run_accept(&block, &map, CP_PERMISSIVE, false, None).unwrap();
    assert_eq!(out.str_misc_warning, None);

    assert!(matches!(
        run_accept(&block, &map, CP_STRICT, true, Some(2)),
        Err(ChainError::CheckBlock(msg)) if msg == "forked chain older than last checkpoint"
    ));
    assert!(run_accept(&block, &map, CP_STRICT, true, Some(1)).is_ok());
}

fn valid_pos_block(
    map: &std::collections::BTreeMap<Hash32, ReconstructedBlockIndex>,
    n_height: i32,
) -> Block {
    let n_time = map[&prev_key()].n_time + 60;
    let mut coinbase = coinbase(n_time);
    coinbase.vout.clear();
    coinbase.vout.push(TxOut::empty());
    let mut coinstake = Transaction::new();
    coinstake.version = 4;
    coinstake.time = n_time;
    coinstake.vin.push(TxIn::new(
        OutPoint::new(Hash32::from_wire_bytes([9; 32]), 0),
        vec![],
        u32::MAX,
    ));
    coinstake.vout.push(TxOut::empty());
    coinstake.vout.push(TxOut::new(1, vec![1]));

    let mut block = Block::new();
    block.header.version = 3;
    block.header.prev_block = prev_key();
    block.header.time = n_time;
    block.transactions = vec![coinbase, coinstake];
    let pindex_prev_key = prev_key();
    block.header.bits = unify_rust_testing::difficulty::get_next_work_required(
        map,
        Some(&pindex_prev_key),
        &block.header,
        false,
        n_height - 1,
        N_TARGET_SPACING,
    );
    block.header.merkle_root = block.build_merkle_root();
    block
}

fn run_pos_accept(
    block: &Block,
    map: &std::collections::BTreeMap<Hash32, ReconstructedBlockIndex>,
    n_height: i32,
    f_test_net: bool,
) -> unify_rust_testing::chain::Result<unify_rust_testing::chain::AcceptBlockOutput> {
    let mut check_pos =
        |_tx: &Transaction, _n_bits: u32, _hash_proof: &mut Hash32, _target: &mut Hash32| true;
    accept_block(
        block,
        map,
        10_000,
        false,
        true,
        false,
        None,
        Some(&mut check_pos),
        f_test_net,
        n_height - 1,
        N_TARGET_SPACING,
        CP_STRICT,
        true,
        None,
    )
}

#[test]
fn original_accept_block_nversion_and_coinbase_height_rules() {
    // Original `nVersion=1` / `nVersion=2` checks after PoS + checkpoint checks;
    // PoW would already be rejected at `nHeight > LAST_POW_BLOCK`.
    let map = map_with_prev(709_999, 100);
    let mut block = valid_pos_block(&map, 710_000);
    block.header.version = 1;
    assert!(matches!(
        run_pos_accept(&block, &map, 710_000, false),
        Err(ChainError::CheckBlock(msg)) if msg == "rejected nVersion=1"
    ));

    let map = map_with_prev(709_999, 100);
    let mut block = valid_pos_block(&map, 710_000);
    block.header.version = 2;
    block.transactions[0].vin[0].script_sig = vec![1, 1];
    block.header.merkle_root = block.build_merkle_root();
    assert!(matches!(
        run_pos_accept(&block, &map, 710_000, false),
        Err(ChainError::CheckBlock(msg)) if msg == "block height mismatch in coinbase"
    ));

    // Original testnet threshold `nHeight >= 400000`, not mainnet `710000`.
    let map = map_with_prev(399_999, 100);
    let mut block = valid_pos_block(&map, 400_000);
    block.header.version = 1;
    // Recompute difficulty under `fTestNet` for this synthetic test.
    let pindex_prev_key = prev_key();
    block.header.bits = unify_rust_testing::difficulty::get_next_work_required(
        &map,
        Some(&pindex_prev_key),
        &block.header,
        true,
        399_999,
        N_TARGET_SPACING,
    );
    block.header.merkle_root = block.build_merkle_root();
    assert!(matches!(
        run_pos_accept(&block, &map, 400_000, true),
        Err(ChainError::CheckBlock(msg)) if msg == "rejected nVersion=1"
    ));
}

#[test]
fn original_accept_block_proof_of_stake_branch_and_hash_proof() {
    let map = map_with_prev(0, 100);
    let n_time = 160;
    let mut coinbase = coinbase(n_time);
    coinbase.vout.clear();
    coinbase.vout.push(TxOut::empty());
    let mut coinstake = Transaction::new();
    coinstake.version = 4;
    coinstake.time = n_time;
    let prevout = OutPoint::new(Hash32::from_wire_bytes([9; 32]), 0);
    coinstake.vin.push(TxIn::new(prevout, vec![], u32::MAX));
    coinstake.vout.push(TxOut::empty());
    coinstake.vout.push(TxOut::new(1, vec![1]));

    let mut block = Block::new();
    block.header.version = 3;
    block.header.prev_block = prev_key();
    block.header.time = n_time;
    block.transactions = vec![coinbase, coinstake];
    let pindex_prev_key = prev_key();
    block.header.bits = unify_rust_testing::difficulty::get_next_work_required(
        &map,
        Some(&pindex_prev_key),
        &block.header,
        false,
        0,
        N_TARGET_SPACING,
    );
    block.header.merkle_root = block.build_merkle_root();

    let mut called = false;
    let proof = Hash32::from_wire_bytes([7; 32]);
    {
        let mut check_pos =
            |_tx: &Transaction, n_bits: u32, hash_proof: &mut Hash32, target: &mut Hash32| {
                called = true;
                assert_eq!(n_bits, block.header.bits);
                *hash_proof = proof.clone();
                *target = Hash32::from_wire_bytes([8; 32]);
                true
            };
        let out = accept_block(
            &block,
            &map,
            10_000,
            false,
            true,
            false,
            None,
            Some(&mut check_pos),
            false,
            0,
            N_TARGET_SPACING,
            CP_STRICT,
            true,
            None,
        )
        .unwrap();
        assert_eq!(out.hash_proof, proof);
        assert_eq!(out.n_height, 1);
    }
    assert!(called);

    let mut reject =
        |_tx: &Transaction, _n_bits: u32, _hash_proof: &mut Hash32, _target: &mut Hash32| false;
    assert!(matches!(
        accept_block(
            &block,
            &map,
            10_000,
            false,
            true,
            false,
            None,
            Some(&mut reject),
            false,
            0,
            N_TARGET_SPACING,
            CP_STRICT,
            true,
            None,
        ),
        Err(ChainError::CheckBlock(msg)) if msg == "check proof-of-stake failed"
    ));
}

fn h_nonexistent() -> Hash32 {
    Hash32::from_wire_bytes([99; 32])
}
