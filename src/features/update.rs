use ui::{Role, Tint, column, paragraph, row, text};

use crate::app::App;
use crate::components::controls::{Look, picture_button, progress, small_icon_button, text_button};
use crate::components::{View, icons};
use crate::features::main_window::notices::notice;

pub fn update_notice(app: &App) -> Option<View> {
    let state = app.update.as_ref().filter(|state| state.offers())?;
    let busy = state.is_busy();
    if !busy && app.dismissed_update == state.version {
        return None;
    }
    let failed = state.failed();
    let message = paragraph(state.text()).weight(700).grow().basis(240.0).when(state.notes.is_some(), |message| message.tooltip(state.notes.clone().unwrap_or_default()));
    let notice = notice(if failed { icons::WARNING } else { icons::DOWNLOAD }, failed).child(message);
    if busy {
        return Some(notice.children(state.progress.map(|percent| row().width(160.0).child(progress(f64::from(percent) / 100.0, Tint::Accent)))));
    }
    let version = state.version.clone();
    let install = text_button(Look::Plain, if failed { "Újra" } else { "Telepítés és újraindítás" }).height(32.0).on_click(|app, _| app.install_update());
    let close = small_icon_button(icons::CLOSE, "Értesítés bezárása").on_click(move |app, _| app.dismissed_update = version.clone());
    Some(notice.child(install).child(close))
}

pub fn update_row(app: &App) -> Option<View> {
    let state = app.update.as_ref()?;
    let status = paragraph(state.text()).role(Role::Status).tint(if state.failed() { Tint::Error } else { Tint::Muted });
    let words = column().grow().child(text(format!("SeedCat {}", state.current)).weight(700)).child(status);
    let install = || picture_button(Look::Primary, icons::DOWNLOAD, "Telepítés").disabled(state.is_busy()).on_click(|app, _| app.install_update());
    let check = picture_button(Look::Plain, icons::REFRESH, "Frissítés keresése").disabled(state.is_busy()).on_click(|app, _| app.check_for_update());
    let line = row().wrap().gap(16.0).child(words.basis(200.0)).children(state.version.is_some().then(install)).child(check);
    Some(column().edges(0.0, 16.0, 0.0, 0.0).line_top().child(line))
}
