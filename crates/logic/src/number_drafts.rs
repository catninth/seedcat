use std::collections::BTreeMap;

use model::Settings;

use crate::number_input::{ACTIVE_LIMIT, NumberRules, PORT, RATE, SEED_HOURS, SEED_RATIO, number_text, parse_number};
use crate::settings_fields::Section;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NumberField {
    DownloadLimit,
    UploadLimit,
    ScheduledDownloadLimit,
    ScheduledUploadLimit,
    ListenPort,
    ActiveDownloads,
    ActiveSeeds,
    SeedRatioGoal,
    SeedMinutesGoal,
}

use NumberField as Field;

impl NumberField {
    const ALL: [Self; 9] = [
        Self::DownloadLimit,
        Self::UploadLimit,
        Self::ScheduledDownloadLimit,
        Self::ScheduledUploadLimit,
        Self::ListenPort,
        Self::ActiveDownloads,
        Self::ActiveSeeds,
        Self::SeedRatioGoal,
        Self::SeedMinutesGoal,
    ];

    fn rules(self) -> &'static NumberRules {
        match self {
            Self::DownloadLimit | Self::UploadLimit | Self::ScheduledDownloadLimit | Self::ScheduledUploadLimit => &RATE,
            Self::ListenPort => &PORT,
            Self::ActiveDownloads | Self::ActiveSeeds => &ACTIVE_LIMIT,
            Self::SeedRatioGoal => &SEED_RATIO,
            Self::SeedMinutesGoal => &SEED_HOURS,
        }
    }

    fn section(self) -> Section {
        match self {
            Self::DownloadLimit | Self::UploadLimit | Self::ScheduledDownloadLimit | Self::ScheduledUploadLimit => Section::Speed,
            Self::ListenPort => Section::Network,
            Self::ActiveDownloads | Self::ActiveSeeds | Self::SeedRatioGoal | Self::SeedMinutesGoal => Section::Queue,
        }
    }

    fn is_used(self, settings: &Settings) -> bool {
        match self {
            Self::ScheduledDownloadLimit | Self::ScheduledUploadLimit => settings.schedule.is_some(),
            Self::SeedRatioGoal => settings.seed_ratio_goal.is_some(),
            Self::SeedMinutesGoal => settings.seed_minutes_goal.is_some(),
            _ => true,
        }
    }

    fn read(self, settings: &Settings) -> Option<f64> {
        let schedule = settings.schedule.as_ref();
        match self {
            Self::DownloadLimit => settings.download_limit.map(|value| value as f64),
            Self::UploadLimit => settings.upload_limit.map(|value| value as f64),
            Self::ScheduledDownloadLimit => schedule.and_then(|schedule| schedule.download_limit).map(|value| value as f64),
            Self::ScheduledUploadLimit => schedule.and_then(|schedule| schedule.upload_limit).map(|value| value as f64),
            Self::ListenPort => Some(settings.listen_port.into()),
            Self::ActiveDownloads => settings.active_downloads.map(Into::into),
            Self::ActiveSeeds => settings.active_seeds.map(Into::into),
            Self::SeedRatioGoal => settings.seed_ratio_goal,
            Self::SeedMinutesGoal => settings.seed_minutes_goal.map(|value| value as f64),
        }
    }

    fn write(self, settings: &mut Settings, value: Option<f64>) {
        let bytes = value.map(|value| value as u64);
        let count = value.map(|value| value as u32);
        match self {
            Self::DownloadLimit => settings.download_limit = bytes,
            Self::UploadLimit => settings.upload_limit = bytes,
            Self::ScheduledDownloadLimit => settings.schedule.iter_mut().for_each(|schedule| schedule.download_limit = bytes),
            Self::ScheduledUploadLimit => settings.schedule.iter_mut().for_each(|schedule| schedule.upload_limit = bytes),
            Self::ListenPort => settings.listen_port = value.map_or(settings.listen_port, |value| value as u16),
            Self::ActiveDownloads => settings.active_downloads = count,
            Self::ActiveSeeds => settings.active_seeds = count,
            Self::SeedRatioGoal => settings.seed_ratio_goal = value,
            Self::SeedMinutesGoal => settings.seed_minutes_goal = bytes,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Number(NumberField),
    DownloadPath,
    IncompletePath,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub place: Place,
    pub section: Section,
    pub message: String,
}

#[derive(Clone, Debug, Default)]
pub struct NumberDrafts(BTreeMap<NumberField, String>);

impl NumberDrafts {
    pub fn text(&self, settings: &Settings, field: Field) -> String {
        let saved = field.read(settings);
        match self.0.get(&field) {
            Some(draft) if parse_number(draft, field.rules()).is_ok_and(|value| value != saved) => number_text(saved, field.rules()),
            Some(draft) => draft.clone(),
            None => number_text(saved, field.rules()),
        }
    }

    pub fn write(&mut self, settings: &mut Settings, field: Field, text: String) {
        if let Ok(value) = parse_number(&text, field.rules()) {
            field.write(settings, value);
        }
        self.0.insert(field, text);
    }

    pub fn discard(&mut self, fields: &[Field]) {
        self.0.retain(|field, _| !fields.contains(field));
    }

    pub fn discard_section(&mut self, section: Section) {
        self.0.retain(|field, _| field.section() != section);
    }

    pub fn problems(&self, settings: &Settings) -> Vec<Problem> {
        let blank = |path: &std::path::Path| path.to_string_lossy().trim().is_empty();
        let folder = if blank(&settings.download_path) {
            Some(Place::DownloadPath)
        } else {
            settings.incomplete_path.as_deref().filter(|path| blank(path)).map(|_| Place::IncompletePath)
        };
        let folder = folder.map(|place| Problem { place, section: Section::Folders, message: "Adj meg egy mappát.".to_owned() });
        let numbers = Field::ALL.into_iter().filter(|field| field.is_used(settings)).filter_map(|field| {
            let message = parse_number(&self.text(settings, field), field.rules()).err()?;
            Some(Problem { place: Place::Number(field), section: field.section(), message })
        });
        folder.into_iter().chain(numbers).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples::settings;

    fn drafts(field: Field, text: &str) -> NumberDrafts {
        NumberDrafts(BTreeMap::from([(field, text.to_owned())]))
    }

    fn sections(drafts: &NumberDrafts, settings: &Settings) -> Vec<(Place, Section)> {
        drafts.problems(settings).into_iter().map(|problem| (problem.place, problem.section)).collect()
    }

    #[test]
    fn typed_text_stays_as_written_while_it_means_the_saved_value() {
        let limited = |megabytes: u64| Settings { download_limit: Some(megabytes << 20), ..settings() };
        assert_eq!(drafts(Field::DownloadLimit, "1,0").text(&limited(1), Field::DownloadLimit), "1,0");
        assert_eq!(drafts(Field::DownloadLimit, "1,0").text(&limited(2), Field::DownloadLimit), "2");
    }

    #[test]
    fn an_invalid_draft_stays_visible_and_names_its_section() {
        let mut drafts = NumberDrafts::default();
        let mut settings = settings();
        drafts.write(&mut settings, Field::ListenPort, "70000".into());
        assert_eq!((drafts.text(&settings, Field::ListenPort).as_str(), settings.listen_port), ("70000", 50_000));
        assert_eq!(sections(&drafts, &settings), [(Place::Number(Field::ListenPort), Section::Network)]);
    }

    #[test]
    fn fields_of_a_switched_off_option_cannot_block_saving() {
        assert_eq!(sections(&drafts(Field::ScheduledUploadLimit, "-1"), &settings()), []);
        assert_eq!(sections(&drafts(Field::SeedRatioGoal, ""), &settings()), []);
        let stopping = Settings { seed_ratio_goal: Some(2.0), ..settings() };
        assert_eq!(sections(&drafts(Field::SeedRatioGoal, ""), &stopping), [(Place::Number(Field::SeedRatioGoal), Section::Queue)]);
    }

    #[test]
    fn an_empty_folder_is_reported_in_its_section() {
        let settings = Settings { incomplete_path: Some(" ".into()), ..settings() };
        assert_eq!(sections(&NumberDrafts::default(), &settings), [(Place::IncompletePath, Section::Folders)]);
    }
}
