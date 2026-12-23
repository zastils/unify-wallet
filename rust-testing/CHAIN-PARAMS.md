# UNIFY (new-genesis) chain parameters

Status: **live / WIP bootstrap network** (new genesis, separate from old UNIFY chain).

## Network

- P2P port (mainnet): `28444`
- RPC port (default): `28445`
- Testnet P2P port: `38444`
- Message magic (mainnet): `d2 55 1a 01`
- Message magic (testnet): `c1 33 09 77`
- Static seed node: `62.83.182.165:28444` (VPS)

## Genesis (new chain)

- Genesis hash: `04adc366dd4aecc2fff86b76745837785b7327f4f3b8f07159992558e7001d22`
- Merkle root: `8967084d22ebe3a43c992deb79f48ec94c8c6786bb9fbd803789fcd1ae4fbd42`
- Time: `1776528000`
- Nonce: `1334023`
- Bits: `0x1e0ffff0` (PoW scrypt)

## Premine (10% / 2,100,000 UNIFY)

- Total supply premine: `2,100,000 UNIFY` (10%)
- Owner (2%, 420,000): `UVo26c3spyUH4gzhKkBzKNFPLRFJrHUMr8`
- Rewards/giveaway (8%, 1,680,000): `UfFCAPLoU6ibqHaN7MCsyBDtJFc72AWpTv`
- Premine keys are local-only (`~/.unify-genesis/owner.pem`, `~/.unify-genesis/rewards.pem`).

## Consensus / bootstrap

- PoW: scrypt (bootstrap)
- `LAST_POW_BLOCK = 10` (PoW blocks 1-10, PoS from block 11+)
- `COINBASE_MATURITY = 0` (current bootstrap setting; allows premine/genesis spendability)
- Stake min age: `8 hours` (kernel bootstrap relaxes for early chain window)
- Stake max age: `30 days`
- Stake modifier bootstrap fallback: deterministic fallback for early chain window (`<= LAST_POW_BLOCK + 500`) when no stake modifier exists.

## Running node (current VPS)

- Host: `62.83.182.165`
- Service: `unify-newgen.service`
- Binary: `/root/unify-node-newgen/unifyd-newgen`
- Datadir: `/root/unify-node-newgen/data`
- Conf: `/root/unify-node-newgen/unify.conf`
- RPC: `127.0.0.1:28445` (localhost only)

## Notes

- This is a **new-genesis chain**; old UNIFY balances do not transfer automatically. See `CLAIM-OLD-UNIFY.md`.
- C++ node fork is the current network node; Rust GUI (`rust-testing`) is the desktop wallet UI (WIP).
