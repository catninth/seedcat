use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use model::{
    FilePriority, ImportFailure, ImportItem, ImportProblem, ImportRequest, PathReplacement,
    Settings, TorrentId, TorrentRecord, Verification,
};

use crate::TransferError;
use crate::torrent::Torrent;
use crate::{backup, utorrent};

const UTORRENT_PARTIAL_SUFFIX: &str = ".!ut";

pub(crate) struct ImportEntry {
    pub key: String,
    pub name: String,
    pub save_path: PathBuf,
    pub uploaded_bytes: u64,
    pub seeding_seconds: u64,
    pub content: Result<ImportContent, ImportProblem>,
}

pub(crate) struct ImportContent {
    pub record: TorrentRecord,
    pub torrent: Option<Torrent>,
}

pub struct ImportBundle {
    pub(crate) entries: Vec<ImportEntry>,
    pub(crate) settings: Option<Settings>,
}

pub struct ImportSelection {
    pub records: Vec<TorrentRecord>,
    pub skipped: u64,
    pub failed: Vec<ImportFailure>,
    pub settings: Option<Settings>,
}

impl ImportBundle {
    pub fn from_utorrent(folder: Option<&Path>) -> Result<Self, TransferError> {
        utorrent::read(folder)
    }

    pub fn from_backup(path: &Path) -> Result<Self, TransferError> {
        backup::read(path)
    }

    pub fn contains_settings(&self) -> bool {
        self.settings.is_some()
    }

    pub fn items(
        &self,
        existing: &HashSet<TorrentId>,
        replacements: &[PathReplacement],
    ) -> Vec<ImportItem> {
        self.entries
            .iter()
            .map(|entry| {
                let content = entry.content.as_ref();
                let save_path = replace_path(&entry.save_path, replacements);
                let problem = match content {
                    Err(problem) => Some(*problem),
                    Ok(content) if existing.contains(&content.record.id) => {
                        Some(ImportProblem::AlreadyAdded)
                    }
                    Ok(content) => content.relocated(replacements).err(),
                };
                ImportItem {
                    key: entry.key.clone(),
                    name: entry.name.clone(),
                    total_bytes: content
                        .ok()
                        .and_then(|content| content.torrent.as_ref())
                        .map_or(0, |torrent| torrent.total_bytes),
                    uploaded_bytes: entry.uploaded_bytes,
                    seeding_seconds: entry.seeding_seconds,
                    needs_full_check: content.is_ok_and(|content| {
                        content.record.verification == Verification::FullCheck
                    }),
                    writes_outside_save_path: content.is_ok_and(|content| {
                        content.record.renamed_files.values().any(|path| {
                            path.is_absolute()
                                && !replace_path(path, replacements).starts_with(&save_path)
                        })
                    }),
                    save_path,
                    problem,
                }
            })
            .collect()
    }

    pub fn select(
        &self,
        request: &ImportRequest,
        existing: &HashSet<TorrentId>,
    ) -> ImportSelection {
        let requested: HashSet<&str> = request.keys.iter().map(String::as_str).collect();
        let mut selection = ImportSelection {
            records: Vec::new(),
            skipped: 0,
            failed: Vec::new(),
            settings: self.settings.clone().filter(|_| request.import_settings),
        };
        let mut selected = HashSet::new();
        for entry in self
            .entries
            .iter()
            .filter(|entry| requested.contains(entry.key.as_str()))
        {
            let result = match &entry.content {
                Err(problem) => Err(*problem),
                Ok(content) => {
                    let id = &content.record.id;
                    if (existing.contains(id) && !request.overwrite_existing)
                        || !selected.insert(id)
                    {
                        selection.skipped += 1;
                        continue;
                    }
                    content.relocated(&request.path_replacements)
                }
            };
            match result {
                Ok(record) => selection.records.push(record),
                Err(problem) => selection.failed.push(ImportFailure {
                    name: entry.name.clone(),
                    problem,
                }),
            }
        }
        selection
    }
}

impl ImportContent {
    fn relocated(&self, replacements: &[PathReplacement]) -> Result<TorrentRecord, ImportProblem> {
        let mut record = self.record.clone();
        record.save_path = replace_path(&record.save_path, replacements);
        for path in record
            .renamed_files
            .values_mut()
            .filter(|path| path.is_absolute())
        {
            *path = replace_path(path, replacements);
        }
        if let Some(torrent) = &self.torrent {
            let partial_files = check_data(&record, torrent)?;
            record.renamed_files.extend(partial_files);
        }
        Ok(record)
    }
}

fn check_data(
    record: &TorrentRecord,
    torrent: &Torrent,
) -> Result<BTreeMap<u32, PathBuf>, ImportProblem> {
    let complete = record.completed_at.is_some();
    let mut partial_files = BTreeMap::new();
    let mut expected = 0;
    let mut found = 0;
    for (index, file) in (0u32..).zip(&torrent.files) {
        let skipped = record.file_priorities.get(index as usize) == Some(&FilePriority::Skip);
        if skipped || file.padding || file.size_bytes == 0 {
            continue;
        }
        expected += 1;
        let relative = record.renamed_files.get(&index).unwrap_or(&file.path);
        let mut size = file_size(&record.save_path.join(relative));
        if size.is_none() && !complete {
            let mut partial = relative.clone().into_os_string();
            partial.push(UTORRENT_PARTIAL_SUFFIX);
            size = file_size(&record.save_path.join(&partial));
            if size.is_some() {
                partial_files.insert(index, partial.into());
            }
        }
        match size {
            None if complete => return Err(ImportProblem::MissingData),
            None => {}
            Some(size) if size > file.size_bytes || (complete && size != file.size_bytes) => {
                return Err(ImportProblem::SizeMismatch);
            }
            Some(_) => found += 1,
        }
    }
    if expected > 0 && found == 0 && record.downloaded_bytes > 0 {
        return Err(ImportProblem::MissingData);
    }
    Ok(partial_files)
}

fn file_size(path: &Path) -> Option<u64> {
    fs::metadata(path)
        .ok()
        .filter(fs::Metadata::is_file)
        .map(|metadata| metadata.len())
}

fn replace_path(path: &Path, replacements: &[PathReplacement]) -> PathBuf {
    let Some(text) = path.to_str() else {
        return path.into();
    };
    replacements
        .iter()
        .filter_map(|replacement| {
            Some((replacement.from.len(), replace_prefix(text, replacement)?))
        })
        .max_by_key(|(length, _)| *length)
        .map_or_else(|| path.into(), |(_, replaced)| replaced.into())
}

fn replace_prefix(path: &str, replacement: &PathReplacement) -> Option<String> {
    let from = replacement.from.trim().trim_end_matches(['\\', '/']);
    let to = replacement.to.trim().trim_end_matches(['\\', '/']);
    if from.is_empty() || to.is_empty() {
        return None;
    }
    let mut rest = path.chars();
    for expected in from.chars() {
        if !same_character(rest.next()?, expected) {
            return None;
        }
    }
    let rest = rest.as_str();
    if !rest.is_empty() && !rest.starts_with(['\\', '/']) {
        return None;
    }
    Some(if rest.is_empty() && to.ends_with(':') {
        format!("{to}\\")
    } else {
        format!("{to}{rest}")
    })
}

fn same_character(left: char, right: char) -> bool {
    let separator = |character| matches!(character, '\\' | '/');
    (separator(left) && separator(right)) || left.to_lowercase().eq(right.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn replaced(path: &str, pairs: &[(&str, &str)]) -> String {
        let replacements: Vec<_> = pairs
            .iter()
            .map(|(from, to)| PathReplacement {
                from: (*from).into(),
                to: (*to).into(),
            })
            .collect();
        replace_path(Path::new(path), &replacements)
            .to_str()
            .unwrap()
            .into()
    }

    #[test]
    fn replaces_whole_path_components_only() {
        assert_eq!(
            replaced("D:\\Őrület\\a", &[("d:/őRÜLET/", "E:\\új")]),
            "E:\\új\\a"
        );
        assert_eq!(
            replaced("D:\\Filmek2\\a", &[("D:\\Filmek", "E:\\x")]),
            "D:\\Filmek2\\a"
        );
        assert_eq!(
            replaced("D:\\a", &[("D:", "E:"), ("D:\\a", "F:\\b")]),
            "F:\\b"
        );
        assert_eq!(replaced("D:\\a", &[("D:\\a", "E:\\")]), "E:\\");
        assert_eq!(
            replaced("D:\\a", &[("D:\\", "E:\\"), ("E:\\", "F:\\")]),
            "E:\\a"
        );
        assert_eq!(replaced("D:\\a", &[("", "E:\\"), ("D:\\", " ")]), "D:\\a");
    }
}
