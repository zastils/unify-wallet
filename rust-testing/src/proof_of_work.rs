//! Original Unify scrypt PoW + compact target checks.

use num_bigint::{BigInt, Sign};
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::block::BlockHeader;
use crate::serialize::Hash32;

pub fn sha256d_for_scrypt_test(_bytes: &[u8]) -> [u8; 32] {
    crate::hash::double_sha256(_bytes)
}

/// Original `scrypt_1024_1_1_256`: scrypt N=1024 r=1 p=1, input itself as salt,
/// 32-byte output, input header prefix. No Unify consensus changes.
pub fn scrypt_1024_1_1_256(input: &[u8]) -> [u8; 32] {
    let mut output = [0u8; 32];
    let params = scrypt::Params::new(10, 1, 1, 32).expect("valid original scrypt params");
    scrypt::scrypt(input, input, &params, &mut output).expect("scrypt output length valid");
    output
}

pub fn get_pow_hash(header: &BlockHeader) -> Hash32 {
    Hash32(scrypt_1024_1_1_256(&header.serialize_header()))
}

/// Original `CBigNum::SetCompact`. Negative results rejected by PoW checks.
pub fn set_compact(n_compact: u32) -> BigInt {
    let n_size = (n_compact >> 24) as usize;
    let n_word = n_compact & 0x007f_ffff;
    let mut value = if n_size <= 3 {
        BigInt::from(n_word >> (8 * (3 - n_size)))
    } else {
        BigInt::from(n_word) << (8 * (n_size - 3))
    };
    if n_compact & 0x0080_0000 != 0 {
        value = -value;
    }
    value
}

pub fn get_compact(value: &BigInt) -> u32 {
    let negative = value.sign() == Sign::Minus;
    let abs = value.abs();
    if abs.is_zero() {
        return 0;
    }
    let (_, magnitude_be) = abs.to_bytes_be();
    let mut n_size = magnitude_be.len();
    let mut n_compact = if n_size == 0 {
        0u32
    } else if n_size <= 3 {
        abs.to_u32().unwrap_or(0) << (8 * (3 - n_size))
    } else {
        let shifted = abs.clone() >> (8 * (n_size - 3));
        shifted.to_u32().unwrap_or(0)
    };
    // Original `CBigNum::GetCompact`: if bit 23 would be occupied by the
    // sign, shift mantissa down and increase exponent.
    if n_compact & 0x0080_0000 != 0 {
        n_compact >>= 8;
        n_size += 1;
    }
    n_compact |= (n_size as u32) << 24;
    n_compact |= if negative { 0x0080_0000 } else { 0 };
    n_compact
}

pub fn hash_to_bigint(hash: &Hash32) -> BigInt {
    BigInt::from_bytes_le(Sign::Plus, &hash.0)
}
pub fn bigint_to_hash(value: &BigInt) -> Hash32 {
    let mut out = [0u8; 32];
    let (_, bytes) = value.abs().to_bytes_le();
    let len = bytes.len().min(32);
    out[..len].copy_from_slice(&bytes[..len]);
    Hash32(out)
}

pub fn proof_of_work_limit_value() -> BigInt {
    let all = (BigInt::one() << 256) - BigInt::one();
    all >> 20
}

pub fn check_proof_of_work(hash: &Hash32, n_bits: u32) -> bool {
    check_proof_of_work_with_limit(hash, n_bits, &proof_of_work_limit_value())
}
pub fn check_proof_of_work_with_limit(hash: &Hash32, n_bits: u32, limit: &BigInt) -> bool {
    let target = set_compact(n_bits);
    if target <= BigInt::zero() || target > *limit {
        return false;
    }
    hash_to_bigint(hash) <= target
}
