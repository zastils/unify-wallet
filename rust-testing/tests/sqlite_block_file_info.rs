use unify_rust_testing::disk_io::{BlockFileInfo, DiskBlockPos};
use unify_rust_testing::sqlite_block_file_info::{
    restore_block_file_info, SqliteBlockFileInfoStore,
};

#[test]
fn original_generated_cblockfileinfo_serialization_roundtrip() {
    let raw = hex_decode_test(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/data/block_file_info.hex"
        ))
        .unwrap(),
    );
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
    assert_eq!(serialized, raw);
    assert_eq!(BlockFileInfo::deserialize(&serialized).unwrap(), info);
}

fn hex_decode_test(s: &str) -> Vec<u8> {
    unify_rust_testing::serialize::hex_decode(s.trim()).unwrap()
}

#[test]
fn original_generated_find_block_pos_find_undo_pos_persistent_sequence() {
    let mut store = SqliteBlockFileInfoStore::open_in_memory().unwrap();
    assert_eq!(store.read_last_block_file().unwrap(), None);
    store.write_last_block_file(0).unwrap();
    let pos1 = store.find_block_pos(100, 1, 100).unwrap();
    assert_eq!(pos1, DiskBlockPos::new(0, 0));
    let info = store.read_block_file_info(0).unwrap().unwrap();
    assert_eq!(info.n_blocks, 1);
    assert_eq!(info.n_size, 100);
    assert_eq!(info.n_undo_size, 0);
    assert_eq!(info.n_height_first, 1);
    assert_eq!(info.n_height_last, 0);
    assert_eq!(info.n_time_first, 100);
    assert_eq!(info.n_time_last, 100);
    let pos2 = store.find_block_pos(300, 2, 50).unwrap();
    assert_eq!(pos2, DiskBlockPos::new(0, 100));
    let info = store.read_block_file_info(0).unwrap().unwrap();
    assert_eq!(info.n_blocks, 2);
    assert_eq!(info.n_size, 400);
    assert_eq!(info.n_height_first, 1);
    assert_eq!(info.n_height_last, 2);
    assert_eq!(info.n_time_first, 50);
    assert_eq!(info.n_time_last, 100);
    let undo_pos = store.find_undo_pos(0, 200).unwrap();
    assert_eq!(undo_pos, DiskBlockPos::new(0, 0));
    let info = store.read_block_file_info(0).unwrap().unwrap();
    assert_eq!(info.n_size, 400);
    assert_eq!(info.n_undo_size, 200);
    assert_eq!(store.read_last_block_file().unwrap(), Some(0));
}

#[test]
fn persistent_find_block_pos_rollover_and_f_known() {
    let mut store = SqliteBlockFileInfoStore::open_in_memory().unwrap();
    store.write_last_block_file(0).unwrap();
    store
        .write_block_file_info(
            0,
            &BlockFileInfo {
                n_size: unify_rust_testing::disk_io::MAX_BLOCKFILE_SIZE - 7,
                ..Default::default()
            },
        )
        .unwrap();
    let pos = store.find_block_pos(8, 1, 100).unwrap();
    assert_eq!(pos, DiskBlockPos::new(1, 0));
    assert_eq!(store.read_last_block_file().unwrap(), Some(1));
    let rollover_info = store.read_block_file_info(1).unwrap().unwrap();
    assert_eq!(rollover_info.n_size, 8);
    assert_eq!(rollover_info.n_blocks, 1);

    let mut store = SqliteBlockFileInfoStore::open_in_memory().unwrap();
    store.write_last_block_file(3).unwrap();
    store
        .write_block_file_info(
            3,
            &BlockFileInfo {
                n_size: 100,
                n_undo_size: 50,
                n_blocks: 2,
                ..Default::default()
            },
        )
        .unwrap();
    let known = DiskBlockPos::new(3, 120);
    let returned = store
        .find_block_pos_known(known.clone(), 25, 4, 20)
        .unwrap();
    assert_eq!(returned, known);
    let info = store.read_block_file_info(3).unwrap().unwrap();
    assert_eq!(info.n_size, 125);
    assert_eq!(info.n_undo_size, 50);
    assert_eq!(info.n_blocks, 3);
    assert!(info.n_height_first <= 4);
    assert!(info.n_time_first <= 20);
}

#[test]
fn persistent_find_undo_pos_other_file() {
    let mut store = SqliteBlockFileInfoStore::open_in_memory().unwrap();
    store.write_last_block_file(3).unwrap();
    store
        .write_block_file_info(3, &BlockFileInfo::default())
        .unwrap();
    store
        .write_block_file_info(
            1,
            &BlockFileInfo {
                n_undo_size: 123,
                n_size: 456,
                n_blocks: 7,
                ..Default::default()
            },
        )
        .unwrap();
    let pos = store.find_undo_pos(1, 50).unwrap();
    assert_eq!(pos, DiskBlockPos::new(1, 123));
    let info = store.read_block_file_info(1).unwrap().unwrap();
    assert_eq!(info.n_undo_size, 173);
    assert_eq!(info.n_size, 456);
    assert_eq!(info.n_blocks, 7);
}

#[test]
fn original_load_block_index_db_restore_block_file_info_read_last_and_info() {
    let mut store = SqliteBlockFileInfoStore::open_in_memory().unwrap();
    let mut n_last_block_file = 0;
    let mut info = BlockFileInfo::default();
    restore_block_file_info(&store, &mut n_last_block_file, &mut info).unwrap();
    assert_eq!(n_last_block_file, 0);
    assert_eq!(info, BlockFileInfo::default());
    store.write_last_block_file(3).unwrap();
    let saved = BlockFileInfo {
        n_blocks: 4,
        n_size: 400,
        n_undo_size: 200,
        n_height_first: 1,
        n_height_last: 4,
        n_time_first: 50,
        n_time_last: 100,
    };
    store.write_block_file_info(3, &saved).unwrap();
    n_last_block_file = 1;
    info = BlockFileInfo {
        n_blocks: 99,
        ..Default::default()
    };
    restore_block_file_info(&store, &mut n_last_block_file, &mut info).unwrap();
    assert_eq!(n_last_block_file, 3);
    assert_eq!(info, saved);
    let mut store = SqliteBlockFileInfoStore::open_in_memory().unwrap();
    let mut n_last = 7;
    let mut info = BlockFileInfo {
        n_blocks: 8,
        ..Default::default()
    };
    restore_block_file_info(&store, &mut n_last, &mut info).unwrap();
    assert_eq!(n_last, 7);
    assert_eq!(info.n_blocks, 8);
    store.write_last_block_file(9).unwrap();
    restore_block_file_info(&store, &mut n_last, &mut info).unwrap();
    assert_eq!(n_last, 9);
    assert_eq!(info.n_blocks, 8);
}
