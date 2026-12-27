use std::fs;
use std::io::Write;
use std::path::Path;

use model::TorrentRecord;
use tempfile::NamedTempFile;

use crate::TransferError;
use crate::names::windows_file_name;
use crate::torrent::{Torrent, with_trackers};

const MAX_STEM_UNITS: usize = 180;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TorrentFilesExport {
    pub written: u64,
    pub without_metadata: u64,
}

pub fn write_torrent_files(
    folder: &Path,
    records: &[TorrentRecord],
) -> Result<TorrentFilesExport, TransferError> {
    fs::create_dir_all(folder)?;
    let mut result = TorrentFilesExport::default();
    for record in records {
        if record.torrent_file.is_empty() {
            result.without_metadata += 1;
            continue;
        }
        write_under_free_name(
            folder,
            &file_stem(&record.name),
            &with_current_trackers(record)?,
        )?;
        result.written += 1;
    }
    Ok(result)
}

fn with_current_trackers(record: &TorrentRecord) -> Result<Vec<u8>, TransferError> {
    let unchanged = record.trackers.is_empty()
        || Torrent::parse(&record.torrent_file)
            .map_or(true, |torrent| torrent.trackers == record.trackers);
    if unchanged {
        Ok(record.torrent_file.clone())
    } else {
        with_trackers(&record.torrent_file, &record.trackers)
    }
}

fn file_stem(name: &str) -> String {
    let mut units = 0;
    let shortened: String = name
        .chars()
        .take_while(|character| {
            units += character.len_utf16();
            units <= MAX_STEM_UNITS
        })
        .collect();
    windows_file_name(&shortened)
}

fn write_under_free_name(folder: &Path, stem: &str, bytes: &[u8]) -> Result<(), TransferError> {
    let mut temporary = NamedTempFile::new_in(folder)?;
    temporary.write_all(bytes)?;
    temporary.as_file().sync_all()?;
    let mut number = 1u32;
    loop {
        let name = if number == 1 {
            format!("{stem}.torrent")
        } else {
            format!("{stem} ({number}).torrent")
        };
        let path = folder.join(name);
        match temporary.persist_noclobber(&path) {
            Ok(_) => return Ok(()),
            Err(failure) if path.symlink_metadata().is_ok() => temporary = failure.file,
            Err(failure) => return Err(failure.error.into()),
        }
        number += 1;
    }
}
