//! Original Unify raw `blk*.dat` + `rev*.dat` records (testing only).
//!
//! This does not migrate original chains or replace original LevelDB. It
//! verifies original on-disk record layout and positions in fresh test files.

use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::block::Block;
use crate::proof_of_work::{check_proof_of_work, get_pow_hash};
use crate::serialize::{Hash32, SerializeError, Writer};
use crate::transaction::StreamOptions;
use crate::undo::{
    block_undo_checksum, read_block_undo_disk_payload, serialize_block_undo, varint_bytes,
    BlockUndoSerial, PCH_MESSAGE_START,
};

pub const MAX_BLOCKFILE_SIZE: u32 = 0x0800_0000; // 128 MiB
pub const BLOCKFILE_CHUNK_SIZE: u32 = 0x0100_0000; // 16 MiB
pub const UNDOFILE_CHUNK_SIZE: u32 = 0x0010_0000; // 1 MiB

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskBlockPos {
    pub n_file: i32,
    pub n_pos: u32,
}

impl DiskBlockPos {
    pub fn new(n_file: i32, n_pos: u32) -> Self {
        Self { n_file, n_pos }
    }
    pub fn set_null(&mut self) {
        self.n_file = -1;
        self.n_pos = 0;
    }
    pub fn is_null(&self) -> bool {
        self.n_file == -1
    }
}
impl Default for DiskBlockPos {
    fn default() -> Self {
        let mut p = Self::new(0, 0);
        p.set_null();
        p
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskTxPos {
    pub block_pos: DiskBlockPos,
    pub n_tx_offset: u32, // after header
}
impl DiskTxPos {
    pub fn new(block_pos: DiskBlockPos, n_tx_offset: u32) -> Self {
        Self {
            block_pos,
            n_tx_offset,
        }
    }
    pub fn set_null(&mut self) {
        self.block_pos.set_null();
        self.n_tx_offset = 0;
    }
    pub fn is_null(&self) -> bool {
        self.block_pos.is_null()
    }
}
impl Default for DiskTxPos {
    fn default() -> Self {
        let mut p = Self::new(DiskBlockPos::default(), 0);
        p.set_null();
        p
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BlockFileInfo {
    pub n_blocks: u32,
    pub n_size: u32,
    pub n_undo_size: u32,
    pub n_height_first: u32,
    pub n_height_last: u32,
    pub n_time_first: u64,
    pub n_time_last: u64,
}
impl BlockFileInfo {
    pub fn set_null(&mut self) {
        *self = Self::default();
    }
    pub fn add_block(&mut self, n_height_in: u32, n_time_in: u64) {
        if self.n_blocks == 0 || self.n_height_first > n_height_in {
            self.n_height_first = n_height_in;
        }
        if self.n_blocks == 0 || self.n_time_first > n_time_in {
            self.n_time_first = n_time_in;
        }
        self.n_blocks += 1;
        // Preserve original CBlockFileInfo::AddBlock exactly, including its
        // nHeightLast check against nHeightFirst rather than nHeightLast.
        if n_height_in > self.n_height_first {
            self.n_height_last = n_height_in;
        }
        if n_time_in > self.n_time_last {
            self.n_time_last = n_time_in;
        }
    }
    pub fn serialize(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for n in [
            self.n_blocks as u64,
            self.n_size as u64,
            self.n_undo_size as u64,
            self.n_height_first as u64,
            self.n_height_last as u64,
            self.n_time_first,
            self.n_time_last,
        ] {
            out.extend_from_slice(&varint_bytes(n));
        }
        out
    }
    pub fn deserialize(data: &[u8]) -> Result<Self, SerializeError> {
        let mut pos = 0usize;
        let value = Self {
            n_blocks: read_v(data, &mut pos)? as u32,
            n_size: read_v(data, &mut pos)? as u32,
            n_undo_size: read_v(data, &mut pos)? as u32,
            n_height_first: read_v(data, &mut pos)? as u32,
            n_height_last: read_v(data, &mut pos)? as u32,
            n_time_first: read_v(data, &mut pos)?,
            n_time_last: read_v(data, &mut pos)?,
        };
        if pos != data.len() {
            return Err(SerializeError::InvalidTrailingData(data.len() - pos));
        }
        Ok(value)
    }
}

fn read_v(data: &[u8], pos: &mut usize) -> Result<u64, SerializeError> {
    crate::undo::read_varint(data, pos)
}

fn append_varint(out: &mut Vec<u8>, n: u32) {
    out.extend_from_slice(&varint_bytes(n as u64));
}
fn append_varint_i32(out: &mut Vec<u8>, n: i32) {
    if n < 0 {
        // Original WriteVarInt<int> emits one masked byte for negative input.
        // (Original ReadVarInt would read it as positive; original disk
        // positions themselves are only serialized when valid / nonnegative.)
        out.push((n & 0x7f) as u8);
    } else {
        append_varint(out, n as u32);
    }
}

pub fn serialize_disk_block_pos(pos: &DiskBlockPos) -> Result<Vec<u8>, SerializeError> {
    let mut out = Vec::new();
    append_varint_i32(&mut out, pos.n_file);
    append_varint(&mut out, pos.n_pos);
    Ok(out)
}
pub fn serialize_disk_tx_pos(pos: &DiskTxPos) -> Result<Vec<u8>, SerializeError> {
    let mut out = serialize_disk_block_pos(&pos.block_pos)?;
    append_varint(&mut out, pos.n_tx_offset);
    Ok(out)
}

pub fn deserialize_disk_block_pos(data: &[u8]) -> Result<DiskBlockPos, SerializeError> {
    let mut pos = 0usize;
    let n_file = read_v(data, &mut pos)? as i32;
    let n_pos = read_v(data, &mut pos)? as u32;
    if pos != data.len() {
        return Err(SerializeError::InvalidTrailingData(data.len() - pos));
    }
    Ok(DiskBlockPos::new(n_file, n_pos))
}
pub fn deserialize_disk_tx_pos(data: &[u8]) -> Result<DiskTxPos, SerializeError> {
    let mut pos = 0usize;
    let n_file = read_v(data, &mut pos)? as i32;
    let n_pos = read_v(data, &mut pos)? as u32;
    let n_tx_offset = read_v(data, &mut pos)? as u32;
    if pos != data.len() {
        return Err(SerializeError::InvalidTrailingData(data.len() - pos));
    }
    Ok(DiskTxPos::new(
        DiskBlockPos::new(n_file, n_pos),
        n_tx_offset,
    ))
}

pub fn block_file_path(blocks_dir: &Path, n_file: i32, undo: bool) -> PathBuf {
    let prefix = if undo { "rev" } else { "blk" };
    blocks_dir.join(format!("{prefix}{n_file:05}.dat"))
}
pub fn blk_file_path(blocks_dir: &Path, n_file: i32) -> PathBuf {
    block_file_path(blocks_dir, n_file, false)
}
pub fn rev_file_path(blocks_dir: &Path, n_file: i32) -> PathBuf {
    block_file_path(blocks_dir, n_file, true)
}

#[derive(Debug)]
pub enum DiskError {
    Io(std::io::Error),
    Serialize(SerializeError),
    InvalidMessageStart,
    InvalidSize,
    ChecksumMismatch,
    ProofOfWork,
    HashMismatch,
}
impl From<std::io::Error> for DiskError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}
impl From<SerializeError> for DiskError {
    fn from(e: SerializeError) -> Self {
        Self::Serialize(e)
    }
}
impl std::fmt::Display for DiskError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::Serialize(e) => write!(f, "serialization error: {e}"),
            Self::InvalidMessageStart => write!(f, "invalid pchMessageStart"),
            Self::InvalidSize => write!(f, "invalid nSize"),
            Self::ChecksumMismatch => write!(f, "checksum mismatch"),
            Self::ProofOfWork => write!(f, "proof-of-work check failed"),
            Self::HashMismatch => write!(f, "block hash doesn't match index"),
        }
    }
}
impl std::error::Error for DiskError {}

fn open_at(path: &Path, pos: u32, append_seek_end: bool) -> Result<File, DiskError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    if append_seek_end {
        file.seek(SeekFrom::End(0))?;
    } else {
        file.seek(SeekFrom::Start(pos as u64))?;
    }
    Ok(file)
}

pub fn block_disk_record(block: &Block) -> Vec<u8> {
    let payload = block.serialize(StreamOptions::DISK_CURRENT);
    let n_size = payload.len() as u32;
    let mut out = Vec::with_capacity(payload.len() + 8);
    out.extend_from_slice(&PCH_MESSAGE_START);
    out.extend_from_slice(&n_size.to_le_bytes());
    out.extend_from_slice(&payload);
    out
}
pub fn block_disk_n_size(block: &Block) -> u32 {
    block.serialize(StreamOptions::DISK_CURRENT).len() as u32
}
pub fn block_disk_total_size(block: &Block) -> u32 {
    block_disk_n_size(block) + 8
}

/// Original `CBlock::WriteToDisk`, at explicit record-start offset.
/// `CDiskBlockPos::nPos` in `pos`, when provided by `FindBlockPos`, starts as
/// record-start; original updates it to payload-start. Here return payload-start.
pub fn write_block_to_disk_at(
    path: &Path,
    record_start: u32,
    block: &Block,
) -> Result<DiskBlockPos, DiskError> {
    let mut file = open_at(path, record_start, false)?;
    let record = block_disk_record(block);
    file.write_all(&record)?;
    file.flush()?;
    Ok(DiskBlockPos::new(0, record_start + 8))
}
/// Original `CBlock::WriteToDisk`; returned `nPos` is payload start.
pub fn write_block_to_disk(
    path: &Path,
    n_file: i32,
    record_start: u32,
    block: &Block,
) -> Result<DiskBlockPos, DiskError> {
    let mut pos = write_block_to_disk_at(path, record_start, block)?;
    pos.n_file = n_file;
    Ok(pos)
}

fn read_exact_at(path: &Path, pos: u32, len: usize) -> Result<Vec<u8>, DiskError> {
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(pos as u64))?;
    let mut out = vec![0; len];
    file.read_exact(&mut out)?;
    Ok(out)
}

fn read_u32_at(path: &Path, pos: u32) -> Result<u32, DiskError> {
    let raw = read_exact_at(path, pos, 4)?;
    Ok(u32::from_le_bytes(raw.try_into().unwrap()))
}

/// Original `CBlock::ReadFromDisk`: `pos` points at payload start, not record
/// magic/`nSize`; original checks PoW for proof-of-work blocks.
pub fn read_block_disk_payload_at(path: &Path, payload_pos: u32) -> Result<Block, DiskError> {
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(payload_pos as u64))?;
    let mut raw = Vec::new();
    file.read_to_end(&mut raw)?;
    let mut reader = crate::serialize::Reader::new(&raw);
    let block = Block::read_from(&mut reader, StreamOptions::DISK_CURRENT)?;
    if block.is_proof_of_work() {
        let pow_hash = get_pow_hash(&block.header);
        if !check_proof_of_work(&pow_hash, block.header.bits) {
            return Err(DiskError::ProofOfWork);
        }
    }
    Ok(block)
}
/// Original `CBlock::ReadFromDisk` for proof-of-stake blocks or testing PoW
/// payload framing without original PoW checking. Name explicitly says no check.
pub fn read_block_disk_payload_at_no_pow_check(
    path: &Path,
    payload_pos: u32,
) -> Result<Block, DiskError> {
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(payload_pos as u64))?;
    let mut raw = Vec::new();
    file.read_to_end(&mut raw)?;
    let mut reader = crate::serialize::Reader::new(&raw);
    Ok(Block::read_from(&mut reader, StreamOptions::DISK_CURRENT)?)
}

/// Original `CBlock::ReadFromDisk(const CBlockIndex* pindex)`: read payload
/// at `payload_pos` (with PoW check for PoW blocks), then require
/// `block.GetHash() == pindex->GetBlockHash()`.
pub fn read_block_from_disk_index(
    path: &Path,
    payload_pos: u32,
    expected_hash: &Hash32,
) -> Result<Block, DiskError> {
    let block = read_block_disk_payload_at(path, payload_pos)?;
    if block.hash() != *expected_hash {
        return Err(DiskError::HashMismatch);
    }
    Ok(block)
}

/// Original `LoadExternalBlockFile` scanning core (no `ProcessBlock`):
/// byte-scan for `pchMessageStart`, validate `80 <= nSize <= MAX_BLOCK_SIZE`,
/// deserialize bounded payload; on bad magic/size/deserialize resume one
/// byte past the candidate magic start. `start_byte` mirrors skipping the
/// already-indexed prefix. Returns `(record_start, block)` per framed block.
pub fn scan_framed_blocks(data: &[u8], start_byte: usize) -> Vec<(usize, Block)> {
    let mut found = Vec::new();
    if start_byte >= data.len() {
        return found;
    }
    let mut rewind = start_byte;
    while rewind < data.len() {
        // FindByte(pchMessageStart[0])
        let mut pos = rewind;
        while pos < data.len() && data[pos] != PCH_MESSAGE_START[0] {
            pos += 1;
        }
        if pos + 4 > data.len() {
            break;
        }
        if data[pos..pos + 4] != PCH_MESSAGE_START {
            rewind = pos + 1;
            continue;
        }
        if pos + 8 > data.len() {
            break;
        }
        let n_size = u32::from_le_bytes(data[pos + 4..pos + 8].try_into().unwrap()) as usize;
        if !(80..=crate::transaction::MAX_BLOCK_SIZE).contains(&n_size) {
            rewind = pos + 1;
            continue;
        }
        let payload_start = pos + 8;
        let payload_end = payload_start.saturating_add(n_size);
        if payload_end > data.len() {
            rewind = pos + 1;
            continue;
        }
        let mut reader = crate::serialize::Reader::new(&data[payload_start..payload_end]);
        match Block::read_from(&mut reader, StreamOptions::DISK_CURRENT) {
            Ok(block) => {
                found.push((pos, block));
                rewind = payload_end;
            }
            Err(_) => {
                rewind = pos + 1;
            }
        }
    }
    found
}

pub fn read_framed_block_record_at(path: &Path, record_start: u32) -> Result<Block, DiskError> {
    let magic = read_exact_at(path, record_start, 4)?;
    if magic != PCH_MESSAGE_START {
        return Err(DiskError::InvalidMessageStart);
    }
    let n_size = read_u32_at(path, record_start + 4)?;
    let payload = read_exact_at(path, record_start + 8, n_size as usize)?;
    Ok(Block::deserialize(&payload, StreamOptions::DISK_CURRENT)?)
}

/// Original `GetSizeOfCompactSize`.
pub fn compact_size_len(n: u64) -> usize {
    let mut w = Writer::new();
    w.compact_size(n);
    w.bytes.len()
}

/// Original `ConnectBlock` transaction-index construction. `block_pos` is
/// payload-start (`CBlockIndex::GetBlockPos`); `nTxOffset` is relative to just
/// after `CBlockHeader`. `CDiskTxPos`, `CDiskBlockPos`, `nTxOffset`, `nPos`,
/// `nFile`, `nHeight`, `nTime`, `SER_DISK`, `CLIENT_VERSION`, `CTransaction`.
pub fn block_disk_tx_positions(block_pos: DiskBlockPos, block: &Block) -> Vec<(Hash32, DiskTxPos)> {
    let mut pos = DiskTxPos::new(
        block_pos,
        compact_size_len(block.transactions.len() as u64) as u32,
    );
    let mut v_pos = Vec::with_capacity(block.transactions.len());
    for tx in &block.transactions {
        let hash = tx.hash();
        v_pos.push((hash, pos.clone()));
        pos.n_tx_offset += tx.serialized_size(StreamOptions::DISK_CURRENT) as u32;
    }
    v_pos
}

/// Original `CBlockUndo::WriteToDisk`. `record_start` is where magic + `nSize`
/// are written; returned `nPos` is payload start.
pub fn write_undo_to_disk(
    path: &Path,
    n_file: i32,
    record_start: u32,
    undo: &BlockUndoSerial,
    hash_block: &Hash32,
) -> Result<DiskBlockPos, DiskError> {
    let serialized = serialize_block_undo(undo);
    let checksum = block_undo_checksum(hash_block, &serialized);
    let n_size = (serialized.len() + 32) as u32;
    let mut record = Vec::with_capacity(serialized.len() + 40);
    record.extend_from_slice(&PCH_MESSAGE_START);
    record.extend_from_slice(&n_size.to_le_bytes());
    record.extend_from_slice(&serialized);
    record.extend_from_slice(&checksum.0);
    let mut file = open_at(path, record_start, false)?;
    file.write_all(&record)?;
    file.flush()?;
    Ok(DiskBlockPos::new(n_file, record_start + 8))
}

/// Original `CBlockUndo::ReadFromDisk`. `payload_pos` points at serialized
/// undo + checksum; original reads serialization then checksum and verifies it.
pub fn read_undo_disk_payload_at(
    path: &Path,
    payload_pos: u32,
    hash_block: &Hash32,
) -> Result<BlockUndoSerial, DiskError> {
    if payload_pos < 4 {
        return Err(DiskError::InvalidSize);
    }
    let n_size = read_u32_at(path, payload_pos - 4)?;
    if n_size < 32 {
        return Err(DiskError::InvalidSize);
    }
    let payload = read_exact_at(path, payload_pos, n_size as usize)?;
    Ok(read_block_undo_disk_payload(&payload, hash_block)?)
}
/// Checksum-verified reading when caller already has payload; wrapper retained
/// for generated-vector tests.
pub fn read_undo_disk_payload(
    payload: &[u8],
    hash_block: &Hash32,
) -> Result<BlockUndoSerial, DiskError> {
    Ok(read_block_undo_disk_payload(payload, hash_block)?)
}

#[derive(Clone, Debug, Default)]
pub struct BlockFileAllocator {
    pub n_last_block_file: i32,
    pub info_last_block_file: BlockFileInfo,
    pub other_block_files: BTreeMap<i32, BlockFileInfo>,
}
impl BlockFileAllocator {
    pub fn find_block_pos(&mut self, n_add_size: u32, n_height: u32, n_time: u64) -> DiskBlockPos {
        while self.info_last_block_file.n_size.saturating_add(n_add_size) >= MAX_BLOCKFILE_SIZE {
            self.n_last_block_file += 1;
            self.info_last_block_file = BlockFileInfo::default();
        }
        let pos = DiskBlockPos::new(self.n_last_block_file, self.info_last_block_file.n_size);
        self.info_last_block_file.n_size += n_add_size;
        self.info_last_block_file.add_block(n_height, n_time);
        pos
    }

    /// Original `FindBlockPos` rollover: `FlushBlockFile(true)` on the file
    /// being left (truncate to its recorded `nSize`/`nUndoSize`, commit),
    /// then advance `nLastBlockFile`. Returns the position plus flush outcome
    /// (`None` when no rollover occurred).
    pub fn find_block_pos_with_flush(
        &mut self,
        blocks_dir: &Path,
        n_add_size: u32,
        n_height: u32,
        n_time: u64,
    ) -> Result<(DiskBlockPos, Option<FlushBlockFileOutcome>), DiskError> {
        let mut flush_outcome = None;
        while self.info_last_block_file.n_size.saturating_add(n_add_size) >= MAX_BLOCKFILE_SIZE {
            flush_outcome = Some(flush_block_file(
                blocks_dir,
                self.n_last_block_file,
                &self.info_last_block_file,
                true,
            )?);
            self.n_last_block_file += 1;
            self.info_last_block_file = BlockFileInfo::default();
        }
        let pos = DiskBlockPos::new(self.n_last_block_file, self.info_last_block_file.n_size);
        self.info_last_block_file.n_size += n_add_size;
        self.info_last_block_file.add_block(n_height, n_time);
        Ok((pos, flush_outcome))
    }

    pub fn find_undo_pos(&mut self, n_file: i32, n_add_size: u32) -> DiskBlockPos {
        let mut pos = DiskBlockPos::new(n_file, 0);
        if n_file == self.n_last_block_file {
            pos.n_pos = self.info_last_block_file.n_undo_size;
            self.info_last_block_file.n_undo_size += n_add_size;
        } else {
            let mut info = self.other_block_files.remove(&n_file).unwrap_or_default();
            pos.n_pos = info.n_undo_size;
            info.n_undo_size += n_add_size;
            self.other_block_files.insert(n_file, info);
        }
        pos
    }
}

/// Original `FindBlockPos(..., fKnown=true)` in-memory testing core.
/// `pos.n_pos` is caller-provided; original known-position path doesn't assign
/// it in `FindBlockPos`, but `CBlock::WriteToDisk` later updates it to payload
/// start. `n_pos` supplies original record start. `n_add_size`, `n_height`, and
/// `n_time` match original. `other_block_files` supplies `ReadBlockFileInfo`.
pub fn find_block_pos_known(
    allocator: &mut BlockFileAllocator,
    pos_in: DiskBlockPos,
    n_add_size: u32,
    n_height: u32,
    n_time: u64,
) -> DiskBlockPos {
    if allocator.n_last_block_file != pos_in.n_file {
        allocator.n_last_block_file = pos_in.n_file;
        allocator.info_last_block_file = allocator
            .other_block_files
            .remove(&pos_in.n_file)
            .unwrap_or_default();
    }
    allocator.info_last_block_file.n_size += n_add_size;
    allocator.info_last_block_file.add_block(n_height, n_time);
    pos_in
}

/// Original `FileCommit` testing equivalent: flush userspace buffering happens
/// at caller; `sync_all` maps original `FileCommit` / `fsync`.
pub fn file_commit(file: &File) -> Result<(), std::io::Error> {
    file.sync_all()
}

/// Original `FlushBlockFile(false)` outcome for `nLastBlockFile`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlushBlockFileOutcome {
    pub block_file_committed: bool,
    pub undo_file_committed: bool,
    pub block_truncated_to: Option<u32>,
    pub undo_truncated_to: Option<u32>,
}

/// Original `FlushBlockFile(fFinalize)`. Opens `CDiskBlockPos(nLastBlockFile,0)`
/// via original `OpenDiskFile` semantics (`rb+`, creating `wb+` if missing;
/// null pos `nFile=-1` opens nothing). If `f_finalize`, `TruncateFile` to
/// `infoLastBlockFile.nSize` (blk) / `nUndoSize` (rev) first, then
/// `FileCommit` (`sync_all`) and close. Testing maps `fclose` to drop.
pub fn flush_block_file(
    blocks_dir: &Path,
    n_last_block_file: i32,
    info: &BlockFileInfo,
    f_finalize: bool,
) -> Result<FlushBlockFileOutcome, DiskError> {
    if n_last_block_file == -1 {
        return Ok(FlushBlockFileOutcome {
            block_file_committed: false,
            undo_file_committed: false,
            block_truncated_to: None,
            undo_truncated_to: None,
        });
    }
    let mut outcome = FlushBlockFileOutcome {
        block_file_committed: false,
        undo_file_committed: false,
        block_truncated_to: None,
        undo_truncated_to: None,
    };
    for (undo, size) in [(false, info.n_size), (true, info.n_undo_size)] {
        let path = block_file_path(blocks_dir, n_last_block_file, undo);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)?;
        if f_finalize {
            file.set_len(size as u64)?;
            if undo {
                outcome.undo_truncated_to = Some(size);
            } else {
                outcome.block_truncated_to = Some(size);
            }
        }
        file_commit(&file)?;
        if undo {
            outcome.undo_file_committed = true;
        } else {
            outcome.block_file_committed = true;
        }
    }
    Ok(outcome)
}

/// Original `CBlock::WriteToDisk` + `FindBlockPos` append testing, without
/// disk-space preallocation / LevelDB persistence. `n_add_size=nBlockSize+8`.
pub fn append_block_to_disk(
    blocks_dir: &Path,
    allocator: &mut BlockFileAllocator,
    block: &Block,
    n_height: u32,
    n_time: u64,
) -> Result<DiskBlockPos, DiskError> {
    let n_add_size = block_disk_total_size(block);
    let record_start = allocator.find_block_pos(n_add_size, n_height, n_time);
    let path = blk_file_path(blocks_dir, record_start.n_file);
    let mut payload_pos = write_block_to_disk_at(&path, record_start.n_pos, block)?;
    payload_pos.n_file = record_start.n_file; // `write_block_to_disk_at` returns payload start; original `FindBlockPos`
                                              // returned record start before `CBlock::WriteToDisk`, which updates `nPos`.
    let file = OpenOptions::new().read(true).write(true).open(&path)?;
    file_commit(&file)?;
    Ok(payload_pos)
}

/// Original `CBlockUndo::WriteToDisk` + `FindUndoPos` append testing, without
/// disk-space preallocation / LevelDB persistence. `n_add_size=nSize+8`, where
/// `nSize=serialized_undo_len + checksum32`.
pub fn append_undo_to_disk(
    blocks_dir: &Path,
    allocator: &mut BlockFileAllocator,
    n_file: i32,
    undo: &BlockUndoSerial,
    hash_block: &Hash32,
) -> Result<DiskBlockPos, DiskError> {
    let serialized = serialize_block_undo(undo);
    let n_add_size = (serialized.len() + 40) as u32;
    let record_start = allocator.find_undo_pos(n_file, n_add_size);
    let path = rev_file_path(blocks_dir, n_file);
    let payload_pos = write_undo_to_disk(&path, n_file, record_start.n_pos, undo, hash_block)?;
    let file = OpenOptions::new().read(true).write(true).open(&path)?;
    file_commit(&file)?;
    Ok(payload_pos)
}

/// `FindBlockPos` testing core (no disk-space preallocation / LevelDB persistence).
pub fn find_block_pos(
    info: &mut BlockFileInfo,
    n_last_block_file: &mut i32,
    n_add_size: u32,
    n_height: u32,
    n_time: u64,
) -> DiskBlockPos {
    while info.n_size.saturating_add(n_add_size) >= MAX_BLOCKFILE_SIZE {
        *n_last_block_file += 1;
        *info = BlockFileInfo::default();
    }
    let pos = DiskBlockPos::new(*n_last_block_file, info.n_size);
    info.n_size += n_add_size;
    info.add_block(n_height, n_time);
    pos
}
/// `FindUndoPos` testing core for a single already-loaded `CBlockFileInfo`.
pub fn find_undo_pos(info: &mut BlockFileInfo, n_file: i32, n_add_size: u32) -> DiskBlockPos {
    let pos_n_pos = info.n_undo_size;
    info.n_undo_size += n_add_size;
    DiskBlockPos::new(n_file, pos_n_pos)
}
