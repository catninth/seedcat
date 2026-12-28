use std::collections::BTreeMap;
use std::fs;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use model::{FilePriority, TorrentState, Verification};

use super::support::{Client, Content, PIECE_BYTES, SECRET, Tracker, wait_for};
use crate::{EngineError, ImportOutcome, bridge};

#[test]
fn complete_torrent_is_imported_paused_without_a_full_check() {
    let tracker = Tracker::new();
    let content = Content::folder("minta", &[("a.bin", 900_000), ("b.bin", 300_000)]).private().tracked_by(&tracker);
    let client = Client::new();
    content.write_to(&client.downloads());
    let damaged_piece = 1;
    let mut bytes = content.files[0].1.clone();
    bytes[damaged_piece * PIECE_BYTES] ^= 1;
    fs::write(content.path(&client.downloads(), 0), bytes).unwrap();

    let record = content.record(&client.downloads(), Verification::SamplePieces);
    assert_eq!(client.engine.import(&record, false).unwrap(), ImportOutcome::Verified);
    let imported = client.wait_for_state(&content.id(), TorrentState::Paused);
    assert_eq!(imported.completed_bytes, content.size());
    assert_eq!((imported.uploaded_bytes, imported.downloaded_bytes, imported.seeding_seconds), (record.uploaded_bytes, record.downloaded_bytes, record.seeding_seconds));
    assert_eq!((imported.added_at, imported.completed_at, imported.upload_limit), (record.added_at, record.completed_at, record.upload_limit));
    assert_eq!((imported.priority, &imported.labels), (record.priority, &record.labels));
    assert!(tracker.announces().is_empty());

    let client = client.restart();
    client.wait_for_state(&content.id(), TorrentState::Paused);
    assert!(tracker.announces().is_empty());
    client.engine.start_torrents(vec![content.id()], false).unwrap();
    client.wait_for_state(&content.id(), TorrentState::Seeding);
    assert_eq!(tracker.wait_for_announce(|_| true).left, 0);
}

#[test]
fn damaged_data_is_found_and_stays_paused() {
    let tracker = Tracker::new();
    let content = Content::single("minta.bin", 40 * PIECE_BYTES).tracked_by(&tracker);
    let client = Client::new();
    content.write_to(&client.downloads());
    let mut bytes = content.files[0].1.clone();
    bytes[0] ^= 1;
    fs::write(content.path(&client.downloads(), 0), bytes).unwrap();

    let record = content.record(&client.downloads(), Verification::SamplePieces);
    assert_eq!(client.engine.import(&record, false).unwrap(), ImportOutcome::CheckingAllData);
    let imported = client.wait_for_state(&content.id(), TorrentState::Paused);
    assert_eq!(imported.completed_bytes, content.size() - PIECE_BYTES as u64);
    assert_eq!(imported.uploaded_bytes, record.uploaded_bytes);
    assert!(tracker.announces().is_empty());
}

#[test]
fn truncated_and_partial_data_is_checked_in_full() {
    let content = Content::single("minta.bin", 40 * PIECE_BYTES);
    let client = Client::new();
    fs::write(content.path(&client.downloads(), 0), &content.files[0].1[..10 * PIECE_BYTES]).unwrap();
    for verification in [Verification::SamplePieces, Verification::FullCheck] {
        let record = content.record(&client.downloads(), verification);
        assert_eq!(client.engine.import(&record, true).unwrap(), ImportOutcome::CheckingAllData);
        assert_eq!(client.wait_for_state(&content.id(), TorrentState::Paused).completed_bytes, 10 * PIECE_BYTES as u64);
    }
    let record = content.record(&client.downloads(), Verification::FullCheck);
    assert!(matches!(client.engine.import(&record, false), Err(EngineError::AlreadyAdded)));
}

#[test]
fn exported_torrent_can_be_imported_elsewhere() {
    let tracker = Tracker::new();
    let content = Content::folder("minta", &[("a.bin", 90_000), ("b.bin", 30_000)]).private().tracked_by(&tracker);
    let client = Client::new();
    content.write_to(&client.downloads());
    let original = content.record(&client.downloads(), Verification::SamplePieces);
    client.engine.import(&original, false).unwrap();
    client.wait_for_state(&content.id(), TorrentState::Paused);

    let exported = client.engine.export(None).unwrap().remove(0);
    assert!(exported.trackers == original.trackers && exported.trackers[0][0].contains(SECRET));
    assert!(exported.torrent_file.windows(content.info().len()).any(|window| window == content.info()));
    assert_eq!((exported.uploaded_bytes, exported.seeding_seconds, exported.added_at, exported.completed_at), (original.uploaded_bytes, original.seeding_seconds, original.added_at, original.completed_at));

    let other = Client::new();
    assert_eq!(other.engine.import(&exported, false).unwrap(), ImportOutcome::Verified);
    let imported = other.wait_for_state(&content.id(), TorrentState::Paused);
    assert_eq!((imported.completed_bytes, imported.uploaded_bytes, imported.labels), (content.size(), original.uploaded_bytes, original.labels));
}

#[test]
fn renamed_and_skipped_files_keep_their_place() {
    let tracker = Tracker::new();
    let content = Content::folder("minta", &[("a.bin", 2 * PIECE_BYTES), ("b.bin", 2 * PIECE_BYTES), ("c.bin", 2 * PIECE_BYTES)]).tracked_by(&tracker);
    let client = Client::new();
    let relative = PathBuf::from("minta").join("atnevezve.bin");
    let absolute = client.data_dir().join("mashol.bin");
    fs::create_dir_all(client.downloads().join("minta")).unwrap();
    fs::write(client.downloads().join(&relative), &content.files[0].1).unwrap();
    fs::write(&absolute, &content.files[1].1).unwrap();

    let mut record = content.record(&client.downloads(), Verification::SamplePieces);
    record.renamed_files = BTreeMap::from([(0, relative), (1, absolute)]);
    record.file_priorities = vec![FilePriority::Normal, FilePriority::Normal, FilePriority::Skip];
    record.trackers.clear();
    assert_eq!(client.engine.import(&record, false).unwrap(), ImportOutcome::Verified);
    client.wait_for_state(&content.id(), TorrentState::Paused);

    let client = client.restart();
    client.engine.start_torrents(vec![content.id()], false).unwrap();
    client.wait_for_state(&content.id(), TorrentState::Seeding);
    let exported = client.engine.export(None).unwrap().remove(0);
    assert!(exported.renamed_files == record.renamed_files && exported.file_priorities == record.file_priorities);
    assert!(exported.trackers.is_empty() && tracker.announces().is_empty());
    assert!(!content.path(&client.downloads(), 2).exists());
}

#[test]
fn pieces_shared_with_skipped_files_are_downloaded_after_an_import() {
    const LARGE_PIECE: usize = 40 * PIECE_BYTES;
    let tracker = Tracker::new();
    let files = [("a.bin", 5_000), ("b.bin", 2 * LARGE_PIECE), ("c.bin", 3 * LARGE_PIECE), ("d.bin", LARGE_PIECE)];
    let content = Content::folder("minta", &files).with_pieces_of(LARGE_PIECE).tracked_by(&tracker);
    let (seeder, client) = (Client::new(), Client::new());
    seeder.seed(&content);
    tracker.wait_for_announce(|_| true);

    content.write_to(&client.downloads());
    let mut record = content.record(&client.downloads(), Verification::SamplePieces);
    record.file_priorities = vec![FilePriority::Normal, FilePriority::Skip, FilePriority::Normal, FilePriority::Skip];
    for skipped in [1, 3] {
        fs::remove_file(content.path(&client.downloads(), skipped)).unwrap();
    }
    client.engine.import(&record, false).unwrap();
    let imported = client.wait_for_state(&content.id(), TorrentState::Paused);
    assert_eq!(imported.wanted_bytes - imported.completed_bytes, 3 * LARGE_PIECE as u64);
    client.engine.start_torrents(vec![content.id()], false).unwrap();
    client.wait_for_state(&content.id(), TorrentState::Seeding);
    let client = client.restart();
    client.wait_for_state(&content.id(), TorrentState::Seeding);
    assert!(!content.path(&client.downloads(), 1).exists());
}

const SHARED_PIECE: usize = 40 * PIECE_BYTES;
const PART_FILE: &str = "~uTorrentPartFile_1A2B3C4.dat";

fn content_with_skipped_files() -> Content {
    let files = [("a.bin", 5_000), ("b.bin", 2 * SHARED_PIECE), ("c.bin", 3 * SHARED_PIECE), ("d.bin", SHARED_PIECE)];
    Content::folder("minta", &files).with_pieces_of(SHARED_PIECE)
}

fn import_without_skipped_files(client: &Client, content: &Content) {
    content.write_to(&client.downloads());
    for skipped in [1, 3] {
        fs::remove_file(content.path(&client.downloads(), skipped)).unwrap();
    }
    let mut record = content.record(&client.downloads(), Verification::FullCheck);
    record.file_priorities = vec![FilePriority::Normal, FilePriority::Skip, FilePriority::Normal, FilePriority::Skip];
    record.upload_limit = None;
    client.engine.import(&record, false).unwrap();
}

fn every_wanted_piece_is_stored(client: &Client, content: &Content) -> bool {
    let record = client.engine.export(Some(vec![content.id()])).unwrap().remove(0);
    let owned = bridge::read_pieces(&record.resume_data.unwrap()).unwrap().owned;
    let details = client.engine.details(content.id()).unwrap();
    let mut start = 0;
    details.files.iter().all(|file| {
        let first = start / details.piece_bytes;
        start += file.size_bytes;
        file.priority == FilePriority::Skip || owned[first as usize..start.div_ceil(details.piece_bytes) as usize].iter().all(|owned| *owned)
    })
}

fn wait_until_complete(client: &Client, content: &Content) {
    wait_for("minden kért darab megvan", || {
        let torrent = client.summary(&content.id());
        let is_complete = torrent.state == TorrentState::Paused && torrent.wanted_bytes > 0 && torrent.completed_bytes == torrent.wanted_bytes;
        (is_complete && every_wanted_piece_is_stored(client, content)).then_some(())
    });
}

#[test]
fn shared_pieces_are_taken_from_the_utorrent_part_file() {
    let tracker = Tracker::new();
    let content = content_with_skipped_files().tracked_by(&tracker);
    let client = Client::new();
    let part_path = client.downloads().join("minta").join(PART_FILE);
    let part = content.utorrent_part_file(&[1, 3]);
    fs::create_dir_all(part_path.parent().unwrap()).unwrap();
    fs::write(&part_path, &part).unwrap();
    import_without_skipped_files(&client, &content);
    wait_until_complete(&client, &content);
    assert!(tracker.announces().is_empty());
    assert_eq!(fs::read(&part_path).unwrap(), part);
    fs::remove_file(&part_path).unwrap();

    let client = client.restart();
    wait_until_complete(&client, &content);
    client.engine.recheck_torrents(vec![content.id()]).unwrap();
    wait_until_complete(&client, &content);
    for skipped in [1, 3] {
        assert!(!content.path(&client.downloads(), skipped).exists());
    }

    client.engine.start_torrents(vec![content.id()], false).unwrap();
    client.wait_for_state(&content.id(), TorrentState::Seeding);
    tracker.wait_for_announce(|_| true);
    let other = Client::new();
    let preview = other.preview(&content);
    let mut request = other.request(&preview, true);
    request.file_priorities = vec![FilePriority::Normal, FilePriority::Skip, FilePriority::Normal, FilePriority::Skip];
    other.engine.add(request).unwrap();
    other.wait_for_state(&content.id(), TorrentState::Seeding);
    content.wait_for_file(&other.downloads(), 2);
}

#[test]
fn already_imported_torrents_are_completed_at_the_next_start() {
    let content = content_with_skipped_files();
    let client = Client::new();
    import_without_skipped_files(&client, &content);
    let imported = client.wait_for_state(&content.id(), TorrentState::Paused);
    assert_eq!(imported.wanted_bytes - imported.completed_bytes, 3 * SHARED_PIECE as u64);
    let folder = client.close();
    fs::write(folder.path().join("letoltes").join("minta").join(PART_FILE), content.utorrent_part_file(&[1, 3])).unwrap();
    let client = Client::reopen(folder);
    wait_until_complete(&client, &content);
}

#[test]
fn unusable_part_files_leave_the_torrent_unchanged() {
    let content = content_with_skipped_files();
    let valid = content.utorrent_part_file(&[1, 3]);
    let header = (content.size() as usize).div_ceil(64 * 1024) * 4;
    let mut damaged = valid.clone();
    damaged[header..].iter_mut().for_each(|byte| *byte ^= 1);
    let mut wild = valid.clone();
    wild[..header].fill(0xff);
    for unusable in [damaged, wild, valid[..header + 1000].to_vec(), valid[..header / 2].to_vec(), Vec::new()] {
        let client = Client::new();
        fs::create_dir_all(client.downloads().join("minta")).unwrap();
        fs::write(client.downloads().join("minta").join(PART_FILE), unusable).unwrap();
        import_without_skipped_files(&client, &content);
        client.wait_for_state(&content.id(), TorrentState::Paused);
        std::thread::sleep(std::time::Duration::from_millis(500));
        let imported = client.summary(&content.id());
        assert_eq!((imported.state, imported.wanted_bytes - imported.completed_bytes), (TorrentState::Paused, 3 * SHARED_PIECE as u64));
    }
}

#[test]
fn intact_pieces_of_a_truncated_part_file_are_still_used() {
    let content = content_with_skipped_files();
    let client = Client::new();
    let part = content.utorrent_part_file(&[1, 3]);
    fs::create_dir_all(client.downloads().join("minta")).unwrap();
    fs::write(client.downloads().join("minta").join(PART_FILE), &part[..part.len() - 10 * 64 * 1024]).unwrap();
    import_without_skipped_files(&client, &content);
    wait_for("az ép darabok átvétele", || {
        let torrent = client.summary(&content.id());
        (torrent.state == TorrentState::Paused && torrent.wanted_bytes - torrent.completed_bytes == SHARED_PIECE as u64).then_some(())
    });
}

fn protect_from_writing(path: &Path) {
    let mut permissions = fs::metadata(path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(path, permissions).unwrap();
}

#[test]
fn shared_pieces_are_written_next_to_write_protected_files() {
    let content = content_with_skipped_files();
    let client = Client::new();
    import_without_skipped_files(&client, &content);
    client.wait_for_state(&content.id(), TorrentState::Paused);
    let folder = client.close();
    let downloads = folder.path().join("letoltes");
    for wanted in [0, 2] {
        protect_from_writing(&content.path(&downloads, wanted));
    }
    fs::write(downloads.join("minta").join(PART_FILE), content.utorrent_part_file(&[1, 3])).unwrap();
    let client = Client::reopen(folder);
    wait_until_complete(&client, &content);
}

#[test]
fn damaged_pieces_of_write_protected_files_are_downloaded() {
    let tracker = Tracker::new();
    let content = Content::folder("minta", &[("a.bin", 20 * PIECE_BYTES), ("b.bin", 20 * PIECE_BYTES)]).tracked_by(&tracker);
    let source = Client::new();
    source.seed(&content);
    let client = Client::new();
    content.write_to(&client.downloads());
    let damaged = content.path(&client.downloads(), 0);
    let mut bytes = fs::read(&damaged).unwrap();
    bytes[0] ^= 1;
    fs::write(&damaged, bytes).unwrap();
    for index in [0, 1] {
        protect_from_writing(&content.path(&client.downloads(), index));
    }
    client.engine.import(&content.record(&client.downloads(), Verification::FullCheck), false).unwrap();
    client.wait_for_state(&content.id(), TorrentState::Paused);
    assert!(fs::metadata(&damaged).unwrap().permissions().readonly());
    client.engine.start_torrents(vec![content.id()], true).unwrap();
    client.wait_for_state(&content.id(), TorrentState::Seeding);
    content.wait_for_file(&client.downloads(), 0);
    assert!(fs::metadata(content.path(&client.downloads(), 1)).unwrap().permissions().readonly());
}

#[test]
fn write_protected_files_can_be_moved() {
    let content = Content::folder("minta", &[("a.bin", 20 * PIECE_BYTES)]);
    let client = Client::new();
    content.write_to(&client.downloads());
    protect_from_writing(&content.path(&client.downloads(), 0));
    client.engine.import(&content.record(&client.downloads(), Verification::FullCheck), false).unwrap();
    client.wait_for_state(&content.id(), TorrentState::Paused);
    let elsewhere = tempfile::tempdir().unwrap();
    client.engine.move_torrent_data(vec![content.id()], elsewhere.path()).unwrap();
    content.wait_for_file(elsewhere.path(), 0);
    wait_for("a forrás eltűnése", || (!content.path(&client.downloads(), 0).exists()).then_some(()));
}

const LARGE_PIECE: usize = 16 * 1024 * 1024;

fn content_with_shared_pieces_at_both_ends(piece_bytes: usize) -> Content {
    let files = [("a.bin", piece_bytes / 4), ("b.bin", piece_bytes), ("c.bin", 2 * piece_bytes), ("d.bin", 3 * piece_bytes / 4)];
    Content::folder("minta", &files).with_pieces_of(piece_bytes)
}

fn mark_shared_pieces_unfinished(client: Client, content: &Content, piece_bytes: usize, blocks: [std::ops::Range<usize>; 3]) -> Client {
    let folder = client.close();
    let path = folder.path().join("adat").join("resume").join(format!("{}.resume", content.id()));
    let mut resume = fs::read(&path).unwrap();
    let owned = resume.windows(10).position(|bytes| bytes == b"6:pieces1:").unwrap() + 10;
    resume[owned] = 0b0010_0000;
    let mut unfinished = b"10:unfinishedl".to_vec();
    for (piece, finished) in [0, 1, 3].into_iter().zip(blocks) {
        let mut mask = vec![0_u8; piece_bytes / PIECE_BYTES / 8];
        finished.for_each(|block| mask[block / 8] |= 0x80 >> (block % 8));
        unfinished.extend(format!("d7:bitmask{}:", mask.len()).into_bytes());
        unfinished.extend(mask);
        unfinished.extend(format!("5:piecei{piece}ee").into_bytes());
    }
    unfinished.push(b'e');
    resume.splice(1..1, unfinished);
    fs::write(&path, resume).unwrap();
    let parts = folder.path().join("letoltes").join(format!(".{}.parts", content.id()));
    let mut kept = fs::read(&parts).unwrap();
    kept[PIECE_BYTES..].fill(0);
    fs::write(&parts, kept).unwrap();
    Client::reopen(folder)
}

fn client_with_recovered_pieces(content: &Content) -> Client {
    let client = Client::new();
    fs::create_dir_all(client.downloads().join("minta")).unwrap();
    fs::write(client.downloads().join("minta").join(PART_FILE), content.utorrent_part_file(&[1, 3])).unwrap();
    import_without_skipped_files(&client, content);
    wait_until_complete(&client, content);
    client
}

#[test]
fn large_shared_pieces_replace_the_damaged_blocks_of_an_earlier_attempt() {
    let content = content_with_shared_pieces_at_both_ends(LARGE_PIECE);
    let client = client_with_recovered_pieces(&content);
    let client = mark_shared_pieces_unfinished(client, &content, LARGE_PIECE, [400..405, 0..100, 0..0]);
    wait_until_complete(&client, &content);
    wait_until_complete(&client.restart(), &content);
}

#[test]
fn shared_pieces_are_added_again_after_a_failed_check() {
    let content = content_with_shared_pieces_at_both_ends(SHARED_PIECE);
    for blocks in [[30..40, 0..5, 20..40], [0..40, 0..40, 0..40]] {
        let client = client_with_recovered_pieces(&content);
        let client = mark_shared_pieces_unfinished(client, &content, SHARED_PIECE, blocks);
        wait_until_complete(&client, &content);
    }
}

#[test]
fn a_locked_part_file_is_read_again_in_the_same_run() {
    let content = content_with_skipped_files();
    let client = Client::new();
    let part_path = client.downloads().join("minta").join(PART_FILE);
    fs::create_dir_all(part_path.parent().unwrap()).unwrap();
    fs::write(&part_path, content.utorrent_part_file(&[1, 3])).unwrap();
    let lock = fs::OpenOptions::new().read(true).share_mode(0).open(&part_path).unwrap();
    import_without_skipped_files(&client, &content);
    client.wait_for_state(&content.id(), TorrentState::Paused);
    std::thread::sleep(std::time::Duration::from_secs(1));
    let imported = client.summary(&content.id());
    assert_eq!(imported.wanted_bytes - imported.completed_bytes, 3 * SHARED_PIECE as u64);
    drop(lock);
    wait_until_complete(&client, &content);
}
