use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read, Seek};
use std::path::{Path, PathBuf};

use encoding_rs::WINDOWS_1250;
use model::{FilePriority, ImportProblem, TorrentPriority, TorrentRecord, Verification};

use crate::TransferError;
use crate::bencode::{Dict, Node, decode};
use crate::bundle::{ImportBundle, ImportContent, ImportEntry};
use crate::names::{is_safe_absolute, is_safe_relative};
use crate::torrent::{Torrent, decode_text, hex, tracker_tiers};

const MAX_RESUME_BYTES: u64 = 64 * 1024 * 1024;
const MAX_TORRENT_BYTES: u64 = 32 * 1024 * 1024;

pub fn read(folder: Option<&Path>) -> Result<ImportBundle, TransferError> {
    let folder = match folder {
        Some(folder) => folder.to_owned(),
        None => PathBuf::from(std::env::var_os("APPDATA").ok_or(TransferError::SourceNotFound)?)
            .join("uTorrent"),
    };
    let entries = read_entries(&folder, "resume.dat").or_else(|first| {
        match read_entries(&folder, "resume.dat.old") {
            Err(TransferError::SourceNotFound) => Err(first),
            result => result,
        }
    })?;
    Ok(ImportBundle {
        entries,
        settings: None,
    })
}

fn read_entries(folder: &Path, resume_name: &str) -> Result<Vec<ImportEntry>, TransferError> {
    let bytes = read_copy(&folder.join(resume_name), MAX_RESUME_BYTES)?;
    let root = decode(&bytes)?;
    let root = root.as_dict().ok_or(TransferError::InvalidBencode)?;
    Ok(root
        .iter()
        .filter(|(key, _)| **key != b"rec" && **key != b".fileguard")
        .filter_map(|(key, node)| {
            Some(entry(
                folder,
                decode_text(key, WINDOWS_1250),
                node.as_dict()?,
            ))
        })
        .collect())
}

fn read_copy(source: &Path, limit: u64) -> Result<Vec<u8>, TransferError> {
    let source = File::open(source).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => TransferError::SourceNotFound,
        kind => TransferError::Io(kind),
    })?;
    let mut copy = tempfile::tempfile()?;
    if io::copy(&mut source.take(limit + 1), &mut copy)? > limit {
        return Err(TransferError::Io(io::ErrorKind::FileTooLarge));
    }
    copy.rewind()?;
    let mut bytes = Vec::new();
    copy.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn entry(folder: &Path, key: String, fields: &Dict) -> ImportEntry {
    let caption = text(fields, b"caption").filter(|caption| !caption.trim().is_empty());
    let data_path = text(fields, b"path")
        .map(PathBuf::from)
        .filter(|path| is_safe_absolute(path));
    let (save_path, root) = data_path
        .as_deref()
        .map(split_data_path)
        .unwrap_or_default();
    let content = torrent(folder, &key, fields).and_then(|(bytes, torrent)| {
        if data_path.is_none() {
            return Err(ImportProblem::Unreadable);
        }
        let renamed_files =
            renamed_files(&torrent, fields, &save_path, &root).ok_or(ImportProblem::Unreadable)?;
        let file_priorities = file_priorities(fields, torrent.files.len());
        let completed_at = Some(integer(fields, b"completed_on")).filter(|time| *time > 0);
        let verification =
            if completed_at.is_some() && !file_priorities.contains(&FilePriority::Skip) {
                Verification::SamplePieces
            } else {
                Verification::FullCheck
            };
        let record = TorrentRecord {
            id: torrent.id.clone(),
            name: caption.clone().unwrap_or_else(|| torrent.name.clone()),
            torrent_file: bytes,
            resume_data: None,
            save_path: save_path.clone(),
            renamed_files,
            file_priorities,
            trackers: fields
                .get(b"trackers".as_slice())
                .map_or_else(|| torrent.trackers.clone(), tracker_tiers),
            priority: TorrentPriority::Normal,
            labels: labels(fields),
            downloaded_bytes: amount(fields, b"downloaded"),
            uploaded_bytes: amount(fields, b"uploaded"),
            active_seconds: amount(fields, b"runtime"),
            seeding_seconds: amount(fields, b"seedtime"),
            added_at: integer(fields, b"added_on"),
            completed_at,
            download_limit: None,
            upload_limit: None,
            verification,
        };
        Ok(ImportContent {
            record,
            torrent: Some(torrent),
        })
    });
    let name = match &content {
        Ok(content) => content.record.name.clone(),
        Err(_) => caption.unwrap_or_else(|| key.strip_suffix(".torrent").unwrap_or(&key).into()),
    };
    ImportEntry {
        key,
        name,
        save_path,
        uploaded_bytes: amount(fields, b"uploaded"),
        seeding_seconds: amount(fields, b"seedtime"),
        content,
    }
}

fn split_data_path(path: &Path) -> (PathBuf, PathBuf) {
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => (parent.into(), name.into()),
        _ => (path.into(), PathBuf::new()),
    }
}

fn torrent(folder: &Path, key: &str, fields: &Dict) -> Result<(Vec<u8>, Torrent), ImportProblem> {
    if !is_safe_relative(Path::new(key)) {
        return Err(ImportProblem::MissingTorrent);
    }
    let bytes = read_copy(&folder.join(key), MAX_TORRENT_BYTES).map_err(|error| match error {
        TransferError::SourceNotFound => ImportProblem::MissingTorrent,
        _ => ImportProblem::Unreadable,
    })?;
    let torrent = Torrent::parse(&bytes).map_err(|_| ImportProblem::Unreadable)?;
    match fields.get(b"info".as_slice()).and_then(Node::as_bytes) {
        Some(id) if hex(id) != torrent.id => Err(ImportProblem::MissingTorrent),
        _ => Ok((bytes, torrent)),
    }
}

fn renamed_files(
    torrent: &Torrent,
    fields: &Dict,
    save_path: &Path,
    root: &Path,
) -> Option<BTreeMap<u32, PathBuf>> {
    let targets = targets(fields)?;
    let mut renamed = BTreeMap::new();
    for (index, file) in (0u32..).zip(&torrent.files) {
        let inside_root: PathBuf = file.path.components().skip(1).collect();
        let actual = match targets.get(&index) {
            Some(target) if target.is_absolute() => {
                target.strip_prefix(save_path).unwrap_or(target).into()
            }
            Some(target) if torrent.single_file => target.clone(),
            Some(target) => root.join(target),
            None if torrent.single_file => root.into(),
            None => root.join(inside_root),
        };
        if actual.as_os_str().is_empty() {
            return None;
        }
        if file.needs_explicit_path || actual != file.path {
            renamed.insert(index, actual);
        }
    }
    Some(renamed)
}

fn targets(fields: &Dict) -> Option<BTreeMap<u32, PathBuf>> {
    let Some(node) = fields.get(b"targets".as_slice()) else {
        return Some(BTreeMap::new());
    };
    node.as_list()?
        .iter()
        .map(|pair| {
            let [index, path] = pair.as_list()? else {
                return None;
            };
            let path = PathBuf::from(decode_text(path.as_bytes()?, WINDOWS_1250));
            let safe = is_safe_relative(&path) || is_safe_absolute(&path);
            safe.then_some((u32::try_from(index.as_int()?).ok()?, path))
        })
        .collect()
}

fn file_priorities(fields: &Dict, file_count: usize) -> Vec<FilePriority> {
    let priorities = fields
        .get(b"prio".as_slice())
        .and_then(Node::as_bytes)
        .unwrap_or_default();
    (0..file_count)
        .map(|index| match priorities.get(index) {
            Some(0 | 128) => FilePriority::Skip,
            Some(1..=7) => FilePriority::Low,
            Some(9..=15) => FilePriority::High,
            _ => FilePriority::Normal,
        })
        .collect()
}

fn labels(fields: &Dict) -> Vec<String> {
    let listed = fields
        .get(b"labels".as_slice())
        .and_then(Node::as_list)
        .unwrap_or_default()
        .iter();
    let mut labels = Vec::new();
    for label in listed
        .chain(fields.get(b"label".as_slice()))
        .filter_map(Node::as_bytes)
    {
        let label = decode_text(label, WINDOWS_1250).trim().to_owned();
        if !label.is_empty() && !labels.contains(&label) {
            labels.push(label);
        }
    }
    labels
}

fn text(fields: &Dict, key: &[u8]) -> Option<String> {
    fields
        .get(key)
        .and_then(Node::as_bytes)
        .map(|bytes| decode_text(bytes, WINDOWS_1250))
}

fn integer(fields: &Dict, key: &[u8]) -> i64 {
    fields
        .get(key)
        .and_then(Node::as_int)
        .and_then(|value| i64::try_from(value).ok())
        .unwrap_or_default()
        .max(0)
}

fn amount(fields: &Dict, key: &[u8]) -> u64 {
    integer(fields, key).unsigned_abs()
}
