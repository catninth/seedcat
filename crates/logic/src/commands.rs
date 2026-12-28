use std::collections::BTreeMap;

use model::{TorrentId, TorrentState, TorrentSummary};

use crate::status::Listed;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Start,
    ForceStart,
    Pause,
    Recheck,
    Reannounce,
    MoveInQueue,
    MoveData,
    MissingFiles,
}

fn is_stopped(torrent: &TorrentSummary) -> bool {
    matches!(torrent.state, TorrentState::Paused | TorrentState::Finished)
}

impl Action {
    pub fn allows(self, torrent: &TorrentSummary) -> bool {
        match self {
            Self::Start => torrent.forced || is_stopped(torrent) || torrent.state == TorrentState::Error,
            Self::ForceStart => !torrent.forced || torrent.missing_files,
            Self::Pause => !is_stopped(torrent),
            Self::Recheck => !matches!(torrent.state, TorrentState::Checking | TorrentState::Moving | TorrentState::FetchingMetadata),
            Self::Reannounce => !is_stopped(torrent) && torrent.state != TorrentState::Error,
            Self::MoveInQueue => torrent.queue_position.is_some(),
            Self::MoveData => torrent.state != TorrentState::Moving,
            Self::MissingFiles => torrent.missing_files,
        }
    }
}

pub fn eligible(action: Action, torrents: &[Listed]) -> Vec<Listed> {
    torrents.iter().filter(|torrent| action.allows(torrent)).cloned().collect()
}

pub fn ids_of(torrents: &[Listed]) -> Vec<TorrentId> {
    torrents.iter().map(|torrent| torrent.id.clone()).collect()
}

pub fn startable(torrents: &[Listed], forced: bool) -> Vec<TorrentId> {
    let action = if forced { Action::ForceStart } else { Action::Start };
    torrents.iter().filter(|torrent| action.allows(torrent) && !torrent.missing_files).map(|torrent| torrent.id.clone()).collect()
}

pub fn shared_value<'a, T: PartialEq>(torrents: &'a [Listed], read: impl Fn(&'a TorrentSummary) -> T) -> Option<T> {
    let mut values = torrents.iter().map(|torrent| read(torrent));
    let first = values.next()?;
    values.all(|value| value == first).then_some(first)
}

pub fn label_changes(torrents: &[Listed], label: &str, present: bool) -> Vec<(Vec<TorrentId>, Vec<String>)> {
    let mut groups: BTreeMap<Vec<String>, Vec<TorrentId>> = BTreeMap::new();
    for torrent in torrents.iter().filter(|torrent| torrent.labels.iter().any(|item| item == label) != present) {
        let mut labels = torrent.labels.clone();
        if present {
            labels.push(label.to_owned());
        } else {
            labels.retain(|item| item != label);
        }
        groups.entry(labels).or_default().push(torrent.id.clone());
    }
    groups.into_iter().map(|(labels, ids)| (ids, labels)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples;

    fn listed(id: &str, change: impl FnOnce(&mut TorrentSummary)) -> Listed {
        let mut torrent = samples::torrent();
        torrent.id = id.into();
        change(&mut torrent);
        Listed { torrent, waiting_for_data: false, eta_seconds: None }
    }

    fn allowed(action: Action, state: TorrentState, forced: bool) -> bool {
        action.allows(&TorrentSummary { state, forced, ..samples::torrent() })
    }

    #[test]
    fn a_forced_torrent_can_return_to_the_queue_but_cannot_be_forced_again() {
        assert!(allowed(Action::Start, TorrentState::Downloading, true));
        assert!(!allowed(Action::ForceStart, TorrentState::Downloading, true));
        assert!(!allowed(Action::Start, TorrentState::Downloading, false));
    }

    #[test]
    fn a_moving_torrent_cannot_be_moved_or_rechecked() {
        assert!(!allowed(Action::MoveData, TorrentState::Moving, false));
        assert!(!allowed(Action::Recheck, TorrentState::Moving, false));
        assert!(allowed(Action::Recheck, TorrentState::Finished, false));
    }

    #[test]
    fn a_finished_torrent_is_already_stopped() {
        assert!(!allowed(Action::Pause, TorrentState::Finished, false));
        assert!(allowed(Action::Start, TorrentState::Finished, false));
    }

    #[test]
    fn only_torrents_with_a_place_in_the_queue_can_change_it() {
        let torrents = [listed("1", |torrent| torrent.queue_position = Some(0)), listed("2", |_| {})];
        assert_eq!(ids_of(&eligible(Action::MoveInQueue, &torrents)), ["1"]);
    }

    #[test]
    fn starting_a_mixed_selection_leaves_out_missing_files() {
        let torrents = [
            listed("1", |torrent| torrent.state = TorrentState::Paused),
            listed("2", |torrent| (torrent.state, torrent.missing_files, torrent.forced) = (TorrentState::Error, true, true)),
        ];
        assert_eq!(startable(&torrents, false), ["1"]);
        assert_eq!(startable(&torrents, true), ["1"]);
        assert_eq!(ids_of(&eligible(Action::MissingFiles, &torrents)), ["2"]);
    }

    #[test]
    fn a_label_changes_only_where_it_differs() {
        let torrents = [listed("1", |torrent| torrent.labels = vec!["a".into()]), listed("2", |_| {}), listed("3", |_| {})];
        assert_eq!(label_changes(&torrents, "a", true), [(vec!["2".to_owned(), "3".to_owned()], vec!["a".to_owned()])]);
        assert_eq!(label_changes(&torrents, "a", false), [(vec!["1".to_owned()], vec![])]);
    }

    #[test]
    fn a_shared_value_needs_agreement() {
        let torrents = [listed("1", |_| {}), listed("2", |torrent| torrent.download_limit = Some(1))];
        assert_eq!(shared_value(&torrents, |torrent| torrent.download_limit), None);
        assert_eq!(shared_value(&torrents, |torrent| torrent.upload_limit), Some(None));
    }
}
