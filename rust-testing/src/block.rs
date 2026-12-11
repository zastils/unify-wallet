//! Original Unify `CBlockHeader` / `CBlock`, Merkle construction, and checks
//! that are already proven independently. Proof-of-work/proof-of-stake and
//! contextual consensus validation are intentionally not claimed here.

use crate::hash::{double_sha256, double_sha256_concat};
use crate::serialize::*;
use crate::transaction::{OutPoint, StreamOptions, Transaction};

pub const CURRENT_BLOCK_VERSION: i32 = 3; // Original CBlockHeader::CURRENT_VERSION

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BlockHeader {
    pub version: i32,
    /// Raw internal `uint256` bytes, not display-order hexadecimal.
    pub prev_block: Hash32,
    pub merkle_root: Hash32,
    pub time: u32,
    pub bits: u32,
    pub nonce: u32,
}

impl BlockHeader {
    pub fn new() -> Self {
        Self {
            version: CURRENT_BLOCK_VERSION,
            prev_block: Hash32::ZERO,
            merkle_root: Hash32::ZERO,
            time: 0,
            bits: 0,
            nonce: 0,
        }
    }

    /// Original header serialization. Block hashing uses exactly this prefix;
    /// transaction and block-signature fields are not included.
    pub fn serialize_header(&self) -> [u8; 80] {
        let mut w = Writer::new();
        self.write_header(&mut w);
        let bytes = w.bytes;
        debug_assert_eq!(bytes.len(), 80);
        bytes.try_into().unwrap()
    }

    pub fn write_header(&self, w: &mut Writer) {
        w.i32(self.version);
        w.hash32(&self.prev_block);
        w.hash32(&self.merkle_root);
        w.u32(self.time);
        w.u32(self.bits);
        w.u32(self.nonce);
    }

    pub fn read_header(r: &mut Reader<'_>) -> Result<Self, SerializeError> {
        Ok(Self {
            version: r.i32()?,
            prev_block: r.hash32()?,
            merkle_root: r.hash32()?,
            time: r.u32()?,
            bits: r.u32()?,
            nonce: r.u32()?,
        })
    }

    /// Original `CBlockHeader::GetHash()` (SHA256d, not PoW scrypt).
    pub fn hash(&self) -> Hash32 {
        Hash32(double_sha256(&self.serialize_header()))
    }

    pub fn is_null(&self) -> bool {
        self.bits == 0
    }

    /// Original `CBlockHeader::GetBlockTime`. Return `nTime` widened to `int64`.
    pub fn get_block_time(&self) -> i64 {
        self.time as i64
    }

    /// Original `CBlockHeader::UpdateTime`, with original `GetAdjustedTime`
    /// injected as `adjusted_time`, original `pindexPrev->GetMedianTimePast()`
    /// injected as `median_time_past_prev`, and original `GetNextWorkRequired`
    /// injected as `next_work_required`. `fTestNet`. `nTime = max(
    /// pindexPrev->GetMedianTimePast()+1, adjusted_time)`. If `f_test_net`, original
    /// `nBits = GetNextWorkRequired(pindexPrev,this)` is called **after** `nTime`
    /// is updated; the callback receives original `pindexPrev` capture + this
    /// updated header. Non-testnet leaves `nBits` unchanged. Original valid
    /// timestamps are `unsigned int`; this testing helper saturates rather than
    /// permitting negative / overflow timestamps.
    pub fn update_time_with_adjusted_time<F>(
        &mut self,
        median_time_past_prev: i64,
        adjusted_time: i64,
        f_test_net: bool,
        next_work_required: F,
    ) where
        F: FnOnce(&BlockHeader) -> u32,
    {
        let earliest = median_time_past_prev.saturating_add(1);
        let new_time = earliest.max(adjusted_time).clamp(0, u32::MAX as i64) as u32;
        self.time = new_time;
        if f_test_net {
            self.bits = next_work_required(self);
        }
    }
}

impl Default for BlockHeader {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Block {
    pub header: BlockHeader,
    pub transactions: Vec<Transaction>,
    /// Original PPCoin `vchBlockSig`, included for block version > 2 when the
    /// original stream-version conditions are met.
    pub block_sig: Vec<u8>,
}

impl Block {
    pub fn new() -> Self {
        Self {
            header: BlockHeader::new(),
            transactions: Vec::new(),
            block_sig: Vec::new(),
        }
    }

    pub fn serialize(&self, options: StreamOptions) -> Vec<u8> {
        let mut w = Writer::new();
        self.write_with(&mut w, options);
        w.bytes
    }

    pub fn write_with(&self, w: &mut Writer, options: StreamOptions) {
        self.header.write_header(w);
        w.compact_size(self.transactions.len() as u64);
        for tx in &self.transactions {
            tx.write_with(w, options);
        }
        if self.includes_block_sig(options) {
            w.bytes(&self.block_sig);
        }
    }

    pub fn deserialize(data: &[u8], options: StreamOptions) -> Result<Self, SerializeError> {
        let mut r = Reader::new(data);
        let block = Self::read_from(&mut r, options)?;
        r.finish()?;
        Ok(block)
    }

    pub fn read_from(r: &mut Reader<'_>, options: StreamOptions) -> Result<Self, SerializeError> {
        let header = BlockHeader::read_header(r)?;
        let count = r.compact_size()? as usize;
        let mut transactions = Vec::new();
        for _ in 0..count {
            transactions.push(Transaction::read_from(r, options)?);
        }
        let block_sig = if includes_block_sig(header.version, options) {
            r.bytes()?
        } else {
            Vec::new()
        };
        Ok(Self {
            header,
            transactions,
            block_sig,
        })
    }

    fn includes_block_sig(&self, options: StreamOptions) -> bool {
        includes_block_sig(self.header.version, options)
    }

    pub fn hash(&self) -> Hash32 {
        self.header.hash()
    }

    /// Original `CBlock::GetPoWHash`. Original scrypt-1024-1-1 over the first
    /// 80 bytes (`nVersion` through `nNonce`); SHA256d `GetHash()` is separate.
    pub fn get_pow_hash(&self) -> Hash32 {
        crate::proof_of_work::get_pow_hash(&self.header)
    }

    pub fn build_merkle_root(&self) -> Hash32 {
        merkle_root(self.transactions.iter().map(Transaction::hash).collect())
    }

    /// Original `CBlock::BuildMerkleTree`, returning original `vMerkleTree`
    /// contents: leaves followed by each appended level; odd levels duplicate
    /// the last hash. Empty transaction lists return an empty tree; original
    /// `BuildMerkleTree` returns zero hash.
    pub fn build_merkle_tree(&self) -> Vec<Hash32> {
        merkle_tree(self.transactions.iter().map(Transaction::hash).collect())
    }

    /// Original `CBlock::GetMerkleBranch`. Build `vMerkleTree` if empty in
    /// original; testing always builds from current transactions. `n_index`
    /// selects a leaf. Original sibling selection `min(nIndex^1,nSize-1)`,
    /// `nIndex >>= 1`, `nSize=(nSize+1)/2`. `nIndex=-1` is not a valid leaf;
    /// `CheckMerkleBranch` handles `-1`.
    pub fn get_merkle_branch(&self, mut n_index: i32) -> Vec<Hash32> {
        let v_merkle_tree = self.build_merkle_tree();
        let mut v_merkle_branch = Vec::new();
        if n_index < 0 || v_merkle_tree.is_empty() {
            return v_merkle_branch;
        }
        let mut j = 0usize;
        let mut n_size = self.transactions.len();
        while n_size > 1 {
            let i = std::cmp::min((n_index ^ 1) as usize, n_size - 1);
            v_merkle_branch.push(v_merkle_tree[j + i].clone());
            n_index >>= 1;
            j += n_size;
            n_size = n_size.div_ceil(2);
        }
        v_merkle_branch
    }

    /// Original `CBlock::GetBlockHeader`. Returns a copy of the 80-byte header;
    /// transaction + block-signature fields are not included.
    pub fn get_block_header(&self) -> BlockHeader {
        self.header.clone()
    }

    /// Original inherited `CBlockHeader::GetBlockTime`, `CBlock::GetBlockTime`.
    pub fn get_block_time(&self) -> i64 {
        self.header.get_block_time()
    }

    /// Original inherited `CBlockHeader::IsNull`, `CBlock::IsNull`. Only
    /// `nBits==0` is checked; transactions / block signature do not affect it.
    pub fn is_null(&self) -> bool {
        self.header.is_null()
    }

    /// Original `CBlock::GetProofOfStake`. Proof-of-stake returns
    /// `vtx[1].vin[0].prevout` + `vtx[1].nTime`; proof-of-work returns a null
    /// `COutPoint` + `0`.
    pub fn get_proof_of_stake(&self) -> (OutPoint, u32) {
        if self.is_proof_of_stake() {
            (
                self.transactions[1].vin[0].prevout.clone(),
                self.transactions[1].time,
            )
        } else {
            (OutPoint::null(), 0)
        }
    }

    pub fn is_proof_of_stake(&self) -> bool {
        self.transactions.len() > 1 && self.transactions[1].is_coin_stake()
    }

    pub fn is_proof_of_work(&self) -> bool {
        !self.is_proof_of_stake()
    }

    /// Original `GetStakeEntropyBit()`.
    pub fn stake_entropy_bit(&self) -> u32 {
        ((self.hash().get64()) & 1) as u32
    }

    /// Original `GetMaxTransactionTime()`.
    pub fn max_transaction_time(&self) -> u32 {
        self.transactions
            .iter()
            .map(|tx| tx.time)
            .max()
            .unwrap_or(0)
    }
}

impl Default for Block {
    fn default() -> Self {
        Self::new()
    }
}

fn includes_block_sig(version: i32, options: StreamOptions) -> bool {
    if version <= POW_BLOCK_VERSION {
        return false;
    }
    match options.kind {
        SerializationKind::Network | SerializationKind::GetHash => {
            options.stream_version > POW_PROTOCOL_VERSION
        }
        SerializationKind::Disk => options.stream_version > POW_CLIENT_VERSION,
    }
}

// Re-export underlying kind used by `includes_block_sig`.
pub use crate::transaction::SerializationKind;

/// Original `CBlock::BuildMerkleTree` accumulation. `vMerkleTree`, odd-level
/// duplicated last hash, `i2=min(i+1,nSize-1)`, `j`, `nSize`, appended levels.
pub fn merkle_tree(mut hashes: Vec<Hash32>) -> Vec<Hash32> {
    let mut j = 0usize;
    let mut n_size = hashes.len();
    while n_size > 1 {
        for i in (0..n_size).step_by(2) {
            let i2 = std::cmp::min(i + 1, n_size - 1);
            let a = hashes[j + i].clone();
            let b = hashes[j + i2].clone();
            hashes.push(Hash32(double_sha256_concat(&a.0, &b.0)));
        }
        j += n_size;
        n_size = n_size.div_ceil(2);
    }
    hashes
}

pub fn merkle_root(hashes: Vec<Hash32>) -> Hash32 {
    if hashes.is_empty() {
        return Hash32::ZERO;
    }
    merkle_tree(hashes).last().cloned().unwrap_or(Hash32::ZERO)
}

/// Original `CBlock::CheckMerkleBranch`. `nIndex == -1` returns zero; `nIndex`
/// selects side order + remaining bits; `nIndex >>= 1`. Original `Hash` is
/// SHA256d. When `nIndex & 1`, hash `otherside || hash`; otherwise hash
/// `hash || otherside`. `vMerkleBranch`.
pub fn check_merkle_branch(
    mut hash: Hash32,
    v_merkle_branch: &[Hash32],
    mut n_index: i32,
) -> Hash32 {
    if n_index == -1 {
        return Hash32::ZERO;
    }
    for otherside in v_merkle_branch {
        if n_index & 1 != 0 {
            hash = Hash32(double_sha256_concat(&otherside.0, &hash.0));
        } else {
            hash = Hash32(double_sha256_concat(&hash.0, &otherside.0));
        }
        n_index >>= 1;
    }
    hash
}

/// Original context-free block checks relevant to serialization/Merkle tests.
pub fn check_merkle_root(block: &Block) -> bool {
    block.header.merkle_root == block.build_merkle_root()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transaction::{OutPoint, TxIn, TxOut};

    fn tx(seed: u8, version: i32) -> Transaction {
        let mut tx = Transaction::new();
        tx.version = version;
        tx.vin.push(TxIn::new(
            OutPoint::new(Hash32::from_wire_bytes([seed; 32]), seed as u32),
            vec![seed, seed + 1],
            u32::MAX,
        ));
        tx.vout.push(TxOut::new(seed as i64, vec![seed]));
        tx.time = seed as u32;
        tx
    }

    #[test]
    fn header_is_80_bytes_and_hash_uses_only_header() {
        let mut block = Block::new();
        block.header.version = 3;
        block.header.prev_block = Hash32::from_wire_bytes([1; 32]);
        block.header.merkle_root = Hash32::from_wire_bytes([2; 32]);
        block.header.time = 3;
        block.header.bits = 4;
        block.header.nonce = 5;
        let original_hash = block.hash();
        block.transactions.push(tx(9, 4));
        block.block_sig.push(1);
        assert_eq!(block.header.serialize_header().len(), 80);
        assert_eq!(block.hash(), original_hash);
        assert_eq!(
            original_hash,
            Hash32(double_sha256(&block.header.serialize_header()))
        );
    }

    #[test]
    fn block_roundtrip_and_signature_conditions() {
        let mut block = Block::new();
        block.header.version = 3;
        block.transactions = vec![tx(1, 4), tx(2, 4)];
        block.block_sig = vec![3, 4, 5];
        let bytes = block.serialize(StreamOptions::NETWORK);
        let decoded = Block::deserialize(&bytes, StreamOptions::NETWORK).unwrap();
        assert_eq!(decoded, block);

        let mut v2 = block.clone();
        v2.header.version = 2;
        let bytes = v2.serialize(StreamOptions::NETWORK);
        let decoded = Block::deserialize(&bytes, StreamOptions::NETWORK).unwrap();
        assert!(decoded.block_sig.is_empty());
    }

    #[test]
    fn merkle_empty_single_and_odd_duplication() {
        assert_eq!(merkle_root(vec![]), Hash32::ZERO);
        let a = Hash32::from_wire_bytes([1; 32]);
        assert_eq!(merkle_root(vec![a.clone()]), a);

        let b = Hash32::from_wire_bytes([2; 32]);
        let c = Hash32::from_wire_bytes([3; 32]);
        let expected_odd = merkle_root(vec![a.clone(), b.clone(), c.clone(), c.clone()]);
        assert_eq!(merkle_root(vec![a, b, c]), expected_odd);
    }

    #[test]
    fn merkle_two_known_concatenation() {
        let a = Hash32::from_wire_bytes([1; 32]);
        let b = Hash32::from_wire_bytes([2; 32]);
        assert_eq!(
            merkle_root(vec![a.clone(), b.clone()]),
            Hash32(double_sha256_concat(&a.0, &b.0))
        );
    }

    #[test]
    fn original_cblockheader_update_time_injected_adjusted_time_and_next_work_required() {
        let mut header = BlockHeader::new();
        header.time = 5;
        header.bits = 0x1234_5678;

        header.update_time_with_adjusted_time(100, 50, false, |_| {
            panic!("original `GetNextWorkRequired` only called when `fTestNet`")
        });
        assert_eq!(header.time, 101); // `pindexPrev->GetMedianTimePast()+1`
        assert_eq!(header.bits, 0x1234_5678); // non-testnet unchanged

        header.update_time_with_adjusted_time(100, 150, false, |_| 0);
        assert_eq!(header.time, 150); // `max(median+1, adjusted_time)`
        assert_eq!(header.bits, 0x1234_5678);

        header.update_time_with_adjusted_time(100, 150, true, |updated| {
            assert_eq!(updated.time, 150); // `nTime` updated before `nBits`
            assert_eq!(updated.bits, 0x1234_5678); // original reads current `nBits`
            0x1d00ffff
        });
        assert_eq!(header.time, 150);
        assert_eq!(header.bits, 0x1d00ffff); // testnet `nBits=GetNextWorkRequired(...)`

        header.update_time_with_adjusted_time(100, -10, false, |_| 0);
        assert_eq!(header.time, 101); // `max(...,adjusted)` still at least `median+1`
        header.update_time_with_adjusted_time(-10, -10, false, |_| 0);
        assert_eq!(header.time, 0); // testing saturation; original valid `nTime` is unsigned
    }

    #[test]
    fn original_cblockheader_cblock_time_and_is_null() {
        let mut header = BlockHeader::new();
        header.time = 123;
        header.bits = 0;
        assert_eq!(header.get_block_time(), 123);
        assert!(header.is_null());
        header.bits = 1;
        assert!(!header.is_null());

        let mut block = Block::new();
        block.header.time = 456;
        block.header.bits = 0;
        assert_eq!(block.get_block_time(), 456);
        assert!(block.is_null());
        block.transactions.push(tx(1, 4));
        assert!(block.is_null()); // transactions do not affect `CBlockHeader::IsNull`
        block.block_sig.push(1);
        assert!(block.is_null());
        block.header.bits = 1;
        assert!(!block.is_null());
    }

    #[test]
    fn proof_of_stake_marker_matches_original() {
        let mut block = Block::new();
        let mut coinbase = tx(1, 4);
        coinbase.vin[0].prevout = OutPoint::null();
        let mut coinstake = tx(2, 4);
        coinstake.vout.insert(0, TxOut::empty());
        block.transactions = vec![coinbase, coinstake];
        assert!(block.is_proof_of_stake());
        assert!(!block.is_proof_of_work());
    }

    #[test]
    fn original_cblock_merkle_tree_get_merkle_branch_and_check_merkle_branch() {
        for n in 1usize..=17 {
            let mut block = Block::new();
            block.transactions = (0..n).map(|i| tx(i as u8, 4)).collect();
            let root = block.build_merkle_root();
            let tree = block.build_merkle_tree();
            assert_eq!(tree.len(), {
                let mut len = n;
                let mut total = n;
                while len > 1 {
                    len = len.div_ceil(2);
                    total += len;
                }
                total
            });
            assert_eq!(
                tree.first().cloned(),
                block.transactions.first().map(Transaction::hash)
            );
            assert_eq!(tree.last().cloned(), Some(root.clone()));
            assert_eq!(merkle_root(tree[..n].to_vec()), root);

            for i in 0..n {
                let leaf = block.transactions[i].hash();
                let branch = block.get_merkle_branch(i as i32);
                assert_eq!(
                    check_merkle_branch(leaf, &branch, i as i32),
                    root,
                    "leaf {i} of {n}"
                );
            }
        }

        let mut empty = Block::new();
        assert!(empty.build_merkle_tree().is_empty());
        assert_eq!(empty.build_merkle_root(), Hash32::ZERO);
        assert!(empty.get_merkle_branch(0).is_empty());
        empty.transactions.push(tx(1, 4));
        let leaf = empty.transactions[0].hash();
        assert_eq!(empty.build_merkle_tree(), vec![leaf.clone()]);
        assert!(empty.get_merkle_branch(0).is_empty());
        assert_eq!(check_merkle_branch(leaf.clone(), &[], 0), leaf);
        assert_eq!(check_merkle_branch(leaf, &[], -1), Hash32::ZERO);
        assert_eq!(check_merkle_branch(Hash32::ZERO, &[], -1), Hash32::ZERO);
    }

    #[test]
    fn original_cblock_get_pow_hash_uses_original_header_scrypt_not_sha256d() {
        let mut block = Block::new();
        block.header.version = 4;
        block.header.prev_block = Hash32::from_wire_bytes([1; 32]);
        block.header.merkle_root = Hash32::from_wire_bytes([2; 32]);
        block.header.time = 3;
        block.header.bits = 4;
        block.header.nonce = 5;
        block.transactions.push(tx(9, 4));
        block.block_sig.push(1);
        let expected = crate::proof_of_work::scrypt_1024_1_1_256(&block.header.serialize_header());
        assert_eq!(block.get_pow_hash(), Hash32(expected));
        assert_ne!(block.get_pow_hash(), block.hash());
    }

    #[test]
    fn original_cblock_get_block_header_returns_header_copy() {
        let mut block = Block::new();
        block.header.version = 4;
        block.header.prev_block = Hash32::from_wire_bytes([1; 32]);
        block.header.merkle_root = Hash32::from_wire_bytes([2; 32]);
        block.header.time = 3;
        block.header.bits = 4;
        block.header.nonce = 5;
        block.transactions.push(tx(9, 4));
        block.block_sig.push(1);
        let header = block.header.clone();
        assert_eq!(block.get_block_header(), header);
    }

    #[test]
    fn original_cblock_get_proof_of_stake_pow_and_pos() {
        let mut pow = Block::new();
        pow.transactions.push(tx(1, 4));
        assert_eq!(pow.get_proof_of_stake(), (OutPoint::null(), 0));

        let mut coinbase = tx(1, 4);
        coinbase.vin[0].prevout = OutPoint::null();
        let mut coinstake = tx(2, 4);
        let prevout = OutPoint::new(Hash32::from_wire_bytes([7; 32]), 3);
        coinstake.vin[0].prevout = prevout.clone();
        coinstake.time = 123;
        coinstake.vout.insert(0, TxOut::empty());
        let mut pos = Block::new();
        pos.transactions = vec![coinbase, coinstake];
        assert!(pos.is_proof_of_stake());
        assert_eq!(pos.get_proof_of_stake(), (prevout, 123));
    }
}
