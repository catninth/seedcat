use logic::columns::{Column, TORRENT_COLUMNS};
use logic::file_nodes::Checked;
use logic::format::short_date;
use logic::sort_rows::Sort;
use logic::status::{Listed, Status, progress, status, unfinished_percent};
use ui::{Align, Context, Cursor, Frame, Justify, KeyCode, MouseButton, Point, Role, Tint, column, icon, row, text};

use crate::app::{App, Popup, TorrentMenu};
use crate::components::controls::{checkbox, labelled_icon, progress as progress_bar, small_icon_button, unfocused};
use crate::components::data_table::{HEADER_HEIGHT, header_row, sort_header};
use crate::components::virtual_rows::VirtualRows;
use crate::components::{View, icons};
use crate::features::main_window::shortcuts::selection_key;

const ROW_HEIGHT: f32 = 47.0;
const EDGE_WIDTH: f32 = 40.0;
const SMALLEST_WIDTH: f32 = 44.0;
const HANDLE_WIDTH: f32 = 11.0;
const GRID: &str = "grid";
const NAME: &str = "name";

struct Look {
    width: f32,
    at_end: bool,
}

fn look(column: &str) -> Look {
    let (width, at_end) = match column {
        NAME => (184.0, false),
        "status" => (164.0, false),
        "size" => (72.0, true),
        "down" | "up" | "uploaded" => (80.0, true),
        "eta" => (82.0, true),
        "ratio" => (56.0, true),
        "queue" => (46.0, true),
        "seeds" | "peers" => (64.0, true),
        "labels" => (70.0, false),
        "priority" => (72.0, false),
        "added" => (90.0, false),
        "completed" => (84.0, false),
        "seedTime" => (84.0, true),
        _ => (170.0, false),
    };
    Look { width, at_end }
}

fn status_look(status: Status) -> (&'static str, Tint) {
    match status {
        Status::Downloading => (icons::DOWNLOAD, Tint::Down),
        Status::WaitingForData => (icons::WAITING, Tint::Ink),
        Status::FetchingMetadata => (icons::LIST, Tint::Ink),
        Status::Checking => (icons::CHECKING, Tint::Ink),
        Status::Moving => (icons::MOVE, Tint::Ink),
        Status::QueuedToDownload | Status::QueuedToSeed => (icons::QUEUE, Tint::Muted),
        Status::Seeding => (icons::UPLOAD, Tint::Up),
        Status::Finished => (icons::CHECK, Tint::Up),
        Status::Paused => (icons::STOP, Tint::Muted),
        Status::Error => (icons::WARNING, Tint::Error),
    }
}

impl App {
    fn select_all(&mut self) {
        let all = self.selected_ids().len() == self.shown.ids.len();
        self.selection.selected = if all { Default::default() } else { self.shown.ids.iter().cloned().collect() };
        self.follow_selection();
    }

    fn sort_torrents(&mut self, column: &str) {
        let sort = &mut self.stored.layout.torrent_sort;
        *sort = Sort::toggled(Some(sort), column);
        self.refresh();
    }

    fn select_torrent(&mut self, index: usize, range: bool, toggle: bool) {
        self.selection.select(&self.shown.ids, index, range, toggle);
        self.follow_selection();
    }
}

pub fn view(app: &App, frame: &Frame) -> View {
    let layout = &app.stored.layout;
    let scroll = frame.scroll(GRID);
    let columns: Vec<_> = TORRENT_COLUMNS.iter().filter(|column| layout.shows(column.id)).collect();
    let stored = |column: &Column<Listed>| layout.column_widths.get(column.id).copied().unwrap_or_else(|| look(column.id).width);
    let smallest = columns.iter().map(|column| stored(column)).sum::<f32>() + 2.0 * EDGE_WIDTH;
    let width = scroll.viewport.width.max(smallest);
    let spare = if layout.column_widths.contains_key(NAME) { 0.0 } else { width - smallest };
    let widths: Vec<_> = columns.iter().map(|column| stored(column) + if column.id == NAME { spare } else { 0.0 }).collect();
    let name_width = widths[0];
    let lock_place = scroll.x + scroll.viewport.width - EDGE_WIDTH;
    let covers_cells = lock_place < smallest - EDGE_WIDTH;
    let rows = app.shown.rows.len();
    let selected = app.selected_ids().len();

    let headers = columns.iter().zip(&widths).map(|(column, width)| {
        let (id, width) = (column.id, *width);
        let direction = (layout.torrent_sort.column == id).then_some(layout.torrent_sort.descending);
        let title = sort_header(column.header, look(id).at_end, direction, move |app, _| app.sort_torrents(id)).grow();
        let handle = row().width(HANDLE_WIDTH).justify(Justify::End).inset(None, Some(0.0), Some(0.0), Some(0.0)).cursor(Cursor::ResizeHorizontal).child(row().width(1.0).height(18.0).line_right());
        let handle = handle.on_drag(move |app: &mut App, _, drag| {
            if drag.now == drag.start {
                app.resized_width = width;
            } else {
                let widths = &mut app.stored.layout.column_widths;
                widths.entry(NAME.to_owned()).or_insert(name_width);
                widths.insert(id.to_owned(), (app.resized_width + drag.now.x - drag.start.x).round().max(SMALLEST_WIDTH));
            }
        });
        let handle = handle.on_double_click(move |app: &mut App, _| {
            app.stored.layout.column_widths.remove(id);
        });
        row().align(Align::Stretch).width(width).child(title).child(handle).key(id)
    });
    let all = checkbox(Checked::of(selected, rows), "Mind kijelölése", |app, _| app.select_all());
    let header = header_row(width).child(row().width(EDGE_WIDTH).edges(14.0, 0.0, 0.0, 0.0).child(all)).children(headers);

    let build = |index: usize| {
        let torrent = &app.shown.rows[index];
        let chosen = app.selection.selected.contains(&torrent.id);
        let check = unfocused(checkbox(chosen.into(), torrent.name.clone(), move |app, _| app.select_torrent(index, false, true)));
        let cells = columns.iter().zip(&widths).map(|(column, width)| {
            let justify = if look(column.id).at_end { Justify::End } else { Justify::Start };
            row().width(*width).padding(0.0, 8.0).justify(justify).child(cell(column, torrent)).role(Role::Cell)
        });
        let line = row().align(Align::Stretch).width(width).height(ROW_HEIGHT).line_bottom().marker(app.selection.active.as_ref() == Some(&torrent.id));
        let line = if chosen { line.background(Tint::Selected) } else { line.hover(Tint::Background) };
        line.key(&torrent.id)
            .role(Role::Row)
            .row_index(index + 1)
            .selected(chosen)
            .on_press(move |app: &mut App, _, press| {
                if press.button == MouseButton::Right {
                    app.selection.select_for_menu(&app.shown.ids, index);
                    app.follow_selection();
                } else {
                    app.select_torrent(index, press.shift, press.control);
                }
            })
            .on_double_click(|app, _| app.open_selected_folder())
            .on_context(|app, _, point| app.open_menu(TorrentMenu::Actions, point))
            .child(row().width(EDGE_WIDTH).edges(14.0, 0.0, 0.0, 0.0).child(check))
            .children(cells)
            .children(torrent.private.then(|| {
                let lock = row().centered().width(EDGE_WIDTH).inset(Some(lock_place), Some(0.0), None, Some(1.0)).child(labelled_icon(icons::LOCK, 14.0, "Privát torrent").muted());
                lock.when(covers_cells, |lock| lock.background(if chosen { Tint::Selected } else { Tint::Surface }))
            }))
    };

    let page_rows = (((scroll.viewport.height - HEADER_HEIGHT) / ROW_HEIGHT) as usize).max(1);
    let grid = column().grow().scroll_both().id(GRID).tabular().role(Role::Grid).label("Torrentlista").rows(rows + 1).focusable().inner_ring();
    let grid = grid.child(header).on_key(move |app, context, key| {
        if app.torrent_shortcut(key) {
            return true;
        }
        if key.code == KeyCode::Menu || (key.code == KeyCode::F10 && key.shift) {
            let position = menu_position(app, context, scroll.y);
            app.open_menu(TorrentMenu::Actions, position);
            return true;
        }
        let Some(step) = selection_key(key) else { return false };
        let before = app.selection.active.clone();
        app.selection.select_by_key(&app.shown.ids, step, key.control, key.shift, page_rows);
        app.follow_selection();
        if app.selection.active != before
            && let Some(index) = active_row(app)
        {
            context.reveal(GRID, HEADER_HEIGHT + index as f32 * ROW_HEIGHT, ROW_HEIGHT);
        }
        true
    });
    let blank = (scroll.viewport.height - HEADER_HEIGHT - rows as f32 * ROW_HEIGHT).max(0.0);
    let below = column().height(blank).on_press(|app: &mut App, _, _| {
        app.selection.selected.clear();
        app.follow_selection();
    });
    let columns_button = small_icon_button(icons::COLUMNS, "Oszlopok megjelenítése").tooltip("Oszlopok").on_click(|app, context| app.popup = Some(Popup::Columns(context.below())));
    let corner = row().inset(None, Some(0.0), Some(0.0), None).width(EDGE_WIDTH).height(HEADER_HEIGHT - 1.0).background(Tint::Surface).child(columns_button);
    row().grow().align(Align::Stretch).child(VirtualRows::new(scroll, rows, ROW_HEIGHT).fill(grid, build).child(below.key("blank"))).child(corner)
}

fn active_row(app: &App) -> Option<usize> {
    let active = app.selection.active.as_ref()?;
    app.shown.ids.iter().position(|id| id == active)
}

fn menu_position(app: &App, context: &Context, scrolled: f32) -> Point {
    let area = context.origin();
    let below = active_row(app).map_or(0.0, |index| (index + 1) as f32 * ROW_HEIGHT - scrolled);
    Point { x: area.x + 60.0, y: area.y + HEADER_HEIGHT + below.clamp(0.0, (area.height - HEADER_HEIGHT).max(0.0)) }
}

fn cell(column: &Column<Listed>, torrent: &Listed) -> View {
    let full = (column.text)(torrent);
    let moment = match column.id {
        NAME => return text(full).size(14.0).weight(600).shrink(),
        "status" => return status_cell(torrent),
        "down" => return text(full).tint(Tint::Down).shrink(),
        "up" => return text(full).tint(Tint::Up).shrink(),
        "added" => Some(torrent.added_at),
        "completed" => torrent.completed_at,
        _ => None,
    };
    match moment {
        Some(moment) => text(short_date(moment)).tooltip(full).shrink(),
        None => text(full).shrink(),
    }
}

fn status_cell(torrent: &Listed) -> View {
    let status = status(torrent);
    let (picture, tint) = status_look(status);
    let words = torrent.error.clone().unwrap_or_else(|| status.label().to_owned());
    let forced = torrent.forced && !matches!(status, Status::Paused | Status::Finished | Status::Error);
    let forced = forced.then(|| row().padding(2.0, 2.0).radius(5.0).background(Tint::Accent).tint(Tint::OnAccent).child(labelled_icon(icons::FORCED, 12.0, "Kényszerített indítás")));
    let line = row().gap(6.0).weight(600).tint(tint).child(icon(picture, 15.0)).child(text(words).shrink()).children(forced);
    let bar = match status {
        Status::Error => Tint::Error,
        Status::Downloading => Tint::Down,
        _ => Tint::Edge,
    };
    let done = unfinished_percent(torrent).map(|percent| row().gap(8.0).size(12.5).line_height(1.0).child(progress_bar(progress(torrent), bar)).child(text(percent)));
    column().grow().justify(Justify::Center).gap(5.0).child(line).children(done)
}
