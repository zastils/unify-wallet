//! Original Unify difficulty retargeting (`GetNextWorkRequired`, PoW/PoS
//! branches) in testing form. No consensus replacement; original Unify remains
//! unmodified. Original `fTestNet`, `nTargetSpacing`, `nInterval`,
//! `nTargetTimespan`, `nProofOfWorkLimit`, `LAST_POW_BLOCK`, `CBigNum`, `nBits`,
//! `nTime`, `nHeight`, `pprev`, `pblock`, `pindexLast`, `pindexBest`.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI64, Ordering};

use num_bigint::BigInt;
use num_traits::Zero;

use crate::block::BlockHeader;
use crate::proof_of_stake::{LAST_POW_BLOCK, TARGET_SPACING_1_SECONDS, TARGET_SPACING_2_SECONDS};
use crate::proof_of_work::{get_compact, proof_of_work_limit_value, set_compact};
use crate::serialize::Hash32;
use crate::sqlite_disk_index::ReconstructedBlockIndex;

/// Original `nTargetTimespan = 10 * 60`.
pub const N_TARGET_TIMESPAN: i64 = 10 * 60;
/// Original initial `nTargetSpacing = TARGETSPACING_1`.
pub const N_TARGET_SPACING: i64 = TARGET_SPACING_1_SECONDS;
/// Original mutable `nTargetSpacing`, initialized `TARGETSPACING_1`. Original
/// `GetPoSDifficulty` mutates it to `TARGETSPACING_1` / `TARGETSPACING_2`.
static N_TARGET_SPACING_RUNTIME: AtomicI64 = AtomicI64::new(TARGET_SPACING_1_SECONDS);

/// Original `nTargetSpacing`.
pub fn n_target_spacing() -> i64 {
    N_TARGET_SPACING_RUNTIME.load(Ordering::SeqCst)
}

/// Testing setter + original `GetPoSDifficulty` mutation target. Original
/// `nTargetSpacing`.
pub fn set_n_target_spacing(value: i64) {
    N_TARGET_SPACING_RUNTIME.store(value, Ordering::SeqCst);
}

/// Original `nInterval = nTargetTimespan / nTargetSpacing`, computed before
/// original `GetPoSDifficulty` may mutate `nTargetSpacing`.
pub const N_INTERVAL: i64 = N_TARGET_TIMESPAN / TARGET_SPACING_1_SECONDS;
/// Original `nProofOfWorkLimit`, compact `CBigNum::GetCompact`.
pub fn proof_of_work_limit_compact() -> u32 {
    get_compact(&proof_of_work_limit_value())
}

/// Original `CBigNum::GetCompact` after clamping `bnNew` / `bnTarget` to
/// `nProofOfWorkLimit`. Original does not clamp negative values here; original
/// proof-of-work validation rejects invalid negative targets separately.
fn compact_clamped_to_proof_work_limit(value: &BigInt) -> u32 {
    let limit = proof_of_work_limit_value();
    if *value > limit {
        get_compact(&limit)
    } else {
        get_compact(value)
    }
}

fn prev_key(
    map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
    key: &Hash32,
) -> Option<Hash32> {
    map_block_index.get(key).and_then(|p| p.pprev.clone())
}

/// Original `ComputeMaxBits`, `nTargetSpacing`, `nTargetTimespan`, `nProofOfWorkLimit`,
/// `nBase`, `nTime`, `fTestNet`. Original maximum 400% adjustment per
/// `nTargetTimespan*4`. `nBits`, `CBigNum`, `CBigNum::SetCompact`,
/// `CBigNum::GetCompact`. `nTargetSpacing`. `nTargetTimespan`. `nTime`.
/// `nProofOfWorkLimit`.
pub fn compute_max_bits(
    bn_target_limit: &BigInt,
    n_base: u32,
    mut n_time: i64,
    f_test_net: bool,
    n_target_spacing: i64,
) -> u32 {
    // Original testnet `fTestNet` + `nTargetSpacing*2`. `nTargetSpacing`.
    if f_test_net && n_time > n_target_spacing * 2 {
        return get_compact(bn_target_limit);
    }

    let mut bn_result = set_compact(n_base);
    while n_time > 0 && bn_result < *bn_target_limit {
        // Maximum 400% adjustment...
        bn_result *= 4;
        // ... in best-case exactly 4-times-normal target time
        n_time -= N_TARGET_TIMESPAN * 4;
    }
    if bn_result > *bn_target_limit {
        bn_result = bn_target_limit.clone();
    }
    get_compact(&bn_result)
}

/// Original `ComputeMinWork`. `nBase`, `nTime`, `nProofOfWorkLimit`, `fTestNet`,
/// `nTargetSpacing`. Original calls `ComputeMaxBits(nProofOfWorkLimit,nBase,nTime)`.
pub fn compute_min_work(n_base: u32, n_time: i64) -> u32 {
    compute_min_work_with_testnet(n_base, n_time, false, N_TARGET_SPACING)
}

/// Original `ComputeMinWork`, testing injection for original `fTestNet` +
/// `nTargetSpacing`.
pub fn compute_min_work_with_testnet(
    n_base: u32,
    n_time: i64,
    f_test_net: bool,
    n_target_spacing: i64,
) -> u32 {
    compute_max_bits(
        &proof_of_work_limit_value(),
        n_base,
        n_time,
        f_test_net,
        n_target_spacing,
    )
}

/// Original `ComputeMinStake`. `nBase`, `nTime`, `nProofOfWorkLimit`. Original
/// `CBigNum`, `CBigNum::SetCompact`, `CBigNum::GetCompact`. `bnResult=nBase;
/// bnResult *=2`. Original maximum 200% adjustment per day; `nTime -= 24*60*60`.
/// Clamp `nProofOfWorkLimit`. `nTime`.
pub fn compute_min_stake(n_base: u32, mut n_time: i64) -> u32 {
    let n_proof_of_work_limit = proof_of_work_limit_value();
    let mut bn_result = set_compact(n_base);
    bn_result *= 2;
    while n_time > 0 && bn_result < n_proof_of_work_limit {
        // Maximum 200% adjustment per day...
        bn_result *= 2;
        n_time -= 24 * 60 * 60;
    }
    if bn_result > n_proof_of_work_limit {
        bn_result = n_proof_of_work_limit;
    }
    get_compact(&bn_result)
}

/// Original `GetLastBlockIndex`. Walk `pprev` while `pindex` exists,
/// `pindex->pprev` exists, and `pindex->IsProofOfStake() != fProofOfStake`.
pub fn get_last_block_index(
    map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
    mut pindex: Option<Hash32>,
    f_proof_of_stake: bool,
) -> Option<Hash32> {
    while let Some(key) = pindex.clone() {
        let Some(block) = map_block_index.get(&key) else {
            break;
        };
        if block.pprev.is_none() || block.is_proof_of_stake() == f_proof_of_stake {
            break;
        }
        pindex = block.pprev.clone();
    }
    pindex
}

/// Original `GetNextWorkRequired_V1`. `pblock`, `pindexLast`, `fTestNet`,
/// `nTargetSpacing`, `nInterval`, `nTargetTimespan`, `nProofOfWorkLimit`,
/// `nBits`, `nTime`, `nHeight`, `pprev`. `nTargetSpacing` is injected because
/// original uses a mutable global.
pub fn get_next_work_required_v1(
    map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
    pindex_last_key: Option<&Hash32>,
    pblock: &BlockHeader,
    f_test_net: bool,
    n_target_spacing: i64,
) -> u32 {
    let n_proof_of_work_limit = proof_of_work_limit_compact();

    // Original `Genesis block` check in `GetNextWorkRequired_V1`.
    let Some(pindex_last_key) = pindex_last_key else {
        return n_proof_of_work_limit;
    };
    let Some(pindex_last) = map_block_index.get(pindex_last_key) else {
        return n_proof_of_work_limit;
    };

    let n_height = pindex_last.n_height;
    let n_bits = pindex_last.n_bits;
    let n_time = pindex_last.n_time as i64;
    let next_height = n_height as i64 + 1;

    // Original `Only change once per interval`.
    if next_height % N_INTERVAL != 0 {
        // Original `Special difficulty rule for testnet`.
        if f_test_net {
            // Original: new block timestamp more than `nTargetSpacing*2` since
            // last block allows min-difficulty block.
            if (pblock.time as i64) > n_time + n_target_spacing * 2 {
                return n_proof_of_work_limit;
            }

            // Original `Return the last non-special-min-difficulty-rules-block`.
            let mut pindex = Some(pindex_last_key.clone());
            while let Some(key) = pindex.clone() {
                let Some(block) = map_block_index.get(&key) else {
                    break;
                };
                if block.pprev.is_none() {
                    break;
                }
                if block.n_height as i64 % N_INTERVAL == 0 || block.n_bits != n_proof_of_work_limit
                {
                    break;
                }
                pindex = block.pprev.clone();
            }
            return pindex
                .and_then(|key| map_block_index.get(&key).map(|p| p.n_bits))
                .unwrap_or(n_proof_of_work_limit);
        }

        return n_bits;
    }

    // Original Unify fix against arbitrary difficulty changes. `blockstogoback`
    // `nInterval-1`; `nInterval` except first retarget after genesis.
    let mut blocks_to_go_back = N_INTERVAL - 1;
    if next_height != N_INTERVAL {
        blocks_to_go_back = N_INTERVAL;
    }

    // Original `Go back by what we want to be 14 days worth of blocks` comment,
    // actual `nTargetTimespan` in Unify `nTargetTimespan=10*60`.
    let mut pindex_first = Some(pindex_last_key.clone());
    for _ in 0..blocks_to_go_back {
        if pindex_first.is_none() {
            break;
        }
        pindex_first = pindex_first
            .as_ref()
            .and_then(|key| prev_key(map_block_index, key));
    }
    let Some(pindex_first_key) = pindex_first else {
        // Original `assert(pindexFirst)`; testing returns safe proof-of-work
        // limit instead of dereferencing null. Valid original chains cannot hit
        // this boundary.
        return n_proof_of_work_limit;
    };
    let Some(pindex_first) = map_block_index.get(&pindex_first_key) else {
        return n_proof_of_work_limit;
    };

    // Original `nActualTimespan`, clamps `nTargetTimespan/4`,
    // `nTargetTimespan*4`.
    let mut n_actual_timespan = n_time - pindex_first.n_time as i64;
    n_actual_timespan = n_actual_timespan.clamp(N_TARGET_TIMESPAN / 4, N_TARGET_TIMESPAN * 4);

    // Original `CBigNum::SetCompact`, `nActualTimespan`, `nTargetTimespan`,
    // `nProofOfWorkLimit`, `CBigNum::GetCompact`.
    let mut bn_new = set_compact(n_bits);
    bn_new *= n_actual_timespan;
    bn_new /= N_TARGET_TIMESPAN;
    compact_clamped_to_proof_work_limit(&bn_new)
}

/// Original `DarkGravityWave`. `PastBlocksMin=24`, `PastBlocksMax=24`,
/// `nTargetSpacing`, `nProofOfWorkLimit`, `nBits`, `nHeight`, `nTime`, `pprev`.
/// `n_target_spacing` is injected because original uses a mutable global.
pub fn dark_gravity_wave(
    map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
    pindex_last_key: Option<&Hash32>,
    n_target_spacing: i64,
) -> u32 {
    let n_proof_of_work_limit = proof_of_work_limit_compact();
    const PAST_BLOCKS_MIN: i64 = 24;
    const PAST_BLOCKS_MAX: i64 = 24;

    let Some(pindex_last_key) = pindex_last_key else {
        return n_proof_of_work_limit;
    };
    let Some(block_last_solved) = map_block_index.get(pindex_last_key) else {
        return n_proof_of_work_limit;
    };
    if block_last_solved.n_height == 0 || block_last_solved.n_height < PAST_BLOCKS_MIN as i32 {
        return n_proof_of_work_limit;
    }

    let mut block_reading = Some(pindex_last_key.clone());
    let mut n_actual_timespan: i64 = 0;
    let mut last_block_time: i64 = 0;
    let mut count_blocks: i64 = 0;
    let mut past_difficulty_average = BigInt::zero();
    let mut past_difficulty_average_prev = BigInt::zero();

    let mut i: i64 = 1;
    while let Some(key) = block_reading.clone() {
        let Some(block) = map_block_index.get(&key) else {
            break;
        };
        if block.n_height <= 0 {
            break;
        }
        if PAST_BLOCKS_MAX > 0 && i > PAST_BLOCKS_MAX {
            break;
        }
        count_blocks += 1;

        let block_time = block.n_time as i64;
        let block_n_bits = block.n_bits;
        let block_pprev = block.pprev.clone();

        if count_blocks <= PAST_BLOCKS_MIN {
            let reading_target = set_compact(block_n_bits);
            if count_blocks == 1 {
                past_difficulty_average = reading_target;
            } else {
                past_difficulty_average = ((past_difficulty_average_prev.clone() * count_blocks)
                    + reading_target)
                    / (count_blocks + 1);
            }
            past_difficulty_average_prev = past_difficulty_average.clone();
        }

        if last_block_time > 0 {
            let diff = last_block_time - block_time;
            n_actual_timespan += diff;
        }
        last_block_time = block_time;

        if block_pprev.is_none() {
            break;
        }
        block_reading = block_pprev;
        i += 1;
    }

    let mut bn_new = past_difficulty_average;
    let _n_target_timespan = count_blocks * n_target_spacing;

    if n_actual_timespan < _n_target_timespan / 2 {
        n_actual_timespan = _n_target_timespan / 2;
    }
    if n_actual_timespan > _n_target_timespan * 2 {
        n_actual_timespan = _n_target_timespan * 2;
    }
    bn_new *= n_actual_timespan;
    bn_new /= _n_target_timespan;
    compact_clamped_to_proof_work_limit(&bn_new)
}

/// Original `GetPoSDifficulty`. `nInterval`, `nTargetSpacing`, original
/// `pindexBest->nHeight`, `pindexLast`, `nProofOfWorkLimit`, `LAST_POW_BLOCK`,
/// `GetLastBlockIndex`, `nBits`, `nTime`. `pindex_best_height` is injected
/// because original reads global `pindexBest`.
pub fn get_po_s_difficulty(
    map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
    pindex_last_key: Option<&Hash32>,
    pindex_best_height: i32,
) -> u32 {
    let n_proof_of_work_limit = proof_of_work_limit_compact();

    // Original mutates `nTargetSpacing` from `TARGETSPACING_1` to
    // `TARGETSPACING_2` when `pindexBest->nHeight+1 >= LAST_POW_BLOCK`.
    let n_target_spacing = if pindex_best_height as i64 + 1 >= LAST_POW_BLOCK as i64 {
        TARGET_SPACING_2_SECONDS
    } else {
        TARGET_SPACING_1_SECONDS
    };
    // Original `GetPoSDifficulty` mutates global `nTargetSpacing`.
    set_n_target_spacing(n_target_spacing);

    let bn_target_limit_compact = n_proof_of_work_limit;

    let Some(pindex_last_key) = pindex_last_key else {
        return bn_target_limit_compact;
    };
    let Some(pindex_last) = map_block_index.get(pindex_last_key) else {
        return bn_target_limit_compact;
    };

    // Original `GetLastBlockIndex(pindexLast,true)`.
    let pindex_prev_key =
        get_last_block_index(map_block_index, Some(pindex_last_key.clone()), true);
    // Original `GetLastBlockIndex(pindexPrev->pprev,true)`.
    let pindex_prev_prev_key = pindex_prev_key
        .as_ref()
        .and_then(|key| prev_key(map_block_index, key))
        .and_then(|prev| get_last_block_index(map_block_index, Some(prev), true));

    // Original `Reset difficulty for PoS switchover`.
    if pindex_last.n_height < LAST_POW_BLOCK + 50 {
        return bn_target_limit_compact;
    }

    let Some(pindex_prev_key) = pindex_prev_key else {
        return bn_target_limit_compact;
    };
    let Some(pindex_prev_prev_key) = pindex_prev_prev_key else {
        return bn_target_limit_compact;
    };
    let Some(pindex_prev) = map_block_index.get(&pindex_prev_key) else {
        return bn_target_limit_compact;
    };
    let Some(pindex_prev_prev) = map_block_index.get(&pindex_prev_prev_key) else {
        return bn_target_limit_compact;
    };

    let mut n_actual_spacing = pindex_prev.n_time as i64 - pindex_prev_prev.n_time as i64;

    // Original `Normalize extreme values`.
    n_actual_spacing = n_actual_spacing.clamp(1, 2200);

    // Original `bnNew.SetCompact(pindexPrev->nBits); bnNew *= ...; bnNew /=
    // ...`; `nInterval`.
    let mut bn_new = set_compact(pindex_prev.n_bits);
    bn_new *= (N_INTERVAL - 1) * n_target_spacing + n_actual_spacing + n_actual_spacing;
    bn_new /= (N_INTERVAL + 1) * n_target_spacing;

    compact_clamped_to_proof_work_limit(&bn_new)
}

/// Original `CBlockHeader::UpdateTime`, full testing wrapper around original
/// `GetAdjustedTime`, `pindexPrev->GetMedianTimePast`, `fTestNet`,
/// `GetNextWorkRequired`, `nTime`, `nBits`. `adjusted_time` injects original
/// `GetAdjustedTime()`. `pindex_prev_key`. `pindex_best_height`. `nTargetSpacing`.
/// Original requires `pindexPrev`; testing `None` is not accepted. `pblock` for
/// `GetNextWorkRequired` is this updated header. `nTime = max(
/// pindexPrev->GetMedianTimePast()+1, adjusted_time)`. If `f_test_net`, `nBits =
/// GetNextWorkRequired(pindexPrev,this)`. `nTargetSpacing`. No testnet `nBits`
/// update when false.
pub fn update_time(
    header: &mut BlockHeader,
    map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
    pindex_prev_key: &Hash32,
    adjusted_time: i64,
    f_test_net: bool,
    pindex_best_height: i32,
    n_target_spacing: i64,
) {
    let median_time_past_prev =
        crate::sqlite_disk_index::get_median_time_past(map_block_index, pindex_prev_key);
    header.update_time_with_adjusted_time(
        median_time_past_prev,
        adjusted_time,
        f_test_net,
        |updated| {
            get_next_work_required(
                map_block_index,
                Some(pindex_prev_key),
                updated,
                f_test_net,
                pindex_best_height,
                n_target_spacing,
            )
        },
    );
}

/// Original `GetNextWorkRequired`, using original global `nTargetSpacing`
/// instead of injecting it. `pindexLast`, `pblock`, `fTestNet`, `pindexBest`.
pub fn get_next_work_required_original(
    map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
    pindex_last_key: Option<&Hash32>,
    pblock: &BlockHeader,
    f_test_net: bool,
    pindex_best_height: i32,
) -> u32 {
    get_next_work_required(
        map_block_index,
        pindex_last_key,
        pblock,
        f_test_net,
        pindex_best_height,
        n_target_spacing(),
    )
}

/// Original `CBlockHeader::UpdateTime`, using original `GetAdjustedTime()`
/// instead of injecting `adjusted_time`. `pindexPrev`, `pindexBest->nHeight`,
/// `nTargetSpacing`, `fTestNet`. Original `GetAdjustedTime`; testing
/// `time::set_mock_time` + `time::nTimeOffset`; `nTimeOffset` itself is filled
/// by original `AddTimeData`.
pub fn update_time_original(
    header: &mut BlockHeader,
    map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
    pindex_prev_key: &Hash32,
    f_test_net: bool,
    pindex_best_height: i32,
    n_target_spacing: i64,
) {
    update_time(
        header,
        map_block_index,
        pindex_prev_key,
        crate::time::get_adjusted_time(),
        f_test_net,
        pindex_best_height,
        n_target_spacing,
    );
}

/// Original `CBlockHeader::UpdateTime`, using original `GetAdjustedTime`, global
/// `nTargetSpacing`, `nInterval`, `fTestNet`, `pindexPrev`, `pindexBest`;
/// `nTargetSpacing` may be mutated by original `GetPoSDifficulty`.
pub fn update_time_original_runtime(
    header: &mut BlockHeader,
    map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
    pindex_prev_key: &Hash32,
    f_test_net: bool,
    pindex_best_height: i32,
) {
    update_time_original(
        header,
        map_block_index,
        pindex_prev_key,
        f_test_net,
        pindex_best_height,
        n_target_spacing(),
    );
}

/// Original `GetNextWorkRequired`. Dispatch:
/// `pindexLast->nHeight >= LAST_POW_BLOCK` → `GetPoSDifficulty`;
/// `pindexLast->nHeight > 2211` → `DarkGravityWave`; otherwise
/// `GetNextWorkRequired_V1`. `pblock`, `pindexLast`, `pindexBest`, `fTestNet`,
/// `nTargetSpacing`. `n_target_spacing` is current original `nTargetSpacing`
/// for testnet V1; `GetPoSDifficulty` chooses `TARGETSPACING_1/2`.
pub fn get_next_work_required(
    map_block_index: &BTreeMap<Hash32, ReconstructedBlockIndex>,
    pindex_last_key: Option<&Hash32>,
    pblock: &BlockHeader,
    f_test_net: bool,
    pindex_best_height: i32,
    n_target_spacing: i64,
) -> u32 {
    let Some(pindex_last_key_ref) = pindex_last_key else {
        return proof_of_work_limit_compact();
    };
    let pindex_last_height = map_block_index
        .get(pindex_last_key_ref)
        .map(|p| p.n_height)
        .unwrap_or(0);

    // Original `CBlockHeader::UpdateTime` calls `GetNextWorkRequired`, which
    // dereferences `pindexLast`; valid original calls have `pindexLast`.
    if pindex_last_height >= LAST_POW_BLOCK {
        return get_po_s_difficulty(map_block_index, pindex_last_key, pindex_best_height);
    }
    if pindex_last_height > 2211 {
        return dark_gravity_wave(map_block_index, pindex_last_key, n_target_spacing);
    }
    get_next_work_required_v1(
        map_block_index,
        pindex_last_key,
        pblock,
        f_test_net,
        n_target_spacing,
    )
}
