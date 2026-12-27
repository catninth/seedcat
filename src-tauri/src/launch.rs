use std::env;
use std::ffi::OsString;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf, absolute};

use model::TorrentSource;

const DATA_DIR: &str = "--data-dir";
const DATA_FOLDER: &str = "SeedCat";
pub const IN_TRAY: &str = "--tray";
const UNREGISTER: &str = "--unregister";

#[derive(Debug, Default, PartialEq)]
pub struct Launch {
    pub data_dir: Option<PathBuf>,
    pub in_tray: bool,
    pub unregister: bool,
    pub sources: Vec<TorrentSource>,
}

impl Launch {
    pub fn parse(arguments: impl IntoIterator<Item = OsString>, folder: &Path) -> Self {
        let mut launch = Self::default();
        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            match argument.to_str() {
                Some(DATA_DIR) => launch.data_dir = arguments.next().and_then(|path| absolute(folder.join(path)).ok()),
                Some(IN_TRAY) => launch.in_tray = true,
                Some(UNREGISTER) => launch.unregister = true,
                Some(text) if is_magnet(text) => launch.sources.push(TorrentSource::Magnet { uri: text.to_owned() }),
                _ => launch.sources.extend(torrent_file(&folder.join(argument))),
            }
        }
        launch
    }
}

pub fn torrent_file(path: &Path) -> Option<TorrentSource> {
    is_torrent_file(path).then(|| absolute(path).ok()).flatten().map(|path| TorrentSource::File { path })
}

pub fn is_torrent_file(path: &Path) -> bool {
    has_extension(path, "torrent")
}

pub fn has_extension(path: &Path, expected: &str) -> bool {
    path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case(expected))
}

pub fn is_magnet(text: &str) -> bool {
    text.get(..8).is_some_and(|start| start.eq_ignore_ascii_case("magnet:?"))
}

pub struct Profile {
    pub data_dir: PathBuf,
    pub isolated: bool,
}

impl Profile {
    pub fn choose(requested: Option<PathBuf>) -> Option<Self> {
        if let Some(data_dir) = requested {
            return Some(Self { data_dir, isolated: true });
        }
        if cfg!(debug_assertions) {
            return Some(Self { data_dir: Path::new(env!("CARGO_MANIFEST_DIR")).parent()?.join("dev-data"), isolated: true });
        }
        Some(Self { data_dir: PathBuf::from(env::var_os("APPDATA")?).join(DATA_FOLDER), isolated: false })
    }

    pub fn identifier(&self, base: &str) -> String {
        if !self.isolated {
            return base.to_owned();
        }
        let mut hasher = DefaultHasher::new();
        self.data_dir.to_string_lossy().to_lowercase().hash(&mut hasher);
        format!("{base}.{:x}", hasher.finish())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(arguments: &[&str]) -> Launch {
        Launch::parse(arguments.iter().map(OsString::from), Path::new(r"D:\Mappa"))
    }

    #[test]
    fn files_and_magnets_become_open_requests() {
        let launch = parse(&["minta.TORRENT", r"E:\másik.torrent", "MAGNET:?xt=urn:btih:0", "leiras.txt", "--ismeretlen"]);
        assert_eq!(
            launch.sources,
            [
                TorrentSource::File { path: r"D:\Mappa\minta.TORRENT".into() },
                TorrentSource::File { path: r"E:\másik.torrent".into() },
                TorrentSource::Magnet { uri: "MAGNET:?xt=urn:btih:0".into() },
            ]
        );
    }

    #[test]
    fn switches_are_not_opened() {
        let launch = parse(&["--data-dir", "adat.torrent", "--tray", "--unregister"]);
        assert_eq!(launch, Launch { data_dir: Some(r"D:\Mappa\adat.torrent".into()), in_tray: true, unregister: true, ..Launch::default() });
    }

    #[test]
    fn separate_data_folders_are_separate_instances() {
        let identifier = |path: &str| Profile { data_dir: path.into(), isolated: true }.identifier("alap");
        assert_ne!(identifier(r"D:\egy"), identifier(r"D:\ketto"));
        assert_eq!(identifier(r"D:\Egy"), identifier(r"d:\egy"));
        assert_eq!(Profile { data_dir: r"D:\egy".into(), isolated: false }.identifier("alap"), "alap");
    }
}
