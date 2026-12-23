//! UNIFY own-genesis chain (WIP). Replaces original Unify genesis for this fork.

pub const GENESIS_TIME: u32 = 1_776_528_000;
pub const GENESIS_BITS: u32 = 0x1e0ffff0;
pub const GENESIS_NONCE: u32 = 1_334_023;
pub const GENESIS_HASH_HEX: &str = "04adc366dd4aecc2fff86b76745837785b7327f4f3b8f07159992558e7001d22";
pub const GENESIS_MERKLE_HEX: &str = "8967084d22ebe3a43c992deb79f48ec94c8c6786bb9fbd803789fcd1ae4fbd42";
pub const GENESIS_MESSAGE: &str = "UNIFY 2026-12-23 own genesis";

pub const PREMINE_OWNER_ADDRESS: &str = "UVo26c3spyUH4gzhKkBzKNFPLRFJrHUMr8";
pub const PREMINE_OWNER_AMOUNT: u64 = 420_000 * 100_000_000; // 2%
pub const PREMINE_REWARDS_ADDRESS: &str = "UfFCAPLoU6ibqHaN7MCsyBDtJFc72AWpTv";
pub const PREMINE_REWARDS_AMOUNT: u64 = 1_680_000 * 100_000_000; // 8%
pub const PREMINE_TOTAL: u64 = PREMINE_OWNER_AMOUNT + PREMINE_REWARDS_AMOUNT;

pub fn premine_for_address(address: &str) -> u64 {
    let mut total = 0u64;
    if address.trim() == PREMINE_OWNER_ADDRESS { total += PREMINE_OWNER_AMOUNT; }
    if address.trim() == PREMINE_REWARDS_ADDRESS { total += PREMINE_REWARDS_AMOUNT; }
    total
}
