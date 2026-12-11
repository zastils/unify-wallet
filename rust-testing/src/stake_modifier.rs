//! Pure original Unify `ComputeNextStakeModifier` research port.
//! No consensus integration; outputs are not called verified until compared
//! byte-for-byte/numerically with original Unify on identical synthetic chains.

use crate::hash::double_sha256;
use crate::proof_of_stake::N_MODIFIER_INTERVAL_SECONDS;
use crate::serialize::Hash32;
use std::collections::BTreeSet;

pub const MODIFIER_INTERVAL_RATIO: i64 = 3;
pub const BLOCK_PROOF_OF_STAKE: u32 = 1 << 0;
pub const BLOCK_STAKE_ENTROPY: u32 = 1 << 1;
pub const BLOCK_STAKE_MODIFIER: u32 = 1 << 2;
pub const ROUNDS: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StakeBlockIndex {
    pub hash: Hash32,
    pub prev: Option<usize>,
    pub height: i32,
    pub time: i64,
    /// Original `hashProof`, not block hash.
    pub hash_proof: Hash32,
    pub flags: u32,
    pub stake_modifier: u64,
    pub stake_entropy_bit: u32,
}

impl StakeBlockIndex {
    pub fn is_proof_of_stake(&self) -> bool {
        self.flags & BLOCK_PROOF_OF_STAKE != 0
    }

    pub fn generated_stake_modifier(&self) -> bool {
        self.flags & BLOCK_STAKE_MODIFIER != 0
    }

    pub fn get_stake_entropy_bit(&self) -> u32 {
        self.stake_entropy_bit
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StakeModifierResult {
    pub stake_modifier: u64,
    pub generated_stake_modifier: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StakeModifierError {
    NullInput,
    NoGenerationAtGenesis,
    MissingBlock(Hash32),
    UnableToSelectBlock { round: usize },
    UnableToGetLastModifier,
}

pub fn stake_modifier_selection_interval_section(section: usize) -> i64 {
    assert!(section < ROUNDS);
    N_MODIFIER_INTERVAL_SECONDS * 63
        / (63 + ((63 - section as i64) * (MODIFIER_INTERVAL_RATIO - 1)))
}

pub fn stake_modifier_selection_interval() -> i64 {
    (0..ROUNDS)
        .map(stake_modifier_selection_interval_section)
        .sum()
}

fn get_last_stake_modifier(
    chain: &[StakeBlockIndex],
    mut index: Option<usize>,
) -> Result<(u64, i64), StakeModifierError> {
    if index.is_none() {
        return Err(StakeModifierError::NullInput);
    }
    while let Some(current) = index {
        let block = &chain[current];
        if block.prev.is_none() || block.generated_stake_modifier() {
            break;
        }
        index = block.prev;
    }
    let current = index.ok_or(StakeModifierError::NoGenerationAtGenesis)?;
    let block = &chain[current];
    if !block.generated_stake_modifier() {
        return Err(StakeModifierError::NoGenerationAtGenesis);
    }
    Ok((block.stake_modifier, block.time))
}

/// Original `SelectBlockFromCandidates`, with `mapBlockIndex` passed explicitly.
pub fn select_block_from_candidates(
    chain: &[StakeBlockIndex],
    sorted_by_timestamp: &mut [(i64, Hash32)],
    selected_blocks: &BTreeSet<Hash32>,
    selection_interval_stop: i64,
    stake_modifier_prev: u64,
) -> Option<usize> {
    let mut selected = false;
    let mut hash_best = Hash32::ZERO;
    let mut output = None;

    for (_, block_hash) in sorted_by_timestamp.iter() {
        let block_hash = block_hash.clone();
        let position = chain.iter().position(|b| b.hash == block_hash)?;
        let block = &chain[position];
        if selected && block.time > selection_interval_stop {
            break;
        }
        if selected_blocks.contains(&block_hash) {
            continue;
        }

        let mut selection_input = Vec::with_capacity(32 + 8);
        selection_input.extend_from_slice(&block.hash_proof.0);
        selection_input.extend_from_slice(&stake_modifier_prev.to_le_bytes());
        let mut hash_selection = Hash32(double_sha256(&selection_input));
        if block.is_proof_of_stake() {
            hash_selection = shift_right_32(&hash_selection);
        }

        if selected && hash_less(&hash_selection, &hash_best) {
            hash_best = hash_selection;
            output = Some(position);
        } else if !selected {
            selected = true;
            hash_best = hash_selection;
            output = Some(position);
        }
    }
    output
}

/// Original `ComputeNextStakeModifier` over an in-memory original-style block
/// index. `pindexPrev=None` is original `pindexPrev=NULL`.
pub fn compute_next_stake_modifier(
    chain: &[StakeBlockIndex],
    pindex_prev: Option<usize>,
) -> Result<StakeModifierResult, StakeModifierError> {
    let Some(prev_index) = pindex_prev else {
        return Ok(StakeModifierResult {
            stake_modifier: 0,
            generated_stake_modifier: true,
        });
    };
    compute_next_stake_modifier_from_prev(chain, prev_index)
}

/// Accurate inner implementation. Original calls `GetLastStakeModifier(pindexPrev)`,
/// not `pindexPrev->pprev`.
pub fn compute_next_stake_modifier_from_prev(
    chain: &[StakeBlockIndex],
    prev_index: usize,
) -> Result<StakeModifierResult, StakeModifierError> {
    let pindex_prev = &chain[prev_index];
    let (mut stake_modifier, modifier_time) = get_last_stake_modifier(chain, Some(prev_index))
        .map_err(|_| StakeModifierError::UnableToGetLastModifier)?;

    let interval = N_MODIFIER_INTERVAL_SECONDS;
    if modifier_time / interval >= pindex_prev.time / interval {
        return Ok(StakeModifierResult {
            stake_modifier,
            generated_stake_modifier: false,
        });
    }

    let mut sorted_by_timestamp = Vec::new();
    let selection_interval = stake_modifier_selection_interval();
    let selection_interval_start = (pindex_prev.time / interval) * interval - selection_interval;

    let mut current = Some(prev_index);
    while let Some(index) = current {
        let block = &chain[index];
        if block.time < selection_interval_start {
            break;
        }
        sorted_by_timestamp.push((block.time, block.hash.clone()));
        current = block.prev;
    }
    // Original `reverse` + `sort`; C++ `pair` uses original uint256 numeric
    // ordering, not Rust bytewise lexicographic ordering.
    sorted_by_timestamp.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| hash_cmp(&a.1, &b.1)));

    let mut stake_modifier_new: u64 = 0;
    let mut selection_interval_stop = selection_interval_start;
    let mut selected_blocks = BTreeSet::new();
    let rounds = ROUNDS.min(sorted_by_timestamp.len());
    for round in 0..rounds {
        selection_interval_stop += stake_modifier_selection_interval_section(round);
        let selected = select_block_from_candidates(
            chain,
            &mut sorted_by_timestamp,
            &selected_blocks,
            selection_interval_stop,
            stake_modifier,
        )
        .ok_or(StakeModifierError::UnableToSelectBlock { round })?;

        let entropy_bit = chain[selected].get_stake_entropy_bit();
        stake_modifier_new |= (entropy_bit as u64) << round;
        selected_blocks.insert(chain[selected].hash.clone());
    }

    stake_modifier = stake_modifier_new;
    Ok(StakeModifierResult {
        stake_modifier,
        generated_stake_modifier: true,
    })
}

/// Original `uint256::operator<`, on little-endian 32-bit limbs, most
/// significant limb first. This is not Rust bytewise lexicographic ordering.
pub fn hash_less(a: &Hash32, b: &Hash32) -> bool {
    for i in (0..8).rev() {
        let ai = u32::from_le_bytes(a.0[i * 4..i * 4 + 4].try_into().unwrap());
        let bi = u32::from_le_bytes(b.0[i * 4..i * 4 + 4].try_into().unwrap());
        if ai < bi {
            return true;
        } else if ai > bi {
            return false;
        }
    }
    false
}

pub fn hash_cmp(a: &Hash32, b: &Hash32) -> std::cmp::Ordering {
    if hash_less(a, b) {
        std::cmp::Ordering::Less
    } else if hash_less(b, a) {
        std::cmp::Ordering::Greater
    } else {
        std::cmp::Ordering::Equal
    }
}

/// Original `hashSelection >>= 32` on little-endian `uint256`.
pub fn shift_right_32(value: &Hash32) -> Hash32 {
    let mut out = [0u8; 32];
    out[..28].copy_from_slice(&value.0[4..]);
    Hash32(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hash(n: u8) -> Hash32 {
        Hash32::from_wire_bytes([n; 32])
    }

    fn chain() -> Vec<StakeBlockIndex> {
        let chain = vec![StakeBlockIndex {
            hash: hash(0),
            prev: None,
            height: 0,
            time: 0,
            hash_proof: hash(1),
            flags: BLOCK_STAKE_MODIFIER,
            stake_modifier: 0xe00_670b,
            stake_entropy_bit: 1,
        }];
        chain
    }

    #[test]
    fn selection_interval_matches_original_integer_math() {
        let sections: Vec<i64> = (0..64)
            .map(stake_modifier_selection_interval_section)
            .collect();
        assert_eq!(
            sections[0],
            N_MODIFIER_INTERVAL_SECONDS * 63 / (63 + 63 * 2)
        );
        assert_eq!(sections[63], N_MODIFIER_INTERVAL_SECONDS);
        assert!(stake_modifier_selection_interval() > N_MODIFIER_INTERVAL_SECONDS);
    }

    #[test]
    fn genesis_null_and_interval_short_circuit() {
        let chain = chain();
        assert_eq!(
            compute_next_stake_modifier(&chain, None).unwrap(),
            StakeModifierResult {
                stake_modifier: 0,
                generated_stake_modifier: true
            }
        );
        assert_eq!(
            compute_next_stake_modifier(&chain, Some(0)).unwrap(),
            StakeModifierResult {
                stake_modifier: 0xe00_670b,
                generated_stake_modifier: false
            }
        );
    }

    #[test]
    fn shift_right_32_matches_little_endian_uint256() {
        let mut bytes = [0u8; 32];
        bytes[0..4].copy_from_slice(&1u32.to_le_bytes());
        bytes[4..8].copy_from_slice(&2u32.to_le_bytes());
        bytes[8..12].copy_from_slice(&3u32.to_le_bytes());
        let shifted = shift_right_32(&Hash32(bytes));
        assert_eq!(u32::from_le_bytes(shifted.0[0..4].try_into().unwrap()), 2);
        assert_eq!(u32::from_le_bytes(shifted.0[4..8].try_into().unwrap()), 3);
        assert_eq!(&shifted.0[28..32], &[0; 4]);
    }

    #[test]
    fn hash_order_uses_uint256_limbs_not_bytewise_lexicographic() {
        let mut a = [0u8; 32];
        let mut b = [0u8; 32];
        // Original uint256 checks raw bytes 31..0; bytewise ordering checks
        // raw byte zero first. Construct inputs that distinguish the two.
        a[0] = 2;
        a[31] = 1;
        b[0] = 1;
        b[31] = 2;
        assert!(hash_less(&Hash32(a), &Hash32(b))); // a high limb < b high limb
        assert!(b.as_slice() < a.as_slice()); // bytewise raw ordering would choose b
    }
}

/// Original `GetStakeModifierChecksum`, excluding persistence/height lookup.
/// `prev_checksum=None` is original `pindex->pprev==NULL`.
pub fn get_stake_modifier_checksum(
    prev_checksum: Option<u32>,
    flags: u32,
    is_proof_of_stake: bool,
    hash_proof: &Hash32,
    stake_modifier: u64,
) -> u32 {
    let mut ss = crate::serialize::Writer::new();
    if let Some(prev_checksum) = prev_checksum {
        ss.u32(prev_checksum);
    }
    ss.u32(flags);
    if is_proof_of_stake {
        ss.hash32(hash_proof);
    } else {
        ss.hash32(&Hash32::ZERO);
    }
    ss.u64(stake_modifier);
    let hash_checksum = double_sha256(&ss.bytes); // renamed local; output raw uint256
    u32::from_le_bytes(hash_checksum[28..32].try_into().unwrap())
}

#[cfg(test)]
mod checksum_tests {
    use super::*;

    #[test]
    fn original_generated_checksum_vector() {
        let h = Hash32::from_wire_bytes([7; 32]);
        let checksum =
            get_stake_modifier_checksum(Some(0x11223344), 4 | 1, true, &h, 0xaabbccdd_11223344);
        assert_eq!(checksum, 4_219_539_337);

        let other = Hash32::from_wire_bytes([9; 32]);
        let checksum_pow = get_stake_modifier_checksum(Some(1), 4, false, &other, 2);
        assert_eq!(checksum_pow, 3_799_594_238);
        let checksum_pow_other_proof =
            get_stake_modifier_checksum(Some(1), 4, false, &Hash32::ZERO, 2);
        assert_eq!(checksum_pow, checksum_pow_other_proof);
    }
}
