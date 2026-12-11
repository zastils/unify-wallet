//! Original Unify wallet crypter (`crypter.cpp`): `EVP_BytesToKey` with
//! SHA-512 derivation and AES-256-CBC encryption (PKCS#7 padding via EVP
//! defaults). Testing only; no wallet file / Berkeley DB handling.

use aes::Aes256;
use cbc::cipher::{block_padding::Pkcs7, BlockDecryptMut, BlockEncryptMut, KeyIvInit};

/// Original `WALLET_CRYPTO_KEY_SIZE`.
pub const WALLET_CRYPTO_KEY_SIZE: usize = 32;
/// Original `WALLET_CRYPTO_SALT_SIZE`.
pub const WALLET_CRYPTO_SALT_SIZE: usize = 8;

type Aes256CbcEnc = cbc::Encryptor<Aes256>;
type Aes256CbcDec = cbc::Decryptor<Aes256>;

/// Original `EVP_BytesToKey(EVP_aes_256_cbc(), EVP_sha512(), salt, pass,
/// count, key[32], iv[16])`: repeated `D = H(D || pass || salt)`.
pub fn evp_bytes_to_key_sha512(
    passphrase: &[u8],
    salt: &[u8; WALLET_CRYPTO_SALT_SIZE],
    count: u32,
) -> ([u8; 32], [u8; 16]) {
    use sha2::Digest as _;
    let mut material = Vec::new();
    let mut d: Vec<u8> = Vec::new();
    while material.len() < 48 {
        let mut input = d.clone();
        input.extend_from_slice(passphrase);
        input.extend_from_slice(salt);
        d = sha2::Sha512::digest(&input).to_vec();
        for _ in 1..count {
            let mut input2 = d.clone();
            input2.extend_from_slice(passphrase);
            input2.extend_from_slice(salt);
            d = sha2::Sha512::digest(&input2).to_vec();
        }
        material.extend_from_slice(&d);
    }
    let mut key = [0u8; 32];
    let mut iv = [0u8; 16];
    key.copy_from_slice(&material[..32]);
    iv.copy_from_slice(&material[32..48]);
    (key, iv)
}

/// Original `CCrypter`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crypter {
    pub key: [u8; 32],
    pub iv: [u8; 16],
    pub f_key_set: bool,
}
impl Default for Crypter {
    fn default() -> Self {
        Self::new()
    }
}
impl Crypter {
    pub fn new() -> Self {
        Self {
            key: [0u8; 32],
            iv: [0u8; 16],
            f_key_set: false,
        }
    }
    /// Original `SetKeyFromPassphrase` (derivation method 0 only).
    pub fn set_key_from_passphrase(
        &mut self,
        passphrase: &[u8],
        salt: &[u8],
        n_rounds: u32,
        n_derivation_method: u32,
    ) -> bool {
        if n_rounds < 1 || salt.len() != WALLET_CRYPTO_SALT_SIZE {
            return false;
        }
        if n_derivation_method != 0 {
            self.key = [0u8; 32];
            self.iv = [0u8; 16];
            return false;
        }
        let salt8: [u8; 8] = salt.try_into().unwrap();
        let (key, iv) = evp_bytes_to_key_sha512(passphrase, &salt8, n_rounds);
        // Original returns EVP_BytesToKey result == key size (32) on success;
        // SHA-512 output always suffices here.
        self.key = key;
        self.iv = iv;
        self.f_key_set = true;
        true
    }
    /// Original `SetKey`: both vectors must be `WALLET_CRYPTO_KEY_SIZE`
    /// (32) — including the IV vector, whose first 16 bytes are used.
    pub fn set_key(&mut self, new_key: &[u8], new_iv: &[u8]) -> bool {
        if new_key.len() != WALLET_CRYPTO_KEY_SIZE || new_iv.len() != WALLET_CRYPTO_KEY_SIZE {
            return false;
        }
        self.key.copy_from_slice(new_key);
        self.iv.copy_from_slice(&new_iv[..16]);
        self.f_key_set = true;
        true
    }
    pub fn encrypt(&self, plaintext: &[u8]) -> Option<Vec<u8>> {
        if !self.f_key_set {
            return None;
        }
        let cipher = Aes256CbcEnc::new((&self.key).into(), (&self.iv).into());
        let mut buf = vec![0u8; plaintext.len() + 16];
        buf[..plaintext.len()].copy_from_slice(plaintext);
        let ct = cipher
            .encrypt_padded_mut::<Pkcs7>(&mut buf, plaintext.len())
            .ok()?;
        Some(ct.to_vec())
    }
    pub fn decrypt(&self, ciphertext: &[u8]) -> Option<Vec<u8>> {
        if !self.f_key_set {
            return None;
        }
        if ciphertext.is_empty() || !ciphertext.len().is_multiple_of(16) {
            return None;
        }
        let cipher = Aes256CbcDec::new((&self.key).into(), (&self.iv).into());
        let mut buf = ciphertext.to_vec();
        let pt = cipher.decrypt_padded_mut::<Pkcs7>(&mut buf).ok()?;
        Some(pt.to_vec())
    }
}

/// Original `EncryptSecret`: `SetKey(master, IV-from-uint256)` then encrypt.
pub fn encrypt_secret(master_key: &[u8], plaintext: &[u8], iv32: &[u8; 32]) -> Option<Vec<u8>> {
    let mut crypter = Crypter::new();
    if !crypter.set_key(master_key, iv32) {
        return None;
    }
    crypter.encrypt(plaintext)
}

/// Original `DecryptSecret`.
pub fn decrypt_secret(master_key: &[u8], ciphertext: &[u8], iv32: &[u8; 32]) -> Option<Vec<u8>> {
    let mut crypter = Crypter::new();
    if !crypter.set_key(master_key, iv32) {
        return None;
    }
    crypter.decrypt(ciphertext)
}
