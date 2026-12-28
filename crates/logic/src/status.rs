use std::ops::Deref;

use model::{TorrentState, TorrentSummary};

use crate::format::percent;

#[derive(Clone, Debug, PartialEq)]
pub struct Listed {
    pub torrent: TorrentSummary,
    pub waiting_for_data: bool,
    pub eta_seconds: Option<u64>,
}

impl Deref for Listed {
    type Target = TorrentSummary;

    fn deref(&self) -> &TorrentSummary {
        &self.torrent
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    Error,
    Downloading,
    WaitingForData,
    FetchingMetadata,
    Checking,
    Moving,
    QueuedToDownload,
    Paused,
    Seeding,
    QueuedToSeed,
    Finished,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::Error => "Hiba",
            Self::Downloading => "Letöltés",
            Self::WaitingForData => "Adatra vár",
            Self::FetchingMetadata => "Fájllista lekérése",
            Self::Checking => "Ellenőrzés",
            Self::Moving => "Áthelyezés",
            Self::QueuedToDownload => "Letöltéshez sorban áll",
            Self::Paused => "Leállítva",
            Self::Seeding => "Seedelés",
            Self::QueuedToSeed => "Seedhez sorban áll",
            Self::Finished => "Kész",
        }
    }

    fn runs(self) -> bool {
        matches!(self, Self::Downloading | Self::WaitingForData | Self::FetchingMetadata | Self::Checking | Self::Moving | Self::Seeding)
    }
}

pub fn is_downloading(torrent: &Listed) -> bool {
    matches!(status(torrent), Status::Downloading | Status::WaitingForData | Status::FetchingMetadata)
}

pub fn is_complete(torrent: &TorrentSummary) -> bool {
    torrent.wanted_bytes > 0 && torrent.completed_bytes >= torrent.wanted_bytes
}

pub fn progress(torrent: &TorrentSummary) -> f64 {
    if torrent.wanted_bytes > 0 { torrent.completed_bytes as f64 / torrent.wanted_bytes as f64 } else { 0.0 }
}

pub fn ratio(torrent: &TorrentSummary) -> Option<f64> {
    let base = if torrent.downloaded_bytes > 0 { torrent.downloaded_bytes } else { torrent.completed_bytes };
    (base > 0).then(|| torrent.uploaded_bytes as f64 / base as f64)
}

pub fn status(torrent: &Listed) -> Status {
    if torrent.error.is_some() {
        return Status::Error;
    }
    let complete = is_complete(torrent);
    match torrent.state {
        TorrentState::Queued if complete => Status::QueuedToSeed,
        TorrentState::Queued => Status::QueuedToDownload,
        TorrentState::Paused | TorrentState::Finished if complete => Status::Finished,
        TorrentState::Paused | TorrentState::Finished => Status::Paused,
        _ if torrent.waiting_for_data => Status::WaitingForData,
        TorrentState::FetchingMetadata => Status::FetchingMetadata,
        TorrentState::Checking => Status::Checking,
        TorrentState::Moving => Status::Moving,
        TorrentState::Downloading => Status::Downloading,
        TorrentState::Seeding => Status::Seeding,
        TorrentState::Error => Status::Error,
    }
}

pub fn status_text(torrent: &Listed) -> String {
    let status = status(torrent);
    let label = torrent.error.as_deref().unwrap_or(status.label());
    if torrent.forced && status.runs() { format!("{label}, kényszerítve") } else { label.to_owned() }
}

pub fn unfinished_percent(torrent: &TorrentSummary) -> Option<String> {
    (!torrent.missing_files && torrent.wanted_bytes > 0 && !is_complete(torrent)).then(|| percent(progress(torrent)))
}

pub fn status_sort_value(torrent: &Listed) -> f64 {
    status(torrent) as u8 as f64 * 2.0 + progress(torrent).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples;

    fn listed(change: impl FnOnce(&mut TorrentSummary)) -> Listed {
        let mut torrent = samples::torrent();
        change(&mut torrent);
        Listed { torrent, waiting_for_data: false, eta_seconds: None }
    }

    fn text(state: TorrentState, completed: u64, forced: bool) -> String {
        status_text(&listed(|torrent| (torrent.state, torrent.completed_bytes, torrent.forced) = (state, completed, forced)))
    }

    #[test]
    fn a_queued_torrent_tells_what_it_is_waiting_for() {
        assert_eq!(text(TorrentState::Queued, 400, false), "Letöltéshez sorban áll");
        assert_eq!(text(TorrentState::Queued, 1000, false), "Seedhez sorban áll");
        assert_eq!(text(TorrentState::Seeding, 1000, false), "Seedelés");
    }

    #[test]
    fn a_stopped_torrent_is_done_once_it_is_complete() {
        assert_eq!(text(TorrentState::Paused, 400, false), "Leállítva");
        assert_eq!(text(TorrentState::Paused, 1000, false), "Kész");
        assert_eq!(text(TorrentState::Finished, 1000, false), "Kész");
    }

    #[test]
    fn a_forced_start_is_shown_only_while_the_torrent_runs() {
        assert_eq!(text(TorrentState::Downloading, 400, true), "Letöltés, kényszerítve");
        assert_eq!(text(TorrentState::Paused, 400, true), "Leállítva");
        let waiting = Listed { waiting_for_data: true, ..listed(|torrent| torrent.forced = true) };
        assert_eq!(status_text(&waiting), "Adatra vár, kényszerítve");
    }

    #[test]
    fn an_error_replaces_the_name_of_the_state() {
        let failed = listed(|torrent| (torrent.state, torrent.error) = (TorrentState::Seeding, Some("A célmappa nem írható.".into())));
        assert_eq!(status_text(&failed), "A célmappa nem írható.");
        assert_eq!(text(TorrentState::Error, 0, false), "Hiba");
    }

    #[test]
    fn the_percentage_needs_a_known_size_and_missing_data() {
        let shown = |completed, wanted, missing| unfinished_percent(&listed(|torrent| (torrent.completed_bytes, torrent.wanted_bytes, torrent.missing_files) = (completed, wanted, missing)));
        assert_eq!(shown(983, 1000, false).as_deref(), Some("98,3%"));
        assert_eq!(shown(9999, 10_000, false).as_deref(), Some("99,9%"));
        assert_eq!(shown(1000, 1000, false), None);
        assert_eq!(shown(0, 0, false), None);
        assert_eq!(shown(0, 1000, true), None);
    }

    #[test]
    fn rows_are_ordered_by_status_and_by_progress_within_a_status() {
        let value = |state, completed| status_sort_value(&listed(|torrent| (torrent.state, torrent.completed_bytes) = (state, completed)));
        let ordered = [
            value(TorrentState::Downloading, 100),
            value(TorrentState::Downloading, 900),
            value(TorrentState::Queued, 950),
            value(TorrentState::Seeding, 1000),
            value(TorrentState::Queued, 1000),
        ];
        assert!(ordered.is_sorted(), "{ordered:?}");
    }
}
