//! UNIFY own-genesis (WIP) parameters.
//!
//! Fresh chain, same UNIFY name/branding. Genesis pays a 10% premine
//! (single destination wallet requested by user).

pub const PREMINE_TOTAL: u64 = 2_100_000 * 100_000_000; // 2,100,000 UNIFY
pub const PREMINE_ADDRESS: &str = "VWMrQP4CCjkwg2QQE2hXv4zHvTcYkanp6Z";
pub const PREMINE_HASH160_HEX: &str = "d8197abdc040e5905649506cb6b08ae57bae94a0";

// Backward-compat names used by GUI
pub const PREMINE_OWNER_AMOUNT: u64 = PREMINE_TOTAL;
pub const PREMINE_REWARDS_AMOUNT: u64 = 0;
pub const PREMINE_OWNER_ADDRESS: &str = PREMINE_ADDRESS;
pub const PREMINE_REWARDS_ADDRESS: &str = PREMINE_ADDRESS;

pub fn premine_for_address(address: &str) -> u64 {
    if address.trim() == PREMINE_ADDRESS { PREMINE_TOTAL } else { 0 }
}
