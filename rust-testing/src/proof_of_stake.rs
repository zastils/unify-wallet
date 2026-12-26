//! Constants and narrowly proven original Unify proof-of-stake calculations.
//! Full `ComputeNextStakeModifier`, kernel checks, coinbase checks, rewards,
//! checkpoint signing, and chain validation are intentionally not claimed.

pub const LAST_POW_BLOCK: i32 = 10; // UNIFY new-genesis: PoW for first 10 blocks, PoS after
pub const COINBASE_MATURITY: i32 = 1;
pub const N_STAKE_MIN_AGE_SECONDS: i64 = 4 * 60 * 60; // Original nStakeMinAge
pub const N_STAKE_MAX_AGE_SECONDS: i64 = 30 * 24 * 60 * 60; // Original nStakeMaxAge
pub const N_MODIFIER_INTERVAL_SECONDS: i64 = 2 * 60 * 60; // Original nModifierInterval
pub const TARGET_SPACING_1_SECONDS: i64 = 5 * 60; // Original TARGETSPACING_1
pub const TARGET_SPACING_2_SECONDS: i64 = 60; // Original TARGETSPACING_2; post-PoS
pub const MODIFIER_INTERVAL_RATIO: i64 = 3; // Check original kernel.cpp use

/// Original `GetCoinAgeWeight`: linear coin-age weight, saturated at
/// `nStakeMaxAge`, with no reward until `nStakeMinAge`.
pub fn get_coin_age_weight(interval_beginning: i64, interval_end: i64) -> i64 {
    let available = interval_end - interval_beginning - N_STAKE_MIN_AGE_SECONDS;
    available.clamp(0, N_STAKE_MAX_AGE_SECONDS)
}

/// Original `CheckCoinStakeTimestamp` v0.3 protocol check.
pub fn check_coin_stake_timestamp(time_block: i64, time_tx: i64) -> bool {
    time_block == time_tx
}

/// Original `CBlock::GetStakeEntropyBit` uses bit zero of block hash `Get64()`.
pub fn get_stake_entropy_bit_from_hash64(hash64: u64) -> u32 {
    (hash64 & 1) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coin_age_weight_boundaries_match_original() {
        assert_eq!(get_coin_age_weight(0, 0), 0);
        assert_eq!(get_coin_age_weight(0, N_STAKE_MIN_AGE_SECONDS - 1), 0);
        assert_eq!(get_coin_age_weight(0, N_STAKE_MIN_AGE_SECONDS), 0);
        assert_eq!(get_coin_age_weight(0, N_STAKE_MIN_AGE_SECONDS + 1), 1);
        assert_eq!(
            get_coin_age_weight(0, N_STAKE_MIN_AGE_SECONDS + N_STAKE_MAX_AGE_SECONDS + 999),
            N_STAKE_MAX_AGE_SECONDS
        );
    }

    #[test]
    fn timestamp_and_entropy() {
        assert!(check_coin_stake_timestamp(123, 123));
        assert!(!check_coin_stake_timestamp(123, 124));
        assert_eq!(get_stake_entropy_bit_from_hash64(1), 1);
        assert_eq!(get_stake_entropy_bit_from_hash64(2), 0);
    }
}
