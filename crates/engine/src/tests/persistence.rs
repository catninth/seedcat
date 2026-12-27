use std::fs;

use model::{QueueMove, TorrentLimits, TorrentPriority, TorrentState};

use super::support::{Client, Content, PIECE_BYTES, Tracker, wait_for};

#[test]
fn restart_keeps_state_order_and_statistics() {
    let tracker = Tracker::new();
    let content = Content::single("seed.bin", 400_000).private().tracked_by(&tracker);
    let (seeder, leecher) = (Client::new(), Client::new());
    let seed = seeder.seed(&content);
    tracker.wait_for_announce(|announce| announce.info_hash == seed);
    leecher.add(&content, true);
    leecher.wait_for_state(&seed, TorrentState::Seeding);
    wait_for("feltöltés", || (seeder.summary(&seed).uploaded_bytes == content.size()).then_some(()));

    let queued: Vec<_> = ["a.bin", "b.bin", "c.bin"].map(|name| seeder.add(&Content::single(name, 40_000), true)).into();
    seeder.engine.move_in_queue(vec![queued[2].clone()], QueueMove::Top).unwrap();
    seeder.engine.pause_torrents(vec![queued[0].clone(), queued[2].clone()]).unwrap();
    seeder.engine.set_torrent_priority(vec![queued[0].clone()], TorrentPriority::High).unwrap();
    seeder.engine.set_torrent_labels(vec![queued[0].clone()], vec!["Linux".to_owned()]).unwrap();
    seeder.engine.set_torrent_limits(vec![queued[0].clone()], TorrentLimits { download_limit: Some(1000), upload_limit: Some(2000) }).unwrap();
    seeder.engine.start_torrents(vec![queued[1].clone()], true).unwrap();
    let before = seeder.summary(&seed);

    let seeder = seeder.restart().restart();
    let after = seeder.wait_for_state(&seed, TorrentState::Seeding);
    assert_eq!((after.uploaded_bytes, after.added_at, after.completed_at), (before.uploaded_bytes, before.added_at, before.completed_at));
    assert!(after.seeding_seconds >= before.seeding_seconds);
    let positions = || queued.iter().map(|id| seeder.summary(id).queue_position).collect::<Vec<_>>();
    assert_eq!(positions(), [None, Some(0), None]);
    let paused = seeder.wait_for_state(&queued[0], TorrentState::Paused);
    assert_eq!((paused.priority, paused.labels, paused.download_limit, paused.upload_limit), (TorrentPriority::High, vec!["Linux".to_owned()], Some(1000), Some(2000)));
    assert!(seeder.wait_for_state(&queued[1], TorrentState::Downloading).forced);
    seeder.engine.start_torrents(vec![queued[0].clone(), queued[2].clone()], false).unwrap();
    assert_eq!(positions(), [Some(1), Some(2), Some(0)]);
}

#[test]
fn missing_data_is_reported_instead_of_downloaded_again() {
    let content = Content::single("seed.bin", 100_000);
    let client = Client::new();
    let id = client.seed(&content);
    let (path, away) = (content.path(&client.downloads(), 0), client.folder.path().join("elvitt.bin"));
    let folder = client.close();
    fs::rename(&path, &away).unwrap();

    let client = Client::reopen(folder);
    let missing = client.wait_for_state(&id, TorrentState::Error);
    assert_eq!(missing.error.as_deref(), Some(crate::summary::FILES_MISSING));
    assert!(!path.exists());
    let folder = client.close();
    fs::rename(&away, &path).unwrap();
    Client::reopen(folder).wait_for_state(&id, TorrentState::Seeding);
}

#[test]
fn damaged_resume_file_does_not_lose_the_torrent() {
    let content = Content::single("seed.bin", 100_000);
    let client = Client::new();
    let record = content.record(&client.downloads(), model::Verification::SamplePieces);
    content.write_to(&client.downloads());
    client.engine.import(&record, false).unwrap();
    client.engine.start_torrents(vec![content.id()], false).unwrap();
    client.wait_for_state(&content.id(), TorrentState::Seeding);
    let resume_file = client.data_dir().join("resume").join(format!("{}.resume", content.id()));
    let folder = client.close();
    fs::write(resume_file, b"serult").unwrap();

    let client = Client::reopen(folder);
    let restored = client.wait_for_state(&content.id(), TorrentState::Seeding);
    assert_eq!((restored.uploaded_bytes, restored.added_at, restored.labels), (record.uploaded_bytes, record.added_at, record.labels));
    assert!(client.engine.unreadable_torrents().unwrap().is_empty());
}

#[test]
fn settings_survive_a_restart() {
    let client = Client::new();
    let mut settings = client.engine.settings().unwrap();
    settings.active_downloads = Some(3);
    settings.upload_limit = Some(123_000);
    client.engine.apply_settings(settings.clone()).unwrap();
    assert_eq!(client.restart().engine.settings().unwrap(), settings);
}

#[test]
fn deleting_the_files_of_a_running_torrent_never_restarts_the_download() {
    let tracker = Tracker::new();
    let content = Content::folder("minta", &[("a.bin", 300_000), ("b.bin", 200_000)]).tracked_by(&tracker);
    let (seeder, client) = (Client::new(), Client::new());
    let id = seeder.seed(&content);
    tracker.wait_for_announce(|_| true);
    client.add(&content, true);
    client.wait_for_state(&id, TorrentState::Seeding);
    for index in 0..content.files.len() {
        content.wait_for_file(&client.downloads(), index);
    }
    let folder = client.downloads().join("minta");
    wait_for("a mappa törlése", || fs::remove_dir_all(&folder).ok());
    let missing = client.wait_for_state(&id, TorrentState::Error);
    assert!(missing.missing_files);

    client.engine.start_torrents(vec![id.clone()], false).unwrap();
    client.engine.recheck_torrents(vec![id.clone()]).unwrap();
    std::thread::sleep(std::time::Duration::from_secs(2));
    assert!(client.summary(&id).missing_files);
    assert!(!folder.exists());

    client.engine.download_missing_files(vec![id.clone()]).unwrap();
    let restored = client.wait_for_state(&id, TorrentState::Seeding);
    assert!(!restored.missing_files);
    for index in 0..content.files.len() {
        content.wait_for_file(&client.downloads(), index);
    }
}

#[test]
fn a_paused_torrent_reports_one_deleted_file_and_ignores_skipped_ones() {
    let content = Content::folder("minta", &[("a.bin", 6 * PIECE_BYTES), ("b.bin", 6 * PIECE_BYTES)]);
    let client = Client::new();
    let id = client.seed(&content);
    client.engine.pause_torrents(vec![id.clone()]).unwrap();
    client.engine.set_file_priorities(id.clone(), vec![1], model::FilePriority::Skip).unwrap();
    fs::remove_file(content.path(&client.downloads(), 1)).unwrap();
    std::thread::sleep(std::time::Duration::from_secs(3));
    assert_eq!(client.summary(&id).state, TorrentState::Paused);

    let (path, away) = (content.path(&client.downloads(), 0), client.folder.path().join("elvitt.bin"));
    fs::rename(&path, &away).unwrap();
    assert!(client.wait_for_state(&id, TorrentState::Error).missing_files);
    let client = client.restart();
    assert!(client.wait_for_state(&id, TorrentState::Error).missing_files);
    fs::rename(&away, &path).unwrap();
    client.engine.start_torrents(vec![id.clone()], false).unwrap();
    client.wait_for_state(&id, TorrentState::Seeding);
}

fn slow_download(tracker: &Tracker, content: &Content) -> (Client, Client, model::TorrentId) {
    let (seeder, client) = (Client::with_settings(|settings| settings.upload_limit = Some(300_000)), Client::new());
    let id = seeder.seed(content);
    tracker.wait_for_announce(|_| true);
    client.add(content, true);
    (seeder, client, id)
}

#[test]
fn a_file_deleted_during_the_download_is_reported_and_not_started_over() {
    let tracker = Tracker::new();
    let content = Content::single("minta.bin", 3_000_000).tracked_by(&tracker);
    let (_seeder, client, id) = slow_download(&tracker, &content);
    wait_for("részleges letöltés", || (client.summary(&id).completed_bytes > 800_000).then_some(()));
    assert_eq!(client.summary(&id).state, TorrentState::Downloading);
    let path = content.path(&client.downloads(), 0);
    fs::remove_file(&path).unwrap();
    assert!(client.wait_for_state(&id, TorrentState::Error).missing_files);

    fs::write(&path, b"ujra letrejott").unwrap();
    let client = client.restart();
    assert!(client.wait_for_state(&id, TorrentState::Error).missing_files);
    client.engine.start_torrents(vec![id.clone()], true).unwrap();
    std::thread::sleep(std::time::Duration::from_secs(2));
    let stopped = client.summary(&id);
    assert!(stopped.missing_files && stopped.download_rate == 0 && stopped.state == TorrentState::Error);
    client.engine.download_missing_files(vec![id.clone()]).unwrap();
    client.wait_for_state(&id, TorrentState::Seeding);
    content.wait_for_file(&client.downloads(), 0);
}

#[test]
fn a_healthy_download_of_many_files_raises_no_alarm() {
    let tracker = Tracker::new();
    let names: Vec<_> = (0..60).map(|index| format!("al/{index}.bin")).collect();
    let files: Vec<_> = names.iter().map(|name| (name.as_str(), 40_000)).collect();
    let content = Content::folder("minta", &files).tracked_by(&tracker);
    let (_seeder, client, id) = slow_download(&tracker, &content);
    client.wait_for_state(&id, TorrentState::Seeding);
    let updates = client.updates.lock().unwrap();
    assert!(updates.iter().flat_map(|update| &update.changed).all(|torrent| !torrent.missing_files));
}

#[test]
fn choices_made_while_files_are_missing_survive_a_restart() {
    let content = Content::folder("minta", &[("a.bin", 5 * PIECE_BYTES), ("b.bin", 5 * PIECE_BYTES)]);
    let client = Client::new();
    let id = client.seed(&content);
    let path = content.path(&client.downloads(), 1);
    wait_for("a fájl törlése", || fs::remove_file(&path).ok());
    assert!(client.wait_for_state(&id, TorrentState::Error).missing_files);
    client.engine.set_file_priorities(id.clone(), vec![0], model::FilePriority::High).unwrap();
    let client = client.restart();
    assert!(client.wait_for_state(&id, TorrentState::Error).missing_files);
    client.engine.set_file_priorities(id.clone(), vec![1], model::FilePriority::Skip).unwrap();
    let client = client.restart();
    let priorities: Vec<_> = client.engine.details(id.clone()).unwrap().files.iter().map(|file| file.priority).collect();
    assert_eq!(priorities, [model::FilePriority::High, model::FilePriority::Skip]);
    client.engine.start_torrents(vec![id.clone()], false).unwrap();
    client.wait_for_state(&id, TorrentState::Seeding);
    assert!(!path.exists());
}

#[test]
fn a_skipped_file_enabled_after_seeding_is_downloaded_from_the_known_seed() {
    let tracker = Tracker::new();
    let content = Content::folder("minta", &[("a.bin", 100_000), ("b.bin", 100_000)]).tracked_by(&tracker);
    let (_seeder, client, id) = slow_download(&tracker, &content);
    client.engine.set_file_priorities(id.clone(), vec![1], model::FilePriority::Skip).unwrap();
    client.wait_for_state(&id, TorrentState::Seeding);
    client.engine.set_file_priorities(id.clone(), vec![1], model::FilePriority::Normal).unwrap();
    content.wait_for_file(&client.downloads(), 1);
    client.wait_for_state(&id, TorrentState::Seeding);
}

#[test]
fn rechecking_right_after_a_deletion_does_not_start_the_download_over() {
    let tracker = Tracker::new();
    let content = Content::single("minta.bin", 3_000_000).tracked_by(&tracker);
    let (_seeder, client, id) = slow_download(&tracker, &content);
    wait_for("részleges letöltés", || (client.summary(&id).completed_bytes > 800_000).then_some(()));
    fs::remove_file(content.path(&client.downloads(), 0)).unwrap();
    client.engine.recheck_torrents(vec![id.clone()]).unwrap();
    assert!(client.wait_for_state(&id, TorrentState::Error).missing_files);
}

#[test]
fn changed_files_are_told_apart_from_missing_ones_and_can_be_downloaded_again() {
    let tracker = Tracker::new();
    let content = Content::single("minta.bin", 10 * PIECE_BYTES).tracked_by(&tracker);
    let (_seeder, client, id) = slow_download(&tracker, &content);
    client.wait_for_state(&id, TorrentState::Seeding);
    let path = content.path(&client.downloads(), 0);
    let folder = client.close();
    fs::write(&path, &content.files[0].1[..4 * PIECE_BYTES]).unwrap();

    let client = Client::reopen(folder);
    for _ in 0..2 {
        let changed = client.wait_for_state(&id, TorrentState::Error);
        assert_eq!((changed.error.as_deref(), changed.missing_files), (Some(crate::summary::FILES_CHANGED), true));
        client.engine.start_torrents(vec![id.clone()], false).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    let mut damaged = content.files[0].1.clone();
    damaged[0] ^= 1;
    fs::write(&path, damaged).unwrap();
    let client = client.restart();
    let changed = client.wait_for_state(&id, TorrentState::Error);
    assert_eq!((changed.error.as_deref(), changed.missing_files), (Some(crate::summary::FILES_CHANGED), true));
    client.engine.download_missing_files(vec![id.clone()]).unwrap();
    client.wait_for_state(&id, TorrentState::Seeding);
    content.wait_for_file(&client.downloads(), 0);
}

#[test]
fn a_file_shortened_while_seeding_is_reported() {
    let content = Content::single("minta.bin", 10 * PIECE_BYTES);
    let client = Client::new();
    let id = client.seed(&content);
    wait_for("a fájl csonkítása", || fs::write(content.path(&client.downloads(), 0), b"rovid").ok());
    assert_eq!(client.wait_for_state(&id, TorrentState::Error).error.as_deref(), Some(crate::summary::FILES_CHANGED));
}
