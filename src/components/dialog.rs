use std::hash::Hash;

use ui::{Align, Context, Justify, KeyCode, Role, Tint, column, paragraph, row, spacer};

use crate::app::App;
use crate::components::controls::{field_error, icon_button};
use crate::components::{View, icons};

pub struct Shape {
    pub label: &'static str,
    pub width: f32,
    pub height: Option<f32>,
}

pub fn dialog(shape: Shape, step: impl Hash, close: Option<fn(&mut App, &mut Context)>, content: impl IntoIterator<Item = View>) -> View {
    let panel = column().width(shape.width).shrink().radius(16.0).background(Tint::Surface).shadow().size(14.0).line_height(1.4).children(content);
    let panel = match shape.height {
        Some(height) => panel.height(height),
        None => panel,
    };
    let panel = panel.role(Role::Dialog).label(shape.label).modal(step, false).on_key(move |app, context, key| {
        let closes = key.code == KeyCode::Escape && close.is_some();
        if let Some(close) = close.filter(|_| closes) {
            close(app, context);
        }
        closes
    });
    column().cover().background(Tint::Scrim).padding(12.0, 12.0).align(Align::Center).justify(Justify::Center).child(panel)
}

pub fn title(content: impl Into<String>) -> View {
    paragraph(content.into()).size(22.0).strong().line_height(1.2).display().role(Role::Heading)
}

pub fn dialog_header(name: impl Into<String>, close: fn(&mut App, &mut Context)) -> View {
    row().gap(12.0).edges(24.0, 18.0, 14.0, 14.0).child(title(name).grow()).child(icon_button(icons::CLOSE, 18.0, "Bezárás").on_click(close))
}

pub fn dialog_body() -> View {
    column().grow().scroll().edges(24.0, 4.0, 24.0, 20.0)
}

pub fn plain_body() -> View {
    column().grow().scroll().line_gap(14.0).padding(24.0, 24.0)
}

pub fn centered_body() -> View {
    dialog_body().centered().line_gap(12.0).min_height(360.0).role(Role::Status)
}

pub fn dialog_footer(error: Option<&str>, at_start: Option<View>, buttons: impl IntoIterator<Item = View>) -> View {
    let footer = row().wrap().justify(Justify::End).gap(10.0).padding(14.0, 24.0).line_top().children(at_start);
    let footer = match error {
        Some(error) => footer.child(field_error(error.to_owned()).grow().basis(200.0)),
        None => footer.child(spacer()),
    };
    footer.children(buttons)
}

pub fn boxed_list(height: f32, rows: impl IntoIterator<Item = View>) -> View {
    let rows = rows.into_iter().map(|row| row.gap(12.0).padding(9.0, 12.0).role(Role::ListItem));
    column().scroll().rigid().max_height(height).border(1.0, Tint::Line).radius(10.0).role(Role::List).children(rows)
}
