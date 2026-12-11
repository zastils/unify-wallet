# Unify Rust testing port (incomplete)

**This is not a complete port of Unify, not original-chain compatible, not a
replacement UNIFY chain, and not a wallet recovery tool. Original Unify remains
unmodified. No replacement genesis, consensus rules, checkpoints, keys, wallet
material, proof-of-stake, or token supply are changed.**

## Goal

Build differential tests against original Unify `1.3.0.5`, first proving
byte-for-byte compatibility for a small, well-defined component at a time.
Everything outside those proven components must remain unimplemented rather
than being called compatible.

## Current implemented/tested scope

- Original legacy little-endian scalar serialization.
- Original compact-size encoding/decoding, including original `MAX_SIZE`.
- Original raw `uint256` wire order vs display-order hexadecimal.
- Original `COutPoint`, `CTxIn`, `CTxOut`, `CTransaction` layout.
- Original transaction `nVersion`, `vin`, `vout`, `nLockTime`, conditional
  `nTime`, `nVersion > POW_TX_VERSION`, stream type, stream version, and
  original `SER_NETWORK`, `SER_DISK`, `SER_GETHASH` conditions.
- Original `POW_TX_VERSION=3`, `POW_PROTOCOL_VERSION=80002`,
  `PROTOCOL_VERSION=80100`, `POW_CLIENT_VERSION=1,010,000`, current original
  `CLIENT_VERSION=1,030,005`, `SER_*`, disk/network/hash distinctions.
- Original `CTransaction::GetHash()` = SHA256d over original serialized
  transaction in `SER_GETHASH` mode, not SHA256 and not JSON hashing.
- Original context-free `CTransaction::CheckTransaction` checks, except an
  explicit arithmetic-overflow error replaces legacy C++ overflow behavior.
- **Original `CScript` / `EvalScript` / `VerifyScript`, `SignatureHash`, and
  `CheckSig`, `CheckMultiSig`, `CHECKMULTISIG`, `CHECKSIG`, `CHECKSIGVERIFY`,
  `CHECKMULTISIGVERIFY`, P2SH, P2PK/P2PKH-compatible execution, `CODESEPARATOR`,
  `FindAndDelete`, `CastToBool`, legacy `CBigNum` script-number encoding,
  original opcodes including disabled-opcode rejection, push encodings,
  `OP_PUSHDATA1/2/4`, `OP_IF`/`OP_ELSE`/`OP_ENDIF`, `OP_NOTIF`, stack operations,
  numeric operations, `SIZE`, `EQUAL`, `EQUALVERIFY`, `VERIFY`, `RETURN`,
  `RIPEMD160`, `SHA1`, `SHA256`, `HASH160`, `HASH256`, NOPs, `SIGHASH_ALL`,
  `SIGHASH_NONE`, `SIGHASH_SINGLE`, `SIGHASH_ANYONECANPAY`, canonical
  `IsCanonicalSignature`, `IsCanonicalPubKey`, `SCRIPT_VERIFY_P2SH`,
  `SCRIPT_VERIFY_STRICTENC`, original `MAX_SCRIPT_ELEMENT_SIZE`, `MAX_SCRIPT_SIZE`,
  operation/stack limits, `OP_1NEGATE`, `OP_0`, `OP_1..OP_16`, `OP_1ADD`,
  `OP_1SUB`, `OP_ADD`, `OP_SUB`, `OP_MIN`, `OP_MAX`, `OP_WITHIN`, and other
  non-disabled numeric opcodes.**
- **Original secp256k1 ECDSA verification**, including legacy acceptance of
  high-S signatures, non-strict DER accepted by original OpenSSL verification,
  original hash-type byte handling, `FindAndDelete`, and optional strict
  canonical checks. Transaction **signing** is not implemented.
- Original `sig_canonical`, `sig_noncanonical`, `script_valid`, `script_invalid`
  vectors all match. Original `tx_valid`, `tx_invalid`, and `script_valid`,
  `script_invalid` replay results:
  - `script_valid`: **335 / 335**
  - `script_invalid`: **263 / 263**
  - `tx_valid`: **13 / 15 executable transactions**; two original inherited
    Bitcoin `MAX_MONEY` vectors create **21,000,000 COIN**, above original
    Unify `MAX_MONEY = 18,181,818 COIN`, and original Unify rejects them;
    **31 comment entries**; no original Unify consensus value is changed.
  - `tx_invalid`: **14 / 14 executable invalid transactions**; **24 comment
    entries**.
  - `sig_canonical`: **5 / 5 checked**; `sig_noncanonical`: **15 / 15 checked
    hexadecimal**; original comments/non-hex entries are skipped like original.
- Context-free `CTransaction::CheckTransaction`, original `VerifyScript`, and
  script testing are proven.
- **Original `CBlock::AcceptBlock` pre-disk checks.** `chain::accept_block`.
  First original `CBlock::CheckBlock`. If `hash != hashGenesisBlock`:
  `mapBlockIndex`, `hashPrevBlock`, `pindexPrev`, `nHeight`, `nBits`,
  `GetNextWorkRequired`, `nTargetSpacing`, `nInterval`, `nTime`, `GetBlockTime`,
  `pindexPrev->GetMedianTimePast`, `IsFinal`, `CheckHardened`, `CheckProofOfStake`,
  `hashProof`, `CheckSync`, `CheckpointMode`, `CP_STRICT`, `CP_ADVISORY`,
  `CP_PERMISSIVE`, `strMiscWarning`, `GetLastCheckpoint`, `nVersion`, `fTestNet`,
  `CScript`, `nHeight`, `nLockTime`, `nSequence`, `pindexBest->nHeight`. Original
  reject proof-of-work at `nHeight > LAST_POW_BLOCK`; incorrect proof-of-work /
  proof-of-stake `nBits`; early `nTime`; non-final transactions; hardened
  checkpoint; `CheckProofOfStake`; synchronized checkpoint; forked chain older
  than last checkpoint; `nVersion=1` + `nVersion=2`; `nHeight >= 710000`
  mainnet / `nHeight >= 400000` testnet; `CScript() << nHeight`. PoW `hashProof =
  GetPoWHash`; PoS `hashProof` from injected original `CheckProofOfStake`.
  **Not implemented:** original `FindBlockPos`, `CBlock::WriteToDisk`,
  `CDiskBlockPos`, `nBlockSize`, `nBlockSize+8`, `nFile`, `nPos`, `nDataPos`,
  `nUndoPos`, `hashProof` persistence, `Checkpoints::AcceptPendingSyncCheckpoint`,
  relay `CInv`, `MSG_BLOCK`, `pindexBest`, `hashBestChain`, `pindexGenesisBlock`,
  `dbp`, disk-space reservation, `FileCommit`, `CValidationState`, `state.DoS`,
  `state.Invalid`, `state.Abort`, `CLevelDBBatch`, `CCheckpoint`, `CBlockIndex`;
  original `CBlock::AcceptBlock` disk + relay call sites. Original synthetic tests.
- **Original `CBlock::AddToBlockIndex`, testing in-memory checkpoint.**
  `sqlite_disk_index::add_to_block_index`. Original `CBlockIndex(CBlock&)`;
  `hash`; `hashPrevBlock`, `pindexPrev`, `pprev`, `pnext=NULL`; `nHeight`;
  `nTx`; `nChainWork`, `GetBlockWork`, `nBits`, original numeric `uint256`;
  `nChainTx`; `nMint`, `nMoneySupply`; `nFlags`, `SetProofOfStake`,
  `SetStakeEntropyBit`, `GetStakeEntropyBit`; `nStakeModifier`, `nStakeModifierChecksum`,
  `hashProof`, `prevoutStake`, `nStakeTime`, `nVersion`, `nTime`, `nNonce`,
  `hashMerkleRoot`, `nFile`, `nDataPos`, `nUndoPos=0`. Original
  `nStatus=BLOCK_VALID_TRANSACTIONS|BLOCK_HAVE_DATA`; `setBlockIndexValid`;
  `setStakeSeen`; `IsProofOfStake`. Original `ComputeNextStakeModifier`,
  `GetStakeModifierChecksum`, `CheckStakeModifierCheckpoints`,
  `nStakeModifier`, `fGeneratedStakeModifier`. Original `CDiskBlockPos`, `nPos`,
  `nFile`. Original `nPos` maps `nDataPos`. `hashProof`. Duplicate rejection.
  `setBlockIndexValid`. Original `nTx=vtx.size`. Original `nChainWork` +
  `nChainTx`. `nHeight`. `nVersion`. Original synthetic tests. **Not
  implemented:** original `CBlockTreeDB::WriteBlockIndex`, `ConnectBestBlock`,
  `Flush`, `UpdatedTransaction`, `hashPrevBestCoinBase`, relay, `CValidationState`,
  `state.DoS`, `state.Invalid`, `state.Abort`, disk, original `FindBlockPos`,
  `CBlock::WriteToDisk`, original chain replay. Original `AcceptBlock` testing
  `accept_block` does not yet call `add_to_block_index` + disk; call sites
  separate.
- **`CCoinsViewDB`, testing SQLite persistence.** `sqlite_coins_view::SqliteCoinsView`.
  Original key `'c' + txid`, value `CCoins`; testing key `txid`, value =
  original `CCoins` serialization;
  original key `'B'`, raw `uint256`. `GetCoins`, `SetCoins`, `HaveCoins`
  (key existence, not output `IsAvailable`); `Coins::fCoinBase`, `fCoinStake`,
  `nTime`, `vout`, `nHeight`, `nVersion`; `CTxOut`, spent `IsNull`, `Cleanup`,
  `IsPruned`. `GetBestBlock`, `SetBestBlock`, `pindex->GetBlockHash`.
  `GetBestBlock` absent returns `NULL`. `BatchWrite`, `CLevelDBBatch`,
  `BatchWriteCoins`, `BatchWriteHashBestChain`;
  `sqlite_coins_view::CoinsViewCache` (fetch-into-cache, tip caching,
  `Flush` clears only on success) + `CoinsViewMemPool` (base first, pool
  txs at `MEMPOOL_HEIGHT`); original `CCoins`
  serialization (`Coins::calc_mask_size`, `serialize_original` VARINTs +
  spentness mask + `CTxOutCompressor` outputs, `deserialize_original` with
  `Cleanup`, pruned-assert → `None`) + `get_stats` (`CCoinsStats` over
  wire-order entries, original serialized sizes); `Coins::IsPruned` erases
  `'c' + txid`, otherwise writes; `pindex` null leaves `'B'`; atomic transaction;
  injected failure rollback. `BatchWriteCoins`, `BatchWriteHashBestChain`.
  **Not claimed:** original `CCoins` LevelDB serialization + `CalcMaskSize`,
  original `CTxOutCompressor`, `CScriptCompressor`, original LevelDB `chainstate`,
  `mapBlockIndex` lookup, `pindexBest`, `nBestHeight`, `nBestChainWork`,
  `hashBestChain`, `CBlockTreeDB`, `CBlockUndo`, `CBlock`, checkpoint,
  `CValidationState`, reorg, wallet. Original `SetBestBlock`, `GetBestBlock`.
- **Original `SetBestChain`, executed testing reorg.** `chain::set_best_chain_with_outcome`
  + `chain::connect_best_block_with_outcome` + `chain::reorganize_atomic_from_tip_with_outcome`.
  Executes real `DisconnectBlock` (supplied `CBlockUndo`) + `ConnectBlock` per
  `SetBestChainPlan`; returns reorganized `CoinsView`, disconnected hashes,
  `pfork`, and per-connected-block outcomes (`CBlockUndo`,
  `undo_checksum_hash` = `pprev->GetBlockHash()`, `nMint`, `nMoneySupply`,
  `nFees`, `nStakeReward`, `nValueIn`, `nValueOut`). Failure returns `Err` with
  caller view unchanged (atomic). `sqlite_reorg::SqliteReorgStore::persist_set_best_chain_atomic`
  persists view + raw blocks + checksummed undos + checkpoint + stake-modifier
  in one SQLite transaction (injected-failure rollback tested);
  `read_block` / `read_undo` (checksum-verified) feed a reverse reorg.
  `to_chain_undo`. `sqlite_disk_index::BlockLocator` (`Set` stepping with
  `nStep` doubling after 10 entries + genesis append, `GetDistanceBack`,
  `GetBlockIndex`, `GetHeight`) and `set_best_chain_tail` (wallet locator gate
  `nHeight % 20160 == 0 || (!fIsInitialDownload && nHeight % 144 == 0)`,
  `nTimeBestReceived = GetTime()`, `nTransactionsUpdated++`, last-100
  `nVersion > CURRENT_VERSION` upgrade warning, `fVerificationProgress`,
  `-blocknotify` `%s` substitution (not executed), coins-view
  `flush`/`sync` no-op parity points). `sqlite_disk_index::check_disk_space_with_free`
  (`nMinDiskSpace=52428800`, abort message), `get_warnings` priority ladder
  (pre-release / misc 1000 / invalid-longer 2000 / invalid-checkpoint 3000 /
  alerts strict-greater statusbar-only). `AlertCore` predicates
  (`IsInEffect`, `Cancels`, `AppliesTo`, `AppliesToMe`, `FormatVersion`,
  `FormatSubVersion`); `TestingAlertStore::process_alert` (signature gate
  injected, expiry, reserved `INT_MAX` shape, cancel/expire sweep,
  already-cancelled, insert by SHA256d `vchMsg`);
  `AlertCore::serialize_unsigned`/`deserialize_unsigned` (original field
  order), `check_signature` with embedded original public alert keys
  (`pszMainKey`/`pszTestKey`, public material only) and injected-key
  `process_alert_checked`, `TestingAlertStore::relay_to` (original
  insert-before-check `setKnown` semantics, push conditions);
  `sanitize_string` + `alertnotify_command` construction (not executed);
  alert store persistence/network relay not implemented.
  `checkpoint_message::sign_sync_checkpoint` / `send_sync_checkpoint`
  (injected generated key only; process+relay decision, no networking,
  no original private key).
  `checkpoint::guess_verification_progress` (original
  `Checkpoints::GuessVerificationProgress`, factor 8.0, mainnet last-checkpoint
  `nTime=1497449710`, `nTransactions=22050`, 120/day; testnet data),
  `get_total_blocks_estimate`, `get_last_checkpoint`,
  `checkpoint_message::should_ask_for_pending_sync_checkpoint`,
  `disk_io::flush_block_file` (original `FlushBlockFile`: create-if-missing
  `blk`/`rev`, finalize-truncate to `nSize`/`nUndoSize`, `FileCommit`, null-pos skip),
  `reset_sync_checkpoint_plan` (last-hardened `SetBestChain` need / pending +
  `InitialBlockDownloadState` (original `IsInitialBlockDownload` statics:
  early-true without updating statics, 15s window, 8h stale-best rule),
  cleared message / reverse in-main write / genesis fallback),
  `checkpoint_message::wanted_by_orphan`, `wanted_by_pending_sync_checkpoint`.
  Original `vResurrect` (non-coinbase disconnected txs with
  `nHeight > total_blocks_estimate`) and `vDelete` (all connected txs) are
  collected on `ReorgOutcome`. `chain::ValidationState` (original
  `CValidationState` modes, `DoS` accumulation, `Error` precedence, `Abort`
  message recording) + `chain::TestingMempool` (`mapTx`/`mapNextTx`,
  `addUnchecked`, recursive `remove`, `removeConflicts`, checked `accept`
  subset) + `chain::TestingWallet` (`IsFromMe`, `DisableTransaction`,
  erase-from-wallets) + `chain::apply_set_best_chain_mempool_effects`
  (coinstake disable/erase, resurrect accept-or-remove, `vDelete`
  remove+removeConflicts). **Not claimed:** original LevelDB, raw `blk*` /
  `rev*` disk write, `pblocktree->Sync`, full
  `CTxMemPool::accept` (incl. free-tx rate limiter decay/threshold;
  sigop limits are not an original accept gate);
  `CTransaction::AreInputsStandard` + `ScriptSigArgsExpected` implemented
  (prevouts resolved from view only); `CTransaction::IsStandard` + `Solver` +
  `HasCanonicalPushes` implemented (`TxOut::IsDust` always false in Unify),
  real wallet/`AbortNode`, relay, checkpoint scheduling, original replay.
- Contextual checks in `src/chain.rs`: `CCoins`, `CoinsView`, `CheckInputs`,
  `HaveInputs`, `GetValueIn`, `GetValueOut`, `UpdateCoins`, original
  `CoinbaseImmature`, transaction timestamp + value checks, `Coins::Spend`,
  original `COINBASE_MATURITY`, `COINBASE_MATURITY_NEW` reference, `CheckBlock`,
  `ConnectBlock`, `DisconnectBlock`, `CBlockUndo`, `SetBestChain`-style
  atomic reorganization, sigop counting + `MAX_BLOCK_SIGOPS`, `IsFinal`,
  `CheckBlockSignature`, `VerifySignature`, `CheckProofOfStake`-adjacent
  checks, `GetBlockValue`, `GetProofOfStakeReward`, `nMint` / money accounting
  fields, proof-of-work + proof-of-stake `ConnectBlock` branches.
- Original `GetBlockValue` + `GetProofOfStakeReward` formulas and boundaries;
  synthetic PoW `ConnectBlock` + `DisconnectBlock`, failed-connect rollback,
  successful reorg + failed reorg rollback, coinbase/coinstake checks.
- Original **scrypt-1024-1-1 PoW**, `scrypt_1024_1_1_256`, `GetPoWHash`,
  `CBlock::GetPoWHash`, `CheckProofOfWork`, `CBigNum::SetCompact`,
  `CBigNum::GetCompact`, original `nBits`, `nProofOfWorkLimit`; all original
  Unify `scrypt_tests`; original `bignum_SetCompact` tests.
- `GetStakeModifierChecksum`, original generated checksum vector; original
  `CheckStakeKernelHash` + `GetKernelStakeModifier` + `CheckProofOfStake` +
  `CTransaction::GetCoinAge` implemented for testing; **full original
  differential verification remains incomplete**.
- Original `CheckBlockSignature` structure + generated-key verification
  scaffolding in tests; no original checkpoint keys.
- Synchronized checkpoints `CUnsignedSyncCheckpoint`, `CSyncCheckpoint`,
  serialization + SHA256d checkpoint hash, checkpoint `CheckSignature`
  verification with injected generated keys, `CheckSync`, `ValidateSyncCheckpoint`,
  `AcceptPendingSyncCheckpoint`-compatible outcome shape,
  `ProcessSyncCheckpoint`, `AcceptPendingSyncCheckpoint`, `AutoSelectSyncCheckpoint`,
  `IsMatureSyncCheckpoint`, `CheckpointMode`, `CheckpointsMode`, original hard
  checkpoints; generated-key + synthetic chain tests.
- Original `CDiskBlockIndex` serialization: `VARINT` stream `nVersion` +
  `nHeight` + `nStatus` + `nTx`, conditional `nFile`, `nDataPos`, `nUndoPos`,
  raw `nVersion`, `hashPrev`, `hashMerkleRoot`, `nTime`, `nBits`, `nNonce`,
  `nMint`, `nMoneySupply`, `nFlags`, `nStakeModifier`, `hashProof`, conditional
  PoS `COutPoint prevoutStake` + `nStakeTime`; `SER_GETHASH`; PoW + PoS
  original-generated byte vectors; roundtrip; `CDiskBlockIndex::GetBlockHash`.
  Original `nVersion` shadowing: first `VARINT(nVersion)` is **stream version**;
  raw `this->nVersion` follows header `hashPrev`. `nMint`, `nMoneySupply`,
  `nFlags`, `nStakeModifier`, `nStakeTime`, `prevoutStake`, and `nStakeTime`
  details are original serialization, not invented Bitcoin Core fields.
- Original `CDiskBlockPos`, `CDiskTxPos`, `CDiskBlockPos::SetNull` / `IsNull`,
  original `nFile=-1`, `nPos`, `nTxOffset`, `VARINT` output + reading,
  original-generated synthetic vectors, `blk%05u.dat`, `rev%05u.dat`,
  `PCH_MESSAGE_START`. Original `nFile=-1` serialization emits `0x7f 0x00`;
  original reading would read `nFile=127`, not restore null.
- Original raw `CBlock::WriteToDisk` + `ReadFromDisk`, `CBlock::WriteToDisk`
  `nSize`, magic + `nSize` + `CBlock` payload in `blk*.dat`, payload-start
  `nPos`, proof-of-work check for original PoW blocks; original `CBlockUndo`
  `nSize`, `pchMessageStart`, serialized undo + checksum in `rev*.dat`;
  checksum verification, checksum rejection; synthetic disk-file reading +
  writing; `append_block_to_disk`, `append_undo_to_disk`, `file_commit`;
  original `FindBlockPos` + `CBlock::WriteToDisk` + `FileCommit`, original
  `FindUndoPos` + `CBlockUndo::WriteToDisk` + `FileCommit` testing append,
  `nSize`, `nPos`, payload-start return, readback; `FileCommit` uses `fsync` /
  `sync_all`, no `IsInitialBlockDownload` condition; `CBlockUndo::WriteToDisk`,
  `CBlockUndo::ReadFromDisk`, original
  `CBlockUndo::WriteToDisk` `nSize`, `FindUndoPos` `nAddSize=nSize+8`.
- `CBlockFileInfo`, `AddBlock`, `FindBlockPos`, `FindUndoPos` testing cores:
  `nBlocks`, `nSize`, `nUndoSize`, `nHeightFirst`, `nHeightLast`, `nTimeFirst`,
  `nTimeLast`, `nSize += nAddSize`, `FindBlockPos` `nAddSize=nBlockSize+8`,
  `FindBlockPos` `fKnown`, caller-provided known `nFile` + `nPos`, known
  `nSize += nAddSize`, `FindUndoPos` `nAddSize`, `nFile`, `nLastBlockFile`,
  original `MAX_BLOCKFILE_SIZE`, `BLOCKFILE_CHUNK_SIZE`, `UNDOFILE_CHUNK_SIZE`,
  file rollover; original `CBlockFileInfo` `Serialize` + `Unserialize` +
  original-generated output; no original chain migration.
- Original `CBlockUndo`, `CTxInUndo`, `CTxUndo`, `CTxOutCompressor`,
  `CScriptCompressor`, original `VARINT`, `CompressAmount`, `DecompressAmount`,
  `CBlockUndo::WriteToDisk` checksum + `pchMessageStart` disk framing +
  checksum-verified reading; original generated `CBlockUndo` vector matching
  size, serialized bytes, checksum; raw/P2PKH/P2SH/P2PK testing; conversion
  from in-memory undo.
- Original `IsCoinBase`, `IsCoinStake`, `IsEmpty`, `IsNull`, `IsProofOfStake`.
- Original `CBlockHeader` 80-byte layout and `GetHash()` = SHA256d.
- Original `CBlockHeader::GetBlockTime`, `nTime`, `CBlockHeader::IsNull`,
  `nBits==0`.
- Original `CBlockHeader::UpdateTime`. Testing `BlockHeader::update_time_with_adjusted_time`
  + `difficulty::update_time`. `nTime =
  max(pindexPrev->GetMedianTimePast()+1, adjusted_time)`. If `fTestNet`, `nBits`
  is set from original `GetNextWorkRequired(pindexPrev,this)` after `nTime`
  updating; non-testnet leaves `nBits`. `difficulty::update_time` wires original
  `pindexPrev`, `pindexBest->nHeight`, `nTargetSpacing`, `fTestNet`, injected
  original `GetAdjustedTime`, `GetNextWorkRequired`. `difficulty::update_time_original`
  uses `time::get_adjusted_time`. Runtime `nTargetSpacing` + `nInterval` +
  `CheckBlock` remain separate.
- Original `CBlock` transactions + block-signature layout; `vchBlockSig`
  conditions for `nVersion > POW_BLOCK_VERSION` and stream type/version.
- Original `CBlock::GetBlockHeader`, returning a copy of the original header;
  original inherited `CBlock::GetBlockTime`; original inherited `CBlock::IsNull`
  checks only `nBits==0`, not transactions / block signature. Original
  `CBlock::GetProofOfStake`, returning `vtx[1].vin[0].prevout` +
  `vtx[1].nTime` for proof-of-stake, or null `COutPoint` + `0` for proof-of-work.
- Original `CBlock::BuildMerkleTree`, including duplicated last hash for odd
  levels; original `vMerkleTree`, `nSize`, `nSize=(nSize+1)/2`, appended
  levels, `i2=min(i+1,nSize-1)`, `j`; returned root. Original `GetMerkleBranch`,
  `CheckMerkleBranch`, `nIndex`, `nIndex=-1`, `nIndex >>= 1`, sibling side
  order; `CBlock::CheckMerkleBranch`, SHA256d. Tests reconstruct roots for
  empty, single, odd, even, and larger trees and verify every leaf branch.
- Original `LAST_POW_BLOCK`, `COINBASE_MATURITY`, `nStakeMinAge`, `nStakeMaxAge`,
  `nModifierInterval`, `MODIFIER_INTERVAL_RATIO`, `TARGETSPACING_1/2`,
  proof-of-stake `nVersion` threshold reference, genesis, hard checkpoints at
  heights `0`, `5000`, `10750`, and stake-modifier checkpoint at height `0`.
- Original `CheckHardened`, `CheckStakeModifierCheckpoints`, `GetCoinAgeWeight`,
  `CheckCoinStakeTimestamp`, `GetStakeEntropyBit`.
- Original `GetStakeModifierSelectionIntervalSection`,
  `GetStakeModifierSelectionInterval`, `SelectBlockFromCandidates`, and
  **`ComputeNextStakeModifier`**, matching original output on a generated
  unique-hash synthetic chain. Original numeric `uint256` ordering,
  `hashProof`, modifier retention, candidate ordering, 64 rounds, entropy bits,
  proof-of-stake shift-right-32 preference, flags, and selection intervals are
  covered.
- **SQLite testing persistence**, storing *raw original-format block payloads*
  + checkpoints. An injected conflict test proves raw-block + checkpoint
  insertion rolls back atomically. `hashSyncCheckpoint` persistence + read/write
  is tested.
- **`SqliteReorgStore` atomic reorg testing**. Actual in-memory
  `ConnectBlock`, `DisconnectBlock`, `CBlockUndo`, `CoinsView`, checkpoint,
  `ComputeNextStakeModifier`, `GetStakeModifierChecksum` outputs are persisted
  in one SQLite transaction: reorganized spent-coin + pruned + null outputs;
  `CoinsView.best_block`, `nBestHeight`, append-only raw `CBlock`, checksummed
  `CBlockUndo`, `hashSyncCheckpoint`, `checkpointMessage` (`CSyncCheckpoint`
  `vchMsg`,`vchSig`), `nStakeModifier`, `nStakeModifierChecksum`,
  `nStakeModifierHeight`, `nStakeModifierTime`, `nFlags`. Original
  `CBlockUndo` checksum `hashBlock` uses `pindex->pprev->GetBlockHash`.
  Injected failure after `Coins`, `Block`, `Undo`, `Checkpoint`,
  `StakeModifier`, or `BeforeCommit` restores exact pre-reorg snapshot;
  successful commit checks `CBlock` bytes + `CBlockUndo` checksum + checkpoint +
  stake state. Coins SQLite encoding is testing-only, not original `CCoins`
  LevelDB serialization. `nBestHeight` here names `CoinsView.best_height`.
- SQLite `journal_mode`, original full disk + checkpoint + stake + chainstate
  atomic reorg persistence, canonical checkpoint scheduling/conflict resolution,
  `SetBestChain`, wallet, LevelDB migration are not implemented.

- **`SqliteCheckpointStore` atomic checkpoint testing**. Original synchronized
  checkpoint fields `hashSyncCheckpoint`, `checkpointMessage`, `CSyncCheckpoint`
  `vchMsg`,`vchSig`, `hashPendingCheckpoint`, `checkpointMessagePending`,
  `hashInvalidCheckpoint`; `CUnsignedSyncCheckpoint` `nVersion` + `hashCheckpoint`
  inside `vchMsg`; generated-key `CheckSignature`, `nVersion`, `nCheckpointSpan`
  independence, `CSyncCheckpoint::CheckSignature`, `CSyncCheckpoint::ProcessSyncCheckpoint`.
  `WriteSyncCheckpoint`, `ValidateSyncCheckpoint`, `AcceptPendingSyncCheckpoint`,
  `SetBestChain`, `CheckpointMode`, original `STRICT`, `ADVISORY`, `PERMISSIVE`
  (`CP_STRICT`, `CP_ADVISORY`, `CP_PERMISSIVE`, `-cppolicy=strict`,
  `advisory`, `permissive`); `hashInvalidCheckpoint` conflict + `SetBestChain`
  failure; pending clearing + `checkpointMessagePending`; `checkpointMessage`
  accepted message; `hashPendingCheckpoint`; `hashSyncCheckpoint`. SQLite
  checkpoint + message + pending clear commit atomically in testing; injected
  failure before commit restores exact snapshot. `process_sync_checkpoint` +
  `accept_pending_sync_checkpoint`; `SetBestChain` callback. `SetBestChain`
  callback itself is not inside checkpoint-only SQLite transaction; original
  full `SetBestChain` disk reorg atomicity is not claimed. No original
  checkpoint-master key or canonical checkpoint message; generated test key +
  generated checkpoint only. Checkpoint `RelayTo`, `AskForPendingSyncCheckpoint`,
  `SendSyncCheckpoint`, `SetCheckpointPrivKey`, `ResetSyncCheckpoint`,
  canonical conflict resolution + scheduling + original replay not implemented.


- **`SqliteBlockFileInfoStore` persistent `CBlockFileInfo` testing**. Original
  `CBlockTreeDB::ReadBlockFileInfo`, `WriteBlockFileInfo`, `ReadLastBlockFile`,
  `WriteLastBlockFile`; original `f` + `nFile`, `l`, `CBlockFileInfo`
  `VARINT` serialization, `nBlocks`, `nSize`, `nUndoSize`, `nHeightFirst`,
  `nHeightLast`, `nTimeFirst`, `nTimeLast`; original `AddBlock`, `nSize`,
  `nUndoSize`, `nPos`, `nFile`, `nLastBlockFile`, `nHeight`, `nTime`;
  `FindBlockPos`, `FindUndoPos`, `nAddSize`, `nAddSize=nBlockSize+8`,
  `nAddSize=nSize+8`, original checkpoint `nSize` vs `nUndoSize`, file rollover,
  `MAX_BLOCKFILE_SIZE`, `fKnown`; other-file `nUndoSize`; original-generated
  output. SQLite testing persistence only; original LevelDB `blocks/index`
  `f` / `l`, `infoLastBlockFile`, raw-append ordering, disk-space preallocation,
  `FlushBlockFile`, `FileCommit`, crash recovery, `fKnown` recovery, original
  replay not implemented. `restore_block_file_info`, matching original
  `LoadBlockIndexDB`, restores `nLastBlockFile`, `nFile`, `infoLastBlockFile`,
  key `l`, key `f`, `CBlockFileInfo`, `nSize`, `nUndoSize`, `nBlocks`,
  `nHeightFirst`, `nHeightLast`, `nTimeFirst`, `nTimeLast`, `nTime`, `nHeight`;
  absent `l`, `f`, or `CBlockFileInfo` leaves caller value unchanged.


- **`CDiskTxPos` + transaction-index testing**. Original `CDiskBlockPos` +
  `CDiskTxPos`, `nFile`, `nPos`, `nTxOffset`, `nTxOffset` after `CBlockHeader`,
  `GetSizeOfCompactSize(vtx.size())`, `CTransaction` `SER_DISK` `CLIENT_VERSION`
  serialized size, `nTxOffset += GetSerializeSize(tx)`, `vPos`,
  `CTransaction::GetHash`, `CBlockIndex::GetBlockPos`, original `ConnectBlock`
  `CDiskTxPos` construction, `CBlockTreeDB::ReadTxIndex`, `WriteTxIndex`,
  `CLevelDBBatch`, atomic batch + injected rollback, `'t' + txid`, original key
  `t`, `CDiskTxPos` reading + writing. `GetTransaction`, `CBlockHeader`,
  `nTxOffset`, `OpenBlockFile`, `fseek(...,SEEK_CUR)`, `CTransaction::GetHash`
  verification, `hashBlock`; `SqliteTxIndexStore`, `get_transaction_from_disk`,
  `block_disk_tx_positions`, `compact_size_len`. Original-generated synthetic
  offsets, serialized `CDiskTxPos`, txids + sizes match. **Not implemented:**
  original `txleveldb`, original `fTxIndex`, `mempool`, `fAllowSlow`,
  `pindexSlow`, slow block scan, full `GetTransaction`, full `ConnectBlock`
  transaction-index writes, original LevelDB persistence + replay + recovery.


- **`SqliteDiskBlockIndexStore` + `CDiskBlockIndex` reconstruction testing**.
  Original `CBlockTreeDB::WriteBlockIndex`, `LoadBlockIndexGuts`,
  `LoadBlockIndexDB`; original key `'b' + GetBlockHash`
  concept, `CDiskBlockIndex` raw serialization, `CDiskBlockIndex::GetBlockHash`,
  `hashPrev`, `hashPrev=0` → `pprev=NULL`, `InsertBlockIndex`, placeholder
  blocks, `pprev`, `pnext`, `phashBlock`, `hashBlock`, `nHeight`, `nFile`,
  `nDataPos`, `nUndoPos`, `nVersion`, `hashMerkleRoot`, `nTime`, `nBits`,
  `nNonce`, `nMint`, `nMoneySupply`, `nFlags`, `nStakeModifier`, `hashProof`,
  `prevoutStake`, `nStakeTime`, `nStatus`, `nTx`; original conditional PoS +
  disk-position serialization boundaries. `CBlockIndex` restoration +
  `nChainWork`, `nChainTx`, `nStakeModifierChecksum`, `CheckIndex` reference,
  `CheckStakeModifierCheckpoints`, `setBlockIndexValid`, `setStakeSeen`,
  `pindexGenesisBlock`, `pindexBest`, `hashBestChain`, `nBestHeight`,
  `nBestChainWork`, `pnext` best-chain restoration; sorted height processing.
  `restore_best_chain_state`, matching original `LoadBlockIndexDB`, restores
  `pindexBest`, `nBestHeight`, `nBestChainWork`, `hashBestChain`, `nChainWork`,
  `nChainTx`, `pprev`, `pnext`, `nHeight`, `nBestHeight`, `nBestChainWork`,
  `hashBestChain`; `pindexBest==NULL` returns; `pindexGenesisBlock` separate;
  `pindexSlow`, `pblockindexFBBHLast`, `nBestInvalidWork`, `nBestChainWork`.
  `read_best_invalid_work_or_zero`, original key `I`, `CBigNum`, `CBigNum
  getuint256`, `nBestInvalidWork`, OK if it doesn't exist, returns original
  `nBestInvalidWork=0`. `nBestHeight`, `nBestChainWork`, `hashBestChain`.
  `CBlockIndex::GetBlockWork`, `CBigNum::SetCompact`, `CBigNum::getuint256`,
  `(1<<256)/(bnTarget+1)`, `nChainWork` accumulation, `nChainTx` accumulation,
  `nStakeModifierChecksum` original `CBlockIndex` fields; original `GetBlockWork`
  generated output. `nStakeModifierChecksum` is **memory-only in original
  `CDiskBlockIndex`, recomputed on load**, not serialized. `nChainWork` +
  `nChainTx` + `nStakeModifierChecksum` are **memory-only**, recomputed on
  load. `nBestInvalidWork`, `nBestHeight`, `nBestChainWork`, `hashBestChain`
  persistence + full original `nChainWork`, `nChainTx`, original replay not
  claimed. `nBestInvalidWork` `ReadBestInvalidWork`, `WriteBestInvalidWork`,
  original key `I`, original `CBigNum`, `CBigNum::Serialize`, `Unserialize`,
  `getvch`, `setvch`, `CBigNum::getuint256`, positive `CBigNum` + original
  `CBigNum` generated output, `nBestInvalidWork`, `nBestChainWork`,
  `pindexBest->GetBlockWork()`, `pindexBest->nBits`, `nChainWork`, original
  `InvalidChainFound`, `InvalidBlockFound` hook shape, original invalid longer
  chain warning `nBestInvalidWork > nBestChainWork +
  (pindexBest->GetBlockWork() * 6).getuint256()`, `(GetBlockWork*6).getuint256`
  `uint256`, `2^256` truncation, final `uint256` addition truncation, update
  only when `pindexNew->nChainWork > nBestInvalidWork`, `BLOCK_FAILED_VALID`,
  `BLOCK_FAILED_CHILD`, `ConnectBestBlock`. SQLite testing value + key `I`;
  original LevelDB value byte matching tested against generated original
  `CBigNum`; **not original `CBigNum` full negative + arbitrary precision,
  original LevelDB key dump, `nBestInvalidWork` original replay**.
  SQLite testing persistence only; **not original LevelDB `blocks/index`,
  `CLevelDBBatch`, `CBlockTreeDB::WriteBlockIndex` `b` key output against
  original LevelDB, original `CBlockIndex` pointers, original `setStakeSeen`
  output against original chain, original canonical checkpoint
  `nStakeModifierChecksum`, original chain replay.**



- **`CBlockTreeDB` reindexing + transaction-index flag persistence testing**.
  `CBlockTreeDB::ReadReindexing`, `WriteReindexing`, `ReadFlag`, `WriteFlag`;
  original key `R`, key `F`, `F + CompactSize + name`, `name`, `fReindexing`, `fReindex`,
  `fReindexing ||= fReindexing`, `fReindex |= fReindexing`, `fTxIndex`,
  `txindex`, `LoadBlockIndexDB`; original `R` + `'1'`, `R` erased when false,
  original `F` + `'1'` / `'0'`, original `value='1'`, `value='0'`, original
  `value == '1'`, original generated key + value output. `R key=52 value=31`,
  `F key=46077478696e646578`, `F` + `CompactSize` + `txindex`, value `'0'` /
  `'1'`, `ReadReindexing` returns `true`, `fReindexing` reads `Exists('R')`,
  `fTxIndex` remains unchanged if `F` + `CompactSize` + `txindex` absent.
  SQLite testing key `R`, `F` + `CompactSize` + `name`, SQLite testing value
  byte `0x31` / `0x30`; **not original LevelDB key + value output against
  original LevelDB**, original reindexing
  rescan, original replay, original `fReindex`, original `fReindexing`,
  original `fTxIndex`, original `nLastBlockFile`, original `nBestHeight`.

- **Original `CBlockIndex` pure helper testing**. `GetBlockHash`, `CheckIndex`
  (original returns `true`; original Scrypt check commented out), `GetBlockPos`,
  `GetUndoPos` returning `CDiskBlockPos`, null positions, `nFile`, `nDataPos`,
  `nUndoPos`,
  `nPos`, `nStatus & BLOCK_HAVE_DATA`, `nStatus & BLOCK_HAVE_UNDO`,
  `GetBlockTime`, `nTime`, `GetMedianTimePast`, `GetMedianTime`,
  `nMedianTimeSpan=11`, `nMedianTimeSpan/2`, `pprev`, `pnext`, `nTime`,
  sorted median, `IsInMainChain`, `pindexBest`, `pindexGenesisBlock`,
  `pindexBest == this`, `pnext != NULL`, `GetBlockWork`, `nBits`,
  `CBigNum::GetCompact`, `CBigNum::SetCompact`, `CBigNum`, `nChainWork`,
  `nChainTx`, `IsProofOfWork`, `IsProofOfStake`, `SetProofOfStake`,
  `BLOCK_PROOF_OF_STAKE`, `GetStakeEntropyBit`, `SetStakeEntropyBit`,
  `BLOCK_STAKE_ENTROPY`, original `nFlags` OR-not-clear behavior,
  `SetStakeModifier`, `nStakeModifier`, `GeneratedStakeModifier`,
  `BLOCK_STAKE_MODIFIER`, original generated synthetic output. **Also
  implemented/tested:** original `CBlockIndex::IsSuperMajority` `minVersion`,
  `pstart`, `nRequired`, `nToCheck`, `nVersion`, `pprev`, inclusive current,
  scan limit, early stop, null start, zero bounds. Original
  `CBlockIndex::CBlockIndex(CBlock& block)`
  construction from `Block`, copying header + `nVersion`, PoW/PoS branching,
  `prevoutStake`, `nStakeTime`, `BLOCK_PROOF_OF_STAKE`, zero/null initialization;
  `phashBlock=NULL` is represented as `Hash32::ZERO` because Rust has no null,
  and original callers supply the key; incoming `CBlock::hashPrevBlock` is not
  used. Original `CBlockIndex::GetBlockHeader`. Original
  `CDiskBlockIndex::CDiskBlockIndex(CBlockIndex* pindex)`. Two testing
  conversions: `disk_block_index_from_block_index` returns `DiskBlockIndex`
  with original `hashPrev = pprev ? pprev->GetBlockHash() : 0` + disk-serialized
  fields; `full_disk_block_index_from_block_index` clones all inherited testing
  fields (`nChainWork`, `nChainTx`, `nStakeModifierChecksum`, `pnext`,
  `phashBlock`, `pprev`, memory + disk fields) and sets `hashPrev` /
  `hash_prev` from `pprev`, original `hashPrev=0` represented as `None`.
  Original `CBlockIndexWorkComparator`, `nChainWork`, original numeric `uint256`,
  `GetBlockHash`, lower work first, higher hash first at equal work, exact tie
  false. **Not claimed:** original live `pindexBest`, `pindexGenesisBlock`,
  `pindexSlow`, `pblockindexFBBHLast`, `mapBlockIndex`, original LevelDB key
  output, original `CDiskBlockIndex` pointer identity, original replay.

- **Original time / `GetAdjustedTime`.** `time::get_time`,
  `time::set_mock_time`, `time::get_time_offset`, `time::get_adjusted_time`,
  `time::add_time_data`, `time::MedianFilter`. Original `nMockTime`, `nTimeOffset`,
  `vTimeOffsets`, `CMedianFilter<int64>`, `CMedianFilter::input`, `median`,
  `sorted`, `size`, `nSize`, FIFO `vValues`, `vSorted`; `GetTime`,
  `SetMockTime`, `GetTimeOffset`, `GetAdjustedTime`, `AddTimeData`, `nOffsetSample`,
  `setKnown`, `nMedian`, `nSorted`, `nMatch` / `fMatch`, `fDone`,
  `strMiscWarning`, original Unify `abs64(nMedian) < 35 * 60`, original
  `nOffset !=0 && abs64(nOffset)<5*60`, original `CMedianFilter(200,0)`,
  original `vTimeOffsets.size()>=5 && odd`, original `nTimeOffset=nMedian` / `0`.
  `CNetAddr` testing key is string. No `CNetAddr` normalization, `uiInterface`,
  `_`, `fDebug`, `printf`, original `nMockTime`, `nTimeOffset`, `AddTimeData`
  external peers. `AddTimeData`. Original synthetic tests.

- **Original `GetNextWorkRequired` + `CBlockHeader::UpdateTime`.**
  `difficulty::get_next_work_required` + `difficulty::get_next_work_required_original`
  + `difficulty::update_time` + `difficulty::update_time_original`
  + `difficulty::update_time_original_runtime`; testing
  `BlockHeader::update_time_with_adjusted_time`.
  - Dispatch: `pindexLast->nHeight >= LAST_POW_BLOCK` → `GetPoSDifficulty`;
    `pindexLast->nHeight > 2211` → `DarkGravityWave`; otherwise
    `GetNextWorkRequired_V1`.
  - `GetNextWorkRequired_V1`: genesis; only change once per `nInterval`; original
    testnet `nTargetSpacing*2`, `nProofOfWorkLimit`, `nHeight % nInterval`,
    `nBits==nProofOfWorkLimit`, `pblock->nTime`; Unify
    `blocksToGoBack=nInterval-1` / `nInterval`, first retarget after genesis;
    `nActualTimespan`, `nTargetTimespan`, `nTargetTimespan/4`,
    `nTargetTimespan*4`, `CBigNum`, `CBigNum::SetCompact`,
    `CBigNum::GetCompact`, `nProofOfWorkLimit`, `nBits`.
  - `DarkGravityWave`: `PastBlocksMin=24`, `PastBlocksMax=24`, `CountBlocks`,
    `PastDifficultyAverage`, `PastDifficultyAveragePrev`, `LastBlockTime`,
    `nActualTimespan`, `_nTargetTimespan`, `nTargetSpacing`,
    `nProofOfWorkLimit`, `nBits`, `nTime`, `nHeight`, `pprev`.
  - `GetPoSDifficulty`: `GetLastBlockIndex`, `nInterval`, `nTargetSpacing`
    `TARGETSPACING_1` / `TARGETSPACING_2`, `nProofOfWorkLimit`, `nBits`,
    `nTime`, `nHeight`, `LAST_POW_BLOCK`, `pindexBest->nHeight`, `nActualSpacing`
    clamps `1` / `2200`, `Reset difficulty for PoS switchover`, original formula.
  - `nTargetSpacing`, `nInterval`, `fTestNet`, `pindexLast`, `pblock`, `pindexBest`,
    `nActualTimespan`, `nActualSpacing`. `difficulty::update_time` wires
    `pindexPrev->GetMedianTimePast`, injected `GetAdjustedTime`, `fTestNet`,
    `pindexPrev`, `pindexBest->nHeight`, `nTargetSpacing`, `nTime`, `nBits`.
    `difficulty::n_target_spacing`, `difficulty::set_n_target_spacing`;
    original `nTargetSpacing`, `TARGETSPACING_1`, `TARGETSPACING_2`. Original
    `GetPoSDifficulty` mutation to `nTargetSpacing`. `N_INTERVAL`. Original
    synthetic tests. **Not claimed:** original `nInterval` runtime recalculation
    (original itself computes it once); original `AcceptBlock` `CheckBlock` call
    site + disk commit; original generated differential output; original chain
    replay.

## Not implemented / not verified

- Full C++ application, Qt GUI, network protocol, peers, RPC, wallet, key
  storage, Berkeley DB `wallet.dat` (`crypter` AES-256-CBC +
  `EVP_BytesToKey`-SHA512 implemented and OpenSSL-cross-checked; wallet file
  itself not implemented), original LevelDB read/write migration,
  transaction pool, complete original contextual + checkpoint + PoS consensus
  replay, original checkpoint-message verification against canonical original
  checkpoints, transaction signing beyond testing P2PKH
  (`script::sign_signature_p2pkh`, injected keys only), checkpoint
  private-key handling beyond injected-key test signing,
  complete original difficulty retargeting integration + original replay,
  checkpoint scheduling + canonical checkpoint
  persistence + checkpoint conflict resolution + `SetBestChain` disk commits,
  `GetCoinAge` integration into complete PoS block replay,
  `nStakeModifierChecksum` full persistence + replay,
  original LevelDB `FindBlockPos` + `FindUndoPos` + `CBlockFileInfo`
  persistence + disk-space preallocation + `fKnown` recovery + `FlushBlockFile`;
  `SqliteBlockFileInfoStore` testing persistence + find testing implemented; `FileCommit` + `IsInitialBlockDownload` original condition;
  `fsync` + `FileCommit` testing implemented; crash-safe atomic append +
  crash recovery + `FileCommit` failure injection;
  original `txleveldb` `CDiskTxPos` + transaction index `'t'`, `fTxIndex`,
  `mempool`, `fAllowSlow`, slow scan, full `GetTransaction`, original disk
  chainstate, chainwork, full block index,
  original LevelDB `CDiskBlockIndex` `'b'` insertion + `CBlockIndex`
  reconstruction + original `nStakeModifierChecksum` + `nChainWork` + `nChainTx`
  original replay restoration + `nBestInvalidWork` + `nBestHeight` +
  `nBestChainWork` + `hashBestChain` + `nBestHeight` original disk restore, `CBlockUndo` + spent-coin + chainstate + checkpoint + raw-block
  atomic reorg persistence, original `CBlockUndo::WriteToDisk` full
  `FindUndoPos` reservation + `FileCommit`, original raw `blk*.dat` +
  `rev*.dat` reindex + scan + recovery + backup + original-chain migration,
  crash recovery, snapshots, syncing, staking, rewards in full original chain
  context, or original-chain replay.
- Original C++ test vectors and **byte-for-byte differential output from a
  separately built original Unify `1.3.0.5`** are checked in for selected
  components, not complete. Current generated vectors cover transaction +
  block serialization/roundtrip, raw/display hash order, SHA256d, Merkle,
  conditional fields, disk/network differences, `SER_*`, stream versions,
  synthetic `ComputeNextStakeModifier`, original script/transaction vectors,
  canonical + noncanonical DER, `SIGHASH`, P2SH/multisig, and ECDSA cases. They do not prove original-chain
  compatibility. The original repo’s full test target currently has an
  unrelated `script_P2SH_tests.cpp` `CCoins` / `CTransaction`
  `VerifySignature` compile mismatch.
- Original `CTransaction::nTime`, `CBlock::nTime`, checkpoint and PoS values
  must not be guessed. Original test vectors must decide.
- `MAX_MONEY`, `MAX_BLOCK_SIZE`, supply, rewards, maturity, checkpoint rules,
  proof-of-stake version rules, serialization version thresholds, and genesis
  must remain original; no replacement economics.

## SQLite choice for testing

**SQLite**, through `rusqlite` with bundled SQLite, is a pragmatic *testing*
database:

- embedded, transactional, queryable, crash-safe;
- stores raw `BLOB` original serialization without conversion;
- supports rollback tests, atomic multi-table updates, snapshots for testing;
- no server or separate database process.

It is **not** a drop-in replacement for original **LevelDB + raw blocks** or
**Berkeley DB `wallet.dat`**. Before consensus use, prove storage equivalence,
especially atomicity across block insertion, `CBlockUndo`, spent-coin removal,
reorganization, checkpoint state, block-file positions, sync-checkpoint state,
and crash recovery. Separate `chainstate`, `blocks/index`, `blocks`, `txleveldb`
in original Unify must not be accidentally replaced or mixed. Fresh testing
databases only; never point this at original `~/.unifyV2`.

## Run

```bash
cargo test
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
```

No test in this crate runs against a replacement chain or original wallet.
