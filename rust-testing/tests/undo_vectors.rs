use unify_rust_testing::script::{OP_CHECKSIG, OP_DUP, OP_EQUAL, OP_EQUALVERIFY, OP_HASH160};
use unify_rust_testing::serialize::Hash32;
use unify_rust_testing::transaction::{TxOut, COIN};
use unify_rust_testing::undo::*;

const CENT: u64 = 1_000_000;
const COIN_U64: u64 = 100_000_000;

fn test_encode(n: u64) -> bool {
    decompress_amount(compress_amount(n)) == n
}
fn test_decode(n: u64) -> bool {
    compress_amount(decompress_amount(n)) == n
}
fn test_pair(dec: u64, enc: u64) -> bool {
    compress_amount(dec) == enc && decompress_amount(enc) == dec
}

#[test]
fn original_compress_amounts() {
    assert!(test_pair(0, 0));
    assert!(test_pair(1, 1));
    assert!(test_pair(CENT, 0x7));
    assert!(test_pair(COIN_U64, 0x9));
    assert!(test_pair(50 * COIN_U64, 0x32));
    assert!(test_pair(21000000 * COIN_U64, 0x1406f40));
    for i in 1..=100_000u64 {
        assert!(test_encode(i));
    }
    for i in 1..=10_000u64 {
        assert!(test_encode(i * CENT));
        assert!(test_encode(i * COIN_U64));
    } // original checks separate CENT/COIN loops
    for i in 1..=186_500u64 {
        assert!(test_encode(i * 50 * COIN_U64));
    }
    for i in 0..100_000u64 {
        assert!(test_decode(i));
    }
}

#[test]
fn original_varint_vectors() {
    let cases = [
        (0, "00"),
        (1, "01"),
        (127, "7f"),
        (128, "8000"),
        (255, "807f"),
        (256, "8100"),
        (16383, "fe7f"),
        (16384, "ff00"),
        (16511, "ff7f"),
        (65535, "82fe7f"),
        (4294967296u64, "8efefeff00"),
    ];
    for (n, hex) in cases {
        let bytes = unify_rust_testing::serialize::hex_decode(hex).unwrap();
        assert_eq!(varint_bytes(n), bytes, "n={n}");
        let mut pos = 0;
        assert_eq!(read_varint(&bytes, &mut pos).unwrap(), n);
        assert_eq!(pos, bytes.len());
    }
}

fn p2pkh() -> Vec<u8> {
    let mut s = vec![OP_DUP, OP_HASH160, 20];
    s.extend_from_slice(&[7; 20]);
    s.push(OP_EQUALVERIFY);
    s.push(OP_CHECKSIG);
    s
}
fn p2sh() -> Vec<u8> {
    let mut s = vec![OP_HASH160, 20];
    s.extend_from_slice(&[8; 20]);
    s.push(OP_EQUAL);
    s
}
fn p2pk_compressed() -> Vec<u8> {
    let secp = secp256k1::Secp256k1::new();
    let secret = secp256k1::SecretKey::from_slice(&[1; 32]).unwrap();
    let pubkey = secp256k1::PublicKey::from_secret_key(&secp, &secret);
    let serialized = pubkey.serialize();
    let mut s = vec![33];
    s.extend_from_slice(&serialized);
    s.push(OP_CHECKSIG);
    s
}
fn p2pk_uncompressed() -> Vec<u8> {
    let secp = secp256k1::Secp256k1::new();
    let secret = secp256k1::SecretKey::from_slice(&[1; 32]).unwrap();
    let pubkey = secp256k1::PublicKey::from_secret_key(&secp, &secret);
    let serialized = pubkey.serialize_uncompressed();
    let mut s = vec![65];
    s.extend_from_slice(&serialized);
    s.push(OP_CHECKSIG);
    s
}

fn roundtrip_script(script: &[u8]) {
    let mut serialized = Vec::new();
    script_serialize(script, &mut serialized);
    let mut pos = 0;
    let decoded = script_deserialize(&serialized, &mut pos).unwrap();
    assert_eq!(pos, serialized.len());
    assert_eq!(decoded, script);
}

#[test]
fn original_script_compressor_raw_p2pkh_p2sh_p2pk() {
    let raw = vec![OP_1_LITERAL, 2, 3, 4, OP_CHECKSIG];
    roundtrip_script(&raw);
    roundtrip_script(&p2pkh());
    roundtrip_script(&p2sh());
    roundtrip_script(&p2pk_compressed());
    roundtrip_script(&p2pk_uncompressed());
}
const OP_1_LITERAL: u8 = 0x51;

#[test]
fn original_block_undo_roundtrip_checksum_disk() {
    let undo = BlockUndoSerial {
        vtxundo: vec![TxUndoSerial {
            vprevout: vec![
                TxInUndoSerial {
                    txout: TxOut::new(123_456_789, p2pkh()),
                    f_coin_base: true,
                    n_height: 5000,
                    n_version: 4,
                },
                TxInUndoSerial {
                    txout: TxOut::new(COIN, vec![1, 2, 3]),
                    f_coin_base: false,
                    n_height: 1,
                    n_version: 4,
                },
            ],
        }],
    };
    let serialized = serialize_block_undo(&undo);
    let decoded = deserialize_block_undo(&serialized).unwrap();
    assert_eq!(decoded, undo);
    let hash = Hash32::from_wire_bytes([9; 32]);
    let checksum = block_undo_checksum(&hash, &serialized);
    assert!(verify_block_undo_checksum(&hash, &serialized, &checksum));
    let (record, _payload_pos) = block_undo_disk_record(&hash, &undo);
    let payload = &record[8..];
    let payload_len = payload.len();
    let split = payload_len - 32;
    let payload_serialized = &payload[..split];
    let payload_checksum = Hash32::from_wire_bytes(payload[split..].try_into().unwrap());
    assert_eq!(payload_serialized, serialized);
    assert!(verify_block_undo_checksum(
        &hash,
        payload_serialized,
        &payload_checksum
    ));
    let n_size = u32::from_le_bytes(record[4..8].try_into().unwrap());
    assert_eq!(n_size as usize, serialized.len() + 32);
    assert_eq!(&record[..4], &PCH_MESSAGE_START);
}

#[test]
fn disk_record_checksum_verified_read_roundtrip() {
    let undo = BlockUndoSerial {
        vtxundo: vec![TxUndoSerial {
            vprevout: vec![TxInUndoSerial {
                txout: TxOut::new(123_456_789, p2pkh()),
                f_coin_base: true,
                n_height: 5000,
                n_version: 4,
            }],
        }],
    };
    let hash = Hash32::from_wire_bytes([9; 32]);
    let (record, payload_pos) = block_undo_disk_record(&hash, &undo);
    let payload = &record[payload_pos as usize..];
    let decoded = read_block_undo_disk_payload(payload, &hash).unwrap();
    assert_eq!(decoded, undo);
    let mut corrupted = payload.to_vec();
    corrupted[0] ^= 1;
    assert!(read_block_undo_disk_payload(&corrupted, &hash).is_err());
}

#[test]
fn original_generated_block_undo_vector() {
    let undo = BlockUndoSerial {
        vtxundo: vec![TxUndoSerial {
            vprevout: vec![
                TxInUndoSerial {
                    txout: TxOut::new(123_456_789, p2pkh()),
                    f_coin_base: true,
                    n_height: 5000,
                    n_version: 4,
                },
                TxInUndoSerial {
                    txout: TxOut::new(COIN, vec![1, 2, 3]),
                    f_coin_base: false,
                    n_height: 1,
                    n_version: 4,
                },
            ],
        }],
    };
    let serialized = serialize_block_undo(&undo);
    let serialized_hex = unify_rust_testing::serialize::hex_encode(&serialized);
    assert_eq!(
        serialized_hex,
        "0102cd11048390e7ea3d00070707070707070707070707070707070707070702040909010203"
    );
    let hash = Hash32::from_wire_bytes([9; 32]);
    let checksum = block_undo_checksum(&hash, &serialized).to_display_hex();
    assert_eq!(
        checksum,
        "b3e28a9d2fa4b18c0af255471f23a360df15679006d0736f8620df5cb1d9001d"
    );
}
