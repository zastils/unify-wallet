use unify_rust_testing::proof_of_work::{get_pow_hash, hash_to_bigint, set_compact};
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
    let message = b"UNIFY 2026-12-26 new-genesis premine-reset v5";
    let mut script_sig = Vec::new();
    script_sig.push(4);
    script_sig.extend_from_slice(&486604799u32.to_le_bytes());
    script_sig.push(1);
    script_sig.push(4);
    script_sig.push(message.len() as u8);
    script_sig.extend_from_slice(message);

    let ntime: u32 = 1_798_240_000;
    let mut tx = Transaction {
        version: 1,
        vin: vec![TxIn {
            prevout: OutPoint { hash: Hash32::ZERO, n: u32::MAX },
            script_sig,
            sequence: u32::MAX,
        }],
        vout: vec![
            TxOut { value: 2_100_000 * COIN, script_pub_key: p2pkh("d8197abdc040e5905649506cb6b08ae57bae94a0") },
        ],
        lock_time: 0,
        time: ntime,
    };

    let merkle = tx.hash();
    let mut header = unify_rust_testing::block::BlockHeader {
        version: 1,
        prev_block: Hash32::ZERO,
        merkle_root: merkle.clone(),
        time: ntime,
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

    println!("genesis_hash={}", header.hash());
    println!("genesis_pow_hash={}", get_pow_hash(&header));
    println!("merkle_root={}", header.merkle_root);
    println!("nonce={}", header.nonce);
    println!("time={}", header.time);
    println!("bits={:#x}", header.bits);
    println!("tx_hash={}", tx.hash());
    println!("premine_total={}", 2_100_000u64 * 100_000_000u64);
}
