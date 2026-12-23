use std::fs;
use std::path::{Path, PathBuf};

use secp256k1::{Secp256k1, SecretKey, PublicKey};
use sha2::{Digest, Sha256};

use crate::base58::{encode_base58check, PUBKEY_ADDRESS};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct StoredKey {
    pub label: String,
    pub address: String,
    pub privkey_hex: String, // 32-byte secret hex (unencrypted local test wallet)
    pub compressed: bool,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct WalletFile {
    pub keys: Vec<StoredKey>,
}

fn hash160(data: &[u8]) -> [u8; 20] {
    let sha = Sha256::digest(data);
    let rip = ripemd::Ripemd160::digest(sha);
    let mut out = [0u8; 20];
    out.copy_from_slice(&rip);
    out
}

pub fn address_for_secret(secret: &[u8; 32], compressed: bool) -> Result<String, String> {
    let secp = Secp256k1::new();
    let sk = SecretKey::from_slice(secret).map_err(|e| e.to_string())?;
    let pk = PublicKey::from_secret_key(&secp, &sk);
    let pk_bytes = if compressed { pk.serialize().to_vec() } else { pk.serialize_uncompressed().to_vec() };
    let h = hash160(&pk_bytes);
    Ok(encode_base58check(PUBKEY_ADDRESS, &h))
}

pub fn import_hex_key(wallet: &mut WalletFile, label: &str, hex_secret: &str, compressed: bool) -> Result<String, String> {
    let bytes = hex_decode(hex_secret.trim())?;
    if bytes.len() != 32 { return Err("private key must be 32 bytes hex".into()); }
    let mut secret = [0u8; 32];
    secret.copy_from_slice(&bytes);
    let address = address_for_secret(&secret, compressed)?;
    if !wallet.keys.iter().any(|k| k.address == address) {
        wallet.keys.push(StoredKey { label: label.to_string(), address: address.clone(), privkey_hex: hex_encode(&secret), compressed });
    }
    Ok(address)
}

pub fn import_wif_key(wallet: &mut WalletFile, label: &str, wif: &str) -> Result<String, String> {
    let (version, payload) = crate::base58::decode_base58check(wif.trim()).ok_or("invalid WIF/base58check")?;
    let (compressed, secret_bytes) = if payload.len() == 32 {
        (false, &payload[..])
    } else if payload.len() == 33 && payload[32] == 1 {
        (true, &payload[..32])
    } else {
        return Err("invalid WIF payload length".into());
    };
    // accept both main/test secret versions; address derivation uses UNIFY pubkey version
    let _ = version;
    let mut secret = [0u8; 32];
    secret.copy_from_slice(secret_bytes);
    let address = address_for_secret(&secret, compressed)?;
    if !wallet.keys.iter().any(|k| k.address == address) {
        wallet.keys.push(StoredKey { label: label.to_string(), address: address.clone(), privkey_hex: hex_encode(&secret), compressed });
    }
    Ok(address)
}

pub fn import_key_auto(wallet: &mut WalletFile, label: &str, input: &str) -> Result<String, String> {
    let s = input.trim();
    if s.is_empty() { return Err("empty key".into()); }
    if s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()) {
        return import_hex_key(wallet, label, s, false);
    }
    import_wif_key(wallet, label, s)
}

pub fn load_wallet(path: &Path) -> Result<WalletFile, String> {
    if !path.exists() { return Ok(WalletFile::default()); }
    let data = fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&data).map_err(|e| e.to_string())
}

pub fn save_wallet(path: &Path, wallet: &WalletFile) -> Result<(), String> {
    if let Some(parent) = path.parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
    let data = serde_json::to_string_pretty(wallet).map_err(|e| e.to_string())?;
    fs::write(path, data).map_err(|e| e.to_string())
}

pub fn default_wallet_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".unify-rust/wallet.json")
}

pub fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len()*2);
    for b in bytes { s.push_str(&format!("{:02x}", b)); }
    s
}
pub fn hex_decode(s: &str) -> Result<Vec<u8>, String> {
    let s = s.trim().trim_start_matches("0x");
    if s.len() % 2 != 0 { return Err("odd hex length".into()); }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i+2],16).map_err(|e| e.to_string())).collect()
}
