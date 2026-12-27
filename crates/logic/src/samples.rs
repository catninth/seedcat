use std::path::PathBuf;

use model::{Encryption, Settings, Theme, TorrentPriority, TorrentState, TorrentSummary};

pub fn torrent() -> TorrentSummary {
    TorrentSummary {
        id: "a".repeat(40),
        name: "minta".into(),
        state: TorrentState::Downloading,
        error: None,
        missing_files: false,
        total_bytes: 1000,
        wanted_bytes: 1000,
        completed_bytes: 400,
        download_rate: 0,
        upload_rate: 0,
        downloaded_bytes: 400,
        uploaded_bytes: 0,
        eta_seconds: None,
        seeding_seconds: 0,
        priority: TorrentPriority::Normal,
        queue_position: None,
        forced: false,
        private: false,
        added_at: 0,
        completed_at: None,
        save_path: PathBuf::from("D:\\Minta"),
        labels: Vec::new(),
        connected_seeds: 0,
        total_seeds: None,
        connected_peers: 0,
        total_peers: None,
        download_limit: None,
        upload_limit: None,
    }
}

pub fn settings() -> Settings {
    Settings {
        setup_completed: true,
        theme: Theme::System,
        palette: model::default_palette(),
        start_with_windows: false,
        close_to_tray: true,
        download_path: PathBuf::from("D:\\Minta"),
        incomplete_path: None,
        download_limit: None,
        upload_limit: None,
        schedule: None,
        listen_port: 50_000,
        port_mapping: true,
        encryption: Encryption::Preferred,
        dht: true,
        peer_exchange: true,
        local_discovery: true,
        active_downloads: Some(5),
        active_seeds: None,
        seed_ratio_goal: None,
        seed_minutes_goal: None,
        associate_torrent_files: false,
        associate_magnet_links: false,
    }
}
