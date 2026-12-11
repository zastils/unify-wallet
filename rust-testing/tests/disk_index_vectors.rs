use unify_rust_testing::disk_index::*;
use unify_rust_testing::serialize::Hash32;
use unify_rust_testing::serialize::CLIENT_VERSION;
use unify_rust_testing::transaction::OutPoint;

fn h(n: u8) -> Hash32 {
    Hash32::from_wire_bytes([n; 32])
}

fn base() -> DiskBlockIndex {
    let mut index = DiskBlockIndex::new();
    index.header.version = 3;
    index.n_height = 5000;
    index.header.merkle_root = h(2);
    index.header.time = 1497449710;
    index.header.bits = 0x1a2b3c4d;
    index.header.nonce = 99;
    index.n_mint = 12345;
    index.n_money_supply = 123456789;
    index.hash_prev = h(1);
    index.hash_proof = h(3);
    index
}

#[test]
fn original_disk_block_index_pow_roundtrip_and_conditionals() {
    let mut index = base();
    index.n_status = BLOCK_VALID_SCRIPTS | BLOCK_HAVE_DATA | BLOCK_HAVE_UNDO;
    index.n_tx = 123;
    index.n_file = 1;
    index.n_data_pos = 456;
    index.n_undo_pos = 789;
    index.n_flags = BLOCK_STAKE_MODIFIER;
    index.n_stake_modifier = 0xaabbccdd11223344;
    let serialized = serialize_disk_block_index(&index).unwrap();
    let decoded = deserialize_disk_block_index(&serialized).unwrap();
    assert_eq!(decoded, index);
    let mut minimal = base();
    minimal.n_status = BLOCK_VALID_HEADER;
    let minimal_serialized = serialize_disk_block_index(&minimal).unwrap();
    let minimal_decoded = deserialize_disk_block_index(&minimal_serialized).unwrap();
    assert_eq!(minimal_decoded, minimal);
}

#[test]
fn disk_block_index_conditionals_and_pos() {
    let mut pos = base();
    pos.n_flags = 1; // BLOCK_PROOF_OF_STAKE
    pos.prevout_stake = OutPoint::new(h(4), 7);
    pos.n_stake_time = 123;
    let serialized = serialize_disk_block_index(&pos).unwrap();
    let decoded = deserialize_disk_block_index(&serialized).unwrap();
    assert_eq!(decoded, pos);
    let mut with_data = base();
    with_data.n_status = BLOCK_HAVE_DATA;
    with_data.n_file = 1;
    with_data.n_data_pos = 2;
    let serialized = serialize_disk_block_index(&with_data).unwrap();
    assert_eq!(
        deserialize_disk_block_index(&serialized).unwrap(),
        with_data
    );
}

fn original_generated_pow() -> DiskBlockIndex {
    let mut index = base();
    index.n_status = BLOCK_VALID_SCRIPTS | BLOCK_HAVE_DATA | BLOCK_HAVE_UNDO;
    index.n_tx = 123;
    index.n_file = 1;
    index.n_data_pos = 456;
    index.n_undo_pos = 789;
    index.n_flags = BLOCK_STAKE_MODIFIER;
    index.n_stake_modifier = 0xaabbccdd11223344;
    index
}

fn original_generated_pos() -> DiskBlockIndex {
    let mut index = original_generated_pow();
    index.n_flags = 1 | BLOCK_STAKE_MODIFIER;
    index.prevout_stake = OutPoint::new(h(4), 7);
    index.n_stake_time = 123;
    index
}

#[test]
fn original_generated_disk_block_index_pow_byte_vector() {
    let index = original_generated_pow();
    let serialized = serialize_disk_block_index(&index).unwrap();
    let expected = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/disk_index_pow.hex"
    ))
    .unwrap();
    let expected = expected.trim();
    let actual = unify_rust_testing::serialize::hex_encode(&serialized);
    assert_eq!(actual, expected);
    assert_eq!(serialized.len(), 152);
    assert_eq!(deserialize_disk_block_index(&serialized).unwrap(), index);
}

#[test]
fn original_generated_disk_block_index_pos_byte_vector() {
    let index = original_generated_pos();
    let serialized = serialize_disk_block_index(&index).unwrap();
    let expected = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/disk_index_pos.hex"
    ))
    .unwrap();
    let expected = expected.trim();
    let actual = unify_rust_testing::serialize::hex_encode(&serialized);
    assert_eq!(actual, expected);
    assert_eq!(serialized.len(), 192);
    assert_eq!(deserialize_disk_block_index(&serialized).unwrap(), index);
}

#[test]
fn original_disk_block_index_ser_get_hash_omits_only_initial_version() {
    let index = original_generated_pow();
    let full = serialize_disk_block_index(&index).unwrap();
    let get_hash = serialize_disk_block_index_with_flags(&index, true).unwrap();
    let version_prefix_len = unify_rust_testing::undo::varint_bytes(CLIENT_VERSION as u64).len();
    assert_eq!(&full[version_prefix_len..], &get_hash[..]);
    assert_eq!(get_hash.len() + version_prefix_len, full.len());
    let _ = full[0];
}

#[test]
fn original_generated_disk_block_index_get_hash() {
    let pow_hash = disk_block_index_get_hash(&original_generated_pow());
    let pos_hash = disk_block_index_get_hash(&original_generated_pos());
    let expected = "84908b278337c4df503178919760ce4b499db5961b84c81c4c7d4d6ebe00435b";
    assert_eq!(pow_hash.to_display_hex(), expected);
    assert_eq!(pos_hash.to_display_hex(), expected);
}
