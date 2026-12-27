use std::collections::BTreeMap;
use std::path::Path;

use model::{TorrentPriority, TorrentRecord, Verification};
use transfer::Torrent;
use transfer::bencode::{encode_bytes, encode_dict, encode_int};

pub fn record(name: &str, save_path: &Path) -> TorrentRecord {
    let info = encode_dict(&BTreeMap::from([
        (b"name".as_slice(), encode_bytes(name.as_bytes())),
        (b"piece length", encode_int(16_384)),
        (b"length", encode_int(1)),
        (b"pieces", encode_bytes(&[7; 20])),
    ]));
    let torrent_file = encode_dict(&BTreeMap::from([(b"info".as_slice(), info)]));
    TorrentRecord {
        id: Torrent::parse(&torrent_file).unwrap().id,
        name: name.to_owned(),
        torrent_file,
        resume_data: None,
        save_path: save_path.to_path_buf(),
        renamed_files: BTreeMap::new(),
        file_priorities: Vec::new(),
        trackers: Vec::new(),
        priority: TorrentPriority::Normal,
        labels: Vec::new(),
        downloaded_bytes: 0,
        uploaded_bytes: 0,
        active_seconds: 0,
        seeding_seconds: 0,
        added_at: 0,
        completed_at: None,
        download_limit: None,
        upload_limit: None,
        verification: Verification::FullCheck,
    }
}
