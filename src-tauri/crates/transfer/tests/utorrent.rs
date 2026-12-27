mod common;

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use common::*;
use model::{
    FilePriority, ImportProblem, ImportRequest, PathReplacement, TorrentPriority, Verification,
};
use transfer::bencode::{encode_bytes, encode_int, encode_list};
use transfer::{ImportBundle, TransferError};

fn target(index: i64, path: &str) -> Vec<u8> {
    encode_list([encode_int(index), encode_bytes(path.as_bytes())])
}

#[test]
fn reads_every_supported_field() {
    let mut source = Source::new();
    let files: Vec<(Vec<&[u8]>, u64)> = [b"a", b"b", b"c", b"d", b"e", b"f", b"g"]
        .iter()
        .map(|name| (vec![name.as_slice()], 3))
        .collect();
    let files: Vec<(&[&[u8]], u64)> = files
        .iter()
        .map(|(path, length)| (path.as_slice(), *length))
        .collect();
    let torrent = multi("Minta csomag".as_bytes(), &files);
    for name in ["c", "d", "e", "f", "g"] {
        source.put_data(&format!("Minta csomag\\{name}"), 3);
    }
    let mut fields = completed();
    fields.extend([
        (b"prio".as_slice(), encode_bytes(&[0, 128, 1, 7, 8, 9, 15])),
        (b"uploaded", encode_int(5_000_000_000)),
        (b"downloaded", encode_int(21)),
        (b"runtime", encode_int(900)),
        (b"seedtime", encode_int(800)),
        (
            b"labels",
            encode_list([
                encode_bytes("címke".as_bytes()),
                encode_bytes(b""),
                encode_bytes(b"b"),
            ]),
        ),
        (
            b"trackers",
            encode_list([
                encode_bytes(b"http://egy.invalid/a"),
                encode_list([
                    encode_bytes(b"http://ketto.invalid/b"),
                    encode_bytes(b"udp://harom.invalid"),
                ]),
            ]),
        ),
        (b"have", encode_bytes(b"\x00\xff")),
    ]);
    source.add(
        "minta.torrent",
        &torrent,
        &source.data("Minta csomag"),
        fields,
    );
    let bundle = source.load();
    let listed = items(&bundle);
    assert_eq!(listed.len(), 1);
    assert_eq!(
        (
            listed[0].key.as_str(),
            listed[0].name.as_str(),
            listed[0].total_bytes
        ),
        ("minta.torrent", "Minta csomag", 21)
    );
    assert_eq!(
        (
            listed[0].uploaded_bytes,
            listed[0].seeding_seconds,
            listed[0].needs_full_check,
            listed[0].problem
        ),
        (5_000_000_000, 800, true, None)
    );

    let record = only_record(&bundle);
    use FilePriority::{High, Low, Normal, Skip};
    assert_eq!(
        record.file_priorities,
        [Skip, Skip, Low, Low, Normal, High, High]
    );
    assert_eq!(
        (
            record.uploaded_bytes,
            record.downloaded_bytes,
            record.active_seconds,
            record.seeding_seconds
        ),
        (5_000_000_000, 21, 900, 800)
    );
    assert_eq!(
        (record.added_at, record.completed_at),
        (1_700_000_000, Some(1_700_000_500))
    );
    assert_eq!(record.labels, ["címke", "b"]);
    assert_eq!(
        record.trackers,
        [
            vec!["http://egy.invalid/a"],
            vec!["http://ketto.invalid/b", "udp://harom.invalid"]
        ]
    );
    assert_eq!(record.save_path, source.data(""));
    assert!(record.renamed_files.is_empty() && record.resume_data.is_none());
    assert!(record.torrent_file == torrent.bytes);
    assert_eq!(
        (record.priority, record.verification),
        (TorrentPriority::Normal, Verification::FullCheck)
    );
}

#[test]
fn only_finished_torrents_without_skipped_files_use_samples() {
    let mut source = Source::new();
    source.put_data("kesz.bin", 4);
    source.put_data("folyamatban.bin", 2);
    source.add(
        "kesz.torrent",
        &single(b"kesz.bin", 4),
        &source.data("kesz.bin"),
        completed(),
    );
    source.add(
        "folyamatban.torrent",
        &single(b"folyamatban.bin", 4),
        &source.data("folyamatban.bin"),
        Fields::from([(b"completed_on".as_slice(), encode_int(0))]),
    );
    let records = select_all(&source.load(), Vec::new()).records;
    let verification: BTreeMap<_, _> = records
        .iter()
        .map(|record| (record.name.as_str(), record.verification))
        .collect();
    assert_eq!(
        verification,
        BTreeMap::from([
            ("folyamatban.bin", Verification::FullCheck),
            ("kesz.bin", Verification::SamplePieces)
        ])
    );
    assert_eq!(
        records[0].trackers,
        [["http://tracker.invalid/announce?key=minta"]]
    );
}

#[test]
fn maps_renamed_root_files_and_moved_targets() {
    let mut source = Source::new();
    source.put_data("Új gyökér\\mappa\\a.txt", 1);
    source.put_data("Új gyökér\\masik\\új b.txt", 2);
    source.put_data("elkulonitve\\c.txt", 3);
    let files: [(&[&[u8]], u64); 3] = [
        (&[b"mappa", b"a.txt"], 1),
        (&[b"b.txt"], 2),
        (&[b"c.txt"], 3),
    ];
    let outside = source.root.path().join("kulso.txt");
    fs::write(&outside, [1; 3]).unwrap();
    let mut fields = completed();
    fields.insert(
        b"targets",
        encode_list([
            target(1, "masik\\új b.txt"),
            target(2, outside.to_str().unwrap()),
        ]),
    );
    source.add(
        "minta.torrent",
        &multi(b"Eredeti", &files),
        &source.data("Új gyökér"),
        fields,
    );
    let record = only_record(&source.load());
    let expected = [
        (0, PathBuf::from("Új gyökér\\mappa\\a.txt")),
        (1, PathBuf::from("Új gyökér\\masik\\új b.txt")),
        (2, outside),
    ];
    assert_eq!(record.renamed_files, BTreeMap::from(expected));
    assert_eq!(record.verification, Verification::SamplePieces);
}

#[test]
fn maps_renamed_single_file() {
    let mut source = Source::new();
    source.put_data("átnevezett.bin", 4);
    source.add(
        "minta.torrent",
        &single(b"eredeti.bin", 4),
        &source.data("átnevezett.bin"),
        completed(),
    );
    let record = only_record(&source.load());
    assert_eq!(record.save_path, source.data(""));
    assert_eq!(
        record.renamed_files,
        BTreeMap::from([(0, PathBuf::from("átnevezett.bin"))])
    );
}

#[test]
fn keeps_names_the_engine_would_change() {
    let mut source = Source::new();
    let latin2 = b"\xe1rv\xedzt\xfbr\xf5.txt";
    let forbidden = b"mi ez?.txt";
    let files: [(&[&[u8]], u64); 3] = [(&[latin2], 1), (&[forbidden], 2), (&[b"sima.txt"], 3)];
    source.put_data("Csomag\\árvíztűrő.txt", 1);
    source.put_data("Csomag\\mi ez_.txt", 2);
    source.put_data("Csomag\\sima.txt", 3);
    source.add(
        "minta.torrent",
        &multi(b"Csomag", &files),
        &source.data("Csomag"),
        completed(),
    );
    let record = only_record(&source.load());
    let expected = [
        (0, PathBuf::from("Csomag\\árvíztűrő.txt")),
        (1, PathBuf::from("Csomag\\mi ez_.txt")),
    ];
    assert_eq!(record.renamed_files, BTreeMap::from(expected));
}

#[test]
fn reads_supplementary_characters_stored_as_surrogate_pairs() {
    let mut source = Source::new();
    source.put_data("minta 😀.bin", 4);
    let mut path = source.data("").to_str().unwrap().as_bytes().to_vec();
    path.extend_from_slice(b"minta \xed\xa0\xbd\xed\xb8\x80.bin");
    let mut fields = completed();
    fields.insert(b"path", encode_bytes(&path));
    let torrent = single("minta 😀.bin".as_bytes(), 4);
    source.add("minta.torrent", &torrent, Path::new(""), fields);
    let record = only_record(&source.load());
    assert_eq!(record.save_path, source.data(""));
    assert!(record.renamed_files.is_empty());
}

#[test]
fn handles_long_accented_paths() {
    let mut source = Source::new();
    let folder = "hosszú árvíztűrő mappanév ".repeat(6) + "vége";
    let name = "tükörfúrógép ".repeat(12) + ".bin";
    let relative = format!("{folder}\\{folder}\\{name}");
    source.put_data(&relative, 5);
    assert!(source.data(&relative).as_os_str().len() > 400);
    source.add(
        "minta.torrent",
        &single(name.as_bytes(), 5),
        &source.data(&relative),
        completed(),
    );
    let record = only_record(&source.load());
    assert_eq!(
        record.save_path,
        source.data(&format!("{folder}\\{folder}"))
    );
}

#[test]
fn reports_each_problem() {
    let mut source = Source::new();
    for name in [
        "jo",
        "rovid",
        "olvashatatlan",
        "hianyzo_torrent",
        "mas_torrent",
    ] {
        source.put_data(name, 4);
    }
    for (name, length) in [
        ("jo", 4),
        ("rovid", 5),
        ("hianyzo_adat", 4),
        ("olvashatatlan", 4),
        ("hianyzo_torrent", 4),
        ("mas_torrent", 4),
    ] {
        source.add(
            &format!("{name}.torrent"),
            &single(name.as_bytes(), length),
            &source.data(name),
            completed(),
        );
    }
    fs::write(source.client().join("olvashatatlan.torrent"), b"d4:info").unwrap();
    fs::remove_file(source.client().join("hianyzo_torrent.torrent")).unwrap();
    fs::write(
        source.client().join("mas_torrent.torrent"),
        single(b"egeszen mas", 4).bytes,
    )
    .unwrap();
    source.add(
        "kilepo.torrent",
        &single(b"kilepo", 4),
        Path::new("C:\\a\\..\\b"),
        completed(),
    );
    source.add(
        "celpont.torrent",
        &single(b"celpont", 4),
        &source.data("jo"),
        {
            let mut fields = completed();
            fields.insert(b"targets", encode_list([target(0, "..\\..\\jo")]));
            fields
        },
    );
    let bundle = source.load();
    let problems: BTreeMap<_, _> = items(&bundle)
        .into_iter()
        .map(|item| (item.name, item.problem))
        .collect();
    assert_eq!(problems["jo"], None);
    assert_eq!(problems["rovid"], Some(ImportProblem::SizeMismatch));
    assert_eq!(problems["hianyzo_adat"], Some(ImportProblem::MissingData));
    for name in ["olvashatatlan", "kilepo", "celpont"] {
        assert_eq!(problems[name], Some(ImportProblem::Unreadable), "{name}");
    }
    for name in ["hianyzo_torrent", "mas_torrent"] {
        assert_eq!(
            problems[name],
            Some(ImportProblem::MissingTorrent),
            "{name}"
        );
    }
    let selection = select_all(&bundle, Vec::new());
    assert_eq!(
        (
            selection.records.len(),
            selection.failed.len(),
            selection.skipped
        ),
        (1, 7, 0)
    );
}

#[test]
fn existing_torrents_are_skipped_unless_overwritten() {
    let mut source = Source::new();
    source.put_data("minta", 4);
    source.add(
        "minta.torrent",
        &single(b"minta", 4),
        &source.data("minta"),
        completed(),
    );
    let bundle = source.load();
    let existing = HashSet::from([only_record(&bundle).id]);
    assert_eq!(
        bundle.items(&existing, &[])[0].problem,
        Some(ImportProblem::AlreadyAdded)
    );
    let mut request = ImportRequest {
        token: String::new(),
        keys: vec!["minta.torrent".into()],
        path_replacements: Vec::new(),
        overwrite_existing: false,
        import_settings: false,
    };
    let selection = bundle.select(&request, &existing);
    assert_eq!((selection.records.len(), selection.skipped), (0, 1));
    request.overwrite_existing = true;
    assert_eq!(bundle.select(&request, &existing).records.len(), 1);
    request.keys.clear();
    assert_eq!(bundle.select(&request, &existing).records.len(), 0);
}

#[test]
fn path_replacement_finds_moved_data() {
    let mut source = Source::new();
    source.put_data("uj\\minta", 4);
    source.add(
        "minta.torrent",
        &single(b"minta", 4),
        &source.data("regi\\minta"),
        completed(),
    );
    let bundle = source.load();
    assert_eq!(items(&bundle)[0].problem, Some(ImportProblem::MissingData));
    let replacement = PathReplacement {
        from: source.data("REGI").to_str().unwrap().into(),
        to: source.data("uj").to_str().unwrap().into(),
    };
    let item = &bundle.items(&HashSet::new(), std::slice::from_ref(&replacement))[0];
    assert_eq!((item.problem, &item.save_path), (None, &source.data("uj")));
    assert_eq!(
        select_all(&bundle, vec![replacement]).records[0].save_path,
        source.data("uj")
    );
}

#[test]
fn files_outside_the_folder_are_flagged_until_a_replacement_brings_them_in() {
    let mut source = Source::new();
    source.put_data("minta\\a.txt", 1);
    let outside = source.root.path().join("kulso");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("b.txt"), [1; 2]).unwrap();
    let mut fields = completed();
    fields.insert(
        b"targets",
        encode_list([target(1, outside.join("b.txt").to_str().unwrap())]),
    );
    source.add(
        "minta.torrent",
        &multi(b"minta", &[(&[b"a.txt"], 1), (&[b"b.txt"], 2)]),
        &source.data("minta"),
        fields,
    );
    let bundle = source.load();
    let replacement = PathReplacement {
        from: outside.to_str().unwrap().into(),
        to: source.data("minta").to_str().unwrap().into(),
    };
    assert!(items(&bundle)[0].writes_outside_save_path);
    assert!(!bundle.items(&HashSet::new(), &[replacement])[0].writes_outside_save_path);
}

#[test]
fn unfinished_data_with_partial_suffix_is_found() {
    let mut source = Source::new();
    source.put_data("minta.bin.!ut", 2);
    let fields = Fields::from([(b"downloaded".as_slice(), encode_int(2))]);
    source.add(
        "minta.torrent",
        &single(b"minta.bin", 4),
        &source.data("minta.bin"),
        fields,
    );
    let record = only_record(&source.load());
    assert_eq!(
        record.renamed_files,
        BTreeMap::from([(0, PathBuf::from("minta.bin.!ut"))])
    );
}

#[test]
fn falls_back_to_the_previous_resume_file_and_never_writes() {
    let mut source = Source::new();
    source.put_data("minta", 4);
    source.add(
        "minta.torrent",
        &single(b"minta", 4),
        &source.data("minta"),
        completed(),
    );
    let client = source.client();
    assert_eq!(
        ImportBundle::from_utorrent(Some(&client)).err(),
        Some(TransferError::SourceNotFound)
    );
    fs::write(client.join("resume.dat"), &source.resume()[..40]).unwrap();
    assert_eq!(
        ImportBundle::from_utorrent(Some(&client)).err(),
        Some(TransferError::InvalidBencode)
    );
    fs::write(client.join("resume.dat.old"), source.resume()).unwrap();
    let snapshot = || -> Vec<_> {
        fs::read_dir(&client)
            .unwrap()
            .map(|file| file.unwrap())
            .map(|file| {
                (
                    file.file_name(),
                    fs::read(file.path()).unwrap(),
                    file.metadata().unwrap().modified().unwrap(),
                )
            })
            .collect()
    };
    let before = snapshot();
    let bundle = ImportBundle::from_utorrent(Some(&client)).ok().unwrap();
    only_record(&bundle);
    assert!(before == snapshot());
    fs::remove_file(client.join("resume.dat")).unwrap();
    assert!(ImportBundle::from_utorrent(Some(&client)).is_ok());
}
