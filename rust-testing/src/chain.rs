//! Original Unify contextual transaction + block checks, coins, undo, and
//! in-memory reorg testing. Not disk/network/wallet integration.

use std::collections::{BTreeMap, BTreeSet};

use crate::block::Block;
use crate::checkpoint::genesis_hash;
use crate::proof_of_stake::{check_coin_stake_timestamp, LAST_POW_BLOCK};
use crate::script::{
    get_op_with_payload, is_pay_to_script_hash, verify_script, OP_1, OP_16, OP_CHECKMULTISIG,
    OP_CHECKMULTISIGVERIFY, OP_CHECKSIG, OP_CHECKSIGVERIFY, OP_INVALIDOPCODE,
    SCRIPT_VERIFY_NOCACHE, SCRIPT_VERIFY_P2SH, SCRIPT_VERIFY_STRICTENC,
};
use crate::serialize::Hash32;
use crate::transaction::{
    money_range, OutPoint, Transaction, TxOut, COINBASE_MATURITY, MAX_BLOCK_SIZE,
};

pub const MAX_BLOCK_SIGOPS: u32 = (MAX_BLOCK_SIZE / 50) as u32;
pub const BIP16_SWITCH_TIME: i64 = 1_349_049_600;
pub const LOCKTIME_THRESHOLD: u32 = 500_000_000;
pub const COIN: i64 = 100_000_000;
pub const CENT: i64 = 1_000_000;

/// Original `CValidationState`. Modes `MODE_VALID` / `MODE_INVALID` /
/// `MODE_ERROR`; `DoS(level)` accumulates `nDoS` unless already `MODE_ERROR`;
/// `Invalid` = `DoS(0)`; `Error()` sets `MODE_ERROR`; `Abort` records the
/// message instead of calling `AbortNode` (testing only, no node/UI effect).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValidationMode {
    Valid,
    Invalid,
    Error,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidationState {
    pub mode: ValidationMode,
    pub n_dos: i32,
    pub corruption_possible: bool,
    pub abort_message: Option<String>,
}
impl Default for ValidationState {
    fn default() -> Self {
        Self::new()
    }
}
impl ValidationState {
    pub fn new() -> Self {
        Self {
            mode: ValidationMode::Valid,
            n_dos: 0,
            corruption_possible: false,
            abort_message: None,
        }
    }
    pub fn dos(&mut self, level: i32, ret: bool, corruption_in: bool) -> bool {
        if self.mode == ValidationMode::Error {
            return ret;
        }
        self.n_dos += level;
        self.mode = ValidationMode::Invalid;
        self.corruption_possible = corruption_in;
        ret
    }
    pub fn invalid(&mut self, ret: bool) -> bool {
        self.dos(0, ret, false)
    }
    pub fn error(&mut self) -> bool {
        self.mode = ValidationMode::Error;
        false
    }
    pub fn abort(&mut self, msg: &str) -> bool {
        self.abort_message = Some(msg.to_string());
        self.error()
    }
    /// Original `AbortNode`: set global `strMiscWarning`, then
    /// `CValidationState::Abort` (mode Error, returns false). UI message box
    /// + `StartShutdown` not performed (testing only).
    pub fn abort_node(&mut self, msg: &str) -> bool {
        crate::time::set_misc_warning(msg);
        self.abort(msg)
    }
    pub fn is_valid(&self) -> bool {
        self.mode == ValidationMode::Valid
    }
    pub fn is_invalid(&self) -> bool {
        self.mode == ValidationMode::Invalid
    }
    pub fn is_error(&self) -> bool {
        self.mode == ValidationMode::Error
    }
    pub fn is_invalid_with_dos(&self) -> Option<i32> {
        if self.is_invalid() {
            Some(self.n_dos)
        } else {
            None
        }
    }
    pub fn corruption_possible_flag(&self) -> bool {
        self.corruption_possible
    }
}

/// Testing `CTxMemPool` subset used by original `SetBestChain` resurrection:
/// `mapTx`, `mapNextTx`, `addUnchecked`, `remove(tx,fRecursive)`,
/// `removeConflicts(tx)`, `exists`, `size`, `clear`. `accept` mirrors the
/// checked original path only for: `CheckTransaction`, coinbase/coinstake
/// `DoS(100)`, `nLockTime > INT_MAX`, duplicate/conflict rejection, and
/// `fCheckInputs` availability against chain view + pool parents.
/// **Not implemented:** sigop-count limits in accept (none in original
/// accept), `CTxMemPool::accept` full original behavior. Script verification runs via
/// `CheckInputs` when all prevouts are in the chain view.
#[derive(Clone, Debug, PartialEq)]
pub struct TestingMempool {
    pub map_tx: BTreeMap<Hash32, Transaction>,
    pub map_next_tx: BTreeMap<OutPoint, Hash32>,
    pub n_transactions_updated: u64,
    /// Original rate-limiter statics (`dFreeCount`, `nLastTime`).
    pub d_free_count: f64,
    pub n_last_time: i64,
    /// Original `-limitfreerelay` (thousand-bytes-per-minute, default 15).
    pub limit_free_relay: u32,
}
impl Default for TestingMempool {
    fn default() -> Self {
        Self {
            map_tx: BTreeMap::new(),
            map_next_tx: BTreeMap::new(),
            n_transactions_updated: 0,
            d_free_count: 0.0,
            n_last_time: 0,
            limit_free_relay: 15,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MempoolAccept {
    pub accepted: bool,
    pub missing_inputs: bool,
}
impl TestingMempool {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn exists(&self, hash: &Hash32) -> bool {
        self.map_tx.contains_key(hash)
    }
    pub fn size(&self) -> usize {
        self.map_tx.len()
    }
    pub fn lookup(&self, hash: &Hash32) -> Option<&Transaction> {
        self.map_tx.get(hash)
    }
    pub fn clear(&mut self) {
        self.map_tx.clear();
        self.map_next_tx.clear();
        self.n_transactions_updated += 1;
    }
    /// Original `addUnchecked`: insert without checking.
    pub fn add_unchecked(&mut self, hash: Hash32, tx: Transaction) -> bool {
        for txin in &tx.vin {
            self.map_next_tx.insert(txin.prevout.clone(), hash.clone());
        }
        self.map_tx.insert(hash, tx);
        self.n_transactions_updated += 1;
        true
    }
    fn pool_output_available(&self, out: &OutPoint) -> bool {
        self.map_tx.get(&out.hash).is_some_and(|parent| {
            parent
                .vout
                .get(out.n as usize)
                .is_some_and(|o| !o.is_null())
        })
    }
    /// Original `CTxMemPool::accept(state,tx,fCheckInputs=true,...)` subset
    /// documented on the type. `f_limit_free` is always `false` in the
    /// resurrection call site (`AcceptToMemoryPool(state,true,false)`).
    #[allow(clippy::too_many_arguments)]
    pub fn accept(
        &mut self,
        state: &mut ValidationState,
        tx: &Transaction,
        view: &CoinsView,
        f_check_inputs: bool,
        pindex_best_height: Option<i32>,
        f_test_net: bool,
        f_limit_free: bool,
        f_reject_insane_fee: bool,
    ) -> MempoolAccept {
        let reject = |missing: bool| MempoolAccept {
            accepted: false,
            missing_inputs: missing,
        };
        if tx.check_transaction().is_err() {
            return reject(false);
        }
        if tx.is_coin_base() || tx.is_coin_stake() {
            state.dos(100, false, false);
            return reject(false);
        }
        if let Some(best_height) = pindex_best_height {
            if best_height >= LAST_POW_BLOCK && tx.version <= crate::serialize::POW_TX_VERSION {
                state.dos(100, false, false);
                return reject(false);
            }
        }
        if tx.lock_time > i32::MAX as u32 {
            return reject(false);
        }
        let hash = tx.hash();
        if self.map_tx.contains_key(&hash) {
            return reject(false);
        }
        for txin in &tx.vin {
            if self.map_next_tx.contains_key(&txin.prevout) {
                return reject(false); // original replacement disabled
            }
        }
        if f_check_inputs {
            if view.have_coins(&hash) && !view.get_coins(&hash).unwrap().is_pruned() {
                let _ = state; // original `HaveCoins` (pool+tip) early reject
                return reject(false);
            }
            for txin in &tx.vin {
                let known = view.have_coins(&txin.prevout.hash)
                    || self.map_tx.contains_key(&txin.prevout.hash);
                if !known {
                    return reject(true);
                }
            }
            let available = tx.vin.iter().all(|txin| {
                view.is_available(&txin.prevout) || self.pool_output_available(&txin.prevout)
            });
            if !available {
                state.invalid(false);
                return reject(false);
            }
        }
        // Original: `if (!fTestNet && !tx.IsStandard(strNonStd)) return error(...)`.
        if !f_test_net
            && is_standard_transaction(
                tx,
                pindex_best_height.unwrap_or(view.best_height),
                crate::time::get_adjusted_time(),
            )
            .is_err()
        {
            return reject(false);
        }
        // Original: `if (!tx.AreInputsStandard(view) && !fTestNet) return error(...)`.
        if !f_test_net && !are_inputs_standard(tx, view) {
            return reject(false);
        }
        if f_check_inputs {
            // Original fee gates.
            let Ok(n_value_in) = get_value_in(tx, view) else {
                return reject(false);
            };
            let Ok(n_value_out) = get_value_out(tx) else {
                return reject(false);
            };
            let n_fees = n_value_in - n_value_out;
            let tx_min_fee = tx.get_min_fee(1000, true, crate::transaction::GetMinFeeMode::Relay);
            if f_limit_free && n_fees < tx_min_fee {
                return reject(false);
            }
            // Original free-transaction rate limiter (exponential decay,
            // ~10-minute window; threshold `-limitfreerelay * 10 * 1000`).
            if f_limit_free && n_fees < crate::transaction::N_MIN_RELAY_TX_FEE {
                let n_now = crate::time::get_time();
                self.d_free_count *=
                    (1.0 - 1.0 / 600.0_f64).powf((n_now - self.n_last_time) as f64);
                self.n_last_time = n_now;
                if self.d_free_count >= self.limit_free_relay as f64 * 10.0 * 1000.0 {
                    return reject(false);
                }
                self.d_free_count +=
                    tx.serialized_size(crate::transaction::StreamOptions::NETWORK) as f64;
            }
            if f_reject_insane_fee && n_fees > crate::transaction::N_MIN_RELAY_TX_FEE * 1000 {
                return reject(false);
            }
            // Original final gate: `tx.CheckInputs(state, view, true,
            // SCRIPT_VERIFY_P2SH | SCRIPT_VERIFY_STRICTENC)`. Testing only
            // runs it when every prevout is in the chain view (pool-parent
            // only inputs skip script verification; documented limitation).
            let all_in_view = tx.vin.iter().all(|txin| view.is_available(&txin.prevout));
            if all_in_view {
                let spend_height = pindex_best_height.unwrap_or(view.best_height) + 1;
                if check_inputs(
                    tx,
                    view,
                    spend_height,
                    true,
                    SCRIPT_VERIFY_P2SH | SCRIPT_VERIFY_STRICTENC,
                )
                .is_err()
                {
                    return reject(false);
                }
            }
        }
        self.add_unchecked(hash, tx.clone());
        MempoolAccept {
            accepted: true,
            missing_inputs: false,
        }
    }
    /// Original `remove(tx,fRecursive)`.
    pub fn remove(&mut self, tx: &Transaction, f_recursive: bool) -> bool {
        let hash = tx.hash();
        if f_recursive {
            let children: Vec<Transaction> = tx
                .vout
                .iter()
                .enumerate()
                .filter_map(|(i, _)| {
                    self.map_next_tx
                        .get(&OutPoint::new(hash.clone(), i as u32))
                        .and_then(|child| self.map_tx.get(child).cloned())
                })
                .collect();
            for child in children {
                self.remove(&child, true);
            }
        }
        if self.map_tx.contains_key(&hash) {
            for txin in &tx.vin {
                self.map_next_tx.remove(&txin.prevout);
            }
            self.map_tx.remove(&hash);
            self.n_transactions_updated += 1;
        }
        true
    }
    /// Original `removeConflicts(tx)`: remove pool txs spending any of
    /// `tx.vin` prevouts (other than `tx` itself), recursively.
    pub fn remove_conflicts(&mut self, tx: &Transaction) -> bool {
        let tx_hash = tx.hash();
        let conflicts: Vec<Transaction> = tx
            .vin
            .iter()
            .filter_map(|txin| self.map_next_tx.get(&txin.prevout))
            .filter(|child| **child != tx_hash)
            .filter_map(|child| self.map_tx.get(child).cloned())
            .collect();
        for conflict in conflicts {
            self.remove(&conflict, true);
        }
        true
    }
}

/// Original orphan-transaction pool (`mapOrphanTransactions` +
/// `mapOrphanTransactionsByPrev`). `AddOrphanTx` rejects duplicates and
/// txs serialized over 5000 bytes (`SER_NETWORK`, `CURRENT_VERSION`).
/// `LimitOrphanTxSize` evicts from `lower_bound(random)` (wrap to begin);
/// testing injects the random hashes (cycled) instead of `GetRandHash()`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OrphanTxPool {
    pub map_orphan_transactions: BTreeMap<Hash32, Transaction>,
    pub map_orphan_transactions_by_prev: BTreeMap<Hash32, BTreeSet<Hash32>>,
}
impl OrphanTxPool {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn add_orphan_tx(&mut self, tx: &Transaction) -> bool {
        let hash = tx.hash();
        if self.map_orphan_transactions.contains_key(&hash) {
            return false;
        }
        let options = crate::transaction::StreamOptions {
            kind: crate::transaction::SerializationKind::Network,
            stream_version: 4, // `CTransaction::CURRENT_VERSION`
        };
        if tx.serialize(options).len() > 5000 {
            return false;
        }
        for txin in &tx.vin {
            self.map_orphan_transactions_by_prev
                .entry(txin.prevout.hash.clone())
                .or_default()
                .insert(hash.clone());
        }
        self.map_orphan_transactions.insert(hash, tx.clone());
        true
    }
    pub fn erase_orphan_tx(&mut self, hash: &Hash32) {
        let Some(tx) = self.map_orphan_transactions.get(hash).cloned() else {
            return;
        };
        for txin in &tx.vin {
            if let Some(set) = self
                .map_orphan_transactions_by_prev
                .get_mut(&txin.prevout.hash)
            {
                set.remove(hash);
                if set.is_empty() {
                    self.map_orphan_transactions_by_prev
                        .remove(&txin.prevout.hash);
                }
            }
        }
        self.map_orphan_transactions.remove(hash);
    }
    pub fn limit_orphan_tx_size(
        &mut self,
        n_max_orphans: usize,
        random_hashes: &[Hash32],
    ) -> usize {
        let mut n_evicted = 0usize;
        let mut random_idx = 0usize;
        while self.map_orphan_transactions.len() > n_max_orphans {
            let randomhash = random_hashes
                .get(random_idx % random_hashes.len().max(1))
                .cloned()
                .unwrap_or(Hash32::ZERO);
            random_idx += 1;
            let victim = self
                .map_orphan_transactions
                .range(randomhash..)
                .next()
                .map(|(h, _)| h.clone())
                .or_else(|| self.map_orphan_transactions.keys().next().cloned());
            let Some(victim) = victim else { break };
            self.erase_orphan_tx(&victim);
            n_evicted += 1;
        }
        n_evicted
    }
    pub fn contains(&self, hash: &Hash32) -> bool {
        self.map_orphan_transactions.contains_key(hash)
    }
    pub fn size(&self) -> usize {
        self.map_orphan_transactions.len()
    }
    pub fn lookup(&self, hash: &Hash32) -> Option<&Transaction> {
        self.map_orphan_transactions.get(hash)
    }
    pub fn txs_by_prev(&self, prev_hash: &Hash32) -> Vec<Hash32> {
        self.map_orphan_transactions_by_prev
            .get(prev_hash)
            .map(|s| s.iter().cloned().collect())
            .unwrap_or_default()
    }
}

/// Original orphan-block holding area (`mapOrphanBlocks` +
/// `mapOrphanBlocksByPrev` multimap + `setStakeSeenOrphan`), storage only.
/// `ProcessBlock` duplicate/`CheckBlock`/checkpoint-work checks and
/// `AcceptBlock` recursion are not performed here; callers pass the
/// already-computed `set_stake_seen` (main) and wanted-by-pending flags.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OrphanBlockPool {
    pub map_orphan_blocks: BTreeMap<Hash32, Block>,
    pub map_orphan_blocks_by_prev: BTreeMap<Hash32, Vec<Hash32>>,
    pub set_stake_seen_orphan: BTreeSet<(OutPoint, u32)>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrphanBlockAdd {
    Added,
    Duplicate,
    DuplicateStake,
    NoPeerNotStored,
}
impl OrphanBlockPool {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn add_orphan_block(
        &mut self,
        block: &Block,
        has_peer: bool,
        set_stake_seen: &BTreeSet<(OutPoint, u32)>,
        wanted_by_pending: bool,
    ) -> OrphanBlockAdd {
        let hash = block.hash();
        if self.map_orphan_blocks.contains_key(&hash) {
            return OrphanBlockAdd::Duplicate;
        }
        if !has_peer {
            return OrphanBlockAdd::NoPeerNotStored;
        }
        if block.is_proof_of_stake() {
            let proof = block.get_proof_of_stake();
            // Original orphan branch checks `setStakeSeenOrphan` (the main
            // `setStakeSeen` duplicate check happens earlier in ProcessBlock,
            // before orphaning, and is a caller precondition here).
            let _ = set_stake_seen;
            if self.set_stake_seen_orphan.contains(&proof)
                && !self.map_orphan_blocks_by_prev.contains_key(&hash)
                && !wanted_by_pending
            {
                return OrphanBlockAdd::DuplicateStake;
            }
            self.set_stake_seen_orphan.insert(proof);
        }
        self.map_orphan_blocks_by_prev
            .entry(block.header.prev_block.clone())
            .or_default()
            .push(hash.clone());
        self.map_orphan_blocks.insert(hash, block.clone());
        OrphanBlockAdd::Added
    }
    pub fn erase_orphan_block(&mut self, hash: &Hash32) {
        let Some(block) = self.map_orphan_blocks.remove(hash) else {
            return;
        };
        if let Some(children) = self
            .map_orphan_blocks_by_prev
            .get_mut(&block.header.prev_block)
        {
            children.retain(|h| h != hash);
            if children.is_empty() {
                let prev = block.header.prev_block.clone();
                self.map_orphan_blocks_by_prev.remove(&prev);
            }
        }
        if block.is_proof_of_stake() {
            self.set_stake_seen_orphan
                .remove(&block.get_proof_of_stake());
        }
    }
    /// Original resolution-loop removal for children of `hash_prev`:
    /// returns blocks in multimap insertion order, removes them from both
    /// maps and clears their orphan stake proofs.
    pub fn take_children(&mut self, hash_prev: &Hash32) -> Vec<Block> {
        let children = self
            .map_orphan_blocks_by_prev
            .remove(hash_prev)
            .unwrap_or_default();
        let mut blocks = Vec::new();
        for child_hash in children {
            if let Some(block) = self.map_orphan_blocks.remove(&child_hash) {
                if block.is_proof_of_stake() {
                    self.set_stake_seen_orphan
                        .remove(&block.get_proof_of_stake());
                }
                blocks.push(block);
            }
        }
        blocks
    }
    pub fn children_of(&self, hash_prev: &Hash32) -> Vec<Hash32> {
        self.map_orphan_blocks_by_prev
            .get(hash_prev)
            .cloned()
            .unwrap_or_default()
    }
    pub fn contains(&self, hash: &Hash32) -> bool {
        self.map_orphan_blocks.contains_key(hash)
    }
    pub fn size(&self) -> usize {
        self.map_orphan_blocks.len()
    }
    pub fn lookup(&self, hash: &Hash32) -> Option<&Block> {
        self.map_orphan_blocks.get(hash)
    }
}

/// Testing wallet subset for `SetBestChain` resurrection: `IsFromMe`,
/// `DisableTransaction`, `EraseFromWallets` (removal from every wallet).
/// `UpdatedTransaction` is recorded by the caller, not modeled here.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TestingWallet {
    pub owned_txids: BTreeSet<Hash32>,
    pub disabled_txids: BTreeSet<Hash32>,
}
impl TestingWallet {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn is_from_me(&self, tx: &Transaction) -> bool {
        self.owned_txids.contains(&tx.hash())
    }
    pub fn disable_transaction(&mut self, tx: &Transaction) {
        self.disabled_txids.insert(tx.hash());
    }
}

/// Effects applied by [`apply_set_best_chain_mempool_effects`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MempoolEffects {
    pub accepted: Vec<Hash32>,
    pub rejected: Vec<Hash32>,
    pub disabled_coinstakes: Vec<Hash32>,
    pub erased_from_wallets: Vec<Hash32>,
}

/// Original `SetBestChain` mempool/wallet effects. For each `vResurrect`:
/// coinstake → `DisableTransaction` on owning wallets +
/// `EraseFromWallets`; otherwise `AcceptToMemoryPool(state,true,false)`,
/// on failure `mempool.remove(tx,true)`. Then for each `vDelete`:
/// `mempool.remove(tx)` + `mempool.removeConflicts(tx)`.
pub fn apply_set_best_chain_mempool_effects(
    mempool: &mut TestingMempool,
    wallets: &mut [TestingWallet],
    view: &CoinsView,
    outcome: &ReorgOutcome,
    pindex_best_height: Option<i32>,
    f_test_net: bool,
) -> MempoolEffects {
    let mut effects = MempoolEffects::default();
    for tx in &outcome.v_resurrect {
        if tx.is_coin_stake() {
            for wallet in wallets.iter_mut() {
                if wallet.is_from_me(tx) {
                    wallet.disable_transaction(tx);
                    effects.disabled_coinstakes.push(tx.hash());
                }
            }
            for wallet in wallets.iter_mut() {
                wallet.owned_txids.remove(&tx.hash());
            }
            effects.erased_from_wallets.push(tx.hash());
        } else {
            let mut state = ValidationState::new();
            let result = mempool.accept(
                &mut state,
                tx,
                view,
                true,
                pindex_best_height,
                f_test_net,
                false,
                false,
            );
            if result.accepted {
                effects.accepted.push(tx.hash());
            } else {
                mempool.remove(tx, true);
                effects.rejected.push(tx.hash());
            }
        }
    }
    for tx in &outcome.v_delete {
        mempool.remove(tx, false);
        mempool.remove_conflicts(tx);
    }
    effects
}

pub type Result<T> = std::result::Result<T, ChainError>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChainError {
    CheckBlock(String),
    CheckTransaction,
    MissingInputs,
    CoinbaseImmature { depth: i32 },
    TransactionTimestampEarlier { tx_time: u32, input_time: i64 },
    TxInValueOutOfRange,
    ValueInTooLow,
    FeeOutOfRange,
    NegativeFee,
    ScriptVerification { input: u32 },
    ScriptVerificationNonCanonical { input: u32 },
    TooManySigOps,
    OverwriteTransaction,
    DisconnectFailed(String),
    ReorgFailed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Coins {
    pub f_coin_base: bool,
    pub f_coin_stake: bool,
    pub n_time: i64,
    pub vout: Vec<TxOut>,
    pub n_height: i32,
    pub n_version: i32,
}

impl Coins {
    pub fn new(tx: &Transaction, height: i32) -> Self {
        Self {
            f_coin_base: tx.is_coin_base(),
            f_coin_stake: tx.is_coin_stake(),
            n_time: tx.time as i64,
            vout: tx.vout.clone(),
            n_height: height,
            n_version: tx.version,
        }
    }
    pub fn empty() -> Self {
        Self {
            f_coin_base: false,
            f_coin_stake: false,
            n_time: 0,
            vout: Vec::new(),
            n_height: 0,
            n_version: 0,
        }
    }
    pub fn cleanup(&mut self) {
        while self.vout.last().is_some_and(TxOut::is_null) {
            self.vout.pop();
        }
    }
    pub fn spend(&mut self, out: &OutPoint) -> Option<TxInUndo> {
        let n = out.n as usize;
        if n >= self.vout.len() || self.vout[n].is_null() {
            return None;
        }
        let mut undo = TxInUndo::new(self.vout[n].clone());
        self.vout[n] = TxOut::null();
        self.cleanup();
        if self.vout.is_empty() {
            undo.n_height = self.n_height as u32;
            undo.f_coin_base = self.f_coin_base;
            undo.n_version = self.n_version;
        }
        Some(undo)
    }
    pub fn is_available(&self, n_pos: u32) -> bool {
        let n = n_pos as usize;
        n < self.vout.len() && !self.vout[n].is_null()
    }
    pub fn is_pruned(&self) -> bool {
        !self.vout.iter().any(|out| !out.is_null())
    }
    /// Original `CCoins::CalcMaskSize`: `(nBytes, nNonzeroBytes)` for the
    /// spentness bitmask covering outputs from index 2 onward.
    pub fn calc_mask_size(&self) -> (usize, usize) {
        let mut n_last_used_byte = 0usize;
        let mut n_nonzero_bytes = 0usize;
        let mut b = 0usize;
        while 2 + b * 8 < self.vout.len() {
            let mut f_zero = true;
            for i in 0..8 {
                if 2 + b * 8 + i < self.vout.len() && !self.vout[2 + b * 8 + i].is_null() {
                    f_zero = false;
                }
            }
            if !f_zero {
                n_last_used_byte = b + 1;
                n_nonzero_bytes += 1;
            }
            b += 1;
        }
        (n_last_used_byte, n_nonzero_bytes)
    }
    /// Original `CCoins::Serialize`. Returns `None` exactly where original's
    /// `assert(fFirst || fSecond || nMaskCode)` would fire (pruned coins —
    /// original notes only `!IsPruned` coins can be serialized).
    pub fn serialize_original(&self) -> Option<Vec<u8>> {
        let (n_mask_size, n_mask_code_count) = self.calc_mask_size();
        let f_first = !self.vout.is_empty() && !self.vout[0].is_null();
        let f_second = self.vout.len() > 1 && !self.vout[1].is_null();
        if !(f_first || f_second || n_mask_code_count > 0) {
            return None;
        }
        let n_code = 8 * (n_mask_code_count - if f_first || f_second { 0 } else { 1 })
            + if self.f_coin_base { 1 } else { 0 }
            + if f_first { 2 } else { 0 }
            + if f_second { 4 } else { 0 };
        let mut out = Vec::new();
        out.extend(crate::undo::varint_bytes(self.n_version as i64 as u64));
        out.extend(crate::undo::varint_bytes(n_code as u64));
        for b in 0..n_mask_size {
            let mut ch_avail: u8 = 0;
            for i in 0..8 {
                if 2 + b * 8 + i < self.vout.len() && !self.vout[2 + b * 8 + i].is_null() {
                    ch_avail |= 1 << i;
                }
            }
            out.push(ch_avail);
        }
        for out_tx in &self.vout {
            if !out_tx.is_null() {
                crate::undo::serialize_txout_compressor(out_tx, &mut out);
            }
        }
        out.extend(crate::undo::varint_bytes(self.n_height as i64 as u64));
        out.extend(crate::undo::varint_bytes(self.n_time as u64));
        out.push(if self.f_coin_stake { 1 } else { 0 });
        Some(out)
    }
    /// Original `CCoins::GetSerializeSize` equivalent (serialized length).
    pub fn serialize_size_original(&self) -> Option<usize> {
        self.serialize_original().map(|v| v.len())
    }
    /// Original `CCoins::Unserialize`, including trailing-`Cleanup`.
    pub fn deserialize_original(
        data: &[u8],
    ) -> std::result::Result<Self, crate::serialize::SerializeError> {
        use crate::serialize::SerializeError;
        let mut pos = 0usize;
        let n_version = crate::undo::read_varint(data, &mut pos)? as i32;
        let n_code = crate::undo::read_varint(data, &mut pos)? as usize;
        let f_coin_base = n_code & 1 != 0;
        let mut v_avail = vec![false, false];
        v_avail[0] = n_code & 2 != 0;
        v_avail[1] = n_code & 4 != 0;
        let mut n_mask_code = (n_code / 8) + if n_code & 6 != 0 { 0 } else { 1 };
        while n_mask_code > 0 {
            let ch_avail = *data.get(pos).ok_or(SerializeError::UnexpectedEnd {
                needed: 1,
                remaining: 0,
            })?;
            pos += 1;
            for p in 0..8 {
                v_avail.push(ch_avail & (1 << p) != 0);
            }
            if ch_avail != 0 {
                n_mask_code -= 1;
            }
        }
        let mut vout = vec![TxOut::null(); v_avail.len()];
        for i in 0..v_avail.len() {
            if v_avail[i] {
                vout[i] = crate::undo::deserialize_txout_compressor(data, &mut pos)?;
            }
        }
        let n_height = crate::undo::read_varint(data, &mut pos)? as i32;
        let n_time = crate::undo::read_varint(data, &mut pos)? as i64;
        let n_coin_stake = *data.get(pos).ok_or(SerializeError::UnexpectedEnd {
            needed: 1,
            remaining: 0,
        })?;
        pos += 1;
        if pos != data.len() {
            return Err(SerializeError::InvalidTrailingData(data.len() - pos));
        }
        let mut coins = Self {
            f_coin_base,
            f_coin_stake: n_coin_stake & 1 != 0,
            n_time,
            vout,
            n_height,
            n_version,
        };
        coins.cleanup();
        Ok(coins)
    }
    pub fn is_coin_base(&self) -> bool {
        self.f_coin_base
    }
    pub fn is_coin_stake(&self) -> bool {
        self.f_coin_stake
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TxInUndo {
    pub txout: TxOut,
    pub f_coin_base: bool,
    pub n_height: u32,
    pub n_version: i32,
}
impl TxInUndo {
    pub fn new(txout: TxOut) -> Self {
        Self {
            txout,
            f_coin_base: false,
            n_height: 0,
            n_version: 0,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TxUndo {
    pub vprevout: Vec<TxInUndo>,
}
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct BlockUndo {
    pub vtxundo: Vec<TxUndo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct CoinsView {
    pub cache_coins: BTreeMap<Hash32, Coins>,
    pub best_block: Option<Hash32>,
    pub best_height: i32,
}
impl CoinsView {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn get_coins(&self, txid: &Hash32) -> Option<&Coins> {
        self.cache_coins.get(txid)
    }
    pub fn get_coins_cloned(&self, txid: &Hash32) -> Option<Coins> {
        self.cache_coins.get(txid).cloned()
    }
    pub fn set_coins(&mut self, txid: Hash32, coins: Coins) {
        self.cache_coins.insert(txid, coins);
    }
    pub fn have_coins(&self, txid: &Hash32) -> bool {
        self.cache_coins.contains_key(txid)
    }
    pub fn is_available(&self, out: &OutPoint) -> bool {
        self.cache_coins
            .get(&out.hash)
            .is_some_and(|c| c.is_available(out.n))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockIndexInfo {
    pub height: i32,
    pub time: u32,
    pub is_proof_of_stake: bool,
    pub n_mint: i64,
    pub n_money_supply: i64,
}
impl BlockIndexInfo {
    pub fn new(height: i32, time: u32) -> Self {
        Self {
            height,
            time,
            is_proof_of_stake: false,
            n_mint: 0,
            n_money_supply: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckInputsOutcome {
    pub value_in: i64,
    pub value_out: i64,
    pub fee: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectBlockResult {
    pub undo: BlockUndo,
    pub n_mint: i64,
    pub n_money_supply: i64,
    pub n_fees: i64,
    pub n_stake_reward: i64,
    pub n_value_in: i64,
    pub n_value_out: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RewardCheck {
    Check,
    Skip,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PosRewardInputs {
    pub n_coin_age: u64,
    pub current_best_height: i32,
}

pub fn get_value_out(tx: &Transaction) -> Result<i64> {
    let mut n_value_out = 0i64;
    for out in &tx.vout {
        if !money_range(out.value) {
            return Err(ChainError::TxInValueOutOfRange);
        }
        n_value_out = n_value_out
            .checked_add(out.value)
            .ok_or(ChainError::TxInValueOutOfRange)?;
        if !money_range(n_value_out) {
            return Err(ChainError::TxInValueOutOfRange);
        }
    }
    Ok(n_value_out)
}

/// Original `MAX_STANDARD_TX_SIZE`.
pub const MAX_STANDARD_TX_SIZE: usize = 100_000;

/// Original `CTransaction::IsStandard`, returning the original
/// `strReason` strings. `block_height`/`block_time` feed `IsFinal`
/// (original defaults are `nBestHeight` / `GetAdjustedTime()`).
/// `CTxOut::IsDust` is disabled in Unify (always false) so `"dust"`
/// never occurs. Size uses original
/// `GetSerializeSize(SER_NETWORK, CTransaction::CURRENT_VERSION)`.
pub fn is_standard_transaction(
    tx: &Transaction,
    block_height: i32,
    block_time: i64,
) -> std::result::Result<(), &'static str> {
    if tx.version > 4 || tx.version < 1 {
        return Err("version");
    }
    if !is_final(tx, block_height, block_time) {
        return Err("not-final");
    }
    let options = crate::transaction::StreamOptions {
        kind: crate::transaction::SerializationKind::Network,
        stream_version: 4, // `CTransaction::CURRENT_VERSION`
    };
    if tx.serialize(options).len() >= MAX_STANDARD_TX_SIZE {
        return Err("tx-size");
    }
    for txin in &tx.vin {
        // Biggest standard txin: 3-sig 3-of-3 CHECKMULTISIG P2SH prompt.
        if txin.script_sig.len() > 500 {
            return Err("scriptsig-size");
        }
        if !crate::script::is_push_only(&txin.script_sig) {
            return Err("scriptsig-not-pushonly");
        }
        if !crate::script::has_canonical_pushes(&txin.script_sig) {
            return Err("non-canonical-push");
        }
    }
    for txout in &tx.vout {
        if !crate::script::is_standard_script(&txout.script_pub_key) {
            return Err("scriptpubkey");
        }
        if txout.is_dust() {
            return Err("dust"); // unreachable in Unify (disabled)
        }
    }
    Ok(())
}

/// Original `CTransaction::AreInputsStandard`. Prevouts are resolved from
/// `view` only (original resolves against chainstate + mempool parents);
/// missing/spent prevouts return false (original `GetOutputFor` asserts).
pub fn are_inputs_standard(tx: &Transaction, view: &CoinsView) -> bool {
    if tx.is_coin_base() {
        return true;
    }
    for (i, txin) in tx.vin.iter().enumerate() {
        let Some(coins) = view.get_coins(&txin.prevout.hash) else {
            return false;
        };
        let Some(prev) = coins.vout.get(txin.prevout.n as usize) else {
            return false;
        };
        if prev.is_null() {
            return false;
        }
        let Some((which_type, solutions)) = crate::script::solver(&prev.script_pub_key) else {
            return false;
        };
        let mut n_args_expected = crate::script::script_sig_args_expected(which_type, &solutions);
        if n_args_expected < 0 {
            return false;
        }
        let mut stack: crate::script::Stack = Vec::new();
        if !crate::script::eval_script(&mut stack, &txin.script_sig, tx, i as u32, 0, 0) {
            return false;
        }
        if which_type == crate::script::TxOutType::ScriptHash {
            let Some(subscript) = stack.last() else {
                return false;
            };
            let Some((which2, solutions2)) = crate::script::solver(subscript) else {
                return false;
            };
            if which2 == crate::script::TxOutType::ScriptHash {
                return false;
            }
            let tmp_expected = crate::script::script_sig_args_expected(which2, &solutions2);
            if tmp_expected < 0 {
                return false;
            }
            n_args_expected += tmp_expected;
        }
        if stack.len() as i32 != n_args_expected {
            return false;
        }
    }
    true
}

pub fn check_transaction(tx: &Transaction) -> Result<()> {
    tx.check_transaction()
        .map_err(|_| ChainError::CheckTransaction)
}

pub fn have_inputs(view: &CoinsView, tx: &Transaction) -> bool {
    if tx.is_coin_base() {
        return true;
    }
    tx.vin
        .iter()
        .all(|txin| view.have_coins(&txin.prevout.hash) && view.is_available(&txin.prevout))
}

pub fn check_inputs(
    tx: &Transaction,
    view: &CoinsView,
    spend_height: i32,
    f_script_checks: bool,
    flags: u32,
) -> Result<CheckInputsOutcome> {
    if tx.is_coin_base() {
        return Ok(CheckInputsOutcome {
            value_in: 0,
            value_out: get_value_out(tx)?,
            fee: 0,
        });
    }
    if !have_inputs(view, tx) {
        return Err(ChainError::MissingInputs);
    }
    let mut n_value_in = 0i64;

    for txin in &tx.vin {
        let prevout = &txin.prevout;
        let coins = view
            .get_coins(&prevout.hash)
            .ok_or(ChainError::MissingInputs)?;
        if !coins.is_available(prevout.n) {
            return Err(ChainError::MissingInputs);
        }
        if coins.is_coin_base() || coins.is_coin_stake() {
            let depth = spend_height - coins.n_height;
            if depth < COINBASE_MATURITY {
                return Err(ChainError::CoinbaseImmature { depth });
            }
        }
        // Original compares `(unsigned int)coins.nTime > nTime`.
        if (coins.n_time as u32) > tx.time {
            return Err(ChainError::TransactionTimestampEarlier {
                tx_time: tx.time,
                input_time: coins.n_time,
            });
        }

        let prev_value = coins.vout[prevout.n as usize].value;
        if !money_range(prev_value) {
            return Err(ChainError::TxInValueOutOfRange);
        }
        n_value_in = n_value_in
            .checked_add(prev_value)
            .ok_or(ChainError::TxInValueOutOfRange)?;
        if !money_range(n_value_in) {
            return Err(ChainError::TxInValueOutOfRange);
        }
    }

    let value_out = get_value_out(tx)?;
    let mut fee = 0i64;
    if !tx.is_coin_stake() {
        if n_value_in < value_out {
            return Err(ChainError::ValueInTooLow);
        }
        let tx_fee = n_value_in - value_out;
        if tx_fee < 0 {
            return Err(ChainError::NegativeFee);
        }
        fee = tx_fee;
        if !money_range(fee) {
            return Err(ChainError::FeeOutOfRange);
        }
    }

    if f_script_checks {
        for i in 0..tx.vin.len() {
            let prevout = &tx.vin[i].prevout;
            let coins = view
                .get_coins(&prevout.hash)
                .ok_or(ChainError::MissingInputs)?;
            let script_pub_key = &coins.vout[prevout.n as usize].script_pub_key;
            let script_sig = &tx.vin[i].script_sig;
            if !verify_script(script_sig, script_pub_key, tx, i as u32, flags, 0) {
                if flags & SCRIPT_VERIFY_STRICTENC != 0
                    && verify_script(
                        script_sig,
                        script_pub_key,
                        tx,
                        i as u32,
                        flags & !SCRIPT_VERIFY_STRICTENC,
                        0,
                    )
                {
                    return Err(ChainError::ScriptVerificationNonCanonical { input: i as u32 });
                }
                return Err(ChainError::ScriptVerification { input: i as u32 });
            }
        }
    }
    Ok(CheckInputsOutcome {
        value_in: n_value_in,
        value_out,
        fee,
    })
}

pub fn update_coins(
    tx: &Transaction,
    view: &mut CoinsView,
    txundo: &mut TxUndo,
    height: i32,
    txhash: Hash32,
) {
    if !tx.is_coin_base() {
        for txin in &tx.vin {
            let coins = view
                .cache_coins
                .entry(txin.prevout.hash.clone())
                .or_insert_with(Coins::empty);
            let undo = coins
                .spend(&txin.prevout)
                .expect("CheckInputs guarantees available inputs");
            txundo.vprevout.push(undo);
        }
    }
    view.set_coins(txhash, Coins::new(tx, height));
}

pub fn get_legacy_sig_op_count(tx: &Transaction) -> u32 {
    let mut n = 0;
    for input in &tx.vin {
        n += script_get_sig_op_count(&input.script_sig, false);
    }
    for out in &tx.vout {
        n += script_get_sig_op_count(&out.script_pub_key, false);
    }
    n
}

pub fn script_get_sig_op_count(script: &[u8], f_accurate: bool) -> u32 {
    let mut n = 0u32;
    let mut pc = 0usize;
    let mut last_opcode = OP_INVALIDOPCODE;
    while pc < script.len() {
        let opcode = script[pc];
        if !get_op_with_payload(script, &mut pc, None) {
            break;
        }
        if opcode == OP_CHECKSIG || opcode == OP_CHECKSIGVERIFY {
            n += 1;
        } else if opcode == OP_CHECKMULTISIG || opcode == OP_CHECKMULTISIGVERIFY {
            if f_accurate && (OP_1..=OP_16).contains(&last_opcode) {
                n += (last_opcode - (OP_1 - 1)) as u32;
            } else {
                n += 20;
            }
        }
        last_opcode = opcode;
    }
    n
}

pub fn script_p2sh_sig_op_count(script_pub_key: &[u8], script_sig: &[u8]) -> u32 {
    if !is_pay_to_script_hash(script_pub_key) {
        return script_get_sig_op_count(script_pub_key, true);
    }
    let mut pc = 0usize;
    let mut data = Vec::new();
    while pc < script_sig.len() {
        let opcode = script_sig[pc];
        let mut payload = Vec::new();
        if !get_op_with_payload(script_sig, &mut pc, Some(&mut payload)) {
            return 0;
        }
        if opcode > OP_16 {
            return 0;
        }
        data = payload;
    }
    script_get_sig_op_count(&data, true)
}

pub fn get_p2sh_sig_op_count(tx: &Transaction, view: &CoinsView) -> u32 {
    if tx.is_coin_base() {
        return 0;
    }
    let mut n = 0u32;
    for txin in &tx.vin {
        let prevout = &txin.prevout;
        let coins = view
            .get_coins(&prevout.hash)
            .expect("CheckInputs guarantees available inputs");
        let prevout_script = &coins.vout[prevout.n as usize].script_pub_key;
        if is_pay_to_script_hash(prevout_script) {
            n += script_p2sh_sig_op_count(prevout_script, &txin.script_sig);
        }
    }
    n
}

pub fn verify_signature(
    tx_from: &Transaction,
    tx_to: &Transaction,
    n_in: u32,
    n_hash_type: i32,
) -> bool {
    let i = n_in as usize;
    if i >= tx_to.vin.len() {
        return false;
    }
    let txin = &tx_to.vin[i];
    if txin.prevout.n as usize >= tx_from.vout.len() {
        return false;
    }
    let txout = &tx_from.vout[txin.prevout.n as usize];
    if txin.prevout.hash != tx_from.hash() {
        return false;
    }
    verify_script(
        &txin.script_sig,
        &txout.script_pub_key,
        tx_to,
        n_in,
        SCRIPT_VERIFY_NOCACHE | SCRIPT_VERIFY_P2SH,
        n_hash_type,
    )
}

pub fn is_final(tx: &Transaction, block_height: i32, block_time: i64) -> bool {
    if tx.lock_time == 0 {
        return true;
    }
    let lock_time = tx.lock_time as i64;
    let compare = if lock_time < LOCKTIME_THRESHOLD as i64 {
        block_height as i64
    } else {
        block_time
    };
    if lock_time < compare {
        return true;
    }
    tx.vin.iter().all(|input| input.is_final())
}

pub fn check_block(
    block: &Block,
    adjusted_time: i64,
    f_check_pow: bool,
    f_check_merkle_root: bool,
    f_check_sig: bool,
    check_pow_fn: Option<fn(&Block) -> bool>,
) -> Result<()> {
    let serialized_size = block
        .serialize(crate::transaction::StreamOptions::NETWORK)
        .len();
    if block.transactions.is_empty()
        || block.transactions.len() > MAX_BLOCK_SIZE
        || serialized_size > MAX_BLOCK_SIZE
    {
        return Err(ChainError::CheckBlock("size".into()));
    }
    if f_check_pow && block.is_proof_of_work() && !check_pow_fn.map(|f| f(block)).unwrap_or(false) {
        return Err(ChainError::CheckBlock("proof-of-work".into()));
    }
    if block.header.time as i64 > adjusted_time + 2 * 60 * 60 {
        return Err(ChainError::CheckBlock("timestamp too far future".into()));
    }
    if !block.transactions[0].is_coin_base() {
        return Err(ChainError::CheckBlock("first tx not coinbase".into()));
    }
    for tx in block.transactions.iter().skip(1) {
        if tx.is_coin_base() {
            return Err(ChainError::CheckBlock("more than one coinbase".into()));
        }
    }

    let proof_of_stake = block.is_proof_of_stake();
    if proof_of_stake {
        if block.transactions[0].vout.len() != 1 || !block.transactions[0].vout[0].is_empty() {
            return Err(ChainError::CheckBlock("coinbase output not empty".into()));
        }
        if !block.transactions[1].is_coin_stake() {
            return Err(ChainError::CheckBlock("second tx not coinstake".into()));
        }
        for tx in block.transactions.iter().skip(2) {
            if tx.is_coin_stake() {
                return Err(ChainError::CheckBlock("more than one coinstake".into()));
            }
        }
        if !check_coin_stake_timestamp(block.header.time as i64, block.transactions[1].time as i64)
        {
            return Err(ChainError::CheckBlock("coinstake timestamp".into()));
        }
        if f_check_sig && !check_block_signature(block) {
            return Err(ChainError::CheckBlock(
                "bad proof-of-stake block signature".into(),
            ));
        }
    }
    for tx in &block.transactions {
        check_transaction(tx)?;
        if proof_of_stake && (block.header.time as i64) < (tx.time as i64) {
            return Err(ChainError::CheckBlock(
                "block timestamp earlier than transaction".into(),
            ));
        }
    }
    let mut unique = BTreeSet::new();
    for tx in &block.transactions {
        if !unique.insert(tx.hash()) {
            return Err(ChainError::CheckBlock("duplicate transaction".into()));
        }
    }
    let mut n_sig_ops = 0u32;
    for tx in &block.transactions {
        n_sig_ops += get_legacy_sig_op_count(tx);
    }
    if n_sig_ops > MAX_BLOCK_SIGOPS {
        return Err(ChainError::TooManySigOps);
    }
    if f_check_merkle_root && block.header.merkle_root != block.build_merkle_root() {
        return Err(ChainError::CheckBlock("Merkle root mismatch".into()));
    }
    Ok(())
}

pub type CheckProofOfStakeFn<'a> =
    &'a mut dyn FnMut(&Transaction, u32, &mut Hash32, &mut Hash32) -> bool;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AcceptBlockOutput {
    pub n_height: i32,
    pub hash_proof: Hash32,
    pub str_misc_warning: Option<String>,
}

/// Original `CBlock::AcceptBlock`, testing **pre-disk** checks. `CBlock::CheckBlock`
/// first. If `hash != hashGenesisBlock`, original `mapBlockIndex`, `hashPrevBlock`,
/// `pindexPrev`, `nHeight`, `nBits`, `GetNextWorkRequired`, `nTargetSpacing`,
/// `nInterval`, `nTime`, `GetBlockTime`, `pindexPrev->GetMedianTimePast`,
/// `IsFinal`, `CheckHardened`, `CheckProofOfStake`, `hashProof`, `CheckSync`,
/// `CheckpointMode`, `strMiscWarning`, `GetLastCheckpoint`, `nVersion`, `fTestNet`,
/// `CScript`, `nLockTime`, `nHeight`. `pindexBest->nHeight`. `nTargetSpacing`.
/// Original `CheckProofOfStake`, `CheckSync`, `CheckpointMode`, `CheckHardened`,
/// `GetLastCheckpoint`, `CCheckpoint`, `Checkpoints::CheckSync`, `CheckpointMode`
/// values injected. `CP_STRICT`, `CP_ADVISORY`, `CP_PERMISSIVE`. Original
/// `CheckProofOfStake` target output `targetProofOfStake`, `hashProof`.
/// `check_proof_of_stake_fn` receives original `vtx[1]`, `nBits`, `hashProof`
/// output + `targetProofOfStake` output. `check_proof_of_stake` returns bool.
///
/// **Not implemented:** original `FindBlockPos`, `CBlock::WriteToDisk`,
/// `AddToBlockIndex`, `CDiskBlockPos`, `nBlockSize`, `nBlockSize+8`, `nFile`,
/// `nPos`, `nDataPos`, `nUndoPos`, `hashProof` persistence, `CLevelDBBatch`,
/// `Checkpoints::AcceptPendingSyncCheckpoint`, relay `CInv`, `MSG_BLOCK`,
/// `pindexBest`, `hashBestChain`, `pindexGenesisBlock`, `dbp`, disk-space
/// reservation, `FileCommit`, `CValidationState`, `state.DoS`, `state.Invalid`,
/// `state.Abort`, original `Genesis` special case outputs, original `nVersion`
/// `CScript` height injection beyond `push_int64`.
#[allow(clippy::too_many_arguments)]
pub fn accept_block(
    block: &Block,
    map_block_index: &BTreeMap<Hash32, crate::sqlite_disk_index::ReconstructedBlockIndex>,
    adjusted_time: i64,
    f_check_pow: bool,
    f_check_merkle_root: bool,
    f_check_sig: bool,
    check_pow_fn: Option<fn(&Block) -> bool>,
    check_proof_of_stake_fn: Option<CheckProofOfStakeFn<'_>>,
    f_test_net: bool,
    pindex_best_height: i32,
    n_target_spacing: i64,
    checkpoint_mode: u32,
    cp_satisfies: bool,
    last_checkpoint_height: Option<i32>,
) -> Result<AcceptBlockOutput> {
    check_block(
        block,
        adjusted_time,
        f_check_pow,
        f_check_merkle_root,
        f_check_sig,
        check_pow_fn,
    )?;

    let hash = block.hash();
    let mut n_height = 0;
    let mut hash_proof = Hash32::ZERO;
    let mut str_misc_warning = None;

    if hash != genesis_hash() {
        // Original `InsertBlockIndex`/`mapBlockIndex`. Testing `ReconstructedBlockIndex`.
        let pindex_prev_key = block.header.prev_block.clone();
        let Some(pindex_prev) = map_block_index.get(&pindex_prev_key) else {
            return Err(ChainError::CheckBlock("prev block not found".into()));
        };
        n_height = pindex_prev.n_height + 1;

        // Original reject proof-of-work at height `LAST_POW_BLOCK`.
        if block.is_proof_of_work() && n_height > LAST_POW_BLOCK {
            return Err(ChainError::CheckBlock(
                "reject proof-of-work at height".into(),
            ));
        }

        // Original `nBits == GetNextWorkRequired(pindexPrev,this)`. `nTargetSpacing`.
        let required = crate::difficulty::get_next_work_required(
            map_block_index,
            Some(&pindex_prev_key),
            &block.header,
            f_test_net,
            pindex_best_height,
            n_target_spacing,
        );
        if block.header.bits != required {
            return Err(ChainError::CheckBlock(
                "incorrect proof-of-work/stake".into(),
            ));
        }

        // Original `GetBlockTime() <= pindexPrev->GetMedianTimePast()`.
        if block.header.time as i64
            <= crate::sqlite_disk_index::get_median_time_past(map_block_index, &pindex_prev_key)
        {
            return Err(ChainError::CheckBlock("block timestamp too early".into()));
        }

        // Original `CTransaction::IsFinal(nHeight,GetBlockTime())`.
        let block_time = block.header.time as i64;
        for tx in &block.transactions {
            if !is_final(tx, n_height, block_time) {
                return Err(ChainError::CheckBlock("non-final transaction".into()));
            }
        }

        // Original `Checkpoints::CheckHardened(nHeight,hash)`.
        if !crate::checkpoint::check_hardened(n_height, &hash) {
            return Err(ChainError::CheckBlock(
                "rejected by hardened checkpoint lock-in".into(),
            ));
        }

        // Original verify hash target + signature of coinstake; PoW proof checked
        // in `CheckBlock`; original `hashProof`.
        if block.is_proof_of_stake() {
            let mut target_proof_of_stake = Hash32::ZERO;
            let check = check_proof_of_stake_fn.map(|f| {
                f(
                    &block.transactions[1],
                    block.header.bits,
                    &mut hash_proof,
                    &mut target_proof_of_stake,
                )
            });
            if check != Some(true) {
                // Original logs warning + returns `false`, not `state.DoS`, for
                // `CheckProofOfStake`; testing returns `CheckBlock`.
                return Err(ChainError::CheckBlock("check proof-of-stake failed".into()));
            }
        } else if block.is_proof_of_work() {
            hash_proof = block.get_pow_hash();
        }

        // Original `Checkpoints::CheckSync(hash,pindexPrev)` injected. Original
        // `CheckpointMode`, `CP_STRICT`, `CP_ADVISORY`, `CP_PERMISSIVE`.
        if checkpoint_mode == crate::checkpoint_message::CP_STRICT && !cp_satisfies {
            return Err(ChainError::CheckBlock(
                "rejected by synchronized checkpoint".into(),
            ));
        }
        if checkpoint_mode == crate::checkpoint_message::CP_ADVISORY && !cp_satisfies {
            // Original `_("WARNING: syncronized checkpoint violation detected, but skipped!")`.
            str_misc_warning = Some(
                "WARNING: syncronized checkpoint violation detected, but skipped!".to_string(),
            );
        }

        // Original `Checkpoints::GetLastCheckpoint(mapBlockIndex)`. Testing injected
        // last-checkpoint height.
        if let Some(pcheckpoint_n_height) = last_checkpoint_height {
            if n_height < pcheckpoint_n_height {
                return Err(ChainError::CheckBlock(
                    "forked chain older than last checkpoint".into(),
                ));
            }
        }

        // Original reject `nVersion=1` + `nVersion=2` after version-switch heights.
        let version_switch_height = if f_test_net { 400_000 } else { 710_000 };
        if block.header.version < 2 && n_height >= version_switch_height {
            return Err(ChainError::CheckBlock("rejected nVersion=1".into()));
        }
        if block.header.version < 3 && n_height >= version_switch_height {
            // Original `CScript expect = CScript() << nHeight`.
            let expect = crate::script::push_int64(n_height as i64);
            let script_sig = &block.transactions[0].vin[0].script_sig;
            if script_sig.len() < expect.len() || script_sig[..expect.len()] != expect[..] {
                return Err(ChainError::CheckBlock(
                    "block height mismatch in coinbase".into(),
                ));
            }
        }
    }

    Ok(AcceptBlockOutput {
        n_height,
        hash_proof,
        str_misc_warning,
    })
}

pub fn check_block_signature(block: &Block) -> bool {
    if block.is_proof_of_work() {
        return block.block_sig.is_empty();
    }
    let txout = &block.transactions[1].vout[1];
    let Some(pubkey) = extract_pubkey_from_p2pk(&txout.script_pub_key) else {
        return false;
    };
    !block.block_sig.is_empty() && verify_raw_signature(&block.hash().0, &block.block_sig, &pubkey)
}

fn extract_pubkey_from_p2pk(script: &[u8]) -> Option<Vec<u8>> {
    if script.len() < 3 || *script.last()? != OP_CHECKSIG {
        return None;
    }
    let push_len = *script.first()? as usize;
    if !(33..=120).contains(&push_len) || script.len() != push_len + 2 {
        return None;
    }
    Some(script[1..1 + push_len].to_vec())
}

fn verify_raw_signature(hash_raw: &[u8; 32], signature_der: &[u8], pubkey_bytes: &[u8]) -> bool {
    let secp = secp256k1::Secp256k1::verification_only();
    let public_key = match secp256k1::PublicKey::from_slice(pubkey_bytes) {
        Ok(k) => k,
        Err(_) => return false,
    };
    let message = secp256k1::Message::from_digest(*hash_raw);
    let signature = match secp256k1::ecdsa::Signature::from_der_lax(signature_der) {
        Ok(s) => s,
        Err(_) => return false,
    };
    if secp.verify_ecdsa(&message, &signature, &public_key).is_ok() {
        return true;
    }
    let mut normalized = signature;
    normalized.normalize_s();
    secp.verify_ecdsa(&message, &normalized, &public_key)
        .is_ok()
}

pub fn get_block_value(n_height: i32, n_fees: i64) -> i64 {
    let mut n_subsidy = 3000 * COIN;
    if n_height == 1 {
        n_subsidy = 181_818 * COIN;
    }
    let shift = if n_height > 0 { n_height / 3000 } else { 0 } as u32;
    if shift >= 63 {
        n_subsidy = 0;
    } else {
        n_subsidy >>= shift;
    }
    n_subsidy + n_fees
}

pub fn get_proof_of_stake_reward(_n_coin_age: u64, n_fees: i64, current_best_height: i32) -> i64 {
    let n_subsidy = if current_best_height <= 1_067_124 {
        COIN
    } else {
        COIN / 10
    };
    n_subsidy + n_fees
}

pub fn get_value_in(tx: &Transaction, view: &CoinsView) -> Result<i64> {
    if tx.is_coin_base() {
        return Ok(0);
    }
    let mut result = 0i64;
    for txin in &tx.vin {
        let coins = view
            .get_coins(&txin.prevout.hash)
            .ok_or(ChainError::MissingInputs)?;
        let value = coins.vout[txin.prevout.n as usize].value;
        result = result
            .checked_add(value)
            .ok_or(ChainError::TxInValueOutOfRange)?;
    }
    Ok(result)
}

pub fn connect_block(
    block: &Block,
    view: &mut CoinsView,
    pindex: BlockIndexInfo,
    f_just_check: bool,
    f_check_block: bool,
    f_script_checks: bool,
    pos_reward: Option<PosRewardInputs>,
) -> Result<ConnectBlockResult> {
    let original_view = view.clone();
    let mut working = view.clone();
    match connect_block_internal(
        block,
        &mut working,
        pindex,
        f_check_block,
        f_script_checks,
        pos_reward,
    ) {
        Ok(result) => {
            if !f_just_check {
                *view = working;
            }
            Ok(result)
        }
        Err(e) => {
            *view = original_view;
            Err(e)
        }
    }
}

fn connect_block_internal(
    block: &Block,
    view: &mut CoinsView,
    pindex: BlockIndexInfo,
    f_check_block: bool,
    f_script_checks: bool,
    pos_reward: Option<PosRewardInputs>,
) -> Result<ConnectBlockResult> {
    if f_check_block {
        check_block(block, block.header.time as i64, false, true, false, None)?;
    }
    let block_hash = block.hash();
    if block_hash == genesis_hash() {
        view.best_block = Some(block_hash);
        view.best_height = pindex.height;
        return Ok(ConnectBlockResult {
            undo: BlockUndo::default(),
            n_mint: 0,
            n_money_supply: 3000 * COIN,
            n_fees: 0,
            n_stake_reward: 0,
            n_value_in: 0,
            n_value_out: 0,
        });
    }

    let f_proof_of_stake = pindex.height > LAST_POW_BLOCK;
    let bip30_start = if f_proof_of_stake { 1 } else { 0 };
    for tx in block
        .transactions
        .iter()
        .take(block.transactions.len())
        .skip(bip30_start)
    {
        let hash = tx.hash();
        if view.have_coins(&hash) && !view.get_coins(&hash).unwrap().is_pruned() {
            return Err(ChainError::OverwriteTransaction);
        }
    }

    let f_strict_pay_to_script_hash = pindex.time as i64 >= BIP16_SWITCH_TIME;
    let flags = SCRIPT_VERIFY_NOCACHE
        | if f_strict_pay_to_script_hash {
            SCRIPT_VERIFY_P2SH
        } else {
            crate::script::SCRIPT_VERIFY_NONE
        };
    let mut blockundo = BlockUndo::default();
    let mut n_fees = 0i64;
    let mut n_value_in = 0i64;
    let mut n_value_out = 0i64;
    let mut n_stake_reward = 0i64;
    let mut n_sig_ops = 0u32;

    for (i, tx) in block.transactions.iter().enumerate() {
        n_sig_ops += get_legacy_sig_op_count(tx);
        if n_sig_ops > MAX_BLOCK_SIGOPS {
            return Err(ChainError::TooManySigOps);
        }
        if tx.is_coin_base() {
            n_value_out += get_value_out(tx)?;
        } else {
            if !have_inputs(view, tx) {
                return Err(ChainError::MissingInputs);
            }
            if f_strict_pay_to_script_hash {
                n_sig_ops += get_p2sh_sig_op_count(tx, view);
                if n_sig_ops > MAX_BLOCK_SIGOPS {
                    return Err(ChainError::TooManySigOps);
                }
            }
            let n_tx_value_in = get_value_in(tx, view)?;
            let n_tx_value_out = get_value_out(tx)?;
            n_value_in += n_tx_value_in;
            n_value_out += n_tx_value_out;
            if tx.is_coin_stake() {
                n_stake_reward = n_tx_value_out - n_tx_value_in;
            } else {
                n_fees += n_tx_value_in - n_tx_value_out;
            }
            check_inputs(tx, view, pindex.height, f_script_checks, flags)?;
        }
        let mut txundo = TxUndo::default();
        update_coins(tx, view, &mut txundo, pindex.height, tx.hash());
        if !tx.is_coin_base() {
            blockundo.vtxundo.push(txundo);
        }
        let _ = i;
    }

    if block.is_proof_of_work() {
        let coinbase_out = get_value_out(&block.transactions[0])?;
        let limit = get_block_value(pindex.height, n_fees);
        if coinbase_out > limit {
            return Err(ChainError::CheckBlock(format!(
                "coinbase pays too much actual={coinbase_out} limit={limit}"
            )));
        }
    } else if block.is_proof_of_stake() {
        let reward = pos_reward
            .ok_or_else(|| ChainError::CheckBlock("PoS reward inputs required".into()))?;
        let calculated =
            get_proof_of_stake_reward(reward.n_coin_age, n_fees, reward.current_best_height);
        if n_stake_reward > calculated {
            return Err(ChainError::CheckBlock(format!(
                "coinstake pays too much actual={n_stake_reward} calculated={calculated}"
            )));
        }
    }
    let n_mint = n_value_out - n_value_in + n_fees;
    let n_money_supply = pindex.n_money_supply + n_value_out - n_value_in;
    view.best_block = Some(block_hash);
    view.best_height = pindex.height;
    Ok(ConnectBlockResult {
        undo: blockundo,
        n_mint,
        n_money_supply,
        n_fees,
        n_stake_reward,
        n_value_in,
        n_value_out,
    })
}

pub fn disconnect_block(
    block: &Block,
    view: &mut CoinsView,
    pindex: BlockIndexInfo,
    block_undo: &BlockUndo,
) -> Result<()> {
    disconnect_block_at(block, view, pindex, block_undo, None)
}

pub fn disconnect_block_at(
    block: &Block,
    view: &mut CoinsView,
    pindex: BlockIndexInfo,
    block_undo: &BlockUndo,
    previous_hash: Option<Hash32>,
) -> Result<()> {
    let original_view = view.clone();
    let mut working = view.clone();
    match disconnect_block_internal(block, &mut working, pindex, block_undo) {
        Ok(()) => {
            working.best_block = previous_hash;
            working.best_height = pindex.height - 1;
            *view = working;
            Ok(())
        }
        Err(e) => {
            *view = original_view;
            Err(e)
        }
    }
}

fn disconnect_block_internal(
    block: &Block,
    view: &mut CoinsView,
    pindex: BlockIndexInfo,
    block_undo: &BlockUndo,
) -> Result<()> {
    if block_undo.vtxundo.len() + 1 != block.transactions.len() {
        return Err(ChainError::DisconnectFailed(
            "block and undo inconsistent".into(),
        ));
    }
    let start = if block.is_proof_of_stake() { 1i32 } else { 0 };
    for i in (start..block.transactions.len() as i32).rev() {
        let i_usize = i as usize;
        let tx = &block.transactions[i_usize];
        let hash = tx.hash();
        if !view.have_coins(&hash) {
            return Err(ChainError::DisconnectFailed("outputs still spent".into()));
        }
        let outs = view.get_coins_cloned(&hash).unwrap_or_else(Coins::empty);
        let outs_block = Coins::new(tx, pindex.height);
        if outs != outs_block {
            return Err(ChainError::DisconnectFailed(
                "added transaction mismatch".into(),
            ));
        }
        view.set_coins(hash, Coins::empty()); // original retains pruned entries
        if i > 0 {
            let txundo = &block_undo.vtxundo[(i - 1) as usize];
            if txundo.vprevout.len() != tx.vin.len() {
                return Err(ChainError::DisconnectFailed(
                    "transaction undo inconsistent".into(),
                ));
            }
            for j in (0..tx.vin.len()).rev() {
                let out = &tx.vin[j].prevout;
                let undo = &txundo.vprevout[j];
                let mut coins = view
                    .get_coins_cloned(&out.hash)
                    .unwrap_or_else(Coins::empty);
                if undo.n_height != 0 {
                    if !coins.is_pruned() {
                        return Err(ChainError::DisconnectFailed(
                            "undo overwriting transaction".into(),
                        ));
                    }
                    coins = Coins::empty();
                    coins.f_coin_base = undo.f_coin_base;
                    coins.n_height = undo.n_height as i32;
                    coins.n_version = undo.n_version;
                } else if coins.is_pruned() {
                    return Err(ChainError::DisconnectFailed(
                        "undo adding output to missing transaction".into(),
                    ));
                }
                if coins.is_available(out.n) {
                    return Err(ChainError::DisconnectFailed(
                        "undo overwriting output".into(),
                    ));
                }
                if coins.vout.len() < out.n as usize + 1 {
                    coins.vout.resize(out.n as usize + 1, TxOut::null());
                }
                coins.vout[out.n as usize] = undo.txout.clone();
                view.set_coins(out.hash.clone(), coins);
            }
        }
    }
    Ok(())
}

/// Original `COINBASE_FLAGS` content (`"/P2SH/"`, init.cpp).
pub const COINBASE_FLAGS: &[u8] = b"/P2SH/";

/// Original `IncrementExtraNonce` statics (`hashPrevBlock`, caller-owned
/// `nExtraNonce`). Testing state replaces the function-local static.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExtraNonceState {
    pub hash_prev_block: Hash32,
    pub n_extra_nonce: u32,
}
impl ExtraNonceState {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Original `IncrementExtraNonce(pblock, pindexPrev, nExtraNonce)`:
/// resets nonce when `hashPrevBlock` changes, increments, sets coinbase
/// `scriptSig = (CScript() << nHeight << CBigNum(nExtraNonce)) +
/// COINBASE_FLAGS`, rebuilds merkle root.
pub fn increment_extra_nonce(
    state: &mut ExtraNonceState,
    block: &mut Block,
    pindex_prev_height: i32,
) {
    if state.hash_prev_block != block.header.prev_block {
        state.n_extra_nonce = 0;
        state.hash_prev_block = block.header.prev_block.clone();
    }
    state.n_extra_nonce = state.n_extra_nonce.wrapping_add(1);

    let n_height = pindex_prev_height + 1;
    let mut script_sig = crate::script::push_int64(n_height as i64);
    let extra_nonce_bytes =
        crate::script::script_num_to_bytes(&num_bigint::BigInt::from(state.n_extra_nonce));
    script_sig.extend(crate::script::push_bytes(&extra_nonce_bytes));
    script_sig.extend(crate::script::push_bytes(COINBASE_FLAGS));
    debug_assert!(script_sig.len() <= 100);
    block.transactions[0].vin[0].script_sig = script_sig;
    block.header.merkle_root = block.build_merkle_root();
}

fn block_index_info(
    map_block_index: &BTreeMap<Hash32, crate::sqlite_disk_index::ReconstructedBlockIndex>,
    key: &Hash32,
) -> BlockIndexInfo {
    let p = &map_block_index[key];
    BlockIndexInfo {
        height: p.n_height,
        time: p.n_time,
        is_proof_of_stake: p.is_proof_of_stake(),
        n_mint: p.n_mint,
        n_money_supply: p.n_money_supply,
    }
}

/// Original `SetBestChain`, testing reorg construction + atomic execution.
/// `pindexNew`; `pindexBest`; `pfork`; `vDisconnect`; `vConnect`;
/// `CBlock::ReadFromDisk`, `CBlockUndo`, `CBlock::DisconnectBlock`,
/// `CBlock::ConnectBlock`. `nHeight`, `nTime`, `nMint`, `nMoneySupply`,
/// `IsProofOfStake`, `pprev`. `hashBestChain`, `pindexBest`, `nBestHeight`,
/// `nBestChainWork`, `nBestInvalidWork`, `nChainWork`, `nChainTx`. `read_block`
/// + `read_undo`. `pos_reward`. `pfork`.
///
/// Calls `reorganize_atomic_from_tip`, matching original atomic reorg testing:
/// either all `DisconnectBlock` + `ConnectBlock` succeed or original view is
/// returned error; no partial output. Original `SetBestChain` itself flushes
/// disk before in-memory `pnext`, `pindexBest`, `hashBestChain`, `nBestHeight`,
/// `nBestChainWork`, checkpoint, stake-modifier, wallet, mempool, relay updates;
/// those are not implemented. `vResurrect`, `vDelete`, `Checkpoints`, `Flush`,
/// `FlushBlockFile`, `pblocktree->Sync`, `pcoinsTip`, `CBlockTreeDB`.
pub fn set_best_chain<FBlock, FUndo, FPosReward>(
    current_view: CoinsView,
    map_block_index: &BTreeMap<Hash32, crate::sqlite_disk_index::ReconstructedBlockIndex>,
    pindex_new: &Hash32,
    read_block: FBlock,
    read_undo: FUndo,
    pos_reward: FPosReward,
) -> Result<CoinsView>
where
    FBlock: FnMut(&Hash32) -> Result<Block>,
    FUndo: FnMut(&Hash32) -> Result<BlockUndo>,
    FPosReward: FnMut(&Hash32) -> Option<PosRewardInputs>,
{
    // `vResurrect` is discarded by this view-only wrapper; the outcome API
    // carries it. Estimate `i32::MAX` suppresses resurrection collection.
    Ok(set_best_chain_with_outcome(
        current_view,
        map_block_index,
        pindex_new,
        i32::MAX,
        read_block,
        read_undo,
        pos_reward,
    )?
    .view)
}

/// Original `ConnectBestBlock`, testing. `setBlockIndexValid`, `pindexBest`,
/// `nBestChainWork`, `CBlockIndexWorkComparator`, `nChainWork`, `nHeight`, `pprev`,
/// `pnext`, `BLOCK_FAILED_MASK`, `BLOCK_FAILED_CHILD`, `BLOCK_FAILED_VALID`,
/// `InvalidChainFound`, `InvalidBlockFound`, `pindexBest`, `hashBestChain`,
/// `nBestHeight`, `nBestChainWork`, `nBestInvalidWork`. Candidate + `vAttach`.
/// `ConnectBestBlock` returns `true` no candidate / already best / equal work;
/// `SetBestChain` called per `vAttach`. `CBlock`, `CBlockUndo`. No failed-block
/// marking + `InvalidBlockFound`, `nBestInvalidWork`, original `ConnectBestBlock`
/// `nBestChainWork` check early return? Original checks `nChainWork==nBestChainWork`.
pub fn connect_best_block<FBlock, FUndo, FPosReward>(
    current_view: CoinsView,
    map_block_index: &BTreeMap<Hash32, crate::sqlite_disk_index::ReconstructedBlockIndex>,
    set_block_index_valid: &BTreeSet<Hash32>,
    n_best_chain_work: &Hash32,
    read_block: FBlock,
    read_undo: FUndo,
    pos_reward: FPosReward,
) -> Result<CoinsView>
where
    FBlock: FnMut(&Hash32) -> Result<Block>,
    FUndo: FnMut(&Hash32) -> Result<BlockUndo>,
    FPosReward: FnMut(&Hash32) -> Option<PosRewardInputs>,
{
    Ok(connect_best_block_with_outcome(
        current_view,
        map_block_index,
        set_block_index_valid,
        n_best_chain_work,
        i32::MAX,
        read_block,
        read_undo,
        pos_reward,
    )?
    .view)
}

/// One block connected by a reorg, carrying the `CBlockUndo` that
/// `ConnectBlock` produced for it, so the original
/// `CBlockUndo::WriteToDisk` (checksum over `pindex->pprev->GetBlockHash()`)
/// can be persisted atomically with the reorganized view. `undo_checksum_hash`
/// is the previous-block hash (`pprev`), or the block header's
/// `hashPrevBlock` (zero for genesis) when there is no `pprev` entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectedBlockOutcome {
    pub hash: Hash32,
    pub block: Block,
    pub undo: BlockUndo,
    pub undo_checksum_hash: Hash32,
    pub n_mint: i64,
    pub n_money_supply: i64,
    pub n_fees: i64,
    pub n_stake_reward: i64,
    pub n_value_in: i64,
    pub n_value_out: i64,
}

/// Outcome of an executed `SetBestChain` reorg: the reorganized view plus,
/// for every connected block, its `ConnectBlock` result and fresh
/// `CBlockUndo`. Disconnected block hashes are in tip→fork order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReorgOutcome {
    pub view: CoinsView,
    pub pfork: Option<Hash32>,
    pub disconnected: Vec<Hash32>,
    pub connected: Vec<ConnectedBlockOutcome>,
    /// Original `vResurrect`: non-coinbase transactions from disconnected
    /// blocks with `nHeight > Checkpoints::GetTotalBlocksEstimate()`
    /// (`total_blocks_estimate`). Testing only collects them; mempool /
    /// wallet resurrection (`AcceptToMemoryPool`, `DisableTransaction`,
    /// `EraseFromWallets`) is not implemented.
    pub v_resurrect: Vec<Transaction>,
    /// Original `vDelete`: every transaction in connected blocks, queued for
    /// `mempool.remove` / `removeConflicts`. Testing only collects them.
    pub v_delete: Vec<Transaction>,
}

/// Like [`reorganize_atomic_from_tip`], but returns the `ConnectBlock`
/// outcomes (fresh undos + money accounting) instead of discarding them.
pub fn reorganize_atomic_from_tip_with_outcome(
    current_view: CoinsView,
    pfork: Option<Hash32>,
    total_blocks_estimate: i32,
    current_tip_to_fork_disconnected: &[(Block, BlockUndo, BlockIndexInfo, Option<Hash32>)],
    fork_to_new_connected: &[(Block, BlockIndexInfo, Option<PosRewardInputs>)],
) -> Result<ReorgOutcome> {
    let mut working = current_view;
    let mut disconnected = Vec::new();
    let mut v_resurrect = Vec::new();
    for (block, undo, pindex, previous_hash) in current_tip_to_fork_disconnected {
        disconnect_block_at(block, &mut working, *pindex, undo, previous_hash.clone())
            .map_err(|e| ChainError::ReorgFailed(format!("{e:?}")))?;
        disconnected.push(block.hash());
        // Original `vResurrect`: non-coinbase txs after the last checkpoint
        // estimate are queued back to the mempool/wallet.
        if pindex.height > total_blocks_estimate {
            for tx in &block.transactions {
                if !tx.is_coin_base() {
                    v_resurrect.push(tx.clone());
                }
            }
        }
    }
    let mut connected = Vec::new();
    let mut v_delete = Vec::new();
    for (block, pindex, pos_reward) in fork_to_new_connected {
        // Original `vDelete`: every connected tx is removed from the mempool.
        v_delete.extend(block.transactions.iter().cloned());
        let result = connect_block(
            block,
            &mut working,
            *pindex,
            false,
            false,
            false,
            *pos_reward,
        )
        .map_err(|e| ChainError::ReorgFailed(format!("{e:?}")))?;
        connected.push(ConnectedBlockOutcome {
            hash: block.hash(),
            block: block.clone(),
            undo: result.undo,
            undo_checksum_hash: block.header.prev_block.clone(),
            n_mint: result.n_mint,
            n_money_supply: result.n_money_supply,
            n_fees: result.n_fees,
            n_stake_reward: result.n_stake_reward,
            n_value_in: result.n_value_in,
            n_value_out: result.n_value_out,
        });
    }
    Ok(ReorgOutcome {
        view: working,
        pfork,
        disconnected,
        connected,
        v_resurrect,
        v_delete,
    })
}

pub fn set_best_chain_with_outcome<FBlock, FUndo, FPosReward>(
    current_view: CoinsView,
    map_block_index: &BTreeMap<Hash32, crate::sqlite_disk_index::ReconstructedBlockIndex>,
    pindex_new: &Hash32,
    total_blocks_estimate: i32,
    mut read_block: FBlock,
    mut read_undo: FUndo,
    mut pos_reward: FPosReward,
) -> Result<ReorgOutcome>
where
    FBlock: FnMut(&Hash32) -> Result<Block>,
    FUndo: FnMut(&Hash32) -> Result<BlockUndo>,
    FPosReward: FnMut(&Hash32) -> Option<PosRewardInputs>,
{
    let plan = crate::sqlite_disk_index::set_best_chain_plan(
        map_block_index,
        current_view.best_block.as_ref(),
        pindex_new,
    );
    let mut disconnected = Vec::new();
    for key in &plan.v_disconnect {
        let block = read_block(key)?;
        let undo = read_undo(key)?;
        let pindex = block_index_info(map_block_index, key);
        let previous_hash = map_block_index.get(key).and_then(|p| p.pprev.clone());
        disconnected.push((block, undo, pindex, previous_hash));
    }
    let mut connected = Vec::new();
    for key in &plan.v_connect {
        let block = read_block(key)?;
        let pindex = block_index_info(map_block_index, key);
        connected.push((block, pindex, pos_reward(key)));
    }
    reorganize_atomic_from_tip_with_outcome(
        current_view,
        plan.pfork,
        total_blocks_estimate,
        &disconnected,
        &connected,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn connect_best_block_with_outcome<FBlock, FUndo, FPosReward>(
    current_view: CoinsView,
    map_block_index: &BTreeMap<Hash32, crate::sqlite_disk_index::ReconstructedBlockIndex>,
    set_block_index_valid: &BTreeSet<Hash32>,
    n_best_chain_work: &Hash32,
    total_blocks_estimate: i32,
    mut read_block: FBlock,
    mut read_undo: FUndo,
    mut pos_reward: FPosReward,
) -> Result<ReorgOutcome>
where
    FBlock: FnMut(&Hash32) -> Result<Block>,
    FUndo: FnMut(&Hash32) -> Result<BlockUndo>,
    FPosReward: FnMut(&Hash32) -> Option<PosRewardInputs>,
{
    let pindex_best = current_view.best_block.clone();
    match crate::sqlite_disk_index::connect_best_block_candidate(
        map_block_index,
        set_block_index_valid,
        pindex_best.as_ref(),
        n_best_chain_work,
    ) {
        crate::sqlite_disk_index::ConnectBestBlockSelection::NoCandidate
        | crate::sqlite_disk_index::ConnectBestBlockSelection::AlreadyBest(_)
        | crate::sqlite_disk_index::ConnectBestBlockSelection::EqualWork(_) => Ok(ReorgOutcome {
            pfork: pindex_best.clone(),
            view: current_view,
            disconnected: Vec::new(),
            connected: Vec::new(),
            v_resurrect: Vec::new(),
            v_delete: Vec::new(),
        }),
        crate::sqlite_disk_index::ConnectBestBlockSelection::Candidate(pindex_new_best) => {
            let v_attach = crate::sqlite_disk_index::connect_best_block_v_attach(
                map_block_index,
                pindex_best.as_ref(),
                &pindex_new_best,
            );
            let mut working = current_view;
            let mut disconnected = Vec::new();
            let mut connected = Vec::new();
            let mut v_resurrect = Vec::new();
            let mut v_delete = Vec::new();
            let mut pfork = None;
            for pindex_switch in v_attach {
                let outcome = set_best_chain_with_outcome(
                    working,
                    map_block_index,
                    &pindex_switch,
                    total_blocks_estimate,
                    &mut read_block,
                    &mut read_undo,
                    &mut pos_reward,
                )?;
                pfork = outcome.pfork;
                disconnected.extend(outcome.disconnected);
                connected.extend(outcome.connected);
                v_resurrect.extend(outcome.v_resurrect);
                v_delete.extend(outcome.v_delete);
                working = outcome.view;
            }
            Ok(ReorgOutcome {
                view: working,
                pfork,
                disconnected,
                connected,
                v_resurrect,
                v_delete,
            })
        }
    }
}

/// Original `ProcessBlock` checkpoint-work gate (preliminary check before
/// orphaning/accepting). `pcheckpoint` is `GetLastCheckpoint(mapBlockIndex)`
/// for PoW blocks, `GetLastSyncCheckpoint()` (injected hash resolved in map)
/// for PoS. Skipped when no checkpoint, when `hashPrevBlock == hashBestChain`,
/// or when wanted by pending sync checkpoint. `deltaTime < 0` and
/// `bnNewBlock > bnRequired` are `state.DoS(100)` in original; testing maps
/// both to `ChainError::CheckBlock` with the original message text.
pub fn process_block_checkpoint_work_check(
    map_block_index: &BTreeMap<Hash32, crate::sqlite_disk_index::ReconstructedBlockIndex>,
    block: &Block,
    hash_best_chain: &Hash32,
    sync_checkpoint_hash: Option<&Hash32>,
    wanted_by_pending: bool,
) -> Result<()> {
    let pcheckpoint_key = if block.is_proof_of_work() {
        crate::checkpoint::get_last_checkpoint(map_block_index, false)
    } else {
        sync_checkpoint_hash
            .filter(|h| map_block_index.contains_key(*h))
            .cloned()
    };
    let Some(pcheckpoint_key) = pcheckpoint_key else {
        return Ok(());
    };
    if block.header.prev_block == *hash_best_chain || wanted_by_pending {
        return Ok(());
    }
    let Some(pcheckpoint) = map_block_index.get(&pcheckpoint_key) else {
        return Ok(());
    };
    let delta_time = block.header.time as i64 - pcheckpoint.n_time as i64;
    if delta_time < 0 {
        return Err(ChainError::CheckBlock(
            "block with timestamp before last checkpoint".into(),
        ));
    }
    let bn_new_block = crate::proof_of_work::set_compact(block.header.bits);
    let last_index_key = crate::difficulty::get_last_block_index(
        map_block_index,
        Some(pcheckpoint_key.clone()),
        block.is_proof_of_stake(),
    );
    let last_n_bits = last_index_key
        .as_ref()
        .and_then(|k| map_block_index.get(k))
        .map(|p| p.n_bits)
        .unwrap_or(pcheckpoint.n_bits);
    let bn_required = if block.is_proof_of_stake() {
        crate::proof_of_work::set_compact(crate::difficulty::compute_min_stake(
            last_n_bits,
            delta_time,
        ))
    } else {
        crate::proof_of_work::set_compact(crate::difficulty::compute_min_work(
            last_n_bits,
            delta_time,
        ))
    };
    if bn_new_block > bn_required {
        return Err(ChainError::CheckBlock(format!(
            "block with too little proof-of-{}",
            if block.is_proof_of_stake() {
                "stake"
            } else {
                "work"
            }
        )));
    }
    Ok(())
}

/// Original `ProcessBlock` outcome (testing). Networking (`PushGetBlocks`,
/// `AskFor`, relay, `SendSyncCheckpoint` on accept) is not performed;
/// `AcceptBlock` itself is injected via callback.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProcessBlockOutcome {
    Duplicate,
    DuplicateOrphan,
    DuplicateStake,
    CheckBlockFailed,
    CheckpointWorkFailed,
    Orphaned,
    AcceptFailed,
    Accepted { resolved_orphans: Vec<Hash32> },
}

/// Original `ProcessBlock` flow, testing equivalent:
/// duplicate (index/orphan) -> duplicate-stake -> `CheckBlock` ->
/// checkpoint-work gate -> orphan shunt (peer required to store) ->
/// `AcceptBlock` -> recursive orphan resolution queue. `accept_fn` is
/// original `AcceptBlock(state, dbp)` injected; `check_block_fn` is
/// original `pblock->CheckBlock(state)` injected.
#[allow(clippy::too_many_arguments)]
pub fn process_block<FCheck, FAccept>(
    pool: &mut OrphanBlockPool,
    map_block_index: &BTreeMap<Hash32, crate::sqlite_disk_index::ReconstructedBlockIndex>,
    set_stake_seen: &BTreeSet<(OutPoint, u32)>,
    block: &Block,
    has_peer: bool,
    hash_best_chain: &Hash32,
    sync_checkpoint_hash: Option<&Hash32>,
    wanted_by_pending: bool,
    mut check_block_fn: FCheck,
    mut accept_fn: FAccept,
) -> ProcessBlockOutcome
where
    FCheck: FnMut(&Block) -> Result<()>,
    FAccept: FnMut(&Block) -> Result<AcceptBlockOutput>,
{
    let hash = block.hash();
    if map_block_index.contains_key(&hash) {
        return ProcessBlockOutcome::Duplicate;
    }
    if pool.contains(&hash) {
        return ProcessBlockOutcome::DuplicateOrphan;
    }
    if block.is_proof_of_stake()
        && set_stake_seen.contains(&block.get_proof_of_stake())
        && !pool.map_orphan_blocks_by_prev.contains_key(&hash)
        && !wanted_by_pending
    {
        return ProcessBlockOutcome::DuplicateStake;
    }
    if check_block_fn(block).is_err() {
        return ProcessBlockOutcome::CheckBlockFailed;
    }
    if process_block_checkpoint_work_check(
        map_block_index,
        block,
        hash_best_chain,
        sync_checkpoint_hash,
        wanted_by_pending,
    )
    .is_err()
    {
        return ProcessBlockOutcome::CheckpointWorkFailed;
    }

    if block.header.prev_block != Hash32::ZERO
        && !map_block_index.contains_key(&block.header.prev_block)
    {
        if has_peer {
            match pool.add_orphan_block(block, true, set_stake_seen, wanted_by_pending) {
                OrphanBlockAdd::Added | OrphanBlockAdd::Duplicate => {}
                OrphanBlockAdd::DuplicateStake => return ProcessBlockOutcome::DuplicateStake,
                OrphanBlockAdd::NoPeerNotStored => {}
            }
        }
        return ProcessBlockOutcome::Orphaned;
    }

    if accept_fn(block).is_err() {
        return ProcessBlockOutcome::AcceptFailed;
    }
    let mut resolved_orphans = Vec::new();
    let mut queue = vec![hash];
    let mut idx = 0usize;
    while idx < queue.len() {
        let hash_prev = queue[idx].clone();
        idx += 1;
        for orphan in pool.take_children(&hash_prev) {
            let orphan_hash = orphan.hash();
            if accept_fn(&orphan).is_ok() {
                resolved_orphans.push(orphan_hash.clone());
                queue.push(orphan_hash);
            }
        }
    }
    ProcessBlockOutcome::Accepted { resolved_orphans }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VerifyDbOutcome {
    pub n_good_transactions: usize,
    pub n_last_blocks: i32,
}

/// Original `VerifyDB(nCheckLevel, nCheckDepth)`, testing equivalent.
/// Level 0: read blocks. Level 1: `CheckBlock` context-free subset
/// (PoW/sig re-verification omitted — documented deviation). Level 2:
/// undo read/verify for blocks with undo pos. Level 3: memory-only disconnect
/// of tip blocks into `starting_view` (cache-size gate not modeled).
/// Level 4: reconnect disconnected blocks. Best/genesis-only chains return
/// early like original (`pindexBest == NULL || pindexBest->pprev == NULL`).
#[allow(clippy::too_many_arguments)]
pub fn verify_db<FReadBlock, FReadUndo>(
    map_block_index: &BTreeMap<Hash32, crate::sqlite_disk_index::ReconstructedBlockIndex>,
    pindex_best: Option<&Hash32>,
    mut n_check_level: i32,
    mut n_check_depth: i32,
    mut read_block: FReadBlock,
    mut read_undo: FReadUndo,
    starting_view: CoinsView,
) -> Result<VerifyDbOutcome>
where
    FReadBlock: FnMut(&Hash32) -> Result<Block>,
    FReadUndo: FnMut(&Hash32, &Hash32) -> Result<Option<BlockUndo>>,
{
    let Some(best_hash) = pindex_best else {
        return Ok(VerifyDbOutcome {
            n_good_transactions: 0,
            n_last_blocks: 0,
        });
    };
    let Some(best) = map_block_index.get(best_hash) else {
        return Ok(VerifyDbOutcome {
            n_good_transactions: 0,
            n_last_blocks: 0,
        });
    };
    if best.pprev.is_none() {
        return Ok(VerifyDbOutcome {
            n_good_transactions: 0,
            n_last_blocks: 0,
        });
    }
    let n_best_height = best.n_height;
    if n_check_depth <= 0 {
        n_check_depth = 1_000_000_000;
    }
    if n_check_depth > n_best_height {
        n_check_depth = n_best_height;
    }
    n_check_level = n_check_level.clamp(0, 4);

    let mut coins = starting_view;
    let mut pindex_state = best_hash.clone();
    let mut n_good_transactions = 0usize;

    let mut current = Some(best_hash.clone());
    while let Some(hash) = current.clone() {
        let Some(pindex) = map_block_index.get(&hash) else {
            break;
        };
        if pindex.pprev.is_none() {
            break;
        }
        if pindex.n_height < n_best_height - n_check_depth {
            break;
        }
        let block = read_block(&hash).map_err(|_| {
            ChainError::CheckBlock(format!(
                "VerifyDB: block.ReadFromDisk failed at {}",
                pindex.n_height
            ))
        })?;
        if n_check_level >= 1 {
            check_block(&block, block.header.time as i64, false, true, false, None).map_err(
                |_| {
                    ChainError::CheckBlock(format!(
                        "VerifyDB: found bad block at {}",
                        pindex.n_height
                    ))
                },
            )?;
        }
        if n_check_level >= 2 && pindex.n_status & crate::disk_index::BLOCK_HAVE_UNDO != 0 {
            let prev_hash = pindex.pprev.clone().unwrap_or(Hash32::ZERO);
            let undo = read_undo(&hash, &prev_hash)?;
            if undo.is_none() {
                return Err(ChainError::CheckBlock(format!(
                    "VerifyDB: found bad undo data at {}",
                    pindex.n_height
                )));
            }
        }
        if n_check_level >= 3 && hash == pindex_state {
            let prev_hash = pindex.pprev.clone().unwrap_or(Hash32::ZERO);
            let undo = read_undo(&hash, &prev_hash)?.ok_or_else(|| {
                ChainError::CheckBlock(format!(
                    "VerifyDB: irrecoverable inconsistency in block data at {}",
                    pindex.n_height
                ))
            })?;
            let info = block_index_info(map_block_index, &hash);
            disconnect_block_at(&block, &mut coins, info, &undo, Some(prev_hash.clone())).map_err(
                |_| {
                    ChainError::CheckBlock(format!(
                        "VerifyDB: irrecoverable inconsistency in block data at {}",
                        pindex.n_height
                    ))
                },
            )?;
            pindex_state = prev_hash;
            n_good_transactions += block.transactions.len();
        }
        current = map_block_index.get(&hash).and_then(|p| p.pprev.clone());
    }

    if n_check_level >= 4 {
        let mut cur = pindex_state.clone();
        while cur != *best_hash {
            let next = map_block_index
                .get(&cur)
                .and_then(|p| p.pnext.clone())
                .ok_or_else(|| ChainError::CheckBlock("VerifyDB: pnext missing".into()))?;
            let block = read_block(&next).map_err(|_| {
                ChainError::CheckBlock(format!(
                    "VerifyDB: block.ReadFromDisk failed at {}",
                    map_block_index.get(&next).map(|p| p.n_height).unwrap_or(0)
                ))
            })?;
            let info = block_index_info(map_block_index, &next);
            connect_block(&block, &mut coins, info, false, false, false, None).map_err(|_| {
                ChainError::CheckBlock(format!(
                    "VerifyDB: found unconnectable block at {}",
                    map_block_index.get(&next).map(|p| p.n_height).unwrap_or(0)
                ))
            })?;
            cur = next;
        }
    }

    let state_height = map_block_index
        .get(&pindex_state)
        .map(|p| p.n_height)
        .unwrap_or(n_best_height);
    Ok(VerifyDbOutcome {
        n_good_transactions,
        n_last_blocks: n_best_height - state_height,
    })
}

/// Original `CheckWork` gate (miner.cpp), without wallet key-pool,
/// request-count, relay, or shutdown side effects:
/// proof-of-work blocks only; `GetPoWHash() <= SetCompact(nBits)` target;
/// `hashPrevBlock == hashBestChain` (stale check).
pub fn check_work(block: &Block, hash_best_chain: &Hash32) -> bool {
    if !block.is_proof_of_work() {
        return false;
    }
    let hash_block = block.get_pow_hash();
    let hash_target = crate::proof_of_work::set_compact(block.header.bits);
    if crate::proof_of_work::hash_to_bigint(&hash_block) > hash_target {
        return false;
    }
    if block.header.prev_block != *hash_best_chain {
        return false;
    }
    true
}

/// Atomic reorg testing helper. `fork_view` is at fork. `disconnected` is in
/// current→fork order and `connected` in fork→new order. Either all succeed
/// or returned `Err`, never expose partially mutated output. Caller commits.
pub fn reorganize_atomic_from_tip(
    mut current_view: CoinsView,
    current_tip_to_fork_disconnected: &[(Block, BlockUndo, BlockIndexInfo, Option<Hash32>)],
    fork_to_new_connected: &[(Block, BlockIndexInfo, Option<PosRewardInputs>)],
) -> Result<CoinsView> {
    let original = current_view.clone();
    let mut working = current_view.clone();
    let _ = &mut current_view;
    for (block, undo, pindex, previous_hash) in current_tip_to_fork_disconnected {
        disconnect_block_at(block, &mut working, *pindex, undo, previous_hash.clone())
            .map_err(|e| ChainError::ReorgFailed(format!("{e:?}")))?;
    }
    for (block, pindex, pos_reward) in fork_to_new_connected {
        connect_block(
            block,
            &mut working,
            *pindex,
            false,
            false,
            false,
            *pos_reward,
        )
        .map_err(|e| ChainError::ReorgFailed(format!("{e:?}")))?;
    }
    let _ = original;
    Ok(working)
}
