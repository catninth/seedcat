use logic::settings_fields::Section;
use model::Settings;
use ui::{Align, Context, Cursor, Frame, Role, Tint, column, icon, row, spacer, text};

use crate::app::{App, Dialog, Request, Submission};
use crate::components::controls::{Look, labelled_icon, nav_item, text_button};
use crate::components::dialog::{Shape, dialog, dialog_footer, dialog_header};
use crate::components::{View, icons};
use crate::features::settings_fields::{SettingsForm, section_fields};
use crate::features::update::update_row;

const SIDE_BY_SIDE_ABOVE: f32 = 680.0;

pub struct SettingsDialog {
    pub form: SettingsForm,
    section: Section,
    tried: bool,
    submission: Submission,
}

impl SettingsDialog {
    pub fn new(settings: Settings) -> Self {
        Self { form: SettingsForm::new(settings), section: Section::Appearance, tried: false, submission: Submission::default() }
    }
}

impl App {
    fn settings_dialog(&mut self) -> Option<&mut SettingsDialog> {
        match &mut self.dialog {
            Some(Dialog::Settings(dialog)) => Some(dialog),
            _ => None,
        }
    }

    fn leave_settings_for(&mut self, open: fn(&mut Self)) {
        let saved = self.settings.clone();
        let Some(dialog) = self.settings_dialog() else { return };
        if saved.as_ref() != Some(&dialog.form.settings) || !dialog.form.problems().is_empty() {
            dialog.submission.error = Some("Előbb mentsd vagy vesd el a módosításokat.".to_owned());
            return;
        }
        self.close_dialog();
        open(self);
    }

    fn submit_settings(&mut self) {
        let Some(dialog) = self.settings_dialog() else { return };
        let problems = dialog.form.problems();
        if let Some(first) = problems.first() {
            dialog.tried = true;
            if problems.iter().all(|problem| problem.section != dialog.section) {
                dialog.section = first.section;
            }
            return;
        }
        let settings = dialog.form.settings.clone();
        self.submit(
            |app| app.settings_dialog().map(|dialog| &mut dialog.submission),
            move |program| program.save_settings(settings),
            |app, _, ()| app.close_dialog(),
        );
    }
}

fn close(app: &mut App, _: &mut Context) {
    app.close_dialog();
}

pub fn is_wide(frame: &Frame) -> bool {
    frame.size.width > SIDE_BY_SIDE_ABOVE
}

pub fn side_layout(frame: &Frame, side: View, main: View) -> View {
    let layout = if is_wide(frame) { row().align(Align::Stretch) } else { column() };
    layout.grow().child(side).child(main)
}

pub fn side(frame: &Frame, label: &'static str, width: f32) -> View {
    let side = if is_wide(frame) { column().scroll().width(width).padding(14.0, 12.0) } else { row().scroll_sideways().padding(8.0, 8.0) };
    side.rigid().gap(2.0).background(Tint::Background).role(Role::Navigation).label(label)
}

fn picture(section: Section) -> &'static str {
    match section {
        Section::Appearance => icons::APPEARANCE,
        Section::Folders => icons::FOLDER,
        Section::Speed => icons::LIMIT,
        Section::Network => icons::NETWORK,
        Section::Queue => icons::QUEUE,
        Section::Association => icons::LINK,
    }
}

pub fn view(app: &App, frame: &Frame, shown: &SettingsDialog) -> View {
    let problems = shown.form.problems();
    let sections = Section::ALL.map(|section| {
        let chosen = section == shown.section;
        let title = is_wide(frame).then(|| text(section.title()).grow());
        let faulty = problems.iter().any(|problem| problem.section == section).then(|| labelled_icon(icons::WARNING, 16.0, "Hibás mező").tint(Tint::Error));
        let item = nav_item(chosen, std::iter::once(icon(picture(section), 18.0)).chain(title).chain(faulty)).height(40.0).label(section.title()).selected(chosen);
        item.on_click(move |app, context| {
            context.scroll_to_start("settings");
            app.settings_dialog().into_iter().for_each(|dialog| dialog.section = section);
        })
    });
    let tool = |picture: &'static str, label: &'static str, open: fn(&mut App)| {
        let title = is_wide(frame).then(|| text(label).grow());
        let item = nav_item(false, std::iter::once(icon(picture, 18.0)).chain(title)).height(40.0).label(label).cursor(Cursor::Hand);
        item.disabled(shown.submission.busy).on_click(move |app, _| app.leave_settings_for(open))
    };
    let tools = [
        tool(icons::IMPORT, "Importálás", |app| app.ask(Request::Import)),
        tool(icons::EXPORT, "Összes exportálása", |app| app.ask(Request::Export(None))),
        tool(icons::WIZARD, "Beállítási varázsló", |app| {
            if let Some(settings) = app.settings.clone() {
                app.open_wizard(&settings);
            }
        }),
    ];
    let update = (shown.section == Section::Appearance).then(|| update_row(app)).flatten();
    let fields = column().grow().scroll().id("settings").padding(22.0, 28.0).gap(20.0).child(section_fields(app, &shown.form, shown.section)).children(update);
    let error = if shown.tried && !problems.is_empty() { Some("Javítsd a jelölt mezőt, utána menthetsz.") } else { shown.submission.error.as_deref() };
    let buttons =
        [text_button(Look::Plain, "Elvetés").on_click(close), text_button(Look::Primary, "Mentés").disabled(shown.submission.busy).on_click(|app, _| app.submit_settings())];
    let content = [
        dialog_header("Beállítások", close),
        side_layout(frame, side(frame, "Szakaszok", 236.0).children(sections).children(is_wide(frame).then(spacer)).children(tools), fields).line_top(),
        dialog_footer(error, None, buttons),
    ];
    dialog(Shape { label: "Beállítások", width: 900.0, height: Some(640.0) }, "settings", Some(close), content)
}
