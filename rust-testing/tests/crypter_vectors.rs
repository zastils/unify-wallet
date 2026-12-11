use unify_rust_testing::crypter::{
    decrypt_secret, encrypt_secret, evp_bytes_to_key_sha512, Crypter, WALLET_CRYPTO_KEY_SIZE,
};

#[test]
fn original_crypter_evp_bytes_to_key_openssl_vector_and_roundtrip() {
    // Vector generated with: openssl enc -aes-256-cbc -md sha512
    //   -S 0102030405060708 -pass pass:correct -a -A
    // over plaintext "hello wallet crypter" (count=1).
    let salt = [1u8, 2, 3, 4, 5, 6, 7, 8];
    let (key, iv) = evp_bytes_to_key_sha512(b"correct", &salt, 1);

    let mut crypter = Crypter::new();
    assert!(!crypter.f_key_set);
    assert_eq!(crypter.encrypt(b"hello wallet crypter"), None);
    assert!(crypter.set_key_from_passphrase(b"correct", &salt, 1, 0));
    assert_eq!(crypter.key, key);
    assert_eq!(crypter.iv, iv);
    let ct = crypter.encrypt(b"hello wallet crypter").unwrap();
    assert_eq!(
        ct.iter().map(|b| format!("{b:02x}")).collect::<String>(),
        "05fccf2824278e01fda2fabd6b4b250d76e60767bb4f80dab2d1ba990534687a"
    );
    assert_eq!(crypter.decrypt(&ct).unwrap(), b"hello wallet crypter");

    // Rounds > 1 changes material and is deterministic.
    let (key2, iv2) = evp_bytes_to_key_sha512(b"correct", &salt, 2500);
    assert_ne!((key, iv), (key2, iv2));
    assert_eq!(
        evp_bytes_to_key_sha512(b"correct", &salt, 2500),
        (key2, iv2)
    );

    // Rejections: rounds<1, salt size, derivation method != 0.
    let mut c2 = Crypter::new();
    assert!(!c2.set_key_from_passphrase(b"x", &salt, 0, 0));
    assert!(!c2.set_key_from_passphrase(b"x", &[1, 2, 3], 1, 0));
    assert!(!c2.set_key_from_passphrase(b"x", &salt, 1, 1));
    assert!(!c2.f_key_set);
}

#[test]
fn original_crypter_set_key_sizes_padding_and_secret_helpers() {
    let mut crypter = Crypter::new();
    // Original SetKey requires both vectors == 32 bytes (incl. IV vec).
    assert!(!crypter.set_key(&[0u8; 31], &[0u8; 32]));
    assert!(!crypter.set_key(&[0u8; 32], &[0u8; 16]));
    assert!(crypter.set_key(&[7u8; 32], &[9u8; 32]));
    assert_eq!(crypter.iv, [9u8; 16]);

    // Empty plaintext -> one padding block (EVP default PKCS#7).
    let ct_empty = crypter.encrypt(b"").unwrap();
    assert_eq!(ct_empty.len(), 16);
    assert_eq!(crypter.decrypt(&ct_empty).unwrap(), b"");

    // Block-aligned plaintext gains a full padding block.
    let ct16 = crypter.encrypt(&[3u8; 16]).unwrap();
    assert_eq!(ct16.len(), 32);
    assert_eq!(crypter.decrypt(&ct16).unwrap(), vec![3u8; 16]);

    // Bad padding / truncated ciphertext rejected.
    let mut bad = ct16.clone();
    bad[0] ^= 0xff;
    assert_eq!(crypter.decrypt(&bad), None);
    assert_eq!(crypter.decrypt(&ct16[..15]), None);
    assert_eq!(crypter.decrypt(&[]), None);

    // EncryptSecret/DecryptSecret with uint256 IV.
    let master = [5u8; WALLET_CRYPTO_KEY_SIZE];
    let iv32 = [11u8; 32];
    let ct = encrypt_secret(&master, b"secret bytes", &iv32).unwrap();
    assert_eq!(
        decrypt_secret(&master, &ct, &iv32).unwrap(),
        b"secret bytes"
    );
    assert_eq!(decrypt_secret(&[6u8; 32], &ct, &iv32), None);
    assert_eq!(encrypt_secret(&[0u8; 31], b"x", &iv32), None);
}
