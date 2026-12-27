use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, Once, PoisonError};
use std::time::Duration;

use engine::{Engine, EngineError, RemovedTorrent};
use model::{
    AddRequest, Encryption, ExportRequest, ExportResult, ImportPreview, ImportRequest, ImportResult, ImportSource, PathReplacement, SessionStats, Settings, Theme, TorrentId,
    TorrentPreview, TorrentSource, TorrentState, TorrentUpdate,
};

use crate::errors::{Answer, UNREADABLE_TORRENT, engine_error, trash_error};
use crate::exporting::{export_backup, export_torrent_files};
use crate::importing::{ImportPreviews, OpenedImport, adopted_settings, checked_backup, checked_replacements, import_selected, open_source};
use crate::launch::{is_magnet, is_torrent_file};
use crate::open_requests::OpenRequests;
use crate::paths::{checked_folder, checked_path};
use crate::registration::Registration;
use crate::shell;

const LARGEST_TORRENT_FILE: u64 = 32 * 1024 * 1024;
const LONGEST_MAGNET: usize = 64 * 1024;

pub struct Program {
    pub engine: Engine,
    pub open_requests: Mutex<OpenRequests>,
    stats: Arc<Mutex<Option<SessionStats>>>,
    settings: Mutex<Settings>,
    imports: Mutex<ImportPreviews>,
    importing: Mutex<()>,
    closing: Once,
    registers_itself: bool,
}

impl Program {
    pub fn start(data_dir: &Path, download_path: PathBuf, registers_itself: bool, mut on_update: impl FnMut(TorrentUpdate) + Send + 'static) -> Answer<Self> {
        let stats = Arc::new(Mutex::new(None));
        let latest = Arc::clone(&stats);
        let engine = Engine::start(data_dir, default_settings(download_path), move |update| {
            *lock(&latest) = Some(update.stats.clone());
            on_update(update);
        })
        .map_err(engine_error)?;
        let settings = engine.settings().map_err(engine_error)?;
        if registers_itself {
            let _ = shell::apply_registration(Registration::from(&settings));
        }
        Ok(Self {
            engine,
            open_requests: Mutex::default(),
            stats,
            settings: Mutex::new(settings),
            imports: Mutex::default(),
            importing: Mutex::default(),
            closing: Once::new(),
            registers_itself,
        })
    }

    pub fn session_stats(&self) -> Option<SessionStats> {
        lock(&self.stats).clone()
    }

    pub fn closes_to_tray(&self) -> bool {
        lock(&self.settings).close_to_tray
    }

    pub fn shutdown(&self, timeout: Duration) {
        self.closing.call_once(|| drop(self.engine.shutdown(timeout)));
    }

    pub fn preview_torrent(&self, source: TorrentSource) -> Answer<TorrentPreview> {
        self.engine.preview(checked_source(source)?).map_err(|error| match error {
            EngineError::Native(_) => UNREADABLE_TORRENT.to_owned(),
            error => engine_error(error),
        })
    }

    pub fn cancel_preview(&self, source: TorrentSource) -> Answer<()> {
        match checked_source(source) {
            Ok(source) => self.engine.cancel_preview(source).map_err(engine_error),
            Err(_) => Ok(()),
        }
    }

    pub fn add_torrent(&self, request: AddRequest) -> Answer<()> {
        let save_path = checked_folder(&request.save_path)?;
        self.engine.add(AddRequest { save_path, ..request }).map_err(engine_error)
    }

    pub fn move_torrent_data(&self, ids: Vec<TorrentId>, save_path: &Path) -> Answer<()> {
        self.engine.move_torrent_data(ids, &checked_folder(save_path)?).map_err(engine_error)
    }

    pub fn remove_torrents(&self, ids: Vec<TorrentId>, trash_data: bool) -> Answer<()> {
        let removed = self.engine.remove_torrents(ids).map_err(engine_error)?;
        if trash_data { trash_all(&removed, |paths| trash::delete_all(paths)) } else { Ok(()) }
    }

    pub fn pause_all(&self) -> Answer<()> {
        let ids = self.ids_in(|state| !matches!(state, TorrentState::Paused | TorrentState::Finished))?;
        self.engine.pause_torrents(ids).map_err(engine_error)
    }

    pub fn start_all(&self) -> Answer<()> {
        let ids = self.ids_in(|state| state == TorrentState::Paused)?;
        self.engine.start_torrents(ids, false).map_err(engine_error)
    }

    fn ids_in(&self, matches: impl Fn(TorrentState) -> bool) -> Answer<Vec<TorrentId>> {
        let torrents = self.engine.list().map_err(engine_error)?;
        Ok(torrents.into_iter().filter(|torrent| matches(torrent.state)).map(|torrent| torrent.id).collect())
    }

    pub fn open_torrent_folder(&self, id: TorrentId) -> Answer<()> {
        let torrents = self.engine.list().map_err(engine_error)?;
        let save_path = torrents.into_iter().find(|torrent| torrent.id == id).ok_or("A torrent már nem szerepel a listában.")?.save_path;
        let details = self.engine.details(id).map_err(engine_error)?;
        let content = details.files.first().and_then(|file| Path::new(&file.path).components().next().map(|first| save_path.join(first)));
        let opened = match content.filter(|content| content.exists()) {
            Some(content) => shell::select_in_explorer(&content),
            None => save_path.is_dir() && shell::open_folder(&save_path),
        };
        if opened { Ok(()) } else { Err("A torrent mappája nem található.".to_owned()) }
    }

    pub fn save_settings(&self, settings: Settings) -> Answer<()> {
        let settings = Settings {
            download_path: checked_path(&settings.download_path)?,
            incomplete_path: settings.incomplete_path.as_deref().map(checked_path).transpose()?,
            ..settings
        };
        let mut current = lock(&self.settings);
        self.engine.apply_settings(settings.clone()).map_err(engine_error)?;
        let (previous, wanted) = (Registration::from(&*current), Registration::from(&settings));
        *current = settings;
        drop(current);
        if self.registers_itself && previous != wanted {
            shell::apply_registration(wanted).map_err(|_| "A beállítások mentve, de a Windows nem fogadta el az automatikus indítás vagy a társítás módosítását.")?;
            shell::offer_as_default(previous, wanted);
        }
        Ok(())
    }

    pub fn preview_import(&self, source: &ImportSource) -> Answer<ImportPreview> {
        let import = open_source(source)?;
        let token = lock(&self.imports).keep(import.clone());
        self.describe_import(token, &import, &[])
    }

    pub fn relocate_import(&self, token: String, replacements: Vec<PathReplacement>) -> Answer<ImportPreview> {
        let import = lock(&self.imports).find(&token)?;
        self.describe_import(token, &import, &checked_replacements(replacements)?)
    }

    fn describe_import(&self, token: String, import: &OpenedImport, replacements: &[PathReplacement]) -> Answer<ImportPreview> {
        Ok(ImportPreview {
            token,
            items: import.bundle.items(&self.known_ids()?, replacements),
            contains_settings: import.bundle.contains_settings(),
            utorrent_running: import.from_utorrent && shell::utorrent_running(),
        })
    }

    pub fn run_import(&self, request: ImportRequest) -> Answer<ImportResult> {
        let _importing = lock(&self.importing);
        let import = lock(&self.imports).find(&request.token)?;
        let request = ImportRequest { path_replacements: checked_replacements(request.path_replacements)?, ..request };
        let (result, settings) =
            import_selected(&import.bundle, &request, &self.known_ids()?, |record| self.engine.import(record, request.overwrite_existing).map(drop))?;
        if let Some(settings) = settings {
            let current = lock(&self.settings).clone();
            self.save_settings(adopted_settings(&current, settings))?;
        }
        lock(&self.imports).discard(&request.token);
        Ok(result)
    }

    pub fn run_export(&self, request: ExportRequest) -> Answer<ExportResult> {
        match request {
            ExportRequest::Backup { path, ids, include_settings } => {
                let path = checked_backup(&path)?;
                let settings = include_settings.then(|| lock(&self.settings).clone());
                export_backup(&path, self.engine.export(ids).map_err(engine_error)?, settings.as_ref())
            }
            ExportRequest::TorrentFiles { folder, ids } => {
                let folder = checked_folder(&folder)?;
                export_torrent_files(&folder, self.engine.export(ids).map_err(engine_error)?)
            }
        }
    }

    fn known_ids(&self) -> Answer<HashSet<TorrentId>> {
        Ok(self.engine.list().map_err(engine_error)?.into_iter().map(|torrent| torrent.id).collect())
    }
}

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn default_settings(download_path: PathBuf) -> Settings {
    Settings {
        setup_completed: false,
        theme: Theme::System,
        palette: model::default_palette(),
        start_with_windows: false,
        close_to_tray: true,
        download_path,
        incomplete_path: None,
        download_limit: None,
        upload_limit: None,
        schedule: None,
        listen_port: 51413,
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

fn checked_source(source: TorrentSource) -> Answer<TorrentSource> {
    match source {
        TorrentSource::File { path } => {
            let path = checked_path(&path)?;
            if !is_torrent_file(&path) {
                return Err("Csak .torrent fájl nyitható meg.".to_owned());
            }
            let metadata = path.metadata().map_err(|error| engine_error(error.into()))?;
            if metadata.len() > LARGEST_TORRENT_FILE {
                return Err("A .torrent fájl túl nagy.".to_owned());
            }
            Ok(TorrentSource::File { path })
        }
        TorrentSource::Magnet { uri } if is_magnet(uri.trim()) && uri.len() <= LONGEST_MAGNET => Ok(TorrentSource::Magnet { uri: uri.trim().to_owned() }),
        TorrentSource::Magnet { .. } => Err("Ez nem magnet-hivatkozás.".to_owned()),
    }
}

fn trash_all(removed: &[RemovedTorrent], trash: impl Fn(&[PathBuf]) -> Result<(), trash::Error>) -> Answer<()> {
    let failures: Vec<_> = removed.iter().filter(|torrent| !torrent.paths.is_empty()).filter_map(|torrent| Some((torrent, trash(&torrent.paths).err()?))).collect();
    let Some((torrent, error)) = failures.first() else { return Ok(()) };
    let kept = torrent.paths.iter().find(|path| path.exists()).unwrap_or(&torrent.paths[0]);
    let others = if failures.len() > 1 { format!(" és további {} torrent adatai", failures.len() - 1) } else { String::new() };
    Err(format!("Lekerült a listáról, de az adatok nem kerültek a Lomtárba: {}. A helyükön maradtak: {}{others}", trash_error(error), kept.display()))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::fs;

    use super::*;

    #[test]
    fn a_failed_move_to_trash_keeps_the_data_and_names_the_place() {
        let folder = tempfile::tempdir().unwrap();
        let removed: Vec<_> = ["egy", "ketto", "harom"]
            .map(|name| {
                let path = folder.path().join(name);
                fs::write(&path, b"x").unwrap();
                RemovedTorrent { id: name.into(), paths: vec![path] }
            })
            .into();
        let tried = RefCell::new(0);
        let error = trash_all(&removed, |_| {
            *tried.borrow_mut() += 1;
            if *tried.borrow() == 2 { Ok(()) } else { Err(trash::Error::Unknown { description: String::new() }) }
        })
        .unwrap_err();
        assert_eq!(*tried.borrow(), 3);
        assert!(error.contains("egy") && error.contains("további 1 torrent"), "{error}");
        assert!(removed.iter().all(|torrent| torrent.paths[0].is_file()));
    }

    #[test]
    fn removal_without_files_needs_no_trash() {
        let removed = [RemovedTorrent { id: "a".into(), paths: Vec::new() }];
        assert_eq!(trash_all(&removed, |_| unreachable!()), Ok(()));
    }

    #[test]
    fn only_torrents_and_magnets_are_opened() {
        let folder = tempfile::tempdir().unwrap();
        let file = |name: &str| {
            let path = folder.path().join(name);
            fs::write(&path, b"x").unwrap();
            checked_source(TorrentSource::File { path })
        };
        assert!(file("titok.txt").is_err());
        assert!(file("minta.torrent").is_ok());
        assert!(checked_source(TorrentSource::Magnet { uri: "https://tracker.example".into() }).is_err());
        assert!(checked_source(TorrentSource::Magnet { uri: " magnet:?xt=urn:btih:0 ".into() }).is_ok());
    }
}
