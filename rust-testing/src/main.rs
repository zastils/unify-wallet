//! CLI loader for the Unify Rust *testing* port.
//!
//! This is **not** the Unify wallet/app. The runnable wallet is the original
//! C++ Qt build in `../unify-app/output/unify-qt`. This binary only loads
//! the testing library, prints the original constants it mirrors, and
//! points at the differential test suite. It performs no networking,
//! wallet, or consensus-replay functions.

use unify_rust_testing::base58::{encode_address, AddressKind};
use unify_rust_testing::checkpoint::{genesis_hash, HARD_CHECKPOINTS};
use unify_rust_testing::difficulty::proof_of_work_limit_compact;
use unify_rust_testing::serialize::{
    CLIENT_VERSION, POW_CLIENT_VERSION, POW_PROTOCOL_VERSION, PROTOCOL_VERSION,
};

fn main() {
    println!("Unify Rust testing port (incomplete)");
    println!("Not a wallet. Not consensus-compatible. Original Unify remains unmodified.");
    println!();
    println!("CLIENT_VERSION (packed)   = {CLIENT_VERSION}");
    println!("PROTOCOL_VERSION          = {PROTOCOL_VERSION}");
    println!("POW_PROTOCOL_VERSION      = {POW_PROTOCOL_VERSION}");
    println!("POW_CLIENT_VERSION        = {POW_CLIENT_VERSION}");
    println!(
        "nProofOfWorkLimit (compact) = {:#010x}",
        proof_of_work_limit_compact()
    );
    println!("Genesis hash              = {}", genesis_hash());
    println!(
        "Zero-hash160 address      = {}",
        encode_address(AddressKind::PubKey, &[0u8; 20], false)
    );
    println!("Hardened checkpoints:");
    for (height, hash) in HARD_CHECKPOINTS {
        println!("  height {height:<6} {hash}");
    }
    println!();
    println!("Run `cargo test --all-targets` in unify-rust-testing for the 238-check suite.");
    println!("For the runnable wallet app, use ../unify-app/run-unify-qt.sh");
}
