use std::collections::BTreeMap;
use std::path::PathBuf;

use encoding_rs::{Encoding, WINDOWS_1250};
use model::TorrentId;
use sha1::{Digest, Sha1};

use crate::TransferError;
use crate::bencode::{Dict, Node, decode, encode_bytes, encode_dict, encode_list};
use crate::names::windows_file_name;

const LONGEST_NAME_KEPT_BY_ENGINE: usize = 200;

pub struct TorrentFileEntry {
    pub path: PathBuf,
    pub size_bytes: u64,
    pub padding: bool,
    pub needs_explicit_path: bool,
}

pub struct Torrent {
    pub id: TorrentId,
    pub name: String,
    pub single_file: bool,
    pub files: Vec<TorrentFileEntry>,
    pub total_bytes: u64,
    pub trackers: Vec<Vec<String>>,
}

impl Torrent {
    pub fn parse(bytes: &[u8]) -> Result<Self, TransferError> {
        let root = decode(bytes)?;
        let root = root.as_dict().ok_or(TransferError::InvalidTorrent)?;
        let info_node = root
            .get(b"info".as_slice())
            .ok_or(TransferError::InvalidTorrent)?;
        let info = info_node.as_dict().ok_or(TransferError::InvalidTorrent)?;
        let encoding = declared_encoding(root);
        let name = text_field(info, b"name.utf-8", b"name", encoding)
            .ok_or(TransferError::InvalidTorrent)?;
        let files = match info.get(b"files".as_slice()) {
            Some(files) => files
                .as_list()
                .filter(|files| !files.is_empty())
                .ok_or(TransferError::InvalidTorrent)?
                .iter()
                .map(|file| listed_file(file, &name, encoding))
                .collect::<Result<Vec<_>, _>>()?,
            None => vec![entry(std::slice::from_ref(&name), info)?],
        };
        let total_bytes = files
            .iter()
            .try_fold(0u64, |total, file| total.checked_add(file.size_bytes))
            .ok_or(TransferError::InvalidTorrent)?;
        check_pieces(info, total_bytes)?;
        Ok(Self {
            id: hex(&Sha1::digest(info_node.raw)),
            name: name.text,
            single_file: !info.contains_key(b"files".as_slice()),
            files,
            total_bytes,
            trackers: trackers(root),
        })
    }
}

pub fn with_trackers(bytes: &[u8], trackers: &[Vec<String>]) -> Result<Vec<u8>, TransferError> {
    let root = decode(bytes)?;
    let root = root.as_dict().ok_or(TransferError::InvalidTorrent)?;
    let mut entries: BTreeMap<&[u8], Vec<u8>> = root
        .iter()
        .map(|(key, node)| (*key, node.raw.to_vec()))
        .collect();
    if let Some(first) = trackers.iter().flatten().next() {
        entries.insert(b"announce", encode_bytes(first.as_bytes()));
    }
    let tiers = trackers
        .iter()
        .map(|tier| encode_list(tier.iter().map(|url| encode_bytes(url.as_bytes()))));
    entries.insert(b"announce-list", encode_list(tiers));
    Ok(encode_dict(&entries))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn decode_text(bytes: &[u8], encoding: &'static Encoding) -> String {
    std::str::from_utf8(bytes)
        .map(str::to_owned)
        .ok()
        .or_else(|| decode_cesu8(bytes))
        .unwrap_or_else(|| encoding.decode_without_bom_handling(bytes).0.into_owned())
}

fn decode_cesu8(bytes: &[u8]) -> Option<String> {
    let mut output = Vec::with_capacity(bytes.len());
    let mut rest = bytes;
    while let Some((&first, tail)) = rest.split_first() {
        if let [
            0xed,
            high @ 0xa0..=0xaf,
            a @ 0x80..=0xbf,
            0xed,
            low @ 0xb0..=0xbf,
            b @ 0x80..=0xbf,
            tail @ ..,
        ] = rest
        {
            let unit = |second: u8, third: u8| {
                0xd000 | u16::from(second & 0x3f) << 6 | u16::from(third & 0x3f)
            };
            let character = char::decode_utf16([unit(*high, *a), unit(*low, *b)])
                .next()?
                .ok()?;
            output.extend_from_slice(character.encode_utf8(&mut [0; 4]).as_bytes());
            rest = tail;
        } else {
            output.push(first);
            rest = tail;
        }
    }
    String::from_utf8(output).ok()
}

pub fn tracker_tiers(node: &Node) -> Vec<Vec<String>> {
    let text = |node: &Node| {
        node.as_bytes()
            .map(|url| decode_text(url, WINDOWS_1250).trim().to_owned())
            .filter(|url| !url.is_empty())
    };
    node.as_list()
        .unwrap_or_default()
        .iter()
        .map(|tier| match tier.as_list() {
            Some(urls) => urls.iter().filter_map(text).collect(),
            None => text(tier).into_iter().collect::<Vec<_>>(),
        })
        .filter(|tier| !tier.is_empty())
        .collect()
}

struct Text {
    text: String,
    utf8: bool,
}

fn declared_encoding(root: &Dict) -> &'static Encoding {
    let label = root
        .get(b"encoding".as_slice())
        .and_then(Node::as_bytes)
        .and_then(Encoding::for_label);
    let codepage = root
        .get(b"codepage".as_slice())
        .and_then(Node::as_int)
        .and_then(|codepage| match codepage {
            932 => Encoding::for_label(b"shift_jis"),
            936 => Encoding::for_label(b"gbk"),
            949 => Encoding::for_label(b"euc-kr"),
            950 => Encoding::for_label(b"big5"),
            _ => Encoding::for_label(format!("windows-{codepage}").as_bytes()),
        });
    label
        .filter(|encoding| *encoding != encoding_rs::UTF_8)
        .or(codepage)
        .unwrap_or(WINDOWS_1250)
}

fn text_field(
    dict: &Dict,
    utf8_key: &[u8],
    key: &[u8],
    encoding: &'static Encoding,
) -> Option<Text> {
    let utf8 = dict
        .get(utf8_key)
        .and_then(Node::as_bytes)
        .filter(|bytes| std::str::from_utf8(bytes).is_ok());
    let bytes = utf8
        .or_else(|| dict.get(key).and_then(Node::as_bytes))
        .filter(|bytes| !bytes.is_empty())?;
    Some(text(bytes, encoding))
}

fn text(bytes: &[u8], encoding: &'static Encoding) -> Text {
    Text {
        text: decode_text(bytes, encoding),
        utf8: std::str::from_utf8(bytes).is_ok(),
    }
}

fn listed_file(
    node: &Node,
    root: &Text,
    encoding: &'static Encoding,
) -> Result<TorrentFileEntry, TransferError> {
    let file = node.as_dict().ok_or(TransferError::InvalidTorrent)?;
    let components = |key: &[u8]| {
        let parts = file.get(key)?.as_list().filter(|parts| !parts.is_empty())?;
        parts
            .iter()
            .map(|part| part.as_bytes().map(|bytes| text(bytes, encoding)))
            .collect::<Option<Vec<_>>>()
    };
    let mut path = components(b"path.utf-8")
        .filter(|parts| parts.iter().all(|part| part.utf8))
        .or_else(|| components(b"path"))
        .ok_or(TransferError::InvalidTorrent)?;
    path.insert(
        0,
        Text {
            text: root.text.clone(),
            utf8: root.utf8,
        },
    );
    entry(&path, file)
}

fn entry(components: &[Text], file: &Dict) -> Result<TorrentFileEntry, TransferError> {
    let size_bytes = file
        .get(b"length".as_slice())
        .and_then(Node::as_int)
        .and_then(|length| i64::try_from(length).ok())
        .and_then(|length| u64::try_from(length).ok())
        .ok_or(TransferError::InvalidTorrent)?;
    let attributes = file
        .get(b"attr".as_slice())
        .and_then(Node::as_bytes)
        .unwrap_or_default();
    Ok(TorrentFileEntry {
        path: components
            .iter()
            .map(|part| windows_file_name(&part.text))
            .collect(),
        size_bytes,
        padding: attributes.contains(&b'p'),
        needs_explicit_path: components.iter().any(|part| {
            !part.utf8
                || part.text.len() > LONGEST_NAME_KEPT_BY_ENGINE
                || part.text.contains([
                    '\u{200e}', '\u{200f}', '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}',
                    '\u{202e}',
                ])
                || windows_file_name(&part.text) != part.text
        }),
    })
}

fn check_pieces(info: &Dict, total_bytes: u64) -> Result<(), TransferError> {
    let piece_bytes = info
        .get(b"piece length".as_slice())
        .and_then(Node::as_int)
        .and_then(|length| u64::try_from(length).ok())
        .filter(|length| *length > 0)
        .ok_or(TransferError::InvalidTorrent)?;
    let pieces = info
        .get(b"pieces".as_slice())
        .and_then(Node::as_bytes)
        .ok_or(TransferError::InvalidTorrent)?;
    let expected = total_bytes.div_ceil(piece_bytes).checked_mul(20);
    if expected == Some(pieces.len() as u64) {
        Ok(())
    } else {
        Err(TransferError::InvalidTorrent)
    }
}

fn trackers(root: &Dict) -> Vec<Vec<String>> {
    let tiers = root
        .get(b"announce-list".as_slice())
        .map(tracker_tiers)
        .unwrap_or_default();
    if !tiers.is_empty() {
        return tiers;
    }
    root.get(b"announce".as_slice())
        .and_then(Node::as_bytes)
        .filter(|url| !url.is_empty())
        .map(|url| vec![vec![decode_text(url, WINDOWS_1250)]])
        .unwrap_or_default()
}
