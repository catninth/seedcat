use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use sha1::{Digest, Sha1};

use crate::bridge::{self, FileEntry};
use crate::error::Result;

const SAMPLES: usize = 8;
pub const HASH_BYTES: usize = 20;
const READ_BUFFER_BYTES: usize = 256 * 1024;

pub struct FileRange<'a> {
    pub file: &'a FileEntry,
    pub from: u64,
    pub to: u64,
}

pub fn file_ranges(files: &[FileEntry], start: u64, end: u64) -> impl Iterator<Item = FileRange<'_>> {
    files.iter().filter_map(move |file| {
        let from = start.max(file.offset as u64);
        let to = end.min((file.offset + file.size_bytes) as u64);
        (from < to).then_some(FileRange { file, from, to })
    })
}

pub fn content_bytes(files: &[FileEntry]) -> u64 {
    files.iter().map(|file| (file.offset + file.size_bytes) as u64).max().unwrap_or_default()
}

pub fn owned_data_is_intact(resume_data: &[u8], save_path: &Path) -> Result<bool> {
    let description = bridge::describe(resume_data)?;
    let pieces = bridge::read_pieces(resume_data)?;
    let owned: Vec<usize> = pieces.owned.iter().enumerate().filter_map(|(index, owned)| owned.then_some(index)).collect();
    if owned.is_empty() || pieces.sha1.len() != pieces.owned.len() * HASH_BYTES {
        return Ok(false);
    }
    let piece_bytes = description.piece_bytes as u64;
    let sizes_match = description.files.iter().filter(|file| !file.padding && file.size_bytes > 0).all(|file| {
        let first = file.offset as u64 / piece_bytes;
        let last = (file.offset + file.size_bytes - 1) as u64 / piece_bytes;
        let owns_whole_file = (first..=last).all(|piece| pieces.owned[piece as usize]);
        !owns_whole_file || save_path.join(&file.path).metadata().is_ok_and(|metadata| metadata.is_file() && metadata.len() == file.size_bytes as u64)
    });
    let content_bytes = content_bytes(&description.files);
    Ok(sizes_match
        && sample(&owned).into_iter().all(|piece| {
            let start = piece as u64 * piece_bytes;
            let end = (start + piece_bytes).min(content_bytes);
            hash_range(&description.files, save_path, start, end).is_ok_and(|hash| hash == pieces.sha1[piece * HASH_BYTES..][..HASH_BYTES])
        }))
}

fn sample(owned: &[usize]) -> Vec<usize> {
    let count = owned.len().min(SAMPLES);
    let mut chosen: Vec<_> = (0..count).map(|index| owned[if count > 1 { index * (owned.len() - 1) / (count - 1) } else { 0 }]).collect();
    chosen.dedup();
    chosen
}

fn hash_range(files: &[FileEntry], save_path: &Path, start: u64, end: u64) -> std::io::Result<Vec<u8>> {
    let mut hasher = Sha1::new();
    let mut buffer = vec![0; READ_BUFFER_BYTES];
    for FileRange { file, from, to } in file_ranges(files, start, end) {
        let mut source = if file.padding { None } else { Some(File::open(save_path.join(&file.path))?) };
        if let Some(source) = &mut source {
            source.seek(SeekFrom::Start(from - file.offset as u64))?;
        }
        let mut remaining = to - from;
        while remaining > 0 {
            let length = remaining.min(READ_BUFFER_BYTES as u64) as usize;
            match &mut source {
                Some(source) => source.read_exact(&mut buffer[..length])?,
                None => buffer[..length].fill(0),
            }
            hasher.update(&buffer[..length]);
            remaining -= length as u64;
        }
    }
    Ok(hasher.finalize().to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_cover_both_ends() {
        assert_eq!(sample(&[3]), [3]);
        assert_eq!(sample(&[1, 2, 5]), [1, 2, 5]);
        let owned: Vec<_> = (10..1000).collect();
        let chosen = sample(&owned);
        assert_eq!((chosen.len(), chosen[0], chosen[SAMPLES - 1]), (SAMPLES, 10, 999));
    }
}
