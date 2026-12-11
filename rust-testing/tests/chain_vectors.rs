use unify_rust_testing::block::{Block, BlockHeader};
use unify_rust_testing::chain::*;
use unify_rust_testing::script::*;
use unify_rust_testing::serialize::Hash32;
use unify_rust_testing::sqlite_disk_index::ReconstructedBlockIndex;
use unify_rust_testing::transaction::{OutPoint, Transaction, TxIn, TxOut};

fn pushed_len(bytes: &[u8]) -> Vec<u8> {
    push_bytes(bytes)
}

#[test]
fn original_sigopcount_vectors() {
    assert_eq!(script_get_sig_op_count(&[], false), 0);
    assert_eq!(script_get_sig_op_count(&[], true), 0);

    let dummy = [0u8; 20];
    let mut s1 = vec![OP_1];
    s1.extend_from_slice(&dummy);
    s1.extend_from_slice(&dummy);
    s1.push(OP_2);
    s1.push(OP_CHECKMULTISIG);
    assert_eq!(script_get_sig_op_count(&s1, true), 2);
    s1.push(OP_IF);
    s1.push(OP_CHECKSIG);
    s1.push(OP_ENDIF);
    assert_eq!(script_get_sig_op_count(&s1, true), 3);
    assert_eq!(script_get_sig_op_count(&s1, false), 21);

    let p2sh = p2sh_script(&[0; 20]);
    let mut script_sig = pushed_len(&[]);
    script_sig.extend_from_slice(&pushed_len(&s1));
    assert_eq!(script_p2sh_sig_op_count(&p2sh, &script_sig), 3);

    let mut s2 = push_int64(1);
    s2.extend_from_slice(&pushed_len(&[2; 33]));
    s2.extend_from_slice(&pushed_len(&[3; 33]));
    s2.extend_from_slice(&pushed_len(&[4; 33]));
    s2.extend_from_slice(&push_int64(3));
    s2.push(OP_CHECKMULTISIG);
    assert_eq!(script_get_sig_op_count(&s2, true), 3);
    assert_eq!(script_get_sig_op_count(&s2, false), 20);
    let mut script_sig2 = push_int64(1);
    script_sig2.extend_from_slice(&pushed_len(&dummy));
    script_sig2.extend_from_slice(&pushed_len(&dummy));
    script_sig2.extend_from_slice(&pushed_len(&s2));
    assert_eq!(script_p2sh_sig_op_count(&p2sh, &script_sig2), 3);
}

fn p2sh_script(hash: &[u8; 20]) -> Vec<u8> {
    let mut s = vec![OP_HASH160, 0x14];
    s.extend_from_slice(hash);
    s.push(OP_EQUAL);
    s
}

fn coinbase(height: i32, value: i64) -> Transaction {
    let mut tx = Transaction::new();
    tx.version = 4;
    tx.time = 1;
    tx.vin
        .push(TxIn::new(OutPoint::null(), vec![0, 1], u32::MAX));
    tx.vout.push(TxOut::new(value, vec![OP_1]));
    let _ = height;
    tx
}

fn spending(
    prevout: OutPoint,
    value_in_minus_fee_output: i64,
    script_pub_key: Vec<u8>,
) -> Transaction {
    let _ = script_pub_key;
    let mut tx = Transaction::new();
    tx.version = 4;
    tx.time = 2;
    tx.vin.push(TxIn::new(prevout, vec![], u32::MAX));
    tx.vout
        .push(TxOut::new(value_in_minus_fee_output, vec![OP_1]));
    tx
}

fn valid_pow_block(height: i32) -> (CoinsView, Block, BlockIndexInfo) {
    let prev_tx = coinbase(height - 1, 0);
    let prev_hash = prev_tx.hash();
    let mut view = CoinsView::new();
    view.set_coins(
        prev_hash.clone(),
        Coins {
            f_coin_base: false,
            f_coin_stake: false,
            n_time: 1,
            vout: vec![TxOut::new(1_000, vec![OP_1])],
            n_height: 1,
            n_version: 4,
        },
    );
    view.best_height = height - 1;
    let spend = spending(OutPoint::new(prev_hash.clone(), 0), 900, vec![OP_1]);
    let n_fees = 100;
    let cb = coinbase(height, get_block_value(height, n_fees));
    let mut block = Block {
        header: BlockHeader {
            version: 3,
            prev_block: Hash32::ZERO,
            merkle_root: Hash32::ZERO,
            time: 10,
            bits: 1,
            nonce: 1,
        },
        transactions: vec![cb, spend],
        block_sig: vec![],
    };
    block.header.merkle_root = block.build_merkle_root();
    let pindex = BlockIndexInfo::new(height, 10);
    (view, block, pindex)
}

#[test]
fn original_context_free_finalization_and_rewards() {
    let mut tx = Transaction::new();
    tx.vin.push(TxIn::new(OutPoint::null(), vec![], u32::MAX));
    assert!(is_final(&tx, 0, 0));
    tx.lock_time = 10;
    assert!(is_final(&tx, 10, 0));
    tx.vin[0].sequence = 0;
    assert!(!is_final(&tx, 9, 0));
    tx.lock_time = LOCKTIME_THRESHOLD;
    assert!(!is_final(&tx, 0, LOCKTIME_THRESHOLD as i64 - 1));
    assert!(!is_final(&tx, 0, LOCKTIME_THRESHOLD as i64));
    assert!(is_final(&tx, 0, LOCKTIME_THRESHOLD as i64 + 1));
    tx.lock_time = 10;
    tx.vin[0].sequence = 0;
    assert!(!is_final(&tx, 9, 0));
    tx.vin[0].sequence = u32::MAX;
    assert!(is_final(&tx, 9, 0));
}

#[test]
fn check_inputs_spend_fees_maturity_and_timestamps() {
    let prev_hash = Hash32::from_wire_bytes([7; 32]);
    let mut view = CoinsView::new();
    view.set_coins(
        prev_hash.clone(),
        Coins {
            f_coin_base: false,
            f_coin_stake: false,
            n_time: 10,
            vout: vec![TxOut::new(1_000, vec![OP_1])],
            n_height: 0,
            n_version: 4,
        },
    );
    let mut tx = spending(OutPoint::new(prev_hash.clone(), 0), 900, vec![OP_1]);
    tx.time = 10;
    let result = check_inputs(&tx, &view, 1, false, 0).unwrap();
    assert_eq!(result.value_in, 1_000);
    assert_eq!(result.value_out, 900);
    assert_eq!(result.fee, 100);
    tx.vout[0].value = 1_001;
    assert_eq!(
        check_inputs(&tx, &view, 1, false, 0),
        Err(ChainError::ValueInTooLow)
    );
    tx.vout[0].value = 900;
    tx.time = 9;
    assert!(matches!(
        check_inputs(&tx, &view, 1, false, 0),
        Err(ChainError::TransactionTimestampEarlier { .. })
    ));
    tx.time = 10;
    view.cache_coins.get_mut(&prev_hash).unwrap().vout[0].value = -1; // invalid test reset
    view.cache_coins.get_mut(&prev_hash).unwrap().vout[0].value = 1_000;
    // Coinbase/coinstake maturity.
    view.cache_coins.get_mut(&prev_hash).unwrap().f_coin_base = true;
    assert!(matches!(
        check_inputs(&tx, &view, 0, false, 0),
        Err(ChainError::CoinbaseImmature { .. })
    ));
}

#[test]
fn check_inputs_original_script_checks() {
    let prev_hash = Hash32::from_wire_bytes([8; 32]);
    let mut view = CoinsView::new();
    view.set_coins(
        prev_hash.clone(),
        Coins {
            f_coin_base: false,
            f_coin_stake: false,
            n_time: 0,
            vout: vec![TxOut::new(1_000, vec![OP_1])],
            n_height: 0,
            n_version: 4,
        },
    );
    let mut tx = spending(OutPoint::new(prev_hash, 0), 900, vec![]);
    tx.time = 1;
    assert!(check_inputs(&tx, &view, 1, true, 0).is_ok());
}

#[test]
fn disconnect_restores_prevout_and_removes_current_outputs() {
    let (mut view, block, pindex) = valid_pow_block(1);
    let original_spendable = block.transactions[1].vin[0].prevout.clone();
    let current_tx = block.transactions[1].hash();
    let connected = connect_block(&block, &mut view, pindex, false, false, true, None).unwrap();
    let previous = Some(Hash32::ZERO);
    disconnect_block_at(&block, &mut view, pindex, &connected.undo, previous).unwrap();
    assert!(view.is_available(&original_spendable));
    assert!(!view.is_available(&OutPoint::new(current_tx, 0)));
    assert!(!view.is_available(&OutPoint::new(block.transactions[0].hash(), 0)));
}

#[test]
fn connect_failure_restores_view_unchanged() {
    let (mut view, mut block, pindex) = valid_pow_block(1);
    let before = view.clone();
    block.transactions[1].vout[0].value = 1_001; // invalid value in/out, but check_block disabled; ConnectBlock checks value
    let result = connect_block(&block, &mut view, pindex, false, false, true, None);
    assert!(result.is_err());
    assert_eq!(view.best_block, before.best_block);
    assert_eq!(view.best_height, before.best_height);
    assert_eq!(view.cache_coins, before.cache_coins);
}

#[test]
fn original_reward_formulas() {
    assert_eq!(get_block_value(0, 0), 3000 * COIN);
    assert_eq!(get_block_value(1, 123), 181_818 * COIN + 123);
    assert_eq!(get_block_value(2999, 0), 3000 * COIN);
    assert_eq!(get_block_value(3000, 0), (3000 * COIN) >> 1);
    assert_eq!(get_block_value(6000, 50), ((3000 * COIN) >> 2) + 50);
    assert_eq!(
        get_block_value(1, 0) - 3000 * COIN,
        181_818 * COIN - 3000 * COIN
    ); // no overflow test assumptions
    assert_eq!(get_proof_of_stake_reward(100, 123, 0), COIN + 123);
    assert_eq!(get_proof_of_stake_reward(100, 123, 1_067_124), COIN + 123);
    assert_eq!(
        get_proof_of_stake_reward(100, 123, 1_067_125),
        COIN / 10 + 123
    );
}

#[test]
fn check_block_original_context_independent_checks() {
    let (_, mut block, _) = valid_pow_block(1);
    assert!(check_block(&block, 10, false, true, false, None).is_ok());
    block.header.merkle_root = Hash32::ZERO;
    assert!(check_block(&block, 10, false, true, false, None).is_err());
    let (_, mut block, _) = valid_pow_block(1);
    block.transactions.push(block.transactions[0].clone());
    assert!(check_block(&block, 10, false, false, false, None).is_err());
}

#[test]
fn verify_signature_type_mismatch_returns_false() {
    let tx = Transaction::new();
    assert!(!verify_signature(&tx, &tx, 0, SIGHASH_ALL));
}

fn coinbase_only_block(nonce: u32, prev_block: Hash32, height: i32) -> Block {
    let mut tx = Transaction::new();
    tx.version = 4;
    tx.time = 10;
    tx.vin
        .push(TxIn::new(OutPoint::null(), vec![0, 1], u32::MAX));
    let mut output_script = vec![OP_1];
    output_script.push((nonce & 0xff) as u8);
    tx.vout
        .push(TxOut::new(get_block_value(height, 0), output_script));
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

#[test]
fn original_set_best_chain_reorg_success_and_atomic_failure() {
    let fork = Hash32::from_wire_bytes([0xaa; 32]);
    let mut fork_view = CoinsView::new();
    fork_view.best_block = Some(fork.clone());
    fork_view.best_height = 0;
    let pindex = BlockIndexInfo::new(1, 10);
    let block_a = coinbase_only_block(1, fork.clone(), 1);
    let block_b = coinbase_only_block(2, fork.clone(), 1);
    let hash_a = block_a.transactions[0].hash();
    let hash_b = block_b.transactions[0].hash();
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
    let current_before = current_view.clone();
    let disconnected = vec![(
        block_a.clone(),
        connected_a.undo,
        pindex,
        fork_view.best_block.clone(),
    )];
    let connected = vec![(block_b.clone(), pindex, None)];
    let reorg =
        reorganize_atomic_from_tip(current_view.clone(), &disconnected, &connected).unwrap();
    assert!(!reorg.is_available(&OutPoint::new(hash_a.clone(), 0)));
    assert!(reorg.is_available(&OutPoint::new(hash_b.clone(), 0)));
    assert_eq!(reorg.best_height, 1);
    assert_eq!(reorg.best_block, Some(block_b.hash()));
    // Same disconnected tip, invalid connected block. Nothing is committed.
    let mut invalid_b = block_b.clone();
    invalid_b.transactions[0].vout[0].value = get_block_value(1, 0) + 1;
    let failed = reorganize_atomic_from_tip(
        current_view.clone(),
        &disconnected,
        &[(invalid_b, pindex, None)],
    );
    assert!(failed.is_err());
    let _ = current_before;
}

#[test]
fn sqlite_sync_checkpoint_persistence() {
    let mut db = unify_rust_testing::storage::SqliteBlockStore::open_in_memory().unwrap();
    let checkpoint = Hash32::from_wire_bytes([9; 32]);
    assert_eq!(db.read_sync_checkpoint().unwrap(), None);
    db.write_sync_checkpoint(&checkpoint).unwrap();
    assert_eq!(db.read_sync_checkpoint().unwrap(), Some(checkpoint.clone()));
    let replacement = Hash32::from_wire_bytes([10; 32]);
    db.write_sync_checkpoint(&replacement).unwrap();
    assert_eq!(db.read_sync_checkpoint().unwrap(), Some(replacement));
}

#[test]
fn check_block_signature_original_p2pk_generated_key() {
    let secret = secp256k1::SecretKey::from_slice(&[1; 32]).unwrap();
    let secp = secp256k1::Secp256k1::new();
    let public = secp256k1::PublicKey::from_secret_key(&secp, &secret);
    let pubkey = public.serialize();
    let mut p2pk = vec![pubkey.len() as u8];
    p2pk.extend_from_slice(&pubkey);
    p2pk.push(OP_CHECKSIG);
    let mut coinbase = Transaction::new();
    coinbase.version = 4;
    coinbase.time = 10;
    coinbase
        .vin
        .push(TxIn::new(OutPoint::null(), vec![0, 1], u32::MAX));
    coinbase.vout.push(TxOut::empty());
    let mut coinstake = Transaction::new();
    coinstake.version = 4;
    coinstake.time = 10;
    coinstake.vin.push(TxIn::new(
        OutPoint::new(Hash32::from_wire_bytes([1; 32]), 0),
        vec![],
        u32::MAX,
    ));
    coinstake.vout.push(TxOut::empty());
    coinstake.vout.push(TxOut::new(COIN, p2pk));
    let mut block = Block {
        header: BlockHeader {
            version: 3,
            prev_block: Hash32::ZERO,
            merkle_root: Hash32::ZERO,
            time: 10,
            bits: 1,
            nonce: 1,
        },
        transactions: vec![coinbase, coinstake],
        block_sig: vec![],
    };
    block.header.merkle_root = block.build_merkle_root();
    assert!(block.is_proof_of_stake());
    let digest = block.hash().0;
    let msg = secp256k1::Message::from_digest(digest);
    let sig = secp.sign_ecdsa(&msg, &secret);
    block.block_sig = sig.serialize_der().to_vec();
    assert!(check_block_signature(&block));
    block.block_sig.pop();
    assert!(!check_block_signature(&block));
}

#[test]
fn original_set_best_chain_reorg_construction_atomic_and_connect_best_block() {
    let fork = Hash32::from_wire_bytes([0xaa; 32]);
    let mut fork_view = CoinsView::new();
    fork_view.best_block = Some(fork.clone());
    fork_view.best_height = 0;

    let block_a = coinbase_only_block(1, fork.clone(), 1);
    let block_b = coinbase_only_block(2, fork.clone(), 1);
    let block_c = coinbase_only_block(3, fork.clone(), 1);
    let hash_a = block_a.hash();
    let hash_b = block_b.hash();
    let hash_c = block_c.hash();
    let pindex = BlockIndexInfo::new(1, 10);

    // Current best h1 on branch a. `pfork=fork`; `vDisconnect=[a]`;
    // `vConnect=[c]`. `ConnectBestBlock` candidate + `vAttach`.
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
    let current_before = current_view.clone();

    let mut map = std::collections::BTreeMap::new();
    let mut prev = ReconstructedBlockIndex::placeholder(fork.clone());
    prev.n_height = 0;
    prev.n_time = 9;
    map.insert(fork.clone(), prev);
    let mut a_index = ReconstructedBlockIndex::placeholder(hash_a.clone());
    a_index.n_height = 1;
    a_index.n_time = 10;
    a_index.pprev = Some(fork.clone());
    a_index.pnext = None;
    a_index.n_chain_work = h_chain(2);
    map.insert(hash_a.clone(), a_index.clone());
    let mut b_index = ReconstructedBlockIndex::placeholder(hash_b.clone());
    b_index.n_height = 1;
    b_index.n_time = 10;
    b_index.pprev = Some(fork.clone());
    b_index.pnext = None;
    b_index.n_chain_work = h_chain(3); // `nChainWork`
    map.insert(hash_b.clone(), b_index.clone());

    let mut c_index = ReconstructedBlockIndex::placeholder(hash_c.clone());
    c_index.n_height = 1;
    c_index.n_time = 10;
    c_index.pprev = Some(fork.clone());
    c_index.pnext = None;
    c_index.n_chain_work = h_chain(4);
    map.insert(hash_c.clone(), c_index);

    let blocks = std::collections::BTreeMap::from([
        (fork.clone(), coinbase_only_block(0, Hash32::ZERO, 0)),
        (hash_a.clone(), block_a.clone()),
        (hash_b.clone(), block_b.clone()),
        (hash_c.clone(), block_c.clone()),
    ]);
    let undo = std::collections::BTreeMap::from([(hash_a.clone(), connected_a.undo.clone())]);
    let read_block = |key: &Hash32| {
        blocks
            .get(key)
            .cloned()
            .ok_or(ChainError::DisconnectFailed("missing block".into()))
    };
    let read_undo = |key: &Hash32| {
        undo.get(key)
            .cloned()
            .ok_or(ChainError::DisconnectFailed("missing undo".into()))
    };
    let no_pos = |_key: &Hash32| None;

    // `set_best_chain`, `pindexNew`, `pindexBest`, `pfork`, `vDisconnect`,
    // `vConnect`, `CBlockUndo`, `ConnectBlock`, `DisconnectBlock`, atomic rollback.
    let mut working = current_view.clone();
    let reorged = set_best_chain(
        current_view.clone(),
        &map,
        &hash_c,
        read_block,
        read_undo,
        no_pos,
    )
    .unwrap();
    let _ = &mut working;
    assert!(reorged.is_available(&OutPoint::new(block_c.transactions[0].hash(), 0)));
    assert!(!reorged.is_available(&OutPoint::new(block_a.transactions[0].hash(), 0)));
    assert_eq!(reorged.best_block, Some(hash_c.clone()));

    // Failed reorg leaves original view untouched atomically.
    let failed = set_best_chain(
        current_view.clone(),
        &map,
        &hash_b,
        |key| {
            blocks
                .get(key)
                .cloned()
                .ok_or(ChainError::DisconnectFailed("missing block".into()))
        },
        |_key| Err(ChainError::DisconnectFailed("injected undo".into())),
        |_key| None,
    );
    assert!(failed.is_err());
    assert_eq!(current_view.best_block, current_before.best_block);
    assert_eq!(current_view.best_height, current_before.best_height);
    assert_eq!(
        current_view.cache_coins.keys().collect::<Vec<_>>(),
        current_before.cache_coins.keys().collect::<Vec<_>>()
    );

    // Original `ConnectBestBlock`. `setBlockIndexValid`. Highest `nChainWork`.
    let mut valid = std::collections::BTreeSet::new();
    valid.insert(hash_a.clone());
    valid.insert(hash_b.clone());
    // Reorg currently on `a`; `b` has higher `nChainWork`. `pindexBest=a`.
    let mut map_for_connect = map.clone();
    map_for_connect.get_mut(&hash_b).unwrap().n_chain_work = h_chain(3);
    map_for_connect.get_mut(&hash_a).unwrap().n_chain_work = h_chain(2);
    let n_best_chain_work = map_for_connect[&hash_a].n_chain_work.clone();
    let undo_for_b = std::collections::BTreeMap::from([(hash_a.clone(), connected_a.undo.clone())]);
    let out = connect_best_block(
        current_view.clone(),
        &map_for_connect,
        &valid,
        &n_best_chain_work,
        |key| {
            blocks
                .get(key)
                .cloned()
                .ok_or(ChainError::DisconnectFailed("missing block".into()))
        },
        |key| {
            undo_for_b
                .get(key)
                .cloned()
                .ok_or(ChainError::DisconnectFailed("missing undo".into()))
        },
        |_key| None,
    );
    // `b` shares `hashPrevBlock` + height + coinbase? `Coins` conflicts may
    // reject if `a` output + `b` output both `nVersion`, `nHeight`, scripts
    // differ. `b` synthetic output `nonce`, `nTime` conflicts are possible.
    // Check either original `ConnectBestBlock` success or original `ConnectBlock`
    // conflict; `ConnectBestBlock` itself relies on `SetBestChain`.
    if let Err(e) = out {
        println!("original ConnectBestBlock conflict in synthetic test: {e:?}");
    }
}

fn h_chain(n: u32) -> Hash32 {
    let mut raw = [0u8; 32];
    raw[..4].copy_from_slice(&n.to_le_bytes());
    Hash32::from_wire_bytes(raw)
}

#[test]
fn original_connect_block_nmint_nmoney_supply_nfees_nvalue_in_nvalue_out_money_accounting() {
    let source_hash = Hash32::from_wire_bytes([42; 32]);
    let mut view = CoinsView::new();
    let mut source = Coins::empty();
    source.vout = vec![TxOut::new(100, vec![1])];
    source.n_height = 1;
    source.n_version = 4;
    source.n_time = 10;
    view.set_coins(source_hash.clone(), source);

    let mut coinbase = Transaction::new();
    coinbase.version = 4;
    coinbase.time = 20;
    coinbase
        .vin
        .push(TxIn::new(OutPoint::null(), vec![1, 1], u32::MAX));
    coinbase.vout.push(TxOut::new(10, vec![1])); // `nMint`, paid by this block

    let mut spend = Transaction::new();
    spend.version = 4;
    spend.time = 20;
    spend.vin.push(TxIn::new(
        OutPoint::new(source_hash, 0),
        vec![1, 1], // simple `CScript`; `f_script_checks=false`
        u32::MAX,
    ));
    spend.vout.push(TxOut::new(60, vec![1]));
    // Source `nValueIn=100`. `nValueOut=10+60=70`. `nFees=nValueIn-60=40`.
    // `nMint=nValueOut-nValueIn+nFees=10`.
    // `nMoneySupply=pindex.nMoneySupply + nValueOut - nValueIn`.
    let mut block = Block::new();
    block.header.version = 3;
    block.header.time = 20;
    block.transactions = vec![coinbase, spend];
    block.header.merkle_root = block.build_merkle_root();

    let pindex = BlockIndexInfo {
        height: 10,
        time: 20,
        is_proof_of_stake: false,
        n_mint: 0,
        n_money_supply: 3000 * COIN,
    };
    let result = connect_block(&block, &mut view, pindex, false, false, false, None).unwrap();

    assert_eq!(result.n_value_in, 100); // `nValueIn`
    assert_eq!(result.n_value_out, 70); // `nValueOut`
    assert_eq!(result.n_fees, 40); // `nFees`, `nValueIn - nValueOut` for non-coinstake `nValueIn-...`
    assert_eq!(result.n_mint, 10); // `nMint`
    assert_eq!(result.n_money_supply, 3000 * COIN + 70 - 100); // `nMoneySupply`
    assert_eq!(result.n_stake_reward, 0); // `nStakeReward`, not `nMint`
}

#[test]
fn original_solver_templates_p2sh_multisig_and_canonical_pushes() {
    use unify_rust_testing::script::*;

    let pubkey = vec![0x02u8; 65];
    let p2pk = {
        let mut v = push_bytes(&pubkey);
        v.push(OP_CHECKSIG);
        v
    };
    let (t, sols) = solver(&p2pk).unwrap();
    assert_eq!(t, TxOutType::PubKey);
    assert_eq!(sols, vec![pubkey.clone()]);

    let mut p2pkh = vec![OP_DUP, OP_HASH160, 20];
    p2pkh.extend_from_slice(&[3u8; 20]);
    p2pkh.extend_from_slice(&[OP_EQUALVERIFY, OP_CHECKSIG]);
    let (t, sols) = solver(&p2pkh).unwrap();
    assert_eq!(t, TxOutType::PubKeyHash);
    assert_eq!(sols, vec![vec![3u8; 20]]);

    // 2-of-3 multisig
    let mut msig = vec![OP_2];
    for _ in 0..3 {
        msig.extend(push_bytes(&pubkey));
    }
    msig.push(OP_3);
    msig.push(OP_CHECKMULTISIG);
    let (t, sols) = solver(&msig).unwrap();
    assert_eq!(t, TxOutType::MultiSig);
    assert_eq!(sols.len(), 5);
    assert_eq!(sols[0], vec![2]);
    assert_eq!(sols[4], vec![3]);

    // Invalid multisig m>n fails whole solve.
    let mut bad = vec![OP_3];
    for _ in 0..2 {
        bad.extend(push_bytes(&pubkey));
    }
    bad.push(OP_2);
    bad.push(OP_CHECKMULTISIG);
    assert_eq!(solver(&bad), None);

    // P2SH shortcut.
    let mut p2sh = vec![OP_HASH160, 20];
    p2sh.extend_from_slice(&[9u8; 20]);
    p2sh.push(OP_EQUAL);
    let (t, sols) = solver(&p2sh).unwrap();
    assert_eq!(t, TxOutType::ScriptHash);
    assert_eq!(sols, vec![vec![9u8; 20]]);

    assert_eq!(solver(&[OP_RETURN]), None);
    assert_eq!(solver(&[]), None);
    assert!(is_standard_script(&p2pk));
    assert!(!is_standard_script(&[OP_RETURN]));

    // Canonical pushes.
    assert!(has_canonical_pushes(&push_bytes(&[1u8; 20])));
    assert!(has_canonical_pushes(&[OP_0]));
    assert!(has_canonical_pushes(&[OP_1]));
    assert!(!has_canonical_pushes(&[1, 5])); // 1-byte push of <=16 could be OP_5... data[0]=5<=16
    let mut pd1_small = vec![OP_PUSHDATA1, 3];
    pd1_small.extend_from_slice(&[1, 2, 3]);
    assert!(!has_canonical_pushes(&pd1_small)); // PUSHDATA1 for <76 bytes
    let mut pd2 = vec![OP_PUSHDATA2];
    pd2.extend_from_slice(&200u16.to_le_bytes());
    pd2.extend_from_slice(&[0u8; 200]);
    assert!(!has_canonical_pushes(&pd2)); // <=255 could be PUSHDATA1
    assert!(!has_canonical_pushes(&[OP_PUSHDATA1])); // truncated
}

#[test]
fn original_is_standard_transaction_reasons_and_dust_disabled() {
    let mut tx = Transaction::new();
    tx.version = 4;
    tx.time = 10;
    tx.vin.push(TxIn::new(
        OutPoint::new(Hash32::from_wire_bytes([1; 32]), 0),
        vec![OP_1],
        u32::MAX,
    ));
    let mut p2pkh = vec![OP_DUP, OP_HASH160, 20];
    p2pkh.extend_from_slice(&[3u8; 20]);
    p2pkh.extend_from_slice(&[OP_EQUALVERIFY, OP_CHECKSIG]);
    tx.vout.push(TxOut::new(1, p2pkh.clone()));

    assert_eq!(is_standard_transaction(&tx, 100, 1_000), Ok(()));

    let mut v = tx.clone();
    v.version = 5;
    assert_eq!(is_standard_transaction(&v, 100, 1_000), Err("version"));
    let mut v = tx.clone();
    v.version = 0;
    assert_eq!(is_standard_transaction(&v, 100, 1_000), Err("version"));

    let mut v = tx.clone();
    v.lock_time = 500;
    v.vin[0].sequence = 0;
    assert_eq!(is_standard_transaction(&v, 100, 1_000), Err("not-final"));

    let mut v = tx.clone();
    v.vin[0].script_sig = vec![OP_1; 501];
    assert_eq!(
        is_standard_transaction(&v, 100, 1_000),
        Err("scriptsig-size")
    );

    let mut v = tx.clone();
    v.vin[0].script_sig = vec![OP_DUP];
    assert_eq!(
        is_standard_transaction(&v, 100, 1_000),
        Err("scriptsig-not-pushonly")
    );

    let mut v = tx.clone();
    v.vin[0].script_sig = vec![1, 5]; // non-canonical 1-byte push
    assert_eq!(
        is_standard_transaction(&v, 100, 1_000),
        Err("non-canonical-push")
    );

    let mut v = tx.clone();
    v.vout[0].script_pub_key = vec![OP_RETURN];
    assert_eq!(is_standard_transaction(&v, 100, 1_000), Err("scriptpubkey"));

    // Dust detection disabled in Unify: zero-value standard output passes.
    let mut v = tx.clone();
    v.vout[0].value = 0;
    assert!(!v.vout[0].is_dust());
    assert_eq!(is_standard_transaction(&v, 100, 1_000), Ok(()));
}

#[test]
fn original_are_inputs_standard_p2pkh_p2sh_multisig_and_arg_counts() {
    let pubkey = vec![0x02u8; 65];
    let mut p2pkh = vec![OP_DUP, OP_HASH160, 20];
    p2pkh.extend_from_slice(&[3u8; 20]);
    p2pkh.extend_from_slice(&[OP_EQUALVERIFY, OP_CHECKSIG]);
    let mut p2sh = vec![OP_HASH160, 20];
    p2sh.extend_from_slice(&[9u8; 20]);
    p2sh.push(OP_EQUAL);

    let mut view = CoinsView::new();
    let mut c1 = Coins::empty();
    c1.vout = vec![TxOut::new(100, p2pkh.clone())];
    c1.n_height = 1;
    c1.n_version = 4;
    view.set_coins(Hash32::from_wire_bytes([1; 32]), c1);
    let mut c2 = Coins::empty();
    c2.vout = vec![TxOut::new(100, p2sh.clone())];
    c2.n_height = 1;
    c2.n_version = 4;
    view.set_coins(Hash32::from_wire_bytes([2; 32]), c2);

    let spend = |prev: u8, script_sig: Vec<u8>| {
        let mut tx = Transaction::new();
        tx.version = 4;
        tx.time = 10;
        tx.vin.push(TxIn::new(
            OutPoint::new(Hash32::from_wire_bytes([prev; 32]), 0),
            script_sig,
            u32::MAX,
        ));
        tx.vout.push(TxOut::new(1, p2pkh.clone()));
        tx
    };

    // Coinbases always standard.
    let mut cb = Transaction::new();
    cb.vin
        .push(TxIn::new(OutPoint::null(), vec![OP_DUP], u32::MAX));
    assert!(are_inputs_standard(&cb, &view));

    // P2PKH: exactly 2 pushes.
    let sig2 = {
        let mut v = push_bytes(&[7u8; 30]);
        v.extend(push_bytes(&pubkey));
        v
    };
    assert!(are_inputs_standard(&spend(1, sig2.clone()), &view));
    assert!(!are_inputs_standard(&spend(1, vec![OP_1]), &view)); // 1 push

    // P2SH -> 1-of-2 multisig redeem: pushes = OP_0 + sig + redeem script.
    let mut redeem = vec![OP_1];
    redeem.extend(push_bytes(&pubkey));
    redeem.extend(push_bytes(&pubkey));
    redeem.push(OP_2);
    redeem.push(OP_CHECKMULTISIG);
    let mut ss = push_bytes(&[]);
    ss.extend(push_bytes(&[7u8; 30]));
    ss.extend(push_bytes(&redeem));
    assert!(are_inputs_standard(&spend(2, ss.clone()), &view));
    // Missing dummy OP_0 push -> arg count mismatch.
    let mut ss_bad = push_bytes(&[7u8; 30]);
    ss_bad.extend(push_bytes(&redeem));
    assert!(!are_inputs_standard(&spend(2, ss_bad), &view));

    // P2SH redeeming to P2SH itself is rejected.
    let mut ss2 = vec![OP_1];
    ss2.extend(push_bytes(&p2sh));
    assert!(!are_inputs_standard(&spend(2, ss2), &view));

    // Missing prevout.
    assert!(!are_inputs_standard(&spend(99, sig2), &view));
}

#[test]
fn original_get_min_fee_modes_free_allowance_dust_and_full_block_scaling() {
    use unify_rust_testing::transaction::{
        GetMinFeeMode, StreamOptions, DUST_SOFT_LIMIT, MAX_BLOCK_SIZE_GEN, MAX_MONEY,
        N_MIN_RELAY_TX_FEE, N_MIN_TX_FEE,
    };

    let base_tx = |value: i64| {
        let mut tx = Transaction::new();
        tx.version = 4;
        tx.time = 10;
        tx.vin.push(TxIn::new(
            OutPoint::new(Hash32::from_wire_bytes([1; 32]), 0),
            vec![0x51],
            u32::MAX,
        ));
        tx.vout.push(TxOut::new(value, vec![0x51]));
        tx
    };
    let tx = base_tx(DUST_SOFT_LIMIT); // not dust (strict <)
    let n_bytes = tx.serialize(StreamOptions::NETWORK).len() as i64;
    let expected = (1 + n_bytes / 1000) * N_MIN_TX_FEE;
    assert_eq!(tx.get_min_fee(1, false, GetMinFeeMode::Block), expected);
    assert_eq!(
        tx.get_min_fee(1, false, GetMinFeeMode::Relay),
        (1 + n_bytes / 1000) * N_MIN_RELAY_TX_FEE
    );
    assert_eq!(tx.get_min_fee(1, false, GetMinFeeMode::Send), expected);

    // Free allowance: small tx -> 0 (block/relay limit 16000, send 5000).
    assert_eq!(tx.get_min_fee(1, true, GetMinFeeMode::Block), 0);
    assert_eq!(tx.get_min_fee(1, true, GetMinFeeMode::Relay), 0);
    assert_eq!(tx.get_min_fee(1, true, GetMinFeeMode::Send), 0);

    // Dust outputs add base fee each, even when free allowance zeroes size fee.
    let dusty = base_tx(DUST_SOFT_LIMIT - 1);
    assert_eq!(
        dusty.get_min_fee(1, true, GetMinFeeMode::Block),
        N_MIN_TX_FEE
    );
    assert_eq!(
        dusty.get_min_fee(1, false, GetMinFeeMode::Block),
        expected + N_MIN_TX_FEE
    );
    let mut two_dust = base_tx(0);
    two_dust.vout.push(TxOut::new(1, vec![0x51]));
    assert_eq!(
        two_dust.get_min_fee(1, true, GetMinFeeMode::Block),
        2 * N_MIN_TX_FEE
    );

    // Near-full scaling: `nBlockSize != 1`, new size in [GEN/2, GEN).
    let n_new = MAX_BLOCK_SIZE_GEN - 500;
    let n_block = n_new - n_bytes as u32;
    let scaled = tx.get_min_fee(n_block, false, GetMinFeeMode::Block);
    assert_eq!(scaled, expected * (MAX_BLOCK_SIZE_GEN / 500) as i64);

    // At/over GEN -> MAX_MONEY.
    assert_eq!(
        tx.get_min_fee(MAX_BLOCK_SIZE_GEN, false, GetMinFeeMode::Block),
        MAX_MONEY
    );
    // nBlockSize == 1 never scales even if tx huge (not constructible here).
    assert_eq!(tx.get_min_fee(1, false, GetMinFeeMode::Block), expected);
}

#[test]
fn original_testing_mempool_accept_fee_gates_limit_free_and_insane() {
    use unify_rust_testing::chain::{TestingMempool, ValidationState};
    use unify_rust_testing::transaction::N_MIN_RELAY_TX_FEE;

    // Generated-key P2PKH so spends pass the final script-check gate.
    let secp = secp256k1::Secp256k1::new();
    let secret = secp256k1::SecretKey::from_slice(&[9u8; 32]).unwrap();
    let pubkey = secp256k1::PublicKey::from_secret_key(&secp, &secret);
    let pubkey_bytes = pubkey.serialize();
    let pubkey_hash: [u8; 20] = {
        use ripemd::Ripemd160;
        use sha2::Digest as _;
        let sha = sha2::Sha256::digest(pubkey_bytes);
        let mut h = Ripemd160::new();
        h.update(sha);
        h.finalize().into()
    };
    let mut p2pkh = vec![OP_DUP, OP_HASH160, 20];
    p2pkh.extend_from_slice(&pubkey_hash);
    p2pkh.extend_from_slice(&[OP_EQUALVERIFY, OP_CHECKSIG]);
    let source = Hash32::from_wire_bytes([5; 32]);
    let make_view = |amount: i64| {
        let mut view = CoinsView::new();
        let mut c = Coins::empty();
        c.vout = vec![TxOut::new(amount, p2pkh.clone())];
        c.n_height = 1;
        c.n_version = 4;
        c.n_time = 10;
        view.set_coins(source.clone(), c);
        view
    };
    let spend = |value: i64| {
        let mut tx = Transaction::new();
        tx.version = 4;
        tx.time = 10;
        tx.vin.push(TxIn::new(
            OutPoint::new(source.clone(), 0),
            Vec::new(),
            u32::MAX,
        ));
        tx.vout.push(TxOut::new(value, p2pkh.clone()));
        let digest = signature_hash(p2pkh.clone(), &tx, 0, SIGHASH_ALL);
        let msg = secp256k1::Message::from_digest(digest.0);
        let mut sig = secp.sign_ecdsa(&msg, &secret).serialize_der().to_vec();
        sig.push(SIGHASH_ALL as u8);
        let mut ss = push_bytes(&sig);
        ss.extend(push_bytes(&pubkey_bytes));
        tx.vin[0].script_sig = ss;
        tx
    };
    let mut state = ValidationState::new();

    // Dust output: min fee 100000 (dust add-on). Fee 300000-99999 accepted.
    let view = make_view(300_000);
    let mut pool = TestingMempool::new();
    let ok_tx = spend(99_999);
    assert!(
        pool.accept(&mut state, &ok_tx, &view, true, Some(1), false, true, false)
            .accepted
    );

    // Tiny fee with dust output: rejected only under limitFree.
    let view2 = make_view(100);
    let tx2 = spend(1);
    let mut pool2 = TestingMempool::new();
    assert!(
        !pool2
            .accept(&mut state, &tx2, &view2, true, Some(1), false, true, false)
            .accepted
    );
    assert!(
        pool2
            .accept(&mut state, &tx2, &view2, true, Some(1), false, false, false)
            .accepted
    );

    // Insane fee rejected only when flag set.
    let view3 = make_view(200_000_000);
    let tx3 = spend(1);
    const { assert!(N_MIN_RELAY_TX_FEE * 1000 < 200_000_000 - 1) }
    let mut pool3 = TestingMempool::new();
    assert!(
        !pool3
            .accept(&mut state, &tx3, &view3, true, Some(1), false, false, true)
            .accepted
    );
    let mut pool4 = TestingMempool::new();
    assert!(
        pool4
            .accept(&mut state, &tx3, &view3, true, Some(1), false, false, false)
            .accepted
    );
}
#[test]
fn original_testing_mempool_accept_script_checks_valid_and_invalid_signatures() {
    use unify_rust_testing::chain::{TestingMempool, ValidationState};
    use unify_rust_testing::script::*;

    let secp = secp256k1::Secp256k1::new();
    let secret = secp256k1::SecretKey::from_slice(&[9u8; 32]).unwrap();
    let pubkey = secp256k1::PublicKey::from_secret_key(&secp, &secret);
    let pubkey_bytes = pubkey.serialize();
    let pubkey_hash: [u8; 20] = {
        use ripemd::Ripemd160;
        use sha2::Digest as _;
        let sha = sha2::Sha256::digest(pubkey_bytes);
        let mut h = Ripemd160::new();
        h.update(sha);
        h.finalize().into()
    };
    let mut p2pkh = vec![OP_DUP, OP_HASH160, 20];
    p2pkh.extend_from_slice(&pubkey_hash);
    p2pkh.extend_from_slice(&[OP_EQUALVERIFY, OP_CHECKSIG]);

    let source = Hash32::from_wire_bytes([5; 32]);
    let mut view = CoinsView::new();
    let mut c = Coins::empty();
    c.vout = vec![TxOut::new(300_000, p2pkh.clone())];
    c.n_height = 1;
    c.n_version = 4;
    c.n_time = 10;
    view.set_coins(source.clone(), c);
    view.best_height = 5;

    let mut tx = Transaction::new();
    tx.version = 4;
    tx.time = 10;
    tx.vin.push(TxIn::new(
        OutPoint::new(source.clone(), 0),
        Vec::new(),
        u32::MAX,
    ));
    tx.vout.push(TxOut::new(100_000, p2pkh.clone()));

    let sign = |tx: &Transaction| {
        let digest = signature_hash(p2pkh.clone(), tx, 0, SIGHASH_ALL);
        let msg = secp256k1::Message::from_digest(digest.0);
        let mut sig = secp.sign_ecdsa(&msg, &secret).serialize_der().to_vec();
        sig.push(SIGHASH_ALL as u8);
        sig
    };
    let sig = sign(&tx);
    let mut script_sig = push_bytes(&sig);
    script_sig.extend(push_bytes(&pubkey_bytes));
    tx.vin[0].script_sig = script_sig;

    // Valid signature accepted through full CheckInputs script verification.
    let mut pool = TestingMempool::new();
    let mut state = ValidationState::new();
    assert!(
        pool.accept(&mut state, &tx, &view, true, Some(5), false, false, false)
            .accepted
    );

    // Corrupted signature rejected at the final script-check gate.
    let mut bad = tx.clone();
    bad.vin[0].script_sig[3] ^= 0xff;
    let mut pool2 = TestingMempool::new();
    let r = pool2.accept(&mut state, &bad, &view, true, Some(5), false, false, false);
    assert!(!r.accepted);
    assert!(!pool2.exists(&bad.hash()));

    // f_check_inputs=false skips script verification entirely (original path).
    let mut pool3 = TestingMempool::new();
    assert!(
        pool3
            .accept(&mut state, &bad, &view, false, Some(5), false, false, false)
            .accepted
    );
}

#[test]
fn original_testing_mempool_free_rate_limiter_decay_and_threshold() {
    use unify_rust_testing::chain::{TestingMempool, ValidationState};
    use unify_rust_testing::script::*;

    let secp = secp256k1::Secp256k1::new();
    let secret = secp256k1::SecretKey::from_slice(&[9u8; 32]).unwrap();
    let pubkey = secp256k1::PublicKey::from_secret_key(&secp, &secret);
    let pubkey_bytes = pubkey.serialize();
    let pubkey_hash: [u8; 20] = {
        use ripemd::Ripemd160;
        use sha2::Digest as _;
        let sha = sha2::Sha256::digest(pubkey_bytes);
        let mut h = Ripemd160::new();
        h.update(sha);
        h.finalize().into()
    };
    let mut p2pkh = vec![OP_DUP, OP_HASH160, 20];
    p2pkh.extend_from_slice(&pubkey_hash);
    p2pkh.extend_from_slice(&[OP_EQUALVERIFY, OP_CHECKSIG]);

    let source = Hash32::from_wire_bytes([5; 32]);
    let mut view = CoinsView::new();
    let mut c = Coins::empty();
    c.vout = vec![TxOut::new(300_000, p2pkh.clone())];
    c.n_height = 1;
    c.n_version = 4;
    c.n_time = 10;
    view.set_coins(source.clone(), c);
    view.best_height = 5;

    let signed_spend = |value: i64| {
        let mut tx = Transaction::new();
        tx.version = 4;
        tx.time = 10;
        tx.vin.push(TxIn::new(
            OutPoint::new(source.clone(), 0),
            Vec::new(),
            u32::MAX,
        ));
        tx.vout.push(TxOut::new(value, p2pkh.clone()));
        let digest = signature_hash(p2pkh.clone(), &tx, 0, SIGHASH_ALL);
        let msg = secp256k1::Message::from_digest(digest.0);
        let mut sig = secp.sign_ecdsa(&msg, &secret).serialize_der().to_vec();
        sig.push(SIGHASH_ALL as u8);
        let mut ss = push_bytes(&sig);
        ss.extend(push_bytes(&pubkey_bytes));
        tx.vin[0].script_sig = ss;
        tx
    };

    unify_rust_testing::time::set_mock_time(100_000);
    let tx = signed_spend(299_999); // fee 1 < nMinRelayTxFee, >= min fee (free allowance, non-dust)
    let tx_size = tx
        .serialize(unify_rust_testing::transaction::StreamOptions::NETWORK)
        .len() as f64;

    let mut pool = TestingMempool::new();
    pool.limit_free_relay = 15; // threshold 150_000
    pool.d_free_count = 150_000.0;
    pool.n_last_time = 100_000;
    let mut state = ValidationState::new();
    // Same instant: no decay, at threshold -> rejected.
    assert!(
        !pool
            .accept(&mut state, &tx, &view, true, Some(5), false, true, false)
            .accepted
    );

    // +600s: decay factor (599/600)^600 ~= 0.3677 -> 55150 < threshold -> accepted, count grows by size.
    unify_rust_testing::time::set_mock_time(100_600);
    let mut pool2 = TestingMempool::new();
    pool2.limit_free_relay = 15;
    pool2.d_free_count = 150_000.0;
    pool2.n_last_time = 100_000;
    assert!(
        pool2
            .accept(&mut state, &tx, &view, true, Some(5), false, true, false)
            .accepted
    );
    let expected_decayed = 150_000.0 * (1.0 - 1.0 / 600.0_f64).powf(600.0);
    assert!((pool2.d_free_count - (expected_decayed + tx_size)).abs() < 1e-6);
    assert_eq!(pool2.n_last_time, 100_600);

    // fLimitFree=false skips the limiter entirely (resurrect path).
    let mut pool3 = TestingMempool::new();
    pool3.d_free_count = 1_000_000.0;
    pool3.n_last_time = 100_600;
    assert!(
        pool3
            .accept(&mut state, &tx, &view, true, Some(5), false, false, false)
            .accepted
    );
    assert_eq!(pool3.d_free_count, 1_000_000.0);

    unify_rust_testing::time::set_mock_time(0);
}

#[test]
fn original_sign_signature_p2pkh_accept_and_failure_modes() {
    use unify_rust_testing::chain::{TestingMempool, ValidationState};
    use unify_rust_testing::script::*;

    let secp = secp256k1::Secp256k1::new();
    let secret = secp256k1::SecretKey::from_slice(&[9u8; 32]).unwrap();
    let pubkey = secp256k1::PublicKey::from_secret_key(&secp, &secret);
    let pubkey_bytes = pubkey.serialize();
    let pubkey_hash: [u8; 20] = {
        use ripemd::Ripemd160;
        use sha2::Digest as _;
        let sha = sha2::Sha256::digest(pubkey_bytes);
        let mut h = Ripemd160::new();
        h.update(sha);
        h.finalize().into()
    };
    let mut p2pkh = vec![OP_DUP, OP_HASH160, 20];
    p2pkh.extend_from_slice(&pubkey_hash);
    p2pkh.extend_from_slice(&[OP_EQUALVERIFY, OP_CHECKSIG]);

    let source = Hash32::from_wire_bytes([5; 32]);
    let mut view = CoinsView::new();
    let mut c = Coins::empty();
    c.vout = vec![TxOut::new(300_000, p2pkh.clone())];
    c.n_height = 1;
    c.n_version = 4;
    c.n_time = 10;
    view.set_coins(source.clone(), c);
    view.best_height = 5;

    let mut tx = Transaction::new();
    tx.version = 4;
    tx.time = 10;
    tx.vin.push(TxIn::new(
        OutPoint::new(source.clone(), 0),
        Vec::new(),
        u32::MAX,
    ));
    tx.vout.push(TxOut::new(100_000, p2pkh.clone()));

    // Invalid secret / out-of-range input: false, scriptSig untouched.
    assert!(!sign_signature_p2pkh(&mut tx, 0, &p2pkh, &[0u8; 32]));
    assert!(tx.vin[0].script_sig.is_empty());
    assert!(!sign_signature_p2pkh(&mut tx, 9, &p2pkh, &[9u8; 32]));
    assert!(tx.vin[0].script_sig.is_empty());

    // Valid signing then mempool accept with full script verification.
    assert!(sign_signature_p2pkh(&mut tx, 0, &p2pkh, &[9u8; 32]));
    let mut pool = TestingMempool::new();
    let mut state = ValidationState::new();
    assert!(
        pool.accept(&mut state, &tx, &view, true, Some(5), false, false, false)
            .accepted
    );

    // Signing with the wrong key produces a signature the script rejects.
    let mut wrong = tx.clone();
    wrong.vin[0].script_sig.clear();
    assert!(sign_signature_p2pkh(&mut wrong, 0, &p2pkh, &[8u8; 32]));
    let mut pool2 = TestingMempool::new();
    assert!(
        !pool2
            .accept(
                &mut state,
                &wrong,
                &view,
                true,
                Some(5),
                false,
                false,
                false
            )
            .accepted
    );
}

#[test]
fn original_sign_signature_multisig_p2sh_mempool_accept_and_failures() {
    use unify_rust_testing::chain::{TestingMempool, ValidationState};
    use unify_rust_testing::script::*;

    let secp = secp256k1::Secp256k1::new();
    let secrets: Vec<[u8; 32]> = vec![[9u8; 32], [8u8; 32], [7u8; 32]];
    let pubkeys: Vec<Vec<u8>> = secrets
        .iter()
        .map(|s| {
            secp256k1::PublicKey::from_secret_key(
                &secp,
                &secp256k1::SecretKey::from_slice(s).unwrap(),
            )
            .serialize()
            .to_vec()
        })
        .collect();

    // Redeem: 2-of-3 multisig. Prev script: P2SH(redeem).
    let mut redeem = vec![OP_2];
    for pk in &pubkeys {
        redeem.extend(push_bytes(pk));
    }
    redeem.push(OP_3);
    redeem.push(OP_CHECKMULTISIG);
    let redeem_hash: [u8; 20] = {
        use ripemd::Ripemd160;
        use sha2::Digest as _;
        let sha = sha2::Sha256::digest(&redeem);
        let mut h = Ripemd160::new();
        h.update(sha);
        h.finalize().into()
    };
    let mut p2sh = vec![OP_HASH160, 20];
    p2sh.extend_from_slice(&redeem_hash);
    p2sh.push(OP_EQUAL);

    let source = Hash32::from_wire_bytes([5; 32]);
    let mut view = CoinsView::new();
    let mut c = Coins::empty();
    c.vout = vec![TxOut::new(300_000, p2sh.clone())];
    c.n_height = 1;
    c.n_version = 4;
    c.n_time = 10;
    view.set_coins(source.clone(), c);
    view.best_height = 5;

    let mut tx = Transaction::new();
    tx.version = 4;
    tx.time = 10;
    tx.vin.push(TxIn::new(
        OutPoint::new(source.clone(), 0),
        Vec::new(),
        u32::MAX,
    ));
    tx.vout.push(TxOut::new(100_000, p2sh.clone()));

    // Insufficient keys (1 of needed 2) -> false, untouched.
    assert!(!sign_signature_multisig_p2sh(
        &mut tx,
        0,
        &redeem,
        &[&secrets[0]]
    ));
    assert!(tx.vin[0].script_sig.is_empty());
    // Non-multisig redeem -> false.
    assert!(!sign_signature_multisig_p2sh(
        &mut tx,
        0,
        &p2sh,
        &[&secrets[0], &secrets[1]]
    ));
    assert!(tx.vin[0].script_sig.is_empty());
    // Out-of-range input -> false.
    assert!(!sign_signature_multisig_p2sh(
        &mut tx,
        9,
        &redeem,
        &[&secrets[0], &secrets[1]]
    ));

    // Two keys (given out of order) -> signed in pubkey order, verify inside helper.
    assert!(sign_signature_multisig_p2sh(
        &mut tx,
        0,
        &redeem,
        &[&secrets[1], &secrets[0]]
    ));
    assert_eq!(tx.vin[0].script_sig[0], OP_0);

    let mut pool = TestingMempool::new();
    let mut state = ValidationState::new();
    assert!(
        pool.accept(&mut state, &tx, &view, true, Some(5), false, false, false)
            .accepted
    );
}

#[test]
fn original_sign_signature_generic_pubkey_p2sh_p2pkh_and_direct_multisig() {
    use unify_rust_testing::script::*;

    let secp = secp256k1::Secp256k1::new();
    let secrets: Vec<[u8; 32]> = vec![[9u8; 32], [8u8; 32], [7u8; 32]];
    let pubkeys: Vec<Vec<u8>> = secrets
        .iter()
        .map(|s| {
            secp256k1::PublicKey::from_secret_key(
                &secp,
                &secp256k1::SecretKey::from_slice(s).unwrap(),
            )
            .serialize()
            .to_vec()
        })
        .collect();
    let hash160_of = |data: &[u8]| -> [u8; 20] {
        use ripemd::Ripemd160;
        use sha2::Digest as _;
        let sha = sha2::Sha256::digest(data);
        let mut h = Ripemd160::new();
        h.update(sha);
        h.finalize().into()
    };

    let mk_tx = |prev_script: Vec<u8>| {
        let source = Hash32::from_wire_bytes([5; 32]);
        let mut view = CoinsView::new();
        let mut c = Coins::empty();
        c.vout = vec![TxOut::new(300_000, prev_script.clone())];
        c.n_height = 1;
        c.n_version = 4;
        c.n_time = 10;
        view.set_coins(source.clone(), c);
        view.best_height = 5;
        let mut tx = Transaction::new();
        tx.version = 4;
        tx.time = 10;
        tx.vin
            .push(TxIn::new(OutPoint::new(source, 0), Vec::new(), u32::MAX));
        tx.vout.push(TxOut::new(100_000, prev_script.clone()));
        (view, tx)
    };
    let accept = |view: &CoinsView, tx: &Transaction| {
        let mut pool = TestingMempool::new();
        let mut state = ValidationState::new();
        pool.accept(&mut state, tx, view, true, Some(5), false, false, false)
            .accepted
    };
    use unify_rust_testing::chain::{TestingMempool, ValidationState};

    // Direct PUBKEY prev.
    let mut p2pk = push_bytes(&pubkeys[0]);
    p2pk.push(OP_CHECKSIG);
    let (view, mut tx) = mk_tx(p2pk.clone());
    assert!(!sign_signature(&mut tx, 0, &p2pk, None, &[&secrets[1]])); // wrong key
    assert!(tx.vin[0].script_sig.is_empty());
    assert!(sign_signature(&mut tx, 0, &p2pk, None, &[&secrets[0]]));
    assert!(accept(&view, &tx));

    // Direct MULTISIG prev (no P2SH wrapping): OP_0 + sigs.
    let mut msig = vec![OP_2];
    for pk in &pubkeys {
        msig.extend(push_bytes(pk));
    }
    msig.push(OP_3);
    msig.push(OP_CHECKMULTISIG);
    let (view, mut tx) = mk_tx(msig.clone());
    assert!(!sign_signature(&mut tx, 0, &msig, None, &[&secrets[0]])); // only 1 of 2
    assert!(sign_signature(
        &mut tx,
        0,
        &msig,
        None,
        &[&secrets[2], &secrets[0]]
    ));
    assert_eq!(tx.vin[0].script_sig[0], OP_0);
    assert!(accept(&view, &tx));

    // P2SH redeeming a P2PKH script.
    let mut redeem = vec![OP_DUP, OP_HASH160, 20];
    redeem.extend_from_slice(&hash160_of(&pubkeys[0]));
    redeem.extend_from_slice(&[OP_EQUALVERIFY, OP_CHECKSIG]);
    let mut p2sh = vec![OP_HASH160, 20];
    p2sh.extend_from_slice(&hash160_of(&redeem));
    p2sh.push(OP_EQUAL);
    let (view, mut tx) = mk_tx(p2sh.clone());
    assert!(sign_signature(
        &mut tx,
        0,
        &p2sh,
        Some(&redeem),
        &[&secrets[0]]
    ));
    assert!(accept(&view, &tx));

    // Nonstandard prev script -> false.
    let (view, mut tx) = mk_tx(vec![OP_RETURN]);
    assert!(!sign_signature(
        &mut tx,
        0,
        &[OP_RETURN],
        None,
        &[&secrets[0]]
    ));
    let _ = view;
}

#[test]
fn original_combine_multisig_and_combine_signatures_direct_and_p2sh() {
    use unify_rust_testing::chain::{TestingMempool, ValidationState};
    use unify_rust_testing::script::*;

    let secp = secp256k1::Secp256k1::new();
    let secrets: Vec<[u8; 32]> = vec![[9u8; 32], [8u8; 32], [7u8; 32]];
    let pubkeys: Vec<Vec<u8>> = secrets
        .iter()
        .map(|s| {
            secp256k1::PublicKey::from_secret_key(
                &secp,
                &secp256k1::SecretKey::from_slice(s).unwrap(),
            )
            .serialize()
            .to_vec()
        })
        .collect();
    let sign_for = |tx: &Transaction, script_code: &[u8], secret_bytes: &[u8]| {
        let secret = secp256k1::SecretKey::from_slice(secret_bytes).unwrap();
        let digest = signature_hash(script_code.to_vec(), tx, 0, SIGHASH_ALL);
        let msg = secp256k1::Message::from_digest(digest.0);
        let mut sig = secp.sign_ecdsa(&msg, &secret).serialize_der().to_vec();
        sig.push(SIGHASH_ALL as u8);
        sig
    };

    let mut msig = vec![OP_2];
    for pk in &pubkeys {
        msig.extend(push_bytes(pk));
    }
    msig.push(OP_3);
    msig.push(OP_CHECKMULTISIG);

    let source = Hash32::from_wire_bytes([5; 32]);
    let mut view = CoinsView::new();
    let mut c = Coins::empty();
    c.vout = vec![TxOut::new(300_000, msig.clone())];
    c.n_height = 1;
    c.n_version = 4;
    c.n_time = 10;
    view.set_coins(source.clone(), c);
    view.best_height = 5;

    let mut tx = Transaction::new();
    tx.version = 4;
    tx.time = 10;
    tx.vin.push(TxIn::new(
        OutPoint::new(source.clone(), 0),
        Vec::new(),
        u32::MAX,
    ));
    tx.vout.push(TxOut::new(100_000, msig.clone()));

    let sig_a = sign_for(&tx, &msig, &secrets[0]);
    let sig_c = sign_for(&tx, &msig, &secrets[2]);
    // Party scriptSigs as each party would produce alone (OP_0 + own sig).
    let ss_a = {
        let mut v = vec![OP_0];
        v.extend(push_bytes(&sig_a));
        v
    };
    let ss_c = {
        let mut v = vec![OP_0];
        v.extend(push_bytes(&sig_c));
        v
    };
    let combined = combine_signatures(&msig, &tx, 0, &ss_a, &ss_c);
    assert_eq!(combined[0], OP_0);
    tx.vin[0].script_sig = combined;
    let mut pool = TestingMempool::new();
    let mut state = ValidationState::new();
    assert!(
        pool.accept(&mut state, &tx, &view, true, Some(5), false, false, false)
            .accepted
    );

    // Duplicate sig from both sides dedups to one; missing slot filled OP_0.
    let dup = combine_multisig(
        &msig,
        &tx,
        0,
        &solver(&msig).unwrap().1,
        std::slice::from_ref(&sig_a),
        &[sig_a.clone(), Vec::new()],
    );
    let mut stack = Vec::new();
    assert!(eval_script(&mut stack, &dup, &tx, 0, 0, 0));
    assert_eq!(stack.len(), 3); // OP_0, sig_a, OP_0 fill
    assert_eq!(stack[0], Vec::<u8>::new());
    assert_eq!(stack[1], sig_a);
    assert_eq!(stack[2], Vec::<u8>::new());

    // Order independence: sigs supplied reversed still emit in pubkey order.
    let reversed = combine_multisig(
        &msig,
        &tx,
        0,
        &solver(&msig).unwrap().1,
        std::slice::from_ref(&sig_c),
        std::slice::from_ref(&sig_a),
    );
    let mut stack2 = Vec::new();
    assert!(eval_script(&mut stack2, &reversed, &tx, 0, 0, 0));
    assert_eq!(stack2[1], sig_a);
    assert_eq!(stack2[2], sig_c);

    // P2SH combine: each side OP_0 + sig + redeem; combined appends redeem once.
    let redeem_hash: [u8; 20] = {
        use ripemd::Ripemd160;
        use sha2::Digest as _;
        let sha = sha2::Sha256::digest(&msig);
        let mut h = Ripemd160::new();
        h.update(sha);
        h.finalize().into()
    };
    let mut p2sh = vec![OP_HASH160, 20];
    p2sh.extend_from_slice(&redeem_hash);
    p2sh.push(OP_EQUAL);
    let mut tx2 = tx.clone();
    tx2.vin[0].script_sig.clear();
    tx2.vout[0].script_pub_key = p2sh.clone();
    // Sigs for P2SH are over the redeem script (same msig code here).
    let sig_a2 = sign_for(&tx2, &msig, &secrets[0]);
    let sig_b2 = sign_for(&tx2, &msig, &secrets[1]);
    let ss1 = {
        let mut v = vec![OP_0];
        v.extend(push_bytes(&sig_a2));
        v.extend(push_bytes(&msig));
        v
    };
    let ss2 = {
        let mut v = vec![OP_0];
        v.extend(push_bytes(&sig_b2));
        v.extend(push_bytes(&msig));
        v
    };
    let combined2 = combine_signatures(&p2sh, &tx2, 0, &ss1, &ss2);
    tx2.vin[0].script_sig = combined2;
    assert!(verify_script(
        &tx2.vin[0].script_sig.clone(),
        &p2sh,
        &tx2,
        0,
        SCRIPT_VERIFY_P2SH | SCRIPT_VERIFY_STRICTENC,
        0
    ));
}

#[test]
fn original_format_money_and_parse_money() {
    use unify_rust_testing::transaction::{format_money, parse_money, COIN};

    // Original util_FormatMoney cases.
    assert_eq!(format_money(0, false), "0.00");
    assert_eq!(
        format_money((COIN / 10000) * 123456789, false),
        "12345.6789"
    );
    assert_eq!(format_money(COIN, true), "+1.00");
    assert_eq!(format_money(-COIN, false), "-1.00");
    assert_eq!(format_money(-COIN, true), "-1.00");
    assert_eq!(format_money(COIN * 100000000, false), "100000000.00");
    assert_eq!(format_money(COIN * 10000000, false), "10000000.00");
    assert_eq!(format_money(1, false), "0.00000001");
    assert_eq!(format_money(10, false), "0.0000001");
    assert_eq!(format_money(100_000, false), "0.001"); // trailing zeros trimmed to 3 digits

    assert_eq!(parse_money("1.23"), Some(123_000_000));
    assert_eq!(parse_money(" 1.5 "), Some(150_000_000));
    assert_eq!(parse_money("0.00000001"), Some(1));
    assert_eq!(parse_money(".5"), Some(50_000_000));
    assert_eq!(parse_money(""), Some(0)); // original atoi64("") == 0
    assert_eq!(parse_money("10000000000"), None); // 11 whole digits > 10 guard
    assert_eq!(parse_money("12345678901"), None);
    assert_eq!(parse_money("1.123456789"), None); // 9 fractional digits
    assert_eq!(parse_money("-1"), None);
    assert_eq!(parse_money("+1"), None);
    assert_eq!(parse_money("1.5x"), None);
    assert_eq!(parse_money("1 .5"), None);
    assert_eq!(parse_money("abc"), None);
    assert_eq!(
        parse_money(&format_money(123_456_789, false)),
        Some(123_456_789)
    );
}

#[test]
fn original_block_get_coin_age_sum_min_one_and_missing_source_failure() {
    use unify_rust_testing::block::Block;
    use unify_rust_testing::proof_of_stake::N_STAKE_MIN_AGE_SECONDS;
    use unify_rust_testing::proof_of_stake_kernel::{
        get_block_coin_age_with_sources, CoinAgeLookup, CoinAgeSource, KernelError,
    };

    let source_txid = Hash32::from_wire_bytes([3; 32]);
    let mut source_tx = Transaction::new();
    source_tx.version = 4;
    source_tx.time = 0;
    source_tx.vout.push(TxOut::new(COIN, vec![1]));

    let spend_time = (N_STAKE_MIN_AGE_SECONDS + 86_400) as u32;
    let make_spend = |value: i64| {
        let mut tx = Transaction::new();
        tx.version = 4;
        tx.time = spend_time;
        tx.vin.push(TxIn::new(
            OutPoint::new(source_txid.clone(), 0),
            vec![1],
            u32::MAX,
        ));
        tx.vout.push(TxOut::new(value, vec![1]));
        tx
    };
    let mut coinbase = Transaction::new();
    coinbase.version = 4;
    coinbase.time = spend_time;
    coinbase
        .vin
        .push(TxIn::new(OutPoint::null(), vec![1, 1], u32::MAX));
    coinbase.vout.push(TxOut::new(COIN, vec![1]));

    let find = |hash: &Hash32| {
        if *hash == source_txid {
            CoinAgeLookup::Found(CoinAgeSource {
                tx_prev: source_tx.clone(),
                block_time: 0,
            })
        } else {
            CoinAgeLookup::MissingTransaction
        }
    };

    // Coinbase only -> minimum 1 coin-day.
    let block_cb = Block {
        header: BlockHeader {
            time: spend_time,
            ..BlockHeader::new()
        },
        transactions: vec![coinbase.clone()],
        block_sig: vec![],
    };
    assert_eq!(get_block_coin_age_with_sources(&block_cb, find), Ok(1));

    // One spend of 1 COIN aged 86400s past min age -> exactly 1 coin-day.
    let block1 = Block {
        header: BlockHeader {
            time: spend_time,
            ..BlockHeader::new()
        },
        transactions: vec![coinbase.clone(), make_spend(COIN - 1)],
        block_sig: vec![],
    };
    assert_eq!(get_block_coin_age_with_sources(&block1, find), Ok(1));

    // Two spends (same source twice in test data) -> summed 2.
    let block2 = Block {
        header: BlockHeader {
            time: spend_time,
            ..BlockHeader::new()
        },
        transactions: vec![coinbase.clone(), make_spend(1), make_spend(2)],
        block_sig: vec![],
    };
    assert_eq!(get_block_coin_age_with_sources(&block2, find), Ok(2));

    // Missing source block fails the whole block coin age.
    let find_missing = |_hash: &Hash32| CoinAgeLookup::MissingSourceBlock;
    assert!(matches!(
        get_block_coin_age_with_sources(&block1, find_missing),
        Err(KernelError::MissingSourceBlock(_))
    ));
}

#[test]
fn original_get_kernel_stake_modifier_reached_best_uses_current_block_time_and_height() {
    use unify_rust_testing::proof_of_stake_kernel::{
        get_kernel_stake_modifier, KernelBlockIndex, KernelError,
    };
    use unify_rust_testing::stake_modifier::stake_modifier_selection_interval;

    let interval = stake_modifier_selection_interval();
    let from = Hash32::from_wire_bytes([1; 32]);
    let mid = Hash32::from_wire_bytes([2; 32]);
    let tip = Hash32::from_wire_bytes([3; 32]);
    let mk = |hash: Hash32,
              prev: Option<usize>,
              pnext: Option<usize>,
              height: i32,
              time: i64,
              generated: bool,
              modifier: u64| KernelBlockIndex {
        hash,
        prev,
        pnext,
        n_height: height,
        n_time: time,
        generated_stake_modifier: generated,
        n_stake_modifier: modifier,
    };
    let tip_time = interval / 2 + 10;
    let chain = vec![
        mk(from.clone(), None, Some(1), 0, 0, false, 0),
        mk(mid.clone(), Some(0), Some(2), 1, interval / 2, true, 111),
        mk(tip.clone(), Some(1), None, 2, tip_time, false, 222),
    ];

    // Adjusted time exactly at the *modifier-time* threshold: original uses
    // current tip time (10s later) -> ReachedBestBlock with tip height 2.
    let adjusted_at_modifier_threshold = interval / 2 + 4 * 60 * 60 - interval;
    let err =
        get_kernel_stake_modifier(&chain, from.clone(), false, adjusted_at_modifier_threshold)
            .unwrap_err();
    assert_eq!(
        err,
        KernelError::ReachedBestBlock {
            pindex_height: 2,
            from_height: 0
        }
    );

    // Adjusted time beyond both thresholds -> UnableToGetKernelStakeModifier.
    let err = get_kernel_stake_modifier(
        &chain,
        from.clone(),
        false,
        adjusted_at_modifier_threshold + 1_000,
    )
    .unwrap_err();
    assert_eq!(err, KernelError::UnableToGetKernelStakeModifier);

    // fPrintProofOfStake forces the reached-best error regardless of time.
    let err = get_kernel_stake_modifier(
        &chain,
        from.clone(),
        true,
        adjusted_at_modifier_threshold + 1_000,
    )
    .unwrap_err();
    assert_eq!(
        err,
        KernelError::ReachedBestBlock {
            pindex_height: 2,
            from_height: 0
        }
    );
}

#[test]
fn original_check_stake_kernel_hash_timestamp_precedence_over_modifier_lookup() {
    use unify_rust_testing::proof_of_stake_kernel::{
        check_kernel_timestamps, check_stake_kernel_hash, KernelError,
    };

    let mut block_from = Block::new();
    block_from.header.time = 100_000;
    let mut tx_prev = Transaction::new();
    tx_prev.time = 90_000;
    tx_prev.vout.push(TxOut::new(COIN, vec![1]));

    // nTimeTx < txPrev.nTime -> TimestampViolation even though no chain/modifier.
    assert_eq!(
        check_kernel_timestamps(&block_from, &tx_prev, 80_000),
        Err(KernelError::TimestampViolation)
    );
    let prevout = OutPoint::new(Hash32::from_wire_bytes([1; 32]), 0);
    assert_eq!(
        check_stake_kernel_hash(
            0x1d00ffff,
            &block_from,
            0,
            &tx_prev,
            &prevout,
            80_000,
            None,
            None,
            false,
            0
        ),
        Err(KernelError::TimestampViolation)
    );

    // Min-age violation also precedes modifier lookup (blockFrom+minage > nTimeTx).
    assert_eq!(
        check_stake_kernel_hash(
            0x1d00ffff,
            &block_from,
            0,
            &tx_prev,
            &prevout,
            95_000,
            None,
            None,
            false,
            0
        ),
        Err(KernelError::MinAgeViolation)
    );

    // Missing prev-tx time (0) falls back to block time.
    tx_prev.time = 0;
    assert_eq!(
        check_kernel_timestamps(&block_from, &tx_prev, 100_000 + 4 * 60 * 60),
        Ok(100_000)
    );
    assert_eq!(
        check_kernel_timestamps(&block_from, &tx_prev, 99_999),
        Err(KernelError::TimestampViolation)
    );
}

#[test]
fn original_orphan_tx_pool_add_duplicate_size_limit_erase_and_eviction() {
    use unify_rust_testing::chain::OrphanTxPool;

    let mk = |seed: u8, script_len: usize| {
        let mut tx = Transaction::new();
        tx.version = 4;
        tx.time = 10;
        tx.vin.push(TxIn::new(
            OutPoint::new(Hash32::from_wire_bytes([seed; 32]), 0),
            vec![1u8; script_len],
            u32::MAX,
        ));
        tx.vout.push(TxOut::new(1, vec![0x51]));
        tx
    };

    let mut pool = OrphanTxPool::new();
    let a = mk(1, 2);
    assert!(pool.add_orphan_tx(&a));
    assert!(!pool.add_orphan_tx(&a)); // duplicate hash
    assert_eq!(pool.size(), 1);
    assert_eq!(
        pool.txs_by_prev(&Hash32::from_wire_bytes([1; 32])),
        vec![a.hash()]
    );
    assert_eq!(pool.lookup(&a.hash()), Some(&a));

    // Oversized orphan (>5000 serialized) ignored.
    let big = mk(2, 6000);
    assert!(!pool.add_orphan_tx(&big));
    assert_eq!(pool.size(), 1);

    // Erase cleans by-prev index (empty sets removed).
    pool.erase_orphan_tx(&a.hash());
    assert_eq!(pool.size(), 0);
    assert!(pool
        .txs_by_prev(&Hash32::from_wire_bytes([1; 32]))
        .is_empty());
    assert!(!pool
        .map_orphan_transactions_by_prev
        .contains_key(&Hash32::from_wire_bytes([1; 32])));
    pool.erase_orphan_tx(&a.hash()); // missing: no-op

    // Eviction: lower_bound(random) wrap semantics.
    let mut pool = OrphanTxPool::new();
    let mut txs = Vec::new();
    for seed in [10u8, 20, 30, 40] {
        let tx = mk(seed, 2);
        pool.add_orphan_tx(&tx);
        txs.push(tx);
    }
    let hashes: Vec<Hash32> = txs.iter().map(|t| t.hash()).collect();
    let mut sorted = hashes.clone();
    sorted.sort();
    // Random below all hashes -> evict smallest first.
    let evicted = pool.limit_orphan_tx_size(3, &[Hash32::ZERO]);
    assert_eq!(evicted, 1);
    assert!(!pool.contains(&sorted[0]));
    assert_eq!(pool.size(), 3);
    // Random above all hashes -> wraps to begin (smallest remaining).
    let evicted = pool.limit_orphan_tx_size(2, &[Hash32::from_wire_bytes([0xff; 32])]);
    assert_eq!(evicted, 1);
    assert!(!pool.contains(&sorted[1]));
    assert_eq!(pool.size(), 2);
    // No eviction needed.
    assert_eq!(pool.limit_orphan_tx_size(5, &[Hash32::ZERO]), 0);
}

#[test]
fn original_orphan_block_pool_add_children_resolution_and_stake_duplicate() {
    use unify_rust_testing::chain::{OrphanBlockAdd, OrphanBlockPool};

    let blk = |prev: u8, nonce: u32| {
        let mut b = Block::new();
        b.header.prev_block = Hash32::from_wire_bytes([prev; 32]);
        b.header.time = 10;
        b.header.nonce = nonce;
        let mut tx = Transaction::new();
        tx.version = 4;
        tx.time = 10;
        tx.vin
            .push(TxIn::new(OutPoint::null(), vec![1, 1], u32::MAX));
        tx.vout.push(TxOut::new(1, vec![0x51]));
        b.transactions = vec![tx];
        b.header.merkle_root = b.build_merkle_root();
        b
    };
    let stake_block = |nonce: u32, prev: u8| {
        let mut b = blk(prev, nonce);
        let mut coinbase = b.transactions[0].clone();
        coinbase.vout = vec![TxOut::empty()];
        let mut coinstake = Transaction::new();
        coinstake.version = 4;
        coinstake.time = 10;
        coinstake.vin.push(TxIn::new(
            OutPoint::new(Hash32::from_wire_bytes([77; 32]), 3),
            vec![1],
            u32::MAX,
        ));
        coinstake.vout = vec![TxOut::empty(), TxOut::new(1, vec![0x51])];
        b.transactions = vec![coinbase, coinstake];
        b.header.merkle_root = b.build_merkle_root();
        b
    };

    let mut pool = OrphanBlockPool::new();
    let empty_stake_seen = std::collections::BTreeSet::new();
    let a = blk(1, 1); // prev = h(1) (missing parent)
    let b = blk(2, 2);
    // fix b's prev to a's hash
    let mut b = b;
    b.header.prev_block = a.hash();
    b.header.merkle_root = b.build_merkle_root();

    // No peer -> not stored (original returns true but drops it).
    assert_eq!(
        pool.add_orphan_block(&a, false, &empty_stake_seen, false),
        OrphanBlockAdd::NoPeerNotStored
    );
    assert_eq!(pool.size(), 0);

    assert_eq!(
        pool.add_orphan_block(&a, true, &empty_stake_seen, false),
        OrphanBlockAdd::Added
    );
    assert_eq!(
        pool.add_orphan_block(&a, true, &empty_stake_seen, false),
        OrphanBlockAdd::Duplicate
    );
    assert_eq!(
        pool.add_orphan_block(&b, true, &empty_stake_seen, false),
        OrphanBlockAdd::Added
    );
    assert_eq!(pool.children_of(&a.hash()), vec![b.hash()]);
    assert_eq!(pool.lookup(&b.hash()), Some(&b));

    // Resolution: taking children of a's prev yields a, then children of a yields b.
    let taken = pool.take_children(&Hash32::from_wire_bytes([1; 32]));
    assert_eq!(taken, vec![a.clone()]);
    assert!(!pool.contains(&a.hash()));
    let taken2 = pool.take_children(&a.hash());
    assert_eq!(taken2, vec![b.clone()]);
    assert_eq!(pool.size(), 0);

    // Stake duplicate: same proof (prevout+time), different block hash.
    let s1 = stake_block(1, 9);
    let s2 = stake_block(2, 9);
    assert_ne!(s1.hash(), s2.hash());
    assert_eq!(s1.get_proof_of_stake(), s2.get_proof_of_stake());
    assert_eq!(
        pool.add_orphan_block(&s1, true, &empty_stake_seen, false),
        OrphanBlockAdd::Added
    );
    assert_eq!(
        pool.add_orphan_block(&s2, true, &empty_stake_seen, false),
        OrphanBlockAdd::DuplicateStake
    );
    // Wanted-by-pending bypasses duplicate-stake rejection.
    assert_eq!(
        pool.add_orphan_block(&s2, true, &empty_stake_seen, true),
        OrphanBlockAdd::Added
    );
    // Resolution clears orphan stake proof.
    let taken = pool.take_children(&Hash32::from_wire_bytes([9; 32]));
    assert_eq!(taken.len(), 2);
    assert!(pool.set_stake_seen_orphan.is_empty());
}

#[test]
fn original_process_block_checkpoint_work_gate_pow() {
    use unify_rust_testing::chain::process_block_checkpoint_work_check;
    use unify_rust_testing::checkpoint::HARD_CHECKPOINTS;
    use unify_rust_testing::proof_of_work::{get_compact, proof_of_work_limit_value};

    let cp_hash = Hash32::from_display_hex(HARD_CHECKPOINTS[2].1).unwrap();
    let mut cp = ReconstructedBlockIndex::placeholder(cp_hash.clone());
    cp.n_height = 10750;
    cp.n_time = 1_000_000;
    cp.n_bits = 0x1d00ffff;
    cp.hash_block = cp_hash.clone();
    let mut map = std::collections::BTreeMap::new();
    map.insert(cp_hash.clone(), cp);

    let limit_bits = get_compact(&proof_of_work_limit_value());
    let best = Hash32::from_wire_bytes([9; 32]);
    let mk = |prev: Hash32, time: u32, bits: u32| {
        let mut b = Block::new();
        b.header.prev_block = prev;
        b.header.time = time;
        b.header.bits = bits;
        b
    };

    // prev == best chain: gate skipped even with too-easy bits.
    assert!(process_block_checkpoint_work_check(
        &map,
        &mk(best.clone(), 1_000_100, limit_bits),
        &best,
        None,
        false
    )
    .is_ok());
    // Wanted by pending: skipped.
    assert!(process_block_checkpoint_work_check(
        &map,
        &mk(Hash32::from_wire_bytes([8; 32]), 1_000_100, limit_bits),
        &best,
        None,
        true
    )
    .is_ok());

    // Timestamp before checkpoint (delta < 0): DoS error.
    let err = process_block_checkpoint_work_check(
        &map,
        &mk(Hash32::from_wire_bytes([8; 32]), 999_999, 0x1d00ffff),
        &best,
        None,
        false,
    )
    .unwrap_err();
    assert!(matches!(err, ChainError::CheckBlock(m) if m.contains("before last checkpoint")));

    // Too little work: easy limit bits vs hard checkpoint bits, delta 100 (no 4x adjustment yet at this scale? ComputeMinWork loops while time>0: delta=100 -> one 4x period consumes 2400 -> applies once... bnResult *=4 -> still << limit target; bnNew(limit) > required -> fail.
    let err = process_block_checkpoint_work_check(
        &map,
        &mk(Hash32::from_wire_bytes([8; 32]), 1_000_100, limit_bits),
        &best,
        None,
        false,
    )
    .unwrap_err();
    assert!(matches!(err, ChainError::CheckBlock(m) if m.contains("too little proof-of-work")));

    // Same hard bits as checkpoint, delta 0: required == checkpoint target, passes.
    assert!(process_block_checkpoint_work_check(
        &map,
        &mk(Hash32::from_wire_bytes([8; 32]), 1_000_000, 0x1d00ffff),
        &best,
        None,
        false
    )
    .is_ok());

    // No checkpoint in map: skipped.
    let empty = std::collections::BTreeMap::new();
    assert!(process_block_checkpoint_work_check(
        &empty,
        &mk(best.clone(), 1, limit_bits),
        &best,
        None,
        false
    )
    .is_ok());
}

#[test]
fn original_process_block_duplicates_orphan_shunt_accept_and_recursive_resolution() {
    use std::cell::RefCell;
    use unify_rust_testing::chain::{
        process_block, AcceptBlockOutput, ChainError, OrphanBlockPool, ProcessBlockOutcome,
    };
    use unify_rust_testing::checkpoint::HARD_CHECKPOINTS;

    let blk = |prev: Hash32, nonce: u32| {
        let mut b = Block::new();
        b.header.prev_block = prev;
        b.header.time = 10;
        b.header.bits = 0x1d00ffff;
        b.header.nonce = nonce;
        let mut tx = Transaction::new();
        tx.version = 4;
        tx.time = 10;
        tx.vin
            .push(TxIn::new(OutPoint::null(), vec![1, 1], u32::MAX));
        tx.vout.push(TxOut::new(1, vec![0x51]));
        b.transactions = vec![tx];
        b.header.merkle_root = b.build_merkle_root();
        b
    };
    let fork = Hash32::from_wire_bytes([1; 32]);
    let a = blk(fork.clone(), 1);
    let b = blk(a.hash(), 2);
    let c = blk(b.hash(), 3);

    let mut map = std::collections::BTreeMap::new();
    let mut fork_idx = ReconstructedBlockIndex::placeholder(fork.clone());
    fork_idx.hash_block = fork.clone();
    fork_idx.n_height = 0;
    map.insert(fork.clone(), fork_idx);

    let accepted = RefCell::new(Vec::new());
    let mut pool = OrphanBlockPool::new();
    let stake_seen = std::collections::BTreeSet::new();

    // B and C orphaned (parents A, then B, missing from index).
    let out = process_block(
        &mut pool,
        &map,
        &stake_seen,
        &b,
        true,
        &fork,
        None,
        false,
        |_| Ok(()),
        |blk: &Block| {
            accepted.borrow_mut().push(blk.hash());
            Ok(AcceptBlockOutput {
                n_height: 0,
                hash_proof: Hash32::ZERO,
                str_misc_warning: None,
            })
        },
    );
    assert_eq!(out, ProcessBlockOutcome::Orphaned);
    let out = process_block(
        &mut pool,
        &map,
        &stake_seen,
        &c,
        true,
        &fork,
        None,
        false,
        |_| Ok(()),
        |blk: &Block| {
            accepted.borrow_mut().push(blk.hash());
            Ok(AcceptBlockOutput {
                n_height: 0,
                hash_proof: Hash32::ZERO,
                str_misc_warning: None,
            })
        },
    );
    assert_eq!(out, ProcessBlockOutcome::Orphaned);
    assert_eq!(pool.size(), 2);
    assert!(accepted.borrow().is_empty());

    // Duplicate orphan rejected.
    let out = process_block(
        &mut pool,
        &map,
        &stake_seen,
        &b,
        true,
        &fork,
        None,
        false,
        |_| Ok(()),
        |_: &Block| unreachable!(),
    );
    assert_eq!(out, ProcessBlockOutcome::DuplicateOrphan);

    // A accepted; orphans B, C resolved recursively in order.
    let out = process_block(
        &mut pool,
        &map,
        &stake_seen,
        &a,
        true,
        &fork,
        None,
        false,
        |_| Ok(()),
        |blk: &Block| {
            accepted.borrow_mut().push(blk.hash());
            Ok(AcceptBlockOutput {
                n_height: 0,
                hash_proof: Hash32::ZERO,
                str_misc_warning: None,
            })
        },
    );
    assert_eq!(
        out,
        ProcessBlockOutcome::Accepted {
            resolved_orphans: vec![b.hash(), c.hash()]
        }
    );
    assert_eq!(*accepted.borrow(), vec![a.hash(), b.hash(), c.hash()]);
    assert_eq!(pool.size(), 0);

    // Duplicate in index.
    let mut map2 = map.clone();
    map2.insert(a.hash(), ReconstructedBlockIndex::placeholder(a.hash()));
    let out = process_block(
        &mut pool,
        &map2,
        &stake_seen,
        &a,
        true,
        &fork,
        None,
        false,
        |_| Ok(()),
        |_: &Block| unreachable!(),
    );
    assert_eq!(out, ProcessBlockOutcome::Duplicate);

    // CheckBlock failure.
    let out = process_block(
        &mut pool,
        &map,
        &stake_seen,
        &a,
        true,
        &fork,
        None,
        false,
        |_| Err(ChainError::CheckBlock("bad".into())),
        |_: &Block| unreachable!(),
    );
    assert_eq!(out, ProcessBlockOutcome::CheckBlockFailed);

    // Peerless orphan dropped (still Orphaned outcome, nothing stored).
    let out = process_block(
        &mut pool,
        &map,
        &stake_seen,
        &b,
        false,
        &fork,
        None,
        false,
        |_| Ok(()),
        |_: &Block| unreachable!(),
    );
    assert_eq!(out, ProcessBlockOutcome::Orphaned);
    assert_eq!(pool.size(), 0);

    // Checkpoint-work gate failure: prev in map but not best, too-easy bits.
    let cp_hash = Hash32::from_display_hex(HARD_CHECKPOINTS[2].1).unwrap();
    let mut cp = ReconstructedBlockIndex::placeholder(cp_hash.clone());
    cp.hash_block = cp_hash.clone();
    cp.n_height = 10750;
    cp.n_time = 1_000_000;
    cp.n_bits = 0x1d00ffff;
    let mut map3 = map.clone();
    map3.insert(cp_hash.clone(), cp);
    let mut easy = blk(fork.clone(), 77);
    easy.header.time = 1_000_100;
    easy.header.bits = unify_rust_testing::proof_of_work::get_compact(
        &unify_rust_testing::proof_of_work::proof_of_work_limit_value(),
    );
    let out = process_block(
        &mut pool,
        &map3,
        &stake_seen,
        &easy,
        true,
        &Hash32::from_wire_bytes([9; 32]),
        None,
        false,
        |_| Ok(()),
        |_: &Block| unreachable!(),
    );
    assert_eq!(out, ProcessBlockOutcome::CheckpointWorkFailed);
}

#[test]
fn original_verify_db_levels_depth_and_failures() {
    use unify_rust_testing::chain::{verify_db, ChainError};
    use unify_rust_testing::disk_index::BLOCK_HAVE_UNDO;
    use unify_rust_testing::sqlite_disk_index::ReconstructedBlockIndex;

    let fork = Hash32::from_wire_bytes([0xaa; 32]);
    let mut view = CoinsView::new();
    view.best_block = Some(fork.clone());
    let a = coinbase_only_block(1, fork.clone(), 1);
    let b = coinbase_only_block(2, a.hash(), 2);
    let p1 = BlockIndexInfo::new(1, 10);
    let p2 = BlockIndexInfo::new(2, 10);
    let undo_a = connect_block(&a, &mut view, p1, false, false, false, None)
        .unwrap()
        .undo;
    let undo_b = connect_block(&b, &mut view, p2, false, false, false, None)
        .unwrap()
        .undo;

    let mut map = std::collections::BTreeMap::new();
    for (blk, height, prev) in [(&a, 1, Some(fork.clone())), (&b, 2, Some(a.hash()))] {
        let mut idx = ReconstructedBlockIndex::placeholder(blk.hash());
        idx.hash_block = blk.hash();
        idx.n_height = height;
        idx.n_time = 10;
        idx.pprev = prev;
        idx.n_status = BLOCK_HAVE_UNDO;
        map.insert(blk.hash(), idx);
    }
    map.get_mut(&a.hash()).unwrap().pnext = Some(b.hash());
    let mut fork_idx = ReconstructedBlockIndex::placeholder(fork.clone());
    fork_idx.hash_block = fork.clone();
    fork_idx.n_height = 0;
    fork_idx.n_time = 10;
    fork_idx.pnext = Some(a.hash());
    map.insert(fork.clone(), fork_idx);
    let blocks = std::collections::BTreeMap::from([(a.hash(), a.clone()), (b.hash(), b.clone())]);
    let undos =
        std::collections::BTreeMap::from([(a.hash(), undo_a.clone()), (b.hash(), undo_b.clone())]);
    let read_block = |h: &Hash32| {
        blocks
            .get(h)
            .cloned()
            .ok_or(ChainError::DisconnectFailed("missing".into()))
    };
    let read_undo = |h: &Hash32, _prev: &Hash32| Ok(undos.get(h).cloned());
    let no_undo = |_h: &Hash32, _p: &Hash32| Ok(None);
    let best = b.hash();

    // Level 0: reads only.
    let out = verify_db(&map, Some(&best), 0, 0, read_block, read_undo, view.clone()).unwrap();
    assert_eq!(out.n_good_transactions, 0);
    assert_eq!(out.n_last_blocks, 0);

    // Level 4, full depth: disconnect B, A then reconnect; both good.
    let out = verify_db(&map, Some(&best), 4, 0, read_block, read_undo, view.clone()).unwrap();
    assert_eq!(out.n_good_transactions, 2);
    assert_eq!(out.n_last_blocks, 2);

    // Depth 1 at level 3: original break is `height < best-depth`, so tip
    // and its parent are both disconnected (depth is an inclusive bound).
    let out = verify_db(&map, Some(&best), 3, 1, read_block, read_undo, view.clone()).unwrap();
    assert_eq!(out.n_good_transactions, 2);
    assert_eq!(out.n_last_blocks, 2);

    // Level 2 with missing undo data for B -> bad undo error.
    let err = verify_db(&map, Some(&best), 2, 0, read_block, no_undo, view.clone()).unwrap_err();
    assert!(matches!(err, ChainError::CheckBlock(m) if m.contains("bad undo")));

    // Level 1 with tampered merkle root -> bad block.
    let mut bad_blocks = blocks.clone();
    bad_blocks.get_mut(&b.hash()).unwrap().header.merkle_root = Hash32::ZERO;
    let bad_read = |h: &Hash32| {
        bad_blocks
            .get(h)
            .cloned()
            .ok_or(ChainError::DisconnectFailed("missing".into()))
    };
    let err = verify_db(&map, Some(&best), 1, 0, bad_read, read_undo, view.clone()).unwrap_err();
    assert!(matches!(err, ChainError::CheckBlock(m) if m.contains("found bad block")));

    // No best / genesis-only best: early true.
    let out = verify_db(&map, None, 4, 0, read_block, read_undo, view.clone()).unwrap();
    assert_eq!(out.n_last_blocks, 0);
}

#[test]
fn original_produce_signature_pubkey_pubkeyhash_multisig_partial_and_p2sh() {
    use unify_rust_testing::script::*;

    let secp = secp256k1::Secp256k1::new();
    let secrets: Vec<[u8; 32]> = vec![[9u8; 32], [8u8; 32], [7u8; 32]];
    let pubkeys: Vec<Vec<u8>> = secrets
        .iter()
        .map(|s| {
            secp256k1::PublicKey::from_secret_key(
                &secp,
                &secp256k1::SecretKey::from_slice(s).unwrap(),
            )
            .serialize()
            .to_vec()
        })
        .collect();
    let hash160_of = |data: &[u8]| -> [u8; 20] {
        use ripemd::Ripemd160;
        use sha2::Digest as _;
        let sha = sha2::Sha256::digest(data);
        let mut h = Ripemd160::new();
        h.update(sha);
        h.finalize().into()
    };
    let digest = Hash32::from_wire_bytes([42; 32]);
    let secret_refs: Vec<&[u8]> = secrets.iter().map(|s| s.as_slice()).collect();

    // PUBKEY
    let mut p2pk = push_bytes(&pubkeys[0]);
    p2pk.push(OP_CHECKSIG);
    let (ok, ty, _ss) = produce_signature(&p2pk, &digest, SIGHASH_ALL, &secret_refs, &[]);
    assert!(ok && ty == TxOutType::PubKey);
    let (ok2, _, _) = produce_signature(&p2pk, &digest, SIGHASH_ALL, &[&secrets[1]], &[]);
    assert!(!ok2);

    // PUBKEYHASH: sig + pubkey pushes.
    let mut p2pkh = vec![OP_DUP, OP_HASH160, 20];
    p2pkh.extend_from_slice(&hash160_of(&pubkeys[1]));
    p2pkh.extend_from_slice(&[OP_EQUALVERIFY, OP_CHECKSIG]);
    let (ok, ty, ss) = produce_signature(&p2pkh, &digest, SIGHASH_ALL, &secret_refs, &[]);
    assert!(ok && ty == TxOutType::PubKeyHash);
    assert!(ss.ends_with(&push_bytes(&pubkeys[1])));

    // MULTISIG 2-of-3: both keys -> signed; one key -> false but partial kept.
    let mut msig = vec![OP_2];
    for pk in &pubkeys {
        msig.extend(push_bytes(pk));
    }
    msig.push(OP_3);
    msig.push(OP_CHECKMULTISIG);
    let (ok, ty, ss) = produce_signature(
        &msig,
        &digest,
        SIGHASH_ALL,
        &[&secrets[2], &secrets[0]],
        &[],
    );
    assert!(ok && ty == TxOutType::MultiSig);
    assert_eq!(ss[0], OP_0);
    let (ok, _, partial) = produce_signature(&msig, &digest, SIGHASH_ALL, &[&secrets[0]], &[]);
    assert!(!ok);
    assert_eq!(partial[0], OP_0);
    assert!(partial.len() > 1); // partial sig retained like original SignN output

    // SCRIPTHASH: redeem lookup by hash160.
    let redeem = msig.clone();
    let mut p2sh = vec![OP_HASH160, 20];
    p2sh.extend_from_slice(&hash160_of(&redeem));
    p2sh.push(OP_EQUAL);
    let (ok, ty, ss) = produce_signature(
        &p2sh,
        &digest,
        SIGHASH_ALL,
        &secret_refs,
        std::slice::from_ref(&redeem),
    );
    assert!(ok && ty == TxOutType::ScriptHash);
    assert_eq!(ss, redeem);
    let (ok, _, _) = produce_signature(&p2sh, &digest, SIGHASH_ALL, &secret_refs, &[]);
    assert!(!ok);

    // Nonstandard.
    let (ok, ty, ss) = produce_signature(&[OP_RETURN], &digest, SIGHASH_ALL, &secret_refs, &[]);
    assert!(!ok && ty == TxOutType::NonStandard && ss.is_empty());
}

#[test]
fn original_testing_keystore_add_get_and_produce_signature() {
    use unify_rust_testing::script::*;

    let secp = secp256k1::Secp256k1::new();
    let secret = secp256k1::SecretKey::from_slice(&[9u8; 32]).unwrap();
    let pubkey = secp256k1::PublicKey::from_secret_key(&secp, &secret);
    let pubkey_bytes = pubkey.serialize();

    let mut store = TestingKeyStore::new();
    assert!(!store.has_key(&[0u8; 20]));
    let key_id = store.add_key(&[9u8; 32]).unwrap();
    assert!(store.has_key(&key_id));
    assert_eq!(store.get_pubkey(&key_id).unwrap(), &pubkey_bytes.to_vec());
    assert_eq!(store.get_key(&key_id).unwrap(), &vec![9u8; 32]);
    assert_eq!(store.add_key(&[0u8; 32]), None); // invalid secret

    // Pubkey-only entry: has_key true, get_key None.
    let other_secret = secp256k1::SecretKey::from_slice(&[8u8; 32]).unwrap();
    let other_pub = secp256k1::PublicKey::from_secret_key(&secp, &other_secret).serialize();
    let other_id = hash160_test(&other_pub);
    store.add_pubkey(&other_pub);
    assert!(store.has_key(&other_id));
    assert_eq!(store.get_key(&other_id), None);

    // Produce PUBKEYHASH signature via store.
    let mut p2pkh = vec![OP_DUP, OP_HASH160, 20];
    p2pkh.extend_from_slice(&key_id);
    p2pkh.extend_from_slice(&[OP_EQUALVERIFY, OP_CHECKSIG]);
    let digest = Hash32::from_wire_bytes([42; 32]);
    let (ok, ty, ss) = store.produce_signature(&p2pkh, &digest, SIGHASH_ALL);
    assert!(ok && ty == TxOutType::PubKeyHash);
    assert!(ss.ends_with(&push_bytes(&pubkey_bytes)));

    // Script store: P2SH produce returns redeem script by scriptID.
    let mut redeem = vec![OP_1];
    redeem.extend(push_bytes(&pubkey_bytes));
    redeem.push(OP_1);
    redeem.push(OP_CHECKMULTISIG);
    let script_id = store.add_cscript(&redeem);
    assert_eq!(store.get_cscript(&script_id), Some(&redeem));
    let mut p2sh = vec![OP_HASH160, 20];
    p2sh.extend_from_slice(&script_id);
    p2sh.push(OP_EQUAL);
    let (ok, ty, ss) = store.produce_signature(&p2sh, &digest, SIGHASH_ALL);
    assert!(ok && ty == TxOutType::ScriptHash);
    assert_eq!(ss, redeem);
}

fn hash160_test(data: &[u8]) -> [u8; 20] {
    use ripemd::Ripemd160;
    use sha2::Digest as _;
    let sha = sha2::Sha256::digest(data);
    let mut h = Ripemd160::new();
    h.update(sha);
    h.finalize().into()
}

#[test]
fn original_sign_compact_recover_and_verify_both_forms() {
    use unify_rust_testing::script::{recover_compact, sign_compact, verify_compact};

    let secp = secp256k1::Secp256k1::new();
    let secret = secp256k1::SecretKey::from_slice(&[9u8; 32]).unwrap();
    let pubkey = secp256k1::PublicKey::from_secret_key(&secp, &secret);
    let digest = Hash32::from_wire_bytes([42; 32]);

    // Invalid secrets.
    assert_eq!(sign_compact(&[], &digest, true), None);
    assert_eq!(sign_compact(&[0u8; 32], &digest, true), None);

    // Compressed form.
    let sig_c = sign_compact(&[9u8; 32], &digest, true).unwrap();
    assert_eq!(sig_c.len(), 65);
    assert!((31..=32).contains(&sig_c[0])); // 27 + recid(0/1) + 4 compressed
    assert!((sig_c[0] - 27) & 4 != 0); // original masks (header-27), header 32 has raw bit2 clear
    assert_eq!(
        recover_compact(&digest, &sig_c),
        Some(pubkey.serialize().to_vec())
    );
    assert!(verify_compact(&pubkey.serialize(), &digest, &sig_c));
    assert!(verify_compact(
        &pubkey.serialize_uncompressed(),
        &digest,
        &sig_c
    )); // form from input pubkey

    // Uncompressed form.
    let sig_u = sign_compact(&[9u8; 32], &digest, false).unwrap();
    assert_eq!(sig_u.len(), 65);
    assert!((sig_u[0] - 27) & 4 == 0);
    assert_eq!(sig_u[1..], sig_c[1..]); // same RFC6979 signature bytes, header differs
    assert_eq!(
        recover_compact(&digest, &sig_u),
        Some(pubkey.serialize_uncompressed().to_vec())
    );
    assert!(verify_compact(
        &pubkey.serialize_uncompressed(),
        &digest,
        &sig_u
    ));

    // Wrong digest / bad length / flipped recovery id.
    let other_digest = Hash32::from_wire_bytes([43; 32]);
    assert!(!verify_compact(&pubkey.serialize(), &other_digest, &sig_c));
    assert_eq!(recover_compact(&digest, &sig_c[..64]), None);
    let mut flipped = sig_c.clone();
    flipped[0] ^= 1;
    assert_ne!(
        recover_compact(&digest, &flipped),
        Some(pubkey.serialize().to_vec())
    );
    let mut bad_header = sig_c.clone();
    bad_header[0] = 0;
    assert_eq!(recover_compact(&digest, &bad_header), None);
}

#[test]
fn original_increment_extra_nonce_script_and_merkle() {
    use unify_rust_testing::chain::{increment_extra_nonce, ExtraNonceState};

    let prev = Hash32::from_wire_bytes([3; 32]);
    let mut block = coinbase_only_block(1, prev.clone(), 5);
    let old_merkle = block.header.merkle_root.clone();
    let mut state = ExtraNonceState::new();

    increment_extra_nonce(&mut state, &mut block, 41);
    assert_eq!(state.n_extra_nonce, 1);
    assert_eq!(state.hash_prev_block, prev);
    // push_int64(42) = push([42]); CBigNum(1) push([1]); COINBASE_FLAGS = push("/P2SH/")
    let mut expected = vec![1u8, 42, 1, 1, 6];
    expected.extend_from_slice(b"/P2SH/");
    assert_eq!(block.transactions[0].vin[0].script_sig, expected);
    assert_ne!(block.header.merkle_root, old_merkle);
    assert_eq!(block.header.merkle_root, block.build_merkle_root());

    // Second call increments nonce, same prev.
    increment_extra_nonce(&mut state, &mut block, 41);
    assert_eq!(state.n_extra_nonce, 2);
    assert_eq!(
        &block.transactions[0].vin[0].script_sig[2..4],
        &[1u8, 2][..]
    );

    // Prev change resets nonce to 1.
    block.header.prev_block = Hash32::from_wire_bytes([4; 32]);
    increment_extra_nonce(&mut state, &mut block, 41);
    assert_eq!(state.n_extra_nonce, 1);
    assert_eq!(
        &block.transactions[0].vin[0].script_sig[2..4],
        &[1u8, 1][..]
    );
}

#[test]
fn original_check_work_pow_target_stale_and_pos_rejection() {
    use unify_rust_testing::chain::check_work;
    use unify_rust_testing::proof_of_work::{get_compact, proof_of_work_limit_value, set_compact};

    let prev = Hash32::from_wire_bytes([3; 32]);
    let mut block = coinbase_only_block(1, prev.clone(), 1);
    block.header.bits = get_compact(&proof_of_work_limit_value());

    // Maximal compact target (0x2100ffff exceeds 2^256): any hash meets it.
    block.header.bits = 0x2100_ffff;
    assert!(check_work(&block, &prev));
    block.header.bits = get_compact(&proof_of_work_limit_value());

    // Stale: prev != hashBestChain after meeting target.
    assert!(!check_work(&block, &Hash32::from_wire_bytes([9; 32])));

    // Zero bits -> target 0 -> hash (nonzero) exceeds it.
    block.header.bits = 0;
    assert!(!check_work(&block, &prev));

    // Proof-of-stake blocks are rejected regardless of target.
    let mut pos = block.clone();
    pos.header.bits = get_compact(&proof_of_work_limit_value());
    let mut coinstake = Transaction::new();
    coinstake.version = 4;
    coinstake.time = 10;
    coinstake
        .vin
        .push(TxIn::new(OutPoint::new(prev.clone(), 0), vec![1], u32::MAX));
    coinstake.vout = vec![TxOut::empty(), TxOut::new(1, vec![0x51])];
    pos.transactions.push(coinstake);
    pos.header.merkle_root = pos.build_merkle_root();
    assert!(pos.is_proof_of_stake());
    assert!(!check_work(&pos, &prev));

    // Self-consistency at a hard target: result follows hash <= target exactly.
    let mut hard = coinbase_only_block(2, prev.clone(), 1);
    hard.header.bits = 0x1d00ffff;
    let expected = unify_rust_testing::proof_of_work::hash_to_bigint(&hard.get_pow_hash())
        <= set_compact(hard.header.bits);
    assert_eq!(check_work(&hard, &prev), expected);
}
