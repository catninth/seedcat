#![allow(dead_code)]

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use model::{ImportItem, ImportRequest, PathReplacement, TorrentRecord};
use sha1::{Digest, Sha1};
use tempfile::TempDir;
use transfer::bencode::{encode_bytes, encode_dict, encode_int, encode_list};
use transfer::{ImportBundle, ImportSelection};

pub type Fields = BTreeMap<&'static [u8], Vec<u8>>;

pub struct Sample {
    pub bytes: Vec<u8>,
    pub id: Vec<u8>,
}

pub fn sample(info: Fields, extra: Fields) -> Sample {
    let info = encode_dict(&info);
    let id = Sha1::digest(&info).to_vec();
    let mut root = extra;
    root.insert(b"info", info);
    root.entry(b"announce")
        .or_insert_with(|| encode_bytes(b"http://tracker.invalid/announce?key=minta"));
    Sample {
        bytes: encode_dict(&root),
        id,
    }
}

pub fn info(name: &[u8], total: u64) -> Fields {
    BTreeMap::from([
        (b"name".as_slice(), encode_bytes(name)),
        (b"piece length", encode_int(16_384)),
        (
            b"pieces",
            encode_bytes(&vec![7; total.div_ceil(16_384) as usize * 20]),
        ),
        (b"private", encode_int(1)),
    ])
}

pub fn single(name: &[u8], length: u64) -> Sample {
    let mut fields = info(name, length);
    fields.insert(b"length", encode_int(length as i64));
    sample(fields, Fields::new())
}

pub fn multi(name: &[u8], files: &[(&[&[u8]], u64)]) -> Sample {
    let mut fields = info(name, files.iter().map(|(_, length)| length).sum());
    let files = files.iter().map(|(path, length)| {
        encode_dict(&BTreeMap::from([
            (b"length".as_slice(), encode_int(*length as i64)),
            (
                b"path",
                encode_list(path.iter().map(|part| encode_bytes(part))),
            ),
        ]))
    });
    fields.insert(b"files", encode_list(files));
    sample(fields, Fields::new())
}

pub struct Source {
    pub root: TempDir,
    entries: BTreeMap<Vec<u8>, Vec<u8>>,
}

impl Source {
    pub fn new() -> Self {
        let root = TempDir::new().unwrap();
        fs::create_dir_all(root.path().join("client")).unwrap();
        fs::create_dir_all(root.path().join("data")).unwrap();
        Self {
            root,
            entries: BTreeMap::from([
                (b".fileguard".to_vec(), encode_bytes(b"minta")),
                (b"rec".to_vec(), encode_dict(&BTreeMap::new())),
            ]),
        }
    }

    pub fn client(&self) -> PathBuf {
        self.root.path().join("client")
    }

    pub fn data(&self, relative: &str) -> PathBuf {
        self.root.path().join("data").join(relative)
    }

    pub fn put_data(&self, relative: &str, length: u64) {
        let path = self.data(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![1; length as usize]).unwrap();
    }

    pub fn add(&mut self, key: &str, sample: &Sample, path: &Path, mut fields: Fields) {
        fs::write(self.client().join(key), &sample.bytes).unwrap();
        fields.insert(b"info", encode_bytes(&sample.id));
        fields
            .entry(b"path")
            .or_insert_with(|| encode_bytes(path.to_str().unwrap().as_bytes()));
        self.entries
            .insert(key.as_bytes().to_vec(), encode_dict(&fields));
    }

    pub fn resume(&self) -> Vec<u8> {
        encode_dict(
            &self
                .entries
                .iter()
                .map(|(key, value)| (key.as_slice(), value.clone()))
                .collect(),
        )
    }

    pub fn load(&self) -> ImportBundle {
        fs::write(self.client().join("resume.dat"), self.resume()).unwrap();
        ImportBundle::from_utorrent(Some(&self.client()))
            .ok()
            .unwrap()
    }
}

pub fn completed() -> Fields {
    BTreeMap::from([
        (b"completed_on".as_slice(), encode_int(1_700_000_500)),
        (b"added_on", encode_int(1_700_000_000)),
    ])
}

pub fn items(bundle: &ImportBundle) -> Vec<ImportItem> {
    bundle.items(&HashSet::new(), &[])
}

pub fn select_all(bundle: &ImportBundle, replacements: Vec<PathReplacement>) -> ImportSelection {
    let request = ImportRequest {
        token: String::new(),
        keys: items(bundle).into_iter().map(|item| item.key).collect(),
        path_replacements: replacements,
        overwrite_existing: false,
        import_settings: true,
    };
    bundle.select(&request, &HashSet::new())
}

pub fn only_record(bundle: &ImportBundle) -> TorrentRecord {
    let mut selection = select_all(bundle, Vec::new());
    assert_eq!(selection.failed, []);
    assert_eq!(selection.records.len(), 1);
    selection.records.remove(0)
}
