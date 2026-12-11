//! Original Unify checkpoint constants and checks that do not require chain
//! traversal or checkpoint-message signature verification.

use crate::serialize::Hash32;

pub const GENESIS_HASH: &str = "943dc625657143761f0f01dbf08c45a02260fc4089a27b20de3e42ae8a49154f";

pub const HARD_CHECKPOINTS: &[(i32, &str)] = &[
    (
        0,
        "943dc625657143761f0f01dbf08c45a02260fc4089a27b20de3e42ae8a49154f",
    ),
    (
        5000,
        "bdb71c293421c5546c28d23780f1e8ea153876424fc4534ee23b03c96c25b4fd",
    ),
    (
        10750,
        "666cf55f45d47776862bd958963f46923274562176d7009a33eb6a26e60e2320",
    ),
];

pub const STAKE_MODIFIER_CHECKPOINTS: &[(i32, u64)] = &[(0, 0x0000_0000_0e00_670b)];

pub fn genesis_hash() -> Hash32 {
    Hash32::from_display_hex(GENESIS_HASH).unwrap()
}

/// Original `Checkpoints::CheckHardened` (`CheckBlock` in current header).
pub fn check_hardened(height: i32, hash: &Hash32) -> bool {
    match HARD_CHECKPOINTS.iter().find(|(h, _)| *h == height) {
        Some((_, expected)) => *hash == Hash32::from_display_hex(expected).unwrap(),
        None => true,
    }
}

pub fn check_block(height: i32, hash: &Hash32) -> bool {
    check_hardened(height, hash)
}

pub fn check_stake_modifier_checkpoint(height: i32, checksum: u64) -> bool {
    match STAKE_MODIFIER_CHECKPOINTS
        .iter()
        .find(|(h, _)| *h == height)
    {
        Some((_, expected)) => checksum == *expected,
        None => true,
    }
}

pub fn last_hard_checkpoint_height() -> i32 {
    HARD_CHECKPOINTS.iter().map(|(h, _)| *h).max().unwrap_or(0)
}

/// Original `fSigcheckVerificationFactor`.
pub const F_SIGCHECK_VERIFICATION_FACTOR: f64 = 8.0;

/// Original `CCheckpointData` (`data` mainnet / `dataTestnet`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CheckpointData {
    pub map_checkpoints: &'static [(i32, &'static str)],
    pub n_time_last_checkpoint: i64,
    pub n_transactions_last_checkpoint: i64,
    pub f_transactions_per_day: f64,
}
pub const CHECKPOINT_DATA_MAINNET: CheckpointData = CheckpointData {
    map_checkpoints: HARD_CHECKPOINTS,
    n_time_last_checkpoint: 1_497_449_710,
    n_transactions_last_checkpoint: 22_050,
    f_transactions_per_day: 120.0,
};
pub const CHECKPOINT_DATA_TESTNET: CheckpointData = CheckpointData {
    map_checkpoints: &[(0, GENESIS_HASH)],
    n_time_last_checkpoint: 1_497_449_710,
    n_transactions_last_checkpoint: 0,
    f_transactions_per_day: 120.0,
};
/// Original `Checkpoints()` (`fTestNet` selects testnet data).
pub fn checkpoint_data(f_test_net: bool) -> CheckpointData {
    if f_test_net {
        CHECKPOINT_DATA_TESTNET
    } else {
        CHECKPOINT_DATA_MAINNET
    }
}

/// Original `Checkpoints::GetTotalBlocksEstimate`: highest checkpoint height
/// (`mapCheckpoints.rbegin()->first`).
pub fn get_total_blocks_estimate(f_test_net: bool) -> i32 {
    checkpoint_data(f_test_net)
        .map_checkpoints
        .iter()
        .map(|(h, _)| *h)
        .max()
        .unwrap_or(0)
}

/// Original `Checkpoints::GetLastCheckpoint(mapBlockIndex)`: reverse-iterate
/// checkpoint heights, return the first hash present in `map_block_index`.
pub fn get_last_checkpoint(
    map_block_index: &std::collections::BTreeMap<
        Hash32,
        crate::sqlite_disk_index::ReconstructedBlockIndex,
    >,
    f_test_net: bool,
) -> Option<Hash32> {
    let data = checkpoint_data(f_test_net);
    for (_, display_hash) in data.map_checkpoints.iter().rev() {
        if let Ok(hash) = Hash32::from_display_hex(display_hash) {
            if map_block_index.contains_key(&hash) {
                return Some(hash);
            }
        }
    }
    None
}

/// Original `IsInitialBlockDownload` statics (`nLastUpdate`, `pindexLastBest`).
/// Testing state replaces the function-local statics; `now` injects original
/// `GetTime()`. Early-true branch does **not** update the statics, matching
/// original early return.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InitialBlockDownloadState {
    pub n_last_update: i64,
    pub pindex_last_best: Option<Hash32>,
}
impl InitialBlockDownloadState {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn is_initial_block_download(
        &mut self,
        pindex_best: Option<(&Hash32, i32, i64)>, // (hash, `nBestHeight`, `GetBlockTime()`)
        f_importing: bool,
        f_reindex: bool,
        total_blocks_estimate: i32,
        now: i64,
    ) -> bool {
        let Some((best_hash, n_best_height, best_time)) = pindex_best else {
            return true;
        };
        if f_importing || f_reindex || n_best_height < total_blocks_estimate {
            return true;
        }
        if self.pindex_last_best.as_ref() != Some(best_hash) {
            self.pindex_last_best = Some(best_hash.clone());
            self.n_last_update = now;
        }
        now - self.n_last_update < 15 && best_time < now - 8 * 60 * 60
    }
    /// Convenience with original `Checkpoints::GetTotalBlocksEstimate()`.
    pub fn is_initial_block_download_with_estimate(
        &mut self,
        pindex_best: Option<(&Hash32, i32, i64)>,
        f_importing: bool,
        f_reindex: bool,
        f_test_net: bool,
        now: i64,
    ) -> bool {
        self.is_initial_block_download(
            pindex_best,
            f_importing,
            f_reindex,
            get_total_blocks_estimate(f_test_net),
            now,
        )
    }
}

/// Original `ResetSyncCheckpoint` plan (no `SetBestChain`/`WriteSyncCheckpoint`
/// side effects). `needs_set_best_chain`: last hardened checkpoint is accepted
/// but not in main chain, original calls `SetBestChain` to it first.
/// `hash_pending_checkpoint` + `pending_message_cleared`: last hardened not
/// yet accepted, original sets pending + clears pending message. Then reverse
/// checkpoint search writes the first in-main-chain checkpoint, else genesis
/// (`hashGenesisBlockTestNet` equals mainnet genesis hash in original).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResetSyncCheckpointPlan {
    pub needs_set_best_chain: Option<Hash32>,
    pub hash_pending_checkpoint: Option<Hash32>,
    pub pending_message_cleared: bool,
    pub write_sync_checkpoint: Hash32,
}
pub fn reset_sync_checkpoint_plan(
    map_block_index: &std::collections::BTreeMap<
        Hash32,
        crate::sqlite_disk_index::ReconstructedBlockIndex,
    >,
    pindex_best: Option<&Hash32>,
    f_test_net: bool,
) -> ResetSyncCheckpointPlan {
    let data = checkpoint_data(f_test_net);
    let last_hash = data
        .map_checkpoints
        .last()
        .and_then(|(_, h)| Hash32::from_display_hex(h).ok())
        .unwrap_or(Hash32::ZERO);

    let mut needs_set_best_chain = None;
    let mut hash_pending_checkpoint = None;
    let mut pending_message_cleared = false;
    match map_block_index.get(&last_hash) {
        Some(last) if !last.is_in_main_chain(pindex_best) => {
            needs_set_best_chain = Some(last_hash.clone());
        }
        Some(_) => {}
        None => {
            hash_pending_checkpoint = Some(last_hash.clone());
            pending_message_cleared = true;
        }
    }

    // After a successful `SetBestChain` to the last hardened checkpoint it is
    // in the main chain, so the reverse search finds it first.
    let mut write_sync_checkpoint = genesis_hash();
    for (_, display_hash) in data.map_checkpoints.iter().rev() {
        let Ok(hash) = Hash32::from_display_hex(display_hash) else {
            continue;
        };
        let in_main = needs_set_best_chain.as_ref() == Some(&hash)
            || map_block_index
                .get(&hash)
                .is_some_and(|p| p.is_in_main_chain(pindex_best));
        if map_block_index.contains_key(&hash) && in_main {
            write_sync_checkpoint = hash;
            break;
        }
    }

    ResetSyncCheckpointPlan {
        needs_set_best_chain,
        hash_pending_checkpoint,
        pending_message_cleared,
        write_sync_checkpoint,
    }
}

/// Original `Checkpoints::GuessVerificationProgress(pindex)`.
/// `n_now` injects original `time(NULL)` (wall clock, not adjusted time).
/// `pindex=None` (`NULL`) returns `0.0`.
pub fn guess_verification_progress(
    pindex: Option<(i64, i64)>, // (`nChainTx`, `nTime`)
    data: &CheckpointData,
    n_now: i64,
) -> f64 {
    let Some((n_chain_tx, n_time)) = pindex else {
        return 0.0;
    };
    let (f_work_before, f_work_after) = if n_chain_tx <= data.n_transactions_last_checkpoint {
        let n_cheap_before = n_chain_tx as f64;
        let n_cheap_after = data.n_transactions_last_checkpoint as f64 - n_chain_tx as f64;
        let n_expensive_after =
            (n_now - data.n_time_last_checkpoint) as f64 / 86_400.0 * data.f_transactions_per_day;
        (
            n_cheap_before,
            n_cheap_after + n_expensive_after * F_SIGCHECK_VERIFICATION_FACTOR,
        )
    } else {
        let n_cheap_before = data.n_transactions_last_checkpoint as f64;
        let n_expensive_before = n_chain_tx as f64 - data.n_transactions_last_checkpoint as f64;
        let n_expensive_after = (n_now - n_time) as f64 / 86_400.0 * data.f_transactions_per_day;
        (
            n_cheap_before + n_expensive_before * F_SIGCHECK_VERIFICATION_FACTOR,
            n_expensive_after * F_SIGCHECK_VERIFICATION_FACTOR,
        )
    };
    f_work_before / (f_work_before + f_work_after)
}

/// Original `GuessVerificationProgress` at current wall time (`time::get_time`,
/// i.e. mock-aware original `GetTime()` which returns `time(NULL)`).
pub fn guess_verification_progress_current(pindex: Option<(i64, i64)>, f_test_net: bool) -> f64 {
    guess_verification_progress(
        pindex,
        &checkpoint_data(f_test_net),
        crate::time::get_time(),
    )
}

// Synchronized-checkpoint message verification needs original Secp256k1,
// `CUnsignedSyncCheckpoint` serialization, `CSyncCheckpoint::vchMsg/vchSig`,
// original checkpoint-master public key, descendant checks, chain insertion,
// and `hashSyncCheckpoint` persistence. It is deliberately not implemented.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_hard_checkpoint_hashes() {
        for (height, display_hash) in HARD_CHECKPOINTS {
            let hash = Hash32::from_display_hex(display_hash).unwrap();
            assert!(check_hardened(*height, &hash));
            assert!(!check_hardened(*height, &Hash32::ZERO));
            assert!(check_hardened(height + 1, &Hash32::ZERO));
        }
    }

    #[test]
    fn original_stake_modifier_checkpoint() {
        assert!(check_stake_modifier_checkpoint(0, 0x0000_0000_0e00_670b));
        assert!(!check_stake_modifier_checkpoint(0, 0));
        assert!(check_stake_modifier_checkpoint(1, 0));
    }

    #[test]
    fn original_genesis_and_last_checkpoint() {
        assert_eq!(genesis_hash().to_display_hex(), GENESIS_HASH);
        assert_eq!(last_hard_checkpoint_height(), 10750);
    }

    #[test]
    fn original_get_total_blocks_estimate_and_last_checkpoint() {
        assert_eq!(get_total_blocks_estimate(false), 10750);
        assert_eq!(get_total_blocks_estimate(true), 0);
        assert_eq!(
            checkpoint_data(false).n_transactions_last_checkpoint,
            22_050
        );
        assert_eq!(checkpoint_data(false).n_time_last_checkpoint, 1_497_449_710);
        assert_eq!(checkpoint_data(false).f_transactions_per_day, 120.0);
        assert_eq!(checkpoint_data(true).n_transactions_last_checkpoint, 0);
        assert_eq!(F_SIGCHECK_VERIFICATION_FACTOR, 8.0);

        let h5000 = Hash32::from_display_hex(HARD_CHECKPOINTS[1].1).unwrap();
        let h10750 = Hash32::from_display_hex(HARD_CHECKPOINTS[2].1).unwrap();
        let mut map = std::collections::BTreeMap::new();
        assert_eq!(get_last_checkpoint(&map, false), None);
        map.insert(
            h5000.clone(),
            crate::sqlite_disk_index::ReconstructedBlockIndex::placeholder(h5000.clone()),
        );
        assert_eq!(get_last_checkpoint(&map, false), Some(h5000.clone()));
        map.insert(
            h10750.clone(),
            crate::sqlite_disk_index::ReconstructedBlockIndex::placeholder(h10750.clone()),
        );
        assert_eq!(get_last_checkpoint(&map, false), Some(h10750));
        // Testnet map has only genesis.
        assert_eq!(get_last_checkpoint(&map, true), None);
        map.insert(
            genesis_hash(),
            crate::sqlite_disk_index::ReconstructedBlockIndex::placeholder(genesis_hash()),
        );
        assert_eq!(get_last_checkpoint(&map, true), Some(genesis_hash()));
    }

    #[test]
    fn original_guess_verification_progress_branches_and_boundaries() {
        let data = CHECKPOINT_DATA_MAINNET;
        let t_last = data.n_time_last_checkpoint;

        assert_eq!(guess_verification_progress(None, &data, t_last), 0.0);
        // At genesis-chain-tx 0, now == last checkpoint time: 0 / 22050.
        assert_eq!(
            guess_verification_progress(Some((0, 0)), &data, t_last),
            0.0
        );
        // Halfway before last checkpoint.
        assert_eq!(
            guess_verification_progress(Some((11_025, 0)), &data, t_last),
            0.5
        );
        // Exactly at last checkpoint tx count, now == last time: 22050/22050.
        assert_eq!(
            guess_verification_progress(Some((22_050, t_last)), &data, t_last),
            1.0
        );
        // After last checkpoint, block time == now: expensiveAfter = 0.
        assert_eq!(
            guess_verification_progress(Some((22_170, t_last)), &data, t_last),
            1.0
        );
        // After last checkpoint by 120 tx, block time one day ago:
        // before = 22050 + 120*8 = 23010; after = 120*8 = 960.
        let p = 23_010.0_f64 / (23_010.0 + 960.0);
        let got = guess_verification_progress(Some((22_170, t_last - 86_400)), &data, t_last);
        assert!((got - p).abs() < 1e-12, "got={got} expected={p}");
        // One day after last checkpoint with chainTx == last count (before
        // branch): expensiveAfter = 120, after = 0 + 120*8 = 960.
        let expected = 22_050.0 / (22_050.0 + 960.0);
        let got = guess_verification_progress(Some((22_050, t_last)), &data, t_last + 86_400);
        assert!((got - expected).abs() < 1e-12);
    }

    #[test]
    fn original_is_initial_block_download_statics_and_early_true() {
        let best = Hash32::from_wire_bytes([7; 32]);
        let other = Hash32::from_wire_bytes([8; 32]);
        let mut st = InitialBlockDownloadState::new();

        // Null best / importing / reindexing / below estimate: true, and the
        // statics are NOT updated (original early return).
        assert!(st.is_initial_block_download(None, false, false, 0, 1_000));
        assert!(st.is_initial_block_download(Some((&best, 100, 0)), true, false, 0, 1_000));
        assert!(st.is_initial_block_download(Some((&best, 100, 0)), false, true, 0, 1_000));
        assert!(st.is_initial_block_download(Some((&best, 100, 0)), false, false, 101, 1_000));
        assert_eq!(st.pindex_last_best, None);
        assert_eq!(st.n_last_update, 0);

        // At/above estimate, best block old (>8h): initial download true.
        // First sighting updates statics to now.
        assert!(st.is_initial_block_download(Some((&best, 100, 900)), false, false, 100, 100_000));
        assert_eq!(st.pindex_last_best, Some(best.clone()));
        assert_eq!(st.n_last_update, 100_000);
        // 10s later, still same best, still true (<15s window, old block).
        assert!(st.is_initial_block_download(Some((&best, 100, 900)), false, false, 100, 100_010));
        assert_eq!(st.n_last_update, 100_000);
        // 15s later is NOT < 15: false.
        assert!(!st.is_initial_block_download(Some((&best, 100, 900)), false, false, 100, 100_015));

        // Fresh best block (within 8h of now): false even in window.
        assert!(!st.is_initial_block_download(
            Some((&best, 100, 99_999)),
            false,
            false,
            100,
            100_010
        ));

        // Best changes: statics reset to now; old block -> true again.
        assert!(st.is_initial_block_download(Some((&other, 101, 900)), false, false, 100, 200_000));
        assert_eq!(st.pindex_last_best, Some(other.clone()));
        assert_eq!(st.n_last_update, 200_000);

        // Estimate helper: mainnet estimate 10750.
        let mut st2 = InitialBlockDownloadState::new();
        assert!(st2.is_initial_block_download_with_estimate(
            Some((&best, 10_749, 0)),
            false,
            false,
            false,
            5_000
        ));
        assert!(!st2.is_initial_block_download_with_estimate(
            Some((&best, 10_750, 5_000)),
            false,
            false,
            false,
            5_000
        ));
    }

    #[test]
    fn original_reset_sync_checkpoint_plan_main_chain_pending_and_genesis_fallback() {
        let h5000 = Hash32::from_display_hex(HARD_CHECKPOINTS[1].1).unwrap();
        let h10750 = Hash32::from_display_hex(HARD_CHECKPOINTS[2].1).unwrap();
        let genesis = genesis_hash();
        let idx = |hash: Hash32, pnext: Option<Hash32>| {
            let mut p =
                crate::sqlite_disk_index::ReconstructedBlockIndex::placeholder(hash.clone());
            p.hash_block = hash;
            p.pnext = pnext;
            p
        };

        // Last hardened accepted but not in main chain -> SetBestChain to it,
        // then write it.
        let mut map = std::collections::BTreeMap::new();
        map.insert(h10750.clone(), idx(h10750.clone(), None));
        map.insert(h5000.clone(), idx(h5000.clone(), Some(h10750.clone())));
        let plan = reset_sync_checkpoint_plan(&map, Some(&h5000), false);
        assert_eq!(plan.needs_set_best_chain, Some(h10750.clone()));
        assert_eq!(plan.hash_pending_checkpoint, None);
        assert!(!plan.pending_message_cleared);
        assert_eq!(plan.write_sync_checkpoint, h10750);

        // Last hardened in main chain (== best) -> write it directly.
        let plan = reset_sync_checkpoint_plan(&map, Some(&h10750), false);
        assert_eq!(plan.needs_set_best_chain, None);
        // h10750 has pnext None but == pindexBest, so IsInMainChain true.
        assert_eq!(plan.write_sync_checkpoint, h10750.clone());

        // Last hardened missing -> pending set + message cleared; write falls
        // back to highest in-main checkpoint (5000), else genesis.
        let mut map2 = std::collections::BTreeMap::new();
        map2.insert(h5000.clone(), idx(h5000.clone(), Some(genesis.clone())));
        let plan = reset_sync_checkpoint_plan(&map2, Some(&h5000), false);
        assert_eq!(plan.needs_set_best_chain, None);
        assert_eq!(plan.hash_pending_checkpoint, Some(h10750.clone()));
        assert!(plan.pending_message_cleared);
        assert_eq!(plan.write_sync_checkpoint, h5000);

        // Nothing accepted -> genesis fallback.
        let plan = reset_sync_checkpoint_plan(&std::collections::BTreeMap::new(), None, false);
        assert_eq!(plan.hash_pending_checkpoint, Some(h10750));
        assert_eq!(plan.write_sync_checkpoint, genesis);
    }

    #[test]
    fn original_guess_verification_progress_testnet_degenerate_nan() {
        // Testnet degenerate case: chainTx=0, lastTx=0, now==last time ->
        // original computes 0.0/0.0 = NaN.
        let testnet = CHECKPOINT_DATA_TESTNET;
        let t_last = testnet.n_time_last_checkpoint;
        let nan = guess_verification_progress(Some((0, t_last)), &testnet, t_last);
        assert!(nan.is_nan());
    }
}
