use logic::format::bytes;
use logic::number_drafts::{NumberDrafts, NumberField, Place, Problem};
use logic::settings_fields::{ENCRYPTIONS, Section, THEMES, WEEKDAY_NAMES, WEEKDAYS, clock_minute, clock_text, default_schedule, random_port, suggested_incomplete_path, toggle_weekday};
use model::{Settings, SpeedSchedule};
use ui::{Align, Context, Justify, Palette, Role, Tint, column, grid, paragraph, row, text};

use crate::app::{App, Dialog, now};
use crate::components::View;
use crate::components::cats::cat_head;
use crate::components::controls::{Look, Segment, choice, entry, labelled, path_field, segmented, switch_row, text_button, text_field};
use crate::pickers::PathKind;

const DEFAULT_RATIO_GOAL: f64 = 2.0;
const DEFAULT_MINUTES_GOAL: u64 = 48 * 60;
const NO_LIMIT: &str = "nincs korlát";

pub struct SettingsForm {
    pub settings: Settings,
    pub drafts: NumberDrafts,
    clocks: [Option<String>; 2],
}

impl SettingsForm {
    pub fn new(settings: Settings) -> Self {
        Self { settings, drafts: NumberDrafts::default(), clocks: [None, None] }
    }

    pub fn problems(&self) -> Vec<Problem> {
        self.drafts.problems(&self.settings)
    }
}

impl App {
    fn settings_form(&mut self) -> Option<&mut SettingsForm> {
        match (&mut self.wizard, &mut self.dialog) {
            (Some(wizard), _) => Some(&mut wizard.form),
            (None, Some(Dialog::Settings(dialog))) => Some(&mut dialog.form),
            _ => None,
        }
    }
}

fn change(change: impl Fn(&mut SettingsForm) + 'static) -> impl Fn(&mut App, &mut Context) + 'static {
    move |app, _| app.settings_form().into_iter().for_each(&change)
}

fn switch(label: &'static str, hint: &'static str, checked: bool, set: impl Fn(&mut SettingsForm, bool) + 'static) -> View {
    switch_row(label, hint, checked, move |app, _, value| app.settings_form().into_iter().for_each(|form| set(form, value)))
}

fn number(form: &SettingsForm, field: NumberField, label: &'static str, placeholder: &'static str) -> View {
    let problem = form.problems().into_iter().find(|problem| problem.place == Place::Number(field));
    let input = entry(label, form.drafts.text(&form.settings, field), move |app, _, text| {
        if let Some(form) = app.settings_form() {
            form.drafts.write(&mut form.settings, field, text);
        }
    });
    text_field(input.placeholder(placeholder), label, problem.as_ref().map(|problem| problem.message.as_str()), None)
}

fn group() -> View {
    column().rigid().gap(20.0)
}

fn pair() -> View {
    grid(200.0).gap(16.0).line_gap(14.0)
}

pub fn section_fields(app: &App, form: &SettingsForm, section: Section) -> View {
    match section {
        Section::Appearance => appearance(&form.settings),
        Section::Folders => folders(app, form),
        Section::Speed => speed(form),
        Section::Network => network(form),
        Section::Queue => queue(form),
        Section::Association => association(&form.settings),
    }
    .key(section as u8)
}

fn appearance(settings: &Settings) -> View {
    let themes = THEMES.map(|(theme, label)| Segment::new(label, settings.theme == theme, change(move |form| form.settings.theme = theme)));
    let current = Palette::find(&settings.palette);
    let palettes = Palette::ALL.map(|palette| {
        let swatch = row().gap(10.0).height(46.0).edges(10.0, 0.0, 16.0, 0.0).radius(12.0).weight(600).child(cat_head(28.0, Tint::Swatch(palette), true)).child(text(palette.name()));
        choice(palette == current, swatch).on_click(change(move |form| form.settings.palette = palette.id().to_owned()))
    });
    group()
        .child(labelled("Téma", segmented("Téma", false, themes)))
        .child(labelled("Színtéma", row().wrap().gap(8.0).line_gap(8.0).role(Role::Group).label("Színtéma").children(palettes)))
        .child(switch("Indulás a Windowszal", "Ablak nélkül, a tálcán indul.", settings.start_with_windows, |form, value| form.settings.start_with_windows = value))
        .child(switch("Bezáráskor a tálcán marad", "A letöltések az ablak bezárása után is folytatódnak.", settings.close_to_tray, |form, value| form.settings.close_to_tray = value))
}

fn folders(app: &App, form: &SettingsForm) -> View {
    let settings = &form.settings;
    let problem = |place: Place| form.problems().into_iter().find(|problem| problem.place == place).map(|problem| problem.message);
    let set_download = |app: &mut App, _: &mut Context, path: String| {
        app.watch_free_space(&path);
        if let Some(form) = app.settings_form() {
            form.settings.download_path = path.into();
        }
    };
    let set_incomplete = |app: &mut App, _: &mut Context, path: String| {
        if let Some(form) = app.settings_form() {
            form.settings.incomplete_path = Some(path.into());
        }
    };
    let shown = settings.download_path.to_string_lossy().into_owned();
    let free = app.free_bytes(&shown).map(|free| paragraph(format!("{} szabad hely", bytes(free))).muted());
    let label = "Letöltések mappája";
    let download = path_field(PathKind::Folder, entry(label, shown, set_download), label, problem(Place::DownloadPath).as_deref(), set_download);
    let separate = switch("Külön mappa a félkész letöltéseknek", "A kész torrentek innen kerülnek a letöltések közé.", settings.incomplete_path.is_some(), |form, separate| {
        form.settings.incomplete_path = separate.then(|| suggested_incomplete_path(&form.settings.download_path));
    });
    let incomplete = settings.incomplete_path.as_ref().map(|path| {
        let label = "Félkész letöltések mappája";
        path_field(PathKind::Folder, entry(label, path.to_string_lossy(), set_incomplete), label, problem(Place::IncompletePath).as_deref(), set_incomplete)
    });
    group().child(column().gap(4.0).child(download).children(free)).child(separate).children(incomplete)
}

fn speed(form: &SettingsForm) -> View {
    let limits = pair()
        .child(number(form, NumberField::DownloadLimit, "Letöltési korlát, KB/s", NO_LIMIT))
        .child(number(form, NumberField::UploadLimit, "Feltöltési korlát, KB/s", NO_LIMIT));
    let scheduled = switch("Más korlát megadott időben", "Például munkaidőben kevesebbet használ.", form.settings.schedule.is_some(), |form, scheduled| {
        form.drafts.discard(&[NumberField::ScheduledDownloadLimit, NumberField::ScheduledUploadLimit]);
        form.clocks = [None, None];
        form.settings.schedule = scheduled.then(default_schedule);
    });
    group().child(limits).child(scheduled).children(form.settings.schedule.as_ref().map(|schedule| schedule_fields(form, schedule)))
}

fn schedule_fields(form: &SettingsForm, schedule: &SpeedSchedule) -> View {
    let clock = |index: usize, label: &'static str, minute: u16| {
        let shown = form.clocks[index].clone().unwrap_or_else(|| clock_text(minute));
        let invalid = clock_minute(&shown).is_none();
        let field = entry(label, shown, move |app, _, text| {
            let Some(form) = app.settings_form() else { return };
            if let (Some(minute), Some(schedule)) = (clock_minute(&text), &mut form.settings.schedule) {
                *(if index == 0 { &mut schedule.from_minute } else { &mut schedule.to_minute }) = minute;
            }
            form.clocks[index] = Some(text);
        });
        let field = field.width(116.0).tabular().invalid(invalid).when(invalid, |field| field.border(2.0, Tint::Error).padding(0.0, 11.0));
        row().gap(8.0).child(text(label).weight(700)).child(field.on_blur(change(move |form| form.clocks[index] = None)))
    };
    let days = (1..).zip(WEEKDAYS.into_iter().zip(WEEKDAY_NAMES)).map(|(day, (short, name))| {
        let cell = row().justify(Justify::Center).min_width(46.0).height(36.0).padding(0.0, 8.0).radius(9.0).weight(600).child(text(short));
        choice(schedule.iso_weekdays.contains(&day), cell).label(name).on_click(change(move |form| form.settings.schedule.iter_mut().for_each(|schedule| toggle_weekday(schedule, day))))
    });
    let limits = pair()
        .child(number(form, NumberField::ScheduledDownloadLimit, "Letöltés ekkor, KB/s", NO_LIMIT))
        .child(number(form, NumberField::ScheduledUploadLimit, "Feltöltés ekkor, KB/s", NO_LIMIT));
    column()
        .gap(14.0)
        .padding(16.0, 16.0)
        .radius(12.0)
        .background(Tint::Background)
        .child(row().wrap().gap(16.0).line_gap(8.0).child(clock(0, "Mettől", schedule.from_minute)).child(clock(1, "Meddig", schedule.to_minute)))
        .child(row().wrap().gap(6.0).line_gap(6.0).role(Role::Group).label("Napok").children(days))
        .child(limits)
}

fn network(form: &SettingsForm) -> View {
    let settings = &form.settings;
    let random = text_button(Look::Plain, "Véletlen port").height(38.0).on_click(change(|form| {
        form.drafts.discard(&[NumberField::ListenPort]);
        form.settings.listen_port = random_port(now().unsigned_abs().wrapping_mul(2_654_435_761) >> 8);
    }));
    let port = row().align(Align::End).gap(8.0).child(number(form, NumberField::ListenPort, "Port", "").width(240.0)).child(random);
    let encryptions = ENCRYPTIONS.map(|(encryption, label)| Segment::new(label, settings.encryption == encryption, change(move |form| form.settings.encryption = encryption)));
    let sources = column()
        .gap(14.0)
        .edges(0.0, 16.0, 0.0, 0.0)
        .line_top()
        .child(column().child(paragraph("Források keresése nyilvános torrentekhez").weight(700)).child(paragraph("Privát torrenteknél ezek mindig kikapcsolva maradnak.").muted()))
        .child(switch("DHT", "Központi tracker nélkül is talál felhasználókat.", settings.dht, |form, value| form.settings.dht = value))
        .child(switch("PEX", "A kapcsolódó felhasználók ajánlanak továbbiakat.", settings.peer_exchange, |form, value| form.settings.peer_exchange = value))
        .child(switch("LSD", "A helyi hálózaton is keres.", settings.local_discovery, |form, value| form.settings.local_discovery = value));
    group()
        .child(port)
        .child(switch("Port megnyitása a routeren", "Több felhasználó tud hozzád kapcsolódni.", settings.port_mapping, |form, value| form.settings.port_mapping = value))
        .child(labelled("Titkosítás", segmented("Titkosítás", false, encryptions)))
        .child(sources)
}

fn queue(form: &SettingsForm) -> View {
    let settings = &form.settings;
    let active = pair()
        .child(number(form, NumberField::ActiveDownloads, "Egyszerre futó letöltések", NO_LIMIT))
        .child(number(form, NumberField::ActiveSeeds, "Egyszerre futó seedek", NO_LIMIT));
    let goal = |field, label| row().child(number(form, field, label, "").width(240.0));
    let hint = "A 2-es arány azt jelenti, hogy kétszer annyit adtál, mint kaptál.";
    group()
        .child(active)
        .child(switch("Seedelés leállítása aránynál", hint, settings.seed_ratio_goal.is_some(), |form, stop| {
            form.drafts.discard(&[NumberField::SeedRatioGoal]);
            form.settings.seed_ratio_goal = stop.then_some(DEFAULT_RATIO_GOAL);
        }))
        .children(settings.seed_ratio_goal.map(|_| goal(NumberField::SeedRatioGoal, "Arány")))
        .child(switch("Seedelés leállítása idő után", "", settings.seed_minutes_goal.is_some(), |form, stop| {
            form.drafts.discard(&[NumberField::SeedMinutesGoal]);
            form.settings.seed_minutes_goal = stop.then_some(DEFAULT_MINUTES_GOAL);
        }))
        .children(settings.seed_minutes_goal.map(|_| goal(NumberField::SeedMinutesGoal, "Óra")))
}

fn association(settings: &Settings) -> View {
    group()
        .child(switch(".torrent fájlok megnyitása SeedCattel", "", settings.associate_torrent_files, |form, value| form.settings.associate_torrent_files = value))
        .child(switch("Magnet linkek megnyitása SeedCattel", "", settings.associate_magnet_links, |form, value| form.settings.associate_magnet_links = value))
}
