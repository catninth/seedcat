use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use sha1::{Digest, Sha1};

use crate::bridge::{FileEntry, Pieces};
use crate::presence::{is_wanted, pieces_of};
use crate::utorrent_part_file::{self, PartFile};
use crate::verify::{FileRange, HASH_BYTES, content_bytes, file_ranges};
use crate::write_protection::remove_write_protection;

const RETRY_DELAYS: [Duration; 3] = [Duration::from_secs(5), Duration::from_secs(30), Duration::from_secs(120)];
const REST: Duration = Duration::from_secs(365 * 24 * 3600);

#[derive(Default)]
pub struct RecoverySchedule {
    attempts: usize,
    next: Option<Instant>,
}

impl RecoverySchedule {
    pub fn starting_at(now: Instant) -> Self {
        Self { attempts: 0, next: Some(now) }
    }

    pub fn is_due(&self, now: Instant) -> bool {
        self.next.is_some_and(|next| next <= now)
    }

    pub fn record_attempt(&mut self, now: Instant) {
        self.next = RETRY_DELAYS.get(self.attempts).map(|delay| now + *delay);
        self.attempts += 1;
    }

    pub fn hurry(&mut self, now: Instant) {
        self.next = self.next.map(|next| next.min(now));
    }

    pub fn rest(&mut self, now: Instant) {
        self.next = self.next.map(|_| now + REST);
    }

    pub fn finish(&mut self) {
        self.next = None;
    }
}

pub struct MissingPieces {
    files: Vec<FileEntry>,
    save_path: PathBuf,
    piece_bytes: u64,
    expected: Vec<(usize, Vec<u8>)>,
}

impl MissingPieces {
    pub fn beside_skipped_files(files: Vec<FileEntry>, pieces: &Pieces, piece_bytes: u64, save_path: PathBuf) -> Option<Self> {
        let count = pieces.owned.len();
        if pieces.sha1.len() != count * HASH_BYTES {
            return None;
        }
        let (mut wanted, mut skipped) = (vec![false; count], vec![false; count]);
        for file in files.iter().filter(|file| !file.padding && file.size_bytes > 0) {
            let touched = if is_wanted(file) { &mut wanted } else { &mut skipped };
            touched[pieces_of(file, piece_bytes)].fill(true);
        }
        let expected: Vec<_> = (0..count).filter(|piece| wanted[*piece] && skipped[*piece] && !pieces.owned[*piece]).map(|piece| (piece, pieces.sha1[piece * HASH_BYTES..][..HASH_BYTES].to_vec())).collect();
        (!expected.is_empty()).then_some(Self { files, save_path, piece_bytes, expected })
    }

    pub fn recover(&self, mut accept: impl FnMut(usize, Vec<u8>)) {
        let torrent_bytes = content_bytes(&self.files);
        let mut parts: Vec<_> = utorrent_part_file::find(&self.files, &self.save_path).iter().filter_map(|path| PartFile::open(path, torrent_bytes)).collect();
        for (piece, sha1) in &self.expected {
            let start = *piece as u64 * self.piece_bytes;
            let end = (start + self.piece_bytes).min(torrent_bytes);
            let found = parts.iter_mut().find_map(|part| self.assemble(part, start, end).filter(|data| Sha1::digest(data)[..] == sha1[..]));
            if let Some(data) = found.filter(|_| self.can_be_written(start, end)) {
                accept(*piece, data);
            }
        }
    }

    fn assemble(&self, part: &mut PartFile, start: u64, end: u64) -> Option<Vec<u8>> {
        let mut data = vec![0; (end - start) as usize];
        for FileRange { file, from, to } in file_ranges(&self.files, start, end).filter(|range| !range.file.padding) {
            let target = &mut data[(from - start) as usize..(to - start) as usize];
            if !is_wanted(file) && part.read(from, target).ok()? {
                continue;
            }
            let mut source = File::open(self.save_path.join(&file.path)).ok()?;
            source.seek(SeekFrom::Start(from - file.offset as u64)).ok()?;
            source.read_exact(target).ok()?;
        }
        Some(data)
    }

    fn can_be_written(&self, start: u64, end: u64) -> bool {
        file_ranges(&self.files, start, end).filter(|range| is_wanted(range.file)).all(|range| is_writable(&self.save_path.join(&range.file.path)))
    }
}

fn is_writable(path: &Path) -> bool {
    remove_write_protection(path);
    OpenOptions::new().write(true).open(path).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resting_schedule_wakes_only_when_hurried() {
        let now = Instant::now();
        let mut schedule = RecoverySchedule::starting_at(now);
        schedule.record_attempt(now);
        schedule.rest(now);
        assert!(!schedule.is_due(now + Duration::from_secs(3600)));
        schedule.hurry(now);
        assert!(schedule.is_due(now));
    }

    #[test]
    fn attempts_run_out() {
        let mut now = Instant::now();
        let mut schedule = RecoverySchedule::starting_at(now);
        let mut attempts = 0;
        while schedule.is_due(now) {
            schedule.record_attempt(now);
            assert!(!schedule.is_due(now));
            attempts += 1;
            now += Duration::from_secs(120);
        }
        schedule.hurry(now);
        assert!(!schedule.is_due(now + Duration::from_secs(3600)));
        assert_eq!(attempts, RETRY_DELAYS.len() + 1);
    }
}
