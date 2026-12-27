mod bridge;
mod convert;
mod error;
mod mask;
mod presence;
mod queue;
mod recovery;
mod removal;
mod schedule;
mod store;
mod summary;
mod utorrent_part_file;
mod verify;
mod worker;
mod write_protection;

use std::fs;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use model::{
    AddRequest, FilePriority, QueueMove, Settings, TorrentDetails, TorrentId, TorrentLimits, TorrentPreview, TorrentPriority, TorrentRecord, TorrentSource,
    TorrentSummary, TorrentUpdate, Verification,
};

pub use error::{EngineError, Result};
pub use removal::RemovedTorrent;

use worker::{Environment, ImportedTorrent, Message, Reply, UpdateHandler, Worker};

const DROP_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportOutcome {
    Verified,
    CheckingAllData,
}

pub struct Engine {
    messages: Sender<Message>,
    closed: Mutex<Option<Receiver<()>>>,
}

impl Engine {
    pub fn start(data_dir: &Path, default_settings: Settings, on_update: impl FnMut(TorrentUpdate) + Send + 'static) -> Result<Self> {
        Self::start_in(Environment { data_dir: data_dir.to_path_buf(), default_settings, listen_address: None }, Box::new(on_update))
    }

    fn start_in(environment: Environment, on_update: UpdateHandler) -> Result<Self> {
        let (messages, inbox) = mpsc::channel();
        let (started, start_result) = mpsc::channel();
        let (running, closed) = mpsc::channel();
        let wake = messages.clone();
        thread::Builder::new().name("engine".to_owned()).spawn(move || {
            let _running: Sender<()> = running;
            match Worker::open(environment, wake, on_update) {
                Ok(worker) => {
                    let _ = started.send(Ok(()));
                    worker.run(&inbox);
                }
                Err(error) => drop(started.send(Err(error))),
            }
        })?;
        start_result.recv().map_err(|_| EngineError::Stopped)??;
        Ok(Self { messages, closed: Mutex::new(Some(closed)) })
    }

    pub fn list(&self) -> Result<Vec<TorrentSummary>> {
        self.call(|worker| Ok(worker.list()))
    }

    pub fn unreadable_torrents(&self) -> Result<Vec<TorrentId>> {
        self.call(|worker| Ok(worker.unreadable()))
    }

    pub fn details(&self, id: TorrentId) -> Result<TorrentDetails> {
        self.call(move |worker| worker.details(&id))
    }

    pub fn preview(&self, source: TorrentSource) -> Result<TorrentPreview> {
        match &source {
            TorrentSource::File { path } => {
                let resume_data = bridge::read_torrent_file(&fs::read(path)?).map_err(|error| EngineError::InvalidTorrent(error.to_string()))?;
                self.call(move |worker| worker.preview_file(source, resume_data))
            }
            TorrentSource::Magnet { uri } => {
                let uri = uri.clone();
                self.request(move |worker, reply| worker.preview_magnet(&uri, reply))
            }
        }
    }

    pub fn cancel_preview(&self, source: TorrentSource) -> Result<()> {
        self.call(move |worker| {
            worker.cancel_preview(&source);
            Ok(())
        })
    }

    pub fn add(&self, request: AddRequest) -> Result<()> {
        self.call(move |worker| worker.add(request))
    }

    pub fn start_torrents(&self, ids: Vec<TorrentId>, forced: bool) -> Result<()> {
        self.call(move |worker| worker.start(&ids, forced))
    }

    pub fn pause_torrents(&self, ids: Vec<TorrentId>) -> Result<()> {
        self.call(move |worker| worker.pause(&ids))
    }

    pub fn remove_torrents(&self, ids: Vec<TorrentId>) -> Result<Vec<RemovedTorrent>> {
        let removed = self.request(move |worker, reply| worker.remove(&ids, reply))?;
        Ok(removed.torrents.into_iter().map(|(id, data)| RemovedTorrent { id, paths: removal::deletable_paths(&data, &removed.still_used) }).collect())
    }

    pub fn set_torrent_priority(&self, ids: Vec<TorrentId>, priority: TorrentPriority) -> Result<()> {
        self.call(move |worker| worker.set_priority(&ids, priority))
    }

    pub fn set_file_priorities(&self, id: TorrentId, indexes: Vec<u32>, priority: FilePriority) -> Result<()> {
        self.call(move |worker| worker.set_file_priorities(&id, &indexes, priority))
    }

    pub fn set_torrent_limits(&self, ids: Vec<TorrentId>, limits: TorrentLimits) -> Result<()> {
        self.call(move |worker| worker.set_limits(&ids, &limits))
    }

    pub fn set_torrent_labels(&self, ids: Vec<TorrentId>, labels: Vec<String>) -> Result<()> {
        self.call(move |worker| worker.set_labels(&ids, labels))
    }

    pub fn move_in_queue(&self, ids: Vec<TorrentId>, movement: QueueMove) -> Result<()> {
        self.call(move |worker| worker.move_in_queue(&ids, movement))
    }

    pub fn move_torrent_data(&self, ids: Vec<TorrentId>, save_path: &Path) -> Result<()> {
        let save_path = save_path.to_path_buf();
        self.request(move |worker, reply| worker.move_data(&ids, &save_path, reply))
    }

    pub fn recheck_torrents(&self, ids: Vec<TorrentId>) -> Result<()> {
        self.call(move |worker| worker.recheck(&ids))
    }

    pub fn download_missing_files(&self, ids: Vec<TorrentId>) -> Result<()> {
        self.call(move |worker| worker.download_missing(&ids))
    }

    pub fn reannounce_torrents(&self, ids: Vec<TorrentId>) -> Result<()> {
        self.call(move |worker| worker.reannounce(&ids))
    }

    pub fn settings(&self) -> Result<Settings> {
        self.call(|worker| Ok(worker.settings()))
    }

    pub fn apply_settings(&self, settings: Settings) -> Result<()> {
        self.call(move |worker| worker.apply_settings(settings))
    }

    pub fn import(&self, record: &TorrentRecord, overwrite: bool) -> Result<ImportOutcome> {
        let resume_data = bridge::write_record(&convert::native_record(record)?).map_err(|error| EngineError::InvalidTorrent(error.to_string()))?;
        let id = bridge::describe(&resume_data)?.id;
        let intact = record.verification == Verification::SamplePieces && verify::owned_data_is_intact(&resume_data, &record.save_path)?;
        let imported = ImportedTorrent { resume_data, priority: record.priority, labels: record.labels.clone(), intact };
        self.call(move |worker| worker.import(&id, imported, overwrite))?;
        Ok(if intact { ImportOutcome::Verified } else { ImportOutcome::CheckingAllData })
    }

    pub fn export(&self, ids: Option<Vec<TorrentId>>) -> Result<Vec<TorrentRecord>> {
        let exported = self.call(move |worker| worker.export(ids.as_deref()))?;
        exported
            .into_iter()
            .map(|torrent| {
                let description = bridge::describe(&torrent.resume_data)?;
                let record = bridge::read_record(&torrent.resume_data)?;
                let verification = if torrent.needs_full_check { Verification::FullCheck } else { Verification::SamplePieces };
                Ok(convert::exported_record(description, torrent.resume_data, record, torrent.preferences, verification))
            })
            .collect()
    }

    pub fn shutdown(&self, timeout: Duration) -> Result<()> {
        let Some(closed) = self.closed.lock().unwrap_or_else(PoisonError::into_inner).take() else { return Ok(()) };
        let deadline = Instant::now() + timeout;
        let (saved, save_result) = mpsc::channel();
        self.messages.send(Message::Shutdown { deadline, saved }).map_err(|_| EngineError::Stopped)?;
        let remaining = || deadline.saturating_duration_since(Instant::now());
        save_result.recv_timeout(remaining()).map_err(|error| if error == RecvTimeoutError::Timeout { EngineError::ShutdownTimeout } else { EngineError::Stopped })??;
        let _ = closed.recv_timeout(remaining());
        Ok(())
    }

    fn call<T: Send + 'static>(&self, action: impl FnOnce(&mut Worker) -> Result<T> + Send + 'static) -> Result<T> {
        self.request(move |worker, reply| drop(reply.send(action(worker))))
    }

    fn request<T: Send + 'static>(&self, action: impl FnOnce(&mut Worker, Reply<T>) + Send + 'static) -> Result<T> {
        let (reply, result) = mpsc::channel();
        self.messages.send(Message::Call(Box::new(move |worker| action(worker, reply)))).map_err(|_| EngineError::Stopped)?;
        result.recv().map_err(|_| EngineError::Stopped)?
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.shutdown(DROP_TIMEOUT);
    }
}

#[cfg(test)]
mod tests;
