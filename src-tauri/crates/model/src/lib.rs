use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub type TorrentId = String;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FilePriority {
    Skip,
    Low,
    Normal,
    High,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TorrentPriority {
    Low,
    Normal,
    High,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TorrentState {
    FetchingMetadata,
    Checking,
    Moving,
    Downloading,
    Seeding,
    Finished,
    Queued,
    Paused,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum QueueMove {
    Top,
    Up,
    Down,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TrackerStatus {
    Working,
    Updating,
    NotContacted,
    Error,
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    System,
    Light,
    Dark,
}

pub fn default_palette() -> String {
    "default".to_owned()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Encryption {
    Preferred,
    Required,
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ImportProblem {
    MissingTorrent,
    MissingData,
    SizeMismatch,
    Unreadable,
    AlreadyAdded,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TorrentSummary {
    pub id: TorrentId,
    pub name: String,
    pub state: TorrentState,
    pub error: Option<String>,
    pub missing_files: bool,
    pub total_bytes: u64,
    pub wanted_bytes: u64,
    pub completed_bytes: u64,
    pub download_rate: u64,
    pub upload_rate: u64,
    pub downloaded_bytes: u64,
    pub uploaded_bytes: u64,
    pub eta_seconds: Option<u64>,
    pub seeding_seconds: u64,
    pub priority: TorrentPriority,
    pub queue_position: Option<u64>,
    pub forced: bool,
    pub private: bool,
    pub added_at: i64,
    pub completed_at: Option<i64>,
    pub save_path: PathBuf,
    pub labels: Vec<String>,
    pub connected_seeds: u64,
    pub total_seeds: Option<u64>,
    pub connected_peers: u64,
    pub total_peers: Option<u64>,
    pub download_limit: Option<u64>,
    pub upload_limit: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TorrentFile {
    pub index: u32,
    pub path: String,
    pub size_bytes: u64,
    pub completed_bytes: u64,
    pub priority: FilePriority,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Peer {
    pub address: String,
    pub client: String,
    pub progress: f64,
    pub download_rate: u64,
    pub upload_rate: u64,
    pub downloaded_bytes: u64,
    pub uploaded_bytes: u64,
    pub encrypted: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tracker {
    pub masked_url: String,
    pub status: TrackerStatus,
    pub message: Option<String>,
    pub next_announce_seconds: Option<u64>,
    pub seeds: Option<u64>,
    pub peers: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TorrentDetails {
    pub id: TorrentId,
    pub files: Vec<TorrentFile>,
    pub peers: Vec<Peer>,
    pub trackers: Vec<Tracker>,
    pub comment: String,
    pub created_by: String,
    pub created_at: Option<i64>,
    pub piece_count: u64,
    pub piece_bytes: u64,
    pub wasted_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TorrentPreview {
    pub id: TorrentId,
    pub name: String,
    pub total_bytes: u64,
    pub files: Vec<TorrentFile>,
    pub private: bool,
    pub comment: String,
    pub already_added: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddRequest {
    pub preview_id: TorrentId,
    pub save_path: PathBuf,
    pub file_priorities: Vec<FilePriority>,
    pub priority: TorrentPriority,
    pub labels: Vec<String>,
    pub start: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TorrentLimits {
    pub download_limit: Option<u64>,
    pub upload_limit: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionStats {
    pub download_rate: u64,
    pub upload_rate: u64,
    pub downloaded_bytes: u64,
    pub uploaded_bytes: u64,
    pub dht_nodes: u64,
    pub listen_port: Option<u16>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TorrentUpdate {
    pub changed: Vec<TorrentSummary>,
    pub removed: Vec<TorrentId>,
    pub stats: SessionStats,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedSchedule {
    pub from_minute: u16,
    pub to_minute: u16,
    pub iso_weekdays: Vec<u8>,
    pub download_limit: Option<u64>,
    pub upload_limit: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub setup_completed: bool,
    pub theme: Theme,
    #[serde(default = "default_palette")]
    pub palette: String,
    pub start_with_windows: bool,
    pub close_to_tray: bool,
    pub download_path: PathBuf,
    pub incomplete_path: Option<PathBuf>,
    pub download_limit: Option<u64>,
    pub upload_limit: Option<u64>,
    pub schedule: Option<SpeedSchedule>,
    pub listen_port: u16,
    pub port_mapping: bool,
    pub encryption: Encryption,
    pub dht: bool,
    pub peer_exchange: bool,
    pub local_discovery: bool,
    pub active_downloads: Option<u32>,
    pub active_seeds: Option<u32>,
    pub seed_ratio_goal: Option<f64>,
    pub seed_minutes_goal: Option<u64>,
    pub associate_torrent_files: bool,
    pub associate_magnet_links: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportItem {
    pub key: String,
    pub name: String,
    pub save_path: PathBuf,
    pub total_bytes: u64,
    pub uploaded_bytes: u64,
    pub seeding_seconds: u64,
    pub needs_full_check: bool,
    pub writes_outside_save_path: bool,
    pub problem: Option<ImportProblem>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    pub token: String,
    pub items: Vec<ImportItem>,
    pub contains_settings: bool,
    pub utorrent_running: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PathReplacement {
    pub from: String,
    pub to: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportRequest {
    pub token: String,
    pub keys: Vec<String>,
    pub path_replacements: Vec<PathReplacement>,
    pub overwrite_existing: bool,
    pub import_settings: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub imported: u64,
    pub skipped: u64,
    pub failed: Vec<ImportFailure>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub exported: u64,
    pub skipped: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportFailure {
    pub name: String,
    pub problem: ImportProblem,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum TorrentSource {
    File { path: PathBuf },
    Magnet { uri: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ImportSource {
    Utorrent { folder: Option<PathBuf> },
    Backup { path: PathBuf },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ExportRequest {
    Backup { path: PathBuf, ids: Option<Vec<TorrentId>>, include_settings: bool },
    TorrentFiles { folder: PathBuf, ids: Option<Vec<TorrentId>> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verification {
    SamplePieces,
    FullCheck,
}

#[derive(Clone, PartialEq)]
pub struct TorrentRecord {
    pub id: TorrentId,
    pub name: String,
    pub torrent_file: Vec<u8>,
    pub resume_data: Option<Vec<u8>>,
    pub save_path: PathBuf,
    pub renamed_files: BTreeMap<u32, PathBuf>,
    pub file_priorities: Vec<FilePriority>,
    pub trackers: Vec<Vec<String>>,
    pub priority: TorrentPriority,
    pub labels: Vec<String>,
    pub downloaded_bytes: u64,
    pub uploaded_bytes: u64,
    pub active_seconds: u64,
    pub seeding_seconds: u64,
    pub added_at: i64,
    pub completed_at: Option<i64>,
    pub download_limit: Option<u64>,
    pub upload_limit: Option<u64>,
    pub verification: Verification,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sources_match_the_interface_contract() {
        let source = TorrentSource::File { path: PathBuf::from("minta") };
        assert_eq!(serde_json::to_value(source).unwrap(), serde_json::json!({ "kind": "file", "path": "minta" }));
        let request = ExportRequest::Backup { path: PathBuf::from("minta"), ids: None, include_settings: true };
        assert_eq!(serde_json::to_value(request).unwrap(), serde_json::json!({ "kind": "backup", "path": "minta", "ids": null, "includeSettings": true }));
        assert_eq!(serde_json::to_value(TorrentState::FetchingMetadata).unwrap(), "fetchingMetadata");
    }

    #[test]
    fn settings_load_without_a_palette_and_keep_an_unknown_one() {
        let mut stored = serde_json::json!({
            "setupCompleted": true, "theme": "dark", "startWithWindows": false, "closeToTray": true, "downloadPath": "minta", "incompletePath": null,
            "downloadLimit": null, "uploadLimit": null, "schedule": null, "listenPort": 50000, "portMapping": false, "encryption": "preferred",
            "dht": false, "peerExchange": false, "localDiscovery": false, "activeDownloads": 3, "activeSeeds": null, "seedRatioGoal": null,
            "seedMinutesGoal": null, "associateTorrentFiles": false, "associateMagnetLinks": false
        });
        let settings: Settings = serde_json::from_value(stored.clone()).unwrap();
        assert_eq!((settings.theme, settings.palette), (Theme::Dark, default_palette()));
        stored["palette"] = "ismeretlen".into();
        let settings: Settings = serde_json::from_value(stored).unwrap();
        assert_eq!(settings.palette, "ismeretlen");
    }
}
