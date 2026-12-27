use ui::{Context, Cursor, Justify, KeyCode, Point, Role, Tint, column, icon, row, text};

use crate::app::App;
use crate::components::{View, icons};

pub fn menu(label: &'static str, position: Point, width: f32, content: impl IntoIterator<Item = View>) -> View {
    let panel = column().scroll().near(position).width(width).padding(6.0, 6.0).border(1.0, Tint::Line).radius(12.0).background(Tint::Surface).shadow();
    let panel = panel.role(Role::Menu).label(label).modal(label, true).children(content).on_key(|app: &mut App, _, key| {
        let closes = matches!(key.code, KeyCode::Escape | KeyCode::Tab);
        if closes {
            app.popup = None;
        }
        closes
    });
    let layer = column().cover().on_press(|app: &mut App, _, _| app.popup = None);
    column().cover().child(layer).child(panel)
}

pub struct Entry {
    pub picture: Option<&'static str>,
    pub label: &'static str,
    pub shortcut: &'static str,
}

pub fn menu_item(entry: Entry, chosen: Option<bool>, action: impl Fn(&mut App, &mut Context) + 'static) -> View {
    let item = row().gap(10.0).height(34.0).padding(0.0, 10.0).radius(7.0).hover(Tint::Sunken).children(entry.picture.map(|picture| icon(picture, 16.0))).child(text(entry.label).grow());
    let item = item.when(!entry.shortcut.is_empty(), |item| item.child(text(entry.shortcut).size(12.5).muted()));
    let item = item.when(chosen == Some(true), |item| item.child(icon(icons::CHECK, 16.0)));
    let item = item.role(Role::Button).focusable().inner_ring().cursor(Cursor::Hand).on_click(move |app: &mut App, context| {
        app.popup = None;
        action(app, context);
    });
    match chosen {
        Some(chosen) => item.pressed(chosen),
        None => item,
    }
}

pub fn menu_title(title: impl Into<String>) -> View {
    row().edges(10.0, 5.0, 10.0, 7.0).size(12.5).weight(600).muted().child(text(title.into()).grow())
}

pub fn menu_separator() -> View {
    row().padding(3.0, 0.0).child(row().height(1.0).grow().background(Tint::Line))
}

pub fn menu_line(content: impl IntoIterator<Item = View>) -> View {
    row().justify(Justify::Start).gap(10.0).min_height(34.0).padding(0.0, 10.0).children(content)
}
