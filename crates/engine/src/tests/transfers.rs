use std::fs::{self, OpenOptions};
use std::io::ErrorKind;
use std::net::{TcpListener, UdpSocket};
use std::os::windows::fs::OpenOptionsExt;
use std::thread;
use std::time::{Duration, Instant};

use model::{FilePriority, TorrentPriority, TorrentState, TrackerStatus, Verification};

use super::support::{Client, Content, PIECE_BYTES, SECRET, Tracker, wait_for};

const FILE_SHARE_READ: u32 = 1;

#[test]
fn private_torrent_moves_between_two_clients_with_real_statistics() {
    let tracker = Tracker::new();
    let content = Content::folder("minta", &[("a.bin", 700_000), ("al/b.bin", 300_000)]).private().tracked_by(&tracker);
    let (seeder, leecher) = (Client::new(), Client::new());
    let id = seeder.seed(&content);
    let announce = tracker.wait_for_announce(|announce| announce.info_hash == id);
    assert!(announce.user_agent.starts_with("SeedCat/"), "{announce:?}");
    assert!(announce.peer_id.starts_with("-SC"), "{announce:?}");
    assert_eq!((announce.uploaded, announce.left), (0, 0));

    leecher.add(&content, true);
    let done = leecher.wait_for_state(&id, TorrentState::Seeding);
    assert_eq!((done.completed_bytes, done.private), (content.size(), true));
    wait_for("a letöltött mennyiség megjelenése", || (leecher.summary(&id).downloaded_bytes == content.size()).then_some(()));
    assert!(done.completed_at.is_some());
    for index in 0..content.files.len() {
        content.wait_for_file(&leecher.downloads(), index);
    }
    wait_for("a feltöltött mennyiség megjelenése", || (seeder.summary(&id).uploaded_bytes == content.size()).then_some(()));
    let completed = tracker.wait_for_announce(|announce| announce.event == "completed");
    assert_eq!((completed.downloaded, completed.left), (content.size(), 0));

    let details = leecher.engine.details(id.clone()).unwrap();
    let paths: Vec<_> = details.files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(paths, ["minta/a.bin", "minta/al/b.bin"]);
    assert!(!details.trackers[0].masked_url.contains(SECRET));
    assert_eq!(details.trackers[0].status, TrackerStatus::Working);
    assert_eq!(details.piece_count, 62);

    assert_eq!(leecher.summary(&id).download_rate, 0);
    leecher.engine.pause_torrents(vec![id.clone()]).unwrap();
    assert_eq!(leecher.wait_for_state(&id, TorrentState::Paused).upload_rate, 0);

    seeder.close();
    let stopped = tracker.wait_for_announce(|other| other.event == "stopped" && other.port == announce.port);
    assert_eq!(stopped.uploaded, content.size());
}

#[test]
fn port_reserved_by_the_system_does_not_silence_the_torrents() {
    let reserved = |port: &u16| UdpSocket::bind(("127.0.0.1", *port)).is_err_and(|error| error.kind() == ErrorKind::PermissionDenied);
    let port = (1024..u16::MAX).find(reserved).expect("a rendszer egyetlen UDP-portot sem tart fenn");
    let tracker = Tracker::new();
    let content = Content::single("minta.bin", 50_000).tracked_by(&tracker);
    let client = Client::with_settings(|settings| settings.listen_port = port);
    let id = client.seed(&content);
    let announce = tracker.wait_for_announce(|announce| announce.info_hash == id);
    assert_ne!(announce.port, port);
    assert_eq!(client.engine.settings().unwrap().listen_port, port);

    let mut settings = client.engine.settings().unwrap();
    settings.listen_port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    client.engine.apply_settings(settings).unwrap();
    tracker.wait_for_announce(|other| other.info_hash == id && other.port != announce.port);
}

#[test]
fn only_changed_torrents_are_reported() {
    let client = Client::new();
    let first = client.seed(&Content::single("elso.bin", 50_000));
    let second = client.seed(&Content::single("masodik.bin", 50_000));
    let quiet = || {
        client.updates.lock().unwrap().clear();
        std::thread::sleep(std::time::Duration::from_millis(1500));
        client.updates.lock().unwrap().iter().all(|update| update.changed.is_empty()).then_some(())
    };
    wait_for("nyugalmi állapot", quiet);
    client.updates.lock().unwrap().clear();
    client.engine.set_torrent_labels(vec![second.clone()], vec![" Linux ".to_owned(), "linux".to_owned()]).unwrap();
    wait_for("a címke megjelenése", || {
        let updates = client.updates.lock().unwrap();
        let changed: Vec<_> = updates.iter().flat_map(|update| &update.changed).collect();
        assert!(changed.iter().all(|torrent| torrent.id == second), "{changed:?}");
        changed.last().filter(|torrent| torrent.labels == ["Linux"]).map(drop)
    });
    client.engine.remove_torrents(vec![first.clone()]).unwrap();
    wait_for("az eltávolítás megjelenése", || client.updates.lock().unwrap().iter().any(|update| update.removed == [first.clone()]).then_some(()));
}

#[test]
fn higher_priority_torrent_gets_most_of_the_limited_bandwidth() {
    let tracker = Tracker::new();
    let seeder = Client::with_settings(|settings| settings.upload_limit = Some(400_000));
    let leecher = Client::new();
    let contents = ["alacsony.bin", "magas.bin"].map(|name| Content::single(name, 3_000_000).tracked_by(&tracker));
    let ids = contents.each_ref().map(|content| seeder.seed(content));
    seeder.engine.set_torrent_priority(vec![ids[0].clone()], TorrentPriority::Low).unwrap();
    seeder.engine.set_torrent_priority(vec![ids[1].clone()], TorrentPriority::High).unwrap();
    for (id, content) in ids.iter().zip(&contents) {
        tracker.wait_for_announce(|announce| announce.info_hash == *id);
        leecher.add(content, true);
    }
    let received = || ids.each_ref().map(|id| leecher.summary(id).completed_bytes);
    let [low, high] = wait_for("mérhető forgalom", || Some(received()).filter(|[low, high]| low + high > 1_500_000));
    assert!(high > 2 * low, "alacsony: {low}, magas: {high}");
}

#[test]
fn starting_seeds_do_not_hold_up_a_download() {
    let tracker = Tracker::with_silent_peers(200);
    let content = Content::single("minta.bin", 100_000).tracked_by(&tracker);
    let (seeder, client) = (Client::new(), Client::new());
    let id = seeder.seed(&content);
    tracker.wait_for_announce(|announce| announce.info_hash == id);
    let seeds: Vec<_> = (0..40).map(|index| Content::single(&format!("seed{index}.bin"), PIECE_BYTES).tracked_by(&tracker)).collect();
    for seed in &seeds {
        seed.write_to(&client.downloads());
        client.engine.import(&seed.record(&client.downloads(), Verification::SamplePieces), false).unwrap();
    }
    client.engine.start_torrents(seeds.iter().map(Content::id).collect(), false).unwrap();
    for seed in &seeds {
        tracker.wait_for_announce(|announce| announce.info_hash == seed.id());
    }
    client.add(&content, true);
    client.wait_for_state(&id, TorrentState::Seeding);
}

#[test]
fn a_piece_that_cannot_be_written_never_counts_as_complete() {
    for last_file in [FilePriority::Normal, FilePriority::Skip] {
        let tracker = Tracker::new();
        let content = Content::folder("minta", &[("a.bin", 20 * PIECE_BYTES), ("b.bin", 20 * PIECE_BYTES)]).tracked_by(&tracker);
        let (seeder, client) = (Client::new(), Client::new());
        let id = seeder.seed(&content);
        tracker.wait_for_announce(|_| true);
        content.write_to(&client.downloads());
        let locked = content.path(&client.downloads(), 0);
        let mut bytes = content.files[0].1.clone();
        bytes[0] ^= 1;
        fs::write(&locked, bytes).unwrap();
        if last_file == FilePriority::Skip {
            fs::remove_file(content.path(&client.downloads(), 1)).unwrap();
        }
        let mut record = content.record(&client.downloads(), Verification::FullCheck);
        record.file_priorities = vec![FilePriority::Normal, last_file];
        client.engine.import(&record, false).unwrap();
        client.wait_for_state(&id, TorrentState::Paused);
        let lock = OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(&locked).unwrap();
        client.updates.lock().unwrap().clear();
        client.engine.start_torrents(vec![id.clone()], false).unwrap();
        wait_for("a darab letöltése", || (client.summary(&id).downloaded_bytes > record.downloaded_bytes).then_some(()));
        wait_for("a sikertelen írás felismerése", || (client.summary(&id).state == TorrentState::Downloading).then_some(()));
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            let torrent = client.summary(&id);
            assert!(torrent.state == TorrentState::Downloading && torrent.completed_bytes < torrent.wanted_bytes, "{torrent:?}");
            thread::sleep(Duration::from_millis(100));
        }
        for torrent in client.updates.lock().unwrap().iter().flat_map(|update| &update.changed) {
            assert!(torrent.state != TorrentState::Seeding || torrent.completed_bytes == torrent.wanted_bytes, "{torrent:?}");
        }
        drop(lock);
        client.engine.start_torrents(vec![id.clone()], false).unwrap();
        client.wait_for_state(&id, TorrentState::Seeding);
        content.wait_for_file(&client.downloads(), 0);
    }
}

fn partial_seed(tracker: &Tracker) -> (Client, Content) {
    let content = Content::folder("minta", &[("a.bin", 20 * PIECE_BYTES), ("b.bin", 20 * PIECE_BYTES)]).private().tracked_by(tracker);
    let client = Client::new();
    content.write_to(&client.downloads());
    fs::remove_file(content.path(&client.downloads(), 1)).unwrap();
    let mut record = content.record(&client.downloads(), Verification::FullCheck);
    record.file_priorities = vec![FilePriority::Normal, FilePriority::Skip];
    client.engine.import(&record, false).unwrap();
    client.wait_for_state(&content.id(), TorrentState::Paused);
    (client, content)
}

#[test]
fn a_partial_seed_reports_every_start_and_stop() {
    let tracker = Tracker::new();
    let (client, content) = partial_seed(&tracker);
    let ids = || vec![content.id()];
    let events = || tracker.announces().into_iter().map(|announce| announce.event).collect::<Vec<_>>();
    let wait_for_events = |expected: &[&str]| wait_for("bejelentések", || (events() == expected).then_some(()));
    client.engine.start_torrents(ids(), false).unwrap();
    wait_for_events(&["started"]);
    client.wait_for_state(&content.id(), TorrentState::Seeding);
    client.engine.recheck_torrents(ids()).unwrap();
    wait_for_events(&["started", "stopped", "started"]);
    thread::sleep(Duration::from_secs(3));
    client.engine.pause_torrents(ids()).unwrap();
    wait_for_events(&["started", "stopped", "started", "stopped"]);
    client.engine.start_torrents(ids(), true).unwrap();
    wait_for_events(&["started", "stopped", "started", "stopped", "started"]);
    thread::sleep(Duration::from_secs(1));
    let client = client.restart();
    wait_for_events(&["started", "stopped", "started", "stopped", "started", "stopped", "started"]);
    thread::sleep(Duration::from_secs(1));
    client.close();
    wait_for_events(&["started", "stopped", "started", "stopped", "started", "stopped", "started", "stopped"]);
    for announce in tracker.announces() {
        assert_eq!((announce.left, announce.uploaded, announce.downloaded), (20 * PIECE_BYTES as u64, 0, 0), "{announce:?}");
    }
}

#[test]
fn a_partial_seed_repeats_its_start_until_the_tracker_accepts_it() {
    let tracker = Tracker::failing_at_first();
    let (client, content) = partial_seed(&tracker);
    client.engine.start_torrents(vec![content.id()], false).unwrap();
    wait_for("a sikeres bejelentés", || (tracker.announces().len() == 2).then_some(()));
    thread::sleep(Duration::from_secs(2));
    client.engine.pause_torrents(vec![content.id()]).unwrap();
    tracker.wait_for_announce(|announce| announce.event == "stopped");
    let events: Vec<_> = tracker.announces().into_iter().map(|announce| announce.event).collect();
    assert_eq!(events, ["started", "started", "stopped"]);
}

#[test]
fn a_partial_seed_with_a_damaged_piece_reports_its_start_after_the_check() {
    let tracker = Tracker::failing_at_first();
    let (client, content) = partial_seed(&tracker);
    client.engine.start_torrents(vec![content.id()], true).unwrap();
    wait_for("a sikertelen bejelentés", || (tracker.announces().len() == 1).then_some(()));
    let path = content.path(&client.downloads(), 0);
    let mut bytes = fs::read(&path).unwrap();
    bytes[0] ^= 1;
    fs::write(&path, bytes).unwrap();
    client.engine.recheck_torrents(vec![content.id()]).unwrap();
    client.wait_for_state(&content.id(), TorrentState::Downloading);
    let announce = tracker.wait_for_announce(|announce| announce.left == 21 * PIECE_BYTES as u64);
    assert_eq!(announce.event, "started");
}
