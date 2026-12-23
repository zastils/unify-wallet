//! UNIFY own-genesis chain (WIP). Replaces original Unify genesis for this fork.

pub const GENESIS_TIME: u32 = 1_776_528_000;
pub const GENESIS_BITS: u32 = 0x1e0ffff0;
pub const GENESIS_NONCE: u32 = 509_278;
pub const GENESIS_HASH_HEX: &str = "f6998a4afd790e2758a26a12bdbd89dbdb5d904c7941549c1e67ad9bc3c98ee7";
pub const GENESIS_MERKLE_HEX: &str = "13726bd5a6c1d4a4d5c15bb75300954a00f6273c21c02ad77c136e06c388c2f7";
pub const GENESIS_MESSAGE: &str = "UNIFY 2026-12-23 own genesis";

pub const PREMINE_OWNER_ADDRESS: &str = "UWyMZ5ZFSoDWrBn6RpkwCZbGhdChZKt12H";
pub const PREMINE_OWNER_AMOUNT: u64 = 420_000 * 100_000_000; // 2%
pub const PREMINE_REWARDS_ADDRESS: &str = "UNnstHZKApYC1zSsXxKN4vqVaeegoKntaJ";
pub const PREMINE_REWARDS_AMOUNT: u64 = 1_680_000 * 100_000_000; // 8%
pub const PREMINE_TOTAL: u64 = PREMINE_OWNER_AMOUNT + PREMINE_REWARDS_AMOUNT;

pub fn premine_for_address(address: &str) -> u64 {
    let mut total = 0u64;
    if address == PREMINE_OWNER_ADDRESS { total += PREMINE_OWNER_AMOUNT; }
    if address == PREMINE_REWARDS_ADDRESS { total += PREMINE_REWARDS_AMOUNT; }
    total
}
