use logic::columns::PRIORITIES;
use logic::file_nodes::{FileTree, wanted_bytes};
use logic::format::{bytes, count};
use logic::torrent_source::{INVALID_SOURCE, parse_source};
use model::{AddRequest, FilePriority, Settings, TorrentPreview, TorrentPriority, TorrentSource};
use ui::{Align, Context, Frame, Justify, Role, Tint, column, icon, input, paragraph, row, text};

use crate::app::{App, Dialog, Submission};
use crate::components::cats::cat_head;
use crate::components::controls::{Look, Segment, choice, entry, field_error, field_label, framed, labelled, path_field, picture_button, segmented, switch_row, text_button, text_field, tiny};
use crate::components::dialog::{Shape, centered_body, dialog, dialog_body, dialog_footer, dialog_header};
use crate::components::file_tree::{FileList, file_tree};
use crate::components::{View, icons};
use crate::errors::Answer;
use crate::pickers::PathKind;

const FILES_HEIGHT: f32 = 330.0;

pub struct AddForm {
    preview: TorrentPreview,
    pub files: FileTree,
    save_path: String,
    priority: TorrentPriority,
    labels: Vec<String>,
    new_label: String,
    start: bool,
    submission: Submission,
}

enum Step {
    Source,
    Loading,
    Existing(String),
    Ready(Box<AddForm>),
}

pub struct AddDialog {
    step: Step,
    default_path: String,
    pending: Option<TorrentSource>,
    text: String,
    error: Option<String>,
}

impl AddForm {
    fn selected_count(&self) -> usize {
        self.files.files().iter().filter(|file| file.priority != FilePriority::Skip).count()
    }

    fn can_submit(&self) -> bool {
        !self.submission.busy && !self.save_path.trim().is_empty() && self.selected_count() > 0
    }

    fn select(&mut self, all: bool) {
        let changed = self.files.files().iter().filter(|file| !all || file.priority == FilePriority::Skip).map(|file| file.index).collect::<Vec<_>>();
        self.files.set_priority(&changed, if all { FilePriority::Normal } else { FilePriority::Skip });
    }

    fn create_label(&mut self) {
        let label = std::mem::take(&mut self.new_label).trim().to_owned();
        if !label.is_empty() && !self.labels.contains(&label) {
            self.labels.push(label);
        }
    }
}

impl App {
    fn add_dialog(&mut self) -> Option<&mut AddDialog> {
        match &mut self.dialog {
            Some(Dialog::Add(dialog)) => Some(dialog),
            _ => None,
        }
    }

    pub fn add_form(&mut self) -> Option<&mut AddForm> {
        match &mut self.add_dialog()?.step {
            Step::Ready(form) => Some(form),
            _ => None,
        }
    }

    pub fn waits_for_source(&self) -> bool {
        matches!(&self.dialog, Some(Dialog::Add(AddDialog { step: Step::Source, .. })))
    }

    pub fn open_add_dialog(&mut self, settings: &Settings, source: Option<TorrentSource>) {
        let default_path = settings.download_path.to_string_lossy().into_owned();
        self.watch_free_space(&default_path);
        self.dialog = Some(Dialog::Add(AddDialog { step: Step::Source, default_path, pending: None, text: String::new(), error: None }));
        if let Some(source) = source {
            self.load_source(source);
        }
    }

    pub fn load_source(&mut self, source: TorrentSource) {
        self.dialog_number += 1;
        let number = self.dialog_number;
        let Some(dialog) = self.add_dialog() else { return };
        dialog.step = Step::Loading;
        dialog.error = None;
        dialog.pending = Some(source.clone());
        self.run(
            move |program| program.preview_torrent(source),
            move |app, _, answer| {
                if app.dialog_number == number {
                    app.show_preview(answer);
                }
            },
        );
    }

    pub fn show_preview(&mut self, answer: Answer<TorrentPreview>) {
        let Some(dialog) = self.add_dialog() else { return };
        match answer {
            Ok(preview) if preview.already_added => dialog.step = Step::Existing(preview.name),
            Ok(preview) => {
                dialog.step = Step::Ready(Box::new(AddForm {
                    files: FileTree::contents(preview.files.clone()),
                    preview,
                    save_path: dialog.default_path.clone(),
                    priority: TorrentPriority::Normal,
                    labels: Vec::new(),
                    new_label: String::new(),
                    start: true,
                    submission: Submission::default(),
                }))
            }
            Err(error) => {
                dialog.pending = None;
                dialog.step = Step::Source;
                dialog.error = Some(error);
            }
        }
    }

    fn discard_preview(&mut self) {
        self.dialog_number += 1;
        let Some(dialog) = self.add_dialog() else { return };
        dialog.step = Step::Source;
        if let Some(source) = dialog.pending.take() {
            self.attempt(move |program| program.cancel_preview(source));
        }
    }

    fn submit_source(&mut self) {
        let Some(dialog) = self.add_dialog() else { return };
        match parse_source(&dialog.text) {
            Some(source) => self.load_source(source),
            None => dialog.error = Some(INVALID_SOURCE.to_owned()),
        }
    }

    fn submit_torrent(&mut self) {
        let Some(form) = self.add_form().filter(|form| form.can_submit()) else { return };
        form.create_label();
        let request = AddRequest {
            preview_id: form.preview.id.clone(),
            save_path: form.save_path.trim().into(),
            file_priorities: form.files.files().iter().map(|file| file.priority).collect(),
            priority: form.priority,
            labels: form.labels.clone(),
            start: form.start,
        };
        self.submit(
            |app| app.add_form().map(|form| &mut form.submission),
            move |program| program.add_torrent(request),
            |app, _, ()| app.close_dialog(),
        );
    }
}

fn close(app: &mut App, _: &mut Context) {
    app.discard_preview();
    app.close_dialog();
}

pub fn view(app: &App, frame: &Frame, add: &AddDialog) -> View {
    let shape = Shape { label: "Torrent hozzáadása", width: 820.0, height: None };
    let (step, title) = match &add.step {
        Step::Source => ("source", shape.label),
        Step::Loading => ("loading", shape.label),
        Step::Existing(_) => ("existing", shape.label),
        Step::Ready(form) => ("ready", form.preview.name.as_str()),
    };
    let content = match &add.step {
        Step::Source => source_step(add),
        Step::Loading => {
            let magnet = matches!(add.pending, Some(TorrentSource::Magnet { .. }));
            let hint = "Magnet linknél a fájlok listája a többi felhasználótól érkezik. Ez néha egy-két percig tart.";
            let body = centered_body().child(cat_head(84.0, Tint::Accent, false)).child(text(if magnet { "Fájllista lekérése…" } else { "Betöltés…" }).size(18.0).weight(700));
            let stop = text_button(Look::Plain, "Megszakítás").on_click(|app, _| app.discard_preview());
            [body.children(magnet.then(|| lead(hint.to_owned()))), dialog_footer(None, None, [stop])]
        }
        Step::Existing(name) => {
            let body = centered_body().child(icon(icons::CHECK, 34.0)).child(text("Ez a torrent már a listádban van").size(18.0).weight(700)).child(lead(name.clone()));
            [body, dialog_footer(None, None, [text_button(Look::Primary, "Rendben").on_click(close)])]
        }
        Step::Ready(form) => form_step(app, frame, form),
    };
    dialog(shape, step, Some(close), std::iter::once(dialog_header(title.to_owned(), close)).chain(content))
}

fn lead(words: String) -> View {
    paragraph(words).max_width(420.0).size(15.0).muted().text_align(ui::TextAlign::Center)
}

fn source_step(add: &AddDialog) -> [View; 2] {
    let browse = picture_button(Look::Plain, icons::FOLDER, "Tallózás").on_click(|app, _| app.pick(PathKind::Torrent, |app, _, path| app.load_source(TorrentSource::File { path })));
    let hint = column().centered().gap(8.0).min_height(210.0).padding(20.0, 20.0).border(2.0, Tint::Edge).dashed().radius(14.0).background(Tint::Background);
    let hint = hint.child(icon(icons::FILE, 38.0).tint(Tint::Link)).child(text("Húzd ide a .torrent fájlt").size(17.0).weight(700)).child(browse);
    let label = "vagy illeszd be a magnet linket, illetve a fájl útvonalát";
    let field = entry(label, add.text.clone(), |app, _, text| {
        if let Some(dialog) = app.add_dialog() {
            dialog.text = text;
            dialog.error = None;
        }
    });
    let field = field.placeholder("magnet:?xt=urn:btih:…").autofocus().on_submit(|app, _| app.submit_source());
    let buttons = [text_button(Look::Plain, "Mégse").on_click(close), text_button(Look::Primary, "Tovább").on_click(|app, _| app.submit_source())];
    [dialog_body().gap(20.0).child(hint).child(text_field(field, label, add.error.as_deref(), None)), dialog_footer(None, None, buttons)]
}

fn form_step(app: &App, frame: &Frame, form: &AddForm) -> [View; 2] {
    let change = |change: fn(&mut AddForm)| move |app: &mut App, _: &mut Context| app.add_form().into_iter().for_each(change);
    let selected = form.selected_count();
    let wanted = wanted_bytes(form.files.files());
    let amount = format!("{} / {} fájl, {}", count(selected), count(form.files.files().len()), bytes(wanted));
    let head = row()
        .gap(8.0)
        .child(text(amount).weight(700).grow())
        .child(tiny(text_button(Look::Ghost, "Mind")).on_click(change(|form| form.select(true))))
        .child(tiny(text_button(Look::Ghost, "Egyik sem")).on_click(change(|form| form.select(false))));
    let height = FileList::Added.height_of(form.files.nodes().len().max(form.files.files().len())).min(FILES_HEIGHT);
    let files = framed(file_tree(frame, FileList::Added, &form.files).grow()).rigid().height(height);
    let kind = if form.preview.private { "Privát torrent." } else { "Nyilvános torrent." };
    let comment = if form.preview.comment.is_empty() { String::new() } else { format!(" Megjegyzés: {}", form.preview.comment) };
    let left = column().grow_by(3.0).basis(400.0).gap(10.0).child(head).child(files);
    let left = left.children((selected == 0).then(|| field_error("Válassz ki legalább egy fájlt."))).child(paragraph(format!("{kind}{comment}")).muted());

    let set_path = |app: &mut App, _: &mut Context, path: String| {
        app.watch_free_space(&path);
        if let Some(form) = app.add_form() {
            form.save_path = path;
        }
    };
    let folder = path_field(PathKind::Folder, entry("Célmappa", form.save_path.clone(), set_path).on_submit(|app, _| app.submit_torrent()), "Célmappa", None, set_path);
    let space = app.free_bytes(&form.save_path).map(|free| {
        if wanted > free {
            paragraph(format!("Kevés a hely: {} szabad, {} hiányzik", bytes(free), bytes(wanted - free))).weight(700).tint(Tint::Error).role(Role::Status)
        } else {
            paragraph(format!("{} szabad hely", bytes(free))).muted().role(Role::Status)
        }
    });
    let priorities = PRIORITIES.map(|(priority, label)| Segment::new(label, form.priority == priority, move |app, _| app.add_form().into_iter().for_each(|form| form.priority = priority)));
    let start = switch_row("Letöltés indítása azonnal", "", form.start, |app, _, start| app.add_form().into_iter().for_each(|form| form.start = start));
    let right = column()
        .grow_by(2.0)
        .basis(290.0)
        .gap(16.0)
        .child(column().gap(6.0).child(folder).children(space))
        .child(labelled("Prioritás", segmented("Prioritás", false, priorities)))
        .child(labels(app, form))
        .child(start);
    let body = dialog_body().child(row().wrap().align(Align::Start).gap(28.0).line_gap(20.0).child(left).child(right));
    let buttons = [
        text_button(Look::Plain, "Mégse").on_click(close),
        picture_button(Look::Primary, icons::ADD, "Hozzáadás").disabled(!form.can_submit()).on_click(|app, _| app.submit_torrent()),
    ];
    [body, dialog_footer(form.submission.error.as_deref(), None, buttons)]
}

fn labels(app: &App, form: &AddForm) -> View {
    let known = app.shown.labels.iter().chain(form.labels.iter().filter(|label| !app.shown.labels.contains(label)));
    let pills = known.map(|label| {
        let name = label.clone();
        let pill = row().justify(Justify::Center).height(32.0).padding(0.0, 12.0).radius(16.0).weight(600).child(text(label.clone()));
        choice(form.labels.contains(label), pill).key(label).on_click(move |app, _| {
            let Some(form) = app.add_form() else { return };
            match form.labels.iter().position(|label| *label == name) {
                Some(position) => drop(form.labels.remove(position)),
                None => form.labels.push(name.clone()),
            }
        })
    });
    let create = |app: &mut App, _: &mut Context| app.add_form().into_iter().for_each(AddForm::create_label);
    let field = input(form.new_label.clone()).width(104.0).height(32.0).padding(0.0, 12.0).border(1.0, Tint::Edge).radius(16.0).background(Tint::Surface);
    let field = field.label("Új címke, Enterrel hozzáadva").placeholder("Új címke").on_submit(create).on_blur(create);
    let field = field.on_change(|app, _, text| app.add_form().into_iter().for_each(|form| form.new_label = text.clone()));
    column().gap(6.0).role(Role::Group).label("Címkék").child(field_label("Címkék")).child(row().wrap().gap(6.0).line_gap(6.0).children(pills).child(field.key("new")))
}
