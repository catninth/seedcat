use logic::columns::{FILE_PRIORITIES, PRIORITIES, TORRENT_COLUMNS};
use logic::commands::{Action, shared_value};
use logic::file_nodes::Checked;
use logic::format::count;
use logic::status::Listed;
use model::QueueMove;
use ui::{Point, Tint, icon, row, text};

use crate::app::{App, Popup, Request, TorrentMenu, TorrentQuestion};
use crate::components::controls::{Look, Segment, button, checkbox, entry, segmented, text_button};
use crate::components::menu::{Entry, menu, menu_item, menu_line, menu_separator, menu_title};
use crate::components::{View, icons};

const QUEUE_MOVES: [(QueueMove, &str, &str, &str); 4] = [
    (QueueMove::Top, "Legelőre", icons::TO_TOP, ""),
    (QueueMove::Up, "Előrébb", icons::HIGHER, "Ctrl+Fel"),
    (QueueMove::Down, "Hátrébb", icons::LOWER, "Ctrl+Le"),
    (QueueMove::Bottom, "Leghátra", icons::TO_BOTTOM, ""),
];

pub fn selection_title(torrents: &[Listed]) -> String {
    match torrents {
        [torrent] => torrent.name.clone(),
        _ => format!("{} kijelölt torrent", count(torrents.len())),
    }
}

pub fn view(app: &App, popup: &Popup) -> Option<View> {
    let selected = app.selected();
    Some(match popup {
        Popup::Torrent(..) if selected.is_empty() => return None,
        Popup::Torrent(TorrentMenu::Actions, position) => actions(app, &selected, *position),
        Popup::Torrent(TorrentMenu::Labels, position) => labels(app, &selected, *position),
        Popup::Torrent(TorrentMenu::Priority, position) => {
            let current = shared_value(&selected, |torrent| torrent.priority);
            let items = PRIORITIES.map(|(priority, label)| menu_item(Entry { picture: None, label, shortcut: "" }, Some(current == Some(priority)), move |app, _| app.set_selected_priority(priority)));
            menu("Prioritás", *position, 170.0, items)
        }
        Popup::Torrent(TorrentMenu::Queue, position) => {
            let items = QUEUE_MOVES.map(|(movement, label, picture, shortcut)| menu_item(Entry { picture: Some(picture), label, shortcut }, None, move |app, _| app.move_selected_in_queue(movement)));
            menu("Mozgatás a sorban", *position, 230.0, items)
        }
        Popup::Columns(position) => {
            let layout = &app.stored.layout;
            let lines = TORRENT_COLUMNS.iter().skip(1).map(|column| {
                let shown = layout.shows(column.id);
                let check = checkbox(shown.into(), column.header, move |app, _| {
                    app.stored.layout.visible_columns.insert(column.id.to_owned(), !shown);
                });
                menu_line([check, text(column.header)])
            });
            menu("Látható oszlopok", *position, 220.0, std::iter::once(menu_title("Látható oszlopok")).chain(lines))
        }
        Popup::FilePriority { list, indexes, current, position } => {
            let items = FILE_PRIORITIES.map(|(priority, label)| {
                let (list, indexes) = (*list, indexes.clone());
                menu_item(Entry { picture: None, label, shortcut: "" }, Some(*current == Some(priority)), move |app, _| list.set_priority(app, indexes.clone(), priority))
            });
            menu("Prioritás", *position, 140.0, items)
        }
    })
}

fn actions(app: &App, selected: &[Listed], position: Point) -> View {
    let item = |picture: &'static str, label: &'static str, shortcut: &'static str, enabled: bool, action: fn(&mut App)| {
        menu_item(Entry { picture: Some(picture), label, shortcut }, None, move |app, _| action(app)).disabled(!enabled)
    };
    let current = shared_value(selected, |torrent| torrent.priority);
    let priorities = PRIORITIES.map(|(priority, label)| {
        Segment::new(label, current == Some(priority), move |app, _| {
            app.popup = None;
            app.set_selected_priority(priority);
        })
    });
    let moves = QUEUE_MOVES.map(|(movement, label, picture, _)| {
        let step = button(Look::Ghost, [icon(picture, 16.0)]).padding(0.0, 0.0).width(36.0).height(32.0).label(label).tooltip(label);
        step.disabled(!app.can(Action::MoveInQueue)).on_click(move |app, _| app.move_selected_in_queue(movement))
    });
    let labels = menu_item(Entry { picture: Some(icons::LABEL), label: "Címke…", shortcut: "" }, None, move |app, _| app.open_menu(TorrentMenu::Labels, position));
    menu(
        "A torrent műveletei",
        position,
        300.0,
        [
            menu_title(selection_title(selected)),
            item(icons::START, "Indítás", "", app.can(Action::Start), |app| app.start_selected(false)),
            item(icons::FORCED, "Kényszerített indítás", "", app.can(Action::ForceStart), |app| app.start_selected(true)),
            item(icons::STOP, "Leállítás", "", app.can(Action::Pause), |app| app.pause_selected()),
            menu_line([text("Prioritás").grow(), segmented("Prioritás", true, priorities)]),
            menu_line([text("Sorban").grow(), row().gap(2.0).children(moves)]),
            menu_separator(),
            labels,
            item(icons::LIMIT, "Sebességkorlát…", "", true, |app| app.question(TorrentQuestion::Limits)),
            item(icons::REFRESH, "Tracker frissítése", "", app.can(Action::Reannounce), |app| app.reannounce_selected()),
            item(icons::CHECKING, "Újraellenőrzés", "", app.can(Action::Recheck), |app| app.recheck_selected()),
            menu_separator(),
            item(icons::FOLDER, "Mappa megnyitása", "Enter", selected.len() == 1, |app| app.open_selected_folder()),
            item(icons::MOVE, "Áthelyezés…", "", app.can(Action::MoveData), |app| app.question(TorrentQuestion::Move)),
            item(icons::EXPORT, "Exportálás…", "", true, |app| {
                let ids = app.selected_ids();
                app.ask(Request::Export(Some(ids)));
            }),
            item(icons::WARNING, "Hiányzó fájlok…", "", app.can(Action::MissingFiles), |app| app.question(TorrentQuestion::MissingFiles)),
            menu_separator(),
            item(icons::CLOSE, "Eltávolítás a listából", "Del", true, |app| app.question(TorrentQuestion::Remove { trash_data: false })),
            item(icons::TRASH, "Eltávolítás adatokkal", "Shift+Del", true, |app| app.question(TorrentQuestion::Remove { trash_data: true })).tint(Tint::Error),
        ],
    )
}

fn labels(app: &App, selected: &[Listed], position: Point) -> View {
    let total = selected.len();
    let lines = app.shown.labels.iter().map(|label| {
        let amount = selected.iter().filter(|torrent| torrent.labels.contains(label)).count();
        let name = label.clone();
        let check = checkbox(Checked::of(amount, total), label.clone(), move |app, _| app.label_selected(&name, amount < total));
        let partly = (amount > 0 && amount < total).then(|| text(format!("{} közül {}", count(total), count(amount))).muted());
        menu_line([check, text(label.clone()).grow()].into_iter().chain(partly)).key(label)
    });
    let create = |app: &mut App| {
        let label = app.new_label.trim().to_owned();
        if !label.is_empty() {
            app.label_selected(&label, true);
            app.new_label.clear();
        }
    };
    let field = entry("Új címke neve", app.new_label.clone(), |app, _, text| app.new_label = text).height(34.0).placeholder("Új címke").on_submit(move |app, _| create(app));
    let form = row().gap(6.0).edges(6.0, 8.0, 6.0, 4.0).when(!app.shown.labels.is_empty(), |form| form.line_top());
    let form = form.child(field).child(text_button(Look::Plain, "Hozzáad").height(34.0).on_click(move |app, _| create(app)));
    menu("Címke", position, 270.0, lines.chain(std::iter::once(form)))
}
