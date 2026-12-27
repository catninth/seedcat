use std::path::PathBuf;

use model::{Settings, TorrentState, TorrentSummary};

use crate::bridge::{Activity, Status};
use crate::convert::{bytes, count, limit, timestamp};
use crate::store::{Intent, Preferences};

pub const FILES_MISSING: &str = "Hiányoznak fájlok";
pub const FILES_CHANGED: &str = "Megváltoztak a fájlok";
const SECONDS_PER_MINUTE: u64 = 60;

pub struct Observation<'a> {
    pub preferences: &'a Preferences,
    pub status: &'a Status,
    pub file_problem: Option<&'static str>,
    pub moving: bool,
    pub move_error: Option<&'a str>,
    pub queue_position: Option<u64>,
}

pub fn summarize(observation: &Observation) -> TorrentSummary {
    let Observation { preferences, status, file_problem, moving, move_error, queue_position } = observation;
    let state = state(preferences.intent, status, file_problem.is_some(), *moving);
    let download_rate = if state == TorrentState::Downloading { bytes(status.download_rate.into()) } else { 0 };
    let wanted_bytes = bytes(status.wanted_bytes);
    let completed_bytes = bytes(status.completed_bytes);
    TorrentSummary {
        id: status.id.clone(),
        name: status.name.clone(),
        state,
        error: file_problem.or(Some(status.error.as_str()).filter(|error| !error.is_empty())).or(*move_error).map(str::to_owned),
        missing_files: file_problem.is_some(),
        total_bytes: bytes(status.total_bytes),
        wanted_bytes,
        completed_bytes,
        download_rate,
        upload_rate: if status.paused { 0 } else { bytes(status.upload_rate.into()) },
        downloaded_bytes: bytes(status.downloaded_bytes),
        uploaded_bytes: bytes(status.uploaded_bytes),
        eta_seconds: (state == TorrentState::Downloading && download_rate > 0).then(|| wanted_bytes.saturating_sub(completed_bytes).div_ceil(download_rate)),
        seeding_seconds: bytes(status.seeding_seconds),
        priority: preferences.priority,
        queue_position: *queue_position,
        forced: preferences.intent == Intent::Forced,
        private: status.is_private,
        added_at: status.added_at,
        completed_at: timestamp(status.completed_at),
        save_path: PathBuf::from(&status.save_path),
        labels: preferences.labels.clone(),
        connected_seeds: bytes(status.connected_seeds.into()),
        total_seeds: count(status.total_seeds),
        connected_peers: bytes(status.connected_peers.into()),
        total_peers: count(status.total_peers),
        download_limit: limit(status.download_limit),
        upload_limit: limit(status.upload_limit),
    }
}

fn state(intent: Intent, status: &Status, has_file_problem: bool, moving: bool) -> TorrentState {
    let waits_for_check = status.activity == Activity::CheckingFiles && status.paused && status.auto_managed;
    match status.activity {
        _ if has_file_problem || !status.error.is_empty() => TorrentState::Error,
        _ if moving => TorrentState::Moving,
        _ if waits_for_check => TorrentState::Queued,
        Activity::FetchingMetadata => TorrentState::FetchingMetadata,
        Activity::CheckingResumeData => TorrentState::Checking,
        Activity::CheckingFiles if !status.paused => TorrentState::Checking,
        _ if intent == Intent::Paused => TorrentState::Paused,
        _ if intent == Intent::GoalReached => TorrentState::Finished,
        _ if status.paused => TorrentState::Queued,
        Activity::Complete => TorrentState::Seeding,
        _ => TorrentState::Downloading,
    }
}

pub fn goal_reached(settings: &Settings, status: &Status) -> bool {
    if status.activity != Activity::Complete || !status.error.is_empty() {
        return false;
    }
    let received = status.downloaded_bytes.max(status.completed_bytes);
    let ratio_reached = settings.seed_ratio_goal.is_some_and(|goal| received > 0 && status.uploaded_bytes as f64 / received as f64 >= goal);
    let time_reached = settings.seed_minutes_goal.is_some_and(|goal| bytes(status.seeding_seconds) >= goal.saturating_mul(SECONDS_PER_MINUTE));
    ratio_reached || time_reached
}
