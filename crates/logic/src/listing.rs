use std::collections::HashMap;

use model::{TorrentId, TorrentState, TorrentSummary, TorrentUpdate};

use crate::status::Listed;

pub const DATA_PAUSE_MS: i64 = 10_000;
const RATE_MEMORY_MS: f64 = 30_000.0;

struct Download {
    last_data: Option<i64>,
    measured_at: i64,
    weighted_rate: f64,
    weight: f64,
}

impl Download {
    fn new(now: i64) -> Self {
        Self { last_data: None, measured_at: now, weighted_rate: 0.0, weight: 0.0 }
    }

    fn measure(&mut self, rate: u64, now: i64) {
        let kept = (-((now - self.measured_at).max(0) as f64) / RATE_MEMORY_MS).exp();
        self.weighted_rate = self.weighted_rate * kept + rate as f64 * (1.0 - kept);
        self.weight = self.weight * kept + 1.0 - kept;
        self.measured_at = now;
        if rate > 0 {
            self.last_data = Some(now);
        }
        if self.waits(now) {
            (self.weighted_rate, self.weight) = (0.0, 0.0);
        }
    }

    fn waits(&self, now: i64) -> bool {
        self.last_data.is_none_or(|last| now - last >= DATA_PAUSE_MS)
    }

    fn eta_seconds(&self, missing_bytes: u64) -> Option<u64> {
        (self.weighted_rate > 0.0).then(|| (missing_bytes as f64 * self.weight / self.weighted_rate).round() as u64)
    }
}

#[derive(Default)]
pub struct Listing {
    torrents: Vec<Listed>,
    downloads: HashMap<TorrentId, Download>,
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
        self.downloads.retain(|id, _| !update.removed.contains(id));
        self.refresh(now);
    }

    fn put(&mut self, torrent: TorrentSummary) {
        match self.torrents.iter_mut().find(|listed| listed.id == torrent.id) {
            Some(listed) => listed.torrent = torrent,
            None => self.torrents.push(Listed { torrent, waiting_for_data: false, eta_seconds: None }),
        }
    }

    pub fn refresh(&mut self, now: i64) {
        for listed in &mut self.torrents {
            let torrent = &listed.torrent;
            if torrent.state != TorrentState::Downloading {
                self.downloads.remove(&torrent.id);
                (listed.waiting_for_data, listed.eta_seconds) = (false, None);
                continue;
            }
            let download = self.downloads.entry(torrent.id.clone()).or_insert_with(|| Download::new(now));
            download.measure(torrent.download_rate, now);
            listed.eta_seconds = download.eta_seconds(torrent.wanted_bytes.saturating_sub(torrent.completed_bytes));
            listed.waiting_for_data = download.waits(now);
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

    fn etas(rates: impl IntoIterator<Item = u64>) -> Vec<Option<u64>> {
        let mut listing = Listing::default();
        let torrent = |download_rate| TorrentSummary { wanted_bytes: 1_000_000, completed_bytes: 0, download_rate, ..samples::torrent() };
        let eta = |(second, rate): (i64, u64)| {
            listing.apply(update(vec![torrent(rate)], Vec::new()), second * 1000);
            listing.torrents()[0].eta_seconds
        };
        (0..).zip(rates).map(eta).collect()
    }

    #[test]
    fn the_remaining_time_barely_moves_while_the_rate_swings() {
        let shown = etas((0..120).map(|second| if second % 2 == 0 { 500 } else { 1500 }));
        assert_eq!((shown[0], shown[1]), (None, Some(667)));
        assert!(shown[60..].iter().flatten().all(|eta| (980..=1020).contains(eta)), "{shown:?}");
    }

    #[test]
    fn the_remaining_time_follows_a_lasting_change_within_a_minute() {
        let shown = etas((0..180).map(|second| if second < 120 { 1000 } else { 500 }));
        assert_eq!(shown[119], Some(1000));
        assert!(shown[179].is_some_and(|eta| (1700..=2000).contains(&eta)), "{:?}", shown[179]);
    }

    #[test]
    fn a_stalled_download_has_no_remaining_time_and_forgets_its_old_rate() {
        let shown = etas((0..40).map(|second| if second < 20 { 1000 } else if second < 35 { 0 } else { 100 }));
        assert!(shown[28].is_some());
        assert_eq!((shown[29], shown[34], shown[35]), (None, None, Some(10_000)));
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
