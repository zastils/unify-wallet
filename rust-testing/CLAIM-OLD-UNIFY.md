# Claim New UNIFY (Own-Genesis) Coins from Old UNIFY

This is for the **new UNIFY own-genesis chain** (separate chain). Old UNIFY balances do **not** transfer automatically.

## Who can claim

Early/old UNIFY holders (eligibility/snapshot rule to be announced).

## How to prove ownership (safe)

Sign a message with your **old UNIFY wallet** (the address that held UNIFY on the old chain).

Message format (exact):

```text
UNIFY-NEW-CLAIM <new_unify_receive_address> <yyyy-mm-dd>
```

Example:

```text
UNIFY-NEW-CLAIM UVo26c3spyUH4gzhKkBzKNFPLRFJrHUMr8 2026-12-23
```

### How to sign

**Old UNIFY Qt wallet (GUI):** File/Tools -> Sign Message (or Sign Message dialog), select the old address, paste the exact message, sign.

**Old UNIFY daemon/RPC:**

```bash
unifyd signmessage "<old_unify_address>" "UNIFY-NEW-CLAIM <new_unify_receive_address> <yyyy-mm-dd>"
```

### What to submit (public info only)

- Old UNIFY address
- New UNIFY receive address
- Exact message
- Signature
- (Optional) txid/proof of old balance for snapshot

### Never share

- private keys
- wallet.dat
- seed phrase / recovery phrase

## Operator verification

Use the old-chain node to verify:

```bash
RPC_USER=... RPC_PASS=... RPC_PORT=18649 \
  rust-testing/tools/verify_claim.sh "<old_unify_address>" "<signature>" "<new_unify_address>" "<yyyy-mm-dd>"
```

Or directly:

```bash
unifyd verifymessage "<old_unify_address>" "<signature>" "UNIFY-NEW-CLAIM <new_unify_address> <yyyy-mm-dd>"
```

## Payout

After verification/approval, payout is sent from the new-chain rewards/giveaway allocation (8% premine) to the provided new UNIFY address.

Example (new chain node):

```bash
unifyd -rpcport=28445 sendtoaddress "<new_unify_receive_address>" <amount>
```
