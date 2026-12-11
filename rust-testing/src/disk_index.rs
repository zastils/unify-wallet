//! Original Unify `CDiskBlockIndex` serialization (unsigned valid ranges).

use crate::block::BlockHeader;
use crate::serialize::{Hash32, Reader, SerializeError, Writer, CLIENT_VERSION};
use crate::stake_modifier::BLOCK_PROOF_OF_STAKE;
use crate::transaction::OutPoint;
use crate::undo::{read_varint, varint_bytes};

pub const BLOCK_VALID_UNKNOWN: u32 = 0;
pub const BLOCK_VALID_HEADER: u32 = 1;
pub const BLOCK_VALID_TREE: u32 = 2;
pub const BLOCK_VALID_TRANSACTIONS: u32 = 3;
pub const BLOCK_VALID_CHAIN: u32 = 4;
pub const BLOCK_VALID_SCRIPTS: u32 = 5;
pub const BLOCK_VALID_MASK: u32 = 7;
pub const BLOCK_HAVE_DATA: u32 = 8;
pub const BLOCK_HAVE_UNDO: u32 = 16;
pub const BLOCK_HAVE_MASK: u32 = 24;
pub const BLOCK_FAILED_VALID: u32 = 32;
pub const BLOCK_FAILED_CHILD: u32 = 64;
pub const BLOCK_FAILED_MASK: u32 = 96;
pub const BLOCK_STAKE_ENTROPY: u32 = 1 << 1;
pub const BLOCK_STAKE_MODIFIER: u32 = 1 << 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskBlockIndex {
    // `nVersion` at top + original `CBlockIndex` fields + `CDiskBlockIndex`.
    pub n_height: i32,
    pub n_status: u32,
    pub n_tx: u32,
    pub n_file: i32,
    pub n_data_pos: u32,
    pub n_undo_pos: u32,
    pub hash_prev: Hash32,
    pub n_mint: i64,
    pub n_money_supply: i64,
    pub n_flags: u32,
    pub n_stake_modifier: u64,
    pub hash_proof: Hash32,
    pub prevout_stake: OutPoint,
    pub n_stake_time: u32,
    pub header: BlockHeader, // original `nVersion`,`hashMerkleRoot`,`nTime`,`nBits`,`nNonce`, with `nVersion` also inside header
}
impl DiskBlockIndex {
    pub fn new() -> Self {
        Self {
            n_height: 0,
            n_status: 0,
            n_tx: 0,
            n_file: 0,
            n_data_pos: 0,
            n_undo_pos: 0,
            hash_prev: Hash32::ZERO,
            n_mint: 0,
            n_money_supply: 0,
            n_flags: 0,
            n_stake_modifier: 0,
            hash_proof: Hash32::ZERO,
            prevout_stake: OutPoint::null(),
            n_stake_time: 0,
            header: BlockHeader::new(),
        }
    }
    pub fn is_proof_of_stake(&self) -> bool {
        self.n_flags & BLOCK_PROOF_OF_STAKE != 0
    }
}
impl Default for DiskBlockIndex {
    fn default() -> Self {
        Self::new()
    }
}

fn append_varint(out: &mut Vec<u8>, n: u64) {
    out.extend_from_slice(&varint_bytes(n));
}
fn read_v(data: &[u8], pos: &mut usize) -> Result<u64, SerializeError> {
    read_varint(data, pos)
}
fn require_nonnegative_i32(n: i32) -> Result<u64, SerializeError> {
    if n < 0 {
        Err(SerializeError::Overflow)
    } else {
        Ok(n as u64)
    }
}

pub fn serialize_disk_block_index(index: &DiskBlockIndex) -> Result<Vec<u8>, SerializeError> {
    serialize_disk_block_index_with_flags(index, false)
}
pub fn serialize_disk_block_index_with_flags(
    index: &DiskBlockIndex,
    n_type_get_hash: bool,
) -> Result<Vec<u8>, SerializeError> {
    serialize_disk_block_index_with_stream_version(index, n_type_get_hash, CLIENT_VERSION)
}

pub fn serialize_disk_block_index_with_stream_version(
    index: &DiskBlockIndex,
    n_type_get_hash: bool,
    n_version: i32,
) -> Result<Vec<u8>, SerializeError> {
    let mut out = Vec::new();
    if !n_type_get_hash {
        append_varint(&mut out, require_nonnegative_i32(n_version)?);
    }
    append_varint(&mut out, require_nonnegative_i32(index.n_height)?);
    append_varint(&mut out, index.n_status as u64);
    append_varint(&mut out, index.n_tx as u64);
    if index.n_status & (BLOCK_HAVE_DATA | BLOCK_HAVE_UNDO) != 0 {
        append_varint(&mut out, require_nonnegative_i32(index.n_file)?);
    }
    if index.n_status & BLOCK_HAVE_DATA != 0 {
        append_varint(&mut out, index.n_data_pos as u64);
    }
    if index.n_status & BLOCK_HAVE_UNDO != 0 {
        append_varint(&mut out, index.n_undo_pos as u64);
    }

    // Original block header serialization.
    let mut header = Writer::new();
    header.i32(index.header.version);
    header.hash32(&index.hash_prev);
    header.hash32(&index.header.merkle_root);
    header.u32(index.header.time);
    header.u32(index.header.bits);
    header.u32(index.header.nonce);
    out.extend_from_slice(&header.bytes);

    // Original ppcoin fields are raw serialized integers, not VARINT.
    let mut raw = Writer::new();
    raw.i64(index.n_mint);
    raw.i64(index.n_money_supply);
    raw.u32(index.n_flags);
    raw.u64(index.n_stake_modifier);
    out.extend_from_slice(&raw.bytes);
    out.extend_from_slice(&index.hash_proof.0);

    if index.is_proof_of_stake() {
        let mut prevout = Writer::new();
        prevout.hash32(&index.prevout_stake.hash);
        prevout.u32(index.prevout_stake.n);
        prevout.u32(index.n_stake_time);
        out.extend_from_slice(&prevout.bytes);
    }
    Ok(out)
}

pub fn deserialize_disk_block_index(data: &[u8]) -> Result<DiskBlockIndex, SerializeError> {
    deserialize_disk_block_index_with_flags(data, false)
}
pub fn deserialize_disk_block_index_with_flags(
    data: &[u8],
    n_type_get_hash: bool,
) -> Result<DiskBlockIndex, SerializeError> {
    let mut pos = 0usize;
    let mut index = DiskBlockIndex::new();

    if !n_type_get_hash {
        let _n_version_varint = read_v(data, &mut pos)? as i32;
    }
    index.n_height = read_v(data, &mut pos)? as i32;
    index.n_status = read_v(data, &mut pos)? as u32;
    index.n_tx = read_v(data, &mut pos)? as u32;
    if index.n_status & (BLOCK_HAVE_DATA | BLOCK_HAVE_UNDO) != 0 {
        index.n_file = read_v(data, &mut pos)? as i32;
    }
    if index.n_status & BLOCK_HAVE_DATA != 0 {
        index.n_data_pos = read_v(data, &mut pos)? as u32;
    }
    if index.n_status & BLOCK_HAVE_UNDO != 0 {
        index.n_undo_pos = read_v(data, &mut pos)? as u32;
    }

    let mut r = Reader::new(&data[pos..]);
    let header_version = r.i32()?;
    let hash_prev = r.hash32()?;
    let merkle_root = r.hash32()?;
    let time = r.u32()?;
    let bits = r.u32()?;
    let nonce = r.u32()?;
    pos += r.position();
    index.header.version = header_version;
    index.hash_prev = hash_prev;
    index.header.merkle_root = merkle_root;
    index.header.time = time;
    index.header.bits = bits;
    index.header.nonce = nonce;
    let mut raw = Reader::new(&data[pos..]);
    index.n_mint = raw.i64()?;
    index.n_money_supply = raw.i64()?;
    index.n_flags = raw.u32()?;
    index.n_stake_modifier = raw.u64()?;
    pos += raw.position();
    let mut proof = [0; 32];
    if data.len().saturating_sub(pos) < 32 {
        return Err(SerializeError::UnexpectedEnd {
            needed: 32,
            remaining: data.len().saturating_sub(pos),
        });
    }
    proof.copy_from_slice(&data[pos..pos + 32]);
    pos += 32;
    index.hash_proof = Hash32::from_wire_bytes(proof);
    if index.is_proof_of_stake() {
        let mut p = Reader::new(&data[pos..]);
        let h = p.hash32()?;
        let n = p.u32()?;
        pos += p.position();
        index.prevout_stake = OutPoint::new(h, n);
        let mut raw = Reader::new(&data[pos..]);
        index.n_stake_time = raw.u32()?;
        pos += raw.position();
    }
    if pos != data.len() {
        return Err(SerializeError::InvalidTrailingData(data.len() - pos));
    }
    Ok(index)
}
/// Original `CDiskBlockIndex::GetBlockHash()` uses original header reconstruction;
/// `hashPrev`,`hashMerkleRoot`,`nTime`,`nBits`,`nNonce`,`nVersion`.
pub fn disk_block_index_get_hash(index: &DiskBlockIndex) -> Hash32 {
    let mut header = index.header.clone();
    header.prev_block = index.hash_prev.clone();
    // `hashMerkleRoot`, `nTime`, `nBits`, `nNonce` come from header.
    header.hash()
}
