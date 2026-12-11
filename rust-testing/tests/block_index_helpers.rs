use unify_rust_testing::block::Block;
use unify_rust_testing::disk_index::{BLOCK_HAVE_DATA, BLOCK_HAVE_UNDO};
use unify_rust_testing::disk_io::DiskBlockPos;
use unify_rust_testing::serialize::Hash32;
use unify_rust_testing::sqlite_disk_index::*;
use unify_rust_testing::stake_modifier::{
    BLOCK_PROOF_OF_STAKE, BLOCK_STAKE_ENTROPY, BLOCK_STAKE_MODIFIER,
};
use unify_rust_testing::transaction::{OutPoint, Transaction, TxIn, TxOut};

fn h(n: u32) -> Hash32 {
    let mut raw = [0; 32];
    raw[..4].copy_from_slice(&n.to_le_bytes());
    Hash32::from_wire_bytes(raw)
}

fn median_chain(count: u32) -> std::collections::BTreeMap<Hash32, ReconstructedBlockIndex> {
    let mut map = std::collections::BTreeMap::new();
    for i in 0..count {
        let hash = h(i);
        let mut block = ReconstructedBlockIndex::placeholder(hash.clone());
        block.n_height = i as i32;
        block.n_time = i * 10;
        block.pprev = if i == 0 { None } else { Some(h(i - 1)) };
        block.pnext = if i + 1 == count { None } else { Some(h(i + 1)) };
        map.insert(hash, block);
    }
    map
}

#[test]
fn original_block_index_positions_time_median_and_chain() {
    let map = median_chain(12);
    let root = h(0);
    let best = h(11);
    let p = map.get(&root).unwrap();
    assert_eq!(p.get_block_time(), 0);
    assert!(p.is_in_main_chain(Some(&root)));
    let p = map.get(&best).unwrap();
    assert!(p.is_in_main_chain(Some(&best)));
    let lone = ReconstructedBlockIndex::placeholder(h(99));
    assert!(!lone.is_in_main_chain(Some(&h(100))));
    let past = get_median_time_past(&map, &h(11));
    let mut current = Some(h(11));
    let mut times = Vec::new();
    for _ in 0..N_MEDIAN_TIME_SPAN {
        let Some(id) = current else {
            break;
        };
        let block = &map[&id];
        times.push(block.n_time);
        current = block.pprev.clone();
    }
    times.sort();
    let expected = times[times.len() / 2];
    assert_eq!(past, expected as i64);
    let median = get_median_time(&map, &root);
    let expected_median = get_median_time_past(&map, &h(5));
    assert_eq!(median, expected_median);
    assert_eq!(N_MEDIAN_TIME_SPAN, 11);
    let p0 = map.get(&root).unwrap();
    assert!(p0.is_in_main_chain(Some(&best)));
    let last = map.get(&best).unwrap();
    assert!(last.is_in_main_chain(Some(&best)));
}
#[test]
fn original_block_index_block_undo_positions() {
    let mut p = ReconstructedBlockIndex::placeholder(h(1));
    p.n_file = 1;
    p.n_data_pos = 456;
    p.n_undo_pos = 789;
    p.n_status = 0;
    let null = p.get_block_pos();
    assert!(null.is_null());
    let null = p.get_undo_pos();
    assert!(null.is_null());
    p.n_status = BLOCK_HAVE_DATA | BLOCK_HAVE_UNDO;
    assert_eq!(p.get_block_pos(), DiskBlockPos::new(1, 456));
    assert_eq!(p.get_undo_pos(), DiskBlockPos::new(1, 789));
}

#[test]
fn original_block_index_pos_flags_and_stake_modifier() {
    let mut p = ReconstructedBlockIndex::placeholder(h(1));
    assert!(p.is_proof_of_work());
    assert!(!p.is_proof_of_stake());
    p.set_proof_of_stake();
    assert_eq!(p.n_flags & BLOCK_PROOF_OF_STAKE, BLOCK_PROOF_OF_STAKE);
    assert!(p.is_proof_of_stake());
    assert!(!p.is_proof_of_work());
    assert_eq!(p.get_stake_entropy_bit(), 0);
    assert!(p.set_stake_entropy_bit(1));
    assert_eq!(p.n_flags & BLOCK_STAKE_ENTROPY, BLOCK_STAKE_ENTROPY);
    assert_eq!(p.get_stake_entropy_bit(), 1);
    assert!(p.set_stake_entropy_bit(0));
    assert_eq!(p.get_stake_entropy_bit(), 1); // original OR doesn't clear
    assert!(!p.set_stake_entropy_bit(2));
    p.set_stake_modifier(123, false);
    assert_eq!(p.n_stake_modifier, 123);
    assert_eq!(p.n_flags & BLOCK_STAKE_MODIFIER, 0);
    p.set_stake_modifier(456, true);
    assert_eq!(p.n_stake_modifier, 456);
    assert!(p.generated_stake_modifier());
    p.set_stake_modifier(789, false);
    assert_eq!(p.n_stake_modifier, 789);
    assert!(p.generated_stake_modifier()); // original doesn't clear
    p.n_bits = 0x1d00ffff;
    assert_eq!(p.get_block_work(), get_block_work(p.n_bits));
}

#[test]
fn original_block_index_median_past_count_and_empty() {
    let map = median_chain(1);
    let root = h(0);
    let past = get_median_time_past(&map, &root);
    assert_eq!(past, 0);
    let map = median_chain(12);
    let past = get_median_time_past(&map, &h(11));
    assert!(past >= 0);
    let empty = std::collections::BTreeMap::new();
    assert_eq!(get_median_time_past(&empty, &h(0)), 0);
}

#[test]
fn original_generated_block_index_helper_output() {
    let map = median_chain(12);
    let root = h(0);
    let best = h(11);
    assert_eq!(map[&best].get_block_time(), 110);
    assert_eq!(get_median_time_past(&map, &best), 60);
    assert_eq!(get_median_time(&map, &root), 30);
    assert_eq!(N_MEDIAN_TIME_SPAN, 11);
    let p0 = &map[&root];
    assert!(p0.is_in_main_chain(None));
    let last = &map[&best];
    assert!(!last.is_in_main_chain(None));
    assert!(last.is_in_main_chain(Some(&best)));
}

#[test]
fn original_cblockindex_from_cblock_pow_and_pos_construction() {
    let mut pow = Block::new();
    pow.header.version = 4;
    pow.header.prev_block = h(999); // original `CBlockIndex(CBlock&)` uses `pprev`, not this
    pow.header.merkle_root = h(9);
    pow.header.time = 123;
    pow.header.bits = 0x1d00ffff;
    pow.header.nonce = 456;
    let p = ReconstructedBlockIndex::from_block(&pow);
    assert_eq!(p.n_version, 4);
    assert_eq!(p.hash_merkle_root, h(9));
    assert_eq!(p.n_time, 123);
    assert_eq!(p.n_bits, 0x1d00ffff);
    assert_eq!(p.n_nonce, 456);
    assert_eq!(p.n_height, 0);
    assert_eq!(p.n_mint, 0);
    assert_eq!(p.n_money_supply, 0);
    assert_eq!(p.n_flags, 0);
    assert_eq!(p.n_stake_modifier, 0);
    assert_eq!(p.n_stake_modifier_checksum, 0);
    assert_eq!(p.hash_proof, Hash32::ZERO);
    assert!(p.prevout_stake.is_null());
    assert_eq!(p.n_stake_time, 0);
    assert_eq!(p.n_file, 0);
    assert_eq!(p.n_data_pos, 0);
    assert_eq!(p.n_undo_pos, 0);
    assert_eq!(p.n_chain_work, Hash32::ZERO);
    assert_eq!(p.n_chain_tx, 0);
    assert_eq!(p.n_status, 0);
    assert_eq!(p.n_tx, 0);
    assert_eq!(p.pprev, None);
    assert_eq!(p.pnext, None);
    assert_eq!(p.hash_block, Hash32::ZERO); // original `phashBlock=NULL`; caller supplies key
    assert!(p.is_proof_of_work());
    assert!(!p.is_proof_of_stake());

    let mut coinbase = Transaction::new();
    coinbase
        .vin
        .push(TxIn::new(OutPoint::null(), vec![], u32::MAX));
    coinbase.vout.push(TxOut::new(1, vec![]));

    let mut coinstake = Transaction::new();
    coinstake.version = 4;
    coinstake.time = 77;
    let prevout = OutPoint::new(h(4), 7);
    coinstake
        .vin
        .push(TxIn::new(prevout.clone(), vec![1, 2, 3], u32::MAX));
    coinstake.vout.push(TxOut::empty());
    coinstake.vout.push(TxOut::new(1, vec![]));

    let mut pos = Block::new();
    pos.header.version = 3;
    pos.header.merkle_root = h(10);
    pos.header.time = 999;
    pos.header.bits = 0x1d00ffff;
    pos.header.nonce = 111;
    pos.transactions = vec![coinbase, coinstake];
    assert!(pos.is_proof_of_stake());
    let p = ReconstructedBlockIndex::from_block(&pos);
    assert!(p.is_proof_of_stake());
    assert!(!p.is_proof_of_work());
    assert_eq!(p.n_flags & BLOCK_PROOF_OF_STAKE, BLOCK_PROOF_OF_STAKE);
    assert_eq!(p.prevout_stake, prevout);
    assert_eq!(p.n_stake_time, 77);
    assert_eq!(p.n_flags & BLOCK_STAKE_ENTROPY, 0);
    assert_eq!(p.n_flags & BLOCK_STAKE_MODIFIER, 0);
}

#[test]
fn original_cblockindex_get_block_header_and_cdiskblockindex_from_cblockindex() {
    let mut p = ReconstructedBlockIndex::placeholder(h(50));
    p.n_version = 4;
    p.hash_merkle_root = h(51);
    p.n_time = 1234;
    p.n_bits = 0x1d00ffff;
    p.n_nonce = 5678;
    p.pprev = Some(h(49));
    p.pnext = Some(h(52));
    p.n_height = 50;
    p.n_status = BLOCK_HAVE_DATA | BLOCK_HAVE_UNDO;
    p.n_tx = 3;
    p.n_file = 4;
    p.n_data_pos = 100;
    p.n_undo_pos = 200;
    p.n_mint = 300;
    p.n_money_supply = 400;
    p.n_flags = BLOCK_PROOF_OF_STAKE | BLOCK_STAKE_ENTROPY | BLOCK_STAKE_MODIFIER;
    p.n_stake_modifier = 500;
    p.n_stake_modifier_checksum = 600;
    p.hash_proof = h(53);
    p.prevout_stake = OutPoint::new(h(54), 2);
    p.n_stake_time = 777;
    p.n_chain_work = h(55);
    p.n_chain_tx = 56;
    p.hash_prev = Some(h(49)); // `CBlockIndex` itself has no `hashPrev`; conversion uses `pprev`

    let header = p.get_block_header();
    assert_eq!(header.version, 4);
    assert_eq!(header.prev_block, h(49));
    assert_eq!(header.merkle_root, h(51));
    assert_eq!(header.time, 1234);
    assert_eq!(header.bits, 0x1d00ffff);
    assert_eq!(header.nonce, 5678);

    let disk = disk_block_index_from_block_index(&p);
    assert_eq!(disk.n_height, 50);
    assert_eq!(disk.n_status, BLOCK_HAVE_DATA | BLOCK_HAVE_UNDO);
    assert_eq!(disk.n_tx, 3);
    assert_eq!(disk.n_file, 4);
    assert_eq!(disk.n_data_pos, 100);
    assert_eq!(disk.n_undo_pos, 200);
    assert_eq!(disk.hash_prev, h(49));
    assert_eq!(disk.n_mint, 300);
    assert_eq!(disk.n_money_supply, 400);
    assert_eq!(
        disk.n_flags,
        BLOCK_PROOF_OF_STAKE | BLOCK_STAKE_ENTROPY | BLOCK_STAKE_MODIFIER
    );
    assert_eq!(disk.n_stake_modifier, 500);
    assert_eq!(disk.hash_proof, h(53));
    assert_eq!(disk.prevout_stake, OutPoint::new(h(54), 2));
    assert_eq!(disk.n_stake_time, 777);
    assert_eq!(disk.header.version, 4);
    assert_eq!(disk.header.prev_block, h(49));
    assert_eq!(disk.header.merkle_root, h(51));
    assert_eq!(disk.header.time, 1234);
    assert_eq!(disk.header.bits, 0x1d00ffff);
    assert_eq!(disk.header.nonce, 5678);
    assert!(disk.is_proof_of_stake());

    let mut no_prev = ReconstructedBlockIndex::placeholder(h(1));
    no_prev.n_status = 0;
    let disk = disk_block_index_from_block_index(&no_prev);
    assert_eq!(disk.hash_prev, Hash32::ZERO);
    assert_eq!(disk.header.prev_block, Hash32::ZERO);
}

#[test]
fn original_cblockindex_work_comparator_work_hash_order_and_numeric_uint256() {
    let mut a = ReconstructedBlockIndex::placeholder(h(1));
    let mut b = ReconstructedBlockIndex::placeholder(h(2));

    a.n_chain_work = h(10);
    b.n_chain_work = h(11);
    a.hash_block = h(100);
    b.hash_block = h(1);
    assert!(block_index_work_comparator(&a, &b)); // lower work first regardless of hash
    assert!(!block_index_work_comparator(&b, &a));
    assert!(!block_index_work_comparator(&a, &a));

    a.n_chain_work = h(10);
    b.n_chain_work = h(10);
    a.hash_block = h(1);
    b.hash_block = h(2);
    // Original at equal work: `a.hash > b.hash` makes `a` sort first.
    assert!(!block_index_work_comparator(&a, &b)); // lower hash does NOT sort first
    assert!(block_index_work_comparator(&b, &a)); // higher hash sorts first
    a.hash_block = h(2);
    assert!(!block_index_work_comparator(&a, &a));

    // Original `uint256` numeric ordering, not raw little-endian byte ordering.
    let mut low_numeric = [0u8; 32];
    low_numeric[0] = 0xff; // numeric 255
    let mut high_numeric = [0u8; 32];
    high_numeric[31] = 1; // numeric 2^248
    let mut lo = ReconstructedBlockIndex::placeholder(Hash32::ZERO);
    let mut hi = ReconstructedBlockIndex::placeholder(Hash32::ZERO);
    lo.n_chain_work = h(1);
    hi.n_chain_work = h(1);
    lo.hash_block = Hash32::from_wire_bytes(low_numeric);
    hi.hash_block = Hash32::from_wire_bytes(high_numeric);
    assert!(block_index_work_comparator(&hi, &lo)); // hi hash sorts first at equal work
    assert!(!block_index_work_comparator(&lo, &hi));
    assert!(hi.hash_block < lo.hash_block); // raw byte order would disagree
}

#[test]
fn original_cblockindex_is_super_majority_scan_order_limits_and_boundaries() {
    let mut map = median_chain(5);
    let versions = [1, 3, 2, 4, 3];
    for (i, version) in versions.iter().enumerate() {
        map.get_mut(&h(i as u32)).unwrap().n_version = *version;
    }
    let start = h(4);

    // Original starts at `pstart`, includes current, walks `pprev`, checks
    // `nVersion >= minVersion`, and scans at most `nToCheck` entries.
    assert!(is_super_majority(&map, 3, Some(&start), 2, 3));
    assert!(is_super_majority(&map, 3, Some(&start), 2, 2));
    assert!(!is_super_majority(&map, 3, Some(&start), 2, 1));
    assert!(is_super_majority(&map, 4, Some(&start), 1, 4));
    assert!(!is_super_majority(&map, 4, Some(&start), 1, 1));
    assert!(is_super_majority(&map, 3, Some(&start), 3, 5));
    assert!(!is_super_majority(&map, 3, Some(&start), 4, 5));
    assert!(is_super_majority(&map, 3, Some(&h(2)), 1, 3)); // h1=3 reached after one `pprev` step
    assert!(is_super_majority(&map, 3, Some(&h(2)), 1, 2)); // h1=3 within scan limit
    assert!(!is_super_majority(&map, 3, Some(&h(2)), 1, 1)); // h1=3 beyond scan limit

    assert!(!is_super_majority(&map, 3, None, 1, 10));
    assert!(!is_super_majority(&map, 3, Some(&start), 1, 0));
    assert!(is_super_majority(&map, 3, Some(&start), 0, 0));
    assert!(is_super_majority(&map, 3, None, 0, 10));
    assert!(!is_super_majority(&map, 3, Some(&h(99)), 1, 10));
    assert!(!is_super_majority(
        &std::collections::BTreeMap::new(),
        3,
        Some(&start),
        1,
        10
    ));
    assert!(is_super_majority(
        &std::collections::BTreeMap::new(),
        3,
        None,
        0,
        10
    ));
}

#[test]
fn original_cdiskblockindex_from_cblockindex_copies_all_inherited_fields_and_hash_prev() {
    let mut p = ReconstructedBlockIndex::placeholder(h(50));
    p.phash_block = h(50);
    p.hash_block = h(50);
    p.hash_prev = Some(h(999)); // replaced from `pprev`, matching original conversion
    p.pprev = Some(h(49));
    p.pnext = Some(h(52));
    p.n_height = 50;
    p.n_mint = 300;
    p.n_money_supply = 400;
    p.n_flags = BLOCK_PROOF_OF_STAKE | BLOCK_STAKE_ENTROPY | BLOCK_STAKE_MODIFIER;
    p.n_stake_modifier = 500;
    p.n_stake_modifier_checksum = 600;
    p.hash_proof = h(53);
    p.prevout_stake = OutPoint::new(h(54), 2);
    p.n_stake_time = 777;
    p.n_file = 4;
    p.n_data_pos = 100;
    p.n_undo_pos = 200;
    p.n_chain_work = h(55);
    p.n_chain_tx = 56;
    p.n_status = BLOCK_HAVE_DATA | BLOCK_HAVE_UNDO;
    p.n_tx = 3;
    p.n_version = 4;
    p.hash_merkle_root = h(51);
    p.n_time = 1234;
    p.n_bits = 0x1d00ffff;
    p.n_nonce = 5678;

    let disk = full_disk_block_index_from_block_index(&p);
    let mut expected = p.clone();
    expected.hash_prev = p.pprev.clone();
    assert_eq!(disk, expected);
    assert_eq!(disk.hash_prev, Some(h(49)));
    assert_eq!(disk.n_chain_work, h(55)); // memory-only copied by constructor, not disk-serialized
    assert_eq!(disk.n_chain_tx, 56);
    assert_eq!(disk.n_stake_modifier_checksum, 600);
    assert_eq!(disk.pnext, Some(h(52)));
    assert_eq!(disk.phash_block, h(50));

    let mut no_prev = p.clone();
    no_prev.pprev = None;
    no_prev.hash_prev = Some(h(999));
    let disk = full_disk_block_index_from_block_index(&no_prev);
    assert_eq!(disk.hash_prev, None); // original `hashPrev=0`
    let mut expected = no_prev.clone();
    expected.hash_prev = None;
    assert_eq!(disk, expected);
}

#[test]
fn original_cblockindex_get_block_hash_and_check_index() {
    let p = ReconstructedBlockIndex::placeholder(h(42));
    assert_eq!(p.get_block_hash(), h(42));
    assert!(p.check_index());

    let p = ReconstructedBlockIndex::from_block(&Block::new());
    assert_eq!(p.get_block_hash(), Hash32::ZERO); // original `phashBlock=NULL`; caller supplies key
    assert!(p.check_index());
}

#[test]
fn original_connect_best_block_candidate_selection_order_and_early_returns() {
    let mut map = std::collections::BTreeMap::new();
    let mut valid = std::collections::BTreeSet::new();
    assert_eq!(
        connect_best_block_candidate(&map, &valid, None, &Hash32::ZERO),
        ConnectBestBlockSelection::NoCandidate
    );

    let mut a = ReconstructedBlockIndex::placeholder(h(1));
    a.n_chain_work = h(10);
    a.hash_block = h(1);
    let mut b = ReconstructedBlockIndex::placeholder(h(2));
    b.n_chain_work = h(11);
    b.hash_block = h(2);
    let mut c = ReconstructedBlockIndex::placeholder(h(3));
    c.n_chain_work = h(11); // equal work; lower hash picked by original reverse ordering
    c.hash_block = h(3);
    map.insert(a.hash_block.clone(), a.clone());
    map.insert(b.hash_block.clone(), b.clone());
    map.insert(c.hash_block.clone(), c.clone());
    valid.insert(a.hash_block.clone());
    valid.insert(b.hash_block.clone());
    valid.insert(c.hash_block.clone());

    assert_eq!(
        connect_best_block_candidate(&map, &valid, None, &Hash32::ZERO),
        ConnectBestBlockSelection::Candidate(h(2)) // equal work: lower hash preferred
    );
    assert_eq!(
        connect_best_block_candidate(&map, &valid, Some(&h(2)), &h(11)),
        ConnectBestBlockSelection::AlreadyBest(h(2)) // checked before equal-work
    );
    assert_eq!(
        connect_best_block_candidate(&map, &valid, Some(&h(1)), &h(11)),
        ConnectBestBlockSelection::EqualWork(h(2))
    );
    assert_eq!(
        connect_best_block_candidate(&map, &valid, Some(&h(1)), &h(10)),
        ConnectBestBlockSelection::Candidate(h(2))
    );

    // Lower work cannot displace current best; higher work wins regardless hash.
    let mut higher = ReconstructedBlockIndex::placeholder(h(99));
    higher.n_chain_work = h(12);
    higher.hash_block = h(99); // raw byte order irrelevant; numeric `uint256`
    map.insert(h(99), higher);
    valid.insert(h(99));
    assert_eq!(
        connect_best_block_candidate(&map, &valid, Some(&h(2)), &h(11)),
        ConnectBestBlockSelection::Candidate(h(99))
    );
}

#[test]
fn original_connect_best_block_v_attach_order_fork_and_work_filter() {
    let mut map = std::collections::BTreeMap::new();
    let mut put = |n: u32, work: u32, pprev: Option<u32>, pnext: Option<u32>| {
        let mut p = ReconstructedBlockIndex::placeholder(h(n));
        p.n_chain_work = h(work);
        p.pprev = pprev.map(h);
        p.pnext = pnext.map(h);
        map.insert(h(n), p);
    };
    // Current best h1 on main chain; fork h2/h3 from h0.
    put(0, 1, None, Some(1)); // h0 main chain next h1
    put(1, 2, Some(0), None); // currently `pindexBest`
    put(2, 3, Some(0), None); // fork
    put(3, 4, Some(2), None); // new tip
    drop(put);
    let best = h(1);
    assert_eq!(
        connect_best_block_v_attach(&map, Some(&best), &h(3)),
        vec![h(2), h(3)]
    );
    assert_eq!(
        connect_best_block_v_attach(&map, None, &h(3)),
        vec![h(0), h(2), h(3)]
    );

    // `nChainWork` threshold filters blocks not stronger than current best.
    map.get_mut(&h(2)).unwrap().n_chain_work = h(1); // but h3 still h4; h2 added only if...
    map.get_mut(&h(3)).unwrap().n_chain_work = h(1); // not stronger; output empty
    assert!(connect_best_block_v_attach(&map, Some(&best), &h(3)).is_empty());
}

#[test]
fn original_set_best_chain_plan_find_fork_disconnect_connect_and_no_reorg() {
    let mut map = std::collections::BTreeMap::new();
    let mut put = |n: u32, pprev: Option<u32>, height: i32| {
        let mut p = ReconstructedBlockIndex::placeholder(h(n));
        p.pprev = pprev.map(h);
        p.n_height = height;
        map.insert(h(n), p);
    };
    put(0, None, 0);
    put(1, Some(0), 1); // current best on shorter branch
    put(2, Some(0), 1); // fork side
    put(3, Some(2), 2); // new tip
    drop(put);

    let plan = set_best_chain_plan(&map, Some(&h(1)), &h(3));
    assert_eq!(plan.pfork, Some(h(0)));
    assert_eq!(plan.v_disconnect, vec![h(1)]);
    assert_eq!(plan.v_connect, vec![h(2), h(3)]);

    let plan = set_best_chain_plan(&map, Some(&h(1)), &h(1));
    assert_eq!(plan.pfork, Some(h(1)));
    assert!(plan.v_disconnect.is_empty());
    assert!(plan.v_connect.is_empty());

    let plan = set_best_chain_plan(&map, None, &h(3));
    assert_eq!(plan.pfork, None);
    assert!(plan.v_disconnect.is_empty());
    assert_eq!(plan.v_connect, vec![h(0), h(2), h(3)]);
}

#[test]
fn original_set_best_chain_apply_pnext_best_height_work_hash_and_slow_reset() {
    let mut rec = BlockIndexReconstruction::default();
    let mut put = |n: u32, pprev: Option<u32>, height: i32, work: u32| {
        let key = h(n);
        let mut p = ReconstructedBlockIndex::placeholder(key.clone());
        p.pprev = pprev.map(h);
        p.pnext = None;
        p.n_height = height;
        p.n_chain_work = h(work);
        rec.map_block_index.insert(key.clone(), p);
        key
    };
    let root = put(0, None, 0, 1);
    let a = put(1, Some(0), 1, 2); // currently `pindexBest`, on shorter/current branch
    let b = put(2, Some(0), 1, 3); // replacement
    let _c = put(3, Some(2), 2, 4); // descendant on replacement chain? `vConnect` from pindexNew=2
    rec.map_block_index.get_mut(&root).unwrap().pnext = Some(a.clone());
    rec.pindex_best = Some(a.clone());
    rec.hash_best_chain = Some(a.clone());
    rec.n_best_height = 1;
    rec.n_best_chain_work = h(2);
    rec.pindex_slow = Some(a.clone());

    apply_set_best_chain(&mut rec, &b);
    assert_eq!(rec.pindex_best, Some(b.clone()));
    assert_eq!(rec.hash_best_chain, Some(b.clone()));
    assert_eq!(rec.n_best_height, 1);
    assert_eq!(rec.n_best_chain_work, h(3));
    assert_eq!(rec.pindex_slow, None);
    assert_eq!(rec.map_block_index[&root].pnext, Some(b.clone())); // disconnected a + connected b share fork
    assert!(rec.map_block_index.contains_key(&a)); // original `SetBestChain` removes pnext links, not map entries
}

#[test]
fn original_apply_connect_best_block_in_memory_selects_v_attach_and_applies_set_best_chain() {
    let mut rec = BlockIndexReconstruction::default();
    let mut map_insert = |n: u32, pprev: Option<u32>, height: i32, work: u32| {
        let key = h(n);
        let mut p = ReconstructedBlockIndex::placeholder(key.clone());
        p.pprev = pprev.map(h);
        p.pnext = None;
        p.n_height = height;
        p.n_chain_work = h(work);
        rec.map_block_index.insert(key.clone(), p);
        key
    };
    let root = map_insert(0, None, 0, 1);
    let a = map_insert(1, Some(0), 1, 2);
    let b = map_insert(2, Some(0), 1, 3);
    let c = map_insert(3, Some(2), 2, 4);
    drop(map_insert);
    rec.map_block_index.get_mut(&root).unwrap().pnext = Some(a.clone());
    rec.pindex_best = Some(a.clone());
    rec.hash_best_chain = Some(a.clone());
    rec.n_best_height = 1;
    rec.n_best_chain_work = h(2);

    let mut valid = std::collections::BTreeSet::new();
    valid.insert(a.clone());
    valid.insert(b.clone());
    valid.insert(c.clone());
    // `pindexNewBest` highest `nChainWork` is c. `vAttach=[b,c]`. Original
    // `ConnectBestBlock` calls `SetBestChain` per `vAttach`.
    assert!(apply_connect_best_block(&mut rec, &valid));
    assert_eq!(rec.pindex_best, Some(c.clone()));
    assert_eq!(rec.hash_best_chain, Some(c.clone()));
    assert_eq!(rec.n_best_height, 2);
    assert_eq!(rec.n_best_chain_work, h(4));
    assert_eq!(rec.map_block_index[&root].pnext, Some(b.clone()));
    assert_eq!(rec.map_block_index[&b].pnext, Some(c.clone()));
    assert_eq!(rec.pindex_slow, None);
}

#[test]
fn original_block_locator_set_steps_double_and_genesis_append() {
    let mut map = std::collections::BTreeMap::new();
    for i in 0..=30u32 {
        let mut p = ReconstructedBlockIndex::placeholder(h(i));
        p.n_height = i as i32;
        p.pprev = if i == 0 { None } else { Some(h(i - 1)) };
        p.pnext = if i == 30 { None } else { Some(h(i + 1)) };
        map.insert(h(i), p);
    }
    let mut loc = BlockLocator::new();
    assert!(loc.is_null());
    loc.set_from_pindex(&map, Some(h(30)), &h(0));
    assert_eq!(
        loc.v_have,
        vec![
            h(30),
            h(29),
            h(28),
            h(27),
            h(26),
            h(25),
            h(24),
            h(23),
            h(22),
            h(21),
            h(20),
            h(19),
            h(17),
            h(13),
            h(5),
            h(0)
        ]
    );
    assert!(!loc.is_null());
    // Tip is best -> first locator entry is in main chain.
    assert_eq!(loc.get_distance_back(&map, Some(&h(30))), 0);
    assert_eq!(
        loc.get_block_index(&map, Some(&h(30)), Some(&h(0))),
        Some(h(30))
    );
    assert_eq!(loc.get_height(&map, Some(&h(30)), Some(&h(0))), 30);

    // Unknown first entry: distance increments by initial step 1 only.
    let loc2 = BlockLocator {
        v_have: vec![h(99), h(20)],
    };
    assert_eq!(loc2.get_distance_back(&map, Some(&h(30))), 1);
    assert_eq!(
        loc2.get_block_index(&map, Some(&h(30)), Some(&h(0))),
        Some(h(20))
    );
}

#[test]
fn original_set_best_chain_tail_locator_gate_upgrade_warning_and_time() {
    let mut map = std::collections::BTreeMap::new();
    for i in 0..=200u32 {
        let mut p = ReconstructedBlockIndex::placeholder(h(i));
        p.n_height = i as i32;
        p.n_version = 4; // > `CBlock::CURRENT_VERSION` (3)
        p.pprev = if i == 0 { None } else { Some(h(i - 1)) };
        p.pnext = if i == 200 { None } else { Some(h(i + 1)) };
        map.insert(h(i), p);
    }
    unify_rust_testing::time::set_mock_time(777);

    let tail144 = set_best_chain_tail(&map, &h(144), &h(0), false, false, "echo %s");
    assert!(tail144.locator_update); // `144 % 144 == 0`, not initial download
    assert_eq!(tail144.locator.v_have.first(), Some(&h(144)));
    assert_eq!(tail144.n_time_best_received, 777); // original `GetTime()`
    assert_eq!(tail144.f_verification_progress, 0.0); // `nChainTx=0` in this synthetic chain
    assert_eq!(
        tail144.blocknotify_command.as_deref(),
        Some(format!("echo {}", h(144).to_display_hex()).as_str())
    );
    assert_eq!(tail144.n_transactions_updated_delta, 1);
    assert_eq!(tail144.n_upgraded, 100); // last 100 all version 4
    assert_eq!(
        tail144.str_misc_warning.as_deref(),
        Some("Warning: This version is obsolete, upgrade required!")
    );

    let tail143 = set_best_chain_tail(&map, &h(143), &h(0), false, false, "");
    assert_eq!(tail143.blocknotify_command, None); // empty template
    assert!(!tail143.locator_update);
    assert!(tail143.locator.is_null());

    let tail_initial = set_best_chain_tail(&map, &h(144), &h(0), true, false, "echo %s");
    assert!(!tail_initial.locator_update); // `144` gate requires `!fIsInitialDownload`
    assert_eq!(tail_initial.n_upgraded, 0); // upgrade scan skipped during initial download
    assert_eq!(tail_initial.str_misc_warning, None);
    assert_eq!(tail_initial.blocknotify_command, None); // suppressed during initial download

    let tail0 = set_best_chain_tail(&map, &h(0), &h(0), true, false, "");
    assert!(tail0.locator_update); // `0 % 20160 == 0` unconditional

    unify_rust_testing::time::set_mock_time(0);
}

#[test]
fn original_check_disk_space_boundaries_and_abort_message() {
    assert_eq!(N_MIN_DISK_SPACE, 52_428_800);
    assert_eq!(
        check_disk_space_with_free(N_MIN_DISK_SPACE, 0),
        (true, None)
    );
    assert_eq!(
        check_disk_space_with_free(N_MIN_DISK_SPACE - 1, 0),
        (false, Some("Error: Disk space is low!".to_string()))
    );
    assert!(check_disk_space_with_free(N_MIN_DISK_SPACE + 400, 400).0);
    assert!(!check_disk_space_with_free(N_MIN_DISK_SPACE + 399, 400).0);
    // SetBestChain disk-space gate: `100 * 2 * 2 * pcoinsTip->GetCacheSize()`.
    let additional = 100 * 2 * 2 * 7u64;
    assert!(check_disk_space_with_free(N_MIN_DISK_SPACE + additional, additional).0);
    assert!(!check_disk_space_with_free(N_MIN_DISK_SPACE + additional - 1, additional).0);
}

#[test]
fn original_get_warnings_priority_ladder_statusbar_rpc_and_alerts() {
    // Clean: empty both.
    assert_eq!(
        get_warnings("statusbar", false, true, "", false, false, &[]),
        ""
    );
    assert_eq!(get_warnings("rpc", false, true, "", false, false, &[]), "");

    // Testsafemode only affects rpc.
    assert_eq!(
        get_warnings("rpc", true, true, "", false, false, &[]),
        "test"
    );
    assert_eq!(
        get_warnings("statusbar", true, true, "", false, false, &[]),
        ""
    );

    // Pre-release status bar only, priority 0 (misc warning overrides it).
    assert_eq!(
        get_warnings("statusbar", false, false, "", false, false, &[]),
        "This is a pre-release test build - use at your own risk - do not use for mining or merchant applications"
    );
    assert_eq!(
        get_warnings("statusbar", false, false, "misc!", false, false, &[]),
        "misc!"
    );
    // Misc warning does not set rpc.
    assert_eq!(
        get_warnings("rpc", false, true, "misc!", false, false, &[]),
        ""
    );

    // Invalid longer chain (2000) sets both.
    let msg2000 = "Warning: Displayed transactions may not be correct! You may need to upgrade, or other nodes may need to upgrade.";
    assert_eq!(
        get_warnings("statusbar", false, true, "misc!", true, false, &[]),
        msg2000
    );
    assert_eq!(
        get_warnings("rpc", false, true, "misc!", true, false, &[]),
        msg2000
    );

    // Invalid checkpoint (3000) overrides both.
    let msg3000 = "WARNING: Invalid checkpoint found! Displayed transactions may not be correct! You may need to upgrade, or notify developers.";
    assert_eq!(
        get_warnings("statusbar", false, true, "misc!", true, true, &[]),
        msg3000
    );
    assert_eq!(
        get_warnings("rpc", false, true, "misc!", true, true, &[]),
        msg3000
    );

    // Alerts: only if applies and strictly higher priority; statusbar only.
    let alerts = vec![
        AlertEntry {
            applies_to_me: true,
            n_priority: 3500,
            str_status_bar: "alert3500".into(),
        },
        AlertEntry {
            applies_to_me: true,
            n_priority: 100,
            str_status_bar: "low".into(),
        },
        AlertEntry {
            applies_to_me: false,
            n_priority: 9999,
            str_status_bar: "notme".into(),
        },
    ];
    assert_eq!(
        get_warnings("statusbar", false, true, "", false, true, &alerts),
        "alert3500"
    );
    assert_eq!(
        get_warnings("rpc", false, true, "", false, true, &alerts),
        msg3000
    );
    // Alert priority must exceed current: 2000 alert loses to invalid-longer 2000 tie? strict >.
    let tie = vec![AlertEntry {
        applies_to_me: true,
        n_priority: 2000,
        str_status_bar: "tie".into(),
    }];
    assert_eq!(
        get_warnings("statusbar", false, true, "", true, false, &tie),
        msg2000
    );

    // Unknown channel.
    assert_eq!(
        get_warnings("bogus", false, true, "", false, false, &[]),
        "error"
    );
}

#[test]
fn original_alert_predicates_format_version_subversion_expiry_cancel_applies() {
    assert_eq!(format_version(1_030_005), "1.3.0.5");
    assert_eq!(format_version(80_100), "0.8.1");
    assert_eq!(format_version(100), "0.0.1");
    assert_eq!(
        format_sub_version("Satoshi", 1_030_005, &[]),
        "/Satoshi:1.3.0.5/"
    );
    assert_eq!(
        format_sub_version("Satoshi", 1_030_005, &["a".into(), "b".into()]),
        "/Satoshi:1.3.0.5(a; b)/"
    );

    let mut alert = AlertCore {
        n_relay_until: 2_000,
        n_expiration: 1_000,
        n_id: 5,
        n_cancel: 10,
        n_min_ver: 0,
        n_max_ver: 999_999,
        n_priority: 4000,
        str_status_bar: "hi".into(),
        ..Default::default()
    };
    assert!(!alert.is_null());
    assert!(alert.is_in_effect(999));
    assert!(!alert.is_in_effect(1_000)); // strict `< nExpiration`
    assert!(AlertCore::default().is_null());

    // AppliesToMe: PROTOCOL_VERSION 80100, subver /Satoshi:1.3.0.5/
    assert!(alert.applies_to_me(999));
    assert!(!alert.applies_to_me(1_000));
    alert.set_sub_ver.insert("/Satoshi:1.3.0.5/".into());
    assert!(alert.applies_to_me(999));
    alert.set_sub_ver.insert("/Other:1.0.0/".into());
    alert.set_sub_ver.remove("/Satoshi:1.3.0.5/");
    assert!(!alert.applies_to_me(999));
    alert.set_sub_ver.clear();
    alert.n_min_ver = 80_101;
    assert!(!alert.applies_to_me(999)); // PROTOCOL_VERSION below min
    alert.n_min_ver = 0;
    alert.n_max_ver = 80_099;
    assert!(!alert.applies_to_me(999)); // PROTOCOL_VERSION above max

    // Cancels: not in effect -> false even when id <= nCancel.
    let other = AlertCore {
        n_id: 3,
        ..Default::default()
    };
    let canceller = AlertCore {
        n_cancel: 10,
        n_expiration: 1_000,
        ..Default::default()
    };
    assert!(canceller.cancels(&other, 999));
    assert!(!canceller.cancels(&other, 1_000));
    let other_high = AlertCore {
        n_id: 11,
        ..Default::default()
    };
    assert!(!canceller.cancels(&other_high, 999));
    let mut canceller2 = canceller.clone();
    canceller2.set_cancel.insert(11);
    assert!(canceller2.cancels(&other_high, 999));

    // GetWarnings integration via to_entry.
    let mut a = AlertCore {
        n_expiration: 2_000,
        n_priority: 4000,
        str_status_bar: "alert!".into(),
        ..Default::default()
    };
    a.n_max_ver = 999_999;
    let entry = a.to_entry(1_000);
    assert!(entry.applies_to_me);
    assert_eq!(
        get_warnings("statusbar", false, true, "", false, false, &[entry]),
        "alert!"
    );
    let expired = a.to_entry(2_000);
    assert!(!expired.applies_to_me);
    assert_eq!(
        get_warnings("statusbar", false, true, "", false, false, &[expired]),
        ""
    );
}

#[test]
fn original_process_alert_signature_expiry_reserved_cancel_expire_and_insert() {
    let mk = |id: i32, cancel: i32, exp: i64, msg: &[u8]| AlertCore {
        n_id: id,
        n_cancel: cancel,
        n_expiration: exp,
        n_max_ver: 999_999,
        vch_msg: msg.to_vec(),
        ..Default::default()
    };
    let mut store = TestingAlertStore::new();

    let a1 = mk(1, 0, 1_000, b"a1");
    // Bad signature / expired rejected, nothing stored.
    let o = store.process_alert(&a1, 10, false);
    assert!(!o.accepted && o.rejection == Some(ProcessAlertRejection::BadSignature));
    let o = store.process_alert(&a1, 1_000, true);
    assert!(!o.accepted && o.rejection == Some(ProcessAlertRejection::Expired));
    assert_eq!(store.map_alerts.len(), 0);

    // Accept a1.
    let o = store.process_alert(&a1, 10, true);
    assert!(o.accepted && o.applies_to_me);
    assert_eq!(o.inserted_hash, Some(a1.get_hash()));
    assert_eq!(store.map_alerts.len(), 1);

    // Reserved id with bad shape rejected.
    let bad_reserved = mk(i32::MAX, 0, 1_000, b"bad");
    let o = store.process_alert(&bad_reserved, 10, true);
    assert!(!o.accepted && o.rejection == Some(ProcessAlertRejection::ReservedIdInvalidShape));

    // Reserved id with exact original shape accepted (applies to all).
    let reserved = AlertCore {
        n_id: i32::MAX,
        n_cancel: i32::MAX - 1,
        n_expiration: i32::MAX as i64,
        n_min_ver: 0,
        n_max_ver: i32::MAX,
        n_priority: i32::MAX,
        str_status_bar: "URGENT: Alert key compromised, upgrade required".into(),
        vch_msg: b"reserved".to_vec(),
        ..Default::default()
    };
    let o = store.process_alert(&reserved, 10, true);
    assert!(o.accepted);
    assert_eq!(o.cancelled_ids, vec![1]); // cancels a1 (`nID=1 <= nCancel`)
    assert_eq!(store.map_alerts.len(), 1);

    // Already-cancelled: stored alert cancels incoming.
    let mut store2 = TestingAlertStore::new();
    let canceller = mk(7, 100, 1_000, b"canceller");
    assert!(store2.process_alert(&canceller, 10, true).accepted);
    let victim = mk(50, 0, 1_000, b"victim");
    let o = store2.process_alert(&victim, 10, true);
    assert!(!o.accepted && o.rejection == Some(ProcessAlertRejection::AlreadyCancelled));

    // Expiry sweep: stored alert expired at processing time is removed.
    let mut store3 = TestingAlertStore::new();
    let old = mk(3, 0, 100, b"old");
    assert!(store3.process_alert(&old, 10, true).accepted);
    let fresh = mk(4, 0, 5_000, b"fresh");
    let o = store3.process_alert(&fresh, 500, true);
    assert!(o.accepted);
    assert_eq!(o.expired_ids, vec![3]);
    assert_eq!(store3.map_alerts.len(), 1);
    assert_eq!(
        get_warnings(
            "statusbar",
            false,
            true,
            "",
            false,
            false,
            &store3.entries(500)
        ),
        "" // fresh alert has empty strStatusBar; stored but empty text
    );
}

#[test]
fn original_alert_serialization_and_signature_with_generated_key_and_embedded_keys() {
    // Unsigned serialization roundtrip, field order incl. ordered sets.
    let mut alert = AlertCore {
        n_version: 1,
        n_relay_until: 2_000,
        n_expiration: 3_000,
        n_id: 42,
        n_cancel: 7,
        n_min_ver: 1,
        n_max_ver: 999_999,
        n_priority: 4000,
        str_comment: "c".into(),
        str_status_bar: "status".into(),
        str_reserved: "r".into(),
        ..Default::default()
    };
    alert.set_cancel.insert(3);
    alert.set_cancel.insert(1);
    alert.set_sub_ver.insert("/Satoshi:1.3.0.5/".into());
    let bytes = alert.serialize_unsigned();
    let parsed = AlertCore::deserialize_unsigned(&bytes).unwrap();
    assert_eq!(parsed.n_version, 1);
    assert_eq!(parsed.n_relay_until, 2_000);
    assert_eq!(parsed.n_expiration, 3_000);
    assert_eq!(parsed.n_id, 42);
    assert_eq!(parsed.n_cancel, 7);
    assert_eq!(
        parsed.set_cancel.iter().copied().collect::<Vec<_>>(),
        vec![1, 3]
    );
    assert_eq!(parsed.n_min_ver, 1);
    assert_eq!(parsed.set_sub_ver, alert.set_sub_ver);
    assert_eq!(parsed.n_priority, 4000);
    assert_eq!(parsed.str_status_bar, "status");
    assert_eq!(parsed.serialize_unsigned(), bytes);

    // Generated-key signing (injected key only; no original private key).
    let secp = secp256k1::Secp256k1::new();
    let secret = secp256k1::SecretKey::from_slice(&[9u8; 32]).unwrap();
    let public = secp256k1::PublicKey::from_secret_key(&secp, &secret);
    alert.vch_msg = bytes.clone();
    let digest = unify_rust_testing::hash::double_sha256(&alert.vch_msg);
    let msg = secp256k1::Message::from_digest(digest);
    alert.vch_sig = secp.sign_ecdsa(&msg, &secret).serialize_der().to_vec();
    assert!(alert.check_signature_with_pubkey(&public.serialize()));
    // Wrong key / tampered message / garbage sig fail.
    let other = secp256k1::PublicKey::from_secret_key(
        &secp,
        &secp256k1::SecretKey::from_slice(&[8u8; 32]).unwrap(),
    );
    assert!(!alert.check_signature_with_pubkey(&other.serialize()));
    let mut tampered = alert.clone();
    tampered.vch_msg = b"tampered".to_vec();
    assert!(!tampered.check_signature_with_pubkey(&public.serialize()));
    let mut bad_sig = alert.clone();
    bad_sig.vch_sig = vec![0xff; 8];
    assert!(!bad_sig.check_signature_with_pubkey(&public.serialize()));

    // Embedded original public keys are well-formed 65-byte uncompressed keys;
    // generated-key signatures do not verify against them.
    for hex in [PSZ_MAIN_KEY, PSZ_TEST_KEY] {
        let decoded = unify_rust_testing::serialize::hex_decode(hex).unwrap();
        assert_eq!(decoded.len(), 65);
        assert_eq!(decoded[0], 0x04);
        assert!(!alert.check_signature_with_pubkey(&decoded));
        assert!(!alert.check_signature(false));
        assert!(!alert.check_signature(true));
    }

    // process_alert_checked with embedded keys rejects generated-key alert.
    let mut store = TestingAlertStore::new();
    let o = store.process_alert_checked(&alert, 10, false);
    assert!(!o.accepted && o.rejection == Some(ProcessAlertRejection::BadSignature));
}

#[test]
fn original_alert_relay_to_known_insert_before_condition_and_push_conditions() {
    let mk = |relay_until: i64, exp: i64, msg: &[u8], subver: &str| {
        let mut a = AlertCore {
            n_relay_until: relay_until,
            n_expiration: exp,
            n_max_ver: 999_999,
            vch_msg: msg.to_vec(),
            ..Default::default()
        };
        if !subver.is_empty() {
            a.set_sub_ver.insert(subver.to_string());
        }
        a
    };
    let mut known = std::collections::BTreeSet::new();

    // Not in effect: false, hash NOT inserted.
    let expired = mk(9_999, 100, b"exp", "");
    assert!(!TestingAlertStore::relay_to(
        &expired,
        &mut known,
        80100,
        "/Satoshi:1.3.0.5/",
        500
    ));
    assert!(!known.contains(&expired.get_hash()));

    // Applies to node via subver -> push; second relay already-known -> false.
    let a = mk(0, 5_000, b"a", "/Peer:2.0.0/");
    assert!(TestingAlertStore::relay_to(
        &a,
        &mut known,
        1,
        "/Peer:2.0.0/",
        500
    ));
    assert!(!TestingAlertStore::relay_to(
        &a,
        &mut known,
        1,
        "/Peer:2.0.0/",
        500
    ));

    // Conditions unmet: hash inserted anyway, returns false; retry also false.
    let b = mk(0, 5_000, b"b", "/Peer:2.0.0/");
    assert!(!TestingAlertStore::relay_to(
        &b,
        &mut known,
        1,
        "/Other:1.0.0/",
        500
    ));
    assert!(known.contains(&b.get_hash()));
    assert!(!TestingAlertStore::relay_to(
        &b,
        &mut known,
        1,
        "/Peer:2.0.0/",
        500
    ));

    // Relay-until in future pushes regardless of applies-to.
    let c = mk(1_000, 5_000, b"c", "/Peer:2.0.0/");
    assert!(TestingAlertStore::relay_to(
        &c,
        &mut known,
        1,
        "/Other:1.0.0/",
        500
    ));
    // At relay_until exactly: `adjusted < nRelayUntil` false; no other condition.
    let d = mk(500, 5_000, b"d", "/Peer:2.0.0/");
    assert!(!TestingAlertStore::relay_to(
        &d,
        &mut known,
        1,
        "/Other:1.0.0/",
        500
    ));

    // AppliesToMe pushes even when node's subver/version don't match.
    let e = mk(0, 5_000, b"e", "/Peer:2.0.0/");
    let mut e2 = e.clone();
    e2.set_sub_ver.clear(); // empty matches all, and version range covers 80100
    assert!(TestingAlertStore::relay_to(
        &e2,
        &mut known,
        1,
        "/Other:1.0.0/",
        500
    ));
}

#[test]
fn original_sanitize_string_and_alertnotify_command_construction() {
    assert_eq!(
        sanitize_string("URGENT: Alert key compromised, upgrade required"),
        "URGENT: Alert key compromised, upgrade required"
    );
    assert_eq!(sanitize_string("a&b>c'd-e!f(g)"), "abcdefg");
    assert_eq!(sanitize_string(""), "");
    assert_eq!(
        sanitize_string("x@y.z/w?q;a,b_c d.e"),
        "x@y.z/w?q;a,b_c d.e"
    );
    assert_eq!(sanitize_string("héllo→"), "hllo"); // non-ASCII dropped bytewise

    // Only when applies + non-empty template; sanitized + single-quoted.
    assert_eq!(
        alertnotify_command("echo %s", "a&b alert!", true),
        Some("echo 'ab alert'".to_string())
    );
    assert_eq!(
        alertnotify_command("echo %s %s", "hi", true),
        Some("echo 'hi' 'hi'".to_string()) // replace_all
    );
    assert_eq!(alertnotify_command("echo %s", "hi", false), None);
    assert_eq!(alertnotify_command("", "hi", true), None);
    assert_eq!(
        alertnotify_command("echo done", "hi", true),
        Some("echo done".to_string())
    );
}

#[test]
fn original_block_locator_and_alert_serialization_roundtrip() {
    let loc = BlockLocator {
        v_have: vec![h(30), h(20), h(0)],
    };
    let bytes = loc.serialize(80100, false);
    // version i32 LE + compact count 3 + 3*32 hash bytes
    assert_eq!(bytes.len(), 4 + 1 + 96);
    assert_eq!(&bytes[0..4], &80100i32.to_le_bytes());
    assert_eq!(bytes[4], 3);
    assert_eq!(BlockLocator::deserialize(&bytes, false).unwrap(), loc);

    let gh = loc.serialize(80100, true);
    assert_eq!(gh.len(), 1 + 96); // SER_GETHASH omits version only
    assert_eq!(BlockLocator::deserialize(&gh, true).unwrap(), loc);
    assert!(
        BlockLocator::deserialize(&gh, false).is_err()
            || BlockLocator::deserialize(&gh, false).unwrap().v_have.len() != 3
    );

    let mut alert = AlertCore {
        n_version: 1,
        n_expiration: 5_000,
        n_id: 7,
        n_max_ver: 999_999,
        str_status_bar: "hi".into(),
        ..Default::default()
    };
    alert.vch_msg = alert.serialize_unsigned();
    alert.vch_sig = vec![1, 2, 3, 4];
    let ser = alert.serialize();
    let parsed = AlertCore::deserialize(&ser).unwrap();
    assert_eq!(parsed, alert);
    assert_eq!(parsed.get_hash(), alert.get_hash());
    assert!(AlertCore::deserialize(&ser[..ser.len() - 1]).is_err());
}

#[test]
fn original_block_locator_get_block_hash_first_main_else_genesis() {
    let mut map = std::collections::BTreeMap::new();
    for i in 0..=3u32 {
        let mut p = ReconstructedBlockIndex::placeholder(h(i));
        p.n_height = i as i32;
        p.pprev = if i == 0 { None } else { Some(h(i - 1)) };
        p.pnext = if i == 3 { None } else { Some(h(i + 1)) };
        map.insert(h(i), p);
    }
    let loc = BlockLocator {
        v_have: vec![h(99), h(2), h(1)],
    };
    assert_eq!(loc.get_block_hash(&map, Some(&h(3)), &h(0)), h(2));
    let loc_unknown = BlockLocator {
        v_have: vec![h(99)],
    };
    assert_eq!(loc_unknown.get_block_hash(&map, Some(&h(3)), &h(0)), h(0)); // genesis fallback
}

#[test]
fn original_abort_node_sets_misc_warning_error_state_and_disk_space_path() {
    use unify_rust_testing::chain::ValidationState;

    unify_rust_testing::time::reset_time_for_testing();
    assert_eq!(unify_rust_testing::time::misc_warning(), None);

    // Original `CheckDiskSpace` failure -> `AbortNode(msg)`.
    let (ok, msg) = check_disk_space_with_free(0, 0);
    assert!(!ok);
    let mut state = ValidationState::new();
    assert!(!state.abort_node(msg.as_deref().unwrap()));
    assert!(state.is_error());
    assert_eq!(
        state.abort_message.as_deref(),
        Some("Error: Disk space is low!")
    );
    assert_eq!(
        unify_rust_testing::time::misc_warning().as_deref(),
        Some("Error: Disk space is low!")
    );
    // GetWarnings priority-1000 misc warning surfaces it.
    let misc = unify_rust_testing::time::misc_warning().unwrap();
    assert_eq!(
        get_warnings("statusbar", false, true, &misc, false, false, &[]),
        "Error: Disk space is low!"
    );
    unify_rust_testing::time::reset_time_for_testing();
}

#[test]
fn original_find_block_by_height_start_cache_and_walk() {
    let mut map = std::collections::BTreeMap::new();
    for i in 0..=10u32 {
        let mut p = ReconstructedBlockIndex::placeholder(h(i));
        p.n_height = i as i32;
        p.pprev = if i == 0 { None } else { Some(h(i - 1)) };
        p.pnext = if i == 10 { None } else { Some(h(i + 1)) };
        map.insert(h(i), p);
    }
    let mut st = FindBlockByHeightState::new();
    let find = |st: &mut FindBlockByHeightState, n: i32| {
        st.find_block_by_height(&map, &h(10), &h(0), n, 10)
    };
    assert_eq!(find(&mut st, 3), Some(h(3))); // genesis start (3 < 5)
    assert_eq!(st.pblockindex_fbbh_last, Some(h(3)));
    assert_eq!(find(&mut st, 8), Some(h(8))); // best start (8 >= 5), closer than cached 3
    assert_eq!(find(&mut st, 4), Some(h(4))); // genesis start: |4-0| == |4-8|, not >, keeps genesis
    assert_eq!(find(&mut st, 0), Some(h(0)));
    assert_eq!(find(&mut st, 10), Some(h(10)));
    // Beyond tip: None, cache unchanged from last success (10).
    assert_eq!(find(&mut st, 20), None);
    assert_eq!(st.pblockindex_fbbh_last, Some(h(10)));
    // Below genesis: None.
    assert_eq!(find(&mut st, -1), None);
}

#[test]
fn original_unload_block_index_clears_map_valid_and_best_but_not_stake_seen_or_slow() {
    let mut rec = BlockIndexReconstruction::default();
    rec.map_block_index
        .insert(h(1), ReconstructedBlockIndex::placeholder(h(1)));
    rec.set_block_index_valid.insert(h(1));
    rec.set_stake_seen.insert((OutPoint::new(h(2), 3), 99));
    rec.pindex_genesis_block = Some(h(1));
    rec.pindex_best = Some(h(1));
    rec.hash_best_chain = Some(h(1));
    rec.n_best_height = 5;
    rec.n_best_chain_work = h(6);
    rec.pindex_slow = Some(h(1));
    let mut n_best_invalid_work = h(7);

    unload_block_index(&mut rec, &mut n_best_invalid_work);

    assert!(rec.map_block_index.is_empty());
    assert!(rec.set_block_index_valid.is_empty());
    assert_eq!(rec.pindex_genesis_block, None);
    assert_eq!(rec.pindex_best, None);
    assert_eq!(rec.hash_best_chain, None);
    assert_eq!(rec.n_best_height, 0);
    assert_eq!(rec.n_best_chain_work, Hash32::ZERO);
    assert_eq!(n_best_invalid_work, Hash32::ZERO);
    // Untouched by original UnloadBlockIndex:
    assert_eq!(rec.set_stake_seen.len(), 1);
    assert_eq!(rec.pindex_slow, Some(h(1)));
}
