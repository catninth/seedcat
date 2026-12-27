use model::{Settings, SpeedSchedule};

const MONDAY: u8 = 1;
const SUNDAY: u8 = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalMinute {
    pub iso_weekday: u8,
    pub minute: u16,
}

impl LocalMinute {
    pub fn now() -> Option<Self> {
        let now = time::OffsetDateTime::now_local().ok()?;
        Some(Self { iso_weekday: now.weekday().number_from_monday(), minute: u16::from(now.hour()) * 60 + u16::from(now.minute()) })
    }
}

pub fn speed_limits(settings: &Settings, now: Option<LocalMinute>) -> (Option<u64>, Option<u64>) {
    match (&settings.schedule, now) {
        (Some(schedule), Some(now)) if is_active(schedule, now) => (schedule.download_limit, schedule.upload_limit),
        _ => (settings.download_limit, settings.upload_limit),
    }
}

fn is_active(schedule: &SpeedSchedule, now: LocalMinute) -> bool {
    let today = schedule.iso_weekdays.contains(&now.iso_weekday);
    let previous_day = if now.iso_weekday == MONDAY { SUNDAY } else { now.iso_weekday - 1 };
    let yesterday = schedule.iso_weekdays.contains(&previous_day);
    if schedule.from_minute < schedule.to_minute {
        today && (schedule.from_minute..schedule.to_minute).contains(&now.minute)
    } else {
        (today && now.minute >= schedule.from_minute) || (yesterday && now.minute < schedule.to_minute)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schedule(from_minute: u16, to_minute: u16, weekdays: &[u8]) -> SpeedSchedule {
        SpeedSchedule { from_minute, to_minute, iso_weekdays: weekdays.to_vec(), download_limit: Some(1), upload_limit: None }
    }

    fn at(iso_weekday: u8, minute: u16) -> LocalMinute {
        LocalMinute { iso_weekday, minute }
    }

    #[test]
    fn daytime_window_ends_before_its_last_minute() {
        let schedule = schedule(480, 960, &[1]);
        assert!(!is_active(&schedule, at(1, 479)));
        assert!(is_active(&schedule, at(1, 480)));
        assert!(!is_active(&schedule, at(1, 960)));
        assert!(!is_active(&schedule, at(2, 600)));
    }

    #[test]
    fn overnight_window_belongs_to_the_day_it_starts_on() {
        let schedule = schedule(1320, 360, &[7]);
        assert!(is_active(&schedule, at(7, 1400)));
        assert!(is_active(&schedule, at(1, 100)));
        assert!(!is_active(&schedule, at(7, 100)));
        assert!(!is_active(&schedule, at(1, 1400)));
    }
}
