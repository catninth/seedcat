use std::path::{Path, PathBuf};

use model::{Encryption, Settings, SpeedSchedule, Theme};

pub const WEEKDAYS: [&str; 7] = ["H", "K", "Sze", "Cs", "P", "Szo", "V"];
pub const WEEKDAY_NAMES: [&str; 7] = ["Hétfő", "Kedd", "Szerda", "Csütörtök", "Péntek", "Szombat", "Vasárnap"];
pub const ENCRYPTIONS: [(Encryption, &str); 3] = [(Encryption::Preferred, "Előnyben részesítve"), (Encryption::Required, "Kötelező"), (Encryption::Disabled, "Kikapcsolva")];
pub const THEMES: [(Theme, &str); 3] = [(Theme::System, "Rendszer"), (Theme::Light, "Világos"), (Theme::Dark, "Sötét")];

const FIRST_DYNAMIC_PORT: u16 = 49_152;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Appearance,
    Folders,
    Speed,
    Network,
    Queue,
    Association,
}

impl Section {
    pub const ALL: [Self; 6] = [Self::Appearance, Self::Folders, Self::Speed, Self::Network, Self::Queue, Self::Association];

    pub fn title(self) -> &'static str {
        match self {
            Self::Appearance => "Megjelenés és indulás",
            Self::Folders => "Mappák",
            Self::Speed => "Sebesség és időzítés",
            Self::Network => "Hálózat",
            Self::Queue => "Sor és seedcél",
            Self::Association => "Társítás",
        }
    }

    pub fn restore(self, settings: &mut Settings, from: &Settings) {
        let from = from.clone();
        match self {
            Self::Appearance => {
                settings.theme = from.theme;
                settings.palette = from.palette;
                settings.start_with_windows = from.start_with_windows;
                settings.close_to_tray = from.close_to_tray;
            }
            Self::Folders => {
                settings.download_path = from.download_path;
                settings.incomplete_path = from.incomplete_path;
            }
            Self::Speed => {
                settings.download_limit = from.download_limit;
                settings.upload_limit = from.upload_limit;
                settings.schedule = from.schedule;
            }
            Self::Network => {
                settings.listen_port = from.listen_port;
                settings.port_mapping = from.port_mapping;
                settings.encryption = from.encryption;
                settings.dht = from.dht;
                settings.peer_exchange = from.peer_exchange;
                settings.local_discovery = from.local_discovery;
            }
            Self::Queue => {
                settings.active_downloads = from.active_downloads;
                settings.active_seeds = from.active_seeds;
                settings.seed_ratio_goal = from.seed_ratio_goal;
                settings.seed_minutes_goal = from.seed_minutes_goal;
            }
            Self::Association => {
                settings.associate_torrent_files = from.associate_torrent_files;
                settings.associate_magnet_links = from.associate_magnet_links;
            }
        }
    }
}

pub fn default_schedule() -> SpeedSchedule {
    SpeedSchedule { from_minute: 8 * 60, to_minute: 16 * 60, iso_weekdays: vec![1, 2, 3, 4, 5], download_limit: Some(2048 * 1024), upload_limit: Some(512 * 1024) }
}

pub fn label_of<T: PartialEq>(options: &[(T, &'static str)], value: T) -> &'static str {
    options.iter().find(|(option, _)| *option == value).map_or("", |(_, label)| label)
}

pub fn clock_text(minute: u16) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

pub fn clock_minute(text: &str) -> Option<u16> {
    let (hour, minute) = text.trim().split_once(':')?;
    let part = |text: &str, limit: u16| {
        let digits = matches!(text.len(), 1..=2) && text.bytes().all(|byte| byte.is_ascii_digit());
        text.parse::<u16>().ok().filter(|value| digits && *value < limit)
    };
    Some(part(hour, 24)? * 60 + part(minute, 60).filter(|_| minute.len() == 2)?)
}

pub fn toggle_weekday(schedule: &mut SpeedSchedule, day: u8) {
    let days = &mut schedule.iso_weekdays;
    match days.iter().position(|value| *value == day) {
        Some(_) if days.len() == 1 => {}
        Some(position) => drop(days.remove(position)),
        None => {
            days.push(day);
            days.sort_unstable();
        }
    }
}

pub fn suggested_incomplete_path(download_path: &Path) -> PathBuf {
    PathBuf::from(format!("{}\\Félkész", download_path.to_string_lossy().trim_end_matches(['\\', '/'])))
}

pub fn random_port(seed: u64) -> u16 {
    FIRST_DYNAMIC_PORT + (seed % u64::from(u16::MAX - FIRST_DYNAMIC_PORT + 1)) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_of_day_is_read_and_written_the_same_way() {
        assert_eq!(clock_minute("08:05"), Some(485));
        assert_eq!(clock_minute("8:05"), Some(485));
        assert_eq!(clock_text(485), "08:05");
        for text in ["", "24:00", "8:60", "8:5", "8", "+8:05"] {
            assert_eq!(clock_minute(text), None, "{text}");
        }
    }

    #[test]
    fn a_schedule_keeps_at_least_one_day_in_order() {
        let mut schedule = SpeedSchedule { iso_weekdays: vec![5], ..default_schedule() };
        toggle_weekday(&mut schedule, 5);
        assert_eq!(schedule.iso_weekdays, [5]);
        toggle_weekday(&mut schedule, 2);
        assert_eq!(schedule.iso_weekdays, [2, 5]);
    }

    #[test]
    fn a_random_port_stays_in_the_dynamic_range() {
        assert_eq!(random_port(0), 49_152);
        assert_eq!(random_port(16_383), 65_535);
        assert_eq!(random_port(16_384), 49_152);
    }

    #[test]
    fn the_folder_for_unfinished_files_is_inside_the_downloads() {
        assert_eq!(suggested_incomplete_path(Path::new("D:\\")), Path::new("D:\\Félkész"));
    }
}
