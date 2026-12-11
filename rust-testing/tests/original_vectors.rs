use unify_rust_testing::block::{Block, BlockHeader};
use unify_rust_testing::serialize::{
    hex_decode, hex_encode, Hash32, CLIENT_VERSION, POW_BLOCK_VERSION, POW_CLIENT_VERSION,
    POW_PROTOCOL_VERSION, POW_TX_VERSION, PROTOCOL_VERSION,
};
use unify_rust_testing::transaction::{OutPoint, StreamOptions, Transaction, TxIn, TxOut};

fn original_sample(version: i32) -> Transaction {
    let mut tx = Transaction::new();
    tx.version = version;
    tx.time = 0x1234_5678;
    tx.lock_time = 0xaabb_ccdd;
    tx.vin.push(TxIn::new(
        OutPoint::new(Hash32::from_wire_bytes([0x5a; 32]), 7),
        vec![1, 2, 3, 4],
        0x1122_3344,
    ));
    tx.vout.push(TxOut::new(123_456_789, vec![0x51, 0x52]));
    tx
}

fn original_block() -> Block {
    let mut first = original_sample(4);
    first.time = 1;
    let mut second = original_sample(4);
    second.time = 2;

    Block {
        header: BlockHeader {
            version: 3,
            prev_block: Hash32::from_wire_bytes([1; 32]),
            merkle_root: Hash32::from_wire_bytes([2; 32]),
            time: 3,
            bits: 4,
            nonce: 5,
        },
        transactions: vec![first, second],
        block_sig: vec![3, 4, 5],
    }
}

fn read_vectors() -> Option<std::collections::BTreeMap<String, String>> {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/original_vectors.txt");
    let data = std::fs::read_to_string(path).ok()?;
    let mut out = std::collections::BTreeMap::new();
    for line in data.lines() {
        if let Some((key, value)) = line.split_once('=') {
            out.insert(key.to_string(), value.to_string());
        }
    }
    Some(out)
}

fn assert_key(v: &std::collections::BTreeMap<String, String>, key: &str, actual: String) {
    let expected = v
        .get(key)
        .unwrap_or_else(|| panic!("missing original vector {key}"));
    assert_eq!(actual, *expected, "key={key}");
}

#[test]
fn generated_original_cpp_vectors_match_when_present() {
    let Some(v) = read_vectors() else {
        eprintln!("original_vectors.txt not generated; skipping differential test");
        return;
    };

    let tx4 = original_sample(4);
    let tx4_bytes = tx4.serialize(StreamOptions::NETWORK);
    assert_key(&v, "tx4.ser", hex_encode(&tx4_bytes));
    assert_key(&v, "tx4.hash", tx4.hash().to_display_hex());
    assert_key(&v, "tx4.hash_raw", hex_encode(&tx4.hash().0));
    assert_key(&v, "tx4.size", tx4_bytes.len().to_string());
    let tx4_copy = Transaction::deserialize(
        &hex_decode(v.get("tx4.ser").unwrap()).unwrap(),
        StreamOptions::NETWORK,
    )
    .unwrap();
    assert_key(
        &v,
        "tx4.roundtrip",
        hex_encode(&tx4_copy.serialize(StreamOptions::NETWORK)),
    );
    assert_key(&v, "tx4.roundtrip_hash", tx4_copy.hash().to_display_hex());
    assert_eq!(tx4_copy.serialize(StreamOptions::NETWORK), tx4_bytes);

    let tx3 = original_sample(3);
    let tx3_bytes = tx3.serialize(StreamOptions::NETWORK);
    assert_key(&v, "tx3.ser", hex_encode(&tx3_bytes));
    assert_key(&v, "tx3.hash", tx3.hash().to_display_hex());
    assert_key(&v, "tx3.hash_raw", hex_encode(&tx3.hash().0));

    assert_key(
        &v,
        "tx4.disk",
        hex_encode(&tx4.serialize(StreamOptions::DISK_CURRENT)),
    );
    assert_key(&v, "client_version", CLIENT_VERSION.to_string());
    assert_key(&v, "pow_client_version", POW_CLIENT_VERSION.to_string());
    assert_key(&v, "pow_protocol_version", POW_PROTOCOL_VERSION.to_string());
    assert_key(&v, "protocol_version", PROTOCOL_VERSION.to_string());
    assert_key(&v, "pow_tx_version", POW_TX_VERSION.to_string());

    let mut block = original_block();
    let block_bytes = block.serialize(StreamOptions::NETWORK);
    assert_key(&v, "block.ser", hex_encode(&block_bytes));
    assert_key(&v, "block.hash", block.hash().to_display_hex());
    assert_key(&v, "block.hash_raw", hex_encode(&block.hash().0));

    let merkle = block.build_merkle_root();
    assert_key(&v, "block.merkle", merkle.to_display_hex());
    assert_key(&v, "block.merkle_raw", hex_encode(&merkle.0));
    block.header.merkle_root = merkle;
    assert_key(
        &v,
        "block.with_merkle.ser",
        hex_encode(&block.serialize(StreamOptions::NETWORK)),
    );
    assert_key(&v, "block.with_merkle.hash", block.hash().to_display_hex());

    let block_copy = Block::deserialize(
        &hex_decode(v.get("block.ser").unwrap()).unwrap(),
        StreamOptions::NETWORK,
    )
    .unwrap();
    assert_key(
        &v,
        "block.roundtrip",
        hex_encode(&block_copy.serialize(StreamOptions::NETWORK)),
    );
    assert_eq!(block_copy.serialize(StreamOptions::NETWORK), block_bytes);
    let _ = POW_BLOCK_VERSION;
}
