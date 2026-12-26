//! Original Unify `base58.h`: Base58 + Base58Check encoding and
//! `CBitcoinAddress` version bytes. Testing only; no wallet handling.

use crate::hash::double_sha256;

const ALPHABET: &[u8; 58] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

fn alphabet_index(c: u8) -> Option<u32> {
    ALPHABET.iter().position(|&a| a == c).map(|i| i as u32)
}

/// Original `EncodeBase58`: leading zero bytes become leading '1's.
pub fn encode_base58(data: &[u8]) -> String {
    let mut digits: Vec<u32> = Vec::new();
    for &byte in data {
        let mut carry = byte as u32;
        for d in digits.iter_mut() {
            let val = (*d << 8) + carry;
            *d = val % 58;
            carry = val / 58;
        }
        while carry > 0 {
            digits.push(carry % 58);
            carry /= 58;
        }
    }
    let mut s = String::new();
    for _ in data.iter().take_while(|&&b| b == 0) {
        s.push('1');
    }
    for d in digits.iter().rev() {
        s.push(ALPHABET[*d as usize] as char);
    }
    s
}

/// Original `DecodeBase58`: rejects characters outside the alphabet.
pub fn decode_base58(s: &str) -> Option<Vec<u8>> {
    let mut bytes: Vec<u32> = Vec::new();
    for c in s.bytes() {
        let mut carry = alphabet_index(c)?;
        for b in bytes.iter_mut() {
            let val = (*b * 58) + carry;
            *b = val % 256;
            carry = val / 256;
        }
        while carry > 0 {
            bytes.push(carry % 256);
            carry /= 256;
        }
    }
    let leading_ones = s.bytes().take_while(|&b| b == b'1').count();
    let mut result: Vec<u8> = vec![0; leading_ones];
    result.extend(bytes.iter().rev().map(|b| *b as u8));
    Some(result)
}

/// Original `EncodeBase58Check`: `[version] + data + first4(SHA256d)`.
pub fn encode_base58check(version: u8, data: &[u8]) -> String {
    let mut payload = vec![version];
    payload.extend_from_slice(data);
    let checksum = double_sha256(&payload);
    payload.extend_from_slice(&checksum[..4]);
    encode_base58(&payload)
}

/// Original `DecodeBase58Check`: returns `(version, data)`, verifying checksum.
pub fn decode_base58check(s: &str) -> Option<(u8, Vec<u8>)> {
    let decoded = decode_base58(s)?;
    if decoded.len() < 5 {
        return None;
    }
    let (payload, checksum) = decoded.split_at(decoded.len() - 4);
    if double_sha256(payload)[..4] != *checksum {
        return None;
    }
    Some((payload[0], payload[1..].to_vec()))
}

/// Original `CBitcoinAddress` version bytes.
pub const PUBKEY_ADDRESS: u8 = 70; // UNIFY mainnet pubkey hash version (matches C++ node)
pub const SCRIPT_ADDRESS: u8 = 5;
pub const PUBKEY_ADDRESS_TEST: u8 = 111;
pub const SCRIPT_ADDRESS_TEST: u8 = 196;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressKind {
    PubKey,
    Script,
}

/// Original `CBitcoinSecret` version bytes:
/// `PUBKEY_ADDRESS + 128` mainnet, `PUBKEY_ADDRESS_TEST + 128` testnet.
pub const PRIVKEY_ADDRESS: u8 = 196;
pub const PRIVKEY_ADDRESS_TEST: u8 = 239;

/// Original `CBitcoinSecret::SetKey`: version + 32-byte secret, plus a
/// trailing `0x01` byte when compressed. Invalid secrets return `None`
/// (original asserts `IsValid`).
pub fn encode_bitcoin_secret(
    secret: &[u8; 32],
    f_compressed: bool,
    f_test_net: bool,
) -> Option<String> {
    secp256k1::SecretKey::from_slice(secret).ok()?;
    let version = if f_test_net {
        PRIVKEY_ADDRESS_TEST
    } else {
        PRIVKEY_ADDRESS
    };
    let mut data = secret.to_vec();
    if f_compressed {
        data.push(1);
    }
    Some(encode_base58check(version, &data))
}

/// Original `CBitcoinSecret::GetKey`: version must match the network;
/// secret is the first 32 payload bytes; compressed iff payload longer
/// than 32 and byte 32 is `1`. Payloads under 32 bytes are rejected
/// (original would read out of bounds).
pub fn decode_bitcoin_secret(s: &str, f_test_net: bool) -> Option<(Vec<u8>, bool)> {
    let expected = if f_test_net {
        PRIVKEY_ADDRESS_TEST
    } else {
        PRIVKEY_ADDRESS
    };
    let (version, data) = decode_base58check(s)?;
    if version != expected || data.len() < 32 {
        return None;
    }
    secp256k1::SecretKey::from_slice(&data[..32]).ok()?;
    let f_compressed = data.len() > 32 && data[32] == 1;
    Some((data[..32].to_vec(), f_compressed))
}

/// Encode a 20-byte hash160 (`CKeyID`/`CScriptID`) as a Unify address.
pub fn encode_address(kind: AddressKind, hash160: &[u8; 20], f_test_net: bool) -> String {
    let version = match (kind, f_test_net) {
        (AddressKind::PubKey, false) => PUBKEY_ADDRESS,
        (AddressKind::PubKey, true) => PUBKEY_ADDRESS_TEST,
        (AddressKind::Script, false) => SCRIPT_ADDRESS,
        (AddressKind::Script, true) => SCRIPT_ADDRESS_TEST,
    };
    encode_base58check(version, hash160)
}

/// Original `CBitcoinAddress::IsValid` + decode: version must match the
/// network (testnet versions only on testnet and vice versa) and the
/// payload must be exactly 20 bytes.
pub fn decode_address(s: &str, f_test_net: bool) -> Option<(AddressKind, [u8; 20])> {
    let (version, data) = decode_base58check(s)?;
    if data.len() != 20 {
        return None;
    }
    let kind = match version {
        PUBKEY_ADDRESS if !f_test_net => AddressKind::PubKey,
        SCRIPT_ADDRESS if !f_test_net => AddressKind::Script,
        PUBKEY_ADDRESS_TEST if f_test_net => AddressKind::PubKey,
        SCRIPT_ADDRESS_TEST if f_test_net => AddressKind::Script,
        _ => return None,
    };
    let mut out = [0u8; 20];
    out.copy_from_slice(&data);
    Some((kind, out))
}
