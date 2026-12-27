use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub struct RemovedTorrent {
    pub id: model::TorrentId,
    pub paths: Vec<PathBuf>,
}

pub struct DataFiles {
    pub save_path: PathBuf,
    pub files: Vec<PathBuf>,
}

pub fn path_key(path: &Path) -> String {
    path.to_string_lossy().replace('/', "\\").to_lowercase()
}

pub fn deletable_paths(data: &DataFiles, still_used: &HashSet<String>) -> Vec<PathBuf> {
    let own: Vec<&PathBuf> = data.files.iter().filter(|file| !still_used.contains(&path_key(file)) && file.is_file()).collect();
    let own_keys: HashSet<String> = own.iter().map(|file| path_key(file)).collect();
    let mut result: Vec<PathBuf> = Vec::new();
    let mut seen = HashSet::new();
    for file in own {
        let path = whole_folder(file, &data.save_path, &own_keys).unwrap_or_else(|| file.clone());
        if seen.insert(path_key(&path)) {
            result.push(path);
        }
    }
    result
}

fn whole_folder(file: &Path, save_path: &Path, own: &HashSet<String>) -> Option<PathBuf> {
    let mut components = file.strip_prefix(save_path).ok()?.components();
    let folder = save_path.join(components.next()?);
    components.next()?;
    contains_only(&folder, own).then_some(folder)
}

fn contains_only(folder: &Path, own: &HashSet<String>) -> bool {
    folder.read_dir().is_ok_and(|mut entries| {
        entries.all(|entry| {
            entry.is_ok_and(|entry| match entry.file_type() {
                Ok(kind) if kind.is_dir() => contains_only(&entry.path(), own),
                Ok(_) => own.contains(&path_key(&entry.path())),
                Err(_) => false,
            })
        })
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn data(root: &Path) -> DataFiles {
        fs::create_dir_all(root.join("minta/al")).unwrap();
        let files = vec![root.join("minta/a.bin"), root.join("minta/al/b.bin")];
        for file in &files {
            fs::write(file, b"x").unwrap();
        }
        DataFiles { save_path: root.to_path_buf(), files }
    }

    #[test]
    fn own_folder_is_returned_as_one_path() {
        let root = tempfile::tempdir().unwrap();
        let data = data(root.path());
        assert_eq!(deletable_paths(&data, &HashSet::new()), [root.path().join("minta")]);
    }

    #[test]
    fn foreign_and_shared_files_are_kept() {
        let root = tempfile::tempdir().unwrap();
        let data = data(root.path());
        fs::write(root.path().join("minta/sajat.txt"), b"x").unwrap();
        assert_eq!(deletable_paths(&data, &HashSet::new()), data.files);
        fs::remove_file(root.path().join("minta/sajat.txt")).unwrap();
        let shared = HashSet::from([path_key(&data.files[0])]);
        assert_eq!(deletable_paths(&data, &shared), [data.files[1].clone()]);
    }
}
