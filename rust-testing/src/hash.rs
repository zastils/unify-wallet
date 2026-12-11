//! Original Unify SHA256d hashing.

use sha2::{Digest, Sha256};

pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    let digest = Sha256::digest(bytes);
    digest.into()
}

pub fn double_sha256(bytes: &[u8]) -> [u8; 32] {
    let first = Sha256::digest(bytes);
    let second = Sha256::digest(first);
    second.into()
}

/// Original `Hash(begin1,end1,begin2,end2)` used for Merkle pairs.
pub fn double_sha256_concat(left: &[u8], right: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(left);
    hasher.update(right);
    let first: [u8; 32] = hasher.finalize().into();
    let second = Sha256::digest(first);
    second.into()
}
