//! A member's own texts (`lib/rmhtype/texts.ts`), the daily's days (`daily.ts`) and what a result says when copied.

use super::{fixed1, len, num, round, space};

pub const MAX_TEXTS: usize = 50;
pub const TITLE_MAX: usize = 80;
pub const BODY_MAX: usize = 3000;
const BODY_MIN: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Empty,
    TooShort,
    TooLong,
    Control,
}

impl Problem {
    pub fn name(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::TooShort => "too-short",
            Self::TooLong => "too-long",
            Self::Control => "control-characters",
        }
    }
}

fn hidden(c: char) -> bool {
    matches!(c, '\u{7f}'..='\u{9f}' | '\u{2028}' | '\u{2029}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

pub fn title(raw: &str) -> Result<String, Problem> {
    if raw.chars().any(|c| hidden(c) || matches!(c, '\0'..='\u{8}' | '\u{e}'..='\u{1f}')) {
        return Err(Problem::Control);
    }
    let value = raw.split(space).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ");
    match len(&value) {
        0 => Err(Problem::Empty),
        n if n > TITLE_MAX => Err(Problem::TooLong),
        _ => Ok(value),
    }
}

pub fn body(raw: &str) -> Result<String, Problem> {
    let value = raw.replace("\r\n", "\n").replace('\r', "\n").replace('\t', "  ");
    let value = value.trim_matches(space);
    if value.chars().any(|c| hidden(c) || matches!(c, '\0'..='\u{9}' | '\u{b}'..='\u{1f}')) {
        return Err(Problem::Control);
    }
    match len(value) {
        0 => Err(Problem::Empty),
        n if n < BODY_MIN => Err(Problem::TooShort),
        n if n > BODY_MAX => Err(Problem::TooLong),
        _ => Ok(value.to_owned()),
    }
}

/// Days since 1970 of a date of the calendar.
fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = year - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// `dayKey` of the day so many days after 1970: `20261230`.
pub fn day_key(since: i64) -> String {
    let z = since + 719_468;
    let era = z.div_euclid(146_097);
    let of_era = z - era * 146_097;
    let year_of_era = (of_era - of_era / 1460 + of_era / 36524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * of_year + 2) / 153;
    let day = of_year - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    let number = (year * 10_000 + month * 100 + day).to_string();
    ["0".repeat(8usize.saturating_sub(number.len())), number].concat()
}

/// `shiftDay`.
pub fn shift_day(day: &str, by: i64) -> String {
    let part = |from: usize, to: usize| day.get(from..to).and_then(|p| p.parse().ok()).unwrap_or(1);
    day_key(days(part(0, 4), part(4, 6), part(6, 8)) + by)
}

pub fn iso_day(day: &str) -> String {
    let part = |from: usize, to: usize| day.get(from..to).unwrap_or_default();
    [part(0, 4), part(4, 6), part(6, 8)].join("-")
}

/// `Date.parse` of the site's own instants: `2026-12-30T12:34:56.789Z`.
pub fn parse_instant(text: &str) -> Option<f64> {
    let part = |from: usize, to: usize| text.get(from..to)?.parse::<i64>().ok();
    let day = days(part(0, 4)?, part(5, 7)?, part(8, 10)?);
    let seconds = day * 86_400 + part(11, 13)? * 3_600 + part(14, 16)? * 60 + part(17, 19)?;
    Some((seconds * 1000 + part(20, 23).unwrap_or(0)) as f64)
}

/// `formatSoloResult`.
pub fn solo_result(wpm: f64, accuracy: f64, time_ms: f64) -> String {
    let seconds = fixed1(time_ms.max(0.0) / 1000.0);
    [&num(wpm), " WPM · ", &num(accuracy), "% accuracy · ", &seconds, "s — RMHType"].concat()
}

/// `formatDailyResult`.
pub fn daily_result(day: &str, wpm: f64, accuracy: f64) -> String {
    ["RMHType daily ", day, " · ", &num(round(wpm)), " wpm · ", &num(round(accuracy)), "%"].concat()
}

