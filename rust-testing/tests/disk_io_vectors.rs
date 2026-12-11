use unify_rust_testing::block::{Block, BlockHeader};
use unify_rust_testing::disk_io::*;
use unify_rust_testing::serialize::{hex_encode, Hash32};
use unify_rust_testing::transaction::{OutPoint, StreamOptions, Transaction, TxIn, TxOut};
use unify_rust_testing::undo::{BlockUndoSerial, PCH_MESSAGE_START};

fn sample_block() -> Block {
    let mut tx = Transaction::new();
    tx.version = 4;
    tx.time = 10;
    tx.vin
        .push(TxIn::new(OutPoint::null(), vec![0x51], u32::MAX));
    tx.vout.push(TxOut::new(1_000, vec![0x51]));
    let mut block = Block {
        header: BlockHeader {
            version: 3,
            prev_block: Hash32::from_wire_bytes([1; 32]),
            merkle_root: Hash32::from_wire_bytes([2; 32]),
            time: 1_497_449_710,
            bits: 0x1a2b3c4d,
            nonce: 99,
        },
        transactions: vec![tx],
        block_sig: vec![1, 2, 3],
    };
    block.header.merkle_root = block.build_merkle_root();
    block
}

fn tmp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "unify-rust-disk-test-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn disk_block_pos_disk_tx_pos_and_file_names_original() {
    let mut null = DiskBlockPos::default();
    assert!(null.is_null());
    let bytes = serialize_disk_block_pos(&null).unwrap();
    assert_eq!(hex_encode(&bytes), "7f00");
    null.set_null();
    assert!(null.is_null());
    let pos = DiskBlockPos::new(1, 2);
    let tx = DiskTxPos::new(pos, 3);
    assert_eq!(hex_encode(&serialize_disk_tx_pos(&tx).unwrap()), "010203");
    let mut null_tx = DiskTxPos::default();
    assert!(null_tx.is_null());
    null_tx.set_null();
    let blocks = std::path::Path::new("blocks");
    assert_eq!(
        blk_file_path(blocks, 1).file_name().unwrap(),
        "blk00001.dat"
    );
    assert_eq!(
        rev_file_path(blocks, 1).file_name().unwrap(),
        "rev00001.dat"
    );
    assert_eq!(PCH_MESSAGE_START, [0xc4, 0x47, 0xf9, 0xee]);
}

#[test]
fn original_cblock_write_to_disk_record_framing_and_read() {
    let dir = tmp_dir("block");
    let path = dir.join("blk00000.dat");
    let block = sample_block();
    let payload = block.serialize(StreamOptions::DISK_CURRENT);
    let expected_record = block_disk_record(&block);
    let payload_pos = write_block_to_disk(&path, 0, 0, &block).unwrap();
    assert_eq!(payload_pos, DiskBlockPos::new(0, 8));
    let raw = std::fs::read(&path).unwrap();
    assert_eq!(raw, expected_record);
    let n_size = u32::from_le_bytes(raw[4..8].try_into().unwrap());
    assert_eq!(n_size as usize, payload.len());
    assert_eq!(&raw[..4], &PCH_MESSAGE_START);
    assert_eq!(block_disk_n_size(&block), n_size);
    assert_eq!(block_disk_total_size(&block), n_size + 8);
    let read = read_framed_block_record_at(&path, 0).unwrap();
    assert_eq!(read, block);
    let read_payload = read_block_disk_payload_at_no_pow_check(&path, payload_pos.n_pos).unwrap();
    assert_eq!(read_payload, block);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn original_cblockundo_write_to_disk_checksum_and_read() {
    let dir = tmp_dir("undo");
    let path = dir.join("rev00000.dat");
    let undo = BlockUndoSerial::default();
    let hash_block = Hash32::from_wire_bytes([9; 32]);
    let payload_pos = write_undo_to_disk(&path, 0, 0, &undo, &hash_block).unwrap();
    assert_eq!(payload_pos.n_pos, 8);
    let raw = std::fs::read(&path).unwrap();
    let n_size = u32::from_le_bytes(raw[4..8].try_into().unwrap());
    assert_eq!(&raw[..4], &PCH_MESSAGE_START);
    assert_eq!(n_size as usize, raw.len() - 8);
    assert_eq!(n_size, 33); // CompactSize(empty vtxundo)=1 + checksum32; serialized size1 +32
    let read = read_undo_disk_payload_at(&path, payload_pos.n_pos, &hash_block).unwrap();
    assert_eq!(read, undo);

    let mut bytes = std::fs::read(&path).unwrap();
    let checksum_last = bytes.len() - 1;
    bytes[checksum_last] ^= 1;
    std::fs::write(&path, &bytes).unwrap();
    assert!(read_undo_disk_payload_at(&path, payload_pos.n_pos, &hash_block).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn original_cblockfileinfo_find_block_pos_find_undo_pos() {
    let mut info = BlockFileInfo::default();
    info.add_block(5, 100);
    assert_eq!(info.n_blocks, 1);
    assert_eq!(info.n_height_first, 5);
    assert_eq!(info.n_time_first, 100);
    let serialized = info.serialize();
    assert!(!serialized.is_empty());
    let mut n_last = 0;
    let mut info = BlockFileInfo {
        n_size: 10,
        n_undo_size: 20,
        ..Default::default()
    };
    let pos = find_block_pos(&mut info, &mut n_last, 30, 1, 100);
    assert_eq!(pos, DiskBlockPos::new(0, 10));
    assert_eq!(info.n_size, 40);
    assert_eq!(n_last, 0);
    let undo_pos = find_undo_pos(&mut info, 0, 50);
    assert_eq!(undo_pos, DiskBlockPos::new(0, 20));
    assert_eq!(info.n_undo_size, 70);
    let mut roll_info = BlockFileInfo {
        n_size: MAX_BLOCKFILE_SIZE - 7,
        ..Default::default()
    };
    let mut roll_file = 0;
    let pos = find_block_pos(&mut roll_info, &mut roll_file, 8, 0, 0);
    assert_eq!(pos, DiskBlockPos::new(1, 0));
    assert_eq!(roll_file, 1);
    assert_eq!(roll_info.n_size, 8);
}

#[test]
fn original_cblockfileinfo_add_block_order_and_thresholds() {
    let mut info = BlockFileInfo::default();
    info.add_block(5, 100);
    info.add_block(3, 50);
    info.add_block(8, 150);
    assert_eq!(info.n_blocks, 3);
    assert_eq!(info.n_height_first, 3);
    assert_eq!(info.n_height_last, 8);
    assert_eq!(info.n_time_first, 50);
    assert_eq!(info.n_time_last, 150);
}

#[test]
fn original_find_undo_pos_reserves_framed_header_plus_checksum() {
    let undo = BlockUndoSerial::default();
    let serialized_len = unify_rust_testing::undo::serialize_block_undo(&undo).len();
    let total_len = unify_rust_testing::undo::block_undo_disk_record_len(&undo) as usize;
    assert_eq!(total_len, serialized_len + 40);
    let mut info = BlockFileInfo::default();
    let pos = find_undo_pos(&mut info, 0, total_len as u32);
    assert_eq!(pos.n_pos, 0);
    assert_eq!(info.n_undo_size, total_len as u32);
}

#[test]
fn original_generated_cblockfileinfo_cdiskpos_cdisktxpos_roundtrip() {
    let info = BlockFileInfo {
        n_blocks: 1,
        n_size: 2,
        n_undo_size: 3,
        n_height_first: 4,
        n_height_last: 5,
        n_time_first: 6,
        n_time_last: 7,
    };
    let serialized = info.serialize();
    let expected = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/block_file_info.hex"
    ))
    .unwrap();
    assert_eq!(hex_encode(&serialized), expected.trim());
    assert_eq!(BlockFileInfo::deserialize(&serialized).unwrap(), info);
    let pos = DiskBlockPos::new(1, 2);
    let pos_bytes = serialize_disk_block_pos(&pos).unwrap();
    let expected_pos = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/disk_block_pos.hex"
    ))
    .unwrap();
    assert_eq!(hex_encode(&pos_bytes), expected_pos.trim());
    assert_eq!(deserialize_disk_block_pos(&pos_bytes).unwrap(), pos);
    let tx = DiskTxPos::new(pos, 3);
    let tx_bytes = serialize_disk_tx_pos(&tx).unwrap();
    let expected_tx = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/disk_tx_pos.hex"
    ))
    .unwrap();
    assert_eq!(hex_encode(&tx_bytes), expected_tx.trim());
    assert_eq!(deserialize_disk_tx_pos(&tx_bytes).unwrap(), tx);
    let mut null = DiskBlockPos::default();
    let null_bytes = serialize_disk_block_pos(&null).unwrap();
    assert_eq!(hex_encode(&null_bytes), "7f00");
    let null_read = deserialize_disk_block_pos(&null_bytes).unwrap();
    assert_eq!(null_read, DiskBlockPos::new(127, 0));
    null.set_null();
    assert!(null.is_null());
}

#[test]
fn original_find_block_pos_f_known_uses_existing_file_and_position() {
    let mut allocator = BlockFileAllocator::default();
    let mut other = BlockFileInfo {
        n_size: 100,
        n_undo_size: 50,
        n_blocks: 2,
        ..Default::default()
    };
    other.add_block(1, 10);
    allocator.other_block_files.insert(3, other);
    let pos = DiskBlockPos::new(3, 120);
    let returned = find_block_pos_known(&mut allocator, pos.clone(), 25, 4, 20);
    assert_eq!(returned, pos);
    assert_eq!(allocator.n_last_block_file, 3);
    let info = &allocator.info_last_block_file;
    assert_eq!(info.n_size, 125);
    assert_eq!(info.n_undo_size, 50);
    assert_eq!(info.n_blocks, 4);
    assert!(info.n_height_first <= 4);
    assert!(info.n_time_first <= 20);
}

#[test]
fn original_find_block_pos_find_undo_pos_append_filecommit_and_readback() {
    let dir = tmp_dir("append");
    let mut allocator = BlockFileAllocator::default();
    let first = sample_block();
    let first_size = block_disk_total_size(&first);
    let first_pos = append_block_to_disk(&dir, &mut allocator, &first, 1, 100).unwrap();
    assert_eq!(first_pos, DiskBlockPos::new(0, 8));
    assert_eq!(allocator.info_last_block_file.n_size, first_size);
    let first_record_start = first_pos.n_pos - 8;
    assert_eq!(
        read_framed_block_record_at(&dir.join("blk00000.dat"), first_record_start).unwrap(),
        first
    );
    let first_payload =
        read_block_disk_payload_at_no_pow_check(&dir.join("blk00000.dat"), first_pos.n_pos)
            .unwrap();
    assert_eq!(first_payload, first);
    let second = sample_block();
    let second_total = block_disk_total_size(&second);
    let second_pos = append_block_to_disk(&dir, &mut allocator, &second, 2, 101).unwrap();
    assert_eq!(second_pos.n_file, 0);
    assert_eq!(second_pos.n_pos, first_size + 8);
    assert_eq!(
        allocator.info_last_block_file.n_size,
        first_size + second_total
    );
    assert_eq!(
        read_framed_block_record_at(&dir.join("blk00000.dat"), first_size).unwrap(),
        second
    );
    let undo = BlockUndoSerial::default();
    let undo_checksum_hash = h();
    let serialized_len = unify_rust_testing::undo::serialize_block_undo(&undo).len();
    let undo_pos =
        append_undo_to_disk(&dir, &mut allocator, 0, &undo, &undo_checksum_hash).unwrap();
    assert_eq!(undo_pos, DiskBlockPos::new(0, 8));
    let rev_path = dir.join("rev00000.dat");
    let n_size = read_u32_at_test(&rev_path, undo_pos.n_pos - 4);
    assert_eq!(n_size as usize, serialized_len + 32);
    assert_eq!(
        read_undo_disk_payload_at(&rev_path, undo_pos.n_pos, &undo_checksum_hash).unwrap(),
        undo
    );
    assert_eq!(
        allocator.info_last_block_file.n_undo_size,
        (serialized_len + 40) as u32
    );

    std::fs::remove_dir_all(dir).unwrap();
}

fn h() -> Hash32 {
    Hash32::from_wire_bytes([9; 32])
}

fn read_u32_at_test(path: &std::path::Path, pos: u32) -> u32 {
    let mut file = std::fs::File::open(path).unwrap();
    std::io::Seek::seek(&mut file, std::io::SeekFrom::Start(pos as u64)).unwrap();
    let mut raw = [0; 4];
    std::io::Read::read_exact(&mut file, &mut raw).unwrap();
    u32::from_le_bytes(raw)
}

#[test]
fn original_flush_block_file_create_commit_truncate_finalize_and_null_pos() {
    let dir = tmp_dir("flush");
    let info = BlockFileInfo {
        n_size: 100,
        n_undo_size: 40,
        ..Default::default()
    };

    // Original `OpenDiskFile` creates missing blk/rev files (`wb+` fallback).
    let out = flush_block_file(&dir, 3, &info, false).unwrap();
    assert!(out.block_file_committed);
    assert!(out.undo_file_committed);
    assert_eq!(out.block_truncated_to, None);
    assert_eq!(out.undo_truncated_to, None);
    assert!(blk_file_path(&dir, 3).exists());
    assert!(rev_file_path(&dir, 3).exists());
    assert_eq!(std::fs::metadata(blk_file_path(&dir, 3)).unwrap().len(), 0);

    // Finalize truncates to `infoLastBlockFile.nSize` / `nUndoSize`.
    std::fs::write(blk_file_path(&dir, 3), vec![7u8; 500]).unwrap();
    std::fs::write(rev_file_path(&dir, 3), vec![8u8; 300]).unwrap();
    let out = flush_block_file(&dir, 3, &info, true).unwrap();
    assert_eq!(out.block_truncated_to, Some(100));
    assert_eq!(out.undo_truncated_to, Some(40));
    assert_eq!(
        std::fs::metadata(blk_file_path(&dir, 3)).unwrap().len(),
        100
    );
    assert_eq!(std::fs::metadata(rev_file_path(&dir, 3)).unwrap().len(), 40);
    assert_eq!(
        std::fs::read(blk_file_path(&dir, 3)).unwrap(),
        vec![7u8; 100]
    );

    // Null pos (`nFile=-1`) opens nothing.
    let out = flush_block_file(&dir, -1, &info, true).unwrap();
    assert!(!out.block_file_committed);
    assert!(!out.undo_file_committed);
    assert_eq!(out.block_truncated_to, None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn original_find_block_pos_rollover_flushes_leaving_file_finalized() {
    let dir = tmp_dir("rollover-flush");
    // Pre-create blk00000.dat with junk; rollover flush truncates to recorded nSize.
    std::fs::write(blk_file_path(&dir, 0), vec![7u8; 500]).unwrap();
    std::fs::write(rev_file_path(&dir, 0), vec![8u8; 300]).unwrap();

    let mut alloc = BlockFileAllocator {
        n_last_block_file: 0,
        info_last_block_file: BlockFileInfo {
            n_size: MAX_BLOCKFILE_SIZE - 10,
            n_undo_size: 123,
            ..Default::default()
        },
        other_block_files: Default::default(),
    };
    let (pos, flush) = alloc.find_block_pos_with_flush(&dir, 20, 5, 100).unwrap();
    let flush = flush.expect("rollover flushes previous file");
    assert_eq!(alloc.n_last_block_file, 1);
    assert_eq!(pos, DiskBlockPos::new(1, 0));
    assert_eq!(flush.block_truncated_to, Some(MAX_BLOCKFILE_SIZE - 10));
    assert_eq!(flush.undo_truncated_to, Some(123));
    assert_eq!(
        std::fs::metadata(blk_file_path(&dir, 0)).unwrap().len(),
        (MAX_BLOCKFILE_SIZE - 10) as u64
    );
    assert_eq!(
        std::fs::metadata(rev_file_path(&dir, 0)).unwrap().len(),
        123
    );

    // No rollover -> no flush.
    let (pos2, flush2) = alloc.find_block_pos_with_flush(&dir, 10, 6, 110).unwrap();
    assert_eq!(flush2, None);
    assert_eq!(pos2, DiskBlockPos::new(1, 20));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn original_read_block_from_disk_index_hash_match_and_mismatch() {
    let dir = tmp_dir("readindex");
    // PoS block: skips PoW check in payload reader (original gate).
    let mut coinbase = sample_block().transactions[0].clone();
    coinbase.vout = vec![TxOut::empty()];
    let mut coinstake = Transaction::new();
    coinstake.version = 4;
    coinstake.time = 10;
    coinstake.vin.push(TxIn::new(
        OutPoint::new(Hash32::from_wire_bytes([7; 32]), 0),
        vec![1],
        u32::MAX,
    ));
    coinstake.vout = vec![TxOut::empty(), TxOut::new(1, vec![0x51])];
    let mut block = sample_block();
    block.transactions = vec![coinbase, coinstake];
    block.header.merkle_root = block.build_merkle_root();
    assert!(block.is_proof_of_stake());

    let path = blk_file_path(&dir, 2);
    let pos = write_block_to_disk(&path, 2, 0, &block).unwrap();
    assert_eq!(pos.n_file, 2);

    let read = read_block_from_disk_index(&path, pos.n_pos, &block.hash()).unwrap();
    assert_eq!(read, block);

    // Wrong index hash -> HashMismatch.
    let err = read_block_from_disk_index(&path, pos.n_pos, &Hash32::ZERO).unwrap_err();
    assert!(matches!(err, DiskError::HashMismatch));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn original_scan_framed_blocks_resync_bad_size_and_truncation() {
    let a = sample_block();
    let mut b = sample_block();
    b.header.nonce = 12345;
    b.header.merkle_root = b.build_merkle_root();
    let rec_a = block_disk_record(&a);
    let rec_b = block_disk_record(&b);

    let mut data = Vec::new();
    data.extend_from_slice(b"junkjunk"); // 8 bytes
    let off_a = data.len();
    data.extend_from_slice(&rec_a);
    data.extend_from_slice(&[0xf9]); // stray magic[0] byte between records
    let off_b = data.len();
    data.extend_from_slice(&rec_b);
    // Bad-size framed segment (nSize=79): skipped via resync, no block.
    data.extend_from_slice(&PCH_MESSAGE_START);
    data.extend_from_slice(&79u32.to_le_bytes());
    data.extend_from_slice(&[0u8; 79]);
    // Truncated tail magic: scan ends cleanly.
    data.extend_from_slice(&PCH_MESSAGE_START[..2]);

    let found = scan_framed_blocks(&data, 0);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].0, off_a);
    assert_eq!(found[0].1, a);
    assert_eq!(found[1].0, off_b);
    assert_eq!(found[1].1, b);

    // Start past first record -> only B.
    let found2 = scan_framed_blocks(&data, off_a + rec_a.len());
    assert_eq!(found2.len(), 1);
    assert_eq!(found2[0].1, b);

    assert!(scan_framed_blocks(&[], 0).is_empty());
    assert!(scan_framed_blocks(&data, data.len()).is_empty());
    assert!(scan_framed_blocks(b"no magic here", 0).is_empty());
}
