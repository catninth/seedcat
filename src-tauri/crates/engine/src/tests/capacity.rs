use std::collections::BTreeSet;

use model::{TorrentState, Verification};

use super::support::{Client, Content, Tracker, wait_for};

const TORRENTS: usize = 300;

#[test]
fn three_hundred_seeds_are_all_active_and_announced() {
    let tracker = Tracker::new();
    let client = Client::new();
    let contents: Vec<_> = (0..TORRENTS).map(|index| Content::single(&format!("seed_{index}.bin"), 20_000).private().tracked_by(&tracker)).collect();
    for content in &contents {
        content.write_to(&client.downloads());
        client.engine.import(&content.record(&client.downloads(), Verification::SamplePieces), false).unwrap();
    }
    let ids: BTreeSet<_> = contents.iter().map(Content::id).collect();
    client.engine.start_torrents(ids.iter().cloned().collect(), false).unwrap();
    let all_seeding = |client: &Client| wait_for("minden torrent seedel", || client.engine.list().unwrap().iter().all(|torrent| torrent.state == TorrentState::Seeding).then_some(()));
    all_seeding(&client);
    let announced = || tracker.announces().into_iter().map(|announce| announce.info_hash).collect::<BTreeSet<_>>();
    wait_for("minden torrent bejelentkezik", || (announced() == ids).then_some(()));

    let client = client.restart();
    all_seeding(&client);
    assert_eq!(client.engine.list().unwrap().len(), TORRENTS);
}
