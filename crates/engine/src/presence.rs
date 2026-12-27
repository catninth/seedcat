use std::collections::{BTreeMap, BTreeSet};
use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;

use crate::bridge::{self, FileEntry, Pieces};

const METADATA_ONLY: u32 = 0;

pub type SeenFiles = BTreeMap<u32, u64>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Damage {
    pub absent: BTreeSet<u32>,
    pub short: BTreeSet<u32>,
}

impl Damage {
    pub fn is_empty(&self) -> bool {
        self.absent.is_empty() && self.short.is_empty()
    }

    pub fn persists_in(&self, later: &Self) -> bool {
        !self.absent.is_disjoint(&later.absent) || !self.short.is_disjoint(&later.short)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Presence {
    Intact,
    Unconfirmed(Damage),
    Lost,
}

impl From<Damage> for Presence {
    fn from(damage: Damage) -> Self {
        if damage.is_empty() { Self::Intact } else { Self::Unconfirmed(damage) }
    }
}

pub fn observe_download(files: &[FileEntry], save_path: &Path, seen: &mut SeenFiles) -> Presence {
    let mut absent = BTreeSet::new();
    for file in files.iter().filter(|file| is_wanted(file)) {
        let current = OpenOptions::new().access_mode(METADATA_ONLY).open(save_path.join(&file.path)).ok().map(|opened| bridge::file_index(opened.as_raw_handle() as usize));
        match (current, seen.get(&file.index)) {
            (Some(current), Some(known)) if current != *known => return Presence::Lost,
            (Some(current), None) => drop(seen.insert(file.index, current)),
            (None, Some(_)) => return Presence::Lost,
            (None, None) if file.completed_bytes > 0 => drop(absent.insert(file.index)),
            _ => {}
        }
    }
    Damage { absent, ..Damage::default() }.into()
}

pub fn absent_files(files: &[FileEntry], save_path: &Path) -> BTreeSet<u32> {
    files.iter().filter(|file| is_wanted(file) && file.completed_bytes > 0 && !save_path.join(&file.path).exists()).map(|file| file.index).collect()
}

pub fn damaged_files(files: &[FileEntry], save_path: &Path) -> Damage {
    let is_short = |file: &&FileEntry| file.completed_bytes == file.size_bytes && save_path.join(&file.path).metadata().is_ok_and(|found| found.len() < file.size_bytes as u64);
    Damage { absent: absent_files(files, save_path), short: files.iter().filter(|file| is_wanted(file)).filter(is_short).map(|file| file.index).collect() }
}

pub fn mark_owned(files: &mut [FileEntry], piece_bytes: u64, owned: &[bool]) {
    for file in files.iter_mut().filter(|file| file.size_bytes > 0) {
        file.completed_bytes = i64::from(owned[pieces_of(file, piece_bytes)].contains(&true));
    }
}

pub fn lost_pieces(before: &Pieces, now: &Pieces, files: &[FileEntry], piece_bytes: u64) -> bool {
    let mut lost: Vec<bool> = before.owned.iter().zip(&now.owned).map(|(before, now)| *before && !now).collect();
    for file in files.iter().filter(|file| file.size_bytes > 0 && !file.padding && file.priority == 0) {
        lost[pieces_of(file, piece_bytes)].fill(false);
    }
    lost.contains(&true)
}

pub fn is_wanted(file: &FileEntry) -> bool {
    !file.padding && file.size_bytes > 0 && file.priority > 0
}

pub fn pieces_of(file: &FileEntry, piece_bytes: u64) -> std::ops::RangeInclusive<usize> {
    let start = file.offset as u64;
    let last_byte = start + file.size_bytes as u64 - 1;
    (start / piece_bytes) as usize..=(last_byte / piece_bytes) as usize
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn file(index: u32, offset: i64, priority: u8) -> FileEntry {
        FileEntry { index, path: format!("{index}.bin"), offset, size_bytes: 25, completed_bytes: 1, priority, padding: false }
    }

    #[test]
    fn a_recreated_file_is_not_the_downloaded_one() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("0.bin");
        let mut seen = SeenFiles::new();
        assert_eq!(observe_download(&[file(0, 0, 4)], folder.path(), &mut seen), Presence::Unconfirmed(Damage { absent: BTreeSet::from([0]), ..Damage::default() }));
        fs::write(&path, b"a").unwrap();
        assert_eq!(observe_download(&[file(0, 0, 4)], folder.path(), &mut seen), Presence::Intact);
        fs::write(&path, b"ab").unwrap();
        assert_eq!(observe_download(&[file(0, 0, 4)], folder.path(), &mut seen), Presence::Intact);
        let original = fs::File::open(&path).unwrap();
        fs::remove_file(&path).unwrap();
        assert_eq!(observe_download(&[file(0, 0, 4)], folder.path(), &mut seen), Presence::Lost);
        fs::write(&path, b"ab").unwrap();
        assert_eq!(observe_download(&[file(0, 0, 4)], folder.path(), &mut seen), Presence::Lost);
        drop(original);
    }

    #[test]
    fn a_file_that_appeared_but_is_still_being_written_is_not_damaged() {
        let folder = tempfile::tempdir().unwrap();
        let files = [FileEntry { completed_bytes: 25, ..file(0, 0, 4) }];
        let before = damaged_files(&files, folder.path());
        assert!(before.persists_in(&damaged_files(&files, folder.path())));
        fs::write(folder.path().join("0.bin"), b"a").unwrap();
        let started = damaged_files(&files, folder.path());
        assert!(!started.is_empty() && !before.persists_in(&started) && started.persists_in(&started));
    }

    #[test]
    fn pieces_shared_with_a_skipped_file_may_be_lost() {
        let pieces = |owned: [bool; 5]| Pieces { sha1: Vec::new(), owned: owned.to_vec() };
        let files = [file(0, 0, 4), file(1, 25, 0)];
        let before = pieces([true; 5]);
        assert!(!lost_pieces(&before, &pieces([true, true, false, false, false]), &files, 10));
        assert!(lost_pieces(&before, &pieces([true, false, true, true, true]), &files, 10));
        assert!(!lost_pieces(&pieces([false; 5]), &pieces([false; 5]), &files, 10));
    }
}
