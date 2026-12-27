use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use engine::EngineError;
use model::{ImportFailure, ImportProblem, ImportRequest, ImportResult, ImportSource, PathReplacement, Settings, TorrentRecord, Verification};
use transfer::{ImportBundle, ImportSelection};

use crate::errors::{Answer, engine_error, transfer_error};
use crate::launch::has_extension;
use crate::paths::checked_path;

pub const BACKUP_EXTENSION: &str = "tkbackup";
const KEPT_PREVIEWS: usize = 2;

#[derive(Clone)]
pub struct OpenedImport {
    pub bundle: Arc<ImportBundle>,
    pub from_utorrent: bool,
}

#[derive(Default)]
pub struct ImportPreviews {
    opened: VecDeque<(String, OpenedImport)>,
    count: u64,
}

impl ImportPreviews {
    pub fn keep(&mut self, import: OpenedImport) -> String {
        self.count += 1;
        let token = format!("import-{}", self.count);
        self.opened.push_back((token.clone(), import));
        while self.opened.len() > KEPT_PREVIEWS {
            self.opened.pop_front();
        }
        token
    }

    pub fn find(&self, token: &str) -> Answer<OpenedImport> {
        let found = self.opened.iter().find(|(known, _)| known == token);
        found.map(|(_, import)| import.clone()).ok_or_else(|| "A beolvasott lista már nem érhető el, olvasd be újra.".to_owned())
    }

    pub fn discard(&mut self, token: &str) {
        self.opened.retain(|(known, _)| known != token);
    }
}

pub fn open_source(source: &ImportSource) -> Answer<OpenedImport> {
    let (bundle, from_utorrent) = match source {
        ImportSource::Utorrent { folder } => (ImportBundle::from_utorrent(folder.as_deref().map(checked_path).transpose()?.as_deref()), true),
        ImportSource::Backup { path } => (ImportBundle::from_backup(&checked_backup(path)?), false),
    };
    Ok(OpenedImport { bundle: Arc::new(bundle.map_err(transfer_error)?), from_utorrent })
}

pub fn checked_backup(path: &Path) -> Answer<PathBuf> {
    let path = checked_path(path)?;
    if has_extension(&path, BACKUP_EXTENSION) { Ok(path) } else { Err("A mentésfájl nevének .tkbackup végződésűnek kell lennie.".to_owned()) }
}

pub fn checked_replacements(replacements: Vec<PathReplacement>) -> Answer<Vec<PathReplacement>> {
    let complete = replacements.into_iter().filter(|replacement| !replacement.from.trim().is_empty() && !replacement.to.trim().is_empty());
    complete.map(|PathReplacement { from, to }| Ok(PathReplacement { from, to: checked_path(Path::new(&to))?.to_string_lossy().into_owned() })).collect()
}

pub fn import_selected(
    bundle: &ImportBundle,
    request: &ImportRequest,
    existing: &HashSet<String>,
    mut import: impl FnMut(&TorrentRecord) -> Result<(), EngineError>,
) -> Answer<(ImportResult, Option<Settings>)> {
    let ImportSelection { mut records, skipped, failed, settings } = bundle.select(request, existing);
    records.sort_by_key(|record| record.verification == Verification::FullCheck);
    let mut result = ImportResult { imported: 0, skipped, failed };
    for record in &records {
        match import(record) {
            Ok(()) => result.imported += 1,
            Err(EngineError::AlreadyAdded) => result.skipped += 1,
            Err(error @ (EngineError::Stopped | EngineError::Storage(_) | EngineError::StoredValue(_))) => return Err(engine_error(error)),
            Err(_) => result.failed.push(ImportFailure { name: record.name.clone(), problem: ImportProblem::Unreadable }),
        }
    }
    Ok((result, settings))
}

pub fn adopted_settings(current: &Settings, imported: Settings) -> Settings {
    let usable = |path: &Path| checked_path(path).ok().filter(|path| path.is_dir());
    Settings {
        setup_completed: current.setup_completed,
        start_with_windows: current.start_with_windows,
        associate_torrent_files: current.associate_torrent_files,
        associate_magnet_links: current.associate_magnet_links,
        download_path: usable(&imported.download_path).unwrap_or_else(|| current.download_path.clone()),
        incomplete_path: match &imported.incomplete_path {
            Some(path) => usable(path).or_else(|| current.incomplete_path.clone()),
            None => None,
        },
        ..imported
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::program::default_settings;
    use crate::samples::record;

    fn bundle(records: &[TorrentRecord]) -> OpenedImport {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("minta.tkbackup");
        transfer::write_backup(&path, records, None).unwrap();
        open_source(&ImportSource::Backup { path }).unwrap()
    }

    fn request(records: &[TorrentRecord]) -> ImportRequest {
        ImportRequest { token: String::new(), keys: records.iter().map(|record| record.id.clone()).collect(), path_replacements: Vec::new(), overwrite_existing: false, import_settings: false }
    }

    #[test]
    fn only_the_latest_previews_are_kept() {
        let mut previews = ImportPreviews::default();
        let tokens: Vec<_> = (0..3).map(|_| previews.keep(bundle(&[]))).collect();
        assert!(previews.find(&tokens[0]).is_err());
        assert!(previews.find(&tokens[1]).is_ok());
        previews.discard(&tokens[2]);
        assert!(previews.find(&tokens[2]).is_err());
    }

    #[test]
    fn one_failing_torrent_does_not_stop_the_others() {
        let folder = tempfile::tempdir().unwrap();
        let records = [record("egy", folder.path()), record("ketto", folder.path()), record("harom", folder.path())];
        let import = bundle(&records);
        let keys = import.bundle.items(&HashSet::new(), &[]).into_iter().map(|item| item.key).collect();
        let request = ImportRequest { keys, ..request(&records) };
        let (result, _) = import_selected(&import.bundle, &request, &HashSet::new(), |record| match record.name.as_str() {
            "egy" => Err(EngineError::InvalidPath),
            "ketto" => Err(EngineError::AlreadyAdded),
            _ => Ok(()),
        })
        .unwrap();
        assert_eq!((result.imported, result.skipped), (1, 1));
        assert_eq!(result.failed, [ImportFailure { name: "egy".into(), problem: ImportProblem::Unreadable }]);
        assert!(import_selected(&import.bundle, &request, &HashSet::new(), |_| Err(EngineError::Stopped)).is_err());
    }

    #[test]
    fn full_checks_start_after_the_quick_ones() {
        let folder = tempfile::tempdir().unwrap();
        let mut records = [record("egy", folder.path()), record("ketto", folder.path()), record("harom", folder.path())];
        records[0].verification = Verification::FullCheck;
        records[1].verification = Verification::SamplePieces;
        records[2].verification = Verification::SamplePieces;
        let import = bundle(&records);
        let keys = import.bundle.items(&HashSet::new(), &[]).into_iter().map(|item| item.key).collect();
        let mut order = Vec::new();
        import_selected(&import.bundle, &ImportRequest { keys, ..request(&records) }, &HashSet::new(), |record| {
            order.push(record.name.clone());
            Ok(())
        })
        .unwrap();
        assert_eq!(order, ["ketto", "harom", "egy"]);
    }

    #[test]
    fn imported_settings_keep_what_belongs_to_this_computer() {
        let folder = tempfile::tempdir().unwrap();
        let existing = folder.path().join("van");
        fs::create_dir(&existing).unwrap();
        let current = Settings { incomplete_path: Some(existing.clone()), ..default_settings(folder.path().to_path_buf()) };
        let imported = Settings {
            setup_completed: true,
            start_with_windows: true,
            associate_torrent_files: true,
            associate_magnet_links: true,
            listen_port: 50_000,
            download_path: folder.path().join("nincs"),
            incomplete_path: Some(folder.path().join("nincs")),
            ..current.clone()
        };
        assert_eq!(adopted_settings(&current, imported.clone()), Settings { listen_port: 50_000, ..current.clone() });
        assert_eq!(adopted_settings(&current, Settings { download_path: existing.clone(), ..imported }).download_path, existing);
    }

    #[test]
    fn half_filled_replacements_are_ignored_and_targets_checked() {
        let pair = |from: &str, to: &str| PathReplacement { from: from.into(), to: to.into() };
        assert_eq!(checked_replacements(vec![pair(r"D:\", ""), pair("", r"E:\"), pair(r"D:\", "E:/")]).unwrap(), [pair(r"D:\", r"E:\")]);
        assert!(checked_replacements(vec![pair(r"D:\", r"..\a")]).is_err());
    }
}
