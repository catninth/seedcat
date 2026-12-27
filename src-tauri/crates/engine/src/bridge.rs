use std::sync::mpsc::Sender;

use crate::worker::Message;

pub use native::*;

pub struct Waker(pub Sender<Message>);

impl Waker {
    fn wake(&self) {
        let _ = self.0.send(Message::NativeEvents);
    }
}

#[cxx::bridge(namespace = "engine")]
mod native {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Mode {
        Paused,
        Queued,
        Forced,
        CheckThenPause,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Activity {
        CheckingResumeData,
        CheckingFiles,
        FetchingMetadata,
        Downloading,
        Complete,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum EventKind {
        Statuses,
        Statistics,
        ResumeData,
        ResumeDataUnavailable,
        ResumeDataRejected,
        Checked,
        Finished,
        Moved,
        MoveFailed,
        Metadata,
        MetadataUnusable,
        Removed,
        Flushed,
        PieceFailed,
    }

    struct Config {
        listen_interfaces: String,
        user_agent: String,
        download_limit: i32,
        upload_limit: i32,
        port_mapping: bool,
        encryption: u8,
        dht: bool,
        local_discovery: bool,
        active_downloads: i32,
        active_seeds: i32,
        limit_local_peers: bool,
    }

    #[derive(Clone, Debug, PartialEq)]
    struct Status {
        id: String,
        name: String,
        save_path: String,
        error: String,
        activity: Activity,
        paused: bool,
        auto_managed: bool,
        is_private: bool,
        total_bytes: i64,
        wanted_bytes: i64,
        completed_bytes: i64,
        download_rate: i32,
        upload_rate: i32,
        downloaded_bytes: i64,
        uploaded_bytes: i64,
        active_seconds: i64,
        seeding_seconds: i64,
        queue_position: i32,
        added_at: i64,
        completed_at: i64,
        connected_seeds: i32,
        connected_peers: i32,
        total_seeds: i32,
        total_peers: i32,
        download_limit: i32,
        upload_limit: i32,
        wasted_bytes: i64,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    struct Statistics {
        downloaded_bytes: i64,
        uploaded_bytes: i64,
        dht_nodes: i64,
        listen_port: u16,
    }

    struct Event {
        kind: EventKind,
        id: String,
        text: String,
        data: Vec<u8>,
        statuses: Vec<Status>,
        statistics: Statistics,
    }

    #[derive(Default)]
    struct Counters {
        downloaded_bytes: i64,
        uploaded_bytes: i64,
        active_seconds: i64,
        seeding_seconds: i64,
        added_at: i64,
        completed_at: i64,
    }

    struct AddOptions {
        save_path: String,
        file_priorities: Vec<u8>,
        priority: u8,
        mode: Mode,
        peer_exchange: bool,
        discard_pieces: bool,
        minimum_counters: Counters,
    }

    #[derive(Clone, Debug, PartialEq)]
    struct FileEntry {
        index: u32,
        path: String,
        offset: i64,
        size_bytes: i64,
        completed_bytes: i64,
        priority: u8,
        padding: bool,
    }

    struct PeerEntry {
        address: String,
        client: String,
        progress: f64,
        download_rate: i32,
        upload_rate: i32,
        downloaded_bytes: i64,
        uploaded_bytes: i64,
        encrypted: bool,
    }

    struct TrackerEntry {
        url: String,
        enabled: bool,
        updating: bool,
        working: bool,
        failed: bool,
        message: String,
        next_announce_seconds: i64,
        seeds: i32,
        peers: i32,
    }

    struct Description {
        id: String,
        name: String,
        total_bytes: i64,
        is_private: bool,
        comment: String,
        created_by: String,
        created_at: i64,
        piece_count: i32,
        piece_bytes: i32,
        files: Vec<FileEntry>,
    }

    struct Pieces {
        sha1: Vec<u8>,
        owned: Vec<bool>,
    }

    struct RenamedFile {
        index: u32,
        path: String,
    }

    struct TrackerUrl {
        tier: u8,
        url: String,
    }

    struct Record {
        torrent_file: Vec<u8>,
        resume_data: Vec<u8>,
        save_path: String,
        renamed_files: Vec<RenamedFile>,
        file_priorities: Vec<u8>,
        trackers: Vec<TrackerUrl>,
        counters: Counters,
        download_limit: i32,
        upload_limit: i32,
    }

    extern "Rust" {
        type Waker;

        fn wake(self: &Waker);
    }

    unsafe extern "C++" {
        include!("cpp/file_index.hpp");
        include!("cpp/session.hpp");
        include!("cpp/torrent_data.hpp");

        fn file_index(handle: usize) -> u64;
        fn read_torrent_file(torrent_file: &[u8]) -> Result<Vec<u8>>;
        fn magnet_id(uri: &str) -> Result<String>;
        fn describe(resume_data: &[u8]) -> Result<Description>;
        fn read_pieces(resume_data: &[u8]) -> Result<Pieces>;
        fn write_record(record: &Record) -> Result<Vec<u8>>;
        fn read_record(resume_data: &[u8]) -> Result<Record>;
        fn with_pieces_of(resume_data: &[u8], owner: &[u8]) -> Result<Vec<u8>>;

        type Session;

        fn open_session(config: &Config, waker: Box<Waker>) -> Result<UniquePtr<Session>>;
        fn configure(self: Pin<&mut Session>, config: &Config) -> Result<()>;
        fn add(self: Pin<&mut Session>, resume_data: &[u8], options: &AddOptions) -> Result<String>;
        fn fetch_metadata(self: Pin<&mut Session>, uri: &str, folder: &str) -> Result<String>;
        fn remove(self: Pin<&mut Session>, id: &str) -> Result<()>;
        fn set_mode(self: Pin<&mut Session>, id: &str, mode: Mode) -> Result<()>;
        fn flush(self: Pin<&mut Session>, id: &str) -> Result<()>;
        fn add_piece(self: Pin<&mut Session>, id: &str, piece: i32, data: &[u8]) -> Result<()>;
        fn recheck(self: Pin<&mut Session>, id: &str) -> Result<()>;
        fn reannounce(self: Pin<&mut Session>, id: &str) -> Result<()>;
        fn set_priority(self: Pin<&mut Session>, id: &str, priority: u8) -> Result<()>;
        fn set_file_priorities(self: Pin<&mut Session>, id: &str, indexes: &[u32], priority: u8) -> Result<()>;
        fn set_limits(self: Pin<&mut Session>, id: &str, download: i32, upload: i32) -> Result<()>;
        fn set_peer_exchange(self: Pin<&mut Session>, id: &str, enabled: bool) -> Result<()>;
        fn set_queue_position(self: Pin<&mut Session>, id: &str, position: i32) -> Result<()>;
        fn move_data(self: Pin<&mut Session>, id: &str, save_path: &str) -> Result<()>;
        fn request_resume_data(self: Pin<&mut Session>, id: &str, only_if_modified: bool) -> Result<()>;
        fn request_updates(self: Pin<&mut Session>) -> Result<()>;
        fn events(self: Pin<&mut Session>) -> Result<Vec<Event>>;
        fn pause_all(self: Pin<&mut Session>) -> Result<()>;
        fn statuses(self: &Session) -> Result<Vec<Status>>;
        fn status(self: &Session, id: &str) -> Result<Status>;
        fn resume_data(self: &Session, id: &str) -> Result<Vec<u8>>;
        fn files(self: &Session, id: &str) -> Result<Vec<FileEntry>>;
        fn peers(self: &Session, id: &str) -> Result<Vec<PeerEntry>>;
        fn trackers(self: &Session, id: &str) -> Result<Vec<TrackerEntry>>;
    }
}
