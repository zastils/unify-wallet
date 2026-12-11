//! Original Unify legacy serialization primitives.
//!
//! Original `uint256` values are stored internally in digest order, while
//! `uint256::ToString()` prints reverse-order hexadecimal. Wire serialization
//! writes the internal bytes unchanged. Integers are little-endian.

use std::fmt;

pub const MAX_SIZE: u64 = 0x0200_0000;
pub const SER_NETWORK: u8 = 1 << 0;
pub const SER_DISK: u8 = 1 << 1;
pub const SER_GETHASH: u8 = 1 << 2;

pub const POW_PROTOCOL_VERSION: i32 = 80_002;
pub const PROTOCOL_VERSION: i32 = 80_100;
pub const POW_CLIENT_VERSION: i32 = 1_010_000;
pub const CLIENT_VERSION: i32 = 1_030_005;
pub const POW_TX_VERSION: i32 = 3;
pub const POW_BLOCK_VERSION: i32 = 2;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Hash32(pub [u8; 32]);

impl Hash32 {
    pub const ZERO: Hash32 = Hash32([0; 32]);

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn into_bytes(self) -> [u8; 32] {
        self.0
    }

    /// Original `uint256::ToString()` / `GetHex()` representation.
    pub fn to_display_hex(&self) -> String {
        let mut reversed = self.0;
        reversed.reverse();
        hex_encode(&reversed)
    }

    /// Original `uint256(string)` / `SetHex()` representation.
    pub fn from_display_hex(input: &str) -> Result<Self, SerializeError> {
        let input = input.strip_prefix("0x").unwrap_or(input);
        let mut display = [0u8; 32];
        let bytes = hex_decode(input)?;
        if bytes.len() > 32 {
            return Err(SerializeError::InvalidHex(
                "uint256 hexadecimal value is longer than 32 bytes".into(),
            ));
        }
        let start = 32 - bytes.len();
        display[start..].copy_from_slice(&bytes);
        let mut internal = display;
        internal.reverse();
        Ok(Hash32(internal))
    }

    /// Construct from raw internal bytes, exactly as serialized on disk/wire.
    pub fn from_wire_bytes(bytes: [u8; 32]) -> Self {
        Hash32(bytes)
    }

    /// Original `uint256::Get64(0)`, used for `GetStakeEntropyBit`.
    pub fn get64(&self) -> u64 {
        u64::from_le_bytes(self.0[0..8].try_into().unwrap())
    }
}

impl fmt::Display for Hash32 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_display_hex())
    }
}

impl Default for Hash32 {
    fn default() -> Self {
        Hash32::ZERO
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SerializeError {
    UnexpectedEnd { needed: usize, remaining: usize },
    SizeTooLarge(u64),
    InvalidCompactSize(u8, u64),
    InvalidHex(String),
    InvalidTrailingData(usize),
    ChecksumMismatch,
    Overflow,
}

impl fmt::Display for SerializeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedEnd { needed, remaining } => {
                write!(
                    f,
                    "unexpected end: need {needed} byte(s), {remaining} remain"
                )
            }
            Self::SizeTooLarge(n) => write!(f, "compact size {n} exceeds original MAX_SIZE"),
            Self::InvalidCompactSize(prefix, n) => {
                write!(
                    f,
                    "non-canonical or invalid compact size prefix {prefix}, value {n}"
                )
            }
            Self::InvalidHex(s) => write!(f, "invalid hexadecimal: {s}"),
            Self::InvalidTrailingData(n) => write!(f, "{n} trailing byte(s)"),
            Self::ChecksumMismatch => write!(f, "checksum mismatch"),
            Self::Overflow => write!(f, "integer overflow"),
        }
    }
}

impl std::error::Error for SerializeError {}

pub fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn hex_decode(input: &str) -> Result<Vec<u8>, SerializeError> {
    let bytes = input.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return Err(SerializeError::InvalidHex("odd number of digits".into()));
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.as_chunks::<2>().0 {
        let hi = hex_nibble(pair[0])?;
        let lo = hex_nibble(pair[1])?;
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

fn hex_nibble(b: u8) -> Result<u8, SerializeError> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(SerializeError::InvalidHex((b as char).to_string())),
    }
}

#[derive(Clone, Debug, Default)]
pub struct Writer {
    pub bytes: Vec<u8>,
}

impl Writer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn write(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
    }

    pub fn u8(&mut self, n: u8) {
        self.bytes.push(n);
    }

    pub fn i8(&mut self, n: i8) {
        self.bytes.push(n as u8);
    }

    pub fn u16(&mut self, n: u16) {
        self.write(&n.to_le_bytes());
    }

    pub fn u32(&mut self, n: u32) {
        self.write(&n.to_le_bytes());
    }

    pub fn u64(&mut self, n: u64) {
        self.write(&n.to_le_bytes());
    }

    pub fn i32(&mut self, n: i32) {
        self.write(&n.to_le_bytes());
    }

    pub fn i64(&mut self, n: i64) {
        self.write(&n.to_le_bytes());
    }

    pub fn bool(&mut self, n: bool) {
        self.bytes.push(if n { 1 } else { 0 });
    }

    pub fn compact_size(&mut self, n: u64) {
        if n < 253 {
            self.u8(n as u8);
        } else if n <= u16::MAX as u64 {
            self.u8(253);
            self.u16(n as u16);
        } else if n <= u32::MAX as u64 {
            self.u8(254);
            self.u32(n as u32);
        } else {
            self.u8(255);
            self.u64(n);
        }
    }

    pub fn bytes(&mut self, bytes: &[u8]) {
        self.compact_size(bytes.len() as u64);
        self.write(bytes);
    }

    pub fn string(&mut self, bytes: &[u8]) {
        self.bytes(bytes);
    }

    pub fn hash32(&mut self, hash: &Hash32) {
        self.write(&hash.0);
    }
}

#[derive(Clone, Debug)]
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    pub fn position(&self) -> usize {
        self.pos
    }

    pub fn read(&mut self, len: usize) -> Result<&'a [u8], SerializeError> {
        if len > self.remaining() {
            return Err(SerializeError::UnexpectedEnd {
                needed: len,
                remaining: self.remaining(),
            });
        }
        let out = &self.data[self.pos..self.pos + len];
        self.pos += len;
        Ok(out)
    }

    pub fn u8(&mut self) -> Result<u8, SerializeError> {
        Ok(self.read(1)?[0])
    }

    pub fn i8(&mut self) -> Result<i8, SerializeError> {
        Ok(self.u8()? as i8)
    }

    pub fn u16(&mut self) -> Result<u16, SerializeError> {
        Ok(u16::from_le_bytes(self.read(2)?.try_into().unwrap()))
    }

    pub fn u32(&mut self) -> Result<u32, SerializeError> {
        Ok(u32::from_le_bytes(self.read(4)?.try_into().unwrap()))
    }

    pub fn u64(&mut self) -> Result<u64, SerializeError> {
        Ok(u64::from_le_bytes(self.read(8)?.try_into().unwrap()))
    }

    pub fn i32(&mut self) -> Result<i32, SerializeError> {
        Ok(i32::from_le_bytes(self.read(4)?.try_into().unwrap()))
    }

    pub fn i64(&mut self) -> Result<i64, SerializeError> {
        Ok(i64::from_le_bytes(self.read(8)?.try_into().unwrap()))
    }

    pub fn bool(&mut self) -> Result<bool, SerializeError> {
        // Original serialization reads one byte into bool; canonical encoding
        // writes zero or one. Original reads any nonzero byte as true.
        Ok(self.u8()? != 0)
    }

    pub fn compact_size(&mut self) -> Result<u64, SerializeError> {
        let prefix = self.u8()?;
        let n = if prefix < 253 {
            prefix as u64
        } else if prefix == 253 {
            self.u16()? as u64
        } else if prefix == 254 {
            self.u32()? as u64
        } else {
            self.u64()?
        };
        if n > MAX_SIZE {
            return Err(SerializeError::SizeTooLarge(n));
        }
        Ok(n)
    }

    pub fn bytes(&mut self) -> Result<Vec<u8>, SerializeError> {
        let len = self.compact_size()? as usize;
        Ok(self.read(len)?.to_vec())
    }

    pub fn string(&mut self) -> Result<Vec<u8>, SerializeError> {
        self.bytes()
    }

    pub fn hash32(&mut self) -> Result<Hash32, SerializeError> {
        let mut bytes = [0; 32];
        bytes.copy_from_slice(self.read(32)?);
        Ok(Hash32(bytes))
    }

    pub fn finish(self) -> Result<(), SerializeError> {
        if self.remaining() != 0 {
            Err(SerializeError::InvalidTrailingData(self.remaining()))
        } else {
            Ok(())
        }
    }
}

pub fn checked_add_money(a: i64, b: i64, max_money: i64) -> Result<i64, SerializeError> {
    let total = a.checked_add(b).ok_or(SerializeError::Overflow)?;
    if total < 0 || total > max_money {
        return Err(SerializeError::Overflow);
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_size_boundaries() {
        let cases = [
            (0, vec![0x00]),
            (1, vec![0x01]),
            (252, vec![0xfc]),
            (253, vec![0xfd, 0xfd, 0x00]),
            (255, vec![0xfd, 0xff, 0x00]),
            (256, vec![0xfd, 0x00, 0x01]),
            (u16::MAX as u64, vec![0xfd, 0xff, 0xff]),
            (u16::MAX as u64 + 1, vec![0xfe, 0x00, 0x00, 0x01, 0x00]),
            (u32::MAX as u64, vec![0xfe, 0xff, 0xff, 0xff, 0xff]),
            (
                u32::MAX as u64 + 1,
                vec![0xff, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00],
            ),
        ];
        for (n, expected) in cases {
            let mut w = Writer::new();
            w.compact_size(n);
            assert_eq!(w.bytes, expected, "n={n}");
        }
    }

    #[test]
    fn compact_size_roundtrip_within_original_limit() {
        for n in [0, 1, 252, 253, 255, 256, 65_535, 65_536, MAX_SIZE] {
            let mut w = Writer::new();
            w.compact_size(n);
            let mut r = Reader::new(&w.bytes);
            assert_eq!(r.compact_size().unwrap(), n);
            r.finish().unwrap();
        }
    }

    #[test]
    fn rejects_overlarge_compact_size_like_original() {
        let mut w = Writer::new();
        w.compact_size(MAX_SIZE + 1);
        let mut r = Reader::new(&w.bytes);
        assert!(matches!(
            r.compact_size(),
            Err(SerializeError::SizeTooLarge(_))
        ));
    }

    #[test]
    fn integers_are_little_endian() {
        let mut w = Writer::new();
        w.i32(-2);
        w.i64(-3);
        w.u32(0x0102_0304);
        assert_eq!(&w.bytes[0..4], &(-2i32).to_le_bytes());
        assert_eq!(&w.bytes[4..12], &(-3i64).to_le_bytes());
        assert_eq!(&w.bytes[12..16], &[4, 3, 2, 1]);
    }

    #[test]
    fn hash_display_and_wire_order_are_distinct() {
        let h = Hash32::from_display_hex(
            "943dc625657143761f0f01dbf08c45a02260fc4089a27b20de3e42ae8a49154f",
        )
        .unwrap();
        assert_eq!(
            h.to_display_hex(),
            "943dc625657143761f0f01dbf08c45a02260fc4089a27b20de3e42ae8a49154f"
        );
        let mut reversed = h.0;
        reversed.reverse();
        let mut w = Writer::new();
        w.hash32(&h);
        assert_eq!(w.bytes, h.0);
        assert_ne!(w.bytes, reversed);
    }

    #[test]
    fn byte_strings_have_compact_size_prefix() {
        let mut w = Writer::new();
        w.bytes(&[1, 2, 3]);
        assert_eq!(w.bytes, vec![3, 1, 2, 3]);
        let mut r = Reader::new(&w.bytes);
        assert_eq!(r.bytes().unwrap(), vec![1, 2, 3]);
    }
}
