use unify_rust_testing::base58::*;

#[test]
fn original_base58_encode_decode_leading_zeros() {
    assert_eq!(encode_base58(b""), "");
    assert_eq!(encode_base58(&[0]), "1");
    assert_eq!(encode_base58(&[0, 0]), "11");
    assert_eq!(decode_base58(""), Some(vec![]));
    assert_eq!(decode_base58("1"), Some(vec![0]));
    assert_eq!(decode_base58("111"), Some(vec![0, 0, 0]));
    assert_eq!(decode_base58("0"), None); // '0' not in alphabet
    assert_eq!(decode_base58("OIl"), None); // excluded chars
    for data in [&b"hello"[..], &[0u8, 0, 1, 2, 3][..], &[255u8; 16][..]] {
        assert_eq!(decode_base58(&encode_base58(data)).unwrap(), data);
    }
}

#[test]
fn original_base58check_and_unify_addresses_known_vectors() {
    // Vectors computed independently (Python hashlib + base58) for
    // version 68/5/111 payloads.
    assert_eq!(
        encode_address(AddressKind::PubKey, &[0u8; 20], false),
        "UMz1xPGbHGWacUUtfXefyXWVoJX9Q2kNtF"
    );
    assert_eq!(
        encode_address(AddressKind::PubKey, &[0x11u8; 20], false),
        "UPYFtTZDCHD3Ca2N4pjpwXzci18wb4b416"
    );
    assert_eq!(
        encode_address(AddressKind::Script, &[0u8; 20], false),
        "31h1vYVSYuKP6AhS86fbRdMw9XHieotbST"
    );
    assert_eq!(
        encode_address(AddressKind::PubKey, &[0u8; 20], true),
        "mfWxJ45yp2SFn7UciZyNpvDKrzbhyfKrY8"
    );
    assert_eq!(encode_base58check(68, &[]), "8j4Mnyk");

    assert_eq!(
        decode_address("UMz1xPGbHGWacUUtfXefyXWVoJX9Q2kNtF", false),
        Some((AddressKind::PubKey, [0u8; 20]))
    );
    assert_eq!(
        decode_address("UPYFtTZDCHD3Ca2N4pjpwXzci18wb4b416", false),
        Some((AddressKind::PubKey, [0x11u8; 20]))
    );
    assert_eq!(
        decode_address("31h1vYVSYuKP6AhS86fbRdMw9XHieotbST", false),
        Some((AddressKind::Script, [0u8; 20]))
    );
    // Wrong network rejected.
    assert_eq!(
        decode_address("UMz1xPGbHGWacUUtfXefyXWVoJX9Q2kNtF", true),
        None
    );
    assert_eq!(
        decode_address("mfWxJ45yp2SFn7UciZyNpvDKrzbhyfKrY8", false),
        None
    );
    assert_eq!(
        decode_address("mfWxJ45yp2SFn7UciZyNpvDKrzbhyfKrY8", true),
        Some((AddressKind::PubKey, [0u8; 20]))
    );

    // Bad checksum (last char flipped) rejected.
    assert_eq!(
        decode_base58check("UMz1xPGbHGWacUUtfXefyXWVoJX9Q2kNtE"),
        None
    );
    assert_eq!(
        decode_address("UMz1xPGbHGWacUUtfXefyXWVoJX9Q2kNtE", false),
        None
    );

    // Non-20-byte payload with valid checksum rejected by address decoder
    // but visible at base58check level.
    let short = encode_base58check(PUBKEY_ADDRESS, &[1, 2, 3]);
    assert_eq!(
        decode_base58check(&short),
        Some((PUBKEY_ADDRESS, vec![1, 2, 3]))
    );
    assert_eq!(decode_address(&short, false), None);
}

#[test]
fn original_bitcoin_secret_wif_mainnet_testnet_compressed_vectors() {
    let secret = [9u8; 32];
    // Vectors computed independently (Python hashlib + base58).
    assert_eq!(
        encode_bitcoin_secret(&secret, false, false).unwrap(),
        "7a4tNXYFQc2hdfi9Jb7My8BYP3Wj9yWmr18aLCaRFJnKaR6naAq"
    );
    assert_eq!(
        encode_bitcoin_secret(&secret, true, false).unwrap(),
        "Vzx9k1nvbBcWLqrbedZ5YihXWJ6D4cSQwHaS7k6W29V2zABC9pyR"
    );
    assert_eq!(
        encode_bitcoin_secret(&secret, true, true).unwrap(),
        "cMtGKxHc7o1RF6RdRtXUnCmUCyjFxc6fwHN3BGza8ite6PjEaEJn"
    );
    assert_eq!(
        encode_bitcoin_secret(&secret, false, true).unwrap(),
        "91etxVqd3u7SRwhUHWoKyuxqkwzc7FkRgVBCpe9xzV4zo7tDujS"
    );

    assert_eq!(
        decode_bitcoin_secret(
            "Vzx9k1nvbBcWLqrbedZ5YihXWJ6D4cSQwHaS7k6W29V2zABC9pyR",
            false
        ),
        Some((secret.to_vec(), true))
    );
    assert_eq!(
        decode_bitcoin_secret("7a4tNXYFQc2hdfi9Jb7My8BYP3Wj9yWmr18aLCaRFJnKaR6naAq", false),
        Some((secret.to_vec(), false))
    );
    // Wrong network rejected.
    assert_eq!(
        decode_bitcoin_secret("Vzx9k1nvbBcWLqrbedZ5YihXWJ6D4cSQwHaS7k6W29V2zABC9pyR", true),
        None
    );
    assert_eq!(
        decode_bitcoin_secret("cMtGKxHc7o1RF6RdRtXUnCmUCyjFxc6fwHN3BGza8ite6PjEaEJn", true),
        Some((secret.to_vec(), true))
    );

    // Invalid secrets cannot encode.
    assert_eq!(encode_bitcoin_secret(&[0u8; 32], true, false), None);

    // Short payload rejected; trailing byte != 1 means uncompressed.
    let short = encode_base58check(PRIVKEY_ADDRESS, &[1, 2, 3]);
    assert_eq!(decode_bitcoin_secret(&short, false), None);
    let mut odd = secret.to_vec();
    odd.push(2);
    let odd_enc = encode_base58check(PRIVKEY_ADDRESS, &odd);
    assert_eq!(
        decode_bitcoin_secret(&odd_enc, false),
        Some((secret.to_vec(), false))
    );
}
