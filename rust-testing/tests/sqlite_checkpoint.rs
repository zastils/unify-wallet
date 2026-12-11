use std::cell::Cell;
use unify_rust_testing::checkpoint_message::{
    CheckpointBlockIndex, SyncCheckpoint, CP_ADVISORY, CP_PERMISSIVE, CP_STRICT,
};
use unify_rust_testing::serialize::Hash32;
use unify_rust_testing::sqlite_checkpoint::*;

fn h(n: u8) -> Hash32 {
    Hash32::from_wire_bytes([n; 32])
}

fn chain() -> Vec<CheckpointBlockIndex> {
    vec![
        CheckpointBlockIndex {
            hash: h(0),
            prev: None,
            n_height: 0,
            n_time: 0,
            on_main_chain: true,
        },
        CheckpointBlockIndex {
            hash: h(1),
            prev: Some(0),
            n_height: 1,
            n_time: 60,
            on_main_chain: true,
        },
        CheckpointBlockIndex {
            hash: h(2),
            prev: Some(1),
            n_height: 2,
            n_time: 120,
            on_main_chain: true,
        },
        CheckpointBlockIndex {
            hash: h(3),
            prev: Some(1),
            n_height: 2,
            n_time: 121,
            on_main_chain: false,
        },
    ]
}

fn checkpoint_h3() -> (SyncCheckpoint, Vec<u8>) {
    generated_checkpoint(h(3), &[1; 32])
}

#[test]
fn original_write_sync_checkpoint_atomic_commit_and_injected_rollback() {
    let mut store = SqliteCheckpointStore::open_in_memory(h(0)).unwrap();
    let before = store.snapshot().unwrap();
    store.write_sync_checkpoint(&h(1)).unwrap();
    assert_eq!(store.hash_sync_checkpoint().unwrap(), h(1));
    let committed = store.snapshot().unwrap();
    let result = store.write_sync_checkpoint_injected(&h(2), Some(CheckpointFailure::BeforeCommit));
    assert!(matches!(
        result,
        Err(SqliteCheckpointError::InjectedWriteFailure)
    ));
    assert_eq!(store.snapshot().unwrap(), committed);
    assert_ne!(committed, before);
}

#[test]
fn checkpoint_mode_original_strict_advisory_permissive_and_aliases() {
    let mut store = SqliteCheckpointStore::open_in_memory(h(0)).unwrap();
    assert_eq!(store.checkpoint_mode().unwrap(), CheckpointMode::Strict);
    assert_eq!(
        store.checkpoint_mode().unwrap().original_number(),
        CP_STRICT
    );
    for (mode, name, number) in [
        (CheckpointMode::Strict, "strict", CP_STRICT),
        (CheckpointMode::Advisory, "advisory", CP_ADVISORY),
        (CheckpointMode::Permissive, "permissive", CP_PERMISSIVE),
    ] {
        store.set_checkpoint_mode(mode).unwrap();
        assert_eq!(store.checkpoint_mode().unwrap(), mode);
        assert_eq!(mode.original_name(), name);
        assert_eq!(mode.original_number(), number);
        assert_eq!(CheckpointMode::from_original_name(name), mode);
        assert_eq!(CheckpointMode::from_original_number(number), mode);
    }
    let _ = CheckpointsMode::Strict;
    let _ = STRICT;
    let _ = ADVISORY;
    let _ = PERMISSIVE;
}

#[test]
fn original_validate_sync_checkpoint_conflict_sets_hash_invalid_without_clearing_on_success() {
    let mut invalid = Hash32::ZERO;
    let mut conflict = chain();
    conflict.pop();
    let mut c = chain()[3].clone();
    c.prev = Some(0);
    conflict.push(c);
    assert!(!validate_sync_checkpoint_tracking_invalid(
        &conflict,
        &h(1),
        &h(3),
        &mut invalid
    ));
    assert_eq!(invalid, h(3));
    let valid = chain();
    assert!(validate_sync_checkpoint_tracking_invalid(
        &valid,
        &h(1),
        &h(3),
        &mut invalid
    ));
    assert_eq!(invalid, h(3));
    let mut invalid2 = Hash32::ZERO;
    let mut older = chain();
    older.push(older[1].clone());
    assert!(!validate_sync_checkpoint_tracking_invalid(
        &chain(),
        &h(1),
        &h(0),
        &mut invalid2
    ));
    assert_eq!(invalid2, Hash32::ZERO);
}

#[test]
fn original_generated_signed_checkpoint_process_set_best_chain_and_accepted_message() {
    let (checkpoint, pubkey) = checkpoint_h3();
    let mut store = SqliteCheckpointStore::open_in_memory(h(1)).unwrap();
    let called = Cell::new(false);
    let accepted = store
        .process_sync_checkpoint(&checkpoint, &pubkey, &chain(), |_hash| {
            called.set(true);
            true
        })
        .unwrap();
    assert!(accepted);
    assert!(called.get());
    assert_eq!(store.hash_sync_checkpoint().unwrap(), h(3));
    assert_eq!(
        store.checkpoint_message().unwrap().serialize(),
        checkpoint.serialize()
    );
    assert_eq!(store.hash_pending_checkpoint().unwrap(), Hash32::ZERO);
    assert_eq!(
        store.checkpoint_message_pending().unwrap().serialize(),
        SyncCheckpoint::set_null().serialize()
    );
}

#[test]
fn original_generated_signed_checkpoint_pending_then_accept_with_set_best_chain() {
    let (checkpoint, pubkey) = checkpoint_h3();
    let mut store = SqliteCheckpointStore::open_in_memory(h(1)).unwrap();
    let mut initial_chain = chain();
    initial_chain.pop();
    let called = Cell::new(false);
    let accepted = store
        .process_sync_checkpoint(&checkpoint, &pubkey, &initial_chain, |_| {
            called.set(true);
            true
        })
        .unwrap();
    assert!(!accepted);
    assert!(!called.get());
    assert_eq!(store.hash_sync_checkpoint().unwrap(), h(1));
    assert_eq!(store.hash_pending_checkpoint().unwrap(), h(3));
    assert_eq!(
        store.checkpoint_message_pending().unwrap().serialize(),
        checkpoint.serialize()
    );
    let accept_chain = chain();
    let accepted = store
        .accept_pending_sync_checkpoint(&accept_chain, |_hash| {
            called.set(true);
            true
        })
        .unwrap();
    assert!(accepted);
    assert!(called.get());
    assert_eq!(store.hash_sync_checkpoint().unwrap(), h(3));
    assert_eq!(
        store.checkpoint_message().unwrap().serialize(),
        checkpoint.serialize()
    );
    assert_eq!(store.hash_pending_checkpoint().unwrap(), Hash32::ZERO);
    assert_eq!(
        store.checkpoint_message_pending().unwrap().serialize(),
        SyncCheckpoint::set_null().serialize()
    );
}

#[test]
fn original_generated_signed_checkpoint_process_injected_failure_rolls_back_all_checkpoint_fields()
{
    let (checkpoint, pubkey) = checkpoint_h3();
    let mut store = SqliteCheckpointStore::open_in_memory(h(1)).unwrap();
    let before = store.snapshot().unwrap();
    let result = store.process_sync_checkpoint_injected(
        &checkpoint,
        &pubkey,
        &chain(),
        |_| true,
        Some(CheckpointFailure::BeforeCommit),
    );
    assert!(matches!(
        result,
        Err(SqliteCheckpointError::InjectedWriteFailure)
    ));
    assert_eq!(store.snapshot().unwrap(), before);
}

#[test]
fn original_pending_conflict_clears_pending_and_sets_invalid_not_checkpoint() {
    let (checkpoint, pubkey) = checkpoint_h3();
    let mut store = SqliteCheckpointStore::open_in_memory(h(1)).unwrap();
    let mut initial_chain = chain();
    initial_chain.pop();
    store
        .process_sync_checkpoint(&checkpoint, &pubkey, &initial_chain, |_| true)
        .unwrap();
    let sync_checkpoint = store.hash_sync_checkpoint().unwrap();
    let checkpoint_message = store.checkpoint_message().unwrap().serialize();
    let mut conflict_chain = initial_chain;
    let mut c = chain()[3].clone();
    c.prev = Some(0);
    conflict_chain.push(c);
    let accepted = store
        .accept_pending_sync_checkpoint(&conflict_chain, |_| true)
        .unwrap();
    assert!(!accepted);
    assert_eq!(store.hash_sync_checkpoint().unwrap(), sync_checkpoint);
    assert_eq!(
        store.checkpoint_message().unwrap().serialize(),
        checkpoint_message
    );
    assert_eq!(store.hash_pending_checkpoint().unwrap(), Hash32::ZERO);
    assert_eq!(
        store.checkpoint_message_pending().unwrap().serialize(),
        SyncCheckpoint::set_null().serialize()
    );
    assert_eq!(store.hash_invalid_checkpoint().unwrap(), h(3));
}

#[test]
fn original_pending_set_best_chain_failure_sets_invalid_retains_pending_and_checkpoint_message_pending(
) {
    let (checkpoint, pubkey) = checkpoint_h3();
    let mut store = SqliteCheckpointStore::open_in_memory(h(1)).unwrap();
    let mut initial_chain = chain();
    initial_chain.pop();
    store
        .process_sync_checkpoint(&checkpoint, &pubkey, &initial_chain, |_| true)
        .unwrap();
    let accepted = store
        .accept_pending_sync_checkpoint(&chain(), |_| false)
        .unwrap();
    assert!(!accepted);
    assert_eq!(store.hash_invalid_checkpoint().unwrap(), h(3));
    assert_eq!(store.hash_pending_checkpoint().unwrap(), h(3));
    assert_eq!(
        store.checkpoint_message_pending().unwrap().serialize(),
        checkpoint.serialize()
    );
    assert_eq!(store.hash_sync_checkpoint().unwrap(), h(1));
}

#[test]
fn original_accept_pending_injected_write_failure_rolls_back_checkpoint_message_and_pending_clear()
{
    let (checkpoint, pubkey) = checkpoint_h3();
    let mut store = SqliteCheckpointStore::open_in_memory(h(1)).unwrap();
    let mut initial_chain = chain();
    initial_chain.pop();
    store
        .process_sync_checkpoint(&checkpoint, &pubkey, &initial_chain, |_| true)
        .unwrap();
    let before = store.snapshot().unwrap();
    let result = store.accept_pending_sync_checkpoint_injected(
        &chain(),
        |_| true,
        Some(CheckpointFailure::BeforeCommit),
    );
    assert!(matches!(
        result,
        Err(SqliteCheckpointError::InjectedWriteFailure)
    ));
    assert_eq!(store.snapshot().unwrap(), before);
}
