# UNIFY New-Genesis Chain Params (reset3)

- Genesis hash: `4f7b4eb43f34adb0a8d88b364ae1ba547f5daafc7127d42a9e916a964b040460`
- Genesis merkle root: `7d6506c1c6a47c7bb44b4b0c8a3532a39ad8273e0f1efc36b5652942cb97ca91`
- Genesis tx hash: `7d6506c1c6a47c7bb44b4b0c8a3532a39ad8273e0f1efc36b5652942cb97ca91`
- Genesis time: `1798220000`
- Genesis bits: `0x1e0ffff0`
- Genesis nonce: `558927`
- Message: `UNIFY 2026-12-25 new-genesis premine-reset v3`
- Premine: `2,100,000 UNIFY` (10%) to `VK9whJoXCo5xpr9Ybt8SNbuLjqyY7Dprvm`
- Premine hash160: `5d2f858e1d3ae209979be9ee11d88de09e6adb24`
- Premine private key saved locally: `~/.unify-rust/premine-newgen-key.json` (and `unify-wallet/rust-testing/premine-newgen-key.json`) — KEEP PRIVATE
- `LAST_POW_BLOCK = 10` (PoW ends at block 10; PoS from block 11)
- `COINBASE_MATURITY = 0` before switch (`COINBASE_MATURITY_NEW = 20` at/after `LAST_POW_BLOCK`)

## Operational notes
- Consolidation txs must use `nTime >=` max input coin time (fixes `CheckInputs` timestamp rejection in block assembly).
- Miner must NOT downgrade v3 tx version in PoW blocks (breaks signatures).
- Do not delete wallet.dat files; backup before any destructive action.
