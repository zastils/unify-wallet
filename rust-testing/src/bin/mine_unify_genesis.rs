use unify_rust_testing::block::{Block, BlockHeader};
use unify_rust_testing::hash::double_sha256;
use unify_rust_testing::proof_of_work::{get_pow_hash, set_compact, hash_to_bigint};
use unify_rust_testing::serialize::Hash32;
use unify_rust_testing::transaction::{OutPoint, Transaction, TxIn, TxOut, COIN};

fn decode_hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i+2], 16).unwrap()).collect()
}
fn p2pkh(hash160_hex: &str) -> Vec<u8> {
    let h = decode_hex(hash160_hex);
    let mut s = Vec::with_capacity(25);
    s.push(0x76); s.push(0xa9); s.push(0x14);
    s.extend_from_slice(&h);
    s.push(0x88); s.push(0xac);
    s
}

fn main() {
    let message = b"UNIFY 2026-12-23 own genesis";
    let mut script_sig = Vec::new();
    // CScript() << 486604799 << CBigNum(4) << vector<unsigned char>(message)
    // Minimal push encoding: 4-byte little endian for 486604799 (0x1D00FFFF)
    script_sig.push(4);
    script_sig.extend_from_slice(&486604799u32.to_le_bytes());
    // CBigNum(4) push
    script_sig.push(1);
    script_sig.push(4);
    // message push (length < 0x4c)
    script_sig.push(message.len() as u8);
    script_sig.extend_from_slice(message);

    let mut tx = Transaction {
        version: 1,
        vin: vec![TxIn {
            prevout: OutPoint { hash: Hash32::ZERO, n: u32::MAX },
            script_sig,
            sequence: u32::MAX,
        }],
        vout: vec![
            TxOut { value: 420_000 * COIN, script_pub_key: p2pkh("62991369afe2f5fff740b52fae2856425c5b0169") }, // 2% owner
            TxOut { value: 1_680_000 * COIN, script_pub_key: p2pkh("08dcd02ad4f6c018740e4f12230aa09486285cb8") }, // 8% rewards/giveaway
        ],
        lock_time: 0,
        time: 1_776_528_000, // 2026-12-23 00:00:00 UTC
    };

    let merkle = tx.hash();
    let mut header = BlockHeader {
        version: 1,
        prev_block: Hash32::ZERO,
        merkle_root: merkle.clone(),
        time: 1_776_528_000,
        bits: 0x1e0ffff0,
        nonce: 0,
    };

    let target = set_compact(header.bits);
    loop {
        let pow = get_pow_hash(&header);
        if hash_to_bigint(&pow) <= target {
            break;
        }
        header.nonce = header.nonce.wrapping_add(1);
        if header.nonce == 0 {
            header.time += 1;
            tx.time = header.time;
            header.merkle_root = tx.hash();
        }
    }

    let block = Block { header: header.clone(), transactions: vec![tx], block_sig: vec![] };
    println!("genesis_hash={}", header.hash());
    println!("genesis_pow_hash={}", get_pow_hash(&header));
    println!("merkle_root={}", header.merkle_root);
    println!("nonce={}", header.nonce);
    println!("time={}", header.time);
    println!("bits={:#x}", header.bits);
    println!("tx_hash={}", block.transactions[0].hash());
    println!("tx_count={}", block.transactions.len());
    println!("premine_total={}", 2_100_000u64 * 100_000_000u64);

}
