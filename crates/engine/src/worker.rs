use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use cxx::UniquePtr;
use model::{
    AddRequest, FilePriority, QueueMove, SessionStats, Settings, TorrentDetails, TorrentId, TorrentLimits, TorrentPreview, TorrentPriority, TorrentSource,
    TorrentState, TorrentSummary, TorrentUpdate,
};

use crate::bridge::{self, Activity, AddOptions, Counters, Event, EventKind, Mode, Session, Statistics, Status, Waker};
use crate::convert::{self, path_text};
use crate::error::{EngineError, Result};
use crate::presence::{Damage, Presence, SeenFiles, absent_files, damaged_files, lost_pieces, mark_owned, observe_download};
use crate::queue;
use crate::recovery::{MissingPieces, RecoverySchedule};
use crate::removal::{DataFiles, path_key};
use crate::schedule::{LocalMinute, speed_limits};
use crate::store::{Intent, Preferences, Store, StoredTorrent};
use crate::summary::{FILES_CHANGED, FILES_MISSING, Observation, goal_reached, summarize};
use crate::write_protection::allow_downloading_into;

const UPDATE_INTERVAL: Duration = Duration::from_secs(1);
const FULL_REFRESH_INTERVAL: Duration = Duration::from_secs(60);
const FILE_SCAN_TICKS: usize = 5;
const ANY_PORT: u16 = 0;
const SAVE_INTERVAL: Duration = Duration::from_secs(5 * 60);

pub type Reply<T> = Sender<Result<T>>;
pub type UpdateHandler = Box<dyn FnMut(TorrentUpdate) + Send>;

pub enum Message {
    Call(Box<dyn FnOnce(&mut Worker) + Send>),
    NativeEvents,
    Shutdown { deadline: Instant, saved: Sender<Result<()>> },
}

pub struct Environment {
    pub data_dir: PathBuf,
    pub default_settings: Settings,
    pub listen_address: Option<&'static str>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DataTrust {
    Reliable,
    Missing,
    Changed,
    Verifying,
}

impl DataTrust {
    fn file_problem(self) -> Option<&'static str> {
        match self {
            Self::Missing => Some(FILES_MISSING),
            Self::Changed => Some(FILES_CHANGED),
            Self::Reliable | Self::Verifying => None,
        }
    }
}

struct Torrent {
    preferences: Preferences,
    status: Status,
    summary: TorrentSummary,
    facts: Option<Facts>,
    restoring: bool,
    data: DataTrust,
    seen_files: SeenFiles,
    unconfirmed_files: Damage,
    moving: bool,
    move_error: Option<String>,
    stored_position: Option<i64>,
    recovery: RecoverySchedule,
}

impl Torrent {
    fn waits_in_queue(&self) -> bool {
        self.status.queue_position >= 0 && matches!(self.preferences.intent, Intent::Queued | Intent::Forced) && self.summary.state != TorrentState::Error
    }

    fn has_settled_files(&self) -> bool {
        let idle = !matches!(self.status.activity, Activity::CheckingFiles | Activity::CheckingResumeData | Activity::FetchingMetadata);
        idle && !self.restoring && !self.moving && self.data == DataTrust::Reliable
    }
}

#[derive(Clone)]
struct Facts {
    comment: String,
    created_by: String,
    created_at: Option<i64>,
    piece_count: u64,
    piece_bytes: u64,
}

struct Preview {
    source: TorrentSource,
    id: TorrentId,
    resume_data: Option<Vec<u8>>,
    waiting: Vec<Reply<TorrentPreview>>,
}

struct PendingMove {
    ids: BTreeSet<TorrentId>,
    failure: Option<String>,
    reply: Reply<()>,
}

struct PendingRemoval {
    ids: BTreeSet<TorrentId>,
    removed: RemovedData,
    reply: Reply<RemovedData>,
}

#[derive(Default)]
pub struct RemovedData {
    pub torrents: Vec<(TorrentId, DataFiles)>,
    pub still_used: HashSet<String>,
}

pub struct ExportedTorrent {
    pub resume_data: Vec<u8>,
    pub preferences: Preferences,
    pub needs_full_check: bool,
}

pub struct ImportedTorrent {
    pub resume_data: Vec<u8>,
    pub priority: TorrentPriority,
    pub labels: Vec<String>,
    pub intact: bool,
}

pub struct Worker {
    messages: Sender<Message>,
    session: UniquePtr<Session>,
    store: Store,
    settings: Settings,
    listen_address: Option<&'static str>,
    listening_lost: bool,
    chosen_port_unavailable: bool,
    metadata_folder: PathBuf,
    applied_limits: (Option<u64>, Option<u64>),
    torrents: BTreeMap<TorrentId, Torrent>,
    previews: Vec<Preview>,
    moves: Vec<PendingMove>,
    removals: Vec<PendingRemoval>,
    awaited_resume_data: BTreeMap<TorrentId, usize>,
    changed: BTreeSet<TorrentId>,
    removed: BTreeSet<TorrentId>,
    statistics: Statistics,
    published_stats: Option<SessionStats>,
    unreadable: Vec<TorrentId>,
    save_failure: Option<EngineError>,
    scan_tick: usize,
    on_update: UpdateHandler,
}

impl Worker {
    pub fn open(environment: Environment, messages: Sender<Message>, on_update: UpdateHandler) -> Result<Self> {
        let store = Store::open(&environment.data_dir)?;
        let settings = store.settings(&environment.default_settings)?;
        let applied_limits = speed_limits(&settings, LocalMinute::now());
        let config = convert::config(&settings, environment.listen_address, applied_limits);
        let mut worker = Self {
            messages: messages.clone(),
            session: bridge::open_session(&config, Box::new(Waker(messages)))?,
            store,
            settings,
            listen_address: environment.listen_address,
            listening_lost: false,
            chosen_port_unavailable: false,
            metadata_folder: environment.data_dir.join("metadata"),
            applied_limits,
            torrents: BTreeMap::new(),
            previews: Vec::new(),
            moves: Vec::new(),
            removals: Vec::new(),
            awaited_resume_data: BTreeMap::new(),
            changed: BTreeSet::new(),
            removed: BTreeSet::new(),
            statistics: Statistics::default(),
            published_stats: None,
            unreadable: Vec::new(),
            save_failure: None,
            scan_tick: 0,
            on_update,
        };
        for stored in worker.store.torrents()? {
            let id = stored.id.clone();
            if worker.restore(stored).is_err() {
                worker.unreadable.push(id);
            }
        }
        Ok(worker)
    }

    pub fn run(mut self, messages: &Receiver<Message>) {
        let mut next_update = Instant::now();
        let mut next_refresh = Instant::now() + FULL_REFRESH_INTERVAL;
        let mut next_save = Instant::now() + SAVE_INTERVAL;
        loop {
            match messages.recv_timeout(next_update.saturating_duration_since(Instant::now())) {
                Ok(Message::Call(call)) => {
                    call(&mut self);
                    self.publish();
                }
                Ok(Message::NativeEvents) => self.handle_events(),
                Ok(Message::Shutdown { deadline, saved }) => {
                    let _ = saved.send(self.save_everything(messages, deadline));
                    return;
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let now = Instant::now();
            if now >= next_update {
                next_update = now + UPDATE_INTERVAL;
                let _ = self.apply_schedule();
                let _ = self.restore_listening();
                self.scan_files();
                self.recover_due_pieces();
                let _ = self.session.pin_mut().request_updates();
            }
            if now >= next_refresh {
                next_refresh = now + FULL_REFRESH_INTERVAL;
                self.refresh_all();
            }
            if now >= next_save {
                next_save = now + SAVE_INTERVAL;
                let _ = self.save_counters();
                self.request_all_resume_data(true);
            }
        }
    }

    pub fn list(&mut self) -> Vec<TorrentSummary> {
        self.number_queue();
        self.torrents.values().map(|torrent| torrent.summary.clone()).collect()
    }

    pub fn unreadable(&self) -> Vec<TorrentId> {
        self.unreadable.clone()
    }

    pub fn details(&mut self, id: &TorrentId) -> Result<TorrentDetails> {
        let torrent = self.torrents.get_mut(id).ok_or(EngineError::NotFound)?;
        if torrent.facts.is_none() {
            let description = bridge::describe(&self.session.resume_data(id)?)?;
            torrent.facts = Some(Facts {
                comment: description.comment,
                created_by: description.created_by,
                created_at: convert::timestamp(description.created_at),
                piece_count: convert::bytes(description.piece_count.into()),
                piece_bytes: convert::bytes(description.piece_bytes.into()),
            });
        }
        let facts = torrent.facts.clone().ok_or(EngineError::NotFound)?;
        Ok(TorrentDetails {
            id: id.clone(),
            files: convert::files(self.session.files(id)?),
            peers: self.session.peers(id)?.into_iter().map(convert::peer).collect(),
            trackers: self.session.trackers(id)?.into_iter().map(convert::tracker).collect(),
            comment: facts.comment,
            created_by: facts.created_by,
            created_at: facts.created_at,
            piece_count: facts.piece_count,
            piece_bytes: facts.piece_bytes,
            wasted_bytes: convert::bytes(torrent.status.wasted_bytes),
        })
    }

    pub fn preview_file(&mut self, source: TorrentSource, resume_data: Vec<u8>) -> Result<TorrentPreview> {
        let description = bridge::describe(&resume_data)?;
        self.discard_preview(|preview| preview.source == source);
        self.previews.push(Preview { source, id: description.id.clone(), resume_data: Some(resume_data), waiting: Vec::new() });
        let already_added = self.torrents.contains_key(&description.id);
        Ok(convert::preview(description, already_added))
    }

    pub fn preview_magnet(&mut self, uri: &str, reply: Reply<TorrentPreview>) {
        if let Err((reply, error)) = self.request_metadata(uri, reply) {
            let _ = reply.send(Err(error));
        }
    }

    fn request_metadata(&mut self, uri: &str, reply: Reply<TorrentPreview>) -> std::result::Result<(), (Reply<TorrentPreview>, EngineError)> {
        let id = match bridge::magnet_id(uri) {
            Ok(id) => id,
            Err(error) => return Err((reply, error.into())),
        };
        if self.torrents.contains_key(&id) {
            let existing = self.session.resume_data(&id).and_then(|data| bridge::describe(&data));
            let _ = reply.send(existing.map(|description| convert::preview(description, true)).map_err(Into::into));
            return Ok(());
        }
        let source = TorrentSource::Magnet { uri: uri.to_owned() };
        if let Some(preview) = self.previews.iter_mut().find(|preview| preview.id == id && matches!(preview.source, TorrentSource::Magnet { .. })) {
            preview.source = source;
            match &preview.resume_data {
                Some(data) => drop(reply.send(bridge::describe(data).map(|description| convert::preview(description, false)).map_err(Into::into))),
                None => preview.waiting.push(reply),
            }
            return Ok(());
        }
        let folder = path_text(&self.metadata_folder).map(str::to_owned);
        match folder.and_then(|folder| Ok(self.session.pin_mut().fetch_metadata(uri, &folder)?)) {
            Ok(id) => {
                self.previews.push(Preview { source, id, resume_data: None, waiting: vec![reply] });
                Ok(())
            }
            Err(error) => Err((reply, error)),
        }
    }

    pub fn cancel_preview(&mut self, source: &TorrentSource) {
        self.discard_preview(|preview| preview.source == *source);
    }

    fn discard_preview(&mut self, matches: impl Fn(&Preview) -> bool) {
        for preview in self.previews.extract_if(.., |preview| matches(preview)) {
            if preview.resume_data.is_none() {
                let _ = self.session.pin_mut().remove(&preview.id);
            }
            for reply in preview.waiting {
                let _ = reply.send(Err(EngineError::Cancelled));
            }
        }
    }

    pub fn add(&mut self, request: AddRequest) -> Result<()> {
        let AddRequest { preview_id, save_path, file_priorities, priority, labels, start } = request;
        if self.torrents.contains_key(&preview_id) {
            return Err(EngineError::AlreadyAdded);
        }
        let resume_data = self.previews.iter().find(|preview| preview.id == preview_id).and_then(|preview| preview.resume_data.clone()).ok_or(EngineError::PreviewMissing)?;
        let entries = bridge::describe(&resume_data)?.files;
        let mut chosen = file_priorities.into_iter();
        let native_priorities = entries
            .iter()
            .map(|entry| convert::native_file_priority(if entry.padding { FilePriority::Normal } else { chosen.next().unwrap_or(FilePriority::Normal) }))
            .collect();
        let has_data = entries.iter().any(|entry| !entry.padding && save_path.join(&entry.path).exists());
        let incomplete_path = self.settings.incomplete_path.clone().filter(|path| !has_data && *path != save_path);
        let (current_path, final_path) = match incomplete_path {
            Some(path) => (path, Some(save_path)),
            None => (save_path, None),
        };
        let preferences = Preferences { intent: if start { Intent::Queued } else { Intent::Paused }, priority, labels: tidy_labels(labels), save_path: current_path, final_path, files_went_missing: false };
        self.discard_preview(|preview| preview.id == preview_id && preview.resume_data.is_none());
        let mode = if start { Mode::Queued } else { Mode::CheckThenPause };
        self.insert(&resume_data, preferences, native_priorities, mode, true, Counters::default())?;
        self.discard_preview(|preview| preview.id == preview_id);
        Ok(())
    }

    pub fn import(&mut self, id: &TorrentId, imported: ImportedTorrent, overwrite: bool) -> Result<()> {
        if self.torrents.contains_key(id) {
            if !overwrite {
                return Err(EngineError::AlreadyAdded);
            }
            self.forget(id)?;
        }
        self.discard_preview(|preview| preview.id == *id);
        let ImportedTorrent { resume_data, priority, labels, intact } = imported;
        let save_path = PathBuf::from(bridge::read_record(&resume_data)?.save_path);
        let preferences = Preferences { intent: Intent::Paused, priority, labels: tidy_labels(labels), save_path, final_path: None, files_went_missing: false };
        let mode = if intact { Mode::Paused } else { Mode::CheckThenPause };
        self.insert(&resume_data, preferences, Vec::new(), mode, !intact, Counters::default())?;
        if intact && let Some(torrent) = self.torrents.get_mut(id) {
            torrent.restoring = true;
        }
        Ok(())
    }

    pub fn export(&self, ids: Option<&[TorrentId]>) -> Result<Vec<ExportedTorrent>> {
        let selected = |id: &TorrentId| ids.is_none_or(|ids| ids.contains(id));
        self.torrents
            .iter()
            .filter(|(id, _)| selected(id))
            .map(|(id, torrent)| {
                let stored = if torrent.restoring { self.store.resume_data(id) } else { None };
                Ok(ExportedTorrent {
                    resume_data: match stored {
                        Some(data) => data,
                        None => self.keep_known_pieces(id, self.session.resume_data(id)?)?,
                    },
                    preferences: torrent.preferences.clone(),
                    needs_full_check: matches!(torrent.status.activity, Activity::CheckingFiles) && torrent.data == DataTrust::Reliable,
                })
            })
            .collect()
    }

    pub fn start(&mut self, ids: &[TorrentId], forced: bool) -> Result<()> {
        self.change_intent(ids, if forced { Intent::Forced } else { Intent::Queued })
    }

    pub fn pause(&mut self, ids: &[TorrentId]) -> Result<()> {
        self.change_intent(ids, Intent::Paused)
    }

    fn change_intent(&mut self, ids: &[TorrentId], intent: Intent) -> Result<()> {
        for id in ids {
            if matches!(intent, Intent::Queued | Intent::Forced) && self.stops_for_missing_files(id) {
                continue;
            }
            let Some(torrent) = self.torrents.get_mut(id) else { continue };
            torrent.preferences.intent = intent;
            if intent != Intent::Paused {
                torrent.move_error = None;
                if torrent.data.file_problem().is_some() {
                    self.verify_returned_files(id)?;
                    continue;
                }
            }
            self.apply_intent(id)?;
            self.request_resume_data(id);
        }
        self.save_preferences(ids)
    }

    pub fn set_priority(&mut self, ids: &[TorrentId], priority: TorrentPriority) -> Result<()> {
        for id in ids {
            let Some(torrent) = self.torrents.get_mut(id) else { continue };
            torrent.preferences.priority = priority;
            self.session.pin_mut().set_priority(id, convert::native_priority(priority))?;
            self.refresh(id)?;
        }
        self.save_preferences(ids)
    }

    pub fn set_labels(&mut self, ids: &[TorrentId], labels: Vec<String>) -> Result<()> {
        let labels = tidy_labels(labels);
        for id in ids {
            let Some(torrent) = self.torrents.get_mut(id) else { continue };
            torrent.preferences.labels.clone_from(&labels);
            self.refresh(id)?;
        }
        self.save_preferences(ids)
    }

    pub fn set_file_priorities(&mut self, id: &TorrentId, indexes: &[u32], priority: FilePriority) -> Result<()> {
        self.known(id)?;
        self.session.pin_mut().set_file_priorities(id, indexes, convert::native_file_priority(priority))?;
        self.request_resume_data(id);
        self.refresh(id)?;
        self.prepare_files_for_download(id)
    }

    pub fn set_limits(&mut self, ids: &[TorrentId], limits: &TorrentLimits) -> Result<()> {
        for id in self.existing(ids) {
            self.session.pin_mut().set_limits(&id, convert::native_limit(limits.download_limit), convert::native_limit(limits.upload_limit))?;
            self.request_resume_data(&id);
            self.refresh(&id)?;
        }
        Ok(())
    }

    pub fn move_in_queue(&mut self, ids: &[TorrentId], movement: QueueMove) -> Result<()> {
        self.refresh_all();
        let mut order = self.queue_order(|torrent| torrent.status.queue_position >= 0);
        let waiting = self.queue_order(Torrent::waits_in_queue);
        let mut reordered = queue::reorder(&waiting, &ids.iter().cloned().collect(), movement).into_iter();
        for place in order.iter_mut().filter(|id| waiting.contains(*id)) {
            if let Some(next) = reordered.next() {
                *place = next;
            }
        }
        for (position, id) in order.iter().enumerate() {
            self.session.pin_mut().set_queue_position(id, i32::try_from(position).unwrap_or(i32::MAX))?;
        }
        self.refresh_all();
        Ok(())
    }

    fn queue_order(&self, belongs: impl Fn(&Torrent) -> bool) -> Vec<TorrentId> {
        let mut queue: Vec<_> = self.torrents.iter().filter(|(_, torrent)| belongs(torrent)).map(|(id, torrent)| (torrent.status.queue_position, id)).collect();
        queue.sort();
        queue.into_iter().map(|(_, id)| id.clone()).collect()
    }

    fn number_queue(&mut self) {
        let positions: BTreeMap<_, _> = self.queue_order(Torrent::waits_in_queue).into_iter().zip(0..).collect();
        for (id, torrent) in &mut self.torrents {
            let position = positions.get(id).copied();
            if torrent.summary.queue_position != position {
                torrent.summary.queue_position = position;
                self.changed.insert(id.clone());
            }
        }
    }

    pub fn move_data(&mut self, ids: &[TorrentId], save_path: &Path, reply: Reply<()>) {
        let mut pending = PendingMove { ids: BTreeSet::new(), failure: None, reply };
        for id in self.existing(ids) {
            let Some(torrent) = self.torrents.get_mut(&id) else { continue };
            torrent.preferences.final_path = None;
            torrent.move_error = None;
            if torrent.preferences.save_path == save_path {
                continue;
            }
            match path_text(save_path).and_then(|path| Ok(self.session.pin_mut().move_data(&id, path)?)) {
                Ok(()) => {
                    torrent.moving = true;
                    pending.ids.insert(id);
                }
                Err(error) => pending.failure = Some(error.to_string()),
            }
        }
        if let Err(error) = self.save_preferences(ids) {
            pending.failure = Some(error.to_string());
        }
        self.moves.push(pending);
        self.settle_moves();
    }

    pub fn recheck(&mut self, ids: &[TorrentId]) -> Result<()> {
        for id in self.existing(ids) {
            if self.torrents.get(&id).is_some_and(|torrent| torrent.restoring || torrent.data == DataTrust::Verifying) || self.stops_for_missing_files(&id) {
                continue;
            }
            if self.torrents.get(&id).is_some_and(|torrent| torrent.data.file_problem().is_some()) {
                self.verify_returned_files(&id)?;
            } else {
                self.check_again(&id)?;
            }
        }
        Ok(())
    }

    pub fn download_missing(&mut self, ids: &[TorrentId]) -> Result<()> {
        let mut unreachable = false;
        for id in ids {
            let Some(torrent) = self.torrents.get_mut(id).filter(|torrent| torrent.data.file_problem().is_some()) else { continue };
            if !torrent.preferences.save_path.ancestors().last().is_some_and(Path::exists) {
                unreachable = true;
                continue;
            }
            if torrent.preferences.intent != Intent::Forced {
                torrent.preferences.intent = Intent::Queued;
            }
            torrent.preferences.files_went_missing = false;
            torrent.data = DataTrust::Reliable;
            self.check_again(id)?;
        }
        self.save_preferences(ids)?;
        if unreachable { Err(std::io::Error::from(std::io::ErrorKind::NotFound).into()) } else { Ok(()) }
    }

    fn check_again(&mut self, id: &TorrentId) -> Result<()> {
        if let Some(torrent) = self.torrents.get_mut(id) {
            torrent.seen_files.clear();
        }
        self.session.pin_mut().recheck(id)?;
        self.apply_intent_after_check(id)
    }

    fn verify_returned_files(&mut self, id: &TorrentId) -> Result<()> {
        let Some(torrent) = self.torrents.get_mut(id) else { return Ok(()) };
        torrent.data = DataTrust::Verifying;
        self.session.pin_mut().recheck(id)?;
        self.session.pin_mut().set_mode(id, Mode::CheckThenPause)?;
        self.refresh(id)
    }

    fn finish_verification(&mut self, id: &TorrentId) -> Result<()> {
        let complete = self.all_known_pieces_are_back(id).unwrap_or(false);
        let Some(torrent) = self.torrents.get_mut(id) else { return Ok(()) };
        if !complete {
            torrent.preferences.files_went_missing = true;
            if let Err(error) = self.save_preferences(std::slice::from_ref(id)) {
                self.save_failure = Some(error);
            }
            self.session.pin_mut().set_mode(id, Mode::Paused)?;
            self.report_file_problem(id);
            return self.refresh(id);
        }
        torrent.data = DataTrust::Reliable;
        torrent.preferences.files_went_missing = false;
        if let Err(error) = self.save_preferences(std::slice::from_ref(id)) {
            self.save_failure = Some(error);
        }
        self.apply_intent(id)
    }

    fn all_known_pieces_are_back(&self, id: &TorrentId) -> Result<bool> {
        let Some(stored) = self.store.resume_data(id) else { return Ok(true) };
        let current = self.session.resume_data(id)?;
        let piece_bytes = convert::bytes(bridge::describe(&stored)?.piece_bytes.into());
        Ok(!lost_pieces(&bridge::read_pieces(&stored)?, &bridge::read_pieces(&current)?, &self.session.files(id)?, piece_bytes))
    }

    fn scan_files(&mut self) {
        self.scan_tick = (self.scan_tick + 1) % FILE_SCAN_TICKS;
        let due: Vec<_> = self
            .torrents
            .iter()
            .enumerate()
            .filter(|(index, (_, torrent))| torrent.has_settled_files() && (index % FILE_SCAN_TICKS == self.scan_tick || torrent.summary.state == TorrentState::Downloading))
            .map(|(_, (id, _))| id.clone())
            .collect();
        for id in due {
            match self.observe_files(&id) {
                Presence::Intact => {}
                Presence::Unconfirmed(files) => {
                    let Some(torrent) = self.torrents.get_mut(&id).filter(|torrent| torrent.unconfirmed_files.is_empty()) else { continue };
                    if self.session.pin_mut().flush(&id).is_ok() {
                        torrent.unconfirmed_files = files;
                    }
                }
                Presence::Lost => self.stop_for_missing_files(&id),
            }
        }
    }

    fn observe_files(&mut self, id: &TorrentId) -> Presence {
        let files = self.session.files(id).unwrap_or_default();
        let Some(torrent) = self.torrents.get_mut(id) else { return Presence::Intact };
        let save_path = Path::new(&torrent.status.save_path);
        if torrent.status.activity == Activity::Downloading {
            return observe_download(&files, save_path, &mut torrent.seen_files);
        }
        torrent.seen_files.clear();
        damaged_files(&files, save_path).into()
    }

    fn confirm_missing_files(&mut self, id: &TorrentId) {
        let Some(torrent) = self.torrents.get_mut(id) else { return };
        let unconfirmed = std::mem::take(&mut torrent.unconfirmed_files);
        if unconfirmed.persists_in(&self.damaged_files(id)) {
            self.stop_for_damaged_files(id);
        }
    }

    fn stops_for_missing_files(&mut self, id: &TorrentId) -> bool {
        let downloading = self.torrents.get(id).is_some_and(|torrent| torrent.has_settled_files() && torrent.status.activity == Activity::Downloading && !torrent.status.paused);
        let missing = if downloading { self.observe_files(id) == Presence::Lost } else { !self.damaged_files(id).is_empty() };
        if missing && downloading {
            self.stop_for_missing_files(id);
        } else if missing {
            self.stop_for_damaged_files(id);
        }
        missing
    }

    fn stop_for_damaged_files(&mut self, id: &TorrentId) {
        self.stop_for_missing_files(id);
        self.report_file_problem(id);
        self.summarize_again(id);
    }

    fn stop_for_missing_files(&mut self, id: &TorrentId) {
        let Some(torrent) = self.torrents.get_mut(id) else { return };
        if torrent.data == DataTrust::Reliable {
            torrent.preferences.files_went_missing = true;
            let saved = self.session.resume_data(id).map_err(EngineError::from).and_then(|data| self.store.save_resume_data(id, &data));
            if let Err(error) = saved.and_then(|()| self.save_preferences(std::slice::from_ref(id))) {
                self.save_failure = Some(error);
            }
        }
        if let Some(torrent) = self.torrents.get_mut(id) {
            torrent.data = DataTrust::Missing;
            torrent.seen_files.clear();
        }
        let _ = self.session.pin_mut().set_mode(id, Mode::Paused);
        let _ = self.refresh(id);
    }

    fn report_file_problem(&mut self, id: &TorrentId) {
        if let Some(torrent) = self.torrents.get_mut(id) {
            torrent.data = DataTrust::Changed;
        }
        if !self.absent_files(id).is_empty() && let Some(torrent) = self.torrents.get_mut(id) {
            torrent.data = DataTrust::Missing;
        }
    }

    fn damaged_files(&self, id: &TorrentId) -> Damage {
        let Some(torrent) = self.torrents.get(id) else { return Damage::default() };
        if torrent.data.file_problem().is_some() {
            return Damage { absent: self.absent_files(id), ..Damage::default() };
        }
        if !torrent.has_settled_files() {
            return Damage::default();
        }
        damaged_files(&self.session.files(id).unwrap_or_default(), Path::new(&torrent.status.save_path))
    }

    fn absent_files(&self, id: &TorrentId) -> BTreeSet<u32> {
        let Some(torrent) = self.torrents.get(id) else { return BTreeSet::new() };
        let mut files = self.session.files(id).unwrap_or_default();
        if let Some(stored) = self.store.resume_data(id)
            && let (Ok(description), Ok(pieces)) = (bridge::describe(&stored), bridge::read_pieces(&stored))
        {
            mark_owned(&mut files, convert::bytes(description.piece_bytes.into()), &pieces.owned);
        }
        absent_files(&files, Path::new(&torrent.status.save_path))
    }

    pub fn reannounce(&mut self, ids: &[TorrentId]) -> Result<()> {
        for id in self.existing(ids) {
            self.session.pin_mut().reannounce(&id)?;
        }
        Ok(())
    }

    pub fn remove(&mut self, ids: &[TorrentId], reply: Reply<RemovedData>) {
        match self.begin_removal(ids) {
            Ok((ids, removed)) => {
                self.removals.push(PendingRemoval { ids, removed, reply });
                self.settle_removals();
            }
            Err(error) => drop(reply.send(Err(error))),
        }
    }

    fn begin_removal(&mut self, ids: &[TorrentId]) -> Result<(BTreeSet<TorrentId>, RemovedData)> {
        let ids: BTreeSet<TorrentId> = self.existing(ids).into_iter().collect();
        let mut removed = RemovedData::default();
        for (id, torrent) in &self.torrents {
            let save_path = PathBuf::from(&torrent.status.save_path);
            let files = self.session.files(id)?.into_iter().filter(|file| !file.padding).map(|file| save_path.join(file.path)).collect::<Vec<_>>();
            if ids.contains(id) {
                removed.torrents.push((id.clone(), DataFiles { save_path, files }));
            } else {
                removed.still_used.extend(files.iter().map(|file| path_key(file)));
            }
        }
        for id in &ids {
            self.forget(id)?;
        }
        Ok((ids, removed))
    }

    fn forget(&mut self, id: &TorrentId) -> Result<()> {
        self.store.remove(id)?;
        self.torrents.remove(id);
        self.awaited_resume_data.remove(id);
        self.changed.remove(id);
        self.removed.insert(id.clone());
        for pending in &mut self.moves {
            if pending.ids.remove(id) {
                pending.failure = Some(EngineError::NotFound.to_string());
            }
        }
        self.settle_moves();
        Ok(self.session.pin_mut().remove(id)?)
    }

    pub fn settings(&self) -> Settings {
        self.settings.clone()
    }

    pub fn apply_settings(&mut self, settings: Settings) -> Result<()> {
        self.store.save_settings(&settings)?;
        let peer_exchange_changed = self.settings.peer_exchange != settings.peer_exchange;
        self.chosen_port_unavailable &= self.settings.listen_port == settings.listen_port;
        self.settings = settings;
        self.applied_limits = speed_limits(&self.settings, LocalMinute::now());
        self.configure()?;
        let ids: Vec<_> = self.torrents.keys().cloned().collect();
        for id in &ids {
            if peer_exchange_changed {
                self.session.pin_mut().set_peer_exchange(id, self.settings.peer_exchange)?;
            }
            let released = self.torrents.get(id).is_some_and(|torrent| torrent.preferences.intent == Intent::GoalReached && !goal_reached(&self.settings, &torrent.status));
            if released {
                self.change_intent(std::slice::from_ref(id), Intent::Queued)?;
            }
        }
        self.enforce_goals(&ids);
        Ok(())
    }

    fn configure(&mut self) -> Result<()> {
        let mut config = convert::config(&self.settings, self.listen_address, self.applied_limits);
        if self.chosen_port_unavailable {
            config.listen_interfaces = convert::listen_interfaces(self.listen_address, ANY_PORT);
        }
        Ok(self.session.pin_mut().configure(&config)?)
    }

    fn restore_listening(&mut self) -> Result<()> {
        if !std::mem::take(&mut self.listening_lost) {
            return Ok(());
        }
        self.chosen_port_unavailable = true;
        self.configure()
    }

    fn apply_schedule(&mut self) -> Result<()> {
        let limits = speed_limits(&self.settings, LocalMinute::now());
        if limits == self.applied_limits {
            return Ok(());
        }
        self.applied_limits = limits;
        self.configure()
    }

    fn restore(&mut self, stored: StoredTorrent) -> Result<()> {
        let StoredTorrent { id, source, preferences, counters } = stored;
        let save_path = path_text(&preferences.save_path)?.to_owned();
        let options = |mode: Mode, discard_pieces: bool, minimum_counters: Counters| AddOptions {
            save_path: save_path.clone(),
            file_priorities: Vec::new(),
            priority: convert::native_priority(preferences.priority),
            mode,
            peer_exchange: self.settings.peer_exchange,
            discard_pieces,
            minimum_counters,
        };
        let saved = self.store.resume_data(&id).filter(|data| bridge::describe(data).is_ok_and(|description| description.id == id));
        let restoring = saved.is_some();
        if let Some(data) = saved {
            self.session.pin_mut().add(&data, &options(Mode::Paused, false, counters))?;
        } else {
            let mode = if matches!(preferences.intent, Intent::Paused | Intent::GoalReached) { Mode::CheckThenPause } else { native_mode(preferences.intent) };
            self.session.pin_mut().add(&source, &options(mode, true, counters))?;
        }
        self.track(id, preferences, restoring)
    }

    fn insert(&mut self, resume_data: &[u8], preferences: Preferences, file_priorities: Vec<u8>, mode: Mode, discard_pieces: bool, minimum_counters: Counters) -> Result<()> {
        let options = AddOptions {
            save_path: path_text(&preferences.save_path)?.to_owned(),
            file_priorities,
            priority: convert::native_priority(preferences.priority),
            mode,
            peer_exchange: self.settings.peer_exchange,
            discard_pieces,
            minimum_counters,
        };
        let id = self.session.pin_mut().add(resume_data, &options)?;
        let recorded = self.session.resume_data(&id).map_err(EngineError::from).and_then(|source| {
            let counters = convert::status_counters(&self.session.status(&id)?);
            self.store.insert(&StoredTorrent { id: id.clone(), source, preferences: preferences.clone(), counters })
        });
        if let Err(error) = recorded {
            let _ = self.session.pin_mut().remove(&id);
            return Err(error);
        }
        self.track(id.clone(), preferences, false)?;
        self.removed.remove(&id);
        Ok(())
    }

    fn track(&mut self, id: TorrentId, preferences: Preferences, restoring: bool) -> Result<()> {
        let status = self.session.status(&id)?;
        let summary = summarize(&Observation { preferences: &preferences, status: &status, file_problem: None, moving: false, move_error: None, queue_position: None });
        self.torrents.insert(id.clone(), Torrent { preferences, status, summary, facts: None, restoring, data: DataTrust::Reliable, seen_files: SeenFiles::new(), unconfirmed_files: Damage::default(), moving: false, move_error: None, stored_position: None, recovery: RecoverySchedule::default() });
        self.changed.insert(id);
        Ok(())
    }

    fn apply_intent(&mut self, id: &TorrentId) -> Result<()> {
        let Some(torrent) = self.torrents.get(id) else { return Ok(()) };
        if !torrent.restoring && torrent.data == DataTrust::Reliable {
            self.prepare_files_for_download(id)?;
            self.session.pin_mut().set_mode(id, native_mode(torrent.preferences.intent))?;
        }
        self.refresh(id)
    }

    fn prepare_files_for_download(&self, id: &TorrentId) -> Result<()> {
        let Some(torrent) = self.torrents.get(id) else { return Ok(()) };
        let downloads = matches!(torrent.preferences.intent, Intent::Queued | Intent::Forced);
        if downloads && torrent.has_settled_files() && torrent.status.completed_bytes < torrent.status.wanted_bytes {
            allow_downloading_into(&self.session.files(id)?, Path::new(&torrent.status.save_path));
        }
        Ok(())
    }

    fn apply_intent_after_check(&mut self, id: &TorrentId) -> Result<()> {
        let Some(torrent) = self.torrents.get(id) else { return Ok(()) };
        let mode = match torrent.preferences.intent {
            Intent::Paused | Intent::GoalReached => Mode::CheckThenPause,
            intent => native_mode(intent),
        };
        self.session.pin_mut().set_mode(id, mode)?;
        self.refresh(id)
    }

    fn known(&self, id: &TorrentId) -> Result<()> {
        if self.torrents.contains_key(id) { Ok(()) } else { Err(EngineError::NotFound) }
    }

    fn existing(&self, ids: &[TorrentId]) -> Vec<TorrentId> {
        ids.iter().filter(|id| self.torrents.contains_key(*id)).cloned().collect()
    }

    fn save_preferences(&mut self, ids: &[TorrentId]) -> Result<()> {
        let changes: Vec<_> = ids.iter().filter_map(|id| self.torrents.get(id).map(|torrent| (id, &torrent.preferences))).collect();
        self.store.update_preferences(&changes)
    }

    fn save_counters(&mut self) -> Result<()> {
        let changes: Vec<_> = self.torrents.iter().map(|(id, torrent)| (id, convert::status_counters(&torrent.status))).collect();
        self.store.update_counters(&changes)
    }

    fn save_queue(&mut self) -> Result<()> {
        let changes: Vec<_> = self
            .torrents
            .iter()
            .map(|(id, torrent)| (id, torrent.stored_position, (torrent.status.queue_position >= 0).then_some(i64::from(torrent.status.queue_position))))
            .filter(|(_, stored, current)| stored != current)
            .map(|(id, _, current)| (id.clone(), current))
            .collect();
        if changes.is_empty() {
            return Ok(());
        }
        self.store.update_queue(&changes)?;
        for (id, position) in changes {
            if let Some(torrent) = self.torrents.get_mut(&id) {
                torrent.stored_position = position;
            }
        }
        Ok(())
    }

    fn is_restored(&self, id: &TorrentId) -> bool {
        self.torrents.get(id).is_some_and(|torrent| !torrent.restoring)
    }

    fn keep_known_pieces(&self, id: &TorrentId, resume_data: Vec<u8>) -> Result<Vec<u8>> {
        if self.torrents.get(id).is_none_or(|torrent| torrent.data == DataTrust::Reliable) {
            return Ok(resume_data);
        }
        Ok(match self.store.resume_data(id) {
            Some(stored) => bridge::with_pieces_of(&resume_data, &stored)?,
            None => resume_data,
        })
    }

    fn request_resume_data(&mut self, id: &TorrentId) {
        self.await_resume_data(id, false);
    }

    fn request_all_resume_data(&mut self, only_if_modified: bool) {
        let ids: Vec<_> = self.torrents.keys().cloned().collect();
        ids.iter().for_each(|id| self.await_resume_data(id, only_if_modified));
    }

    fn await_resume_data(&mut self, id: &TorrentId, only_if_modified: bool) {
        if self.is_restored(id) && self.session.pin_mut().request_resume_data(id, only_if_modified).is_ok() {
            *self.awaited_resume_data.entry(id.clone()).or_default() += 1;
        }
    }

    fn receive_resume_data(&mut self, id: &TorrentId) {
        if let Some(count) = self.awaited_resume_data.get_mut(id) {
            *count -= 1;
            if *count == 0 {
                self.awaited_resume_data.remove(id);
            }
        }
    }

    fn save_everything(&mut self, messages: &Receiver<Message>, deadline: Instant) -> Result<()> {
        self.discard_preview(|_| true);
        self.refresh_all();
        self.save_queue()?;
        self.session.pin_mut().pause_all()?;
        self.save_failure = None;
        self.request_all_resume_data(false);
        self.save_counters()?;
        while !self.awaited_resume_data.is_empty() || self.torrents.values().any(|torrent| torrent.moving) {
            match messages.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(Message::NativeEvents) => self.handle_events(),
                Ok(_) => {}
                Err(_) if self.awaited_resume_data.is_empty() => break,
                Err(_) => return Err(EngineError::ShutdownTimeout),
            }
        }
        self.save_failure.take().map_or(Ok(()), Err)
    }

    fn refresh(&mut self, id: &TorrentId) -> Result<()> {
        let status = self.session.status(id)?;
        self.observe(status);
        Ok(())
    }

    fn refresh_all(&mut self) {
        let Ok(statuses) = self.session.statuses() else { return };
        let ids: Vec<_> = statuses.iter().map(|status| status.id.clone()).collect();
        statuses.into_iter().for_each(|status| self.observe(status));
        self.enforce_goals(&ids);
    }

    fn observe(&mut self, status: Status) {
        let id = status.id.clone();
        let Some(torrent) = self.torrents.get_mut(&id) else { return };
        torrent.status = status;
        self.summarize_again(&id);
    }

    fn summarize_again(&mut self, id: &TorrentId) {
        let Some(torrent) = self.torrents.get_mut(id) else { return };
        let summary = summarize(&Observation {
            preferences: &torrent.preferences,
            status: &torrent.status,
            file_problem: torrent.data.file_problem(),
            moving: torrent.moving,
            move_error: torrent.move_error.as_deref(),
            queue_position: torrent.summary.queue_position,
        });
        if summary != torrent.summary {
            torrent.summary = summary;
            self.changed.insert(id.clone());
        }
    }

    fn enforce_goals(&mut self, ids: &[TorrentId]) {
        let reached: Vec<_> = ids
            .iter()
            .filter(|id| self.torrents.get(*id).is_some_and(|torrent| torrent.preferences.intent == Intent::Queued && !torrent.restoring && torrent.data == DataTrust::Reliable && goal_reached(&self.settings, &torrent.status)))
            .cloned()
            .collect();
        if !reached.is_empty() {
            let _ = self.change_intent(&reached, Intent::GoalReached);
        }
    }

    fn publish(&mut self) {
        let _ = self.save_queue();
        self.number_queue();
        let rate = |select: fn(&TorrentSummary) -> u64| self.torrents.values().map(|torrent| select(&torrent.summary)).sum();
        let stats = SessionStats {
            download_rate: rate(|summary| summary.download_rate),
            upload_rate: rate(|summary| summary.upload_rate),
            downloaded_bytes: convert::bytes(self.statistics.downloaded_bytes),
            uploaded_bytes: convert::bytes(self.statistics.uploaded_bytes),
            dht_nodes: convert::bytes(self.statistics.dht_nodes),
            listen_port: (self.statistics.listen_port != 0).then_some(self.statistics.listen_port),
        };
        let changed: Vec<_> = std::mem::take(&mut self.changed).iter().filter_map(|id| self.torrents.get(id).map(|torrent| torrent.summary.clone())).collect();
        let removed: Vec<_> = std::mem::take(&mut self.removed).into_iter().collect();
        if changed.is_empty() && removed.is_empty() && self.published_stats.as_ref() == Some(&stats) {
            return;
        }
        self.published_stats = Some(stats.clone());
        (self.on_update)(TorrentUpdate { changed, removed, stats });
    }

    fn handle_events(&mut self) {
        let Ok(events) = self.session.pin_mut().events() else { return };
        for event in events {
            self.handle_event(event);
        }
        self.settle_moves();
        self.settle_removals();
    }

    fn handle_event(&mut self, event: Event) {
        let Event { kind, id, text, data, statuses, statistics } = event;
        match kind {
            EventKind::Statuses => {
                let ids: Vec<_> = statuses.iter().map(|status| status.id.clone()).collect();
                for status in statuses {
                    let interrupted_check = status.activity == Activity::CheckingFiles;
                    let id = status.id.clone();
                    self.observe(status);
                    if interrupted_check {
                        self.continue_check(&id);
                    }
                }
                self.enforce_goals(&ids);
            }
            EventKind::Statistics => {
                self.statistics = statistics;
                self.listening_lost = self.statistics.listen_port == 0;
                self.publish();
            }
            EventKind::ResumeData => {
                self.receive_resume_data(&id);
                if self.is_restored(&id) && let Err(error) = self.keep_known_pieces(&id, data).and_then(|data| self.store.save_resume_data(&id, &data)) {
                    self.save_failure = Some(error);
                }
            }
            EventKind::ResumeDataUnavailable => self.receive_resume_data(&id),
            EventKind::ResumeDataRejected => {
                if let Some(torrent) = self.torrents.get_mut(&id).filter(|torrent| torrent.restoring) {
                    torrent.restoring = false;
                    self.report_file_problem(&id);
                    self.summarize_again(&id);
                }
            }
            EventKind::Checked => {
                if let Some(torrent) = self.torrents.get_mut(&id).filter(|torrent| torrent.restoring) {
                    torrent.restoring = false;
                    let went_missing = torrent.preferences.files_went_missing;
                    let _ = self.refresh(&id);
                    if !self.stops_for_missing_files(&id) {
                        let _ = if went_missing { self.verify_returned_files(&id) } else { self.apply_intent(&id) };
                    }
                } else if self.torrents.get(&id).is_some_and(|torrent| torrent.data == DataTrust::Verifying) {
                    let _ = self.finish_verification(&id);
                }
                let _ = self.refresh(&id).and_then(|()| self.prepare_files_for_download(&id));
                if let Some(torrent) = self.torrents.get_mut(&id) {
                    torrent.recovery = RecoverySchedule::starting_at(Instant::now());
                }
                self.recover_due_pieces();
                self.request_resume_data(&id);
            }
            EventKind::Finished => {
                let _ = self.move_to_final_path(&id);
                self.request_resume_data(&id);
                let _ = self.refresh(&id);
            }
            EventKind::PieceFailed => {
                if let Some(torrent) = self.torrents.get_mut(&id) {
                    torrent.recovery.hurry(Instant::now());
                }
                self.recover_due_pieces();
            }
            EventKind::Flushed => self.confirm_missing_files(&id),
            EventKind::Moved => self.finish_move(&id),
            EventKind::MoveFailed => {
                for pending in self.moves.iter_mut().filter(|pending| pending.ids.contains(&id)) {
                    pending.ids.remove(&id);
                    pending.failure = Some(text.clone());
                }
                if let Some(torrent) = self.torrents.get_mut(&id) {
                    torrent.moving = false;
                    torrent.move_error = Some(EngineError::MoveFailed(text).to_string());
                    self.summarize_again(&id);
                }
            }
            EventKind::Metadata => self.finish_preview(&id, data),
            EventKind::MetadataUnusable => self.fail_preview(&id, &text),
            EventKind::Removed => {
                for pending in &mut self.removals {
                    pending.ids.remove(&id);
                }
            }
            _ => {}
        }
    }

    fn recover_due_pieces(&mut self) {
        let now = Instant::now();
        let due: Vec<_> = self.torrents.iter().filter(|(_, torrent)| torrent.recovery.is_due(now)).map(|(id, _)| id.clone()).collect();
        for id in due {
            let _ = self.recover_missing_pieces(&id);
        }
    }

    fn recover_missing_pieces(&mut self, id: &TorrentId) -> Result<()> {
        self.refresh(id)?;
        let Some(torrent) = self.torrents.get_mut(id).filter(|torrent| torrent.has_settled_files()) else { return Ok(()) };
        torrent.recovery.record_attempt(Instant::now());
        if torrent.status.completed_bytes >= torrent.status.wanted_bytes {
            torrent.recovery.rest(Instant::now());
            return Ok(());
        }
        let save_path = PathBuf::from(&torrent.status.save_path);
        let resume_data = self.session.resume_data(id)?;
        let piece_bytes = convert::bytes(bridge::describe(&resume_data)?.piece_bytes.into());
        let Some(missing) = MissingPieces::beside_skipped_files(self.session.files(id)?, &bridge::read_pieces(&resume_data)?, piece_bytes, save_path.clone()) else {
            torrent.recovery.finish();
            return Ok(());
        };
        let (id, messages) = (id.clone(), self.messages.clone());
        thread::Builder::new().name("recovery".to_owned()).spawn(move || {
            missing.recover(|piece, data| {
                let (id, save_path) = (id.clone(), save_path.clone());
                let _ = messages.send(Message::Call(Box::new(move |worker| worker.add_recovered_piece(&id, &save_path, piece, &data))));
            });
        })?;
        Ok(())
    }

    fn add_recovered_piece(&mut self, id: &TorrentId, save_path: &Path, piece: usize, data: &[u8]) {
        let is_unchanged = self.torrents.get(id).is_some_and(|torrent| torrent.has_settled_files() && Path::new(&torrent.status.save_path) == save_path);
        if is_unchanged && let Ok(piece) = i32::try_from(piece) {
            let _ = self.session.pin_mut().add_piece(id, piece, data);
        }
    }

    fn continue_check(&mut self, id: &TorrentId) {
        if let Some(torrent) = self.torrents.get_mut(id).filter(|torrent| torrent.restoring) {
            torrent.restoring = false;
            let _ = self.apply_intent_after_check(id);
        }
    }

    fn move_to_final_path(&mut self, id: &TorrentId) -> Result<()> {
        let Some(final_path) = self.torrents.get(id).and_then(|torrent| torrent.preferences.final_path.clone()) else { return Ok(()) };
        self.session.pin_mut().move_data(id, path_text(&final_path)?)?;
        if let Some(torrent) = self.torrents.get_mut(id) {
            torrent.moving = true;
        }
        Ok(())
    }

    fn finish_move(&mut self, id: &TorrentId) {
        let _ = self.refresh(id);
        for pending in &mut self.moves {
            pending.ids.remove(id);
        }
        if let Some(torrent) = self.torrents.get_mut(id) {
            torrent.moving = false;
            torrent.seen_files.clear();
            torrent.preferences.save_path = PathBuf::from(&torrent.status.save_path);
            torrent.preferences.final_path.take_if(|path| *path == torrent.preferences.save_path);
            torrent.move_error = None;
            let _ = self.save_preferences(std::slice::from_ref(id));
        }
        self.summarize_again(id);
        self.request_resume_data(id);
    }

    fn finish_preview(&mut self, id: &TorrentId, resume_data: Vec<u8>) {
        let Some(preview) = self.previews.iter_mut().find(|preview| preview.id == *id && preview.resume_data.is_none()) else { return };
        let description = bridge::describe(&resume_data);
        if let Ok(description) = &description {
            preview.id.clone_from(&description.id);
        }
        preview.resume_data = Some(resume_data);
        let already_added = self.torrents.contains_key(&preview.id);
        let result = description.map(|description| convert::preview(description, already_added)).map_err(|error| error.to_string());
        for reply in preview.waiting.drain(..) {
            let _ = reply.send(result.clone().map_err(EngineError::InvalidTorrent));
        }
        let _ = self.session.pin_mut().remove(id);
    }

    fn fail_preview(&mut self, id: &TorrentId, reason: &str) {
        for preview in self.previews.extract_if(.., |preview| preview.id == *id && preview.resume_data.is_none()) {
            let _ = self.session.pin_mut().remove(id);
            for reply in preview.waiting {
                let _ = reply.send(Err(EngineError::InvalidTorrent(reason.to_owned())));
            }
        }
    }

    fn settle_moves(&mut self) {
        for pending in self.moves.extract_if(.., |pending| pending.ids.is_empty()) {
            let _ = pending.reply.send(pending.failure.map_or(Ok(()), |failure| Err(EngineError::MoveFailed(failure))));
        }
    }

    fn settle_removals(&mut self) {
        for pending in self.removals.extract_if(.., |pending| pending.ids.is_empty()) {
            let _ = pending.reply.send(Ok(pending.removed));
        }
    }
}

fn native_mode(intent: Intent) -> Mode {
    match intent {
        Intent::Paused | Intent::GoalReached => Mode::Paused,
        Intent::Queued => Mode::Queued,
        Intent::Forced => Mode::Forced,
    }
}

fn tidy_labels(labels: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    labels.into_iter().map(|label| label.trim().to_owned()).filter(|label| !label.is_empty() && seen.insert(label.to_lowercase())).collect()
}
