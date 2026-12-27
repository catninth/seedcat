use logic::format::integer;
use logic::settings_fields::Section;
use logic::summary_rows::summary_rows;
use model::Settings;
use ui::{Align, Context, Frame, Justify, Palette, TextAlign, Tint, column, grid, icon, paragraph, row, text};

use crate::app::{App, Submission};
use crate::components::controls::{Look, icon_button, nav_item, text_button, tiny};
use crate::components::dialog::{Shape, dialog, dialog_body, dialog_footer, title};
use crate::components::{View, icons};
use crate::features::import_panel::{self, Buttons, ImportPanel, ImportStep};
use crate::features::settings_dialog::{is_wide, side, side_layout};
use crate::features::settings_fields::{SettingsForm, section_fields};

const IMPORT: usize = Section::ALL.len();
const SUMMARY: usize = IMPORT + 1;

pub struct SetupWizard {
    pub form: SettingsForm,
    initial: Settings,
    index: usize,
    furthest: usize,
    imported: Option<u64>,
    pub import: ImportPanel,
    submission: Submission,
}

impl SetupWizard {
    pub fn new(settings: Settings) -> Self {
        Self {
            index: 0,
            furthest: if settings.setup_completed { SUMMARY } else { 0 },
            form: SettingsForm::new(settings.clone()),
            initial: settings,
            imported: None,
            import: ImportPanel::default(),
            submission: Submission::default(),
        }
    }

    fn show(&mut self, index: usize) {
        self.index = index;
        self.furthest = self.furthest.max(index);
    }

    fn is_blocked(&self) -> bool {
        Section::ALL.get(self.index).is_some_and(|section| self.form.problems().iter().any(|problem| problem.section == *section))
    }

    fn skip(&mut self) {
        if let Some(section) = Section::ALL.get(self.index) {
            section.restore(&mut self.form.settings, &self.initial);
            self.form.drafts.discard_section(*section);
        }
        self.show(self.index + 1);
    }
}

fn step_title(index: usize) -> &'static str {
    Section::ALL.get(index).map_or(if index == IMPORT { "Importálás" } else { "Összegzés" }, |section| section.title())
}

fn lead(index: usize) -> &'static str {
    match Section::ALL.get(index) {
        Some(Section::Appearance) => "Később bármit átállíthatsz.",
        Some(Section::Folders) => "Hová kerüljenek a letöltött fájlok?",
        Some(Section::Speed) => "Mennyit használhat a SeedCat az internetedből?",
        Some(Section::Network) => "Az alapértékek a legtöbb helyen jól működnek.",
        Some(Section::Queue) => "Mennyi fusson egyszerre, és meddig ossza meg, amit letöltöttél?",
        Some(Section::Association) => "Mit nyisson meg a Windows a SeedCattel?",
        None if index == IMPORT => "Volt már másik torrentprogramod? Hozd át a listádat.",
        None => "Nézd át, és ha minden jó, mehet.",
    }
}

impl App {
    pub fn advance_after_import(&mut self, imported: u64, complete: bool, with_settings: bool) {
        let Some(wizard) = &mut self.wizard else { return };
        if let Some(settings) = self.settings.as_ref().filter(|_| with_settings) {
            wizard.form.settings = settings.clone();
        }
        wizard.imported = Some(imported);
        if complete {
            wizard.show(SUMMARY);
        }
    }

    fn finish_setup(&mut self) {
        let Some(wizard) = self.wizard.as_ref().filter(|wizard| wizard.form.problems().is_empty()) else { return };
        let settings = Settings { setup_completed: true, ..wizard.form.settings.clone() };
        self.submit(|app| app.wizard.as_mut().map(|wizard| &mut wizard.submission), move |program| program.save_settings(settings), |app, _, ()| app.close_wizard());
    }
}

fn close(app: &mut App, _: &mut Context) {
    app.close_wizard();
}

fn go(index: usize) -> impl Fn(&mut App, &mut Context) + 'static {
    move |app, context| {
        context.scroll_to_start("setup");
        app.wizard.iter_mut().for_each(|wizard| wizard.show(index));
    }
}

pub fn view(app: &App, frame: &Frame, wizard: &SetupWizard) -> View {
    let closes = wizard.initial.setup_completed.then_some(close as fn(&mut App, &mut Context));
    let blocked = wizard.is_blocked();
    let steps = (0..=SUMMARY).map(|position| {
        let current = position == wizard.index;
        let number = if position < wizard.index { icon(icons::CHECK, 14.0) } else { text((position + 1).to_string()) };
        let (edge, fill, ink) = if current { (Tint::Accent, Tint::Accent, Tint::OnAccent) } else { (Tint::Edge, Tint::Background, Tint::Ink) };
        let badge = row().centered().width(24.0).height(24.0).radius(12.0).border(1.5, edge).background(fill).tint(ink).size(12.5).weight(700).child(number);
        let words = is_wide(frame).then(|| text(step_title(position)).grow().when(position > wizard.furthest, |text| text.muted()));
        let item = nav_item(current, std::iter::once(badge).chain(words)).height(42.0).label(step_title(position)).selected(current);
        let reachable = position <= wizard.furthest && (!blocked || current);
        let item = item.on_click(go(position));
        if reachable { item } else { without_click(item) }
    });
    let name = if wizard.initial.setup_completed { "Beállítási varázsló" } else { "Üdv a SeedCatben!" };
    let name = is_wide(frame).then(|| paragraph(name).size(19.0).strong().line_height(1.15).display().padding(0.0, 10.0).edges(10.0, 0.0, 10.0, 16.0));
    let side = side(frame, "Lépések", 248.0).when(is_wide(frame), |side| side.padding(22.0, 14.0).line_right().corners([16.0, 0.0, 0.0, 16.0])).children(name).children(steps);

    let words = column().grow().gap(5.0).child(title(step_title(wizard.index)).size(25.0).focusable().skipped_by_tab().autofocus()).child(paragraph(lead(wizard.index)).size(15.0).muted());
    let header = row().rigid().align(Align::Start).gap(12.0).edges(30.0, 24.0, 16.0, 16.0).child(words);
    let header = header.children(closes.map(|close| icon_button(icons::CLOSE, 18.0, "Bezárás").on_click(close)));
    let [body, footer] = if wizard.index == IMPORT { import_step(frame, wizard) } else { settings_step(app, wizard, blocked) };
    let main = column().grow().child(header).child(body.edges(30.0, 6.0, 30.0, 22.0)).child(footer.padding(14.0, 30.0));
    dialog(Shape { label: "Beállítási varázsló", width: 960.0, height: Some(690.0) }, wizard.index, closes, [side_layout(frame, side, main)])
}

fn without_click(mut item: View) -> View {
    item.handlers = None;
    item.behaviour.focusable = false;
    item.behaviour.cursor = None;
    item.paint.hover = None;
    item
}

fn back(index: usize) -> Option<View> {
    (index > 0).then(|| text_button(Look::Ghost, "Vissza").on_click(go(index.saturating_sub(1))))
}

fn skip() -> View {
    text_button(Look::Plain, "Kihagyás").on_click(|app, context| {
        context.scroll_to_start("setup");
        app.wizard.iter_mut().for_each(SetupWizard::skip);
    })
}

fn import_step(frame: &Frame, wizard: &SetupWizard) -> [View; 2] {
    let next = || text_button(Look::Primary, "Tovább").on_click(go(SUMMARY));
    let others = if wizard.import.step() == ImportStep::Result { next() } else { skip() };
    import_panel::view(frame, &wizard.import, Buttons { at_start: back(IMPORT), others: vec![others] })
}

fn settings_step(app: &App, wizard: &SetupWizard, blocked: bool) -> [View; 2] {
    let (content, buttons) = match Section::ALL.get(wizard.index) {
        Some(section) => {
            let next = text_button(Look::Primary, "Tovább").disabled(blocked).on_click(go(wizard.index + 1));
            (section_fields(app, &wizard.form, *section), vec![skip(), next])
        }
        None => {
            let finish = text_button(Look::Primary, if wizard.initial.setup_completed { "Mentés" } else { "Kezdjük!" });
            let disabled = wizard.submission.busy || !wizard.form.problems().is_empty();
            (summary(wizard), vec![finish.disabled(disabled).on_click(|app, _| app.finish_setup())])
        }
    };
    [dialog_body().id("setup").child(content), dialog_footer(wizard.submission.error.as_deref(), back(wizard.index), buttons)]
}

fn summary(wizard: &SetupWizard) -> View {
    let group = |index: usize, rows: Vec<(String, String)>| {
        let edit = tiny(text_button(Look::Ghost, "Módosítás")).label(format!("{} módosítása", step_title(index))).on_click(go(index));
        let head = row().gap(8.0).edges(0.0, 0.0, 0.0, 4.0).line_bottom().child(text(step_title(index)).size(15.0).weight(700).grow()).child(edit);
        let lines = rows.into_iter().map(|(term, value)| {
            let value = paragraph(value).weight(600).text_align(TextAlign::End).grow();
            row().align(Align::Start).justify(Justify::Between).gap(14.0).padding(3.0, 0.0).child(text(term).muted().rigid()).child(value)
        });
        column().child(head).child(column().edges(0.0, 6.0, 0.0, 0.0).children(lines))
    };
    let settings = &wizard.form.settings;
    let sections = Section::ALL.iter().enumerate().map(|(index, section)| {
        let palette = (*section == Section::Appearance).then(|| ("Színtéma".to_owned(), Palette::find(&settings.palette).name().to_owned()));
        group(index, summary_rows(settings, *section).into_iter().chain(palette).collect())
    });
    let imported = wizard.imported.map_or_else(|| "Kihagyva".to_owned(), integer);
    grid(250.0).gap(32.0).line_gap(20.0).children(sections).child(group(IMPORT, vec![("Áthozott torrentek".to_owned(), imported)]))
}
