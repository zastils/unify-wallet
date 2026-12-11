//! Original Unify `CTransaction`, `CTxIn`, `CTxOut`, and `COutPoint` formats.

use crate::hash::double_sha256;
use crate::serialize::*;

pub const MAX_BLOCK_SIZE: usize = 1_000_000;
/// Original `MAX_BLOCK_SIZE_GEN = MAX_BLOCK_SIZE/4` (250KB soft limit).
pub const MAX_BLOCK_SIZE_GEN: u32 = (MAX_BLOCK_SIZE / 4) as u32;
/// Original `DEFAULT_BLOCK_PRIORITY_SIZE`.
pub const DEFAULT_BLOCK_PRIORITY_SIZE: u32 = 17_000;
/// Original `DUST_SOFT_LIMIT` (0.001 UNIFY).
pub const DUST_SOFT_LIMIT: i64 = 100_000;
/// Original `CTransaction::nMinTxFee` / `nMinRelayTxFee`.
pub const N_MIN_TX_FEE: i64 = 100_000;
pub const N_MIN_RELAY_TX_FEE: i64 = 100_000;
pub const COIN: i64 = 100_000_000;
pub const MAX_MONEY: i64 = 18_181_818 * COIN;
pub const LAST_POW_BLOCK: i32 = 15_924;
pub const COINBASE_MATURITY: i32 = 1;
pub const COINBASE_MATURITY_NEW: i32 = 20;
pub const COINBASE_MATURITY_SWITCH: i32 = LAST_POW_BLOCK;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OutPoint {
    /// Raw internal `uint256` bytes, not display-order hexadecimal.
    pub hash: Hash32,
    pub n: u32,
}

impl OutPoint {
    pub const NULL_N: u32 = u32::MAX;

    pub fn new(hash: Hash32, n: u32) -> Self {
        Self { hash, n }
    }

    pub fn null() -> Self {
        Self {
            hash: Hash32::ZERO,
            n: Self::NULL_N,
        }
    }

    pub fn is_null(&self) -> bool {
        self.hash == Hash32::ZERO && self.n == Self::NULL_N
    }

    fn serialize(&self, w: &mut Writer) {
        w.hash32(&self.hash);
        w.u32(self.n);
    }

    fn deserialize(r: &mut Reader<'_>) -> Result<Self, SerializeError> {
        Ok(Self {
            hash: r.hash32()?,
            n: r.u32()?,
        })
    }
}

impl Default for OutPoint {
    fn default() -> Self {
        Self::null()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TxIn {
    pub prevout: OutPoint,
    /// Original `CScript` / `std::vector<unsigned char>` bytes.
    pub script_sig: Vec<u8>,
    pub sequence: u32,
}

impl TxIn {
    pub fn new(prevout: OutPoint, script_sig: Vec<u8>, sequence: u32) -> Self {
        Self {
            prevout,
            script_sig,
            sequence,
        }
    }

    pub fn is_final(&self) -> bool {
        self.sequence == u32::MAX
    }
}

impl Default for TxIn {
    fn default() -> Self {
        Self {
            prevout: OutPoint::null(),
            script_sig: Vec::new(),
            sequence: u32::MAX,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TxOut {
    /// Signed int64 base units. Valid transactions require `0..=MAX_MONEY`;
    /// original `CTxOut::SetNull()` uses `-1`, but null outputs occur in
    /// coinstake construction and are checked in a later validation layer.
    pub value: i64,
    pub script_pub_key: Vec<u8>,
}

impl TxOut {
    pub fn new(value: i64, script_pub_key: Vec<u8>) -> Self {
        Self {
            value,
            script_pub_key,
        }
    }

    pub fn empty() -> Self {
        Self {
            value: 0,
            script_pub_key: Vec::new(),
        }
    }

    pub fn null() -> Self {
        Self {
            value: -1,
            script_pub_key: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.value == 0 && self.script_pub_key.is_empty()
    }

    pub fn is_null(&self) -> bool {
        self.value == -1
    }

    /// Original Unify `CTxOut::IsDust`: detection disabled, always false.
    pub fn is_dust(&self) -> bool {
        false
    }
}

impl Default for TxOut {
    fn default() -> Self {
        Self::null()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SerializationKind {
    Network,
    Disk,
    GetHash,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamOptions {
    pub kind: SerializationKind,
    /// Original stream protocol/client version `nVersion`, distinct from
    /// `CTransaction::nVersion`. PROTOCOL_VERSION=80100 for network/hash;
    /// CLIENT_VERSION=1,030,005 for current disk serialization.
    pub stream_version: i32,
}

impl StreamOptions {
    pub const NETWORK: Self = Self {
        kind: SerializationKind::Network,
        stream_version: PROTOCOL_VERSION,
    };
    pub const GET_HASH: Self = Self {
        kind: SerializationKind::GetHash,
        stream_version: PROTOCOL_VERSION,
    };
    pub const DISK_CURRENT: Self = Self {
        kind: SerializationKind::Disk,
        stream_version: CLIENT_VERSION,
    };

    fn includes_tx_time(self, tx_version: i32) -> bool {
        if tx_version <= POW_TX_VERSION {
            return false;
        }
        match self.kind {
            SerializationKind::Network | SerializationKind::GetHash => {
                self.stream_version > POW_PROTOCOL_VERSION
            }
            SerializationKind::Disk => self.stream_version > POW_CLIENT_VERSION,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Transaction {
    pub version: i32,
    pub vin: Vec<TxIn>,
    pub vout: Vec<TxOut>,
    pub lock_time: u32,
    /// Original `nTime`. For version <= 3, serialization omits this field and
    /// reads it as zero; it is not implicitly `nLockTime`.
    pub time: u32,
}

impl Transaction {
    pub fn new() -> Self {
        Self {
            version: 4, // Original CTransaction::CURRENT_VERSION
            vin: Vec::new(),
            vout: Vec::new(),
            lock_time: 0,
            time: 0,
        }
    }

    pub fn serialize(&self, options: StreamOptions) -> Vec<u8> {
        let mut w = Writer::new();
        self.write_with(&mut w, options);
        w.bytes
    }

    pub fn write_with(&self, w: &mut Writer, options: StreamOptions) {
        w.i32(self.version);
        w.compact_size(self.vin.len() as u64);
        for input in &self.vin {
            input.prevout.serialize(w);
            w.bytes(&input.script_sig);
            w.u32(input.sequence);
        }
        w.compact_size(self.vout.len() as u64);
        for output in &self.vout {
            w.i64(output.value);
            w.bytes(&output.script_pub_key);
        }
        w.u32(self.lock_time);
        if options.includes_tx_time(self.version) {
            w.u32(self.time);
        }
    }

    pub fn deserialize(data: &[u8], options: StreamOptions) -> Result<Self, SerializeError> {
        let mut r = Reader::new(data);
        let tx = Self::read_from(&mut r, options)?;
        r.finish()?;
        Ok(tx)
    }

    pub fn read_from(r: &mut Reader<'_>, options: StreamOptions) -> Result<Self, SerializeError> {
        let version = r.i32()?;
        let input_count = read_count(r)?;
        let mut vin = Vec::new();
        for _ in 0..input_count {
            let prevout = OutPoint::deserialize(r)?;
            let script_sig = r.bytes()?;
            let sequence = r.u32()?;
            vin.push(TxIn {
                prevout,
                script_sig,
                sequence,
            });
        }
        let output_count = read_count(r)?;
        let mut vout = Vec::new();
        for _ in 0..output_count {
            let value = r.i64()?;
            let script_pub_key = r.bytes()?;
            vout.push(TxOut {
                value,
                script_pub_key,
            });
        }
        let lock_time = r.u32()?;
        let time = if options.includes_tx_time(version) {
            r.u32()?
        } else {
            0
        };
        Ok(Self {
            version,
            vin,
            vout,
            lock_time,
            time,
        })
    }

    pub fn serialized_size(&self, options: StreamOptions) -> usize {
        self.serialize(options).len()
    }

    /// Original `CTransaction::GetMinFee`. `mode`: GMF_BLOCK/GMF_RELAY/GMF_SEND.
    /// Dust outputs (`nValue < DUST_SOFT_LIMIT`) add `nBaseFee` each even when
    /// the free allowance zeroes the size fee. Near-full blocks scale by
    /// `MAX_BLOCK_SIZE_GEN / (MAX_BLOCK_SIZE_GEN - nNewBlockSize)`.
    pub fn get_min_fee(&self, n_block_size: u32, f_allow_free: bool, mode: GetMinFeeMode) -> i64 {
        let n_base_fee = if mode == GetMinFeeMode::Relay {
            N_MIN_RELAY_TX_FEE
        } else {
            N_MIN_TX_FEE
        };
        let n_bytes = self.serialized_size(StreamOptions::NETWORK) as u32;
        let n_new_block_size = n_block_size.wrapping_add(n_bytes);
        let mut n_min_fee = (1 + (n_bytes as i64) / 1000) * n_base_fee;

        if f_allow_free {
            let free_limit = if mode == GetMinFeeMode::Send {
                5000
            } else {
                DEFAULT_BLOCK_PRIORITY_SIZE - 1000
            };
            if n_bytes < free_limit {
                n_min_fee = 0;
            }
        }

        for txout in &self.vout {
            if txout.value < DUST_SOFT_LIMIT {
                n_min_fee += n_base_fee;
            }
        }

        if n_block_size != 1 && n_new_block_size >= MAX_BLOCK_SIZE_GEN / 2 {
            if n_new_block_size >= MAX_BLOCK_SIZE_GEN {
                return MAX_MONEY;
            }
            n_min_fee *= (MAX_BLOCK_SIZE_GEN / (MAX_BLOCK_SIZE_GEN - n_new_block_size)) as i64;
        }

        if !money_range(n_min_fee) {
            n_min_fee = MAX_MONEY;
        }
        n_min_fee
    }

    /// Original `SerializeHash(*this, SER_GETHASH, PROTOCOL_VERSION)`.
    pub fn hash(&self) -> Hash32 {
        Hash32(double_sha256(&self.serialize(StreamOptions::GET_HASH)))
    }

    pub fn is_coin_base(&self) -> bool {
        self.vin.len() == 1 && self.vin[0].prevout.is_null()
    }

    pub fn is_coin_stake(&self) -> bool {
        !self.vin.is_empty()
            && !self.vin[0].prevout.is_null()
            && self.vout.len() >= 2
            && self.vout[0].is_empty()
    }

    pub fn is_null(&self) -> bool {
        self.vin.is_empty() && self.vout.is_empty()
    }

    /// Original context-free `CTransaction::CheckTransaction`, with legacy C++
    /// integer-overflow behavior replaced by an explicit error for testing.
    pub fn check_transaction(&self) -> Result<(), TransactionError> {
        if self.vin.is_empty() {
            return Err(TransactionError::VinEmpty);
        }
        if self.vout.is_empty() {
            return Err(TransactionError::VoutEmpty);
        }
        if self.serialized_size(StreamOptions::NETWORK) > MAX_BLOCK_SIZE {
            return Err(TransactionError::SizeLimits);
        }

        let mut value_out: i64 = 0;
        for out in &self.vout {
            if out.is_empty() && !self.is_coin_base() && !self.is_coin_stake() {
                return Err(TransactionError::TxOutEmpty);
            }
            if out.value < 0 {
                return Err(TransactionError::TxOutNegative);
            }
            if out.value > MAX_MONEY {
                return Err(TransactionError::TxOutTooHigh);
            }
            value_out = value_out
                .checked_add(out.value)
                .ok_or(TransactionError::TxOutTotalOutOfRange)?;
            if !money_range(value_out) {
                return Err(TransactionError::TxOutTotalOutOfRange);
            }
        }

        let mut seen = std::collections::BTreeSet::new();
        for input in &self.vin {
            if !seen.insert(input.prevout.clone()) {
                return Err(TransactionError::DuplicateInputs);
            }
        }

        if self.is_coin_base() {
            let len = self.vin[0].script_sig.len();
            if !(2..=100).contains(&len) {
                return Err(TransactionError::CoinbaseScriptSize);
            }
        } else {
            for input in &self.vin {
                if input.prevout.is_null() {
                    return Err(TransactionError::PrevoutNull);
                }
            }
        }
        Ok(())
    }
}

impl Default for Transaction {
    fn default() -> Self {
        Self::new()
    }
}

/// Original `GetMinFee_mode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GetMinFeeMode {
    Block,
    Relay,
    Send,
}

/// Original `FormatMoney(n, fPlus)` (util.cpp): `quotient.remainder`
/// with trailing zeros trimmed but at least two decimal digits kept.
pub fn format_money(n: i64, f_plus: bool) -> String {
    let n_abs = n.unsigned_abs();
    let quotient = n_abs / COIN as u64;
    let remainder = n_abs % COIN as u64;
    let mut bytes = format!("{quotient}.{remainder:08}").into_bytes();
    let mut n_trim = 0usize;
    let mut i = bytes.len() as isize - 1;
    while i >= 0 && bytes[i as usize] == b'0' && i >= 2 && bytes[(i - 2) as usize].is_ascii_digit()
    {
        n_trim += 1;
        i -= 1;
    }
    if n_trim > 0 {
        bytes.truncate(bytes.len() - n_trim);
    }
    let mut s = String::from_utf8(bytes).unwrap();
    if n < 0 {
        s.insert(0, '-');
    } else if f_plus && n > 0 {
        s.insert(0, '+');
    }
    s
}

/// Original `ParseMoney(const char*, int64&)`: leading whitespace skipped,
/// fraction up to 8 digits (`CENT*10` descending), trailing must be
/// whitespace, whole part max 10 digits. Negative signs rejected
/// (non-digit). Empty string parses as 0 in original.
pub fn parse_money(s: &str) -> Option<i64> {
    let bytes = s.as_bytes();
    let mut p = 0usize;
    while p < bytes.len() && bytes[p].is_ascii_whitespace() {
        p += 1;
    }
    let mut str_whole = String::new();
    let mut n_units: i64 = 0;
    while p < bytes.len() {
        let c = bytes[p];
        if c == b'.' {
            p += 1;
            let mut n_mult: i64 = (COIN / 100) * 10; // original `CENT*10`
            while p < bytes.len() && bytes[p].is_ascii_digit() && n_mult > 0 {
                n_units += n_mult * (bytes[p] - b'0') as i64;
                p += 1;
                n_mult /= 10;
            }
            break;
        }
        if c.is_ascii_whitespace() {
            break;
        }
        if !c.is_ascii_digit() {
            return None;
        }
        str_whole.push(c as char);
        p += 1;
    }
    while p < bytes.len() {
        if !bytes[p].is_ascii_whitespace() {
            return None;
        }
        p += 1;
    }
    if str_whole.len() > 10 {
        return None;
    }
    if !(0..=COIN).contains(&n_units) {
        return None;
    }
    let n_whole: i64 = if str_whole.is_empty() {
        0
    } else {
        str_whole.parse().ok()?
    };
    Some(n_whole * COIN + n_units)
}

pub fn money_range(n: i64) -> bool {
    (0..=MAX_MONEY).contains(&n)
}

fn read_count(r: &mut Reader<'_>) -> Result<usize, SerializeError> {
    // Original vector unserialization uses ReadCompactSize(); context-free
    // transaction size checks happen separately, after deserialization.
    Ok(r.compact_size()? as usize)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransactionError {
    VinEmpty,
    VoutEmpty,
    SizeLimits,
    TxOutEmpty,
    TxOutNegative,
    TxOutTooHigh,
    TxOutTotalOutOfRange,
    DuplicateInputs,
    CoinbaseScriptSize,
    PrevoutNull,
}

impl std::fmt::Display for TransactionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for TransactionError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(version: i32) -> Transaction {
        let mut tx = Transaction::new();
        tx.version = version;
        tx.vin.push(TxIn::new(
            OutPoint::new(Hash32::from_wire_bytes([0x5a; 32]), 7),
            vec![1, 2, 3, 4],
            0x1122_3344,
        ));
        tx.vout.push(TxOut::new(123_456_789, vec![0x51, 0x52]));
        tx.lock_time = 0xaabb_ccdd;
        tx.time = 0x1234_5678;
        tx
    }

    #[test]
    fn network_roundtrip() {
        let tx = sample(4);
        let bytes = tx.serialize(StreamOptions::NETWORK);
        let decoded = Transaction::deserialize(&bytes, StreamOptions::NETWORK).unwrap();
        assert_eq!(decoded, tx);
        assert_eq!(decoded.serialize(StreamOptions::NETWORK), bytes);
        assert_eq!(decoded.hash(), tx.hash());
    }

    #[test]
    fn disk_and_hash_conditions_match_original() {
        let v4 = sample(4).serialize(StreamOptions::DISK_CURRENT);
        let v3 = sample(3).serialize(StreamOptions::DISK_CURRENT);
        assert_eq!(v4.len(), v3.len() + 4);
        assert_eq!(
            Transaction::deserialize(&v4, StreamOptions::DISK_CURRENT).unwrap(),
            sample(4)
        );
        let v3_decoded = Transaction::deserialize(&v3, StreamOptions::DISK_CURRENT).unwrap();
        assert_eq!(v3_decoded.time, 0);
    }

    #[test]
    fn version_three_omits_time_and_does_not_alias_lock_time() {
        let tx = sample(3);
        let bytes = tx.serialize(StreamOptions::NETWORK);
        let decoded = Transaction::deserialize(&bytes, StreamOptions::NETWORK).unwrap();
        assert_eq!(decoded.time, 0);
        assert_eq!(decoded.lock_time, tx.lock_time);
    }

    #[test]
    fn version_four_time_affects_original_hash() {
        let mut a = sample(4);
        let mut b = a.clone();
        b.time += 1;
        assert_ne!(a.hash(), b.hash());
        a.version = 3;
        b.version = 3;
        b.time += 1;
        assert_eq!(a.hash(), b.hash());
    }

    #[test]
    fn outpoint_is_raw_hash_plus_little_endian_index() {
        let mut tx = sample(4);
        tx.vin[0].prevout.hash = Hash32::from_wire_bytes([0; 32]);
        let bytes = tx.serialize(StreamOptions::NETWORK);
        // version(4) + input-count(1), then 32-byte hash + uint32 index.
        assert_eq!(&bytes[5..37], &[0; 32]);
        assert_eq!(&bytes[37..41], &7u32.to_le_bytes());
    }

    #[test]
    fn coinbase_and_coinstake_markers_match_original() {
        let mut coinbase = Transaction::new();
        coinbase
            .vin
            .push(TxIn::new(OutPoint::null(), vec![0, 1], u32::MAX));
        coinbase.vout.push(TxOut::new(1, vec![]));
        assert!(coinbase.is_coin_base());
        assert!(!coinbase.is_coin_stake());
        assert!(coinbase.check_transaction().is_ok());

        let mut stake = sample(4);
        stake.vout.insert(0, TxOut::empty());
        assert!(stake.is_coin_stake());
    }

    #[test]
    fn context_free_checks_match_original() {
        let mut tx = sample(4);
        tx.vout[0].value = -1;
        assert_eq!(tx.check_transaction(), Err(TransactionError::TxOutNegative));
        let mut tx = sample(4);
        tx.vin.push(tx.vin[0].clone());
        assert_eq!(
            tx.check_transaction(),
            Err(TransactionError::DuplicateInputs)
        );
    }
}
