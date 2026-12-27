use std::path::{Path, PathBuf};

use model::{Encryption, FilePriority, Peer, Settings, TorrentFile, TorrentPreview, TorrentPriority, TorrentRecord, Tracker, TrackerStatus, Verification};

use crate::bridge::{Config, Counters, Description, FileEntry, PeerEntry, Record, RenamedFile, Status, TrackerEntry, TrackerUrl};
use crate::error::{EngineError, Result};
use crate::mask::{mask_message, mask_url};
use crate::store::Preferences;

const USER_AGENT: &str = concat!("SeedCat/", env!("CARGO_PKG_VERSION"));
const UNLIMITED: i32 = -1;

pub fn path_text(path: &Path) -> Result<&str> {
    path.to_str().ok_or(EngineError::InvalidPath)
}

pub fn native_limit(limit: Option<u64>) -> i32 {
    limit.map_or(0, |limit| i32::try_from(limit).unwrap_or(i32::MAX))
}

pub fn limit(native: i32) -> Option<u64> {
    u64::try_from(native).ok().filter(|limit| *limit > 0)
}

pub fn count(native: i32) -> Option<u64> {
    u64::try_from(native).ok()
}

pub fn bytes(native: i64) -> u64 {
    u64::try_from(native).unwrap_or_default()
}

pub fn timestamp(native: i64) -> Option<i64> {
    (native > 0).then_some(native)
}

pub fn native_file_priority(priority: FilePriority) -> u8 {
    match priority {
        FilePriority::Skip => 0,
        FilePriority::Low => 1,
        FilePriority::Normal => 4,
        FilePriority::High => 7,
    }
}

fn file_priority(native: u8) -> FilePriority {
    match native {
        0 => FilePriority::Skip,
        1..=3 => FilePriority::Low,
        4 => FilePriority::Normal,
        _ => FilePriority::High,
    }
}

pub fn native_priority(priority: TorrentPriority) -> u8 {
    match priority {
        TorrentPriority::Low => 0,
        TorrentPriority::Normal => 1,
        TorrentPriority::High => 2,
    }
}

pub fn listen_interfaces(address: Option<&str>, port: u16) -> String {
    address.map_or_else(|| format!("0.0.0.0:{port},[::]:{port}"), |address| format!("{address}:{port}"))
}

pub fn config(settings: &Settings, listen_address: Option<&str>, (download_limit, upload_limit): (Option<u64>, Option<u64>)) -> Config {
    let queue_limit = |limit: Option<u32>| limit.map_or(UNLIMITED, |limit| i32::try_from(limit).unwrap_or(i32::MAX));
    Config {
        listen_interfaces: listen_interfaces(listen_address, settings.listen_port),
        user_agent: USER_AGENT.to_owned(),
        download_limit: native_limit(download_limit),
        upload_limit: native_limit(upload_limit),
        port_mapping: settings.port_mapping,
        encryption: match settings.encryption {
            Encryption::Preferred => 0,
            Encryption::Required => 1,
            Encryption::Disabled => 2,
        },
        dht: settings.dht,
        local_discovery: settings.local_discovery,
        active_downloads: queue_limit(settings.active_downloads),
        active_seeds: queue_limit(settings.active_seeds),
        limit_local_peers: listen_address.is_some(),
    }
}

pub fn status_counters(status: &Status) -> Counters {
    Counters {
        downloaded_bytes: status.downloaded_bytes,
        uploaded_bytes: status.uploaded_bytes,
        active_seconds: status.active_seconds,
        seeding_seconds: status.seeding_seconds,
        added_at: status.added_at,
        completed_at: status.completed_at,
    }
}

pub fn files(entries: Vec<FileEntry>) -> Vec<TorrentFile> {
    entries
        .into_iter()
        .filter(|entry| !entry.padding)
        .map(|entry| TorrentFile {
            index: entry.index,
            path: entry.path.replace('\\', "/"),
            size_bytes: bytes(entry.size_bytes),
            completed_bytes: bytes(entry.completed_bytes),
            priority: file_priority(entry.priority),
        })
        .collect()
}

pub fn preview(description: Description, already_added: bool) -> TorrentPreview {
    TorrentPreview {
        id: description.id,
        name: description.name,
        total_bytes: bytes(description.total_bytes),
        files: files(description.files),
        private: description.is_private,
        comment: description.comment,
        already_added,
    }
}

pub fn peer(entry: PeerEntry) -> Peer {
    Peer {
        address: entry.address,
        client: entry.client,
        progress: entry.progress,
        download_rate: bytes(entry.download_rate.into()),
        upload_rate: bytes(entry.upload_rate.into()),
        downloaded_bytes: bytes(entry.downloaded_bytes),
        uploaded_bytes: bytes(entry.uploaded_bytes),
        encrypted: entry.encrypted,
    }
}

pub fn tracker(entry: TrackerEntry) -> Tracker {
    Tracker {
        masked_url: mask_url(&entry.url),
        status: match () {
            () if !entry.enabled => TrackerStatus::Disabled,
            () if entry.updating => TrackerStatus::Updating,
            () if entry.working => TrackerStatus::Working,
            () if entry.failed => TrackerStatus::Error,
            () => TrackerStatus::NotContacted,
        },
        message: (!entry.message.is_empty()).then(|| mask_message(&entry.message, &entry.url)),
        next_announce_seconds: u64::try_from(entry.next_announce_seconds).ok(),
        seeds: count(entry.seeds),
        peers: count(entry.peers),
    }
}

pub fn native_record(record: &TorrentRecord) -> Result<Record> {
    let seconds = |value: u64| i64::try_from(value.min(i32::MAX as u64)).unwrap_or_default();
    let amount = |value: u64| i64::try_from(value).unwrap_or(i64::MAX);
    Ok(Record {
        torrent_file: record.torrent_file.clone(),
        resume_data: record.resume_data.clone().unwrap_or_default(),
        save_path: path_text(&record.save_path)?.to_owned(),
        renamed_files: record.renamed_files.iter().map(|(index, path)| Ok(RenamedFile { index: *index, path: path_text(path)?.to_owned() })).collect::<Result<_>>()?,
        file_priorities: record.file_priorities.iter().copied().map(native_file_priority).collect(),
        trackers: record
            .trackers
            .iter()
            .enumerate()
            .flat_map(|(tier, urls)| urls.iter().map(move |url| TrackerUrl { tier: u8::try_from(tier).unwrap_or(u8::MAX), url: url.clone() }))
            .collect(),
        counters: Counters {
            downloaded_bytes: amount(record.downloaded_bytes),
            uploaded_bytes: amount(record.uploaded_bytes),
            active_seconds: seconds(record.active_seconds),
            seeding_seconds: seconds(record.seeding_seconds),
            added_at: record.added_at,
            completed_at: record.completed_at.unwrap_or_default(),
        },
        download_limit: native_limit(record.download_limit),
        upload_limit: native_limit(record.upload_limit),
    })
}

pub fn exported_record(description: Description, resume_data: Vec<u8>, record: Record, preferences: Preferences, verification: Verification) -> TorrentRecord {
    let mut trackers: Vec<(u8, Vec<String>)> = Vec::new();
    for TrackerUrl { tier, url } in record.trackers {
        match trackers.last_mut() {
            Some((last, urls)) if *last == tier => urls.push(url),
            _ => trackers.push((tier, vec![url])),
        }
    }
    TorrentRecord {
        id: description.id,
        name: description.name,
        torrent_file: record.torrent_file,
        resume_data: Some(resume_data),
        save_path: PathBuf::from(record.save_path),
        renamed_files: record.renamed_files.into_iter().map(|file| (file.index, PathBuf::from(file.path))).collect(),
        file_priorities: record.file_priorities.into_iter().map(file_priority).collect(),
        trackers: trackers.into_iter().map(|(_, urls)| urls).collect(),
        priority: preferences.priority,
        labels: preferences.labels,
        downloaded_bytes: bytes(record.counters.downloaded_bytes),
        uploaded_bytes: bytes(record.counters.uploaded_bytes),
        active_seconds: bytes(record.counters.active_seconds),
        seeding_seconds: bytes(record.counters.seeding_seconds),
        added_at: record.counters.added_at,
        completed_at: timestamp(record.counters.completed_at),
        download_limit: limit(record.download_limit),
        upload_limit: limit(record.upload_limit),
        verification,
    }
}
