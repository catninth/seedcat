use logic::filters::{LabelFilter, StatusFilter};
use logic::format::{count, rate};
use logic::rate_chart::{Rate, chart_maximum};
use model::{Settings, Theme};
use ui::{Cursor, Frame, Justify, Role, Tint, column, drawing, icon, row, spacer, text};

use crate::app::{App, Request, SESSION_SERIES, now};
use crate::components::cats::peeking_cat;
use crate::components::controls::{Look, button, icon_button, nav_item};
use crate::components::{View, icons};
use crate::features::main_window::rate_chart::rate_line;

const STATUS_FILTERS: [(StatusFilter, &str, &str); 5] = [
    (StatusFilter::All, "Összes", icons::LIST),
    (StatusFilter::Downloading, "Letöltés", icons::DOWNLOAD),
    (StatusFilter::Seeding, "Seedelés", icons::UPLOAD),
    (StatusFilter::Paused, "Leállítva", icons::STOP),
    (StatusFilter::Error, "Hiba", icons::WARNING),
];

pub fn view(app: &App, frame: &Frame, settings: &Settings) -> View {
    let next = if frame.dark { Theme::Light } else { Theme::Dark };
    let theme_label = if frame.dark { "Váltás világos témára" } else { "Váltás sötét témára" };
    let theme = icon_button(if frame.dark { icons::SUN } else { icons::MOON }, 18.0, theme_label).tooltip(theme_label);
    let theme = theme.on_click(move |app, _| {
        if let Some(settings) = app.settings.clone() {
            app.save_settings(Settings { theme: next, ..settings });
        }
    });
    let brand = row().gap(9.0).edges(10.0, 0.0, 4.0, 0.0).child(text("SeedCat").size(20.0).strong().display().grow()).child(theme);
    let add = button(Look::Primary, [icon(icons::ADD, 20.0), text("Hozzáadás")]).height(42.0).size(14.5).tooltip("Ctrl+O").on_click(|app, _| app.ask(Request::Add(None)));

    let statuses = STATUS_FILTERS.map(|(status, label, picture)| {
        let content = [icon(picture, 17.0), text(label).grow(), text(count(app.shown.counts.statuses[status as usize])).muted().tabular()];
        nav_item(app.status == status, content).pressed(app.status == status).on_click(move |app, _| {
            app.status = status;
            app.sidebar_open = false;
            app.refresh();
        })
    });
    let label = |name: String, amount: usize, filter: LabelFilter| {
        let chosen = app.label == filter;
        let item = nav_item(chosen, [text(name).grow(), text(count(amount)).muted().tabular()]).height(29.0).pressed(chosen);
        item.on_click(move |app, _| {
            app.label = filter.clone();
            app.sidebar_open = false;
            app.refresh();
        })
    };
    let counts = &app.shown.counts;
    let labels = column()
        .gap(1.0)
        .role(Role::Group)
        .label("Címkék")
        .child(row().edges(10.0, 0.0, 10.0, 4.0).child(text("Címkék").size(12.5).weight(600).muted()))
        .child(label("Minden címke".to_owned(), app.listing.torrents().len(), LabelFilter::All).key("all"))
        .children(counts.labels.iter().map(|(name, amount)| label(name.clone(), *amount, LabelFilter::Label(name.clone())).key(("label", name))))
        .child(label("Címke nélkül".to_owned(), counts.unlabelled, LabelFilter::None).key("none"));

    let tool = |picture: &'static str, label: &'static str, open: fn(&mut App)| nav_item(false, [icon(picture, 17.0), text(label)]).cursor(Cursor::Hand).on_click(move |app, _| open(app));
    let tools = [
        tool(icons::IMPORT, "Importálás", |app| app.ask(Request::Import)),
        tool(icons::EXPORT, "Összes exportálása", |app| app.ask(Request::Export(None))),
        tool(icons::WIZARD, "Beállítási varázsló", |app| {
            if let Some(settings) = app.settings.clone() {
                app.open_wizard(&settings);
            }
        }),
        tool(icons::SETTINGS, "Beállítások", |app| app.ask(Request::Settings)),
    ];
    let sidebar = column().rigid().scroll().width(212.0).gap(14.0).edges(12.0, 14.0, 12.0, 12.0).line_right().background(Tint::Background).role(Role::Navigation).label("Szűrők és eszközök");
    sidebar
        .child(brand)
        .child(add)
        .child(column().gap(1.0).role(Role::Group).label("Állapot").children(statuses))
        .child(labels)
        .child(spacer())
        .child(traffic(app, settings))
        .child(column().gap(1.0).children(tools))
}

fn traffic(app: &App, settings: &Settings) -> View {
    let (down, up) = app.rates();
    let line = |picture, label: &'static str, value: u64, size: f32, tint: Tint| {
        row().gap(6.0).tint(tint).child(icon(picture, 15.0).role(Role::Image).label(label)).child(text(rate(value)).size(size).weight(700))
    };
    let limit = |limit: Option<u64>| limit.map(|limit| text(format!("korlát: {}", rate(limit))).size(12.0).muted());
    let rates = column()
        .gap(3.0)
        .tabular()
        .child(line(icons::DOWNLOAD, "Letöltés", down, 17.0, Tint::Down))
        .children(limit(settings.download_limit))
        .child(line(icons::UPLOAD, "Feltöltés", up, 14.0, Tint::Up))
        .children(limit(settings.upload_limit));
    let samples = app.history.read(SESSION_SERIES);
    let sparkline = drawing(0.0, 38.0, move |canvas, area| {
        let (maximum, time) = (chart_maximum(&samples), now());
        rate_line(canvas, area, &samples, Rate::Down, time, maximum);
        rate_line(canvas, area, &samples, Rate::Up, time, maximum);
    });
    let mut sparkline = sparkline.role(Role::Image).label("Az összes forgalom az utolsó 5 percben");
    sparkline.style.width = None;
    let panel = column().padding(0.0, 12.0).edges(12.0, 14.0, 12.0, 10.0).border(1.0, Tint::Line).radius(12.0).background(Tint::Surface).role(Role::Region).label("Összes forgalom");
    let panel = panel
        .child(rates)
        .child(row().height(8.0))
        .child(sparkline)
        .child(text("utolsó 5 perc").size(12.0).muted())
        .child(peeking_cat(down + up > 0).inset(None, Some(-39.0), Some(16.0), None));
    column().rigid().justify(Justify::End).edges(0.0, 34.0, 0.0, 0.0).child(panel)
}
