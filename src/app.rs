use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use logic::columns::TORRENT_COLUMNS;
use logic::commands::{Action, eligible};
use logic::filters::{Counts, LabelFilter, StatusFilter, count, filter};
use logic::listing::Listing;
use logic::rate_history::{RateHistory, RateSample};
use logic::row_selection::RowSelection;
use logic::sort_rows::sort_rows;
use logic::status::Listed;
use model::{FilePriority, SessionStats, Settings, TorrentId, TorrentSource, TorrentSummary, TorrentUpdate};
use ui::{Context, Delegate, Frame, Node, Palette, Point, Sender, Theme, WindowCommand};

use crate::closing::Closing;
use crate::components::file_tree::FileList;
use crate::components::toast::Toast;
use crate::errors::{Answer, UNEXPECTED, engine_error};
use crate::features::add_torrent::AddDialog;
use crate::features::export_dialog::ExportDialog;
use crate::features::import_panel::ImportPanel;
use crate::features::main_window::details::Details;
use crate::features::settings_dialog::SettingsDialog;
use crate::features::setup_wizard::SetupWizard;
use crate::features::torrent_dialogs::TorrentDialog;
use crate::launch::{Launch, torrent_file};
use crate::program::Program;
use crate::stored_layout::StoredLayout;
use crate::updating::{UpdateState, Updating};
use crate::{features, paths};

pub const SESSION_SERIES: &str = "";
const QUIT_TIMEOUT: Duration = Duration::from_secs(20);
const SESSION_END_TIMEOUT: Duration = Duration::from_secs(4);
const FREE_SPACE_DELAY: Duration = Duration::from_millis(250);
pub const TRAY_MENU: [&str; 6] = ["Megnyitás", "", "Összes leállítása", "Összes indítása", "", "Kilépés"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TorrentMenu {
    Actions,
    Priority,
    Queue,
    Labels,
}

pub enum Popup {
    Torrent(TorrentMenu, Point),
    Columns(Point),
    FilePriority { list: FileList, indexes: Vec<u32>, current: Option<FilePriority>, position: Point },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TorrentQuestion {
    Remove { trash_data: bool },
    Move,
    Limits,
    MissingFiles,
}

pub enum Request {
    Add(Option<TorrentSource>),
    Import,
    Export(Option<Vec<TorrentId>>),
    Settings,
    Torrent(TorrentQuestion, Vec<Listed>),
}

pub enum Dialog {
    Add(AddDialog),
    Import(ImportPanel),
    Export(ExportDialog),
    Settings(SettingsDialog),
    Torrent(TorrentDialog),
}

#[derive(Default)]
pub struct Submission {
    pub busy: bool,
    pub error: Option<String>,
}

#[derive(Default)]
pub struct Shown {
    pub rows: Vec<Listed>,
    pub ids: Vec<String>,
    pub counts: Counts,
    pub labels: Vec<String>,
    pub missing: Vec<Listed>,
}

#[derive(Default)]
struct FreeSpace {
    path: String,
    bytes: Option<u64>,
}

pub struct Loaded {
    pub program: Arc<Program>,
    pub torrents: Answer<Vec<TorrentSummary>>,
    pub unreadable: usize,
    pub updating: Option<Updating>,
}

#[derive(Default)]
pub struct App {
    pub sender: Sender<Self>,
    pub program: Option<Arc<Program>>,
    pub settings: Option<Settings>,
    pub listing: Listing,
    pub loaded: bool,
    pub list_error: Option<String>,
    early: Vec<TorrentUpdate>,
    pub stats: Option<SessionStats>,
    pub history: RateHistory,
    pub unreadable: usize,
    pub stored: StoredLayout,
    pub status: StatusFilter,
    pub label: LabelFilter,
    pub search: String,
    pub selection: RowSelection,
    pub shown: Shown,
    pub sidebar_open: bool,
    pub popup: Option<Popup>,
    pub new_label: String,
    pub resized_width: f32,
    pub details_bottom: f32,
    pub details: Details,
    requests: VecDeque<Request>,
    pub dialog: Option<Dialog>,
    pub dialog_number: u64,
    pub wizard: Option<SetupWizard>,
    free_space: FreeSpace,
    pub toast: Toast,
    pub closing: Closing,
    pub updating: Option<Updating>,
    pub update: Option<UpdateState>,
    pub dismissed_update: Option<String>,
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_millis() as i64)
}

impl App {
    pub fn new(sender: Sender<Self>, data_dir: &Path, sources: Vec<TorrentSource>) -> Self {
        let mut app = Self { sender, stored: StoredLayout::load(data_dir), ..Self::default() };
        app.open(sources);
        app
    }

    pub fn after(&self, delay: Duration, action: impl FnOnce(&mut Self, &mut Context) + Send + 'static) {
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            std::thread::sleep(delay);
            sender.send(action);
        });
    }

    pub fn run<T: Send + 'static>(&self, work: impl FnOnce(&Program) -> Answer<T> + Send + 'static, done: impl FnOnce(&mut Self, &mut Context, Answer<T>) + Send + 'static) {
        let Some(program) = self.program.clone() else { return };
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            let answer = catch_unwind(AssertUnwindSafe(|| work(&program))).unwrap_or_else(|_| Err(UNEXPECTED.to_owned()));
            sender.send(move |app, context| done(app, context, answer));
        });
    }

    pub fn attempt(&self, work: impl FnOnce(&Program) -> Answer<()> + Send + 'static) {
        self.run(work, |app, _, answer| {
            if let Err(error) = answer {
                app.notify(error);
            }
        });
    }

    pub fn order(&self, work: impl FnOnce(&engine::Engine) -> engine::Result<()> + Send + 'static) {
        self.attempt(|program| work(&program.engine).map_err(engine_error));
    }

    pub fn submit<T: Send + 'static>(
        &mut self,
        place: fn(&mut Self) -> Option<&mut Submission>,
        work: impl FnOnce(&Program) -> Answer<T> + Send + 'static,
        done: impl FnOnce(&mut Self, &mut Context, T) + Send + 'static,
    ) {
        let Some(submission) = place(self).filter(|submission| !submission.busy) else { return };
        *submission = Submission { busy: true, error: None };
        let number = self.dialog_number;
        self.run(work, move |app, context, answer| {
            app.settings = app.program.as_ref().map(|program| program.settings());
            if app.dialog_number != number {
                return;
            }
            if let Some(submission) = place(app) {
                *submission = Submission { busy: false, error: answer.as_ref().err().cloned() };
            }
            if let Ok(value) = answer {
                done(app, context, value);
            }
        });
    }

    pub fn start(&mut self, context: &mut Context, loaded: Loaded) {
        let settings = loaded.program.settings();
        self.stats = self.stats.take().or_else(|| loaded.program.session_stats());
        self.program = Some(loaded.program);
        self.update = loaded.updating.as_ref().map(Updating::state);
        self.updating = loaded.updating;
        if self.closing.is_begun() {
            return self.shut_down(context);
        }
        match loaded.torrents {
            Ok(torrents) => {
                self.listing.load(torrents, now());
                self.loaded = true;
                std::mem::take(&mut self.early).into_iter().for_each(|update| self.listing.apply(update, now()));
            }
            Err(error) => self.list_error = Some(error),
        }
        self.unreadable = loaded.unreadable;
        if !settings.setup_completed {
            self.open_wizard(&settings);
        }
        self.settings = Some(settings);
        self.refresh();
        self.open_next();
        self.keep_time();
    }

    fn keep_time(&self) {
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_secs(1));
                sender.send(|app, _| app.tick());
            }
        });
    }

    fn tick(&mut self) {
        let time = now();
        self.listing.refresh(time);
        let (down, up) = self.rates();
        self.history.record(SESSION_SERIES, RateSample { time, down, up });
        for torrent in self.listing.torrents() {
            self.history.record(&torrent.id, RateSample { time, down: torrent.download_rate, up: torrent.upload_rate });
        }
        self.stored.save();
        self.refresh();
    }

    pub fn rates(&self) -> (u64, u64) {
        self.stats.as_ref().map_or_else(|| self.listing.total_rates(), |stats| (stats.download_rate, stats.upload_rate))
    }

    pub fn receive(&mut self, update: TorrentUpdate) {
        self.stats = Some(update.stats.clone());
        if !self.loaded {
            return self.early.push(update);
        }
        if update.changed.is_empty() && update.removed.is_empty() {
            return;
        }
        let details_changed = self.details.id.as_ref().is_some_and(|id| update.changed.iter().any(|torrent| torrent.id == *id));
        self.listing.apply(update, now());
        self.refresh();
        if details_changed {
            self.load_details();
        }
    }

    pub fn refresh(&mut self) {
        let torrents = self.listing.torrents();
        let counts = count(torrents);
        let labels: Vec<_> = counts.labels.iter().map(|(label, _)| label.clone()).collect();
        if self.loaded && matches!(&self.label, LabelFilter::Label(label) if !labels.contains(label)) {
            self.label = LabelFilter::All;
        }
        let mut rows: Vec<Listed> = filter(torrents, self.status, &self.label, &self.search).into_iter().cloned().collect();
        let sort = &self.stored.layout.sort;
        if let Some(column) = TORRENT_COLUMNS.iter().find(|column| column.id == sort.column) {
            sort_rows(&mut rows, column.sort_value, sort.descending);
        }
        let ids = rows.iter().map(|torrent| torrent.id.clone()).collect();
        self.shown = Shown { rows, ids, counts, labels, missing: eligible(Action::MissingFiles, torrents) };
        self.follow_selection();
        if matches!(self.popup, Some(Popup::Torrent(..))) && self.selected_ids().is_empty() {
            self.popup = None;
        }
    }

    pub fn selected(&self) -> Vec<Listed> {
        self.shown.rows.iter().filter(|torrent| self.selection.selected.contains(&torrent.id)).cloned().collect()
    }

    pub fn ask(&mut self, request: Request) {
        self.requests.push_back(request);
        self.open_next();
    }

    pub fn open(&mut self, sources: Vec<TorrentSource>) {
        for source in sources {
            if self.waits_for_source() && self.wizard.is_none() {
                self.load_source(source);
            } else {
                self.ask(Request::Add(Some(source)));
            }
        }
    }

    fn open_next(&mut self) {
        let (Some(settings), None, None) = (&self.settings, &self.wizard, &self.dialog) else { return };
        let Some(request) = self.requests.pop_front() else { return };
        let settings = settings.clone();
        self.popup = None;
        self.sidebar_open = false;
        self.dialog_number += 1;
        match request {
            Request::Add(source) => self.open_add_dialog(&settings, source),
            Request::Import => self.dialog = Some(Dialog::Import(ImportPanel::default())),
            Request::Export(ids) => self.dialog = Some(Dialog::Export(ExportDialog::new(ids))),
            Request::Settings => {
                self.watch_free_space(&settings.download_path.to_string_lossy());
                self.dialog = Some(Dialog::Settings(SettingsDialog::new(settings)));
            }
            Request::Torrent(question, torrents) => self.open_torrent_dialog(question, torrents),
        }
    }

    pub fn close_dialog(&mut self) {
        self.dialog = None;
        self.popup = None;
        self.dialog_number += 1;
        self.open_next();
    }

    pub fn open_wizard(&mut self, settings: &Settings) {
        self.sidebar_open = false;
        self.dialog_number += 1;
        self.watch_free_space(&settings.download_path.to_string_lossy());
        self.wizard = Some(SetupWizard::new(settings.clone()));
    }

    pub fn close_wizard(&mut self) {
        self.wizard = None;
        self.dialog_number += 1;
        self.open_next();
    }

    pub fn watch_free_space(&mut self, path: &str) {
        if self.free_space.path == path {
            return;
        }
        self.free_space = FreeSpace { path: path.to_owned(), bytes: None };
        let path = path.to_owned();
        self.after(FREE_SPACE_DELAY, move |app, _| {
            if app.free_space.path == path && !path.trim().is_empty() {
                app.measure_free_space(path);
            }
        });
    }

    fn measure_free_space(&self, path: String) {
        self.run(
            {
                let path = PathBuf::from(&path);
                move |_| paths::free_space(&path)
            },
            move |app, _, answer| {
                if app.free_space.path == path {
                    app.free_space.bytes = answer.ok();
                }
            },
        );
    }

    pub fn free_bytes(&self, path: &str) -> Option<u64> {
        self.free_space.bytes.filter(|_| self.free_space.path == path)
    }

    pub fn save_settings(&self, settings: Settings) {
        self.run(
            move |program| program.save_settings(settings),
            |app, _, answer| {
                app.settings = app.program.as_ref().map(|program| program.settings());
                if let Err(error) = answer {
                    app.notify(error);
                }
            },
        );
    }

    fn quit(&mut self, context: &mut Context) {
        if self.closing.begin() {
            context.window(WindowCommand::Hide);
            if self.program.is_some() {
                self.shut_down(context);
            }
        }
    }

    fn shut_down(&mut self, context: &mut Context) {
        self.stored.save();
        let Some(program) = self.program.clone() else { return context.window(WindowCommand::Close) };
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            program.shutdown(QUIT_TIMEOUT);
            sender.send(|_, context| context.window(WindowCommand::Close));
        });
    }

    fn shown_settings(&self) -> Option<&Settings> {
        let edited = match (&self.wizard, &self.dialog) {
            (Some(wizard), _) => Some(&wizard.form.settings),
            (None, Some(Dialog::Settings(dialog))) => Some(&dialog.form.settings),
            _ => None,
        };
        edited.or(self.settings.as_ref())
    }
}

impl Delegate for App {
    fn view(&self, frame: &Frame) -> Node<Self> {
        features::view(self, frame)
    }

    fn theme(&self, system_is_dark: bool) -> Theme {
        let Some(settings) = self.shown_settings() else { return Theme { dark: system_is_dark, palette: Palette::default() } };
        let dark = match settings.theme {
            model::Theme::System => system_is_dark,
            model::Theme::Light => false,
            model::Theme::Dark => true,
        };
        Theme { dark, palette: Palette::find(&settings.palette) }
    }

    fn close(&mut self, context: &mut Context) {
        if self.program.as_ref().is_none_or(|program| program.closes_to_tray()) {
            context.window(WindowCommand::Hide);
        } else {
            self.quit(context);
        }
    }

    fn tray(&mut self, context: &mut Context, choice: usize) {
        match choice {
            0 => context.window(WindowCommand::Show),
            2 => self.attempt(Program::pause_all),
            3 => self.attempt(Program::start_all),
            _ => self.quit(context),
        }
    }

    fn dropped(&mut self, _: &mut Context, files: Vec<PathBuf>) {
        self.open(files.iter().filter_map(|file| torrent_file(file)).collect());
    }

    fn received(&mut self, context: &mut Context, text: String) {
        let Ok(launch) = serde_json::from_str::<Launch>(&text) else { return };
        if self.closing.is_begun() {
            return;
        }
        self.open(launch.sources);
        if !launch.in_tray {
            context.window(WindowCommand::Show);
        }
    }

    fn session_ends(&mut self) {
        self.stored.save();
        if let Some(program) = &self.program {
            program.shutdown(SESSION_END_TIMEOUT);
        }
    }
}
