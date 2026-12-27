use model::Settings;

use crate::format::{MISSING, rate};
use crate::settings_fields::{ENCRYPTIONS, Section, THEMES, WEEKDAYS, clock_text, label_of};

type Row = (String, String);

fn row(term: &str, value: impl Into<String>) -> Row {
    (term.to_owned(), value.into())
}

fn yes_no(value: bool) -> &'static str {
    if value { "Igen" } else { "Nem" }
}

fn limit(limit: Option<u64>) -> String {
    limit.map_or_else(|| "Nincs korlát".to_owned(), rate)
}

fn count(count: Option<u32>) -> String {
    count.map_or_else(|| "Nincs korlát".to_owned(), |count| count.to_string())
}

pub fn summary_rows(settings: &Settings, section: Section) -> Vec<Row> {
    match section {
        Section::Appearance => vec![
            row("Téma", label_of(&THEMES, settings.theme)),
            row("Indulás a Windowszal", yes_no(settings.start_with_windows)),
            row("Bezáráskor a tálcán marad", yes_no(settings.close_to_tray)),
        ],
        Section::Folders => vec![
            row("Letöltések", settings.download_path.to_string_lossy()),
            row("Félkész letöltések", settings.incomplete_path.as_ref().unwrap_or(&settings.download_path).to_string_lossy()),
        ],
        Section::Speed => {
            let schedule = settings.schedule.as_ref().map(|schedule| {
                let days: Vec<_> = schedule.iso_weekdays.iter().filter_map(|day| WEEKDAYS.get(usize::from(*day).wrapping_sub(1)).copied()).collect();
                let hours = format!("{}–{}, {}", clock_text(schedule.from_minute), clock_text(schedule.to_minute), days.join(" "));
                (hours, format!("le: {}, fel: {}", limit(schedule.download_limit), limit(schedule.upload_limit)))
            });
            [row("Letöltés", limit(settings.download_limit)), row("Feltöltés", limit(settings.upload_limit))].into_iter().chain(schedule).collect()
        }
        Section::Network => {
            let sources: Vec<_> = [(settings.dht, "DHT"), (settings.peer_exchange, "PEX"), (settings.local_discovery, "LSD")].into_iter().filter(|(used, _)| *used).map(|(_, name)| name).collect();
            vec![
                row("Port", settings.listen_port.to_string()),
                row("Port megnyitása a routeren", yes_no(settings.port_mapping)),
                row("Titkosítás", label_of(&ENCRYPTIONS, settings.encryption)),
                row("Peerek keresése", if sources.is_empty() { MISSING.to_owned() } else { sources.join(", ") }),
            ]
        }
        Section::Queue => vec![
            row("Egyszerre letöltés", count(settings.active_downloads)),
            row("Egyszerre seed", count(settings.active_seeds)),
            row("Leállás aránynál", settings.seed_ratio_goal.map_or_else(|| "Nem áll le".to_owned(), |ratio| ratio.to_string().replace('.', ","))),
            row("Leállás idő után", settings.seed_minutes_goal.map_or_else(|| "Nem áll le".to_owned(), |minutes| format!("{} óra", (minutes + 30) / 60))),
        ],
        Section::Association => vec![row(".torrent fájlok", yes_no(settings.associate_torrent_files)), row("Magnet linkek", yes_no(settings.associate_magnet_links))],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples;
    use crate::settings_fields::default_schedule;

    #[test]
    fn the_schedule_is_summed_up_in_one_row() {
        let settings = Settings { schedule: Some(default_schedule()), ..samples::settings() };
        assert_eq!(summary_rows(&settings, Section::Speed)[2], row("08:00–16:00, H K Sze Cs P", "le: 2,00 MB/s, fel: 512 KB/s"));
        assert_eq!(summary_rows(&samples::settings(), Section::Speed).len(), 2);
    }
}
