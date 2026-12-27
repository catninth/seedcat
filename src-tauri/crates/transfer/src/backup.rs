use std::collections::{BTreeMap, HashSet};
use std::fs::File;
use std::io::{ErrorKind, Read, Seek, Write};
use std::path::{Path, PathBuf};

use model::{
    FilePriority, ImportProblem, Settings, TorrentId, TorrentPriority, TorrentRecord, Verification,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;
use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::TransferError;
use crate::bundle::{ImportBundle, ImportContent, ImportEntry};
use crate::names::{is_safe_absolute, is_safe_relative};
use crate::torrent::{Torrent, hex};

const VERSION: u32 = 1;
const MANIFEST: &str = "manifest.json";
const MAX_TORRENTS: usize = 20_000;
const MAX_MANIFEST_BYTES: u64 = 64 * 1024 * 1024;
const MAX_ENTRY_BYTES: u64 = 32 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Deserialize)]
struct ManifestVersion {
    version: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Manifest {
    version: u32,
    torrents: Vec<ManifestTorrent>,
    settings: Option<Settings>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ManifestTorrent {
    id: TorrentId,
    name: String,
    torrent_sha256: Option<String>,
    resume_sha256: Option<String>,
    save_path: PathBuf,
    renamed_files: BTreeMap<u32, PathBuf>,
    file_priorities: Vec<FilePriority>,
    trackers: Vec<Vec<String>>,
    priority: TorrentPriority,
    labels: Vec<String>,
    downloaded_bytes: u64,
    uploaded_bytes: u64,
    active_seconds: u64,
    seeding_seconds: u64,
    added_at: i64,
    completed_at: Option<i64>,
    download_limit: Option<u64>,
    upload_limit: Option<u64>,
    full_check: bool,
}

impl From<ZipError> for TransferError {
    fn from(error: ZipError) -> Self {
        match error {
            ZipError::Io(error)
                if !matches!(
                    error.kind(),
                    ErrorKind::InvalidData | ErrorKind::InvalidInput | ErrorKind::UnexpectedEof
                ) =>
            {
                error.into()
            }
            _ => Self::CorruptBackup,
        }
    }
}

pub fn write_backup(
    path: &Path,
    records: &[TorrentRecord],
    settings: Option<&Settings>,
) -> Result<(), TransferError> {
    let folder = path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temporary = NamedTempFile::new_in(folder)?;
    write_archive(temporary.as_file_mut(), records, settings)?;
    temporary.as_file().sync_all()?;
    if read_archive(temporary.as_file_mut())?
        .entries
        .iter()
        .any(|entry| entry.content.is_err())
    {
        return Err(TransferError::InvalidRecord);
    }
    temporary.persist(path).map_err(|failure| failure.error)?;
    Ok(())
}

pub fn read(path: &Path) -> Result<ImportBundle, TransferError> {
    let mut file = File::open(path).map_err(|error| match error.kind() {
        ErrorKind::NotFound => TransferError::SourceNotFound,
        kind => TransferError::Io(kind),
    })?;
    read_archive(&mut file)
}

fn write_archive(
    file: &mut File,
    records: &[TorrentRecord],
    settings: Option<&Settings>,
) -> Result<(), TransferError> {
    let manifest = Manifest {
        version: VERSION,
        torrents: records.iter().map(describe).collect(),
        settings: settings.cloned(),
    };
    let manifest = serde_json::to_vec(&manifest).map_err(|_| TransferError::InvalidRecord)?;
    let mut archive = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut add = |name: String, bytes: &[u8]| -> Result<(), TransferError> {
        archive.start_file(name, options)?;
        Ok(archive.write_all(bytes)?)
    };
    add(MANIFEST.into(), &manifest)?;
    for record in records {
        if !is_id(&record.id) {
            return Err(TransferError::InvalidRecord);
        }
        if !record.torrent_file.is_empty() {
            add(torrent_entry(&record.id), &record.torrent_file)?;
        }
        if let Some(resume_data) = &record.resume_data {
            add(resume_entry(&record.id), resume_data)?;
        }
    }
    archive.finish()?;
    Ok(())
}

fn describe(record: &TorrentRecord) -> ManifestTorrent {
    ManifestTorrent {
        id: record.id.clone(),
        name: record.name.clone(),
        torrent_sha256: Some(&record.torrent_file)
            .filter(|bytes| !bytes.is_empty())
            .map(|bytes| checksum(bytes)),
        resume_sha256: record.resume_data.as_deref().map(checksum),
        save_path: record.save_path.clone(),
        renamed_files: record.renamed_files.clone(),
        file_priorities: record.file_priorities.clone(),
        trackers: record.trackers.clone(),
        priority: record.priority,
        labels: record.labels.clone(),
        downloaded_bytes: record.downloaded_bytes,
        uploaded_bytes: record.uploaded_bytes,
        active_seconds: record.active_seconds,
        seeding_seconds: record.seeding_seconds,
        added_at: record.added_at,
        completed_at: record.completed_at,
        download_limit: record.download_limit,
        upload_limit: record.upload_limit,
        full_check: record.verification == Verification::FullCheck,
    }
}

fn read_archive(file: &mut File) -> Result<ImportBundle, TransferError> {
    if file.metadata()?.len() > MAX_TOTAL_BYTES {
        return Err(TransferError::BackupTooLarge);
    }
    file.rewind()?;
    let mut archive = ZipArchive::new(file)?;
    let mut contents = read_contents(&mut archive)?;
    let manifest = contents
        .remove(MANIFEST)
        .ok_or(TransferError::CorruptBackup)?;
    let ManifestVersion { version } =
        serde_json::from_slice(&manifest).map_err(|_| TransferError::CorruptBackup)?;
    if version != VERSION {
        return Err(TransferError::UnsupportedBackupVersion);
    }
    let manifest: Manifest =
        serde_json::from_slice(&manifest).map_err(|_| TransferError::CorruptBackup)?;
    let mut ids = HashSet::new();
    let mut entries = Vec::with_capacity(manifest.torrents.len());
    for torrent in manifest.torrents {
        if !is_id(&torrent.id) || !ids.insert(torrent.id.clone()) {
            return Err(TransferError::CorruptBackup);
        }
        let torrent_file = take_verified(
            &mut contents,
            &torrent_entry(&torrent.id),
            torrent.torrent_sha256.as_deref(),
        )?;
        let resume_data = take_verified(
            &mut contents,
            &resume_entry(&torrent.id),
            torrent.resume_sha256.as_deref(),
        )?;
        entries.push(entry(
            torrent,
            torrent_file.unwrap_or_default(),
            resume_data,
        )?);
    }
    if !contents.is_empty() {
        return Err(TransferError::CorruptBackup);
    }
    Ok(ImportBundle {
        entries,
        settings: manifest.settings,
    })
}

fn read_contents(
    archive: &mut ZipArchive<&mut File>,
) -> Result<BTreeMap<String, Vec<u8>>, TransferError> {
    if archive.len() > MAX_TORRENTS * 2 + 1 {
        return Err(TransferError::BackupTooLarge);
    }
    let mut names = Vec::with_capacity(archive.len());
    for index in 0..archive.len() {
        let name = archive.by_index_raw(index)?.name()?.to_string();
        if !is_expected_entry(&name) {
            return Err(TransferError::UnsafeBackupEntry);
        }
        names.push(name);
    }
    let mut contents = BTreeMap::new();
    let mut total = 0;
    for (index, name) in names.into_iter().enumerate() {
        let entry_limit = if name == MANIFEST {
            MAX_MANIFEST_BYTES
        } else {
            MAX_ENTRY_BYTES
        };
        let limit = entry_limit.min(MAX_TOTAL_BYTES - total);
        let mut bytes = Vec::new();
        archive
            .by_index(index)?
            .take(limit + 1)
            .read_to_end(&mut bytes)
            .map_err(ZipError::Io)?;
        if bytes.len() as u64 > limit {
            return Err(TransferError::BackupTooLarge);
        }
        total += bytes.len() as u64;
        contents.insert(name, bytes);
    }
    Ok(contents)
}

fn take_verified(
    contents: &mut BTreeMap<String, Vec<u8>>,
    name: &str,
    expected: Option<&str>,
) -> Result<Option<Vec<u8>>, TransferError> {
    let Some(expected) = expected else {
        return Ok(None);
    };
    let bytes = contents.remove(name).ok_or(TransferError::CorruptBackup)?;
    if checksum(&bytes) == expected {
        Ok(Some(bytes))
    } else {
        Err(TransferError::ChecksumMismatch)
    }
}

fn entry(
    saved: ManifestTorrent,
    torrent_file: Vec<u8>,
    resume_data: Option<Vec<u8>>,
) -> Result<ImportEntry, TransferError> {
    let paths_are_safe = is_safe_absolute(&saved.save_path)
        && saved
            .renamed_files
            .values()
            .all(|path| is_safe_relative(path) || is_safe_absolute(path));
    if !paths_are_safe {
        return Err(TransferError::UnsafeBackupEntry);
    }
    let record = TorrentRecord {
        id: saved.id,
        name: saved.name,
        torrent_file,
        resume_data,
        save_path: saved.save_path,
        renamed_files: saved.renamed_files,
        file_priorities: saved.file_priorities,
        trackers: saved.trackers,
        priority: saved.priority,
        labels: saved.labels,
        downloaded_bytes: saved.downloaded_bytes,
        uploaded_bytes: saved.uploaded_bytes,
        active_seconds: saved.active_seconds,
        seeding_seconds: saved.seeding_seconds,
        added_at: saved.added_at,
        completed_at: saved.completed_at,
        download_limit: saved.download_limit,
        upload_limit: saved.upload_limit,
        verification: if saved.full_check {
            Verification::FullCheck
        } else {
            Verification::SamplePieces
        },
    };
    Ok(ImportEntry {
        key: record.id.clone(),
        name: record.name.clone(),
        save_path: record.save_path.clone(),
        uploaded_bytes: record.uploaded_bytes,
        seeding_seconds: record.seeding_seconds,
        content: content(record),
    })
}

fn content(record: TorrentRecord) -> Result<ImportContent, ImportProblem> {
    if record.torrent_file.is_empty() {
        return Ok(ImportContent {
            record,
            torrent: None,
        });
    }
    let torrent = Torrent::parse(&record.torrent_file).map_err(|_| ImportProblem::Unreadable)?;
    let matches = torrent.id == record.id
        && record.file_priorities.len() <= torrent.files.len()
        && record
            .renamed_files
            .keys()
            .all(|index| (*index as usize) < torrent.files.len());
    if matches {
        Ok(ImportContent {
            record,
            torrent: Some(torrent),
        })
    } else {
        Err(ImportProblem::Unreadable)
    }
}

fn checksum(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn is_id(id: &str) -> bool {
    id.len() == 40
        && id
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn torrent_entry(id: &str) -> String {
    format!("torrents/{id}.torrent")
}

fn resume_entry(id: &str) -> String {
    format!("resume/{id}.resume")
}

fn is_expected_entry(name: &str) -> bool {
    let torrent = name
        .strip_prefix("torrents/")
        .and_then(|name| name.strip_suffix(".torrent"));
    let resume = name
        .strip_prefix("resume/")
        .and_then(|name| name.strip_suffix(".resume"));
    name == MANIFEST || torrent.or(resume).is_some_and(is_id)
}
