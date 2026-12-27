use logic::format::{count, integer};
use model::{ExportRequest, ExportResult, TorrentId};
use ui::{Context, Role, column, grid, paragraph};

use crate::app::{App, Dialog, Submission};
use crate::components::controls::{Look, Segment, callout, choice_card, entry, labelled, path_field, segmented, switch_row, text_button};
use crate::components::dialog::{Shape, boxed_list, dialog, dialog_body, dialog_footer, dialog_header};
use crate::components::{View, icons};
use crate::pickers::PathKind;

pub struct ExportDialog {
    ids: Option<Vec<TorrentId>>,
    everything: bool,
    backup: bool,
    backup_path: String,
    folder: String,
    include_settings: bool,
    result: Option<ExportResult>,
    submission: Submission,
}

impl ExportDialog {
    pub fn new(ids: Option<Vec<TorrentId>>) -> Self {
        let everything = ids.is_none();
        Self { ids, everything, backup: everything, backup_path: String::new(), folder: String::new(), include_settings: everything, result: None, submission: Submission::default() }
    }

    fn path(&self) -> &str {
        if self.backup { self.backup_path.trim() } else { self.folder.trim() }
    }

    fn can_submit(&self) -> bool {
        !self.submission.busy && !self.path().is_empty()
    }
}

impl App {
    fn export_dialog(&mut self) -> Option<&mut ExportDialog> {
        match &mut self.dialog {
            Some(Dialog::Export(dialog)) => Some(dialog),
            _ => None,
        }
    }

    fn submit_export(&mut self) {
        let Some(dialog) = self.export_dialog().filter(|dialog| dialog.can_submit()) else { return };
        let ids = dialog.ids.clone().filter(|_| !dialog.everything);
        let path = dialog.path().to_owned();
        let request = if dialog.backup {
            ExportRequest::Backup { path: path.clone().into(), ids, include_settings: dialog.include_settings }
        } else {
            ExportRequest::TorrentFiles { folder: path.clone().into(), ids }
        };
        self.submit(
            |app| app.export_dialog().map(|dialog| &mut dialog.submission),
            move |program| program.run_export(request),
            move |app, _, result| {
                if result.skipped.is_empty() {
                    app.notify(format!("Exportálva ide: {path}"));
                    app.close_dialog();
                } else if let Some(dialog) = app.export_dialog() {
                    dialog.result = Some(result);
                }
            },
        );
    }
}

fn close(app: &mut App, _: &mut Context) {
    app.close_dialog();
}

fn change(change: impl Fn(&mut ExportDialog) + 'static) -> impl Fn(&mut App, &mut Context) + 'static {
    move |app, _| app.export_dialog().into_iter().for_each(&change)
}

pub fn view(_: &App, export: &ExportDialog) -> View {
    let (step, [body, footer]) = match &export.result {
        Some(result) => ("result", result_step(export, result)),
        None => ("form", form_step(export)),
    };
    dialog(Shape { label: "Exportálás", width: 620.0, height: None }, step, Some(close), [dialog_header("Exportálás", close), body, footer])
}

fn result_step(export: &ExportDialog, result: &ExportResult) -> [View; 2] {
    let summary = format!("{} torrent exportálva, {} kimaradt.", integer(result.exported), count(result.skipped.len()));
    let reason = if export.backup { "A mentés a csak v2-es torrenteket nem támogatja:" } else { "A fájllistájuk még nem érkezett meg:" };
    let list = boxed_list(300.0, result.skipped.iter().map(|name| ui::row().child(paragraph(name.clone()).grow())));
    let body = dialog_body().gap(12.0).role(Role::Alert).child(column().child(paragraph(summary).size(15.0).weight(700)).child(paragraph(reason).size(15.0))).child(list);
    [body, dialog_footer(None, None, [text_button(Look::Primary, "Bezárás").on_click(close)])]
}

fn form_step(export: &ExportDialog) -> [View; 2] {
    let selected = export.ids.as_ref().map_or_else(|| "Nincs kijelölés".to_owned(), |ids| format!("{} kijelölt", count(ids.len())));
    let scopes = [
        Segment::new("Az összes", export.everything, change(|dialog| dialog.everything = true)),
        Segment::new(selected, !export.everything, change(|dialog| dialog.everything = false)).disabled(export.ids.is_none()),
    ];
    let kinds = grid(200.0)
        .gap(16.0)
        .line_gap(14.0)
        .role(Role::Group)
        .label("Mi készüljön?")
        .child(choice_card(export.backup, icons::EXPORT, "Biztonsági mentés", "Egyetlen fájl, amelyből minden visszaállítható.").on_click(change(|dialog| dialog.backup = true)))
        .child(choice_card(!export.backup, icons::FILE, ".torrent fájlok", "Külön fájlok egy mappában, más programhoz is.").on_click(change(|dialog| dialog.backup = false)));
    let settings = || switch_row("A beállítások is kerüljenek bele", "", export.include_settings, |app, _, include| app.export_dialog().into_iter().for_each(|dialog| dialog.include_settings = include));
    let set_path = |app: &mut App, _: &mut Context, path: String| {
        let Some(dialog) = app.export_dialog() else { return };
        *(if dialog.backup { &mut dialog.backup_path } else { &mut dialog.folder }) = path;
    };
    let (kind, shown) = if export.backup { (PathKind::SaveBackup, &export.backup_path) } else { (PathKind::Folder, &export.folder) };
    let field = entry("Mentés helye", shown.clone(), set_path).key(export.backup).on_submit(|app, _| app.submit_export());
    let warning = column().child(paragraph("Ne add tovább másnak.").weight(700)).child(paragraph("A privát torrentek fájljai a személyes azonosítódat is tartalmazzák."));
    let body = dialog_body()
        .gap(20.0)
        .child(labelled("Melyik torrentek?", segmented("Melyik torrentek?", false, scopes)))
        .child(kinds)
        .children(export.backup.then(settings))
        .child(path_field(kind, field, "Mentés helye", None, set_path))
        .child(callout(icons::LOCK, warning));
    let buttons = [text_button(Look::Plain, "Mégse").on_click(close), text_button(Look::Primary, "Exportálás").disabled(!export.can_submit()).on_click(|app, _| app.submit_export())];
    [body, dialog_footer(export.submission.error.as_deref(), None, buttons)]
}
