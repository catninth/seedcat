use std::fs;
use std::thread;

use model::{FilePriority, TorrentSource, TorrentState};

use super::support::{Client, Content, Tracker, wait_for};
use crate::EngineError;

fn magnet(content: &Content) -> TorrentSource {
    let tracker: String = content.tracker.as_ref().unwrap().bytes().map(|byte| format!("%{byte:02x}")).collect();
    TorrentSource::Magnet { uri: format!("magnet:?xt=urn:btih:{}&tr={tracker}", content.id()) }
}

#[test]
fn one_file_can_be_chosen_from_a_magnet_link() {
    let tracker = Tracker::new();
    let content = Content::folder("minta", &[("a.bin", 65_536), ("b.bin", 65_536), ("c.bin", 65_536)]).tracked_by(&tracker);
    let (seeder, leecher) = (Client::new(), Client::new());
    let id = seeder.seed(&content);
    tracker.wait_for_announce(|announce| announce.info_hash == id);

    let preview = leecher.engine.preview(magnet(&content)).unwrap();
    let files: Vec<_> = preview.files.iter().map(|file| (file.path.as_str(), file.size_bytes)).collect();
    assert_eq!(files, [("minta/a.bin", 65_536), ("minta/b.bin", 65_536), ("minta/c.bin", 65_536)]);
    assert!(leecher.engine.list().unwrap().is_empty());

    let mut request = leecher.request(&preview, true);
    request.file_priorities = vec![FilePriority::Skip, FilePriority::High, FilePriority::Skip];
    leecher.engine.add(request).unwrap();
    let done = leecher.wait_for_state(&id, TorrentState::Seeding);
    assert_eq!((done.wanted_bytes, done.completed_bytes, done.total_bytes), (65_536, 65_536, 196_608));
    content.wait_for_file(&leecher.downloads(), 1);
    assert!(!content.path(&leecher.downloads(), 0).exists());
    assert!(!content.path(&leecher.downloads(), 2).exists());

    leecher.engine.set_file_priorities(id.clone(), vec![2], FilePriority::Normal).unwrap();
    wait_for("az új fájl kérése", || (leecher.summary(&id).wanted_bytes == 131_072).then_some(()));
    let leecher = leecher.restart();
    wait_for("a később kért fájl", || (leecher.summary(&id).completed_bytes == 131_072).then_some(()));
    assert!(!content.path(&leecher.downloads(), 0).exists());
    assert_eq!(leecher.engine.details(id).unwrap().files[2].priority, FilePriority::Normal);
}

#[test]
fn cancelled_magnet_preview_leaves_nothing_behind() {
    let tracker = Tracker::new();
    let content = Content::single("minta.bin", 50_000).tracked_by(&tracker);
    let client = Client::new();
    let result = thread::scope(|scope| {
        let waiting = scope.spawn(|| client.engine.preview(magnet(&content)));
        tracker.wait_for_announce(|announce| announce.info_hash == content.id());
        client.engine.cancel_preview(magnet(&content)).unwrap();
        waiting.join().unwrap()
    });
    assert!(matches!(result, Err(EngineError::Cancelled)));
    assert!(client.engine.list().unwrap().is_empty());
    assert!(!client.data_dir().join("metadata").exists());
    let client = client.restart();
    assert!(client.engine.list().unwrap().is_empty());
}

#[test]
fn unreadable_sources_are_errors() {
    let client = Client::new();
    let path = client.folder.path().join("hibas.torrent");
    fs::write(&path, b"nem torrent").unwrap();
    assert!(matches!(client.engine.preview(TorrentSource::File { path }), Err(EngineError::InvalidTorrent(_))));
    assert!(client.engine.preview(TorrentSource::Magnet { uri: "magnet:?xt=hibas".to_owned() }).is_err());
}
