use std::cmp::Ordering;

use time::{Date, Duration, OffsetDateTime, UtcOffset};
use windows::Win32::Globalization::{COMPARE_STRING_FLAGS, CompareStringEx, LINGUISTIC_IGNORECASE, NORM_LINGUISTIC_CASING, SORT_DIGITSASNUMBERS};
use windows::core::w;

pub const MISSING: &str = "–";

const UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
const MONTHS: [&str; 12] = ["jan.", "febr.", "márc.", "ápr.", "máj.", "jún.", "júl.", "aug.", "szept.", "okt.", "nov.", "dec."];

pub fn integer(value: u64) -> String {
    let digits = value.to_string();
    if digits.len() < 5 {
        return digits;
    }
    let mut text = String::with_capacity(digits.len() + digits.len() / 3 * 2);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push('\u{a0}');
        }
        text.push(digit);
    }
    text
}

pub fn count(value: usize) -> String {
    integer(value as u64)
}

fn decimal(value: f64, digits: usize) -> String {
    let scale = 10_f64.powi(digits as i32);
    format!("{:.digits$}", (value * scale).round() / scale).replace('.', ",")
}

pub fn bytes(bytes: u64) -> String {
    let mut unit = 0;
    let mut value = bytes as f64;
    while value >= 999.5 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    let digits = if unit == 0 || value >= 99.95 {
        0
    } else if value >= 9.995 {
        1
    } else {
        2
    };
    format!("{} {}", decimal(value, digits), UNITS[unit])
}

pub fn rate(bytes_per_second: u64) -> String {
    format!("{}/s", bytes(bytes_per_second))
}

pub fn percent(fraction: f64) -> String {
    let percent = (fraction.clamp(0.0, 1.0) * 1000.0).floor() / 10.0;
    format!("{}%", decimal(percent, usize::from(percent != 100.0)))
}

pub fn ratio(ratio: Option<f64>) -> String {
    ratio.map_or_else(|| MISSING.to_owned(), |ratio| decimal(ratio, 2))
}

pub fn duration(total: u64) -> String {
    let (days, hours, minutes, seconds) = (total / 86_400, total % 86_400 / 3600, total % 3600 / 60, total % 60);
    let pair = |large: String, small: u64, unit: &str| if small > 0 { format!("{large} {small} {unit}") } else { large };
    if days >= 100 {
        format!("{} nap", integer(days))
    } else if days > 0 {
        pair(format!("{days} nap"), hours, "ó")
    } else if hours > 0 {
        pair(format!("{hours} ó"), minutes, "p")
    } else if minutes > 0 {
        pair(format!("{minutes} p"), seconds, "mp")
    } else {
        format!("{seconds} mp")
    }
}

pub fn remaining(seconds: u64) -> String {
    let step = match seconds {
        ..60 => 1,
        60..600 => 10,
        600..3600 => 60,
        3600..36_000 => 300,
        _ => 3600,
    };
    duration(seconds.next_multiple_of(step))
}

fn local(epoch_seconds: i64) -> OffsetDateTime {
    let moment = OffsetDateTime::from_unix_timestamp(epoch_seconds).unwrap_or(OffsetDateTime::UNIX_EPOCH);
    moment.to_offset(UtcOffset::local_offset_at(moment).unwrap_or(UtcOffset::UTC))
}

pub fn date(epoch_seconds: i64) -> String {
    let moment = local(epoch_seconds);
    format!("{}. {:02}. {:02}. {:02}:{:02}", moment.year(), u8::from(moment.month()), moment.day(), moment.hour(), moment.minute())
}

pub fn short_date(epoch_seconds: i64) -> String {
    short_date_at(local(epoch_seconds), local(OffsetDateTime::now_utc().unix_timestamp()).date())
}

fn short_date_at(moment: OffsetDateTime, today: Date) -> String {
    let month = MONTHS[usize::from(u8::from(moment.month())) - 1];
    if moment.date() == today {
        format!("ma {:02}:{:02}", moment.hour(), moment.minute())
    } else if moment.date() + Duration::DAY == today {
        "tegnap".to_owned()
    } else if moment.year() == today.year() {
        format!("{month} {}.", moment.day())
    } else {
        format!("{}. {month}", moment.year())
    }
}

pub fn compare_text(left: &str, right: &str) -> Ordering {
    let wide = |text: &str| text.encode_utf16().collect::<Vec<_>>();
    let flags = COMPARE_STRING_FLAGS(NORM_LINGUISTIC_CASING.0 | LINGUISTIC_IGNORECASE.0 | SORT_DIGITSASNUMBERS.0);
    let result = unsafe { CompareStringEx(w!("hu-HU"), flags, &wide(left), &wide(right), None, None, None) };
    if result.0 == 0 { left.cmp(right) } else { result.0.cmp(&2) }
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    #[test]
    fn sizes_switch_unit_before_they_need_a_fourth_digit() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(999), "999 B");
        assert_eq!(bytes(1000), "0,98 KB");
        assert_eq!(bytes(1536 << 10), "1,50 MB");
        assert_eq!(bytes((15.25 * 1024_f64.powi(3)) as u64), "15,3 GB");
        assert_eq!(bytes(250 << 40), "250 TB");
    }

    #[test]
    fn rounding_never_adds_a_digit_to_a_size() {
        assert_eq!(bytes(10_236), "10,0 KB");
        assert_eq!(bytes(102_360), "100 KB");
        assert_eq!(bytes(1_023_693), "0,98 MB");
    }

    #[test]
    fn rates_carry_the_time_unit() {
        assert_eq!(rate(2048), "2,00 KB/s");
    }

    #[test]
    fn long_numbers_are_grouped() {
        assert_eq!(integer(9999), "9999");
        assert_eq!(integer(1_234_567), "1\u{a0}234\u{a0}567");
    }

    #[test]
    fn an_unfinished_torrent_never_shows_one_hundred_percent() {
        assert_eq!(percent(0.99999), "99,9%");
        assert_eq!(percent(1.0), "100%");
        assert_eq!(percent(0.0), "0,0%");
    }

    #[test]
    fn durations_keep_the_two_largest_units() {
        assert_eq!(duration(60), "1 p");
        assert_eq!(duration(86_400 + 3600), "1 nap 1 ó");
        assert_eq!(duration(3600 * 5), "5 ó");
    }

    #[test]
    fn a_longer_remaining_time_is_rounded_up_to_a_larger_step() {
        assert_eq!([0, 59, 61, 601, 3601, 36_001, 90_001].map(remaining), ["0 mp", "59 mp", "1 p 10 mp", "11 p", "1 ó 5 p", "11 ó", "1 nap 2 ó"]);
    }

    #[test]
    fn recent_dates_are_named_and_older_ones_keep_what_tells_them_apart() {
        let today = datetime!(2026-01-02 12:00 UTC).date();
        assert_eq!(short_date_at(datetime!(2026-01-02 09:00 UTC), today), "ma 09:00");
        assert_eq!(short_date_at(datetime!(2026-01-01 23:00 UTC), today), "tegnap");
        assert_eq!(short_date_at(datetime!(2025-12-24 09:00 UTC), today), "2025. dec.");
        assert_eq!(short_date_at(datetime!(2026-01-02 09:00 UTC), datetime!(2026-03-01 12:00 UTC).date()), "jan. 2.");
    }
}
