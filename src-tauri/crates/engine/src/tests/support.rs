use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use model::{AddRequest, Encryption, FilePriority, Settings, Theme, TorrentId, TorrentPreview, TorrentPriority, TorrentRecord, TorrentSource, TorrentState, TorrentSummary, TorrentUpdate, Verification};
use sha1::{Digest, Sha1};
use tempfile::TempDir;

use crate::Engine;
use crate::worker::Environment;

pub const PIECE_BYTES: usize = 16 * 1024;
pub const SECRET: &str = "titkoskulcs";
const TIMEOUT: Duration = Duration::from_secs(30);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(20);

#[track_caller]
pub fn wait_for<T>(what: &str, mut check: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + TIMEOUT;
    loop {
        if let Some(value) = check() {
            return value;
        }
        assert!(Instant::now() < deadline, "nem következett be: {what}");
        thread::sleep(Duration::from_millis(20));
    }
}

pub fn settings(download_path: &Path) -> Settings {
    Settings {
        setup_completed: true,
        theme: Theme::System,
        palette: model::default_palette(),
        start_with_windows: false,
        close_to_tray: false,
        download_path: download_path.to_path_buf(),
        incomplete_path: None,
        download_limit: None,
        upload_limit: None,
        schedule: None,
        listen_port: 0,
        port_mapping: false,
        encryption: Encryption::Preferred,
        dht: false,
        peer_exchange: true,
        local_discovery: false,
        active_downloads: None,
        active_seeds: None,
        seed_ratio_goal: None,
        seed_minutes_goal: None,
        associate_torrent_files: false,
        associate_magnet_links: false,
    }
}

pub struct Client {
    pub engine: Engine,
    pub folder: Arc<TempDir>,
    pub updates: Arc<Mutex<Vec<TorrentUpdate>>>,
}

impl Client {
    pub fn new() -> Self {
        Self::with_settings(|_| {})
    }

    pub fn with_settings(change: impl FnOnce(&mut Settings)) -> Self {
        let folder = Arc::new(tempfile::tempdir().unwrap());
        let mut settings = settings(&folder.path().join("letoltes"));
        fs::create_dir_all(&settings.download_path).unwrap();
        change(&mut settings);
        Self::open(folder, settings)
    }

    fn open(folder: Arc<TempDir>, default_settings: Settings) -> Self {
        let updates = Arc::new(Mutex::new(Vec::new()));
        let received = Arc::clone(&updates);
        let environment = Environment { data_dir: folder.path().join("adat"), default_settings, listen_address: Some("127.0.0.1") };
        let engine = Engine::start_in(environment, Box::new(move |update| received.lock().unwrap().push(update))).unwrap();
        Self { engine, folder, updates }
    }

    pub fn close(self) -> Arc<TempDir> {
        self.engine.shutdown(SHUTDOWN_TIMEOUT).unwrap();
        self.folder
    }

    pub fn reopen(folder: Arc<TempDir>) -> Self {
        let defaults = settings(&folder.path().join("letoltes"));
        Self::open(folder, defaults)
    }

    pub fn restart(self) -> Self {
        Self::reopen(self.close())
    }

    pub fn downloads(&self) -> PathBuf {
        self.folder.path().join("letoltes")
    }

    pub fn data_dir(&self) -> PathBuf {
        self.folder.path().join("adat")
    }

    pub fn preview(&self, content: &Content) -> TorrentPreview {
        let path = self.folder.path().join(format!("{}.torrent", content.name));
        fs::write(&path, content.torrent_file()).unwrap();
        self.engine.preview(TorrentSource::File { path }).unwrap()
    }

    pub fn request(&self, preview: &TorrentPreview, start: bool) -> AddRequest {
        AddRequest {
            preview_id: preview.id.clone(),
            save_path: self.downloads(),
            file_priorities: vec![FilePriority::Normal; preview.files.len()],
            priority: TorrentPriority::Normal,
            labels: Vec::new(),
            start,
        }
    }

    pub fn add(&self, content: &Content, start: bool) -> TorrentId {
        let preview = self.preview(content);
        self.engine.add(self.request(&preview, start)).unwrap();
        preview.id
    }

    pub fn seed(&self, content: &Content) -> TorrentId {
        content.write_to(&self.downloads());
        let id = self.add(content, true);
        self.wait_for_state(&id, TorrentState::Seeding);
        id
    }

    pub fn summary(&self, id: &TorrentId) -> TorrentSummary {
        self.engine.list().unwrap().into_iter().find(|torrent| torrent.id == *id).expect("a torrent hiányzik a listából")
    }

    #[track_caller]
    pub fn wait_for_state(&self, id: &TorrentId, state: TorrentState) -> TorrentSummary {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let torrent = self.summary(id);
            if torrent.state == state {
                return torrent;
            }
            assert!(Instant::now() < deadline, "nem következett be: {state:?}, most {torrent:?}");
            thread::sleep(Duration::from_millis(20));
        }
    }

    pub fn ids(&self) -> Vec<TorrentId> {
        self.engine.list().unwrap().into_iter().map(|torrent| torrent.id).collect()
    }
}

#[derive(Clone)]
pub struct Content {
    pub name: String,
    pub files: Vec<(String, Vec<u8>)>,
    pub piece_bytes: usize,
    pub private: bool,
    pub tracker: Option<String>,
}

impl Content {
    pub fn single(name: &str, size: usize) -> Self {
        Self { name: name.to_owned(), files: vec![(String::new(), noise(name, size))], piece_bytes: PIECE_BYTES, private: false, tracker: None }
    }

    pub fn folder(name: &str, files: &[(&str, usize)]) -> Self {
        let files = files.iter().map(|(path, size)| ((*path).to_owned(), noise(&format!("{name}/{path}"), *size))).collect();
        Self { name: name.to_owned(), files, piece_bytes: PIECE_BYTES, private: false, tracker: None }
    }

    pub fn with_pieces_of(mut self, piece_bytes: usize) -> Self {
        self.piece_bytes = piece_bytes;
        self
    }

    pub fn private(mut self) -> Self {
        self.private = true;
        self
    }

    pub fn tracked_by(mut self, tracker: &Tracker) -> Self {
        self.tracker = Some(tracker.url());
        self
    }

    pub fn size(&self) -> u64 {
        self.files.iter().map(|(_, bytes)| bytes.len() as u64).sum()
    }

    pub fn path(&self, folder: &Path, index: usize) -> PathBuf {
        let root = folder.join(&self.name);
        if self.files[index].0.is_empty() { root } else { root.join(&self.files[index].0) }
    }

    pub fn write_to(&self, folder: &Path) {
        for (index, (_, bytes)) in self.files.iter().enumerate() {
            let path = self.path(folder, index);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
    }

    pub fn utorrent_part_file(&self, kept: &[usize]) -> Vec<u8> {
        const BLOCK: usize = 64 * 1024;
        let data: Vec<u8> = self.files.iter().flat_map(|(_, bytes)| bytes.iter().copied()).collect();
        let mut only_kept = vec![0; data.len()];
        let mut stored = vec![false; data.len().div_ceil(BLOCK)];
        let mut start = 0;
        for (index, (_, bytes)) in self.files.iter().enumerate() {
            let end = start + bytes.len();
            if kept.contains(&index) {
                only_kept[start..end].copy_from_slice(&data[start..end]);
                stored[start / BLOCK..=(end - 1) / BLOCK].fill(true);
            }
            start = end;
        }
        let mut slot = 0;
        let header = stored.iter().flat_map(|stored| {
            slot += u32::from(*stored);
            if *stored { slot } else { 0 }.to_le_bytes()
        });
        let mut file: Vec<u8> = header.collect();
        for (block, _) in only_kept.chunks(BLOCK).zip(&stored).filter(|(_, stored)| **stored) {
            file.extend(block);
        }
        file
    }

    #[track_caller]
    pub fn wait_for_file(&self, folder: &Path, index: usize) {
        wait_for("a fájl teljes kiírása", || fs::read(self.path(folder, index)).is_ok_and(|bytes| bytes == self.files[index].1).then_some(()));
    }

    pub fn info(&self) -> Vec<u8> {
        let data: Vec<u8> = self.files.iter().flat_map(|(_, bytes)| bytes.iter().copied()).collect();
        let hashes: Vec<u8> = data.chunks(self.piece_bytes).flat_map(|piece| Sha1::digest(piece).to_vec()).collect();
        let mut info = b"d".to_vec();
        if self.files[0].0.is_empty() {
            info.extend(format!("6:lengthi{}e", data.len()).bytes());
        } else {
            info.extend(b"5:filesl");
            for (path, bytes) in &self.files {
                let components: String = path.split('/').map(text).collect();
                info.extend(format!("d6:lengthi{}e4:pathl{components}ee", bytes.len()).bytes());
            }
            info.push(b'e');
        }
        info.extend(format!("4:name{}12:piece lengthi{}e6:pieces{}:", text(&self.name), self.piece_bytes, hashes.len()).bytes());
        info.extend(hashes);
        if self.private {
            info.extend(b"7:privatei1e");
        }
        info.push(b'e');
        info
    }

    pub fn id(&self) -> TorrentId {
        Sha1::digest(self.info()).iter().map(|byte| format!("{byte:02x}")).collect()
    }

    pub fn torrent_file(&self) -> Vec<u8> {
        let mut file = b"d".to_vec();
        if let Some(tracker) = &self.tracker {
            file.extend(format!("8:announce{}", text(tracker)).bytes());
        }
        file.extend(b"4:info");
        file.extend(self.info());
        file.push(b'e');
        file
    }

    pub fn record(&self, save_path: &Path, verification: Verification) -> TorrentRecord {
        TorrentRecord {
            id: self.id(),
            name: self.name.clone(),
            torrent_file: self.torrent_file(),
            resume_data: None,
            save_path: save_path.to_path_buf(),
            renamed_files: BTreeMap::new(),
            file_priorities: Vec::new(),
            trackers: self.tracker.iter().map(|url| vec![url.clone()]).collect(),
            priority: TorrentPriority::High,
            labels: vec!["Minta".to_owned()],
            downloaded_bytes: self.size(),
            uploaded_bytes: 7_000_000_000_000,
            active_seconds: 90_000_000,
            seeding_seconds: 80_000_000,
            added_at: 1_500_000_000,
            completed_at: Some(1_500_000_600),
            download_limit: None,
            upload_limit: Some(50_000),
            verification,
        }
    }
}

fn text(value: &str) -> String {
    format!("{}:{value}", value.len())
}

fn noise(seed: &str, size: usize) -> Vec<u8> {
    (0_u64..).flat_map(|block| Sha1::digest(format!("{seed}#{block}")).to_vec()).take(size).collect()
}

#[derive(Clone, Debug, Default)]
pub struct Announce {
    pub info_hash: String,
    pub event: String,
    pub port: u16,
    pub uploaded: u64,
    pub downloaded: u64,
    pub left: u64,
    pub user_agent: String,
    pub peer_id: String,
}

pub struct Tracker {
    address: SocketAddr,
    announces: Arc<Mutex<Vec<Announce>>>,
    _silent_peers: Vec<UdpSocket>,
}

impl Tracker {
    pub fn new() -> Self {
        Self::with_silent_peers(0)
    }

    pub fn with_silent_peers(count: u8) -> Self {
        Self::open(count, 0)
    }

    pub fn failing_at_first() -> Self {
        Self::open(0, 1)
    }

    fn open(count: u8, failures: usize) -> Self {
        let silent_peers: Vec<_> = (1..=count).map(|host| UdpSocket::bind((Ipv4Addr::new(127, 0, 1, host), 0)).unwrap()).collect();
        let silent_addresses: Vec<_> = silent_peers.iter().map(|socket| socket.local_addr().unwrap()).collect();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let announces = Arc::new(Mutex::new(Vec::new()));
        let recorded = Arc::clone(&announces);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (recorded, silent_addresses) = (Arc::clone(&recorded), silent_addresses.clone());
                thread::spawn(move || answer(stream, &recorded, &silent_addresses, failures));
            }
        });
        Self { address, announces, _silent_peers: silent_peers }
    }

    pub fn url(&self) -> String {
        format!("http://{}/announce?passkey={SECRET}", self.address)
    }

    pub fn announces(&self) -> Vec<Announce> {
        self.announces.lock().unwrap().clone()
    }

    #[track_caller]
    pub fn wait_for_announce(&self, matches: impl Fn(&Announce) -> bool) -> Announce {
        wait_for("bejelentkezés a trackernél", || self.announces().into_iter().find(&matches))
    }
}

fn answer(mut stream: TcpStream, announces: &Mutex<Vec<Announce>>, silent_addresses: &[SocketAddr], failures: usize) -> Option<()> {
    let mut lines = BufReader::new(stream.try_clone().ok()?).lines().map_while(Result::ok);
    let request = lines.next()?;
    let (_, query) = request.split(' ').nth(1)?.split_once('?')?;
    let mut announce = Announce::default();
    for (key, value) in query.split('&').filter_map(|pair| pair.split_once('=')) {
        match key {
            "info_hash" => announce.info_hash = decode(value).iter().map(|byte| format!("{byte:02x}")).collect(),
            "event" => value.clone_into(&mut announce.event),
            "port" => announce.port = value.parse().ok()?,
            "uploaded" => announce.uploaded = value.parse().ok()?,
            "downloaded" => announce.downloaded = value.parse().ok()?,
            "left" => announce.left = value.parse().ok()?,
            "peer_id" => announce.peer_id = String::from_utf8_lossy(&decode(value)).into_owned(),
            _ => {}
        }
    }
    for line in lines.take_while(|line| !line.is_empty()) {
        if let Some(agent) = line.strip_prefix("User-Agent: ") {
            agent.clone_into(&mut announce.user_agent);
        }
    }
    let peers: Vec<u8> = {
        let mut announces = announces.lock().unwrap();
        let mut ports = BTreeSet::new();
        for other in announces.iter().filter(|other| other.info_hash == announce.info_hash && other.port != announce.port) {
            if other.event == "stopped" { ports.remove(&other.port) } else { ports.insert(other.port) };
        }
        announces.push(announce);
        if announces.len() <= failures {
            return stream.write_all(b"HTTP/1.1 500 Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").ok();
        }
        let active = ports.iter().map(|port| SocketAddrV4::new(Ipv4Addr::LOCALHOST, *port));
        let silent = silent_addresses.iter().filter_map(|address| if let SocketAddr::V4(address) = address { Some(*address) } else { None });
        active.chain(silent).flat_map(|peer| [peer.ip().octets().as_slice(), peer.port().to_be_bytes().as_slice()].concat()).collect()
    };
    let mut body = format!("d8:completei1e10:incompletei1e8:intervali1800e5:peers{}:", peers.len()).into_bytes();
    body.extend(peers);
    body.push(b'e');
    stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes()).ok()?;
    stream.write_all(&body).ok()
}

fn decode(value: &str) -> Vec<u8> {
    let mut bytes = value.bytes();
    let mut decoded = Vec::new();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let digits = [bytes.next().unwrap(), bytes.next().unwrap()];
            decoded.push(u8::from_str_radix(std::str::from_utf8(&digits).unwrap(), 16).unwrap());
        } else {
            decoded.push(byte);
        }
    }
    decoded
}
