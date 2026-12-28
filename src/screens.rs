use std::env;
use std::path::PathBuf;
use std::rc::Rc;

use logic::file_nodes::Checked;
use logic::rate_history::RateSample;
use model::{
    FilePriority, ImportItem, ImportPreview, ImportProblem, ImportSource, Peer, SessionStats, Settings, Tracker, TorrentDetails, TorrentFile, TorrentPreview, TorrentPriority,
    TorrentSource, TorrentState, TorrentSummary, TrackerStatus,
};
use ui::{Delegate, Graphics, Key, KeyCode, MouseButton, Point, Press, Size, Ui};

use crate::app::{App, Dialog, Request, SESSION_SERIES, TorrentQuestion, now};
use crate::program::default_settings;
use crate::stored_layout::DetailTab;

const DAY: i64 = 86_400;
const MEGABYTE: u64 = 1024 * 1024;

struct Screen {
    app: App,
    ui: Ui<App>,
}

fn settings() -> Settings {
    Settings { setup_completed: true, theme: model::Theme::Light, ..default_settings(r"D:\Letöltések".into()) }
}

fn torrent(number: u64, name: &str, state: TorrentState, percent: u64) -> TorrentSummary {
    let total = number * 731 * MEGABYTE;
    let added_at = now() / 1000 - number as i64 * DAY;
    let done = percent == 100;
    TorrentSummary {
        id: format!("{number:040x}"),
        name: name.to_owned(),
        state,
        error: (state == TorrentState::Error).then(|| "Megtelt a lemez".to_owned()),
        missing_files: false,
        total_bytes: total,
        wanted_bytes: total,
        completed_bytes: total / 100 * percent,
        download_rate: if state == TorrentState::Downloading { number * 3 * MEGABYTE } else { 0 },
        upload_rate: if state == TorrentState::Seeding { number * 400 * 1024 } else { 0 },
        downloaded_bytes: total / 100 * percent,
        uploaded_bytes: total / 3 * number,
        seeding_seconds: if done { 40_000 * number } else { 0 },
        priority: TorrentPriority::Normal,
        queue_position: (!done).then_some(number),
        forced: number == 2,
        private: number.is_multiple_of(3),
        added_at,
        completed_at: done.then_some(added_at + 5_000),
        save_path: r"D:\Letöltések".into(),
        labels: if number.is_multiple_of(2) { vec!["Linux".to_owned()] } else { Vec::new() },
        connected_seeds: number,
        total_seeds: Some(number * 12),
        connected_peers: number * 2,
        total_peers: Some(number * 5),
        download_limit: None,
        upload_limit: None,
    }
}

fn torrents() -> Vec<TorrentSummary> {
    vec![
        torrent(1, "minta-linux-24.04-desktop-amd64.iso", TorrentState::Downloading, 42),
        torrent(2, "minta-linux-13.1.0-amd64-netinst.iso", TorrentState::Downloading, 87),
        torrent(3, "Minta fotógyűjtemény", TorrentState::Seeding, 100),
        torrent(4, "minta-workstation-live-x86_64.iso", TorrentState::Seeding, 100),
        torrent(5, "Próbafelvételek", TorrentState::Paused, 12),
        torrent(6, "minta-archivum.tar", TorrentState::Error, 63),
        torrent(7, "minta-konyvtar.zip", TorrentState::Queued, 0),
    ]
}

fn files() -> Vec<TorrentFile> {
    let file = |index: u32, path: &str, priority| TorrentFile { index, path: path.to_owned(), size_bytes: u64::from(index + 1) * 90 * MEGABYTE, completed_bytes: 40 * MEGABYTE, priority };
    vec![
        file(0, "Minta/leiras.txt", FilePriority::Normal),
        file(1, "Minta/képek/első.jpg", FilePriority::High),
        file(2, "Minta/képek/második.jpg", FilePriority::Skip),
        file(3, "Minta/lemezkép.iso", FilePriority::Normal),
    ]
}

fn details() -> TorrentDetails {
    let peer = |number: u64| Peer {
        address: format!("192.0.2.{number}:51413"),
        client: "Mintakliens 1.0".to_owned(),
        progress: number as f64 / 10.0,
        download_rate: number * MEGABYTE,
        upload_rate: number * 1024,
        downloaded_bytes: number * 5 * MEGABYTE,
        uploaded_bytes: number * MEGABYTE,
        encrypted: number.is_multiple_of(2),
    };
    let tracker = |masked_url: &str, status, message: Option<&str>| Tracker {
        masked_url: masked_url.to_owned(),
        status,
        message: message.map(str::to_owned),
        next_announce_seconds: Some(900),
        seeds: Some(12),
        peers: Some(4),
    };
    TorrentDetails {
        id: String::new(),
        files: files(),
        peers: (1..=6).map(peer).collect(),
        trackers: vec![tracker("https://tracker.example.org/…", TrackerStatus::Working, None), tracker("udp://masik.example.org:6969", TrackerStatus::Error, Some("Időtúllépés"))],
        comment: "Mesterséges próbaadat".to_owned(),
        created_by: "SeedCat".to_owned(),
        created_at: Some(1_700_000_000),
        piece_count: 2_934,
        piece_bytes: 2 * MEGABYTE,
        wasted_bytes: 1_234_567,
    }
}

fn import_preview() -> ImportPreview {
    let item = |number: u64, problem, outside| ImportItem {
        key: number.to_string(),
        name: format!("Minta torrent {number}"),
        save_path: r"D:\Régi letöltések".into(),
        total_bytes: number * 700 * MEGABYTE,
        uploaded_bytes: 0,
        seeding_seconds: 0,
        needs_full_check: number == 3,
        writes_outside_save_path: outside,
        problem,
    };
    ImportPreview {
        token: "minta".to_owned(),
        items: vec![item(1, None, false), item(2, Some(ImportProblem::MissingData), false), item(3, None, false), item(4, None, true), item(5, Some(ImportProblem::AlreadyAdded), false)],
        contains_settings: true,
        utorrent_running: true,
    }
}

impl Screen {
    fn new(settings: Settings, torrents: Vec<TorrentSummary>, size: Size) -> Self {
        let mut app = App::default();
        app.stats = Some(SessionStats { download_rate: 9 * MEGABYTE, upload_rate: 3 * MEGABYTE, downloaded_bytes: 0, uploaded_bytes: 0, dht_nodes: 312, listen_port: Some(51413) });
        app.listing.load(torrents, now());
        app.loaded = true;
        for second in 0..300 {
            let wave = |period: f64| ((second as f64 / period).sin() + 1.5) * 4_000_000.0;
            app.history.record(SESSION_SERIES, RateSample { time: now() - (300 - second) * 1000, down: wave(20.0) as u64, up: wave(35.0) as u64 / 3 });
        }
        if !settings.setup_completed {
            app.open_wizard(&settings);
        }
        app.settings = Some(settings);
        app.refresh();
        let ui = Ui::new(Rc::new(Graphics::new().unwrap()), size, App::view);
        let mut screen = Self { app, ui };
        screen.show();
        screen
    }

    fn standard() -> Self {
        Self::new(settings(), torrents(), Size { width: 1440.0, height: 900.0 })
    }

    fn show(&mut self) {
        let theme = self.app.theme(false);
        self.ui.darken(&self.app, theme.dark);
        self.ui.rebuild(&self.app);
    }

    fn change(&mut self, change: impl FnOnce(&mut App)) {
        change(&mut self.app);
        self.show();
    }

    fn press(&mut self, words: &str, button: MouseButton) {
        let area = self.ui.place_of(words).unwrap_or_else(|| panic!("{words} is not on the screen"));
        let point = Point { x: area.x + area.width / 2.0, y: area.y + area.height / 2.0 };
        self.ui.press(&mut self.app, point, Press { button, shift: false, control: false }, false);
        self.ui.release(&mut self.app, point);
        self.show();
    }

    fn drag(&mut self, from: Point, distance: f32) {
        self.ui.press(&mut self.app, from, Press { button: MouseButton::Left, shift: false, control: false }, false);
        let to = Point { x: from.x + distance, ..from };
        for point in [Point { x: from.x + distance / 2.0, ..from }, to] {
            self.ui.pointer(&mut self.app, Some(point));
            self.show();
        }
        self.ui.release(&mut self.app, to);
        self.show();
    }

    fn click(&mut self, words: &str) {
        self.press(words, MouseButton::Left);
    }

    fn key(&mut self, code: KeyCode, control: bool) {
        self.ui.key(&mut self.app, &Key { code, shift: false, control, alt: false });
        self.show();
    }

    fn write(&mut self, words: &str) {
        words.chars().for_each(|letter| self.ui.character(&mut self.app, letter));
        self.show();
    }

    fn shows(&self, words: &str) -> bool {
        self.ui.place_of(words).is_some()
    }

    fn picture(&self, name: &str) {
        if let Some(folder) = env::var_os("SEEDCAT_SCREENS") {
            self.ui.save(self.app.theme(false), 1.0, &PathBuf::from(folder).join(format!("{name}.png"))).unwrap();
        }
    }
}

#[test]
fn torrents_are_listed_selected_and_filtered() {
    let mut screen = Screen::standard();
    screen.picture("list");
    screen.click("Minta fotógyűjtemény");
    assert_eq!(screen.app.selected_ids().len(), 1);
    screen.app.details.show(Ok(details()));
    screen.show();
    assert!(screen.shows("lemezkép.iso"));
    assert!(!screen.shows("Minta") && screen.shows("képek") && !screen.shows("első.jpg") && screen.shows("lemezkép.iso prioritása"));
    screen.change(|app| app.details.files_mut().unwrap().fold("Minta/képek/"));
    screen.app.details.show(Ok(details()));
    screen.show();
    assert!(screen.shows("első.jpg"));
    screen.picture("details_files");
    for (tab, name) in [(DetailTab::Info, "info"), (DetailTab::Peers, "peers"), (DetailTab::Trackers, "trackers"), (DetailTab::Chart, "chart")] {
        screen.change(|app| app.stored.layout.details_tab = tab);
        screen.picture(&format!("details_{name}"));
    }
    screen.key(KeyCode::Down, false);
    screen.click("Hiba");
    assert_eq!(screen.app.shown.rows.len(), 1);
    screen.click("Összes");
    screen.key(KeyCode::Letter('F'), true);
    screen.write("archivum");
    assert_eq!(screen.app.shown.rows.len(), 1);
    screen.write("semmi");
    assert!(screen.shows("Nincs találat"));
    screen.picture("no_hits");
    screen.click("Szűrők törlése");
    assert_eq!(screen.app.shown.rows.len(), 7);
}

#[test]
fn dragging_a_header_edge_moves_only_that_edge() {
    let mut screen = Screen::standard();
    let edges = |screen: &Screen| ["Állapot", "Méret"].map(|header| screen.ui.place_of(header).unwrap()).map(|area| (area.x, area.right()));
    let [(status, _), (_, size)] = edges(&screen);
    screen.drag(Point { x: size + 5.0, y: 80.0 }, 60.0);
    let [(status_after, _), (_, size_after)] = edges(&screen);
    assert_eq!((status_after, size_after), (status, size + 60.0));
    screen.drag(Point { x: status - 11.0, y: 80.0 }, -90.0);
    let [(status_after, _), (_, size_after)] = edges(&screen);
    assert_eq!((status_after, size_after), (status - 90.0, size - 30.0));
    screen.picture("resized");
}

#[test]
fn locks_line_up_at_the_end_of_the_name_column() {
    let named = |number, name: &str| TorrentSummary { private: true, ..torrent(number, name, TorrentState::Seeding, 100) };
    let long = "Hosszú minta ".repeat(20);
    let shown = |torrents| Screen::new(settings(), torrents, Size { width: 1440.0, height: 900.0 });
    let place = |screen: &Screen| screen.ui.place_of("Privát torrent").unwrap();
    let alone = place(&shown(vec![named(1, "Rövid")]));
    let mut screen = shown(vec![named(1, "Rövid"), named(2, &long), named(3, "Közepes minta")]);
    let before = place(&screen);
    assert_eq!((before.x, before.width), (alone.x, alone.width));
    let next_column = screen.ui.place_of("Állapot").unwrap().x;
    assert!((0.0..=16.0).contains(&(next_column - before.right())), "{next_column} {before:?}");
    screen.drag(Point { x: before.right() + 4.0, y: 80.0 }, 120.0);
    assert!((place(&screen).x - before.x - 120.0).abs() < 1.5);
    screen.picture("locks");
}

#[test]
fn keys_move_the_selection_and_reach_the_commands() {
    let mut screen = Screen::standard();
    let first = screen.app.shown.rows[0].name.clone();
    screen.click(&first);
    screen.key(KeyCode::Down, false);
    assert_eq!(screen.app.selected_ids(), [screen.app.shown.ids[1].clone()]);
    screen.picture("list_by_keyboard");
    screen.key(KeyCode::Letter('A'), true);
    assert_eq!(screen.app.selected_ids().len(), 7);
    screen.key(KeyCode::Delete, false);
    assert!(screen.shows("7 torrent eltávolítása a listából"));
    screen.picture("remove");
    screen.key(KeyCode::Escape, false);
    assert!(screen.app.dialog.is_none());
    screen.key(KeyCode::Escape, false);
    assert!(screen.app.selected_ids().is_empty());
}

#[test]
fn the_menu_key_works_wherever_the_focus_is_and_asks_for_a_selection() {
    let mut screen = Screen::standard();
    let press = |screen: &mut Screen| {
        screen.ui.key(&mut screen.app, &Key { code: KeyCode::F10, shift: true, control: false, alt: false });
        screen.show();
    };
    press(&mut screen);
    assert!(screen.app.popup.is_none());
    assert_eq!(screen.app.toast.text.as_deref(), Some("Előbb jelölj ki egy torrentet."));
    let row = screen.ui.place_of("Minta fotógyűjtemény").unwrap();
    screen.click("Minta fotógyűjtemény");
    press(&mut screen);
    screen.picture("menu_key");
    let from_list = screen.ui.place_of("Kényszerített indítás").unwrap();
    assert!((0.0..120.0).contains(&(from_list.y - row.bottom())), "{from_list:?} {row:?}");
    screen.key(KeyCode::Escape, false);
    screen.key(KeyCode::Letter('F'), true);
    press(&mut screen);
    assert_eq!(screen.ui.place_of("Kényszerített indítás"), Some(from_list));
}

#[test]
fn menus_open_at_the_torrent_and_close_with_escape() {
    let mut screen = Screen::standard();
    screen.press("Minta fotógyűjtemény", MouseButton::Right);
    assert!(screen.shows("Kényszerített indítás"));
    screen.picture("menu");
    screen.click("Címke…");
    assert!(screen.shows("Új címke neve"));
    screen.picture("menu_labels");
    screen.key(KeyCode::Escape, false);
    assert!(screen.app.popup.is_none());
    screen.click("Oszlopok megjelenítése");
    screen.picture("menu_columns");
    screen.click("Méret");
    screen.key(KeyCode::Escape, false);
    assert!(screen.app.popup.is_none());
}

#[test]
fn torrent_questions_open() {
    let mut screen = Screen::standard();
    screen.click("Próbafelvételek");
    for (question, name) in [
        (TorrentQuestion::Move, "move"),
        (TorrentQuestion::Limits, "limits"),
        (TorrentQuestion::Remove { trash_data: true }, "trash"),
        (TorrentQuestion::MissingFiles, "missing"),
    ] {
        let torrents = screen.app.selected();
        screen.change(|app| app.ask(Request::Torrent(question, torrents)));
        assert!(screen.app.dialog.is_some());
        screen.picture(&format!("question_{name}"));
        screen.key(KeyCode::Escape, false);
        assert!(screen.app.dialog.is_none(), "{name}");
    }
}

#[test]
fn a_torrent_is_added_step_by_step() {
    let mut screen = Screen::standard();
    screen.key(KeyCode::Letter('O'), true);
    screen.picture("add_source");
    screen.write("semmi");
    screen.click("Tovább");
    assert!(screen.shows(logic::torrent_source::INVALID_SOURCE));
    screen.change(|app| app.load_source(TorrentSource::Magnet { uri: "magnet:?xt=urn:btih:0".to_owned() }));
    screen.picture("add_loading");
    let preview =
        TorrentPreview { id: String::new(), name: "Minta".to_owned(), total_bytes: 0, files: files(), private: true, comment: "Mesterséges próbaadat".to_owned(), already_added: false };
    screen.change(|app| app.show_preview(Ok(preview)));
    assert!(screen.shows("képek") && !screen.shows("első.jpg") && !screen.shows("lemezkép.iso prioritása"));
    screen.picture("add_form");
    screen.change(|app| app.add_form().unwrap().files.fold("Minta/képek/"));
    assert!(screen.shows("első.jpg"));
    screen.picture("add_form_open");
    screen.click("Egyik sem");
    assert!(screen.shows("Válassz ki legalább egy fájlt."));
    screen.click("Mégse");
    assert!(screen.app.dialog.is_none());
}

#[test]
fn a_file_opened_while_the_source_is_asked_uses_the_same_dialog() {
    let mut screen = Screen::standard();
    screen.key(KeyCode::Letter('O'), true);
    screen.change(|app| app.open(vec![TorrentSource::File { path: r"D:\minta.torrent".into() }]));
    assert!(!screen.app.waits_for_source());
    screen.change(App::close_dialog);
    assert!(screen.app.dialog.is_none());
}

#[test]
fn import_and_export_open() {
    let mut screen = Screen::standard();
    screen.click("Beállítások");
    screen.click("Importálás");
    screen.picture("import_source");
    screen.change(|app| app.show_import(ImportSource::Utorrent { folder: None }, import_preview()));
    assert!(screen.shows("2 / 5 torrent kiválasztva"));
    screen.click("Mind");
    assert!(screen.shows("3 / 5 torrent kiválasztva"));
    screen.click("Csere megadása");
    screen.picture("import_preview");
    screen.key(KeyCode::Escape, false);
    screen.click("Beállítások");
    screen.click("Összes exportálása");
    screen.picture("export");
    screen.click(".torrent fájlok");
    screen.key(KeyCode::Escape, false);
    assert!(screen.app.dialog.is_none());
}

#[test]
fn settings_are_previewed_and_discarded() {
    let mut screen = Screen::standard();
    screen.click("Beállítások");
    screen.picture("settings_appearance");
    screen.click("Sötét");
    assert!(screen.app.theme(false).dark);
    screen.picture("settings_dark");
    for (section, name) in [("Mappák", "folders"), ("Hálózat", "network"), ("Sor és seedcél", "queue"), ("Társítás", "association"), ("Sebesség és időzítés", "speed")] {
        screen.click(section);
        screen.picture(&format!("settings_{name}"));
    }
    screen.click("Más korlát megadott időben");
    screen.picture("settings_schedule");
    screen.click("Letöltési korlát, MB/s");
    screen.write("x");
    screen.click("Mentés");
    assert!(screen.shows("Javítsd a jelölt mezőt, utána menthetsz."));
    screen.picture("settings_problem");
    screen.click("Elvetés");
    assert!(screen.app.dialog.is_none());
    assert!(!screen.app.theme(false).dark);
}

#[test]
fn unsaved_settings_are_kept_when_another_tool_is_chosen() {
    let mut screen = Screen::standard();
    screen.click("Beállítások");
    screen.click("Sötét");
    screen.click("Beállítási varázsló");
    assert!(screen.shows("Előbb mentsd vagy vesd el a módosításokat."));
    assert!(screen.app.wizard.is_none() && screen.app.theme(false).dark);
    screen.click("Világos");
    screen.click("Beállítási varázsló");
    assert!(screen.app.wizard.is_some() && screen.app.dialog.is_none());
}

#[test]
fn the_wizard_leads_to_the_summary() {
    let mut screen = Screen::new(Settings { setup_completed: false, ..settings() }, Vec::new(), Size { width: 1440.0, height: 900.0 });
    screen.picture("wizard");
    screen.key(KeyCode::Escape, false);
    assert!(screen.app.wizard.is_some());
    for _ in 0..6 {
        screen.click("Tovább");
    }
    screen.picture("wizard_import");
    screen.click("Kihagyás");
    assert!(screen.shows("Kihagyva"));
    screen.picture("wizard_summary");
    screen.change(App::close_wizard);
    assert!(screen.shows("Még nincs torrented"));
    screen.picture("empty");
}

#[test]
fn small_windows_hide_the_sidebar() {
    let mut screen = Screen::new(Settings { theme: model::Theme::Dark, ..settings() }, torrents(), Size { width: 760.0, height: 900.0 });
    assert!(!screen.shows("Minden címke"));
    screen.picture("small");
    screen.click("Szűrők és eszközök");
    assert!(screen.shows("Minden címke"));
    screen.picture("small_sidebar");
    screen.click("Beállítások");
    assert!(matches!(screen.app.dialog, Some(Dialog::Settings(_))));
    screen.picture("small_settings");
}

#[test]
fn a_header_check_covers_every_row() {
    let mut screen = Screen::standard();
    screen.click("Mind kijelölése");
    assert!(Checked::of(screen.app.selected_ids().len(), 7) == Checked::Yes);
}
