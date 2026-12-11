//! Original Unify `CBlockUndo` + `CTxOutCompressor` + `CScriptCompressor`
//! serialization and disk checksum/framing. No pruning assumptions changed.

use crate::hash::double_sha256;
use crate::script::{OP_CHECKSIG, OP_DUP, OP_EQUAL, OP_EQUALVERIFY, OP_HASH160};
use crate::serialize::{Hash32, Reader, SerializeError, Writer};
use crate::transaction::TxOut;

pub const PCH_MESSAGE_START: [u8; 4] = [0xc4, 0x47, 0xf9, 0xee];
pub const N_SPECIAL_SCRIPTS: usize = 6;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TxOutUndo {
    pub txout: TxOut,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TxInUndoSerial {
    pub txout: TxOut,
    pub f_coin_base: bool,
    pub n_height: u32,
    pub n_version: i32,
}
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TxUndoSerial {
    pub vprevout: Vec<TxInUndoSerial>,
}
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct BlockUndoSerial {
    pub vtxundo: Vec<TxUndoSerial>,
}

pub fn varint_bytes(n: u64) -> Vec<u8> {
    let mut out = Vec::new();
    write_varint_original(&mut out, n);
    out
}
fn write_varint_original(out: &mut Vec<u8>, mut n: u64) {
    let mut tmp = [0u8; 10];
    let mut len = 0usize;
    loop {
        tmp[len] = ((n & 0x7f) as u8) | if len == 0 { 0 } else { 0x80 };
        if n <= 0x7f {
            break;
        }
        n = (n >> 7) - 1;
        len += 1;
    }
    while len > 0 {
        out.push(tmp[len]);
        len -= 1;
    }
    out.push(tmp[0]);
}

pub fn read_varint(data: &[u8], pos: &mut usize) -> Result<u64, SerializeError> {
    let mut n = 0u64;
    loop {
        let ch = *data.get(*pos).ok_or(SerializeError::UnexpectedEnd {
            needed: 1,
            remaining: 0,
        })?;
        *pos += 1;
        n = (n << 7) | ((ch & 0x7f) as u64);
        if ch & 0x80 != 0 {
            n += 1;
        } else {
            return Ok(n);
        }
    }
}

pub fn compress_amount(mut n: u64) -> u64 {
    if n == 0 {
        return 0;
    }
    let mut e = 0;
    while n.is_multiple_of(10) && e < 9 {
        n /= 10;
        e += 1;
    }
    if e < 9 {
        let d = n % 10;
        n /= 10;
        1 + (n * 9 + d - 1) * 10 + e
    } else {
        1 + (n - 1) * 10 + 9
    }
}
pub fn decompress_amount(mut x: u64) -> u64 {
    if x == 0 {
        return 0;
    }
    x -= 1;
    let mut e = (x % 10) as i32;
    x /= 10;
    let mut n;
    if e < 9 {
        let d = (x % 9) + 1;
        x /= 9;
        n = x * 10 + d;
    } else {
        n = x + 1;
    }
    while e > 0 {
        n *= 10;
        e -= 1;
    }
    n
}

pub fn script_compress(script: &[u8]) -> Option<Vec<u8>> {
    // P2PKH
    if script.len() == 25
        && script[0] == OP_DUP
        && script[1] == OP_HASH160
        && script[2] == 20
        && script[23] == OP_EQUALVERIFY
        && script[24] == OP_CHECKSIG
    {
        let mut out = vec![0];
        out.extend_from_slice(&script[3..23]);
        return Some(out);
    }
    // P2SH
    if script.len() == 23 && script[0] == OP_HASH160 && script[1] == 20 && script[22] == OP_EQUAL {
        let mut out = vec![1];
        out.extend_from_slice(&script[2..22]);
        return Some(out);
    }
    // P2PK compressed + uncompressed. Original only compresses if fully valid.
    if script.len() == 35
        && script[0] == 33
        && (script[1] == 0x02 || script[1] == 0x03)
        && script[34] == OP_CHECKSIG
    {
        let mut out = vec![script[1]];
        out.extend_from_slice(&script[2..34]);
        return Some(out);
    }
    if script.len() == 67 && script[0] == 65 && script[1] == 0x04 && script[66] == OP_CHECKSIG {
        if let Ok(pk) = secp256k1::PublicKey::from_slice(&script[1..66]) {
            let mut out = vec![4 | (script[65] & 1)];
            out.extend_from_slice(&pk.serialize()[1..]); // original compressed memcpy then Decompress later; output X only
                                                         // Original output contains X only, but `pk.serialize()[1..33]`.
            out = vec![4 | (script[65] & 1)];
            out.extend_from_slice(&script[2..34]);
            return Some(out);
        }
    }
    None
}
// Original uncompressed P2PK output X (not compressed Y) prefixed 4/5; X is raw script[2..34].
pub fn script_compress_uncompressed_p2pk_x(script: &[u8]) -> Option<Vec<u8>> {
    if script.len() == 67
        && script[0] == 65
        && script[1] == 0x04
        && script[66] == OP_CHECKSIG
        && secp256k1::PublicKey::from_slice(&script[1..66]).is_ok()
    {
        let mut out = vec![4 | (script[65] & 1)];
        out.extend_from_slice(&script[2..34]);
        return Some(out);
    }
    None
}

pub fn script_serialize(script: &[u8], out: &mut Vec<u8>) {
    if let Some(compr) = script_compress_valid(script) {
        out.extend_from_slice(&compr);
        return;
    }
    let n_size = script.len() + N_SPECIAL_SCRIPTS;
    let mut v = Vec::new();
    write_varint_original(&mut v, n_size as u64);
    v.extend_from_slice(script);
    out.extend_from_slice(&v);
}
fn script_compress_valid(script: &[u8]) -> Option<Vec<u8>> {
    let c = script_compress(script);
    if c.is_some() {
        return c;
    }
    script_compress_uncompressed_p2pk_x(script)
}
pub fn script_serialized_size(script: &[u8]) -> usize {
    if let Some(compr) = script_compress_valid(script) {
        compr.len()
    } else {
        varint_bytes((script.len() + N_SPECIAL_SCRIPTS) as u64).len() + script.len()
    }
}

pub fn script_deserialize(data: &[u8], pos: &mut usize) -> Result<Vec<u8>, SerializeError> {
    let n_size = read_varint(data, pos)? as usize;
    if n_size < N_SPECIAL_SCRIPTS {
        let need = if n_size == 0 || n_size == 1 {
            20
        } else if (2..=5).contains(&n_size) {
            32
        } else {
            0
        };
        let chunk = take(data, pos, need)?;
        return script_decompress(n_size, chunk);
    }
    let len = n_size - N_SPECIAL_SCRIPTS;
    Ok(take(data, pos, len)?.to_vec())
}
fn take<'a>(data: &'a [u8], pos: &mut usize, len: usize) -> Result<&'a [u8], SerializeError> {
    if data.len().saturating_sub(*pos) < len {
        return Err(SerializeError::UnexpectedEnd {
            needed: len,
            remaining: data.len().saturating_sub(*pos),
        });
    }
    let out = &data[*pos..*pos + len];
    *pos += len;
    Ok(out)
}
fn script_decompress(n_size: usize, in_bytes: &[u8]) -> Result<Vec<u8>, SerializeError> {
    match n_size {
        0 => {
            let mut s = vec![OP_DUP, OP_HASH160, 20];
            s.extend_from_slice(in_bytes);
            s.push(OP_EQUALVERIFY);
            s.push(OP_CHECKSIG);
            Ok(s)
        }
        1 => {
            let mut s = vec![OP_HASH160, 20];
            s.extend_from_slice(in_bytes);
            s.push(OP_EQUAL);
            Ok(s)
        }
        2 | 3 => {
            let mut s = vec![33, n_size as u8];
            s.extend_from_slice(in_bytes);
            s.push(OP_CHECKSIG);
            Ok(s)
        }
        4 | 5 => {
            let mut vch = [0u8; 33];
            vch[0] = (n_size - 2) as u8;
            vch[1..].copy_from_slice(in_bytes);
            let pk = secp256k1::PublicKey::from_slice(&vch)
                .map_err(|_| SerializeError::InvalidCompactSize(0, 0))?;
            let uncompressed = pk.serialize_uncompressed();
            let mut s = vec![65];
            s.extend_from_slice(&uncompressed);
            s.push(OP_CHECKSIG);
            Ok(s)
        }
        _ => Err(SerializeError::InvalidCompactSize(0, 0)),
    }
}

pub fn serialize_txout_compressor(out: &TxOut, dst: &mut Vec<u8>) {
    let mut amount = Vec::new();
    let n_val = compress_amount(out.value.max(0) as u64);
    write_varint_original(&mut amount, n_val);
    dst.extend_from_slice(&amount);
    script_serialize(&out.script_pub_key, dst);
}
pub fn deserialize_txout_compressor(data: &[u8], pos: &mut usize) -> Result<TxOut, SerializeError> {
    let n_val = decompress_amount(read_varint(data, pos)?);
    let script_pub_key = script_deserialize(data, pos)?;
    Ok(TxOut {
        value: n_val as i64,
        script_pub_key,
    })
}

pub fn serialize_txin_undo(undo: &TxInUndoSerial, dst: &mut Vec<u8>) {
    let n_code = undo.n_height * 2 + (if undo.f_coin_base { 1 } else { 0 });
    let mut v = Vec::new();
    write_varint_original(&mut v, n_code as u64);
    dst.extend_from_slice(&v);
    if undo.n_height > 0 {
        let mut v = Vec::new();
        write_varint_original(&mut v, undo.n_version as u64);
        dst.extend_from_slice(&v);
    }
    serialize_txout_compressor(&undo.txout, dst);
}
pub fn deserialize_txin_undo(
    data: &[u8],
    pos: &mut usize,
) -> Result<TxInUndoSerial, SerializeError> {
    let n_code = read_varint(data, pos)? as u32;
    let n_height = n_code / 2;
    let f_coin_base = n_code & 1 != 0;
    let n_version = if n_height > 0 {
        read_varint(data, pos)? as i32
    } else {
        0
    };
    let txout = deserialize_txout_compressor(data, pos)?;
    Ok(TxInUndoSerial {
        txout,
        f_coin_base,
        n_height,
        n_version,
    })
}

pub fn serialize_block_undo(undo: &BlockUndoSerial) -> Vec<u8> {
    let mut out = Vec::new();
    append_compact(&mut out, undo.vtxundo.len());
    for tx in &undo.vtxundo {
        append_compact(&mut out, tx.vprevout.len());
        for prev in &tx.vprevout {
            serialize_txin_undo(prev, &mut out);
        }
    }
    out
}

fn append_compact(out: &mut Vec<u8>, n: usize) {
    let mut w = Writer::new();
    w.compact_size(n as u64);
    out.extend_from_slice(&w.bytes);
}

pub fn deserialize_block_undo(data: &[u8]) -> Result<BlockUndoSerial, SerializeError> {
    let mut pos = 0usize;
    let tx_count = read_compact(data, &mut pos)?;
    let mut vtxundo = Vec::new();
    for _ in 0..tx_count {
        let in_count = read_compact(data, &mut pos)?;
        let mut vprevout = Vec::new();
        for _ in 0..in_count {
            vprevout.push(deserialize_txin_undo(data, &mut pos)?);
        }
        vtxundo.push(TxUndoSerial { vprevout });
    }
    if pos != data.len() {
        return Err(SerializeError::InvalidTrailingData(data.len() - pos));
    }
    Ok(BlockUndoSerial { vtxundo })
}
fn read_compact(data: &[u8], pos: &mut usize) -> Result<usize, SerializeError> {
    let mut r = Reader::new(&data[*pos..]);
    let n = r.compact_size()?;
    let used = r.position();
    *pos += used;
    Ok(n as usize)
}

pub fn block_undo_checksum(hash_block: &Hash32, serialized_undo: &[u8]) -> Hash32 {
    let mut data = Vec::with_capacity(32 + serialized_undo.len());
    data.extend_from_slice(&hash_block.0);
    data.extend_from_slice(serialized_undo);
    Hash32(double_sha256(&data))
}

pub fn block_undo_disk_record(hash_block: &Hash32, undo: &BlockUndoSerial) -> (Vec<u8>, u32) {
    let serialized = serialize_block_undo(undo);
    let checksum = block_undo_checksum(hash_block, &serialized);
    let n_size = serialized.len() as u32 + 32; // original nSize excludes 4-byte header len, includes checksum
    let _ = n_size;
    let payload_pos = 8u32;
    let mut out = Vec::new();
    out.extend_from_slice(&PCH_MESSAGE_START);
    out.extend_from_slice(&(serialized.len() as u32 + 32).to_le_bytes());
    out.extend_from_slice(&serialized);
    out.extend_from_slice(&checksum.0);
    (out, payload_pos)
}
/// Total bytes reserved/appended by `CBlockUndo::WriteToDisk`; original
/// `FindUndoPos` `nAddSize = GetSerializeSize(*this) + 40`. Framed `nSize`
/// itself is `serialized_undo_len + 32`; see `block_undo_disk_record`.
pub fn block_undo_disk_record_len(undo: &BlockUndoSerial) -> u32 {
    (serialize_block_undo(undo).len() + 40) as u32
}
pub fn read_block_undo_disk_payload(
    payload: &[u8],
    hash_block: &Hash32,
) -> Result<BlockUndoSerial, SerializeError> {
    if payload.len() < 32 {
        return Err(SerializeError::UnexpectedEnd {
            needed: 32,
            remaining: payload.len(),
        });
    }
    let serialized_len = payload.len() - 32;
    let serialized_undo = &payload[..serialized_len];
    let checksum_bytes: [u8; 32] = payload[serialized_len..].try_into().unwrap();
    let checksum = Hash32::from_wire_bytes(checksum_bytes);
    if !verify_block_undo_checksum(hash_block, serialized_undo, &checksum) {
        return Err(SerializeError::ChecksumMismatch);
    }
    deserialize_block_undo(serialized_undo)
}
pub fn verify_block_undo_checksum(
    hash_block: &Hash32,
    serialized_undo: &[u8],
    checksum: &Hash32,
) -> bool {
    block_undo_checksum(hash_block, serialized_undo) == *checksum
}

/// Inverse of [`from_chain_undo`]: serialized `CBlockUndo` back to the
/// in-memory chain undo consumed by `DisconnectBlock`.
pub fn to_chain_undo(undo: &BlockUndoSerial) -> crate::chain::BlockUndo {
    let mut out = crate::chain::BlockUndo::default();
    for tx in &undo.vtxundo {
        out.vtxundo.push(crate::chain::TxUndo {
            vprevout: tx
                .vprevout
                .iter()
                .map(|u| crate::chain::TxInUndo {
                    txout: u.txout.clone(),
                    f_coin_base: u.f_coin_base,
                    n_height: u.n_height,
                    n_version: u.n_version,
                })
                .collect(),
        });
    }
    out
}

// Convenience conversion from chain in-memory undo. `TxOut::null` outputs are
// not produced by ConnectBlock; caller must reject them.
pub fn from_chain_undo(undo: &crate::chain::BlockUndo) -> BlockUndoSerial {
    let mut out = BlockUndoSerial::default();
    for tx in &undo.vtxundo {
        out.vtxundo.push(TxUndoSerial {
            vprevout: tx
                .vprevout
                .iter()
                .map(|u| TxInUndoSerial {
                    txout: u.txout.clone(),
                    f_coin_base: u.f_coin_base,
                    n_height: u.n_height,
                    n_version: u.n_version,
                })
                .collect(),
        });
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn varint_original_vectors() {
        for (n, hex) in [
            (0, "00"),
            (1, "01"),
            (127, "7f"),
            (128, "8000"),
            (255, "807f"),
            (256, "8100"),
            (16383, "fe7f"),
            (16384, "ff00"),
            (16511, "ff7f"),
            (65535, "82fe7f"),
            (4294967296u64, "8efefeff00"),
        ] {
            let expected = crate::serialize::hex_decode(hex).unwrap();
            assert_eq!(varint_bytes(n), expected, "n={n}");
        }
    }
}
