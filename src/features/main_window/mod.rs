pub mod details;
pub mod menus;
pub mod notices;
mod rate_chart;
mod shortcuts;
mod sidebar;
mod toolbar;
pub mod torrent_table;

use logic::filters::{LabelFilter, StatusFilter};
use logic::format::{bytes, count, integer};
use model::Settings;
use ui::{Frame, Role, Tint, column, icon, paragraph, row, spacer, text};

use crate::app::{App, Request};
use crate::components::cats::sleeping_cat;
use crate::components::controls::{Look, button, picture_button, text_button};
use crate::components::{View, icons};
use crate::features::update::update_notice;

const NARROW: f32 = 900.0;

impl App {
    fn clear_filters(&mut self) {
        self.status = StatusFilter::All;
        self.label = LabelFilter::All;
        self.search.clear();
        self.refresh();
    }

    pub fn toggle_details(&mut self) {
        let layout = &mut self.stored.layout;
        layout.details_open = !layout.details_open;
        self.load_details();
    }
}

pub fn view(app: &App, frame: &Frame, settings: &Settings) -> View {
    let narrow = frame.size.width <= NARROW;
    let list = row().grow().min_height(150.0).align(ui::Align::Stretch).child(list_area(app, frame));
    let details = (app.stored.layout.details_open && !app.listing.torrents().is_empty()).then(|| details::view(app, frame));
    let main = column()
        .grow()
        .background(Tint::Surface)
        .role(Role::Main)
        .child(toolbar::view(app, frame, narrow))
        .children(update_notice(app))
        .children(notices::missing_notice(app))
        .children(notices::unreadable_notice(app))
        .child(list)
        .children(details)
        .child(footer(app, settings));
    let sidebar = || sidebar::view(app, frame, settings);
    let window = row().grow().align(ui::Align::Stretch);
    if narrow {
        let floating = app.sidebar_open.then(|| sidebar().inset(Some(0.0), Some(59.0), None, Some(0.0)).shadow());
        return window.child(main).children(floating);
    }
    window.child(sidebar()).child(main)
}

fn placeholder(content: impl IntoIterator<Item = View>) -> View {
    column().grow().scroll().centered().gap(12.0).padding(24.0, 24.0).children(content)
}

fn headline(title: &'static str) -> View {
    text(title).size(25.0).strong().line_height(1.2).display().role(Role::Heading)
}

fn list_area(app: &App, frame: &Frame) -> View {
    let hint = |words: String| paragraph(words).max_width(440.0).size(15.0).muted().text_align(ui::TextAlign::Center);
    if let Some(error) = &app.list_error {
        return placeholder([icon(icons::WARNING, 40.0).tint(Tint::Error), headline("A torrentlista nem tölthető be"), hint(error.clone())]).role(Role::Alert);
    }
    if !app.loaded {
        return placeholder([text("Betöltés…").muted()]).role(Role::Status);
    }
    if app.listing.torrents().is_empty() {
        let add = picture_button(Look::Primary, icons::ADD, "Torrent hozzáadása").height(42.0).on_click(|app, _| app.ask(Request::Add(None)));
        let import = picture_button(Look::Plain, icons::IMPORT, "Importálás").height(42.0).on_click(|app, _| app.ask(Request::Import));
        let words = "Húzz ide egy .torrent fájlt, illessz be egy magnet linket a Ctrl+V billentyűkkel, vagy hozd át a régi listádat.";
        return placeholder([sleeping_cat(), headline("Még nincs torrented"), hint(words.to_owned()), row().wrap().gap(8.0).edges(0.0, 4.0, 0.0, 0.0).child(add).child(import)]);
    }
    if app.shown.rows.is_empty() {
        let clear = text_button(Look::Primary, "Szűrők törlése").on_click(|app, _| app.clear_filters());
        return placeholder([icon(icons::SEARCH, 36.0).muted(), headline("Nincs találat"), clear]).role(Role::Status);
    }
    torrent_table::view(app, frame)
}

fn footer(app: &App, settings: &Settings) -> View {
    let selected = app.selected();
    let (counted, word) = if selected.is_empty() { (app.listing.torrents(), "torrent") } else { (&selected[..], "kijelölve") };
    let total = counted.iter().map(|torrent| torrent.wanted_bytes).sum();
    let open = app.stored.layout.details_open;
    let toggle = button(Look::Ghost, [icon(icons::PANEL, 16.0), text("Részletek")]).height(28.0).padding(0.0, 8.0).tint(Tint::Ink).pressed(open).on_click(|app, _| app.toggle_details());
    let nodes = app.stats.as_ref().filter(|_| settings.dht).map(|stats| text(format!("{} DHT-csomópont", integer(stats.dht_nodes))));
    let port = app.stats.as_ref().map(|stats| match stats.listen_port {
        Some(port) => text(format!("Port: {port}")),
        None => text(format!("A {}-es port nem nyílt meg", settings.listen_port)).tint(Tint::Error),
    });
    let footer = row().wrap().rigid().gap(18.0).line_gap(2.0).min_height(36.0).edges(14.0, 4.0, 8.0, 4.0).line_top().background(Tint::Background).size(13.0).muted().tabular();
    footer.child(text(format!("{} {word}, {}", count(counted.len()), bytes(total))).weight(600).tint(Tint::Ink)).child(spacer()).children(nodes).children(port).child(toggle)
}
