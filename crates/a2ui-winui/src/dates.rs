//! ISO 8601 strings in the data model ↔ WinRT `DateTime` / `TimeSpan` for the pickers.

use windows_time::{DateTime, TimeSpan};

pub type Date = (i64, u32, u32);
pub type Time = (u32, u32, u32);

const TICKS_PER_SECOND: i64 = 10_000_000;
const TICKS_PER_DAY: i64 = 86_400 * TICKS_PER_SECOND;
/// Days from 1601-01-01 (WinRT epoch) to 1970-01-01.
const EPOCH_DAYS_1601: i64 = 134_774;

/// Splits `YYYY-MM-DD`, `HH:MM[:SS]` or `YYYY-MM-DDTHH:MM[:SS]` into its parts.
pub fn split(value: &str) -> (Option<Date>, Option<Time>) {
    let value = value.trim();
    let (date_part, time_part) = match value.split_once(['T', ' ']) {
        Some((d, t)) => (Some(d), Some(t)),
        None if value.contains(':') => (None, Some(value)),
        None => (Some(value), None),
    };
    let date = date_part.and_then(|d| {
        let mut it = d.splitn(3, '-');
        let y = it.next()?.parse().ok()?;
        let m = it.next()?.parse().ok()?;
        let day = it.next()?.get(0..2)?.parse().ok()?;
        ((1..=12).contains(&m) && (1..=31).contains(&day)).then_some((y, m, day))
    });
    let time = time_part.and_then(|t| {
        let mut it = t.splitn(3, ':');
        let h = it.next()?.parse().ok()?;
        let m = it.next()?.get(0..2)?.parse().ok()?;
        let s = it.next().and_then(|s| s.get(0..2)).and_then(|s| s.parse().ok()).unwrap_or(0);
        (h < 24 && m < 60 && s < 61).then_some((h, m, s))
    });
    (date, time)
}

pub fn format(date: Option<Date>, time: Option<Time>) -> String {
    match (date, time) {
        (Some((y, m, d)), Some((h, mi, s))) => format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{s:02}"),
        (Some((y, m, d)), None) => format!("{y:04}-{m:02}-{d:02}"),
        (None, Some((h, mi, s))) => format!("{h:02}:{mi:02}:{s:02}"),
        (None, None) => String::new(),
    }
}

/// Days since 1970-01-01 for a civil date (Howard Hinnant's algorithm).
fn days_from_civil((y, m, d): Date) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The date at 12:00 UTC, so that every time zone within ±11 h shows the same calendar day.
pub fn to_datetime(date: Date) -> DateTime {
    let days = days_from_civil(date) + EPOCH_DAYS_1601;
    DateTime { universal_time: days * TICKS_PER_DAY + 12 * 3600 * TICKS_PER_SECOND }
}

/// Calendar day of a picker value (rounded to the nearest day, matching `to_datetime`).
pub fn from_datetime(value: DateTime) -> Date {
    let days = (value.universal_time + 12 * 3600 * TICKS_PER_SECOND).div_euclid(TICKS_PER_DAY) - EPOCH_DAYS_1601;
    a2ui_core::functions::civil_from_days(days)
}

pub fn to_timespan((h, m, s): Time) -> TimeSpan {
    TimeSpan { duration: (h as i64 * 3600 + m as i64 * 60 + s as i64) * TICKS_PER_SECOND }
}

pub fn from_timespan(value: TimeSpan) -> Time {
    let secs = value.duration.div_euclid(TICKS_PER_SECOND).rem_euclid(86_400);
    ((secs / 3600) as u32, (secs % 3600 / 60) as u32, (secs % 60) as u32)
}
