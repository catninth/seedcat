use model::TorrentSource;

pub const INVALID_SOURCE: &str = "Ez nem magnet link és nem .torrent fájl útvonala.";

pub fn is_magnet(text: &str) -> bool {
    text.trim().get(..8).is_some_and(|start| start.eq_ignore_ascii_case("magnet:?"))
}

pub fn parse_source(text: &str) -> Option<TorrentSource> {
    let value = text.trim().trim_matches('"');
    if is_magnet(value) {
        return Some(TorrentSource::Magnet { uri: value.to_owned() });
    }
    value.to_lowercase().ends_with(".torrent").then(|| TorrentSource::File { path: value.into() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_magnet_links_and_torrent_files_are_sources() {
        assert_eq!(parse_source(" MAGNET:?xt=urn:btih:0 "), Some(TorrentSource::Magnet { uri: "MAGNET:?xt=urn:btih:0".into() }));
        assert_eq!(parse_source("\"D:\\Minta\\a.TORRENT\""), Some(TorrentSource::File { path: "D:\\Minta\\a.TORRENT".into() }));
        assert_eq!(parse_source("https://tracker.example"), None);
    }
}
