use logic::columns::{PEER_COLUMNS, TRACKER_COLUMNS};
use logic::file_nodes::FileTree;
use logic::format::{MISSING, bytes, count, date, duration, integer, percent, rate, ratio};
use logic::sort_rows::Sort;
use logic::status::{self, Listed, status_text};
use model::{FilePriority, TorrentDetails, TrackerStatus};
use ui::{Align, Cursor, Frame, KeyCode, Role, TextAlign, Tint, column, paragraph, row, selectable, spacer, text};

use crate::app::{App, SESSION_SERIES};
use crate::components::controls::{labelled_icon, nav_item, small_icon_button};
use crate::components::data_table::{DataTable, Look, table_text};
use crate::components::file_tree::{FileList, file_tree};
use crate::components::{View, icons};
use crate::errors::{Answer, engine_error};
use crate::features::main_window::rate_chart;
use crate::stored_layout::DetailTab;

const TABS: [(DetailTab, &str); 5] =
    [(DetailTab::Files, "Fájlok"), (DetailTab::Info, "Info"), (DetailTab::Peers, "Peerek"), (DetailTab::Trackers, "Trackerek"), (DetailTab::Chart, "Grafikon")];
const SMALLEST: f32 = 160.0;
const LARGEST: f32 = 560.0;
const LARGEST_SHARE: f32 = 0.6;
const KEY_STEP: f32 = 20.0;
const TABLE_WIDTH: f32 = 820.0;

const fn look(share: f32, at_end: bool) -> Look {
    Look { share, at_end }
}

const PEER_LOOKS: [Look; 7] = [look(0.22, false), look(0.20, false), look(0.12, true), look(0.12, true), look(0.12, true), look(0.11, true), look(0.11, true)];
const TRACKER_LOOKS: [Look; 5] = [look(0.38, false), look(0.30, false), look(0.14, false), look(0.09, true), look(0.09, true)];

#[derive(Default)]
pub struct Details {
    pub id: Option<String>,
    data: Option<TorrentDetails>,
    files: FileTree,
    error: Option<String>,
    request: u64,
    peer_sort: Option<Sort>,
    tracker_sort: Option<Sort>,
    pub seconds_ago: u32,
}

impl Details {
    pub fn files_mut(&mut self) -> Option<&mut FileTree> {
        self.data.is_some().then_some(&mut self.files)
    }

    pub fn show(&mut self, answer: Answer<TorrentDetails>) {
        match answer {
            Ok(mut data) => {
                self.files.replace(std::mem::take(&mut data.files));
                self.data = Some(data);
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }
}

impl App {
    pub fn follow_selection(&mut self) {
        let mut chosen = self.shown.ids.iter().filter(|id| self.selection.selected.contains(*id));
        let id = chosen.next().filter(|_| chosen.next().is_none()).cloned();
        if self.details.id != id {
            let Details { request, peer_sort, tracker_sort, seconds_ago, .. } = std::mem::take(&mut self.details);
            self.details = Details { id, request: request + 1, peer_sort, tracker_sort, seconds_ago, ..Details::default() };
            self.load_details();
        }
    }

    pub fn load_details(&mut self) {
        let layout = &self.stored.layout;
        let Some(id) = self.details.id.clone().filter(|_| layout.details_open && layout.details_tab != DetailTab::Chart) else { return };
        self.details.request += 1;
        let request = self.details.request;
        self.run(
            move |program| program.engine.details(id).map_err(engine_error),
            move |app, _, answer| {
                if app.details.request == request {
                    app.details.show(answer);
                }
            },
        );
    }

    pub fn set_file_priorities(&mut self, indexes: Vec<u32>, priority: FilePriority) {
        let Some(id) = self.details.id.clone() else { return };
        let (owner, changed) = (id.clone(), indexes.clone());
        self.run(
            move |program| program.engine.set_file_priorities(id, indexes, priority).map_err(engine_error),
            move |app, _, answer| match answer {
                Ok(()) if app.details.id.as_ref() == Some(&owner) => app.details.files.set_priority(&changed, priority),
                Ok(()) => {}
                Err(error) => app.notify(error),
            },
        );
    }

    fn choose_tab(&mut self, tab: DetailTab) {
        self.stored.layout.details_tab = tab;
        self.load_details();
    }

    fn set_details_height(&mut self, height: f32) {
        self.stored.layout.details_height = height.clamp(SMALLEST, LARGEST).round();
    }
}

pub fn view(app: &App, frame: &Frame) -> View {
    let layout = &app.stored.layout;
    let tab = layout.details_tab;
    let height = layout.details_height.min(frame.size.height * LARGEST_SHARE);
    let torrent = app.details.id.as_ref().and_then(|id| app.shown.rows.iter().find(|torrent| torrent.id == *id));

    let bottom = move |area: ui::Rect| area.y + 4.0 + height;
    let handle = row().height(8.0).inset(Some(0.0), Some(-4.0), Some(0.0), None).cursor(Cursor::ResizeVertical).focusable().inner_ring();
    let handle = handle
        .role(Role::Slider)
        .label("A részletek magassága")
        .value(format!("{height} képpont"))
        .on_drag(move |app: &mut App, _, drag| {
            if drag.now == drag.start {
                app.details_bottom = bottom(drag.area);
            } else {
                app.set_details_height(app.details_bottom - drag.now.y);
            }
        })
        .on_key(move |app, _, key| {
            match key.code {
                KeyCode::Up => app.set_details_height(height + KEY_STEP),
                KeyCode::Down => app.set_details_height(height - KEY_STEP),
                _ => return false,
            }
            true
        });

    let tabs = TABS.iter().enumerate().map(|(index, (id, label))| {
        let chosen = *id == tab;
        let item = nav_item(chosen, [text(*label)]).padding(0.0, 12.0).role(Role::Tab).selected(chosen).id(label);
        let item = item.on_click(|app, _| app.choose_tab(*id)).on_key(move |app, context, key| {
            let next = match key.code {
                KeyCode::Right => (index + 1) % TABS.len(),
                KeyCode::Left => (index + TABS.len() - 1) % TABS.len(),
                _ => return false,
            };
            app.choose_tab(TABS[next].0);
            context.focus(TABS[next].1);
            true
        });
        if chosen { item } else { item.skipped_by_tab() }
    });
    let name = torrent.map_or(if tab == DetailTab::Chart { "Az összes forgalom" } else { "" }.to_owned(), |torrent| torrent.name.clone());
    let close = small_icon_button(icons::CLOSE, "Részletek elrejtése").tooltip("Részletek elrejtése").on_click(|app, _| app.toggle_details());
    let header = row()
        .rigid()
        .gap(4.0)
        .edges(10.0, 6.0, 8.0, 6.0)
        .line_bottom()
        .child(row().rigid().gap(2.0).role(Role::Group).label("Részletek").children(tabs))
        .child(text(name).muted().text_align(TextAlign::End).grow().padding(0.0, 10.0))
        .child(close);
    let body = row().grow().align(Align::Stretch).role(Role::TabPanel).label(TABS.iter().find(|(id, _)| *id == tab).map_or("", |(_, label)| label));
    let panel = column().height(height).shrink().min_height(120.0).line_top().background(Tint::Surface).role(Role::Region).label("Részletek");
    panel.child(header).child(body.child(content(app, frame, tab, torrent).key((tab as u8, &app.details.id)))).child(handle)
}

fn message(title: String, detail: &str) -> View {
    let message = column().grow().centered().gap(6.0).min_height(90.0).padding(16.0, 16.0).size(15.0).role(Role::Status);
    message.child(text(title).weight(700)).when(!detail.is_empty(), |message| message.child(paragraph(detail.to_owned()).muted()))
}

fn content(app: &App, frame: &Frame, tab: DetailTab, torrent: Option<&Listed>) -> View {
    let details = &app.details;
    if tab == DetailTab::Chart {
        return rate_chart::view(app, torrent.map_or(SESSION_SERIES, |torrent| &torrent.id));
    }
    let Some(torrent) = torrent else {
        let selected = app.selected_ids().len();
        return if selected == 0 {
            message("Nincs kijelölt torrent".to_owned(), "")
        } else {
            message(format!("{} torrent van kijelölve", count(selected)), "A részletekhez egyetlen torrentet jelölj ki.")
        };
    };
    if let Some(error) = &details.error {
        return message("A részletek nem tölthetők be".to_owned(), error);
    }
    let Some(data) = &details.data else { return message("Betöltés…".to_owned(), "") };
    match tab {
        DetailTab::Info => info(torrent, data),
        DetailTab::Peers if data.peers.is_empty() => message("Nincs kapcsolódó peer".to_owned(), ""),
        DetailTab::Peers => {
            let table = DataTable { name: "peers", label: "Peerek", columns: &PEER_COLUMNS, looks: &PEER_LOOKS, rows: &data.peers, sort: &details.peer_sort, smallest: TABLE_WIDTH };
            let cell = |peer: &model::Peer, column: usize, content: String| {
                let lock = (column == 0 && peer.encrypted).then(|| labelled_icon(icons::LOCK, 14.0, "Titkosított kapcsolat").tint(Tint::Up));
                row().gap(8.0).children(lock).child(table_text(content).shrink())
            };
            table.view(frame, |app, sort| app.details.peer_sort = Some(sort), cell, None)
        }
        DetailTab::Trackers if data.trackers.is_empty() => message("Ennek a torrentnek nincs trackere".to_owned(), ""),
        DetailTab::Trackers => {
            let table =
                DataTable { name: "trackers", label: "Trackerek", columns: &TRACKER_COLUMNS, looks: &TRACKER_LOOKS, rows: &data.trackers, sort: &details.tracker_sort, smallest: TABLE_WIDTH };
            let cell = |tracker: &model::Tracker, column: usize, content: String| {
                table_text(content).when(column == 1 && tracker.status == TrackerStatus::Error, |cell| cell.tint(Tint::Error))
            };
            table.view(frame, |app, sort| app.details.tracker_sort = Some(sort), cell, None)
        }
        _ if details.files.files().is_empty() => message("A fájllista még nem érkezett meg".to_owned(), ""),
        _ => file_tree(frame, FileList::Details, &details.files).grow(),
    }
}

fn info(torrent: &Listed, details: &TorrentDetails) -> View {
    let limit = |limit: Option<u64>| limit.map_or_else(|| "nincs".to_owned(), rate);
    let moment = |time: Option<i64>| time.map_or_else(|| MISSING.to_owned(), date);
    let or_missing = |text: &str| if text.is_empty() { MISSING.to_owned() } else { text.to_owned() };
    let groups = [
        vec![
            ("Állapot", status_text(torrent)),
            ("Készültség", percent(status::progress(torrent))),
            ("Letöltve", bytes(torrent.downloaded_bytes)),
            ("Feltöltve", bytes(torrent.uploaded_bytes)),
            ("Arány", ratio(status::ratio(torrent))),
            ("Eldobott adat", bytes(details.wasted_bytes)),
            ("Seedidő", duration(torrent.seeding_seconds)),
        ],
        vec![
            ("Teljes méret", if torrent.total_bytes > 0 { bytes(torrent.total_bytes) } else { MISSING.to_owned() }),
            ("Darabok", if details.piece_count > 0 { format!("{} × {}", integer(details.piece_count), bytes(details.piece_bytes)) } else { MISSING.to_owned() }),
            ("Letöltési korlát", limit(torrent.download_limit)),
            ("Feltöltési korlát", limit(torrent.upload_limit)),
            ("Célmappa", torrent.save_path.to_string_lossy().into_owned()),
            ("Privát", if torrent.private { "igen" } else { "nem" }.to_owned()),
            ("Hozzáadva", date(torrent.added_at)),
            ("Elkészült", moment(torrent.completed_at)),
        ],
        vec![
            ("Létrehozva", moment(details.created_at)),
            ("Készítő", or_missing(&details.created_by)),
            ("Megjegyzés", or_missing(&details.comment)),
            ("Azonosító", torrent.id.clone()),
        ],
    ];
    let line = |(term, value): (&'static str, String)| {
        let value = selectable(value, TextAlign::Start).label(term).weight(500).tabular().grow();
        row().align(Align::Start).gap(14.0).padding(5.0, 0.0).child(text(term).width(112.0).muted()).child(value)
    };
    let groups = groups.map(|rows| column().children(rows.into_iter().map(line)));
    column().grow().scroll().edges(18.0, 10.0, 18.0, 14.0).child(ui::grid(300.0).gap(36.0).children(groups)).child(spacer())
}
