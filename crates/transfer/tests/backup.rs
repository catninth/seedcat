mod common;

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use common::*;
use model::{
    Encryption, FilePriority, Settings, Theme, TorrentPriority, TorrentRecord, Verification,
};
use serde_json::{Value, json};
use tempfile::TempDir;
use transfer::{ImportBundle, Torrent, TransferError, write_backup, write_torrent_files};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

fn settings() -> Settings {
    Settings {
        setup_completed: true,
        theme: Theme::Dark,
        palette: "nord".into(),
        start_with_windows: false,
        close_to_tray: true,
        download_path: "C:\\Letöltések".into(),
        incomplete_path: None,
        download_limit: None,
        upload_limit: Some(1000),
        schedule: None,
        listen_port: 50_000,
        port_mapping: false,
        encryption: Encryption::Preferred,
        dht: false,
        peer_exchange: false,
        local_discovery: false,
        active_downloads: Some(3),
        active_seeds: None,
        seed_ratio_goal: Some(1.5),
        seed_minutes_goal: None,
        associate_torrent_files: false,
        associate_magnet_links: false,
    }
}

fn record(folder: &Path, name: &str) -> TorrentRecord {
    let sample = multi(
        name.as_bytes(),
        &[(&[b"a.txt"], 3), (&["mélyebb".as_bytes(), b"b.txt"], 4)],
    );
    let data = folder.join("átnevezett");
    fs::create_dir_all(data.join("mélyebb")).unwrap();
    fs::write(data.join("a.txt"), [1; 3]).unwrap();
    fs::write(data.join("mélyebb\\b.txt"), [1; 4]).unwrap();
    TorrentRecord {
        id: Torrent::parse(&sample.bytes).ok().unwrap().id,
        name: name.into(),
        torrent_file: sample.bytes,
        resume_data: Some(vec![0, 255, 3]),
        save_path: folder.into(),
        renamed_files: BTreeMap::from([
            (0, PathBuf::from("átnevezett\\a.txt")),
            (1, folder.join("átnevezett\\mélyebb\\b.txt")),
        ]),
        file_priorities: vec![FilePriority::High, FilePriority::Low],
        trackers: vec![
            vec!["http://tracker.invalid/minta".into()],
            vec!["udp://masik.invalid".into()],
        ],
        priority: TorrentPriority::High,
        labels: vec!["egy".into(), "kettő".into()],
        downloaded_bytes: 7,
        uploaded_bytes: u64::MAX,
        active_seconds: 11,
        seeding_seconds: 10,
        added_at: 1_700_000_000,
        completed_at: Some(1_700_000_100),
        download_limit: Some(5),
        upload_limit: None,
        verification: Verification::SamplePieces,
    }
}

fn magnet_without_metadata(folder: &Path) -> TorrentRecord {
    TorrentRecord {
        id: "ab".repeat(20),
        torrent_file: Vec::new(),
        renamed_files: BTreeMap::new(),
        file_priorities: Vec::new(),
        completed_at: None,
        verification: Verification::FullCheck,
        ..record(folder, "magnet")
    }
}

fn unpack(path: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut archive = ZipArchive::new(File::open(path).unwrap()).unwrap();
    (0..archive.len())
        .map(|index| {
            let mut entry = archive.by_index(index).unwrap();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            (entry.name().unwrap().to_string(), bytes)
        })
        .collect()
}

fn pack(path: &Path, entries: &BTreeMap<String, Vec<u8>>) {
    let mut archive = ZipWriter::new(File::create(path).unwrap());
    for (name, bytes) in entries {
        archive
            .start_file(name.as_str(), SimpleFileOptions::default())
            .unwrap();
        archive.write_all(bytes).unwrap();
    }
    archive.finish().unwrap();
}

struct Saved {
    folder: TempDir,
    path: PathBuf,
    entries: BTreeMap<String, Vec<u8>>,
}

fn saved() -> Saved {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("minta.tkbackup");
    write_backup(&path, &[record(folder.path(), "minta")], Some(&settings())).unwrap();
    let entries = unpack(&path);
    Saved {
        folder,
        path,
        entries,
    }
}

impl Saved {
    fn error_after(
        &self,
        change: impl FnOnce(&mut BTreeMap<String, Vec<u8>>),
    ) -> Option<TransferError> {
        let mut entries = self.entries.clone();
        change(&mut entries);
        pack(&self.path, &entries);
        ImportBundle::from_backup(&self.path).err()
    }

    fn error_after_manifest(&self, change: impl FnOnce(&mut Value)) -> Option<TransferError> {
        self.error_after(|entries| {
            let mut manifest = serde_json::from_slice(&entries["manifest.json"]).unwrap();
            change(&mut manifest);
            entries.insert(
                "manifest.json".into(),
                serde_json::to_vec(&manifest).unwrap(),
            );
        })
    }

    fn entry_name(&self, prefix: &str) -> String {
        self.entries
            .keys()
            .find(|name| name.starts_with(prefix))
            .unwrap()
            .clone()
    }
}

#[test]
fn restored_records_equal_the_saved_ones() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("ékezetes mentés.tkbackup");
    let records = [
        record(folder.path(), "minta"),
        magnet_without_metadata(folder.path()),
    ];
    fs::write(&path, b"korabbi").unwrap();
    write_backup(&path, &records, Some(&settings())).unwrap();
    let bundle = ImportBundle::from_backup(&path).ok().unwrap();
    assert!(bundle.contains_settings());
    let selection = select_all(&bundle, Vec::new());
    assert!(selection.records == records);
    assert_eq!(
        (selection.settings, selection.failed),
        (Some(settings()), vec![])
    );

    write_backup(&path, &records, None).unwrap();
    assert!(
        !ImportBundle::from_backup(&path)
            .ok()
            .unwrap()
            .contains_settings()
    );
}

#[test]
fn a_backup_saved_before_palettes_restores_the_default_one() {
    let saved = saved();
    let error = saved.error_after_manifest(|manifest| {
        let stored = manifest["settings"].as_object_mut().unwrap();
        assert_eq!(stored.remove("palette"), Some("nord".into()));
    });
    assert!(error.is_none());
    let bundle = ImportBundle::from_backup(&saved.path).ok().unwrap();
    assert_eq!(
        select_all(&bundle, Vec::new()).settings,
        Some(Settings {
            palette: model::default_palette(),
            ..settings()
        })
    );
}

#[test]
fn failed_export_keeps_the_previous_backup() {
    let saved = saved();
    let before = fs::read(&saved.path).unwrap();
    let valid = record(saved.folder.path(), "minta");
    let invalid = [
        TorrentRecord {
            id: "../kilepes".into(),
            ..valid.clone()
        },
        TorrentRecord {
            id: "ab".repeat(20),
            ..valid.clone()
        },
        TorrentRecord {
            torrent_file: b"hibas".to_vec(),
            ..valid.clone()
        },
        TorrentRecord {
            save_path: "relativ".into(),
            ..valid.clone()
        },
    ];
    for record in invalid {
        assert!(write_backup(&saved.path, &[valid.clone(), record], None).is_err());
    }
    assert!(write_backup(&saved.path, &[valid.clone(), valid], None).is_err());
    assert_eq!(fs::read(&saved.path).unwrap(), before);
    assert_eq!(fs::read_dir(saved.folder.path()).unwrap().count(), 2);
}

#[test]
fn rejects_escaping_and_unknown_entries() {
    let saved = saved();
    for name in [
        "../kint.txt",
        "..\\kint.txt",
        "C:\\kint.txt",
        "/kint.txt",
        "torrents/../../kint.torrent",
        "torrents/",
        "egyeb.txt",
    ] {
        let error = saved.error_after(|entries| drop(entries.insert(name.into(), b"x".to_vec())));
        assert_eq!(error, Some(TransferError::UnsafeBackupEntry), "{name}");
    }
    let orphan = format!("torrents/{}.torrent", "cd".repeat(20));
    assert_eq!(
        saved.error_after(|entries| drop(entries.insert(orphan, vec![1]))),
        Some(TransferError::CorruptBackup)
    );
    for path in ["..\\kint", "relativ"] {
        let error = saved
            .error_after_manifest(|manifest| manifest["torrents"][0]["savePath"] = json!(path));
        assert_eq!(error, Some(TransferError::UnsafeBackupEntry));
    }
    for path in ["..\\kint", "C:\\a\\..\\b", "\\kint", "a:b"] {
        let error = saved.error_after_manifest(|manifest| {
            manifest["torrents"][0]["renamedFiles"]["0"] = json!(path)
        });
        assert_eq!(error, Some(TransferError::UnsafeBackupEntry), "{path}");
    }
}

#[test]
fn rejects_oversized_and_too_many_entries() {
    let saved = saved();
    let resume = saved.entry_name("resume/");
    let error =
        saved.error_after(|entries| drop(entries.insert(resume, vec![0; 32 * 1024 * 1024 + 1])));
    assert_eq!(error, Some(TransferError::BackupTooLarge));
    let error = saved.error_after(|entries| {
        entries.extend(
            (0..40_001).map(|number| (format!("torrents/{number:040x}.torrent"), Vec::new())),
        )
    });
    assert_eq!(error, Some(TransferError::BackupTooLarge));
}

#[test]
fn rejects_unknown_versions_and_changed_content() {
    let saved = saved();
    let error =
        saved.error_after_manifest(|manifest| *manifest = json!({ "version": 2, "ujMezo": [] }));
    assert_eq!(error, Some(TransferError::UnsupportedBackupVersion));
    for prefix in ["torrents/", "resume/"] {
        let name = saved.entry_name(prefix);
        assert_eq!(
            saved.error_after(|entries| entries.get_mut(&name).unwrap()[0] ^= 1),
            Some(TransferError::ChecksumMismatch)
        );
        assert_eq!(
            saved.error_after(|entries| drop(entries.remove(&name))),
            Some(TransferError::CorruptBackup)
        );
    }
    assert_eq!(
        saved.error_after(|entries| drop(entries.remove("manifest.json"))),
        Some(TransferError::CorruptBackup)
    );
    let error = saved.error_after_manifest(|manifest| {
        let first = manifest["torrents"][0].clone();
        manifest["torrents"].as_array_mut().unwrap().push(first);
    });
    assert_eq!(error, Some(TransferError::CorruptBackup));
}

#[test]
fn damaged_archives_never_restore_different_records() {
    let saved = saved();
    let expected = record(saved.folder.path(), "minta");
    let bytes = fs::read(&saved.path).unwrap();
    for index in 0..bytes.len() {
        let mut changed = bytes.clone();
        changed[index] ^= 0x55;
        fs::write(&saved.path, changed).unwrap();
        if let Ok(bundle) = ImportBundle::from_backup(&saved.path) {
            assert!(only_record(&bundle) == expected);
        }
    }
    for end in (0..bytes.len()).step_by(7) {
        fs::write(&saved.path, &bytes[..end]).unwrap();
        assert!(ImportBundle::from_backup(&saved.path).is_err());
    }
}

#[test]
fn torrent_files_get_valid_and_distinct_names() {
    let folder = TempDir::new().unwrap();
    let target = folder.path().join("ki\\ide");
    let original = record(folder.path(), "minta");
    let named = |name: &str| TorrentRecord {
        name: name.into(),
        trackers: Vec::new(),
        ..original.clone()
    };
    let long = "ő".repeat(400);
    let records = [
        named("Minta"),
        named("mINTA"),
        named("a/b:c?"),
        named("con"),
        named(&long),
        magnet_without_metadata(folder.path()),
    ];
    fs::create_dir_all(&target).unwrap();
    fs::write(target.join("minta (2).torrent"), b"sajat").unwrap();
    let result = write_torrent_files(&target, &records).unwrap();
    assert_eq!((result.written, result.without_metadata), (5, 1));
    let long_name = format!("{}.torrent", "ő".repeat(180));
    for name in [
        "Minta.torrent",
        "mINTA (3).torrent",
        "a_b_c_.torrent",
        "_con.torrent",
        &long_name,
    ] {
        assert_eq!(
            fs::read(target.join(name)).unwrap(),
            original.torrent_file,
            "{name}"
        );
    }
    assert_eq!(
        fs::read(target.join("minta (2).torrent")).unwrap(),
        b"sajat"
    );
    assert_eq!(fs::read_dir(&target).unwrap().count(), 6);
}

#[test]
fn torrent_files_carry_the_current_trackers() {
    let folder = TempDir::new().unwrap();
    let original = record(folder.path(), "minta");
    write_torrent_files(folder.path(), std::slice::from_ref(&original)).unwrap();
    let exported = Torrent::parse(&fs::read(folder.path().join("minta.torrent")).unwrap())
        .ok()
        .unwrap();
    assert_eq!(
        (exported.id, exported.trackers),
        (original.id, original.trackers)
    );
}
