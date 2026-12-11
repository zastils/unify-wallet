use unify_rust_testing::serialize::Hash32;
use unify_rust_testing::stake_modifier::*;

fn hash_byte(value: u32) -> Hash32 {
    Hash32::from_wire_bytes([(value & 0xff) as u8; 32])
}

fn hash_u64(value: u64) -> Hash32 {
    let mut bytes = [0u8; 32];
    bytes[..8].copy_from_slice(&value.to_le_bytes());
    Hash32::from_wire_bytes(bytes)
}

fn original_synthetic_chain() -> Vec<StakeBlockIndex> {
    let n_blocks = 1000;
    let mut chain = Vec::with_capacity(n_blocks + 1);
    for i in 0..=n_blocks {
        let i32 = i as i32;
        let mut flags = 0;
        if i == 0 {
            flags |= BLOCK_STAKE_MODIFIER;
        }
        if i % 2 == 1 {
            flags |= BLOCK_PROOF_OF_STAKE | BLOCK_STAKE_ENTROPY;
        }
        chain.push(StakeBlockIndex {
            hash: hash_u64(i as u64),
            prev: if i == 0 { None } else { Some(i - 1) },
            height: i32,
            time: (i as i64) * 60,
            hash_proof: hash_byte(((i % 251) + 1) as u32),
            flags,
            stake_modifier: if i == 0 { 0x0000_0000_0e00_670b } else { 0 },
            stake_entropy_bit: (i % 2) as u32,
        });
    }
    chain
}

#[test]
fn generated_original_stake_modifier_vector_matches() {
    let data = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/data/original_stake_vector.txt"),
    )
    .expect("original synthetic vector");
    let mut values = std::collections::BTreeMap::new();
    for line in data.lines() {
        if let Some((key, value)) = line.split_once('=') {
            values.insert(key, value);
        }
    }
    let expected_modifier: u64 = values["stake.modifier"].parse().unwrap();
    let expected_generated = values["stake.generated"] == "1";

    let chain = original_synthetic_chain();
    let result = compute_next_stake_modifier(&chain, Some(chain.len() - 1)).unwrap();
    assert_eq!(result.stake_modifier, expected_modifier);
    assert_eq!(result.generated_stake_modifier, expected_generated);
}
