//! Original Unify proof-of-stake kernel + coin-age verification on explicit
//! in-memory data. No key creation/signing for original Unify checkpoint keys;
//! tests may generate independent synthetic keys.

use num_bigint::BigInt;
use num_traits::Zero;

use crate::block::Block;
use crate::proof_of_stake::{
    get_coin_age_weight, N_STAKE_MAX_AGE_SECONDS, N_STAKE_MIN_AGE_SECONDS,
};
use crate::proof_of_work::{bigint_to_hash, hash_to_bigint, set_compact};
use crate::serialize::{Hash32, Writer};
use crate::stake_modifier::{stake_modifier_selection_interval, BLOCK_STAKE_MODIFIER};
use crate::transaction::{OutPoint, Transaction};

pub const COIN: i64 = 100_000_000;
pub const CENT: i64 = 1_000_000;
pub const SECONDS_PER_DAY: i64 = 24 * 60 * 60;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KernelError {
    NotCoinStake,
    TimestampViolation,
    MinAgeViolation,
    PrevoutOutOfRange,
    NegativeValue,
    MissingBlockIndex(Hash32),
    BlockNotIndexed(Hash32),
    ReachedBestBlock {
        pindex_height: i32,
        from_height: i32,
    },
    UnableToGetKernelStakeModifier,
    SourceBlockNotFound(Hash32),
    MissingTransaction(Hash32),
    MissingSourceBlock(Hash32),
    MissingPreviousOutput,
    VerifySignatureFailed,
    KernelFailed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KernelCheckOutputs {
    pub hash_proof_of_stake: Hash32,
    pub target_proof_of_stake: Hash32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KernelModifier {
    pub n_stake_modifier: u64,
    pub n_stake_modifier_height: i32,
    pub n_stake_modifier_time: i64,
}

/// Original `CBlockIndex` fields needed by `GetKernelStakeModifier`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KernelBlockIndex {
    pub hash: Hash32,
    pub prev: Option<usize>,
    pub pnext: Option<usize>,
    pub n_height: i32,
    pub n_time: i64,
    pub generated_stake_modifier: bool,
    pub n_stake_modifier: u64,
}
impl KernelBlockIndex {
    pub fn generated_stake_modifier_flag() -> u32 {
        BLOCK_STAKE_MODIFIER
    }
}

#[allow(clippy::too_many_arguments)]
pub fn check_stake_kernel_hash(
    n_bits: u32,
    block_from: &Block,
    n_tx_prev_offset: u32,
    tx_prev: &Transaction,
    prevout: &OutPoint,
    n_time_tx: u32,
    n_stake_modifier_override: Option<u64>, // testing only; None calls original chain lookup
    chain: Option<(&[KernelBlockIndex], Hash32)>,
    f_print_proof_of_stake: bool,
    adjusted_time: i64,
) -> Result<KernelCheckOutputs, KernelError> {
    // Original checks timestamps/min-age before `GetKernelStakeModifier`.
    check_kernel_timestamps(block_from, tx_prev, n_time_tx)?;
    let n_stake_modifier = if let Some(modifier) = n_stake_modifier_override {
        modifier
    } else {
        let (chain_slice, hash_block_from) =
            chain.ok_or(KernelError::UnableToGetKernelStakeModifier)?;
        get_kernel_stake_modifier(
            chain_slice,
            hash_block_from,
            f_print_proof_of_stake,
            adjusted_time,
        )?
        .n_stake_modifier
    };
    check_stake_kernel_hash_with_modifier(
        n_bits,
        block_from,
        n_tx_prev_offset,
        tx_prev,
        prevout,
        n_time_tx,
        n_stake_modifier,
    )
}

/// Original timestamp checks in `CheckStakeKernelHash` order:
/// missing prev-tx time falls back to block time; `nTimeTx < nTimeTxPrev`
/// violation; `nTimeBlockFrom + nStakeMinAge > nTimeTx` min-age violation.
/// Returns effective `nTimeTxPrev`.
pub fn check_kernel_timestamps(
    block_from: &Block,
    tx_prev: &Transaction,
    n_time_tx: u32,
) -> Result<u32, KernelError> {
    let n_time_block_from = block_from.header.time;
    let mut n_time_tx_prev = tx_prev.time;
    if n_time_tx_prev == 0 {
        n_time_tx_prev = n_time_block_from;
    }
    if n_time_tx < n_time_tx_prev {
        return Err(KernelError::TimestampViolation);
    }
    if n_time_block_from + N_STAKE_MIN_AGE_SECONDS as u32 > n_time_tx {
        return Err(KernelError::MinAgeViolation);
    }
    Ok(n_time_tx_prev)
}

/// Same original kernel check when `nStakeModifier` has already been selected
/// by `GetKernelStakeModifier`. This isolates exactly the original PoS hash.
pub fn check_stake_kernel_hash_with_modifier(
    n_bits: u32,
    block_from: &Block,
    n_tx_prev_offset: u32,
    tx_prev: &Transaction,
    prevout: &OutPoint,
    n_time_tx: u32,
    n_stake_modifier: u64,
) -> Result<KernelCheckOutputs, KernelError> {
    let n_time_block_from = block_from.header.time;
    let n_time_tx_prev = check_kernel_timestamps(block_from, tx_prev, n_time_tx)?;

    let prevout_n = prevout.n as usize;
    if prevout_n >= tx_prev.vout.len() {
        return Err(KernelError::PrevoutOutOfRange);
    }
    let n_value_in = tx_prev.vout[prevout_n].value;
    if n_value_in < 0 {
        return Err(KernelError::NegativeValue);
    }
    let n_coin_day_weight = (BigInt::from(n_value_in)
        * BigInt::from(get_coin_age_weight(n_time_tx_prev as i64, n_time_tx as i64))
        / BigInt::from(COIN))
        / BigInt::from(SECONDS_PER_DAY);
    let bn_target_per_coin_day = set_compact(n_bits);
    let target_proof_of_stake =
        bigint_to_hash(&(n_coin_day_weight.clone() * bn_target_per_coin_day.clone()));

    let mut ss = Writer::new();
    ss.u64(n_stake_modifier);
    ss.u32(n_time_block_from);
    ss.u32(n_tx_prev_offset);
    ss.u32(n_time_tx_prev);
    ss.u32(prevout.n);
    ss.u32(n_time_tx);
    let hash_proof_of_stake = Hash32(crate::hash::double_sha256(&ss.bytes));
    if hash_to_bigint(&hash_proof_of_stake) > (n_coin_day_weight * bn_target_per_coin_day) {
        return Err(KernelError::KernelFailed);
    }
    Ok(KernelCheckOutputs {
        hash_proof_of_stake,
        target_proof_of_stake,
    })
}

/// Better `Result<bool,Err>` for callers; original returns false when checks
/// fail, not necessarily an internal error. `check_stake_kernel_hash` uses
/// `Err(KernelFailed)` for “hash does not meet target”, so map that to false.
pub fn check_stake_kernel_hash_bool(
    /* same args */ n_bits: u32,
    block_from: &Block,
    n_tx_prev_offset: u32,
    tx_prev: &Transaction,
    prevout: &OutPoint,
    n_time_tx: u32,
    n_stake_modifier: u64,
) -> bool {
    check_stake_kernel_hash_with_modifier(
        n_bits,
        block_from,
        n_tx_prev_offset,
        tx_prev,
        prevout,
        n_time_tx,
        n_stake_modifier,
    )
    .is_ok()
}

pub fn get_kernel_stake_modifier(
    chain: &[KernelBlockIndex],
    hash_block_from: Hash32,
    f_print_proof_of_stake: bool,
    adjusted_time: i64,
) -> Result<KernelModifier, KernelError> {
    let pindex_from_id = chain
        .iter()
        .position(|b| b.hash == hash_block_from)
        .ok_or_else(|| KernelError::MissingBlockIndex(hash_block_from.clone()))?;
    let pindex_from = &chain[pindex_from_id];
    let pindex_from_time = pindex_from.n_time;
    let pindex_from_height = pindex_from.n_height;
    let n_stake_modifier_selection_interval = stake_modifier_selection_interval();
    let mut n_stake_modifier_time = pindex_from_time;
    let mut n_stake_modifier_height = pindex_from_height;
    let mut current = pindex_from_id;
    while n_stake_modifier_time < pindex_from_time + n_stake_modifier_selection_interval {
        match chain[current].pnext {
            Some(next) => current = next,
            None => {
                // Original uses current `pindex` (not last generated-modifier
                // block): `pindex->GetBlockTime() + nStakeMinAge -
                // nStakeModifierSelectionInterval > GetAdjustedTime()`, and
                // logs `pindex->nHeight`.
                let reached = chain[current].n_time + N_STAKE_MIN_AGE_SECONDS
                    - n_stake_modifier_selection_interval
                    > adjusted_time;
                if f_print_proof_of_stake || reached {
                    return Err(KernelError::ReachedBestBlock {
                        pindex_height: chain[current].n_height,
                        from_height: pindex_from_height,
                    });
                }
                return Err(KernelError::UnableToGetKernelStakeModifier);
            }
        }
        let pindex = &chain[current];
        if pindex.generated_stake_modifier {
            n_stake_modifier_height = pindex.n_height;
            n_stake_modifier_time = pindex.n_time;
        }
    }
    Ok(KernelModifier {
        n_stake_modifier: chain[current].n_stake_modifier,
        n_stake_modifier_height,
        n_stake_modifier_time,
    })
}

pub fn check_proof_of_stake_with_prev(
    tx: &Transaction,
    n_bits: u32,
    tx_prev: &Transaction,
    source_block: &Block,
    hash_block_from: Hash32,
    chain: &[KernelBlockIndex],
) -> Result<KernelCheckOutputs, KernelError> {
    check_proof_of_stake_with_prev_options(
        tx,
        n_bits,
        tx_prev,
        source_block,
        hash_block_from,
        chain,
        false,
        0,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn check_proof_of_stake_with_prev_options(
    tx: &Transaction,
    n_bits: u32,
    tx_prev: &Transaction,
    source_block: &Block,
    hash_block_from: Hash32,
    chain: &[KernelBlockIndex],
    f_print_proof_of_stake: bool,
    adjusted_time: i64,
) -> Result<KernelCheckOutputs, KernelError> {
    if !tx.is_coin_stake() {
        return Err(KernelError::NotCoinStake);
    }
    let txin = &tx.vin[0];
    let txin_prevout = txin.prevout.clone();
    if !crate::chain::verify_signature(tx_prev, tx, 0, 0) {
        return Err(KernelError::VerifySignatureFailed);
    }
    check_stake_kernel_hash(
        n_bits,
        source_block,
        txin_prevout.n,
        tx_prev,
        &txin_prevout,
        tx.time,
        None,
        Some((chain, hash_block_from)),
        f_print_proof_of_stake,
        adjusted_time,
    )
}

pub fn get_coin_age_with_sources<F>(
    tx: &Transaction,
    find_transaction: F,
) -> Result<u64, KernelError>
where
    F: Fn(&Hash32) -> CoinAgeLookup,
{
    get_coin_age_with_sources_options(
        tx,
        find_transaction,
        N_STAKE_MIN_AGE_SECONDS,
        N_STAKE_MAX_AGE_SECONDS,
    )
}

/// Original `CBlock::GetCoinAge`: sum per-tx coin age over all block
/// transactions; any tx failure fails the block; minimum 1 coin-day.
pub fn get_block_coin_age_with_sources<F>(
    block: &Block,
    find_transaction: F,
) -> Result<u64, KernelError>
where
    F: Fn(&Hash32) -> CoinAgeLookup,
{
    let mut n_coin_age: u64 = 0;
    for tx in &block.transactions {
        n_coin_age += get_coin_age_with_sources(tx, &find_transaction)?;
    }
    if n_coin_age == 0 {
        n_coin_age = 1; // block coin age minimum 1 coin-day
    }
    Ok(n_coin_age)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoinAgeSource {
    pub tx_prev: Transaction,
    pub block_time: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CoinAgeLookup {
    MissingTransaction,
    MissingSourceBlock,
    Found(CoinAgeSource),
}

pub fn get_coin_age_with_sources_options<F>(
    tx: &Transaction,
    find_transaction: F,
    n_stake_min_age: i64,
    n_stake_max_age: i64,
) -> Result<u64, KernelError>
where
    F: Fn(&Hash32) -> CoinAgeLookup,
{
    if tx.is_coin_base() {
        return Ok(0);
    }
    let mut bn_cent_second = BigInt::zero();
    for txin in &tx.vin {
        let hash_tx_prev = txin.prevout.hash.clone();
        let source = match find_transaction(&hash_tx_prev) {
            CoinAgeLookup::MissingTransaction => continue,
            CoinAgeLookup::MissingSourceBlock => {
                return Err(KernelError::MissingSourceBlock(hash_tx_prev.clone()))
            }
            CoinAgeLookup::Found(source) => source,
        };
        let n_time_block = source.block_time;
        if n_time_block + n_stake_min_age as u32 > tx.time {
            continue;
        }
        let mut tx_prev = source.tx_prev;
        let mut n_time_tx_prev = tx_prev.time;
        if n_time_tx_prev == 0 {
            n_time_tx_prev = n_time_block;
        }
        if tx.time < n_time_tx_prev {
            return Err(KernelError::TimestampViolation);
        }
        let prevout_n = txin.prevout.n as usize;
        if prevout_n >= tx_prev.vout.len() {
            return Err(KernelError::PrevoutOutOfRange);
        }
        let n_value_in = tx_prev.vout[prevout_n].value;
        let n_time_weight =
            (tx.time as i64 - n_time_tx_prev as i64 - n_stake_min_age).clamp(0, n_stake_max_age);
        bn_cent_second +=
            (BigInt::from(n_value_in) * BigInt::from(n_time_weight)) / BigInt::from(CENT);
        let _ = &mut tx_prev;
    }
    let bn_coin_day =
        (bn_cent_second * BigInt::from(CENT)) / BigInt::from(COIN) / BigInt::from(SECONDS_PER_DAY);
    Ok(num_traits::ToPrimitive::to_u64(&bn_coin_day).unwrap_or(u64::MAX))
}
