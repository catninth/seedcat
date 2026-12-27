use std::path::Path;

use model::{ExportResult, Settings, TorrentRecord};
use transfer::{write_backup, write_torrent_files};

use crate::errors::{Answer, transfer_error};

const V1_ID_LENGTH: usize = 40;

pub fn export_backup(path: &Path, records: Vec<TorrentRecord>, settings: Option<&Settings>) -> Answer<ExportResult> {
    let (supported, unsupported): (Vec<_>, Vec<_>) = records.into_iter().partition(|record| record.id.len() == V1_ID_LENGTH);
    write_backup(path, &supported, settings).map_err(transfer_error)?;
    Ok(ExportResult { exported: supported.len() as u64, skipped: names(&unsupported) })
}

pub fn export_torrent_files(folder: &Path, records: Vec<TorrentRecord>) -> Answer<ExportResult> {
    let (complete, without_metadata): (Vec<_>, Vec<_>) = records.into_iter().partition(|record| !record.torrent_file.is_empty());
    let written = write_torrent_files(folder, &complete).map_err(transfer_error)?.written;
    Ok(ExportResult { exported: written, skipped: names(&without_metadata) })
}

fn names(records: &[TorrentRecord]) -> Vec<String> {
    records.iter().map(|record| record.name.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples::record;

    #[test]
    fn torrents_without_a_v1_id_are_listed_as_skipped() {
        let folder = tempfile::tempdir().unwrap();
        let second = TorrentRecord { id: "a".repeat(64), ..record("csak-v2", folder.path()) };
        let result = export_backup(&folder.path().join("a.tkbackup"), vec![record("minta", folder.path()), second], None).unwrap();
        assert_eq!(result, ExportResult { exported: 1, skipped: vec!["csak-v2".into()] });
    }

    #[test]
    fn magnets_without_metadata_are_listed_as_skipped() {
        let folder = tempfile::tempdir().unwrap();
        let magnet = TorrentRecord { torrent_file: Vec::new(), ..record("magnet", folder.path()) };
        let result = export_torrent_files(&folder.path().join("ki"), vec![record("minta", folder.path()), magnet]).unwrap();
        assert_eq!(result, ExportResult { exported: 1, skipped: vec!["magnet".into()] });
        assert!(folder.path().join("ki/minta.torrent").is_file());
    }
}
