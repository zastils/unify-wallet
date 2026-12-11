use unify_rust_testing::block::{Block, BlockHeader};
use unify_rust_testing::chain::{
    connect_block, reorganize_atomic_from_tip, BlockIndexInfo, CoinsView,
};
use unify_rust_testing::checkpoint_message::{SyncCheckpoint, UnsignedSyncCheckpoint};
use unify_rust_testing::script::OP_1;
use unify_rust_testing::serialize::Hash32;
use unify_rust_testing::sqlite_reorg::*;
use unify_rust_testing::stake_modifier::{
    compute_next_stake_modifier, get_stake_modifier_checksum, StakeBlockIndex, BLOCK_STAKE_MODIFIER,
};
use unify_rust_testing::transaction::{OutPoint, StreamOptions, Transaction, TxIn, TxOut};

fn h(n: u8) -> Hash32 {
    Hash32::from_wire_bytes([n; 32])
}

fn block(prev_block: Hash32, nonce: u32, script_tag: u8) -> Block {
    let mut tx = Transaction::new();
    tx.version = 4;
    tx.time = 10;
    tx.vin
        .push(TxIn::new(OutPoint::null(), vec![0, 1], u32::MAX));
    let mut output_script = vec![OP_1];
    output_script.push(script_tag);
    tx.vout.push(TxOut::new(1, output_script));
    let mut block = Block {
        header: BlockHeader {
            version: 3,
            prev_block,
            merkle_root: Hash32::ZERO,
            time: 10,
            bits: 1,
            nonce,
        },
        transactions: vec![tx],
        block_sig: vec![],
    };
    block.header.merkle_root = block.build_merkle_root();
    block
}

fn checkpoint_for(hash: Hash32) -> CheckpointUpdate {
    let unsigned = UnsignedSyncCheckpoint {
        n_version: 1,
        hash_checkpoint: hash.clone(),
    };
    let checkpoint_message = SyncCheckpoint {
        unsigned: unsigned.clone(),
        vch_msg: unsigned.serialize(),
        vch_sig: vec![],
    };
    CheckpointUpdate {
        hash_sync_checkpoint: hash,
        checkpoint_message,
    }
}

#[test]
fn original_in_memory_reorg_atomic_sqlite_with_checkpoint_stake_rollback_and_commit() {
    let fork = h(0);
    let fork_view = CoinsView {
        best_block: Some(fork.clone()),
        best_height: 0,
        ..Default::default()
    };
    let pindex = BlockIndexInfo::new(1, 10);
    let block_a = block(fork.clone(), 1, 1);
    let block_b = block(fork.clone(), 2, 2);

    let mut current_view = fork_view.clone();
    let connected_a = connect_block(
        &block_a,
        &mut current_view,
        pindex,
        false,
        false,
        false,
        None,
    )
    .unwrap();
    let undo_a = connected_a.undo;
    let mut fork_view_for_b = fork_view.clone();
    let connected_b = connect_block(
        &block_b,
        &mut fork_view_for_b,
        pindex,
        false,
        false,
        false,
        None,
    )
    .unwrap();
    let undo_b = connected_b.undo;

    let disconnected = vec![(block_a.clone(), undo_a, pindex, Some(fork.clone()))];
    let connected = vec![(block_b.clone(), pindex, None)];
    let reorganized =
        reorganize_atomic_from_tip(current_view.clone(), &disconnected, &connected).unwrap();
    let block_b_txid = block_b.transactions[0].hash();
    assert!(reorganized.is_available(&OutPoint::new(block_b_txid.clone(), 0)));
    assert!(!reorganized.is_available(&OutPoint::new(block_a.transactions[0].hash(), 0)));

    let checkpoint = checkpoint_for(block_b.hash());
    let stake_chain = vec![StakeBlockIndex {
        hash: fork.clone(),
        prev: None,
        height: 0,
        time: 0,
        hash_proof: h(9),
        flags: BLOCK_STAKE_MODIFIER,
        stake_modifier: 123,
        stake_entropy_bit: 0,
    }];
    let stake_result = compute_next_stake_modifier(&stake_chain, Some(0)).unwrap();
    let n_stake_modifier_checksum =
        get_stake_modifier_checksum(None, 0, false, &Hash32::ZERO, stake_result.stake_modifier);
    let stake = StakeModifierUpdate {
        n_stake_modifier: stake_result.stake_modifier,
        n_stake_modifier_checksum,
        n_stake_modifier_height: pindex.height,
        n_stake_modifier_time: pindex.time as i64,
        n_flags: if stake_result.generated_stake_modifier {
            BLOCK_STAKE_MODIFIER
        } else {
            0
        },
    };
    let old_checkpoint = checkpoint_for(fork.clone());
    let old_stake = StakeModifierUpdate {
        n_stake_modifier: 0,
        n_stake_modifier_checksum: 0,
        n_stake_modifier_height: 0,
        n_stake_modifier_time: 0,
        n_flags: 0,
    };

    let mut store = SqliteReorgStore::open_in_memory().unwrap();
    store
        .set_initial(&fork_view, &old_checkpoint, &old_stake)
        .unwrap();
    let before = store.snapshot().unwrap();
    assert_eq!(
        encode_coins_view(&store.coins_view().unwrap()),
        encode_coins_view(&fork_view)
    );
    let connected_blocks = vec![ConnectedBlockUndo::new(
        block_b.clone(),
        undo_b,
        fork.clone(),
    )];

    for failure in [
        ReorgFailure::AfterCoins,
        ReorgFailure::AfterBlock,
        ReorgFailure::AfterUndo,
        ReorgFailure::AfterCheckpoint,
        ReorgFailure::AfterStakeModifier,
        ReorgFailure::BeforeCommit,
    ] {
        let result = store.persist_reorg_atomic(
            &reorganized,
            &connected_blocks,
            &checkpoint,
            &stake,
            Some(failure),
        );
        assert!(
            matches!(result, Err(SqliteReorgError::Injected(_))),
            "{failure:?}"
        );
        assert_eq!(
            store.snapshot().unwrap(),
            before,
            "rollback after {failure:?}"
        );
        assert_eq!(
            encode_coins_view(&store.coins_view().unwrap()),
            encode_coins_view(&fork_view)
        );
        assert_eq!(store.hash_sync_checkpoint().unwrap(), Some(fork.clone()));
    }

    store
        .persist_reorg_atomic(&reorganized, &connected_blocks, &checkpoint, &stake, None)
        .unwrap();
    assert_eq!(
        encode_coins_view(&store.coins_view().unwrap()),
        encode_coins_view(&reorganized)
    );
    assert_eq!(
        store.raw_block(&block_b.hash()).unwrap(),
        Some(block_b.serialize(StreamOptions::DISK_CURRENT))
    );
    assert!(store.verify_undo_checksum(&block_b.hash(), &fork).unwrap());
    assert_eq!(store.hash_sync_checkpoint().unwrap(), Some(block_b.hash()));
    assert_eq!(
        store.checkpoint_message().unwrap().unwrap().serialize(),
        checkpoint.checkpoint_message.serialize()
    );
    assert_eq!(
        store.n_stake_modifier().unwrap(),
        Some(stake.n_stake_modifier)
    );
    assert_eq!(
        store.n_stake_modifier_checksum().unwrap(),
        Some(stake.n_stake_modifier_checksum)
    );
    assert_eq!(
        store.n_stake_modifier_height().unwrap(),
        Some(stake.n_stake_modifier_height)
    );
    assert_eq!(
        store.n_stake_modifier_time().unwrap(),
        Some(stake.n_stake_modifier_time)
    );
    assert_eq!(store.n_flags().unwrap(), Some(stake.n_flags));
    assert_eq!(store.block_count().unwrap(), 1);
    assert_eq!(store.undo_count().unwrap(), 1);
    assert!(store.raw_block(&block_a.hash()).unwrap().is_none());
}

#[test]
fn coins_view_testing_encoding_roundtrip_pruned_and_null_outputs() {
    let mut view = CoinsView::new();
    view.best_block = Some(h(1));
    view.best_height = 12;
    let txid = h(2);
    view.set_coins(
        txid.clone(),
        unify_rust_testing::chain::Coins {
            f_coin_base: true,
            f_coin_stake: false,
            n_time: -3,
            n_height: 4,
            n_version: 4,
            vout: vec![TxOut::null(), TxOut::new(5, vec![1, 2, 3]), TxOut::null()],
        },
    );
    view.set_coins(h(3), unify_rust_testing::chain::Coins::empty());
    let serialized = encode_coins_view(&view);
    let decoded = decode_coins_view(&serialized).unwrap();
    assert_eq!(encode_coins_view(&decoded), encode_coins_view(&view));
}

#[test]
fn original_set_best_chain_outcome_persist_atomic_and_reorg_back_from_store() {
    use unify_rust_testing::chain::{
        connect_best_block_with_outcome, set_best_chain_with_outcome, ChainError,
    };
    use unify_rust_testing::sqlite_disk_index::ReconstructedBlockIndex;

    let fork = h(0);
    let fork_view = CoinsView {
        best_block: Some(fork.clone()),
        best_height: 0,
        ..Default::default()
    };
    let pindex = BlockIndexInfo::new(1, 10);
    let block_a = block(fork.clone(), 1, 1);
    let block_b = block(fork.clone(), 2, 2);
    let hash_a = block_a.hash();
    let hash_b = block_b.hash();

    let mut current_view = fork_view.clone();
    let connected_a = connect_block(
        &block_a,
        &mut current_view,
        pindex,
        false,
        false,
        false,
        None,
    )
    .unwrap();
    let undo_a = connected_a.undo.clone();
    let mut fork_view_b = fork_view.clone();
    let connected_b = connect_block(
        &block_b,
        &mut fork_view_b,
        pindex,
        false,
        false,
        false,
        None,
    )
    .unwrap();
    let undo_b = connected_b.undo.clone();

    let index = |hash: Hash32, height: i32, pprev: Option<Hash32>, work: u8| {
        let mut p = ReconstructedBlockIndex::placeholder(hash.clone());
        p.hash_block = hash;
        p.n_height = height;
        p.n_time = 10;
        p.pprev = pprev;
        p.n_chain_work = h(work);
        p
    };
    let mut map = std::collections::BTreeMap::new();
    map.insert(fork.clone(), index(fork.clone(), 0, None, 1));
    map.insert(
        hash_a.clone(),
        index(hash_a.clone(), 1, Some(fork.clone()), 2),
    );
    map.insert(
        hash_b.clone(),
        index(hash_b.clone(), 1, Some(fork.clone()), 3),
    );

    let blocks = std::collections::BTreeMap::from([
        (fork.clone(), block(fork.clone(), 0, 0)),
        (hash_a.clone(), block_a.clone()),
        (hash_b.clone(), block_b.clone()),
    ]);
    let undos = std::collections::BTreeMap::from([(hash_a.clone(), undo_a.clone())]);
    let read_block = |key: &Hash32| {
        blocks
            .get(key)
            .cloned()
            .ok_or(ChainError::DisconnectFailed("missing block".into()))
    };
    let read_undo = |key: &Hash32| {
        undos
            .get(key)
            .cloned()
            .ok_or(ChainError::DisconnectFailed("missing undo".into()))
    };

    // Executed SetBestChain: real DisconnectBlock(A) + ConnectBlock(B),
    // outcome carries B's fresh undo + money accounting.
    let outcome = set_best_chain_with_outcome(
        current_view.clone(),
        &map,
        &hash_b,
        0,
        read_block,
        read_undo,
        |_| None,
    )
    .unwrap();
    assert_eq!(outcome.pfork, Some(fork.clone()));
    assert_eq!(outcome.disconnected, vec![hash_a.clone()]);
    assert_eq!(outcome.connected.len(), 1);
    assert_eq!(outcome.v_delete, block_b.transactions.clone()); // original `vDelete`
    assert!(outcome.v_resurrect.is_empty()); // disconnected A is coinbase-only
    let c = &outcome.connected[0];
    assert_eq!(c.hash, hash_b);
    assert_eq!(c.undo, undo_b);
    assert_eq!(c.undo_checksum_hash, fork);
    assert_eq!(c.n_mint, connected_b.n_mint);
    assert_eq!(c.n_money_supply, connected_b.n_money_supply);
    assert_eq!(c.n_value_in, connected_b.n_value_in);
    assert_eq!(c.n_value_out, connected_b.n_value_out);
    assert!(outcome
        .view
        .is_available(&OutPoint::new(block_b.transactions[0].hash(), 0)));
    assert!(!outcome
        .view
        .is_available(&OutPoint::new(block_a.transactions[0].hash(), 0)));

    let checkpoint = checkpoint_for(hash_b.clone());
    let stake = StakeModifierUpdate {
        n_stake_modifier: 7,
        n_stake_modifier_checksum: 8,
        n_stake_modifier_height: 1,
        n_stake_modifier_time: 10,
        n_flags: 0,
    };
    let mut store = SqliteReorgStore::open_in_memory().unwrap();
    store
        .set_initial(
            &fork_view,
            &checkpoint_for(fork.clone()),
            &StakeModifierUpdate {
                n_stake_modifier: 0,
                n_stake_modifier_checksum: 0,
                n_stake_modifier_height: 0,
                n_stake_modifier_time: 0,
                n_flags: 0,
            },
        )
        .unwrap();
    // Seed A so the reverse reorg can read A's block/undo from the store too.
    let before = store.snapshot().unwrap();
    let failed = store.persist_set_best_chain_atomic(
        &outcome,
        &checkpoint,
        &stake,
        Some(ReorgFailure::BeforeCommit),
    );
    assert!(matches!(failed, Err(SqliteReorgError::Injected(_))));
    assert_eq!(store.snapshot().unwrap(), before);

    store
        .persist_set_best_chain_atomic(&outcome, &checkpoint, &stake, None)
        .unwrap();
    assert_eq!(store.coins_view().unwrap(), outcome.view);
    assert_eq!(store.read_block(&hash_b).unwrap(), Some(block_b.clone()));
    assert_eq!(
        store.read_undo(&hash_b, &fork).unwrap(),
        Some(undo_b.clone())
    );
    assert!(store.verify_undo_checksum(&hash_b, &fork).unwrap());

    // Reorg back to A reading block+undo for B from the persisted store.
    let back = set_best_chain_with_outcome(
        outcome.view.clone(),
        &map,
        &hash_a,
        0,
        |key: &Hash32| {
            if let Some(b) = store
                .read_block(key)
                .map_err(|e| ChainError::DisconnectFailed(format!("{e:?}")))?
            {
                Ok(b)
            } else {
                blocks
                    .get(key)
                    .cloned()
                    .ok_or(ChainError::DisconnectFailed("missing block".into()))
            }
        },
        |key: &Hash32| {
            if key == &hash_b {
                let u = store
                    .read_undo(key, &fork)
                    .map_err(|e| ChainError::DisconnectFailed(format!("{e:?}")))?;
                u.ok_or_else(|| ChainError::DisconnectFailed("missing stored undo".into()))
            } else {
                undos
                    .get(key)
                    .cloned()
                    .ok_or(ChainError::DisconnectFailed("missing undo".into()))
            }
        },
        |_| None,
    )
    .unwrap();
    assert_eq!(back.view.best_block, Some(hash_a.clone()));
    assert_eq!(back.view.best_height, 1);
    assert!(back
        .view
        .is_available(&OutPoint::new(block_a.transactions[0].hash(), 0)));
    assert!(!back
        .view
        .is_available(&OutPoint::new(block_b.transactions[0].hash(), 0)));
    assert_eq!(back.connected.len(), 1);
    assert_eq!(back.connected[0].undo, undo_a);

    // connect_best_block_with_outcome selects B (higher nChainWork) and carries undo.
    let mut valid = std::collections::BTreeSet::new();
    valid.insert(hash_a.clone());
    valid.insert(hash_b.clone());
    let via_best = connect_best_block_with_outcome(
        current_view.clone(),
        &map,
        &valid,
        &h(2),
        0,
        read_block,
        read_undo,
        |_| None,
    )
    .unwrap();
    assert_eq!(via_best.view, outcome.view);
    assert_eq!(via_best.connected, outcome.connected);
}

#[test]
fn original_set_best_chain_vresurrect_estimate_filter_and_vdelete() {
    use unify_rust_testing::chain::{set_best_chain_with_outcome, ChainError};
    use unify_rust_testing::sqlite_disk_index::ReconstructedBlockIndex;

    let fork = h(0);
    let source_txid = h(42);
    let mut fork_view = CoinsView {
        best_block: Some(fork.clone()),
        best_height: 0,
        ..Default::default()
    };
    let mut source = unify_rust_testing::chain::Coins::empty();
    source.vout = vec![TxOut::new(100, vec![1])];
    source.n_height = 1;
    source.n_version = 4;
    source.n_time = 10;
    fork_view.set_coins(source_txid.clone(), source);

    let mut spend = Transaction::new();
    spend.version = 4;
    spend.time = 10;
    spend.vin.push(TxIn::new(
        OutPoint::new(source_txid.clone(), 0),
        vec![1, 1],
        u32::MAX,
    ));
    spend.vout.push(TxOut::new(60, vec![1]));

    let mut block_a = block(fork.clone(), 1, 1);
    block_a.transactions.push(spend.clone());
    block_a.header.merkle_root = block_a.build_merkle_root();
    let block_b = block(fork.clone(), 2, 2);
    let hash_a = block_a.hash();
    let hash_b = block_b.hash();
    let pindex = BlockIndexInfo::new(1, 10);

    let mut current_view = fork_view.clone();
    let connected_a = connect_block(
        &block_a,
        &mut current_view,
        pindex,
        false,
        false,
        false,
        None,
    )
    .unwrap();

    let index = |hash: Hash32, height: i32, pprev: Option<Hash32>| {
        let mut p = ReconstructedBlockIndex::placeholder(hash.clone());
        p.hash_block = hash;
        p.n_height = height;
        p.n_time = 10;
        p.pprev = pprev;
        p
    };
    let mut map = std::collections::BTreeMap::new();
    map.insert(fork.clone(), index(fork.clone(), 0, None));
    map.insert(hash_a.clone(), index(hash_a.clone(), 1, Some(fork.clone())));
    map.insert(hash_b.clone(), index(hash_b.clone(), 1, Some(fork.clone())));

    let blocks = std::collections::BTreeMap::from([
        (hash_a.clone(), block_a.clone()),
        (hash_b.clone(), block_b.clone()),
    ]);
    let undos = std::collections::BTreeMap::from([(hash_a.clone(), connected_a.undo.clone())]);
    let read_block = |key: &Hash32| {
        blocks
            .get(key)
            .cloned()
            .ok_or(ChainError::DisconnectFailed("missing".into()))
    };
    let read_undo = |key: &Hash32| {
        undos
            .get(key)
            .cloned()
            .ok_or(ChainError::DisconnectFailed("missing".into()))
    };

    // Original: `nHeight > GetTotalBlocksEstimate()` gate. Estimate 0 resurrects
    // the non-coinbase spend; estimate >= disconnected height does not.
    let out0 = set_best_chain_with_outcome(
        current_view.clone(),
        &map,
        &hash_b,
        0,
        read_block,
        read_undo,
        |_| None,
    )
    .unwrap();
    assert_eq!(out0.v_resurrect, vec![spend.clone()]);
    assert_eq!(out0.v_delete, block_b.transactions.clone());

    let out10 = set_best_chain_with_outcome(
        current_view.clone(),
        &map,
        &hash_b,
        10,
        read_block,
        read_undo,
        |_| None,
    )
    .unwrap();
    assert!(out10.v_resurrect.is_empty());
    assert_eq!(out10.v_delete, block_b.transactions.clone());
}

#[test]
fn original_cvalidationstate_dos_invalid_error_abort_semantics() {
    use unify_rust_testing::chain::ValidationState;

    let mut s = ValidationState::new();
    assert!(s.is_valid());
    assert!(!s.dos(100, false, false)); // original returns `ret=false`
    assert!(s.is_invalid());
    assert_eq!(s.is_invalid_with_dos(), Some(100));
    assert!(!s.corruption_possible_flag());
    assert!(!s.dos(50, false, true)); // accumulates, overwrites corruption flag
    assert_eq!(s.is_invalid_with_dos(), Some(150));
    assert!(s.corruption_possible_flag());
    assert!(!s.invalid(false)); // `Invalid` = `DoS(0)`
    assert_eq!(s.is_invalid_with_dos(), Some(150));

    let mut e = ValidationState::new();
    assert!(!e.error());
    assert!(e.is_error());
    assert!(!e.dos(100, false, false)); // `MODE_ERROR` short-circuits, no accumulation
    assert!(e.is_error());
    assert_eq!(e.is_invalid_with_dos(), None);

    let mut a = ValidationState::new();
    assert!(!a.abort("boom"));
    assert!(a.is_error());
    assert_eq!(a.abort_message.as_deref(), Some("boom"));
}

#[test]
fn original_testing_mempool_remove_recursive_and_remove_conflicts() {
    use unify_rust_testing::chain::TestingMempool;

    let source = h(90);
    let mut parent = Transaction::new();
    parent.version = 4;
    parent.vin.push(TxIn::new(
        OutPoint::new(source.clone(), 0),
        vec![1],
        u32::MAX,
    ));
    parent.vout.push(TxOut::new(10, vec![1]));
    let mut child = Transaction::new();
    child.version = 4;
    child.vin.push(TxIn::new(
        OutPoint::new(parent.hash(), 0),
        vec![1],
        u32::MAX,
    ));
    child.vout.push(TxOut::new(9, vec![1]));
    let mut conflict = Transaction::new();
    conflict.version = 4;
    conflict.vin.push(TxIn::new(
        OutPoint::new(source.clone(), 0),
        vec![2],
        u32::MAX,
    ));
    conflict.vout.push(TxOut::new(8, vec![1]));

    let mut pool = TestingMempool::new();
    pool.add_unchecked(parent.hash(), parent.clone());
    pool.add_unchecked(child.hash(), child.clone());
    pool.add_unchecked(conflict.hash(), conflict.clone());
    assert_eq!(pool.size(), 3);

    // Original `removeConflicts(parent)`: pool tx spending parent's input
    // (conflict on `source:0`) removed recursively; parent stays.
    assert!(pool.remove_conflicts(&parent));
    assert!(pool.exists(&parent.hash()));
    assert!(!pool.exists(&conflict.hash()));
    assert!(pool.exists(&child.hash()));

    // Original `remove(child, true)` recursive path then plain remove.
    assert!(pool.remove(&parent, true));
    assert!(!pool.exists(&parent.hash()));
    assert!(!pool.exists(&child.hash())); // recursive child removal
    assert_eq!(pool.size(), 0);
}

#[test]
fn original_apply_set_best_chain_mempool_effects_resurrect_wallet_and_delete_conflicts() {
    use unify_rust_testing::chain::{
        apply_set_best_chain_mempool_effects, Coins, ReorgOutcome, TestingMempool, TestingWallet,
    };

    let source = h(80);
    let source2 = h(81);
    // Generated-key P2PKH prev scripts so resurrected spends pass script checks.
    let secp = secp256k1::Secp256k1::new();
    let secret = secp256k1::SecretKey::from_slice(&[9u8; 32]).unwrap();
    let pubkey = secp256k1::PublicKey::from_secret_key(&secp, &secret);
    let pubkey_bytes = pubkey.serialize();
    let pubkey_hash: [u8; 20] = {
        use ripemd::Ripemd160;
        use sha2::Digest as _;
        let sha = sha2::Sha256::digest(pubkey_bytes);
        let mut h160 = Ripemd160::new();
        h160.update(sha);
        h160.finalize().into()
    };
    let mut view = CoinsView::new();
    for (id, val) in [(source.clone(), 100), (source2.clone(), 50)] {
        let mut c = Coins::empty();
        let mut p2pkh = vec![
            unify_rust_testing::script::OP_DUP,
            unify_rust_testing::script::OP_HASH160,
            20,
        ];
        p2pkh.extend_from_slice(&pubkey_hash);
        p2pkh.extend_from_slice(&[
            unify_rust_testing::script::OP_EQUALVERIFY,
            unify_rust_testing::script::OP_CHECKSIG,
        ]);
        c.vout = vec![TxOut::new(val, p2pkh)];
        c.n_height = 1;
        c.n_version = 4;
        c.n_time = 10;
        view.set_coins(id, c);
    }
    let spend = |outpoint: OutPoint, value: i64, _tag: u8| {
        use unify_rust_testing::script::{OP_CHECKSIG, OP_DUP, OP_EQUALVERIFY, OP_HASH160};
        let mut p2pkh = vec![OP_DUP, OP_HASH160, 20];
        p2pkh.extend_from_slice(&pubkey_hash);
        p2pkh.extend_from_slice(&[OP_EQUALVERIFY, OP_CHECKSIG]);
        let mut tx = Transaction::new();
        tx.version = 4;
        tx.time = 10;
        tx.vin.push(TxIn::new(outpoint, Vec::new(), u32::MAX));
        tx.vout.push(TxOut::new(value, p2pkh.clone()));
        // Sign SIGHASH_ALL over the P2PKH script; scriptSig = push(sig) + push(pubkey).
        let digest = unify_rust_testing::script::signature_hash(
            p2pkh.clone(),
            &tx,
            0,
            unify_rust_testing::script::SIGHASH_ALL,
        );
        let msg = secp256k1::Message::from_digest(digest.0);
        let mut sig = secp.sign_ecdsa(&msg, &secret).serialize_der().to_vec();
        sig.push(unify_rust_testing::script::SIGHASH_ALL as u8);
        let mut script_sig = unify_rust_testing::script::push_bytes(&sig);
        script_sig.extend(unify_rust_testing::script::push_bytes(&pubkey_bytes));
        tx.vin[0].script_sig = script_sig;
        tx
    };
    let resurrect_spend = spend(OutPoint::new(source.clone(), 0), 60, 1);
    let resurrect_conflict = spend(OutPoint::new(source.clone(), 0), 61, 2);

    let mut coinstake = Transaction::new();
    coinstake.version = 4;
    coinstake.time = 10;
    coinstake.vin.push(TxIn::new(
        OutPoint::new(source2.clone(), 0),
        vec![1],
        u32::MAX,
    ));
    coinstake.vout.push(TxOut::empty());
    coinstake.vout.push(TxOut::new(10, vec![1]));

    let connected_spend = spend(OutPoint::new(source2.clone(), 0), 40, 3);
    let pool_conflict = spend(OutPoint::new(source2.clone(), 0), 41, 4);
    let pool_child = spend(OutPoint::new(pool_conflict.hash(), 0), 39, 5);

    let mut pool = TestingMempool::new();
    pool.add_unchecked(pool_conflict.hash(), pool_conflict.clone());
    pool.add_unchecked(pool_child.hash(), pool_child.clone());

    let mut wallet = TestingWallet::new();
    wallet.owned_txids.insert(coinstake.hash());

    let outcome = ReorgOutcome {
        view: view.clone(),
        pfork: Some(h(0)),
        disconnected: vec![h(1)],
        connected: vec![],
        v_resurrect: vec![
            resurrect_spend.clone(),
            resurrect_conflict.clone(),
            coinstake.clone(),
        ],
        v_delete: vec![connected_spend],
    };
    let effects = apply_set_best_chain_mempool_effects(
        &mut pool,
        std::slice::from_mut(&mut wallet),
        &view,
        &outcome,
        Some(1),
        false,
    );

    // Resurrected spend accepted; conflicting spend rejected (already-spent
    // in pool) and removed recursively (no-op).
    assert_eq!(effects.accepted, vec![resurrect_spend.hash()]);
    assert_eq!(effects.rejected, vec![resurrect_conflict.hash()]);
    assert!(pool.exists(&resurrect_spend.hash()));
    // Coinstake: disabled on owning wallet + erased from wallets.
    assert_eq!(effects.disabled_coinstakes, vec![coinstake.hash()]);
    assert_eq!(effects.erased_from_wallets, vec![coinstake.hash()]);
    assert!(!wallet.owned_txids.contains(&coinstake.hash()));
    assert!(wallet.disabled_txids.contains(&coinstake.hash()));
    // vDelete: connected spend's conflicts (pool_conflict + its child) gone.
    assert!(!pool.exists(&pool_conflict.hash()));
    assert!(!pool.exists(&pool_child.hash()));
}

#[test]
fn original_process_block_full_accept_add_index_disk_and_orphan_resolution() {
    use std::cell::RefCell;
    use std::collections::{BTreeMap, BTreeSet};

    use unify_rust_testing::chain::{
        accept_block, process_block, AcceptBlockOutput, ProcessBlockOutcome,
    };
    use unify_rust_testing::difficulty::N_TARGET_SPACING;
    use unify_rust_testing::disk_io::DiskBlockPos;
    use unify_rust_testing::proof_of_work::{get_compact, proof_of_work_limit_value};
    use unify_rust_testing::sqlite_disk_index::{
        add_to_block_index_with_disk_store, ReconstructedBlockIndex, SqliteDiskBlockIndexStore,
    };
    use unify_rust_testing::stake_modifier::BLOCK_STAKE_MODIFIER;

    let limit_bits = get_compact(&proof_of_work_limit_value());
    let fork = h(0);
    let mk = |prev: Hash32, nonce: u32, tag: u8| {
        let mut b = block(prev, nonce, tag);
        b.header.time = 60;
        b.header.bits = limit_bits;
        b.header.merkle_root = b.build_merkle_root();
        b
    };
    let mut a = mk(fork.clone(), 11, 1);
    a.header.time = 600; // retarget at height 1->2: actual timespan 600 == target, bits unchanged
    let mut b = mk(a.hash(), 12, 2);
    b.header.time = 1_200;
    let mut c = mk(b.hash(), 13, 3);
    c.header.time = 1_800;

    // Index map shared with accept closure via RefCell (process_block borrows
    // its own snapshot map for duplicate/prev checks).
    let mut snapshot = BTreeMap::new();
    let mut fork_idx = ReconstructedBlockIndex::placeholder(fork.clone());
    fork_idx.hash_block = fork.clone();
    fork_idx.n_height = 0;
    fork_idx.n_time = 0;
    fork_idx.n_bits = limit_bits;
    fork_idx.n_flags = BLOCK_STAKE_MODIFIER;
    snapshot.insert(fork.clone(), fork_idx);

    struct AcceptState {
        map: RefCell<BTreeMap<Hash32, ReconstructedBlockIndex>>,
        valid: RefCell<BTreeSet<Hash32>>,
        stake_seen: RefCell<BTreeSet<(OutPoint, u32)>>,
        store: RefCell<SqliteDiskBlockIndexStore>,
        next_pos: std::cell::Cell<u32>,
    }
    let mut initial = snapshot.clone();
    let state = RefCell::new(AcceptState {
        map: RefCell::new(std::mem::take(&mut initial)),
        valid: RefCell::new(BTreeSet::new()),
        stake_seen: RefCell::new(BTreeSet::new()),
        store: RefCell::new(SqliteDiskBlockIndexStore::open_in_memory().unwrap()),
        next_pos: std::cell::Cell::new(1000),
    });
    let mut pool = unify_rust_testing::chain::OrphanBlockPool::new();
    let stake_seen_main: BTreeSet<(OutPoint, u32)> = BTreeSet::new();

    let run = |pool: &mut unify_rust_testing::chain::OrphanBlockPool, blk: &Block| {
        process_block(
            pool,
            &snapshot,
            &stake_seen_main,
            blk,
            true,
            &fork,
            None,
            false,
            |blk: &Block| {
                unify_rust_testing::chain::check_block(blk, 100_000, false, true, false, None)
            },
            |blk: &Block| {
                let st = state.borrow();
                let out = {
                    let map_ref = st.map.borrow();
                    accept_block(
                        blk,
                        &map_ref,
                        100_000,
                        false,
                        true,
                        false,
                        None,
                        None,
                        false,
                        0,
                        N_TARGET_SPACING,
                        unify_rust_testing::checkpoint_message::CP_STRICT,
                        true,
                        None,
                    )?
                };
                let pos = DiskBlockPos::new(0, st.next_pos.get());
                st.next_pos.set(st.next_pos.get() + 500);
                let mut map_b = st.map.borrow_mut();
                let mut valid_b = st.valid.borrow_mut();
                let mut stake_b = st.stake_seen.borrow_mut();
                let mut store_b = st.store.borrow_mut();
                add_to_block_index_with_disk_store(
                    &mut map_b,
                    &mut valid_b,
                    &mut stake_b,
                    &mut store_b,
                    blk,
                    pos,
                    blk.get_pow_hash(),
                )
                .map_err(|e| unify_rust_testing::chain::ChainError::CheckBlock(format!("{e:?}")))?;
                let _ = out;
                Ok(AcceptBlockOutput {
                    n_height: map_b[&blk.hash()].n_height,
                    hash_proof: blk.get_pow_hash(),
                    str_misc_warning: None,
                })
            },
        )
    };

    // B and C orphaned first (A not yet in snapshot index).
    assert_eq!(run(&mut pool, &b), ProcessBlockOutcome::Orphaned);
    assert_eq!(run(&mut pool, &c), ProcessBlockOutcome::Orphaned);
    assert_eq!(pool.size(), 2);

    // A accepted; B and C resolved recursively through real AcceptBlock+AddToBlockIndex.
    let out = run(&mut pool, &a);
    assert_eq!(
        out,
        ProcessBlockOutcome::Accepted {
            resolved_orphans: vec![b.hash(), c.hash()]
        }
    );
    assert_eq!(pool.size(), 0);

    let st = state.borrow();
    let map_b = st.map.borrow();
    let valid_b = st.valid.borrow();
    let store_b = st.store.borrow();
    for blk in [&a, &b, &c] {
        assert!(map_b.contains_key(&blk.hash()));
        assert!(valid_b.contains(&blk.hash()));
        assert!(store_b.read_block_index(&blk.hash()).unwrap().is_some());
    }
    assert_eq!(map_b[&a.hash()].n_height, 1);
    assert_eq!(map_b[&b.hash()].n_height, 2);
    assert_eq!(map_b[&c.hash()].n_height, 3);
    assert_eq!(map_b[&c.hash()].pprev, Some(b.hash()));
}
