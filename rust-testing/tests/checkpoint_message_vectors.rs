use unify_rust_testing::checkpoint_message::*;
use unify_rust_testing::hash::double_sha256;
use unify_rust_testing::serialize::Hash32;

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

#[test]
fn original_unsigned_and_sync_checkpoint_serialization() {
    let unsigned = UnsignedSyncCheckpoint {
        n_version: 1,
        hash_checkpoint: h(2),
    };
    let bytes = unsigned.serialize();
    assert_eq!(bytes.len(), 36);
    let mut expected = vec![1, 0, 0, 0];
    expected.extend_from_slice(&h(2).0);
    assert_eq!(bytes, expected);
    assert_eq!(
        UnsignedSyncCheckpoint::deserialize(&bytes).unwrap(),
        unsigned
    );
    let checkpoint = SyncCheckpoint {
        unsigned,
        vch_msg: bytes.clone(),
        vch_sig: vec![1, 2, 3],
    };
    let serialized = checkpoint.serialize();
    let checkpoint_copy = SyncCheckpoint::deserialize(&serialized).unwrap();
    assert_eq!(checkpoint_copy.vch_msg, bytes);
    assert_eq!(checkpoint_copy.vch_sig, vec![1, 2, 3]);
    assert_eq!(checkpoint.hash(), checkpoint_copy.hash());
}
#[test]
fn original_signed_checkpoint_generated_key_vector() {
    let secret = secp256k1::SecretKey::from_slice(&[1; 32]).unwrap();
    let secp = secp256k1::Secp256k1::new();
    let public = secp256k1::PublicKey::from_secret_key(&secp, &secret);
    let unsigned = UnsignedSyncCheckpoint {
        n_version: 1,
        hash_checkpoint: h(3),
    };
    let vch_msg = unsigned.serialize();
    let digest = double_sha256(&vch_msg);
    let msg = secp256k1::Message::from_digest(digest);
    let vch_sig = secp.sign_ecdsa(&msg, &secret).serialize_der().to_vec();
    let checkpoint = SyncCheckpoint {
        unsigned,
        vch_msg,
        vch_sig,
    };
    assert!(checkpoint.check_signature_with_pubkey(&public.serialize()));
    assert!(!checkpoint.check_signature_with_pubkey(
        &secp256k1::PublicKey::from_secret_key(
            &secp,
            &secp256k1::SecretKey::from_slice(&[2; 32]).unwrap()
        )
        .serialize()
    ));
    let extracted = checkpoint
        .check_signature_and_extract(&public.serialize())
        .unwrap();
    assert_eq!(extracted.hash_checkpoint, h(3));
}

#[test]
fn original_check_sync() {
    let chain = chain();
    let sync = h(1);
    assert!(check_sync(&chain, &sync, 1, &h(2)));
}
#[test]
fn check_sync_heights_and_conflicts() {
    let chain = chain();
    let sync = h(1); // h1 currently height1
    assert!(check_sync(&chain, &sync, 0, &h(1))); // nHeight==sync.height and hash matches
    assert!(!check_sync(&chain, &sync, 0, &h(0))); // same height conflict
    assert!(check_sync(&chain, &sync, 1, &h(2))); // descendant h2
    assert!(check_sync(&chain, &sync, 1, &h(3))); // alternate h3 is also a descendant of current checkpoint
    assert!(!check_sync(&chain, &sync, 0, &h(0))); // same height as sync, wrong hash
}

#[test]
fn original_wanted_by_pending_and_wanted_by_orphan_chain_walk() {
    // Orphan chain: h10 (prev h9, unknown) <- h11 (prev h10) <- h12 (prev h11)
    let mut orphans = std::collections::BTreeMap::new();
    orphans.insert(h(10), h(9));
    orphans.insert(h(11), h(10));
    orphans.insert(h(12), h(11));

    assert_eq!(wanted_by_orphan(&orphans, &h(12)), h(9)); // first orphan's prev
    assert_eq!(wanted_by_orphan(&orphans, &h(11)), h(9));
    assert_eq!(wanted_by_orphan(&orphans, &h(10)), h(9));
    assert_eq!(wanted_by_orphan(&orphans, &h(99)), Hash32::ZERO);

    // Pending = h12: wanted hashes are h12 itself and h9 (orphan root prev).
    assert!(wanted_by_pending_sync_checkpoint(
        Some(&h(12)),
        &h(12),
        &orphans
    ));
    assert!(wanted_by_pending_sync_checkpoint(
        Some(&h(12)),
        &h(9),
        &orphans
    ));
    assert!(!wanted_by_pending_sync_checkpoint(
        Some(&h(12)),
        &h(11),
        &orphans
    ));
    assert!(!wanted_by_pending_sync_checkpoint(
        Some(&h(12)),
        &h(10),
        &orphans
    ));
    assert!(!wanted_by_pending_sync_checkpoint(
        Some(&h(12)),
        &h(8),
        &orphans
    ));

    // No pending (zero) -> never wanted, even for orphan roots.
    assert!(!wanted_by_pending_sync_checkpoint(None, &h(12), &orphans));
    assert!(!wanted_by_pending_sync_checkpoint(
        Some(&Hash32::ZERO),
        &h(9),
        &orphans
    ));

    // Pending not in orphan map: only exact hash matches.
    assert!(wanted_by_pending_sync_checkpoint(
        Some(&h(20)),
        &h(20),
        &orphans
    ));
    assert!(!wanted_by_pending_sync_checkpoint(
        Some(&h(20)),
        &h(9),
        &orphans
    ));
}

#[test]
fn original_should_ask_for_pending_sync_checkpoint_gates() {
    let c = chain();
    let mut orphans = std::collections::BTreeMap::new();
    orphans.insert(h(10), h(9));

    let pending = h(20);
    assert!(should_ask_for_pending_sync_checkpoint(
        true,
        Some(&pending),
        &c,
        &orphans
    ));
    assert!(!should_ask_for_pending_sync_checkpoint(
        false,
        Some(&pending),
        &c,
        &orphans
    ));
    assert!(!should_ask_for_pending_sync_checkpoint(
        true, None, &c, &orphans
    ));
    assert!(!should_ask_for_pending_sync_checkpoint(
        true,
        Some(&Hash32::ZERO),
        &c,
        &orphans
    ));
    // Already in mapBlockIndex.
    assert!(!should_ask_for_pending_sync_checkpoint(
        true,
        Some(&h(2)),
        &c,
        &orphans
    ));
    // Already orphan.
    assert!(!should_ask_for_pending_sync_checkpoint(
        true,
        Some(&h(10)),
        &c,
        &orphans
    ));
}

#[test]
fn original_send_sync_checkpoint_sign_process_relay_and_key_failures() {
    let secp = secp256k1::Secp256k1::new();
    let secret = secp256k1::SecretKey::from_slice(&[9u8; 32]).unwrap();
    let public = secp256k1::PublicKey::from_secret_key(&secp, &secret);

    // Empty / invalid secret -> None (original error paths).
    assert_eq!(sign_sync_checkpoint(&h(2), &[]), None);
    assert_eq!(sign_sync_checkpoint(&h(2), &[1, 2, 3]), None);
    assert_eq!(sign_sync_checkpoint(&h(2), &[0u8; 32]), None);

    let signed = sign_sync_checkpoint(&h(2), &[9u8; 32]).unwrap();
    assert_eq!(signed.unsigned.n_version, 1);
    assert_eq!(signed.unsigned.hash_checkpoint, h(2));
    assert_eq!(signed.vch_msg, signed.unsigned.serialize());
    assert!(signed.check_signature_with_pubkey(&public.serialize()));

    // Send: chain contains h(2) (main chain in fixture) -> Accepted + relayed.
    let c = chain();
    let out = send_sync_checkpoint(&h(2), &[9u8; 32], &public.serialize(), &c, &h(0)).unwrap();
    assert_eq!(
        out.process,
        ProcessCheckpointOutcome::Accepted {
            needs_set_best_chain: false,
            hash_checkpoint: h(2),
        }
    );
    assert!(out.relayed);
    assert_eq!(out.checkpoint, signed);

    // Unknown checkpoint hash -> Pending, not relayed.
    let out = send_sync_checkpoint(&h(99), &[9u8; 32], &public.serialize(), &c, &h(0)).unwrap();
    assert!(matches!(
        out.process,
        ProcessCheckpointOutcome::Pending { .. }
    ));
    assert!(!out.relayed);

    // Wrong pubkey -> signature fails -> Rejected, not relayed.
    let other = secp256k1::PublicKey::from_secret_key(
        &secp,
        &secp256k1::SecretKey::from_slice(&[8u8; 32]).unwrap(),
    );
    let out = send_sync_checkpoint(&h(2), &[9u8; 32], &other.serialize(), &c, &h(0)).unwrap();
    assert_eq!(out.process, ProcessCheckpointOutcome::Rejected);
    assert!(!out.relayed);

    // Empty secret -> whole send fails like original.
    assert_eq!(
        send_sync_checkpoint(&h(2), &[], &public.serialize(), &c, &h(0)),
        None
    );
}

#[test]
fn original_checkpoint_relay_to_known_hash_semantics() {
    let mut known: Option<Hash32> = None;
    assert!(checkpoint_relay_to(&mut known, &h(2)));
    assert_eq!(known, Some(h(2)));
    assert!(!checkpoint_relay_to(&mut known, &h(2))); // already sent
    assert!(checkpoint_relay_to(&mut known, &h(3))); // new checkpoint hash
    assert_eq!(known, Some(h(3)));
    // Zero hash is still a distinct known value once set.
    assert!(checkpoint_relay_to(&mut known, &Hash32::ZERO));
    assert!(!checkpoint_relay_to(&mut known, &Hash32::ZERO));
}

#[test]
fn original_set_checkpoint_priv_key_test_sign_and_store_semantics() {
    let genesis = unify_rust_testing::checkpoint::genesis_hash();
    let mut state = CheckpointPrivKeyState::new();
    assert!(!state.is_set());

    // Empty / invalid keys rejected without storing.
    assert!(!state.set_checkpoint_priv_key(&[], &genesis));
    assert!(!state.set_checkpoint_priv_key(&[1, 2, 3], &genesis));
    assert!(!state.set_checkpoint_priv_key(&[0u8; 32], &genesis));
    assert!(!state.is_set());

    // Valid generated key test-signs genesis and is stored.
    assert!(state.set_checkpoint_priv_key(&[9u8; 32], &genesis));
    assert!(state.is_set());
    assert_eq!(state.str_master_priv_key, vec![9u8; 32]);

    // Stored key then signs checkpoints that verify under its pubkey.
    let secp = secp256k1::Secp256k1::new();
    let public = secp256k1::PublicKey::from_secret_key(
        &secp,
        &secp256k1::SecretKey::from_slice(&state.str_master_priv_key).unwrap(),
    );
    let signed = sign_sync_checkpoint(&h(2), &state.str_master_priv_key).unwrap();
    assert!(signed.check_signature_with_pubkey(&public.serialize()));

    // Failed replacement leaves previously stored key intact.
    assert!(!state.set_checkpoint_priv_key(&[0u8; 32], &genesis));
    assert_eq!(state.str_master_priv_key, vec![9u8; 32]);
}

#[test]
fn original_get_orphan_root_walks_to_first_orphan() {
    let mut orphans = std::collections::BTreeMap::new();
    orphans.insert(h(10), h(9));
    orphans.insert(h(11), h(10));
    orphans.insert(h(12), h(11));
    assert_eq!(get_orphan_root(&orphans, &h(12)), h(10));
    assert_eq!(get_orphan_root(&orphans, &h(11)), h(10));
    assert_eq!(get_orphan_root(&orphans, &h(10)), h(10));
    // Not in map: returns itself (original caller holds the block object).
    assert_eq!(get_orphan_root(&orphans, &h(99)), h(99));
}
