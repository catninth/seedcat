use std::time::Duration;

use ui::{Align, Cursor, Justify, Role, TextAlign, Tint, column, icon, row, selectable};

use crate::app::App;
use crate::components::{View, icons};

const VISIBLE_MS: u64 = 5000;
const LETTER_MS: u64 = 40;

#[derive(Default)]
pub struct Toast {
    pub text: Option<String>,
    number: u64,
}

impl App {
    pub fn notify(&mut self, text: impl Into<String>) {
        let text = text.into();
        let shown = Duration::from_millis(VISIBLE_MS + LETTER_MS * text.chars().count() as u64);
        self.toast = Toast { text: Some(text), number: self.toast.number + 1 };
        let number = self.toast.number;
        self.after(shown, move |app, _| {
            if app.toast.number == number {
                app.toast.text = None;
            }
        });
    }
}

pub fn toast(toast: &Toast) -> Option<View> {
    let text = toast.text.clone()?;
    let close = icon(icons::CLOSE, 16.0);
    let close = row().padding(7.0, 7.0).radius(8.0).child(close).role(Role::Button).label("Értesítés bezárása").focusable().cursor(Cursor::Hand).on_click(|app: &mut App, _| app.toast.text = None);
    let message = selectable(text, TextAlign::Start).weight(600);
    let panel = row().gap(10.0).edges(16.0, 8.0, 8.0, 8.0).radius(12.0).background(Tint::Ink).tint(Tint::Background).shadow().shrink().max_width(900.0).role(Role::Status);
    Some(column().inset(Some(40.0), None, Some(40.0), Some(50.0)).align(Align::Center).justify(Justify::End).child(panel.child(message).child(close)))
}
