use std::time::Duration;

use logic::columns::IMPORT_COLUMNS;
use logic::format::{count, integer};
use logic::import_selection::{Choices, filled_replacements, is_chosen, is_importable, problem_label};
use logic::sort_rows::Sort;
use model::{ImportItem, ImportPreview, ImportProblem, ImportRequest, ImportResult, ImportSource, PathReplacement};
use ui::{Align, Context, Frame, Role, Tint, column, grid, icon, paragraph, row, text};

use crate::app::{App, Dialog, Submission};
use crate::components::controls::{Look, button, callout, checkbox, choice_card, entry, framed, icon_button, path_field, switch_row, text_button, tiny};
use crate::components::data_table::{DataTable, Look as ColumnLook, table_text};
use crate::components::dialog::{Shape, boxed_list, dialog, dialog_body, dialog_footer, dialog_header};
use crate::components::{View, icons};
use crate::pickers::PathKind;

const RELOCATE_DELAY: Duration = Duration::from_millis(400);
const LOOKS: [ColumnLook; 4] =
    [ColumnLook { share: 0.34, at_end: false }, ColumnLook { share: 0.11, at_end: true }, ColumnLook { share: 0.28, at_end: false }, ColumnLook { share: 0.27, at_end: false }];

struct Loaded {
    source: ImportSource,
    preview: ImportPreview,
    overwrite_existing: bool,
    import_settings: bool,
    replacements: Vec<PathReplacement>,
    applied: Vec<PathReplacement>,
    relocate_error: Option<String>,
    choices: Choices,
    sort: Option<Sort>,
    result: Option<ImportResult>,
}

#[derive(Default)]
pub struct ImportPanel {
    from_backup: bool,
    folder: String,
    backup: String,
    loaded: Option<Loaded>,
    edits: u64,
    submission: Submission,
}

pub struct Buttons {
    pub at_start: Option<View>,
    pub others: Vec<View>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum ImportStep {
    Source,
    Preview,
    Result,
}

impl Loaded {
    fn is_outdated(&self) -> bool {
        filled_replacements(&self.replacements) != self.applied
    }

    fn chosen(&self) -> Vec<&ImportItem> {
        self.preview.items.iter().filter(|item| is_chosen(item, &self.choices, self.overwrite_existing)).collect()
    }
}

impl ImportPanel {
    pub fn step(&self) -> ImportStep {
        match &self.loaded {
            None => ImportStep::Source,
            Some(Loaded { result: None, .. }) => ImportStep::Preview,
            Some(_) => ImportStep::Result,
        }
    }

    fn source(&self) -> ImportSource {
        if self.from_backup {
            ImportSource::Backup { path: self.backup.trim().into() }
        } else {
            ImportSource::Utorrent { folder: Some(self.folder.trim()).filter(|folder| !folder.is_empty()).map(Into::into) }
        }
    }

    fn can_load(&self) -> bool {
        !self.submission.busy && (!self.from_backup || !self.backup.trim().is_empty())
    }
}

impl App {
    fn import_panel(&mut self) -> Option<&mut ImportPanel> {
        match (&mut self.wizard, &mut self.dialog) {
            (Some(wizard), _) => Some(&mut wizard.import),
            (None, Some(Dialog::Import(panel))) => Some(panel),
            _ => None,
        }
    }

    fn loaded_import(&mut self) -> Option<&mut Loaded> {
        self.import_panel()?.loaded.as_mut()
    }

    fn import_submission(&mut self) -> Option<&mut Submission> {
        self.import_panel().map(|panel| &mut panel.submission)
    }

    fn load_import(&mut self) {
        let Some(panel) = self.import_panel().filter(|panel| panel.can_load()) else { return };
        let source = panel.source();
        let read = source.clone();
        self.submit(Self::import_submission, move |program| program.preview_import(&read), move |app, _, preview| app.show_import(source, preview));
    }

    pub fn show_import(&mut self, source: ImportSource, preview: ImportPreview) {
        let Some(panel) = self.import_panel() else { return };
        panel.loaded = Some(Loaded {
            source,
            preview,
            overwrite_existing: false,
            import_settings: false,
            replacements: Vec::new(),
            applied: Vec::new(),
            relocate_error: None,
            choices: Choices::new(),
            sort: None,
            result: None,
        });
    }

    fn reload_import(&mut self) {
        let Some(loaded) = self.loaded_import() else { return };
        let (source, replacements) = (loaded.source.clone(), filled_replacements(&loaded.replacements));
        let applied = replacements.clone();
        self.submit(
            Self::import_submission,
            move |program| {
                let preview = program.preview_import(&source)?;
                if replacements.is_empty() { Ok(preview) } else { program.relocate_import(preview.token, replacements) }
            },
            move |app, _, preview| {
                if let Some(loaded) = app.loaded_import() {
                    loaded.preview = preview;
                    loaded.applied = applied;
                    loaded.relocate_error = None;
                }
            },
        );
    }

    fn edit_replacements(&mut self, edit: impl FnOnce(&mut Vec<PathReplacement>)) {
        let Some(panel) = self.import_panel() else { return };
        let Some(loaded) = &mut panel.loaded else { return };
        edit(&mut loaded.replacements);
        if !loaded.is_outdated() {
            return;
        }
        panel.edits += 1;
        let edits = panel.edits;
        self.after(RELOCATE_DELAY, move |app, _| app.relocate(edits));
    }

    fn relocate(&mut self, edits: u64) {
        let Some(loaded) = self.import_panel().filter(|panel| panel.edits == edits).and_then(|panel| panel.loaded.as_mut()) else { return };
        let (token, replacements) = (loaded.preview.token.clone(), filled_replacements(&loaded.replacements));
        let (applied, asked) = (replacements.clone(), token.clone());
        self.run(
            move |program| program.relocate_import(asked, replacements),
            move |app, _, answer| {
                let current = app.import_panel().filter(|panel| panel.edits == edits).and_then(|panel| panel.loaded.as_mut());
                let Some(loaded) = current.filter(|loaded| loaded.preview.token == token) else { return };
                match answer {
                    Ok(preview) => {
                        loaded.preview = preview;
                        loaded.applied = applied;
                        loaded.relocate_error = None;
                    }
                    Err(error) => loaded.relocate_error = Some(error),
                }
            },
        );
    }

    fn submit_import(&mut self) {
        let Some(loaded) = self.loaded_import() else { return };
        let keys: Vec<_> = loaded.chosen().into_iter().map(|item| item.key.clone()).collect();
        if loaded.is_outdated() || keys.is_empty() {
            return;
        }
        let with_settings = loaded.import_settings;
        let request = ImportRequest {
            token: loaded.preview.token.clone(),
            keys,
            path_replacements: filled_replacements(&loaded.replacements),
            overwrite_existing: loaded.overwrite_existing,
            import_settings: with_settings,
        };
        self.submit(Self::import_submission, move |program| program.run_import(request), move |app, _, result| app.finish_import(result, with_settings));
    }

    fn finish_import(&mut self, result: ImportResult, with_settings: bool) {
        let imported = result.imported;
        let complete = result.skipped == 0 && result.failed.is_empty();
        if let Some(loaded) = self.loaded_import() {
            loaded.result = Some(result);
        }
        if self.wizard.is_some() {
            return self.advance_after_import(imported, complete, with_settings);
        }
        if complete {
            self.notify(format!("{} torrent importálva, leállítva várják az indítást.", integer(imported)));
            self.close_dialog();
        }
    }
}

fn close(app: &mut App, _: &mut Context) {
    app.close_dialog();
}

fn change(change: impl Fn(&mut Loaded) + 'static) -> impl Fn(&mut App, &mut Context) + 'static {
    move |app, _| app.loaded_import().into_iter().for_each(&change)
}

pub fn dialog_view(frame: &Frame, panel: &ImportPanel) -> View {
    let button = if panel.step() == ImportStep::Result { text_button(Look::Primary, "Rendben") } else { text_button(Look::Plain, "Mégse") };
    let buttons = Buttons { at_start: None, others: vec![button.on_click(close)] };
    let shape = Shape { label: "Importálás", width: 900.0, height: Some(780.0) };
    dialog(shape, "import", Some(close), std::iter::once(dialog_header("Importálás", close)).chain(view(frame, panel, buttons)))
}

pub fn view(frame: &Frame, panel: &ImportPanel, buttons: Buttons) -> [View; 2] {
    match &panel.loaded {
        None => source_step(panel, buttons),
        Some(loaded) => match &loaded.result {
            Some(result) => result_step(result, buttons),
            None => preview_step(frame, panel, loaded, buttons),
        },
    }
}

fn source_step(panel: &ImportPanel, buttons: Buttons) -> [View; 2] {
    let choose = |from_backup: bool| move |app: &mut App, _: &mut Context| app.import_panel().into_iter().for_each(|panel| panel.from_backup = from_backup);
    let kinds = grid(200.0)
        .gap(16.0)
        .line_gap(14.0)
        .role(Role::Group)
        .label("Honnan?")
        .child(choice_card(!panel.from_backup, icons::IMPORT, "uTorrent", "A listád és a letöltött fájljaid helye átjön.").on_click(choose(false)))
        .child(choice_card(panel.from_backup, icons::FILE, "SeedCat biztonsági mentés", "Egy korábban exportált mentés.").on_click(choose(true)));
    let set_path = |app: &mut App, _: &mut Context, path: String| {
        let Some(panel) = app.import_panel() else { return };
        *(if panel.from_backup { &mut panel.backup } else { &mut panel.folder }) = path;
    };
    let (kind, label, path, hint) = if panel.from_backup {
        (PathKind::OpenBackup, "A mentés helye", &panel.backup, "")
    } else {
        (PathKind::Folder, "Adatmappa (elhagyható)", &panel.folder, "Üresen a uTorrent szokásos mappája")
    };
    let field = entry(label, path.clone(), set_path).key(label).placeholder(hint).on_submit(|app, _| app.load_import());
    let load = text_button(Look::Primary, if panel.submission.busy { "Beolvasás…" } else { "Lista beolvasása" }).disabled(!panel.can_load()).on_click(|app, _| app.load_import());
    let footer = dialog_footer(panel.submission.error.as_deref(), buttons.at_start, buttons.others.into_iter().chain([load]));
    [dialog_body().gap(20.0).child(kinds).child(path_field(kind, field, label, None, set_path)), footer]
}

fn preview_step(frame: &Frame, panel: &ImportPanel, loaded: &Loaded, buttons: Buttons) -> [View; 2] {
    let preview = &loaded.preview;
    let chosen = loaded.chosen().len();
    let busy = panel.submission.busy;
    let running = || {
        let words = column().child(paragraph("A uTorrent még fut.").weight(700)).child(paragraph("Zárd be, hogy a legfrissebb állapot kerüljön át."));
        let again = button(Look::Plain, [icon(icons::REFRESH, 16.0), text("Újraolvasás")]).height(32.0).disabled(busy).on_click(|app, _| app.reload_import());
        callout(icons::WARNING, words).align(Align::Center).rigid().role(Role::Status).child(again)
    };
    let choose_all = |wanted: bool| change(move |loaded| loaded.choices = loaded.preview.items.iter().map(|item| (item.key.clone(), wanted)).collect());
    let head = row()
        .rigid()
        .gap(8.0)
        .child(text(format!("{} / {} torrent kiválasztva", count(chosen), count(preview.items.len()))).weight(700).grow())
        .child(tiny(text_button(Look::Ghost, "Mind")).on_click(choose_all(true)))
        .child(tiny(text_button(Look::Ghost, "Egyik sem")).on_click(choose_all(false)));

    let table =
        DataTable { name: "import", label: "Importálható torrentek", columns: &IMPORT_COLUMNS, looks: &LOOKS, rows: &preview.items, sort: &loaded.sort, smallest: 720.0 };
    let cell = |item: &ImportItem, column: usize, content: String| {
        let serious = item.problem.is_some_and(|problem| problem != ImportProblem::AlreadyAdded) || item.writes_outside_save_path;
        let cell = table_text(content);
        match column {
            0 => cell.weight(700),
            3 => cell.tint(if serious { Tint::Error } else { Tint::Muted }),
            _ => cell,
        }
    };
    let check = |item: &ImportItem| {
        let wanted = is_chosen(item, &loaded.choices, loaded.overwrite_existing);
        let key = item.key.clone();
        checkbox(wanted.into(), item.name.clone(), change(move |loaded| _ = loaded.choices.insert(key.clone(), !wanted))).disabled(!is_importable(item, loaded.overwrite_existing))
    };
    let table = table.view(frame, |app, sort| app.loaded_import().into_iter().for_each(|loaded| loaded.sort = Some(sort.clone())), cell, Some(&check));
    let table = framed(table).grow().min_height(200.0);

    let outside = preview.items.iter().filter(|item| item.writes_outside_save_path).count();
    let outside = (outside > 0).then(|| {
        let words = format!("{} torrent a saját mappáján kívülre is ír.", count(outside));
        column().rigid().child(paragraph(words).weight(700)).child(paragraph("Csak akkor válaszd ki, ha megbízol a forrásában."))
    });
    let overwrite = switch_row("A listában lévők felülírása", "", loaded.overwrite_existing, |app, _, value| app.loaded_import().into_iter().for_each(|loaded| loaded.overwrite_existing = value));
    let settings = || switch_row("A mentésben lévő beállítások átvétele", "", loaded.import_settings, |app, _, value| app.loaded_import().into_iter().for_each(|loaded| loaded.import_settings = value));
    let body = dialog_body()
        .gap(14.0)
        .children(preview.utorrent_running.then(running))
        .child(head)
        .child(table)
        .children(outside)
        .child(replacements(loaded))
        .child(overwrite.rigid())
        .children(preview.contains_settings.then(|| settings().rigid()));

    let relocating = loaded.is_outdated() && loaded.relocate_error.is_none();
    let words = if relocating { "Ellenőrzés…".to_owned() } else { format!("{} torrent importálása", count(chosen)) };
    let submit = button(Look::Primary, [text(words)]).disabled(busy || loaded.is_outdated() || chosen == 0).on_click(|app, _| app.submit_import());
    let back = text_button(Look::Ghost, "Vissza").on_click(|app, _| app.import_panel().into_iter().for_each(|panel| panel.loaded = None));
    let error = panel.submission.error.as_ref().or(loaded.relocate_error.as_ref());
    [body, dialog_footer(error.map(String::as_str), Some(back), buttons.others.into_iter().chain([submit]))]
}

fn replacements(loaded: &Loaded) -> View {
    let field = |index: usize, label: &'static str, value: &str, part: fn(&mut PathReplacement) -> &mut String| {
        entry(label, value, move |app, _, text| app.edit_replacements(|items| items.get_mut(index).into_iter().for_each(|item| *part(item) = text.clone()))).placeholder(label)
    };
    let lines = loaded.replacements.iter().enumerate().map(|(index, item)| {
        let remove = icon_button(icons::CLOSE, 16.0, "Csere törlése").on_click(move |app, _| app.edit_replacements(|items| drop(items.remove(index))));
        let from = field(index, "Régi útvonal", &item.from, |item| &mut item.from);
        row().gap(8.0).child(from).child(text("→")).child(field(index, "Új útvonal", &item.to, |item| &mut item.to)).child(remove)
    });
    let words = if loaded.replacements.is_empty() { "Csere megadása" } else { "Újabb csere" };
    let add = tiny(button(Look::Ghost, [icon(icons::ADD, 16.0), text(words)])).align_self(Align::Start);
    let add = add.on_click(|app, _| app.edit_replacements(|items| items.push(PathReplacement { from: String::new(), to: String::new() })));
    let head = row().gap(4.0).child(text("Mappacsere").weight(700)).child(text("ha a fájlok azóta máshová kerültek").muted());
    column().rigid().gap(8.0).child(head).children(lines).child(add)
}

fn result_step(result: &ImportResult, buttons: Buttons) -> [View; 2] {
    let done = column().role(Role::Status).child(paragraph(format!("{} torrent átjött.", integer(result.imported))).size(15.0).weight(700));
    let done = done.children((result.imported > 0).then(|| paragraph("Leállítva várnak, amíg el nem indítod őket.").size(15.0)));
    let skipped = (result.skipped > 0).then(|| paragraph(format!("{} torrent már a listában volt.", integer(result.skipped))));
    let failed = (!result.failed.is_empty()).then(|| {
        let list = result.failed.iter().map(|item| {
            let words = column().grow().child(paragraph(item.name.clone()).weight(700)).child(paragraph(problem_label(item.problem)).muted());
            row().align(Align::Start).child(icon(icons::WARNING, 18.0).tint(Tint::Error)).child(words)
        });
        column().gap(8.0).child(text("Kimaradt:").weight(700)).child(boxed_list(420.0, list))
    });
    [dialog_body().gap(20.0).child(done).children(skipped).children(failed), dialog_footer(None, buttons.at_start, buttons.others)]
}
