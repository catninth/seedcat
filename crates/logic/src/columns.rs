use model::{FilePriority, ImportItem, Peer, TorrentPriority, Tracker, TrackerStatus};

use crate::format::{MISSING, bytes, date, duration, percent, rate, ratio, remaining};
use crate::import_selection::item_notice;
use crate::sort_rows::{Sort, SortValue, sort_rows};
use crate::status::{self, Listed, is_downloading, status_sort_value, status_text, unfinished_percent};

pub struct Column<Row> {
    pub id: &'static str,
    pub header: &'static str,
    pub text: fn(&Row) -> String,
    pub sort_value: fn(&Row) -> SortValue,
}

pub const PRIORITIES: [(TorrentPriority, &str); 3] = [(TorrentPriority::High, "Magas"), (TorrentPriority::Normal, "Normál"), (TorrentPriority::Low, "Alacsony")];
pub const FILE_PRIORITIES: [(FilePriority, &str); 3] = [(FilePriority::High, "Magas"), (FilePriority::Normal, "Normál"), (FilePriority::Low, "Alacsony")];

fn tracker_label(status: TrackerStatus) -> &'static str {
    match status {
        TrackerStatus::Working => "Működik",
        TrackerStatus::Updating => "Frissítés",
        TrackerStatus::NotContacted => "Még nem kapcsolódott",
        TrackerStatus::Error => "Hiba",
        TrackerStatus::Disabled => "Kikapcsolva",
    }
}

fn priority_label(priority: TorrentPriority) -> &'static str {
    PRIORITIES.iter().find(|(value, _)| *value == priority).map_or("", |(_, label)| label)
}

fn swarm(connected: u64, total: Option<u64>) -> String {
    total.map_or_else(|| connected.to_string(), |total| format!("{connected} ({total})"))
}

fn active_rate(value: u64) -> String {
    if value > 0 { rate(value) } else { String::new() }
}

fn time(seconds: u64) -> String {
    if seconds > 0 { duration(seconds) } else { String::new() }
}

fn or_missing<T: ToString>(value: Option<T>) -> String {
    value.map_or_else(|| MISSING.to_owned(), |value| value.to_string())
}

pub fn default_torrent_sort() -> Sort {
    Sort { column: "name".to_owned(), descending: false }
}

pub fn sort_torrents(torrents: &mut Vec<Listed>, sort: &Sort) {
    if let Some(column) = TORRENT_COLUMNS.iter().find(|column| column.id == sort.column) {
        sort_rows(torrents, column.sort_value, sort.descending);
    }
    torrents.sort_by_key(|torrent| !is_downloading(torrent));
}

const fn column<Row>(id: &'static str, header: &'static str, sort_value: fn(&Row) -> SortValue, text: fn(&Row) -> String) -> Column<Row> {
    Column { id, header, text, sort_value }
}

pub const HIDDEN_TORRENT_COLUMNS: [&str; 4] = ["completed", "uploaded", "seedTime", "path"];

pub const TORRENT_COLUMNS: [Column<Listed>; 17] = [
    column("name", "Név", |torrent| torrent.name.clone().into(), |torrent| torrent.name.clone()),
    column("status", "Állapot", |torrent| status_sort_value(torrent).into(), |torrent| {
        unfinished_percent(torrent).map_or_else(|| status_text(torrent), |percent| format!("{} {percent}", status_text(torrent)))
    }),
    column("size", "Méret", |torrent| torrent.wanted_bytes.into(), |torrent| if torrent.wanted_bytes > 0 { bytes(torrent.wanted_bytes) } else { MISSING.to_owned() }),
    column("down", "Letöltés", |torrent| torrent.download_rate.into(), |torrent| active_rate(torrent.download_rate)),
    column("up", "Feltöltés", |torrent| torrent.upload_rate.into(), |torrent| active_rate(torrent.upload_rate)),
    column("eta", "Hátralévő", |torrent| torrent.eta_seconds.into(), |torrent| torrent.eta_seconds.map(remaining).unwrap_or_default()),
    column("ratio", "Arány", |torrent| status::ratio(torrent).into(), |torrent| ratio(status::ratio(torrent))),
    column("queue", "Sor", |torrent| torrent.queue_position.into(), |torrent| torrent.queue_position.map(|position| (position + 1).to_string()).unwrap_or_default()),
    column("seeds", "Seedek", |torrent| torrent.connected_seeds.into(), |torrent| swarm(torrent.connected_seeds, torrent.total_seeds)),
    column("peers", "Peerek", |torrent| torrent.connected_peers.into(), |torrent| swarm(torrent.connected_peers, torrent.total_peers)),
    column("labels", "Címkék", |torrent| (!torrent.labels.is_empty()).then(|| torrent.labels.join(", ")).into(), |torrent| torrent.labels.join(", ")),
    column("priority", "Prioritás", |torrent| (torrent.priority as u8 as f64).into(), |torrent| priority_label(torrent.priority).to_owned()),
    column("added", "Hozzáadva", |torrent| torrent.added_at.into(), |torrent| date(torrent.added_at)),
    column("completed", "Elkészült", |torrent| torrent.completed_at.into(), |torrent| torrent.completed_at.map(date).unwrap_or_default()),
    column("uploaded", "Feltöltve", |torrent| torrent.uploaded_bytes.into(), |torrent| bytes(torrent.uploaded_bytes)),
    column("seedTime", "Seedidő", |torrent| torrent.seeding_seconds.into(), |torrent| time(torrent.seeding_seconds)),
    column("path", "Célmappa", |torrent| torrent.save_path.to_string_lossy().into_owned().into(), |torrent| torrent.save_path.to_string_lossy().into_owned()),
];

pub const PEER_COLUMNS: [Column<Peer>; 7] = [
    column("address", "Cím", |peer| peer.address.clone().into(), |peer| peer.address.clone()),
    column("client", "Kliens", |peer| peer.client.clone().into(), |peer| peer.client.clone()),
    column("progress", "Készültség", |peer| peer.progress.into(), |peer| percent(peer.progress)),
    column("down", "Letöltés", |peer| peer.download_rate.into(), |peer| active_rate(peer.download_rate)),
    column("up", "Feltöltés", |peer| peer.upload_rate.into(), |peer| active_rate(peer.upload_rate)),
    column("downloaded", "Letöltve", |peer| peer.downloaded_bytes.into(), |peer| bytes(peer.downloaded_bytes)),
    column("uploaded", "Feltöltve", |peer| peer.uploaded_bytes.into(), |peer| bytes(peer.uploaded_bytes)),
];

pub const TRACKER_COLUMNS: [Column<Tracker>; 5] = [
    column("url", "Cím", |tracker| tracker.masked_url.clone().into(), |tracker| tracker.masked_url.clone()),
    column("status", "Állapot", |tracker| tracker_label(tracker.status).to_owned().into(), |tracker| {
        let label = tracker_label(tracker.status);
        tracker.message.as_ref().filter(|message| !message.is_empty()).map_or_else(|| label.to_owned(), |message| format!("{label}: {message}"))
    }),
    column("next", "Következő frissítés", |tracker| tracker.next_announce_seconds.into(), |tracker| or_missing(tracker.next_announce_seconds.map(duration))),
    column("seeds", "Seedek", |tracker| tracker.seeds.into(), |tracker| or_missing(tracker.seeds)),
    column("peers", "Peerek", |tracker| tracker.peers.into(), |tracker| or_missing(tracker.peers)),
];

pub const IMPORT_COLUMNS: [Column<ImportItem>; 4] = [
    column("name", "Név", |item| item.name.clone().into(), |item| item.name.clone()),
    column("size", "Méret", |item| item.total_bytes.into(), |item| bytes(item.total_bytes)),
    column("folder", "Mappa", |item| item.save_path.to_string_lossy().into_owned().into(), |item| item.save_path.to_string_lossy().into_owned()),
    column("notice", "Megjegyzés", |item| item_notice(item).unwrap_or_default().into(), |item| item_notice(item).unwrap_or_else(|| "Rendben".to_owned())),
];

#[cfg(test)]
mod tests {
    use model::{TorrentState, TorrentSummary};

    use super::*;
    use crate::samples;

    fn order(sort: &Sort) -> String {
        let torrent = |name: &str, state, waiting_for_data, completed_bytes| Listed {
            torrent: TorrentSummary { name: name.into(), state, completed_bytes, ..samples::torrent() },
            waiting_for_data,
            eta_seconds: None,
        };
        let mut torrents = vec![
            torrent("g", TorrentState::Seeding, false, 1000),
            torrent("f", TorrentState::Downloading, false, 400),
            torrent("e", TorrentState::Queued, false, 0),
            torrent("d", TorrentState::FetchingMetadata, false, 0),
            torrent("c", TorrentState::Paused, false, 400),
            torrent("b", TorrentState::Downloading, true, 900),
            torrent("a", TorrentState::Seeding, false, 1000),
        ];
        sort_torrents(&mut torrents, sort);
        torrents.iter().map(|torrent| torrent.name.as_str()).collect()
    }

    #[test]
    fn active_downloads_come_first_and_both_groups_follow_the_name() {
        assert_eq!(order(&default_torrent_sort()), "bdfaceg");
    }

    #[test]
    fn another_order_applies_inside_the_two_groups() {
        assert_eq!(order(&Sort { column: "name".into(), descending: true }), "fdbgeca");
        assert_eq!(order(&Sort { column: "completed".into(), descending: false }), "fdbgeca");
    }
}
