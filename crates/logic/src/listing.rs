use std::collections::HashMap;

use model::{TorrentId, TorrentState, TorrentSummary, TorrentUpdate};

use crate::status::Listed;

pub const DATA_PAUSE_MS: i64 = 10_000;

#[derive(Default)]
pub struct Listing {
    torrents: Vec<Listed>,
    last_data: HashMap<TorrentId, i64>,
}

impl Listing {
    pub fn torrents(&self) -> &[Listed] {
        &self.torrents
    }

    pub fn load(&mut self, torrents: Vec<TorrentSummary>, now: i64) {
        torrents.into_iter().for_each(|torrent| self.put(torrent));
        self.refresh(now);
    }

    pub fn apply(&mut self, update: TorrentUpdate, now: i64) {
        update.changed.into_iter().for_each(|torrent| self.put(torrent));
        self.torrents.retain(|torrent| !update.removed.contains(&torrent.id));
        self.last_data.retain(|id, _| !update.removed.contains(id));
        self.refresh(now);
    }

    fn put(&mut self, torrent: TorrentSummary) {
        match self.torrents.iter_mut().find(|listed| listed.id == torrent.id) {
            Some(listed) => listed.torrent = torrent,
            None => self.torrents.push(Listed { torrent, waiting_for_data: false }),
        }
    }

    pub fn refresh(&mut self, now: i64) {
        for listed in &mut self.torrents {
            let downloading = listed.torrent.state == TorrentState::Downloading;
            if !downloading {
                self.last_data.remove(&listed.torrent.id);
            } else if listed.torrent.download_rate > 0 {
                self.last_data.insert(listed.torrent.id.clone(), now);
            }
            listed.waiting_for_data = downloading && self.last_data.get(&listed.torrent.id).is_none_or(|last| now - last >= DATA_PAUSE_MS);
        }
    }

    pub fn total_rates(&self) -> (u64, u64) {
        self.torrents.iter().fold((0, 0), |(down, up), torrent| (down + torrent.download_rate, up + torrent.upload_rate))
    }
}

#[cfg(test)]
mod tests {
    use model::SessionStats;

    use super::*;
    use crate::samples;

    fn update(changed: Vec<TorrentSummary>, removed: Vec<TorrentId>) -> TorrentUpdate {
        TorrentUpdate { changed, removed, stats: SessionStats { download_rate: 0, upload_rate: 0, downloaded_bytes: 0, uploaded_bytes: 0, dht_nodes: 0, listen_port: None } }
    }

    fn waiting(listing: &mut Listing, rate: u64, state: TorrentState, now: i64) -> bool {
        listing.apply(update(vec![TorrentSummary { download_rate: rate, state, ..samples::torrent() }], Vec::new()), now);
        listing.torrents()[0].waiting_for_data
    }

    #[test]
    fn a_short_pause_in_the_data_is_not_shown_but_a_lasting_one_is() {
        let mut listing = Listing::default();
        let mut waits = |rate, now| waiting(&mut listing, rate, TorrentState::Downloading, now);
        assert!(!waits(100, 0));
        assert!(!waits(0, 1000));
        assert!(!waits(0, DATA_PAUSE_MS - 1));
        assert!(waits(0, DATA_PAUSE_MS));
        assert!(!waits(100, DATA_PAUSE_MS + 1000));
        assert!(!waits(0, DATA_PAUSE_MS + 2000));
    }

    #[test]
    fn only_a_running_download_can_wait_for_data() {
        let mut listing = Listing::default();
        assert!(waiting(&mut listing, 0, TorrentState::Downloading, 0));
        assert!(!waiting(&mut listing, 100, TorrentState::Downloading, 0));
        assert!(!waiting(&mut listing, 0, TorrentState::Queued, 0));
        assert!(waiting(&mut listing, 0, TorrentState::Downloading, 1000));
    }

    #[test]
    fn updates_change_add_and_remove_rows() {
        let named = |id: &str, name: &str| TorrentSummary { id: id.into(), name: name.into(), ..samples::torrent() };
        let mut listing = Listing::default();
        listing.load(vec![named("a", "egy"), named("b", "ketto")], 0);
        listing.apply(update(vec![named("b", "uj"), named("c", "harom")], vec!["a".into()]), 0);
        assert_eq!(listing.torrents().iter().map(|torrent| torrent.name.as_str()).collect::<Vec<_>>(), ["uj", "harom"]);
    }
}
