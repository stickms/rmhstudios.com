//! Dates in the page's language. On the server the build hands over how `Intl` writes them (`scripts/web-rs/bridge.ts`);
//! the browser has `Intl` itself.

use std::fmt::Write;

use crate::i18n::Locale;

/// A moment, as the site's API writes one: `2026-12-28T20:04:11.000Z`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Moment(i64);

/// A way to write a day. Server-drawn days are UTC's.
#[derive(Clone, Copy)]
pub enum Day {
    /// `Dec 28`
    Short,
    /// `Dec 28, 2026`
    Medium,
    /// `December 28, 2026`
    Long,
    /// `December 2026`
    Month,
}

/// How a language writes days: for each [`Day`], its text in each month, with `{d}` and `{y}` where the numbers go.
#[derive(serde::Deserialize)]
pub struct DayWords(pub [[String; 12]; 4]);

impl Moment {
    pub fn from_ms(ms: i64) -> Self {
        Self(ms)
    }

    pub fn ms(self) -> i64 {
        self.0
    }

    /// Reads what `Date.prototype.toISOString` writes, with or without the milliseconds.
    pub fn read(text: &str) -> Option<Self> {
        let bytes = text.as_bytes();
        let number = |from: usize, to: usize| text.get(from..to)?.parse::<i64>().ok();
        let marks = [(4, b'-'), (7, b'-'), (10, b'T'), (13, b':'), (16, b':')];
        if !text.ends_with('Z') || marks.iter().any(|(at, mark)| bytes.get(*at) != Some(mark)) {
            return None;
        }
        let ms = if bytes.get(19) == Some(&b'.') { number(20, 23)? } else { 0 };
        let days = days_from_civil(number(0, 4)?, number(5, 7)?, number(8, 10)?);
        Some(Self((((days * 24 + number(11, 13)?) * 60 + number(14, 16)?) * 60 + number(17, 19)?) * 1000 + ms))
    }

    /// `toISOString`.
    pub fn iso(self) -> String {
        let (year, month, day) = civil_from_days(self.0.div_euclid(86_400_000));
        let ms = self.0.rem_euclid(86_400_000);
        let (h, m, s) = (ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60);
        format!("{year:04}-{month:02}-{day:02}T{h:02}:{m:02}:{s:02}.{:03}Z", ms % 1000)
    }

    pub fn day(self, day: Day) -> String {
        let (year, month, date) = civil_from_days(self.0.div_euclid(86_400_000));
        let month = month as usize - 1;
        let Some(words) = Locale::current().days() else { return english(day, year, month, date) };
        words.0[day as usize][month].replace("{d}", &date.to_string()).replace("{y}", &year.to_string())
    }
}

fn english(day: Day, year: i64, month: usize, date: i64) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    if matches!(day, Day::Month) {
        return format!("{} {year}", MONTHS[month]);
    }
    let name = if matches!(day, Day::Long) { MONTHS[month] } else { &MONTHS[month][..3] };
    let mut out = format!("{name} {date}");
    if !matches!(day, Day::Short) {
        let _ = write!(out, ", {year}");
    }
    out
}

/// How long ago, as short as it gets: `5m`, `3h`, `2d` (`relativeTimeShort` in `lib/utils.ts`).
pub fn ago(then: Moment, now: Moment) -> String {
    let seconds = ((now.0 - then.0) / 1000).max(0);
    let (minutes, hours, days) = (seconds / 60, seconds / 3600, seconds / 86_400);
    let (n, unit) = match () {
        () if seconds < 60 => (seconds, "s"),
        () if minutes < 60 => (minutes, "m"),
        () if hours < 24 => (hours, "h"),
        () if days < 30 => (days, "d"),
        () if days / 30 < 12 => (days / 30, "mo"),
        () => (days / 30 / 12, "y"),
    };
    format!("{n}{unit}")
}

// Howard Hinnant's `days_from_civil` and its inverse, for the Gregorian calendar.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let shifted = (5 * of_year + 2) / 153;
    let month = if shifted < 10 { shifted + 3 } else { shifted - 9 };
    (year + era * 400 + i64::from(month <= 2), month, of_year - (153 * shifted + 2) / 5 + 1)
}

/// The server's clock.
#[cfg(feature = "ssr")]
pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

#[cfg(all(test, feature = "ssr"))]
mod tests {
    use super::*;

    #[test]
    fn a_moment_is_read_and_written_as_the_browser_does() {
        for text in ["2026-12-28T20:04:11.000Z", "2024-02-29T00:00:00.001Z", "1969-12-31T23:59:59.999Z"] {
            assert_eq!(Moment::read(text).unwrap().iso(), text);
        }
        assert_eq!(Moment::read("1970-01-02T00:00:01Z").unwrap().ms(), 86_401_000);
        assert_eq!(Moment::read("2026-12-28"), None);
        assert_eq!(Moment::read("2026-12-28 20:04:11.000Z"), None);
    }

    #[test]
    fn english_days() {
        let date = Moment::read("2026-09-05T12:00:00Z").unwrap();
        let (year, month, day) = civil_from_days(date.0.div_euclid(86_400_000));
        let say = |form| english(form, year, month as usize - 1, day);
        assert_eq!([say(Day::Short), say(Day::Medium), say(Day::Long)], ["Sep 5", "Sep 5, 2026", "September 5, 2026"]);
        assert_eq!(say(Day::Month), "September 2026");
    }

    #[test]
    fn how_long_ago() {
        let say = |seconds: i64| ago(Moment(0), Moment(seconds * 1000));
        let day = 86_400;
        assert_eq!([say(-5), say(59), say(60), say(3 * 3600)], ["0s", "59s", "1m", "3h"]);
        assert_eq!([say(29 * day), say(30 * day), say(359 * day), say(360 * day)], ["29d", "1mo", "11mo", "1y"]);
    }
}
