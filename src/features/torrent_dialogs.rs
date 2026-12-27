use logic::commands::{ids_of, shared_value};
use logic::format::{bytes, count};
use logic::number_input::{RATE, number_text, parse_number};
use logic::status::Listed;
use model::{TorrentLimits, TorrentSummary};
use ui::{Align, Context, Justify, Tint, column, grid, icon, paragraph, row, text};

use crate::app::{App, Dialog, Submission, TorrentQuestion};
use crate::components::controls::{Look, callout, entry, path_field, picture_button, progress, text_button, text_field};
use crate::components::dialog::{Shape, boxed_list, dialog, dialog_footer, plain_body, title};
use crate::components::{View, icons};
use crate::errors::{Answer, engine_error};
use crate::pickers::PathKind;
use crate::program::Program;

type LimitOf = fn(&TorrentSummary) -> Option<u64>;

const LIMITS: [(&str, LimitOf); 2] = [("Letöltés, MB/s", |torrent| torrent.download_limit), ("Feltöltés, MB/s", |torrent| torrent.upload_limit)];

pub struct TorrentDialog {
    question: TorrentQuestion,
    torrents: Vec<Listed>,
    path: String,
    limits: [Option<String>; 2],
    submission: Submission,
}

impl TorrentDialog {
    fn subject(&self) -> String {
        match &self.torrents[..] {
            [torrent] => torrent.name.clone(),
            torrents => format!("{} torrent", count(torrents.len())),
        }
    }

    fn completed_bytes(&self) -> u64 {
        self.torrents.iter().map(|torrent| torrent.completed_bytes).sum()
    }

    fn is_unchanged(&self) -> bool {
        self.torrents.iter().all(|torrent| torrent.save_path.as_os_str() == self.path.trim())
    }

    fn limit_text(&self, index: usize) -> String {
        let shared = || shared_value(&self.torrents, LIMITS[index].1).flatten();
        self.limits[index].clone().unwrap_or_else(|| number_text(shared().map(|limit| limit as f64), &RATE))
    }

    fn limit_of(&self, index: usize, torrent: &Listed) -> Option<u64> {
        match &self.limits[index] {
            Some(text) => parse_number(text, &RATE).ok().flatten().map(|limit| limit as u64),
            None => LIMITS[index].1(torrent),
        }
    }

    fn can_submit(&self) -> bool {
        !self.submission.busy
            && match self.question {
                TorrentQuestion::Move => !self.path.trim().is_empty() && !self.is_unchanged(),
                TorrentQuestion::Limits => (0..LIMITS.len()).all(|index| parse_number(&self.limit_text(index), &RATE).is_ok()),
                TorrentQuestion::Remove { .. } | TorrentQuestion::MissingFiles => true,
            }
    }
}

impl App {
    fn torrent_dialog(&mut self) -> Option<&mut TorrentDialog> {
        match &mut self.dialog {
            Some(Dialog::Torrent(dialog)) => Some(dialog),
            _ => None,
        }
    }

    pub fn open_torrent_dialog(&mut self, question: TorrentQuestion, torrents: Vec<Listed>) {
        let path = shared_value(&torrents, |torrent| &torrent.save_path).map(|path| path.to_string_lossy().into_owned()).unwrap_or_default();
        if question == TorrentQuestion::Move {
            self.watch_free_space(&path);
        }
        self.dialog = Some(Dialog::Torrent(TorrentDialog { question, torrents, path, limits: [None, None], submission: Submission::default() }));
    }

    fn answer_question(&mut self, work: impl FnOnce(&Program) -> Answer<()> + Send + 'static) {
        self.submit(|app| app.torrent_dialog().map(|dialog| &mut dialog.submission), work, |app, _, ()| app.close_dialog());
    }

    fn confirm_question(&mut self) {
        let Some(dialog) = self.torrent_dialog().filter(|dialog| dialog.can_submit()) else { return };
        let ids = ids_of(&dialog.torrents);
        match dialog.question {
            TorrentQuestion::Remove { trash_data } => self.answer_question(move |program| program.remove_torrents(ids, trash_data)),
            TorrentQuestion::MissingFiles => self.answer_question(move |program| program.engine.download_missing_files(ids).map_err(engine_error)),
            TorrentQuestion::Move => {
                let path = dialog.path.trim().to_owned();
                self.answer_question(move |program| program.move_torrent_data(ids, path.as_ref()));
            }
            TorrentQuestion::Limits => {
                let mut groups: Vec<(TorrentLimits, Vec<String>)> = Vec::new();
                for torrent in &dialog.torrents {
                    let limits = TorrentLimits { download_limit: dialog.limit_of(0, torrent), upload_limit: dialog.limit_of(1, torrent) };
                    match groups.iter_mut().find(|(known, _)| *known == limits) {
                        Some((_, ids)) => ids.push(torrent.id.clone()),
                        None => groups.push((limits, vec![torrent.id.clone()])),
                    }
                }
                self.answer_question(move |program| groups.into_iter().try_for_each(|(limits, ids)| program.engine.set_torrent_limits(ids, limits)).map_err(engine_error));
            }
        }
    }
}

fn close(app: &mut App, _: &mut Context) {
    app.close_dialog();
}

fn confirm(app: &mut App, _: &mut Context) {
    app.confirm_question();
}

pub fn view(app: &App, shown: &TorrentDialog) -> View {
    match shown.question {
        TorrentQuestion::Remove { trash_data } => remove(shown, trash_data),
        TorrentQuestion::Move => move_data(app, shown),
        TorrentQuestion::Limits => limits(shown),
        TorrentQuestion::MissingFiles => missing_files(shown),
    }
}

fn lead(words: String) -> View {
    paragraph(words).size(15.0)
}

fn form(shown: &TorrentDialog, name: &'static str, action: &'static str, content: impl IntoIterator<Item = View>) -> View {
    let head = column().gap(4.0).child(title(name)).child(text(shown.subject()).muted());
    let buttons = [text_button(Look::Plain, "Mégse").on_click(close), text_button(Look::Primary, action).disabled(!shown.can_submit()).on_click(confirm)];
    let footer = dialog_footer(shown.submission.error.as_deref(), None, buttons);
    dialog(Shape { label: name, width: 520.0, height: None }, name, Some(close), [plain_body().child(head).children(content), footer])
}

fn remove(shown: &TorrentDialog, trash_data: bool) -> View {
    let amount = shown.torrents.len();
    let name = match (trash_data, amount > 1) {
        (true, true) => format!("{} torrent és a fájljaik eltávolítása", count(amount)),
        (true, false) => "Torrent és fájljainak eltávolítása".to_owned(),
        (false, true) => format!("{} torrent eltávolítása a listából", count(amount)),
        (false, false) => "Eltávolítás a listából".to_owned(),
    };
    let list = boxed_list(150.0, shown.torrents.iter().map(|torrent| row().child(paragraph(torrent.name.clone()).weight(700).grow()).child(text(bytes(torrent.completed_bytes)).muted())));
    let consequence = if trash_data {
        let words = column().child(lead(format!("{} adat a Lomtárba kerül.", bytes(shown.completed_bytes()))).weight(700)).child(lead("Onnan még visszaállíthatod, amíg ki nem üríted.".to_owned()));
        callout(icons::TRASH, words).background(Tint::ErrorBackground)
    } else {
        lead("A letöltött fájlok megmaradnak a mappájukban.".to_owned())
    };
    let action = if trash_data { picture_button(Look::Danger, icons::TRASH, "Fájlok a Lomtárba") } else { text_button(Look::Primary, "Eltávolítás a listából") };
    let buttons = [text_button(Look::Plain, "Mégse").autofocus().on_click(close), action.disabled(shown.submission.busy).on_click(confirm)];
    let footer = dialog_footer(shown.submission.error.as_deref(), None, buttons);
    dialog(Shape { label: "Eltávolítás", width: 520.0, height: None }, "remove", Some(close), [plain_body().child(title(name)).child(list).child(consequence), footer])
}

fn move_data(app: &App, shown: &TorrentDialog) -> View {
    let set_path = |app: &mut App, _: &mut Context, path: String| {
        app.watch_free_space(&path);
        if let Some(dialog) = app.torrent_dialog() {
            dialog.path = path;
        }
    };
    let field = entry("Új mappa", shown.path.clone(), set_path).autofocus().on_submit(confirm);
    let needed = shown.completed_bytes();
    let free = app.free_bytes(&shown.path);
    let lacks = free.is_some_and(|free| needed > free);
    let bar = free.map(|free| row().child(progress(if free > 0 { needed as f64 / free as f64 } else { 1.0 }, if lacks { Tint::Error } else { Tint::Accent })));
    let available = free.map(|free| text(format!("{} szabad az új helyen", bytes(free))).when(lacks && !shown.is_unchanged(), |text| text.tint(Tint::Error)));
    let amounts = row().wrap().gap(8.0).justify(Justify::Between).child(text(format!("{} áthelyezendő", bytes(needed)))).children(available);
    form(shown, "Áthelyezés", "Áthelyezés", [path_field(PathKind::Folder, field, "Új mappa", None, set_path), column().gap(8.0).children(bar).child(amounts)])
}

fn limits(shown: &TorrentDialog) -> View {
    let fields = LIMITS.iter().enumerate().map(|(index, (label, read))| {
        let words = shown.limit_text(index);
        let mixed = shown.limits[index].is_none() && shared_value(&shown.torrents, read).is_none();
        let error = parse_number(&words, &RATE).err();
        let field = entry(label, words, move |app, _, text| app.torrent_dialog().into_iter().for_each(|dialog| dialog.limits[index] = Some(text.clone())));
        let field = field.placeholder(if mixed { "eltérő értékek" } else { "nincs korlát" }).on_submit(confirm);
        text_field(if index == 0 { field.autofocus() } else { field }, label, error.as_deref(), None)
    });
    form(shown, "Sebességkorlát", "Beállítás", [grid(200.0).gap(16.0).line_gap(14.0).children(fields)])
}

fn missing_files(shown: &TorrentDialog) -> View {
    let name = "Hiányoznak a letöltött fájlok";
    let which = if shown.torrents.len() > 1 { "Ezeknek a torrenteknek" } else { "Ennek a torrentnek" };
    let words = format!("{which} a fájljai nincsenek a helyükön. Ha külső meghajtón vannak, csatlakoztasd, majd indítsd újra a SeedCatet.");
    let list = shown.torrents.iter().map(|torrent| {
        let place = column().grow().child(paragraph(torrent.name.clone()).weight(700)).child(paragraph(torrent.save_path.to_string_lossy().into_owned()).muted());
        row().align(Align::Start).child(icon(icons::WARNING, 20.0).tint(Tint::Error)).child(place)
    });
    let later = text_button(Look::Ghost, "Később döntök").autofocus().on_click(close);
    let remove = text_button(Look::Plain, "Eltávolítás a listából").disabled(shown.submission.busy).on_click(|app, _| {
        let Some(ids) = app.torrent_dialog().map(|dialog| ids_of(&dialog.torrents)) else { return };
        app.answer_question(move |program| program.remove_torrents(ids, false));
    });
    let download = picture_button(Look::Primary, icons::DOWNLOAD, "Hiányzó részek letöltése").disabled(shown.submission.busy).on_click(confirm);
    let footer = dialog_footer(shown.submission.error.as_deref(), Some(later), [remove, download]);
    dialog(Shape { label: name, width: 620.0, height: None }, "missing", Some(close), [plain_body().child(title(name)).child(lead(words)).child(boxed_list(220.0, list)), footer])
}
