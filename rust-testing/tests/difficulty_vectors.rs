use unify_rust_testing::block::BlockHeader;
use unify_rust_testing::difficulty::*;
use unify_rust_testing::proof_of_stake::LAST_POW_BLOCK;
use unify_rust_testing::proof_of_work::{get_compact, set_compact};
use unify_rust_testing::serialize::Hash32;
use unify_rust_testing::sqlite_disk_index::ReconstructedBlockIndex;
use unify_rust_testing::stake_modifier::BLOCK_PROOF_OF_STAKE;

fn h(n: u32) -> Hash32 {
    let mut raw = [0u8; 32];
    raw[..4].copy_from_slice(&n.to_le_bytes());
    Hash32::from_wire_bytes(raw)
}

fn put(
    map: &mut std::collections::BTreeMap<Hash32, ReconstructedBlockIndex>,
    key: u32,
    n_height: i32,
    n_time: u32,
    n_bits: u32,
    pprev: Option<u32>,
    n_flags: u32,
) {
    let mut p = ReconstructedBlockIndex::placeholder(h(key));
    p.n_height = n_height;
    p.n_time = n_time;
    p.n_bits = n_bits;
    p.pprev = pprev.map(h);
    p.n_flags = n_flags;
    map.insert(h(key), p);
}

fn pblock() -> BlockHeader {
    BlockHeader::new()
}

#[test]
fn original_get_next_work_required_v1_unify_retarget_clamps_and_order() {
    let limit = proof_of_work_limit_compact();
    let mut map = std::collections::BTreeMap::new();
    put(&mut map, 0, 0, 0, limit, None, 0);
    put(&mut map, 1, 1, 150, limit, Some(0), 0); // clamp actual timespan to `nTargetTimespan/4`
    let key1 = h(1);
    assert_eq!(
        get_next_work_required_v1(&map, Some(&key1), &pblock(), false, N_TARGET_SPACING),
        get_compact(&(set_compact(limit) / 4))
    );

    let mut map = std::collections::BTreeMap::new();
    put(&mut map, 0, 0, 0, limit, None, 0);
    put(&mut map, 1, 1, 100_000, limit, Some(0), 0); // clamp actual timespan to `nTargetTimespan*4`
    let key1 = h(1);
    let out = get_next_work_required_v1(&map, Some(&key1), &pblock(), false, N_TARGET_SPACING);
    assert_eq!(out, limit); // `2x` result clamped to proof-of-work limit
}

#[test]
fn original_get_next_work_required_v1_special_testnet_and_non_retarget() {
    let limit = proof_of_work_limit_compact();
    let mut map = std::collections::BTreeMap::new();
    put(&mut map, 0, 0, 100, limit, None, 0);
    let key0 = h(0);

    // Non-retarget, non-testnet returns `pindexLast->nBits`.
    let p = map.get_mut(&key0).unwrap();
    p.n_bits = 0x1d00ffff;
    assert_eq!(
        get_next_work_required_v1(&map, Some(&key0), &pblock(), false, N_TARGET_SPACING),
        0x1d00ffff
    );

    // Original testnet: `pblock->nTime > pindexLast->nTime + nTargetSpacing*2`.
    let p = map.get_mut(&key0).unwrap();
    p.n_bits = 0x1d00ffff;
    let mut pblock = pblock();
    pblock.time = 100 + (N_TARGET_SPACING * 2) as u32 + 1;
    assert_eq!(
        get_next_work_required_v1(&map, Some(&key0), &pblock, true, N_TARGET_SPACING),
        limit
    );

    // Original testnet `Return last non-special-min-difficulty-rules-block`.
    pblock.time = 100;
    let mut map2 = std::collections::BTreeMap::new();
    put(&mut map2, 0, 0, 0, limit, None, 0);
    put(&mut map2, 1, 1, 1, limit, Some(0), 0); // nHeight%nInterval !=0 and nBits==proof limit
    put(&mut map2, 2, 2, 2, limit, Some(1), 0); // current nHeight%nInterval==0
    let key2 = h(2); // next_height=3 not retarget, but testnet branch is used
    let out = get_next_work_required_v1(&map2, Some(&key2), &pblock, true, N_TARGET_SPACING);
    assert_eq!(out, limit); // reaches genesis proof-of-work limit
}

#[test]
fn original_get_last_block_index_proof_of_stake_walking() {
    let mut map = std::collections::BTreeMap::new();
    put(&mut map, 0, 0, 0, 0, None, 0);
    put(&mut map, 1, 1, 10, 0, Some(0), 0); // PoW
    put(&mut map, 2, 2, 20, 0, Some(1), BLOCK_PROOF_OF_STAKE); // PoS
    put(&mut map, 3, 3, 30, 0, Some(2), 0); // PoW

    assert_eq!(
        get_last_block_index(&map, Some(h(3)), true),
        Some(h(2)) // stop when `pindex->IsProofOfStake()==fProofOfStake`
    );
    assert_eq!(
        get_last_block_index(&map, Some(h(3)), false),
        Some(h(3)) // current PoW already matches
    );
    assert_eq!(
        get_last_block_index(&map, Some(h(2)), false),
        Some(h(1)) // walk backwards over PoS
    );
    assert_eq!(get_last_block_index(&map, None, true), None);
    assert_eq!(get_last_block_index(&map, Some(h(0)), true), Some(h(0))); // `pprev==NULL` stops
}

#[test]
fn original_dark_gravity_wave_basic_clamps_and_minimums() {
    let limit = proof_of_work_limit_compact();
    let n_target_spacing = N_TARGET_SPACING;

    // Uniform chain; original scans `PastBlocksMax=24`, uses `PastBlocksMin=24`.
    let mut map = std::collections::BTreeMap::new();
    put(&mut map, 0, 0, 0, limit, None, 0);
    for i in 1u32..32 {
        put(
            &mut map,
            i,
            i as i32,
            i * n_target_spacing as u32,
            limit,
            Some(i - 1),
            0,
        );
    }
    let key29 = h(29);
    let out = dark_gravity_wave(&map, Some(&key29), n_target_spacing);
    let expected = get_compact(&((set_compact(limit) * 23) / 24));
    assert_eq!(out, expected); // original scans 24 readings / 23 intervals for uniform spacing
    assert!(out != 0);

    let key0 = h(0);
    assert_eq!(
        dark_gravity_wave(&map, Some(&key0), n_target_spacing),
        limit
    ); // `nHeight==0`
    let key23 = h(23);
    assert_eq!(
        dark_gravity_wave(&map, Some(&key23), n_target_spacing),
        limit
    ); // `nHeight < PastBlocksMin`
    assert_eq!(dark_gravity_wave(&map, None, n_target_spacing), limit);
}

#[test]
fn original_get_po_s_difficulty_reset_and_uniform_formula() {
    let limit = proof_of_work_limit_compact();

    let mut reset_map = std::collections::BTreeMap::new();
    put(
        &mut reset_map,
        0,
        LAST_POW_BLOCK,
        0,
        limit,
        None,
        BLOCK_PROOF_OF_STAKE,
    );
    let reset_key = h(0);
    assert_eq!(
        get_po_s_difficulty(&reset_map, Some(&reset_key), LAST_POW_BLOCK),
        limit // `nHeight < LAST_POW_BLOCK + 50`
    );

    let mut map = std::collections::BTreeMap::new();
    let key0 = h(51);
    let key1 = h(52);
    let mut prev = ReconstructedBlockIndex::placeholder(key0.clone());
    prev.n_height = LAST_POW_BLOCK + 49;
    prev.n_time = 0;
    prev.n_bits = limit;
    prev.n_flags = BLOCK_PROOF_OF_STAKE;
    prev.pprev = None;
    let mut cur = ReconstructedBlockIndex::placeholder(key1.clone());
    cur.n_height = LAST_POW_BLOCK + 50;
    cur.n_time = 60;
    cur.n_bits = limit;
    cur.n_flags = BLOCK_PROOF_OF_STAKE;
    cur.pprev = Some(key0.clone());
    map.insert(key0.clone(), prev);
    map.insert(key1.clone(), cur);
    // `pindexLast==pindexPrev`, `pindexPrevPrev==prev`.
    // `nActualSpacing=60`; `nTargetSpacing=60` because
    // `pindexBest->nHeight+1 >= LAST_POW_BLOCK`.
    assert_eq!(
        get_po_s_difficulty(&map, Some(&key1), LAST_POW_BLOCK + 50),
        limit
    );
}

#[test]
fn original_get_next_work_required_dispatch_heights_and_empty() {
    let mut map = std::collections::BTreeMap::new();
    let key = h(0);
    let pblock = pblock();
    let limit = proof_of_work_limit_compact();

    assert_eq!(
        get_next_work_required(&map, None, &pblock, false, 0, N_TARGET_SPACING),
        limit
    );

    put(&mut map, 0, 0, 0, limit, None, 0);
    assert_eq!(
        get_next_work_required(&map, Some(&key), &pblock, false, 0, N_TARGET_SPACING),
        limit
    );

    let mut map = std::collections::BTreeMap::new();
    put(
        &mut map,
        0,
        LAST_POW_BLOCK,
        0,
        limit,
        None,
        BLOCK_PROOF_OF_STAKE,
    );
    let key = h(0);
    assert_eq!(
        get_next_work_required(
            &map,
            Some(&key),
            &pblock,
            false,
            LAST_POW_BLOCK,
            N_TARGET_SPACING
        ),
        limit
    );

    assert_eq!(N_INTERVAL, 2);
    assert_eq!(N_TARGET_TIMESPAN, 600);
}

#[test]
fn original_cblockheader_update_time_original_get_adjusted_time() {
    unify_rust_testing::time::reset_time_for_testing();
    unify_rust_testing::time::set_mock_time(100);
    unify_rust_testing::time::set_time_offset_for_testing(50); // original `nTimeOffset`

    let mut map = std::collections::BTreeMap::new();
    let key = h(0);
    put(&mut map, 0, 0, 100, 0x1d00ffff, None, 0);

    let mut header = pblock();
    update_time_original(&mut header, &map, &key, false, 0, N_TARGET_SPACING);
    assert_eq!(unify_rust_testing::time::get_adjusted_time(), 150);
    assert_eq!(header.time, 150); // `max(median+1, GetAdjustedTime())`
    unify_rust_testing::time::reset_time_for_testing();
}

#[test]
fn original_cblockheader_update_time_full_injected_wrapper() {
    let mut map = std::collections::BTreeMap::new();
    let key = h(0);
    put(&mut map, 0, 0, 100, 0x1d00ffff, None, 0);

    let mut header = pblock();
    header.bits = 0x1234_5678;
    let original_bits = header.bits;

    update_time(&mut header, &map, &key, 50, false, 0, N_TARGET_SPACING);
    assert_eq!(header.time, 101); // `pindexPrev->GetMedianTimePast()+1`
    assert_eq!(header.bits, original_bits); // non-testnet no `nBits` update

    let mut header = pblock();
    header.bits = original_bits;
    update_time(&mut header, &map, &key, 150, false, 0, N_TARGET_SPACING);
    assert_eq!(header.time, 150); // `max(median+1, adjusted_time)`
    assert_eq!(header.bits, original_bits);

    let mut header = pblock();
    header.bits = original_bits;
    let adjusted_time = 150;
    let mut expected_header = header.clone();
    expected_header.time = 150;
    let expected_bits = get_next_work_required(
        &map,
        Some(&key),
        &expected_header,
        true,
        0,
        N_TARGET_SPACING,
    );
    update_time(
        &mut header,
        &map,
        &key,
        adjusted_time,
        true,
        0,
        N_TARGET_SPACING,
    );
    assert_eq!(header.time, 150);
    assert_eq!(header.bits, expected_bits); // original testnet `GetNextWorkRequired`
    assert_eq!(
        unify_rust_testing::sqlite_disk_index::get_median_time_past(&map, &key),
        100
    );
}

#[test]
fn original_n_target_spacing_mutation_and_runtime_dispatch() {
    set_n_target_spacing(N_TARGET_SPACING);
    assert_eq!(n_target_spacing(), N_TARGET_SPACING);
    assert_eq!(N_INTERVAL, N_TARGET_TIMESPAN / N_TARGET_SPACING); // original `nInterval` snapshot
    set_n_target_spacing(123);
    assert_eq!(n_target_spacing(), 123);
    set_n_target_spacing(N_TARGET_SPACING);

    let mut map = std::collections::BTreeMap::new();
    let key = h(0);
    put(
        &mut map,
        0,
        LAST_POW_BLOCK,
        0,
        proof_of_work_limit_compact(),
        None,
        BLOCK_PROOF_OF_STAKE,
    );
    let pblock_header = pblock();
    let _ =
        get_next_work_required_original(&map, Some(&key), &pblock_header, false, LAST_POW_BLOCK);
    // Original `GetPoSDifficulty` `nTargetSpacing` mutation. `nInterval` itself
    // was computed before mutation in original and remains `N_INTERVAL`.
    assert_eq!(n_target_spacing(), 60); // `TARGETSPACING_2`
    assert_eq!(N_INTERVAL, 2);
    assert_eq!(N_TARGET_TIMESPAN, 600);

    // Original `CBlockHeader::UpdateTime` runtime wrapper uses current
    // `nTargetSpacing`; testing restore.
    set_n_target_spacing(N_TARGET_SPACING);
    let mut header = pblock();
    // `pindexPrev` etc; just ensure no panic + `nTime`.
    let mut simple_map = std::collections::BTreeMap::new();
    let prev_key = h(99);
    put(&mut simple_map, 99, 0, 100, 0, None, 0);
    update_time_original_runtime(&mut header, &simple_map, &prev_key, false, 0);
    assert!(header.time >= 101);
    set_n_target_spacing(N_TARGET_SPACING);
}

#[test]
fn original_compute_max_bits_min_work_min_stake_and_adjustment_boundaries() {
    let limit = proof_of_work_limit_compact();
    let target_limit = set_compact(limit); // original `nProofOfWorkLimit` approximate `SetCompact(GetCompact(...))`
    let exact_limit = unify_rust_testing::proof_of_work::proof_of_work_limit_value();
    assert_eq!(compute_min_work(limit, 0), get_compact(&set_compact(limit)));
    assert_eq!(compute_min_work(limit, -1), limit); // original `nTime` unchanged; no loop
    assert_eq!(compute_min_work(limit, 1_000_000), limit); // clamp `nProofOfWorkLimit`
    assert_eq!(compute_min_work(0, 1), 0); // original zero `nBase`, no clamp; `nTime` runs but `bnResult<nProofOfWorkLimit`, `0*4=0`
    assert!(target_limit > num_bigint::BigInt::from(0));

    let mut n_base = 0x1d00ffff;
    let n_time = N_TARGET_TIMESPAN * 4; // one original `nTime -= nTargetTimespan*4`
    let one = compute_min_work(n_base, n_time - 1); // no full 4x period
    let full = compute_min_work(n_base, n_time); // one full 4x period
    assert!(full >= one);
    n_base = limit;
    let full = compute_min_work(n_base, n_time);
    assert_eq!(full, limit); // clamp `nProofOfWorkLimit`
    let _ = exact_limit;

    // Original testnet `nTime > nTargetSpacing*2` min-difficulty.
    assert_eq!(
        compute_min_work_with_testnet(0x1d00ffff, N_TARGET_SPACING * 2 + 1, true, N_TARGET_SPACING),
        limit
    );
    assert_ne!(
        compute_min_work_with_testnet(0x1d00ffff, N_TARGET_SPACING * 2, true, N_TARGET_SPACING),
        limit
    ); // original strictly `>`, not `>=`

    let stake_base = 0x1d00ffff;
    let zero = compute_min_stake(stake_base, 0); // original `nTime=0`, but `bnResult*=2`
    let one_day = compute_min_stake(stake_base, 24 * 60 * 60 - 1); // no full day
    let full_day = compute_min_stake(stake_base, 24 * 60 * 60); // one `nTime -= 24*60*60`
    assert!(full_day >= one_day);
    assert!(zero >= stake_base); // `nBase` then `*2`, clamped only against `nProofOfWorkLimit`
    assert_eq!(compute_min_stake(limit, 1), limit); // clamp `nProofOfWorkLimit`
    assert_eq!(compute_min_stake(limit, 1_000_000), limit);
}
