# Claim New UNIFY (Own-Genesis) Coins from Old UNIFY

This is for the **new UNIFY own-genesis chain** (separate chain). Old UNIFY balances do **not** transfer automatically.

## Who can claim

Early/old UNIFY holders (eligibility/snapshot rule to be announced).

## How to prove ownership (safe)

Sign a message with your **old UNIFY wallet** (the address that held UNIFY on the old chain).

Message format:

```text
UNIFY-NEW-CLAIM <new_unify_receive_address> <yyyy-mm-dd>
```

Example:

```text
UNIFY-NEW-CLAIM UVo26c3spyUH4gzhKkBzKNFPLRFJrHUMr8 2026-12-23
```

### How to sign

**Old UNIFY Qt wallet (GUI):** use the Sign Message feature (if available) with the old UNIFY address.

**Old UNIFY daemon/RPC:**

```bash
unifyd signmessage "<old_unify_address>" "UNIFY-NEW-CLAIM <new_unify_receive_address> <yyyy-mm-dd>"
```

Send the following (public info only):
- old UNIFY address
- new UNIFY receive address
- exact message
- signature

## Never share

- private keys
- wallet.dat
- seed phrase / recovery phrase

## Distribution

Approved claims will be paid from the new chain rewards/giveaway allocation (8% premine) after verification.
