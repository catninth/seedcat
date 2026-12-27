use std::fs;

use model::{QueueMove, TorrentState, TrackerStatus};

use super::support::{Client, Content, Tracker, wait_for};
use crate::EngineError;

fn contains(data: &[u8], flag: &str) -> bool {
    let encoded = format!("{}:{flag}i1e", flag.len());
    data.windows(encoded.len()).any(|window| window == encoded.as_bytes())
}

#[test]
fn private_flag_turns_every_other_peer_source_off() {
    let client = Client::with_settings(|settings| (settings.peer_exchange, settings.dht) = (true, false));
    client.seed(&Content::single("privat.bin", 20_000).private());
    client.seed(&Content::single("nyilvanos.bin", 20_000));
    let sources = ["disable_dht", "disable_lsd", "disable_pex"];
    let flags = |name: &str| {
        let record = client.engine.export(None).unwrap().into_iter().find(|record| record.name == name).unwrap();
        sources.map(|flag| contains(record.resume_data.as_ref().unwrap(), flag))
    };
    assert_eq!(flags("privat.bin"), [true; 3]);
    assert_eq!(flags("nyilvanos.bin"), [false; 3]);
    let mut settings = client.engine.settings().unwrap();
    settings.peer_exchange = false;
    client.engine.apply_settings(settings.clone()).unwrap();
    assert_eq!(flags("nyilvanos.bin"), [false, false, true]);
    settings.peer_exchange = true;
    client.engine.apply_settings(settings).unwrap();
    assert_eq!(flags("privat.bin"), [true; 3]);
    assert_eq!(flags("nyilvanos.bin"), [false; 3]);
}

#[test]
fn removal_returns_only_paths_no_other_torrent_uses() {
    let tracker = Tracker::new();
    let shared = Content::folder("kozos", &[("a.bin", 40_000), ("b.bin", 40_000)]);
    let client = Client::new();
    let first = client.seed(&shared);
    let second = client.seed(&shared.clone().private().tracked_by(&tracker));
    let removed = client.engine.remove_torrents(vec![first]).unwrap();
    assert!(removed[0].paths.is_empty());
    let removed = client.engine.remove_torrents(vec![second]).unwrap();
    assert_eq!(removed[0].paths, [client.downloads().join("kozos")]);
    fs::rename(client.downloads().join("kozos"), client.downloads().join("athelyezve")).unwrap();
    assert!(client.ids().is_empty());
    assert!(client.restart().ids().is_empty());
}

#[test]
fn data_moves_to_the_chosen_folder_and_never_overwrites() {
    let content = Content::folder("minta", &[("a.bin", 40_000), ("b.bin", 40_000)]);
    let client = Client::new();
    let id = client.seed(&content);
    let target = client.folder.path().join("uj");
    client.engine.move_torrent_data(vec![id.clone()], &target).unwrap();
    assert_eq!(client.summary(&id).save_path, target);
    assert_eq!(fs::read(content.path(&target, 1)).unwrap(), content.files[1].1);
    assert!(!content.path(&client.downloads(), 1).exists());

    fs::create_dir_all(client.downloads().join("minta")).unwrap();
    fs::write(content.path(&client.downloads(), 0), b"mas").unwrap();
    let result = client.engine.move_torrent_data(vec![id.clone()], &client.downloads());
    assert!(matches!(result, Err(EngineError::MoveFailed(_))));
    assert_eq!(fs::read(content.path(&client.downloads(), 0)).unwrap(), b"mas");
    assert_eq!(client.summary(&id).save_path, target);
    let client = client.restart();
    assert_eq!(client.wait_for_state(&id, TorrentState::Seeding).save_path, target);
}

#[test]
fn finished_download_leaves_the_incomplete_folder() {
    let tracker = Tracker::new();
    let content = Content::single("minta.bin", 200_000).tracked_by(&tracker);
    let seeder = Client::new();
    let id = seeder.seed(&content);
    tracker.wait_for_announce(|_| true);
    let folder = tempfile::tempdir().unwrap();
    let incomplete = folder.path().to_path_buf();
    let leecher = Client::with_settings(|settings| settings.incomplete_path = Some(incomplete.clone()));
    leecher.add(&content, true);
    assert_eq!(leecher.summary(&id).save_path, incomplete);
    wait_for("áthelyezés a végleges mappába", || (leecher.summary(&id).save_path == leecher.downloads()).then_some(()));
    assert_eq!(fs::read(content.path(&leecher.downloads(), 0)).unwrap(), content.files[0].1);
    assert!(!content.path(&incomplete, 0).exists());
}

#[test]
fn recheck_finds_damage_and_keeps_a_paused_torrent_paused() {
    let tracker = Tracker::new();
    let content = Content::single("minta.bin", 160_000).tracked_by(&tracker);
    let client = Client::new();
    let id = client.seed(&content);
    wait_for("a tracker válasza", || (client.engine.details(id.clone()).unwrap().trackers[0].status == TrackerStatus::Working).then_some(()));
    client.engine.pause_torrents(vec![id.clone()]).unwrap();
    client.wait_for_state(&id, TorrentState::Paused);
    tracker.wait_for_announce(|announce| announce.event == "stopped");
    let announces = tracker.announces().len();
    fs::write(content.path(&client.downloads(), 0), vec![0; 160_000]).unwrap();
    client.engine.recheck_torrents(vec![id.clone()]).unwrap();
    wait_for("a hibás adat felismerése", || {
        let torrent = client.summary(&id);
        (torrent.state == TorrentState::Paused && torrent.completed_bytes == 0).then_some(())
    });
    assert_eq!(tracker.announces().len(), announces);
}

#[test]
fn seed_goal_finishes_queued_but_not_forced_torrents() {
    let content = Content::single("minta.bin", 40_000);
    let forced = Content::single("eroltetett.bin", 40_000);
    let client = Client::with_settings(|settings| settings.seed_ratio_goal = Some(2.0));
    for content in [&content, &forced] {
        content.write_to(&client.downloads());
        client.engine.import(&content.record(&client.downloads(), model::Verification::SamplePieces), false).unwrap();
    }
    client.engine.start_torrents(vec![forced.id()], true).unwrap();
    client.engine.start_torrents(vec![content.id()], false).unwrap();
    client.wait_for_state(&content.id(), TorrentState::Finished);
    client.wait_for_state(&forced.id(), TorrentState::Seeding);
    let client = client.restart();
    client.wait_for_state(&content.id(), TorrentState::Finished);
    let mut settings = client.engine.settings().unwrap();
    settings.seed_ratio_goal = None;
    client.engine.apply_settings(settings).unwrap();
    client.wait_for_state(&content.id(), TorrentState::Seeding);
}

#[test]
fn queue_limit_is_visible_and_follows_the_order() {
    let client = Client::with_settings(|settings| settings.active_downloads = Some(1));
    let ids: Vec<_> = ["a.bin", "b.bin", "c.bin"].map(|name| client.add(&Content::single(name, 40_000), true)).into();
    let active = || ids.iter().map(|id| client.summary(id).state == TorrentState::Downloading).collect::<Vec<_>>();
    wait_for("egy aktív letöltés", || (active() == [true, false, false]).then_some(()));
    assert_eq!(client.summary(&ids[1]).state, TorrentState::Queued);
    client.engine.move_in_queue(vec![ids[2].clone()], QueueMove::Top).unwrap();
    wait_for("az új első letöltés", || (active() == [false, false, true]).then_some(()));
    client.engine.start_torrents(vec![ids[1].clone()], true).unwrap();
    wait_for("a kényszerített letöltés", || (active() == [false, true, true]).then_some(()));
}

#[test]
fn paused_torrents_leave_the_queue_and_return_to_their_place() {
    let client = Client::with_settings(|settings| settings.active_downloads = Some(1));
    let ids: Vec<_> = ["a.bin", "b.bin", "c.bin"].map(|name| client.add(&Content::single(name, 40_000), true)).into();
    let positions = |client: &Client| ids.iter().map(|id| client.summary(id).queue_position).collect::<Vec<_>>();
    let wait_for_positions = |client: &Client, expected: [Option<u64>; 3]| wait_for("a sor rendje", || (positions(client) == expected).then_some(()));
    wait_for_positions(&client, [Some(0), Some(1), Some(2)]);
    client.engine.pause_torrents(vec![ids[0].clone()]).unwrap();
    wait_for_positions(&client, [None, Some(0), Some(1)]);
    client.wait_for_state(&ids[1], TorrentState::Downloading);
    client.engine.move_in_queue(vec![ids[2].clone()], QueueMove::Up).unwrap();
    wait_for_positions(&client, [None, Some(1), Some(0)]);

    let client = client.restart();
    wait_for_positions(&client, [None, Some(1), Some(0)]);
    client.engine.start_torrents(vec![ids[0].clone()], false).unwrap();
    wait_for_positions(&client, [Some(0), Some(2), Some(1)]);
    client.engine.recheck_torrents(vec![ids[0].clone()]).unwrap();
    client.wait_for_state(&ids[0], TorrentState::Downloading);
    wait_for_positions(&client, [Some(0), Some(2), Some(1)]);
}

#[test]
fn a_torrent_with_missing_files_gives_its_slot_to_the_next_one() {
    let client = Client::with_settings(|settings| settings.active_downloads = Some(1));
    let partial = Content::folder("minta", &[("a.bin", 200_000), ("b.bin", 200_000)]);
    partial.write_to(&client.downloads());
    fs::remove_file(partial.path(&client.downloads(), 1)).unwrap();
    let first = client.add(&partial, true);
    let second = client.add(&Content::single("c.bin", 40_000), true);
    client.wait_for_state(&first, TorrentState::Downloading);
    assert_eq!(client.wait_for_state(&second, TorrentState::Queued).queue_position, Some(1));
    fs::remove_file(partial.path(&client.downloads(), 0)).unwrap();
    client.wait_for_state(&first, TorrentState::Error);
    client.wait_for_state(&second, TorrentState::Downloading);
    assert_eq!((client.summary(&first).queue_position, client.summary(&second).queue_position), (None, Some(0)));
}
