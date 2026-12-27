use logic::commands::{Action, eligible, ids_of, label_changes, startable};
use model::{QueueMove, TorrentId, TorrentPriority};
use ui::Point;

use crate::app::{App, Popup, Request, TorrentMenu, TorrentQuestion};
use crate::errors::engine_error;

impl App {
    pub fn can(&self, action: Action) -> bool {
        self.shown.rows.iter().any(|torrent| self.selection.selected.contains(&torrent.id) && action.allows(torrent))
    }

    pub fn selected_ids(&self) -> Vec<TorrentId> {
        ids_of(&self.selected())
    }

    fn guarded(&self, action: Action, work: impl FnOnce(&engine::Engine, Vec<TorrentId>) -> engine::Result<()> + Send + 'static) {
        let ids = ids_of(&eligible(action, &self.selected()));
        if !ids.is_empty() {
            self.order(move |engine| work(engine, ids));
        }
    }

    pub fn start_selected(&mut self, forced: bool) {
        let ids = startable(&self.selected(), forced);
        if !ids.is_empty() {
            self.order(move |engine| engine.start_torrents(ids, forced));
        }
        self.question(TorrentQuestion::MissingFiles);
    }

    pub fn pause_selected(&self) {
        self.guarded(Action::Pause, |engine, ids| engine.pause_torrents(ids));
    }

    pub fn recheck_selected(&self) {
        self.guarded(Action::Recheck, |engine, ids| engine.recheck_torrents(ids));
    }

    pub fn reannounce_selected(&self) {
        self.guarded(Action::Reannounce, |engine, ids| engine.reannounce_torrents(ids));
    }

    pub fn move_selected_in_queue(&self, movement: QueueMove) {
        self.guarded(Action::MoveInQueue, move |engine, ids| engine.move_in_queue(ids, movement));
    }

    pub fn set_selected_priority(&self, priority: TorrentPriority) {
        let ids = self.selected_ids();
        self.order(move |engine| engine.set_torrent_priority(ids, priority));
    }

    pub fn label_selected(&self, label: &str, present: bool) {
        let changes = label_changes(&self.selected(), label, present);
        self.attempt(move |program| changes.into_iter().try_for_each(|(ids, labels)| program.engine.set_torrent_labels(ids, labels)).map_err(engine_error));
    }

    pub fn open_selected_folder(&self) {
        if let [id] = &self.selected_ids()[..] {
            let id = id.clone();
            self.attempt(move |program| program.open_torrent_folder(id));
        }
    }

    pub fn question(&mut self, question: TorrentQuestion) {
        let selected = self.selected();
        let torrents = match question {
            TorrentQuestion::Move => eligible(Action::MoveData, &selected),
            TorrentQuestion::MissingFiles => eligible(Action::MissingFiles, &selected),
            TorrentQuestion::Remove { .. } | TorrentQuestion::Limits => selected,
        };
        if !torrents.is_empty() {
            self.ask(Request::Torrent(question, torrents));
        }
    }

    pub fn open_menu(&mut self, menu: TorrentMenu, position: Point) {
        if !self.selected_ids().is_empty() {
            self.new_label.clear();
            self.popup = Some(Popup::Torrent(menu, position));
        }
    }
}
