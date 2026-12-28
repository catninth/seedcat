use std::collections::BTreeMap;

use model::{TorrentState, TorrentSummary};

use crate::format::compare_text;
use crate::status::{Listed, is_complete};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StatusFilter {
    #[default]
    All,
    Downloading,
    Seeding,
    Paused,
    Error,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum LabelFilter {
    #[default]
    All,
    None,
    Label(String),
}

pub fn status_group(torrent: &TorrentSummary) -> StatusFilter {
    match torrent.state {
        _ if torrent.error.is_some() => StatusFilter::Error,
        TorrentState::Error => StatusFilter::Error,
        TorrentState::Paused | TorrentState::Finished => StatusFilter::Paused,
        TorrentState::Seeding => StatusFilter::Seeding,
        _ if is_complete(torrent) => StatusFilter::Seeding,
        _ => StatusFilter::Downloading,
    }
}

fn matches_label(torrent: &TorrentSummary, filter: &LabelFilter) -> bool {
    match filter {
        LabelFilter::All => true,
        LabelFilter::None => torrent.labels.is_empty(),
        LabelFilter::Label(label) => torrent.labels.contains(label),
    }
}

pub fn filter<'a>(torrents: &'a [Listed], status: StatusFilter, label: &LabelFilter, search: &str) -> Vec<&'a Listed> {
    let search = search.to_lowercase();
    let words: Vec<_> = search.split_whitespace().collect();
    let matches = |torrent: &&Listed| {
        (status == StatusFilter::All || status_group(torrent) == status) && matches_label(torrent, label) && (words.is_empty() || {
            let name = torrent.name.to_lowercase();
            words.iter().all(|word| name.contains(word))
        })
    };
    torrents.iter().filter(matches).collect()
}

#[derive(Default)]
pub struct Counts {
    pub statuses: [usize; 5],
    pub labels: Vec<(String, usize)>,
    pub unlabelled: usize,
}

pub fn count(torrents: &[Listed]) -> Counts {
    let mut statuses = [0; 5];
    let mut labels: BTreeMap<&str, usize> = BTreeMap::new();
    statuses[StatusFilter::All as usize] = torrents.len();
    for torrent in torrents {
        statuses[status_group(torrent) as usize] += 1;
        torrent.labels.iter().for_each(|label| *labels.entry(label).or_default() += 1);
    }
    let mut labels: Vec<_> = labels.into_iter().map(|(label, count)| (label.to_owned(), count)).collect();
    labels.sort_by(|(left, _), (right, _)| compare_text(left, right));
    Counts { statuses, labels, unlabelled: torrents.iter().filter(|torrent| torrent.labels.is_empty()).count() }
}

pub fn labels_of(torrents: &[Listed]) -> Vec<String> {
    count(torrents).labels.into_iter().map(|(label, _)| label).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples;

    fn group(state: TorrentState, completed: u64, wanted: u64) -> StatusFilter {
        status_group(&TorrentSummary { state, completed_bytes: completed, wanted_bytes: wanted, ..samples::torrent() })
    }

    fn listed(torrent: TorrentSummary) -> Listed {
        Listed { torrent, waiting_for_data: false, eta_seconds: None }
    }

    #[test]
    fn each_state_belongs_to_the_filter_that_describes_it() {
        assert_eq!(group(TorrentState::Downloading, 0, 1000), StatusFilter::Downloading);
        assert_eq!(group(TorrentState::Seeding, 1000, 1000), StatusFilter::Seeding);
        assert_eq!(group(TorrentState::Finished, 1000, 1000), StatusFilter::Paused);
        assert_eq!(group(TorrentState::Moving, 0, 1000), StatusFilter::Downloading);
        assert_eq!(group(TorrentState::Moving, 1000, 1000), StatusFilter::Seeding);
        assert_eq!(group(TorrentState::Queued, 1000, 1000), StatusFilter::Seeding);
        assert_eq!(group(TorrentState::Seeding, 0, 0), StatusFilter::Seeding);
    }

    #[test]
    fn a_failed_move_is_found_under_errors_although_the_torrent_keeps_running() {
        let torrent = TorrentSummary { state: TorrentState::Seeding, error: Some("A célmappa nem írható.".into()), ..samples::torrent() };
        assert_eq!(status_group(&torrent), StatusFilter::Error);
    }

    #[test]
    fn search_needs_every_word_in_any_order_and_ignores_accented_capitals() {
        let torrents = ["ŐSZI Gyűjtemény 2026", "Gyűjtemény 2025"].map(|name| listed(TorrentSummary { name: name.into(), ..samples::torrent() }));
        let found = filter(&torrents, StatusFilter::All, &LabelFilter::All, " 2026  őszi ");
        assert_eq!(found.iter().map(|torrent| torrent.name.as_str()).collect::<Vec<_>>(), ["ŐSZI Gyűjtemény 2026"]);
    }

    #[test]
    fn status_label_and_search_narrow_the_list_together() {
        let torrent = |id: &str, labels: &[&str], state| listed(TorrentSummary { id: id.into(), labels: labels.iter().map(|label| (*label).into()).collect(), state, ..samples::torrent() });
        let running = TorrentState::Downloading;
        let torrents = [torrent("1", &["Film"], TorrentState::Paused), torrent("2", &["Film"], running), torrent("3", &["Filmzene"], running), torrent("4", &[], running)];
        let ids = |status, label| filter(&torrents, status, &label, "minta").into_iter().map(|torrent| torrent.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(StatusFilter::Downloading, LabelFilter::Label("Film".into())), ["2"]);
        assert_eq!(ids(StatusFilter::All, LabelFilter::None), ["4"]);
    }
}
