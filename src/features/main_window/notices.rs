use logic::format::count as count_text;
use ui::{Role, Tint, column, icon, paragraph, row};

use crate::app::{App, Request, TorrentQuestion};
use crate::components::controls::{Look, small_icon_button, text_button};
use crate::components::{View, icons};

pub fn notice(picture: &'static str, failed: bool) -> View {
    let notice = row().wrap().rigid().gap(10.0).line_gap(4.0).min_height(45.0).padding(6.0, 14.0).line_bottom().background(if failed { Tint::ErrorBackground } else { Tint::Notice });
    notice.role(Role::Status).child(icon(picture, 18.0).when(failed, |picture| picture.tint(Tint::Error)))
}

pub fn missing_notice(app: &App) -> Option<View> {
    let count = app.shown.missing.len();
    let words = paragraph(format!("{} torrent fájljai hiányoznak.", count_text(count))).weight(700).grow().basis(240.0);
    let open = text_button(Look::Plain, "Megnézem").height(32.0).on_click(|app, _| app.ask(Request::Torrent(TorrentQuestion::MissingFiles, app.shown.missing.clone())));
    (count > 0).then(|| notice(icons::WARNING, true).child(words).child(open))
}

pub fn unreadable_notice(app: &App) -> Option<View> {
    let words = column()
        .grow()
        .basis(240.0)
        .child(paragraph(format!("{} torrentet nem sikerült betölteni.", count_text(app.unreadable))).weight(700))
        .child(paragraph("A letöltött fájlok megmaradtak, a torrenteket add hozzá újra."));
    let close = small_icon_button(icons::CLOSE, "Figyelmeztetés bezárása").on_click(|app, _| app.unreadable = 0);
    (app.unreadable > 0).then(|| notice(icons::INFO, false).child(words).child(close))
}
