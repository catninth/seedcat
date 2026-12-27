use std::fs::{self, File};
use std::io::{Read, Result, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};

use crate::bridge::FileEntry;

const NAME_PREFIX: &str = "~uTorrentPartFile_";
const BLOCK_BYTES: u64 = 64 * 1024;
const ENTRY_BYTES: u64 = 4;

pub struct PartFile {
    source: File,
    source_bytes: u64,
    torrent_bytes: u64,
    block_count: u64,
}

impl PartFile {
    pub fn open(path: &Path, torrent_bytes: u64) -> Option<Self> {
        let source = File::open(path).ok()?;
        let source_bytes = source.metadata().ok().filter(fs::Metadata::is_file)?.len();
        let block_count = torrent_bytes.div_ceil(BLOCK_BYTES);
        (source_bytes > block_count * ENTRY_BYTES).then_some(Self { source, source_bytes, torrent_bytes, block_count })
    }

    pub fn read(&mut self, mut offset: u64, mut target: &mut [u8]) -> Result<bool> {
        while !target.is_empty() {
            let Some(block) = self.locate(offset / BLOCK_BYTES)? else { return Ok(false) };
            let skipped = offset % BLOCK_BYTES;
            let length = (target.len() as u64).min(BLOCK_BYTES - skipped);
            if offset + length > self.torrent_bytes || block + skipped + length > self.source_bytes {
                return Ok(false);
            }
            let (part, rest) = target.split_at_mut(length as usize);
            self.source.seek(SeekFrom::Start(block + skipped))?;
            self.source.read_exact(part)?;
            target = rest;
            offset += length;
        }
        Ok(true)
    }

    fn locate(&mut self, block: u64) -> Result<Option<u64>> {
        if block >= self.block_count {
            return Ok(None);
        }
        let mut entry = [0; ENTRY_BYTES as usize];
        self.source.seek(SeekFrom::Start(block * ENTRY_BYTES))?;
        self.source.read_exact(&mut entry)?;
        let slot = u64::from(u32::from_le_bytes(entry));
        Ok((1..=self.block_count).contains(&slot).then(|| self.block_count * ENTRY_BYTES + (slot - 1) * BLOCK_BYTES))
    }
}

pub fn find(files: &[FileEntry], save_path: &Path) -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = files
        .iter()
        .filter(|file| !file.padding)
        .filter_map(|file| {
            let mut components = Path::new(&file.path).components();
            match (components.next(), components.next()) {
                (Some(Component::Normal(root)), Some(_)) => Some(save_path.join(root)),
                _ => None,
            }
        })
        .collect();
    folders.sort();
    folders.dedup();
    let has_expected_name = |path: &PathBuf| path.file_name().is_some_and(|name| name.to_string_lossy().starts_with(NAME_PREFIX));
    folders.iter().filter_map(|folder| fs::read_dir(folder).ok()).flatten().flatten().map(|entry| entry.path()).filter(has_expected_name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TORRENT_BYTES: u64 = 2 * BLOCK_BYTES + 100;

    fn part_file(entries: [u32; 3], blocks: &[u8]) -> (tempfile::TempDir, PathBuf) {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("part");
        fs::write(&path, [entries.map(u32::to_le_bytes).concat(), blocks.to_vec()].concat()).unwrap();
        (folder, path)
    }

    #[test]
    fn stored_blocks_are_found_in_any_order() {
        let blocks = [vec![7; BLOCK_BYTES as usize], vec![9; 100]].concat();
        let (_folder, path) = part_file([0, 1, 2], &blocks);
        let mut part = PartFile::open(&path, TORRENT_BYTES).unwrap();
        let mut data = [0; 110];
        assert!(part.read(2 * BLOCK_BYTES - 10, &mut data).unwrap());
        assert_eq!((data[..10].to_vec(), data[10..].to_vec()), (vec![7; 10], vec![9; 100]));
        assert!(!part.read(BLOCK_BYTES - 1, &mut data).unwrap());
        assert!(!part.read(TORRENT_BYTES - 10, &mut data).unwrap());
        assert!(!part.read(10 * BLOCK_BYTES, &mut data).unwrap());
    }

    #[test]
    fn impossible_locations_and_short_files_are_rejected() {
        let (_folder, path) = part_file([4, u32::MAX, 3], &[1; 50]);
        let mut part = PartFile::open(&path, TORRENT_BYTES).unwrap();
        for block in 0..3 {
            assert!(!part.read(block * BLOCK_BYTES, &mut [0; 10]).unwrap());
        }
        assert!(PartFile::open(&path, 100 * BLOCK_BYTES).is_none());
        assert!(PartFile::open(path.parent().unwrap(), TORRENT_BYTES).is_none());
    }
}
