//! The year of /study/stats as a wheel, and the few things it writes (`lib/study/stats.ts`, `lib/profile/activity.ts`).

use crate::dates::{Day, Moment};

const DAY_MS: i64 = 86_400_000;
const DAYS: usize = 365;

fn read(day: &str) -> Option<i64> {
    Moment::read(&[day, "T12:00:00Z"].concat()).map(|m| m.ms().div_euclid(DAY_MS))
}

/// Every day of the year ending today, oldest first.
pub struct Heat {
    /// Today, in days since 1970.
    today: i64,
    pub counts: Vec<i64>,
}

impl Heat {
    pub fn empty(today: &str) -> Self {
        Self { today: read(today).unwrap_or(0), counts: vec![0; DAYS] }
    }

    pub fn filled(today: &str, days: &[(&str, i64)]) -> Self {
        let mut heat = Self::empty(today);
        for (day, count) in days {
            let Some(at) = read(day).map(|d| d - heat.first()) else { continue };
            if let Some(slot) = usize::try_from(at).ok().and_then(|i| heat.counts.get_mut(i)) {
                *slot = *count;
            }
        }
        heat
    }

    fn first(&self) -> i64 {
        self.today - (DAYS as i64 - 1)
    }

    /// `YYYY-MM-DD` of the `i`th day.
    pub fn date(&self, i: usize) -> String {
        let mut at = Moment::from_ms((self.first() + i as i64) * DAY_MS).iso();
        at.truncate(10);
        at
    }

    /// `Date#getUTCDay`: 1970 began on a Thursday.
    fn weekday(day: i64) -> u32 {
        (day + 4).rem_euclid(7) as u32
    }

    /// Reviews since the week began, which starts on `first`.
    pub fn since_week_start(&self, first: u32) -> i64 {
        let back = (Self::weekday(self.today) + 7 - first) % 7;
        self.counts.iter().rev().take(back as usize + 1).sum()
    }

    /// The first day with the most reviews, and how many.
    pub fn busiest(&self) -> (usize, i64) {
        self.counts.iter().enumerate().fold((0, 0), |best, (i, n)| if *n > best.1 { (i, *n) } else { best })
    }

    fn level(count: i64, max: i64) -> usize {
        if count <= 0 || max <= 0 {
            return 0;
        }
        match (count * 4, max) {
            (n, m) if n > m * 3 => 4,
            (n, m) if n > m * 2 => 3,
            (n, m) if n > m => 2,
            _ => 1,
        }
    }
}

/// The month `day` (`YYYY-MM-DD`) is in, cut from how the language writes a day of it. The 28th, because no month has
/// that number in its name.
pub fn month(day: &str) -> String {
    let said = Moment::read(&[&day[..8], "28T12:00:00Z"].concat()).map_or_else(String::new, |m| m.day(Day::Short));
    let said = said.replacen("28", "", 1).replace(['日', '일'], "");
    let said = said.trim_matches(|c: char| c.is_whitespace() || c == '.' || c == ',');
    said.strip_prefix("de ").unwrap_or(said).to_owned()
}

/// The year as a wheel: a spoke a week, a ring a weekday, a dot a day, larger and stronger for more, and the months round
/// the rim. `names` says each day when the pointer is on it. It runs with the script: the other way round in Arabic.
pub fn wheel(heat: &Heat, week_start: u32, names: &[String], rtl: bool) -> String {
    let (_, max) = heat.busiest();
    let lead = ((Heat::weekday(heat.first()) + 7 - week_start) % 7) as usize;
    let weeks = (lead + heat.counts.len()).div_ceil(7);
    let at = |cell: usize, ring: f64| {
        // The year begins at the top, with a gap where it ends and begins again.
        let turn = (8.0 + (cell / 7) as f64 * 344.0 / weeks as f64).to_radians();
        let x = ring * turn.sin();
        ((if rtl { -x } else { x }).round() as i64, (-ring * turn.cos()).round() as i64)
    };
    let mut out = String::from(r#"<svg class="ss-wheel" viewBox="-540 -540 1080 1080" aria-hidden="true">"#);
    for i in 0..heat.counts.len() {
        let day = heat.date(i);
        if day.ends_with("-01") {
            let (x, y) = at(lead + i, 502.0);
            out += &[r#"<text x=""#, &x.to_string(), r#"" y=""#, &y.to_string(), r#"">"#].concat();
            out += &[&crate::calc::html::esc(&month(&day)), "</text>"].concat();
        }
    }
    for (i, count) in heat.counts.iter().enumerate() {
        let cell = lead + i;
        let level = Heat::level(*count, max);
        let (x, y) = at(cell, 238.0 + (cell % 7) as f64 * 36.0);
        out += &[
            r#"<circle class="h"#,
            &level.to_string(),
            r#"" cx=""#,
            &x.to_string(),
            r#"" cy=""#,
            &y.to_string(),
            r#"" r=""#,
            ["6", "9", "11", "14", "17"][level],
            r#"">"#,
        ]
        .concat();
        if let Some(name) = names.get(i) {
            out += &["<title>", &crate::calc::html::esc(name), "</title>"].concat();
        }
        out += "</circle>";
    }
    out + "</svg>"
}

/// The day and the time of `utc` where the clock now says `time` (`HH:MM`), which is where a reminder set for `time` is
/// next sent. A zone more than twelve hours ahead (Auckland, Apia) reads as one behind; `far` says it is one of those.
pub fn there(utc: Moment, time: &str, far: bool) -> Option<Moment> {
    let (h, m) = time.split_once(':')?;
    let wanted = h.parse::<i64>().ok()? * 60 + m.parse::<i64>().ok()?;
    let said = utc.ms().div_euclid(60_000).rem_euclid(1440);
    let mut ahead = (wanted - said + 720).rem_euclid(1440) - 720;
    if far && ahead < -600 {
        ahead += 1440;
    }
    Some(Moment::from_ms(utc.ms() + ahead * 60_000))
}

/// `HH:MM` as the reader's language writes a time (`timeStyle: 'short'`).
pub fn clock(lang: &str, hour: u32, minute: u32) -> String {
    let half = match lang {
        "en" => Some(["AM", "PM"]),
        "ar" => Some(["ص", "م"]),
        _ => None,
    };
    match half {
        Some(half) => {
            let h = if hour.is_multiple_of(12) { 12 } else { hour % 12 };
            format!("{h}:{minute:02} {}", half[usize::from(hour >= 12)])
        }
        None => format!("{hour:02}:{minute:02}"),
    }
}

fn comma(lang: &str) -> bool {
    matches!(lang, "de" | "es" | "fr" | "it" | "nl" | "pl" | "pt" | "ru" | "tr" | "vi" | "id")
}

/// One decimal, as `Intl.NumberFormat` writes it.
pub fn tenth(lang: &str, value: f64) -> String {
    let tenths = (value * 10.0).round() as i64;
    format!("{}{}{}", tenths / 10, if comma(lang) { ',' } else { '.' }, tenths % 10)
}

pub fn percent(lang: &str, rate: f64) -> String {
    let n = (rate * 100.0).round() as i64;
    match lang {
        "tr" => format!("%{n}"),
        "de" | "es" | "fr" | "ru" => format!("{n}\u{a0}%"),
        "ar" => format!("{n}\u{200e}%"),
        _ => format!("{n}%"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use leptos::prelude::{Owner, provide_context};

    #[test]
    fn a_year_ends_today_and_counts_its_week() {
        let owner = Owner::new();
        owner.set();
        provide_context(crate::i18n::Locale::ENGLISH);
        // 2026-12-30 is a Wednesday.
        let heat = Heat::filled("2026-12-30", &[("2026-12-30", 3), ("2026-12-27", 9), ("2025-01-01", 5)]);
        assert_eq!(heat.counts.len(), 365);
        assert_eq!(heat.date(364), "2026-12-30");
        assert_eq!(heat.date(0), "2025-12-31");
        assert_eq!(heat.since_week_start(0), 12);
        assert_eq!(heat.since_week_start(1), 3);
        assert_eq!(heat.busiest(), (361, 9));
        assert_eq!([0, 1, 3, 9].map(|n| Heat::level(n, 9)), [0, 1, 2, 4]);
        assert_eq!(wheel(&heat, 0, &[], false).matches("<circle").count(), 365);
        assert_eq!(wheel(&heat, 0, &[], true).matches("<text").count(), 12);
        assert_eq!(month("2026-05-01"), "May");
    }

    #[test]
    fn a_reminder_is_said_in_its_own_zone() {
        let said = |utc, time, far| there(Moment::read(utc).unwrap(), time, far).unwrap().iso()[..16].to_owned();
        assert_eq!(said("2026-12-30T17:00:00Z", "18:00", false), "2026-12-30T18:00");
        assert_eq!(said("2026-12-31T02:00:00Z", "18:00", false), "2026-12-30T18:00");
        assert_eq!(said("2026-12-30T21:30:00Z", "03:00", false), "2026-12-31T03:00");
        assert_eq!(said("2026-12-30T05:00:00Z", "18:00", true), "2026-12-30T18:00");
    }

    #[test]
    fn times_and_figures() {
        assert_eq!(clock("en", 18, 0), "6:00 PM");
        assert_eq!(clock("en", 0, 15), "12:15 AM");
        assert_eq!(clock("de", 9, 45), "09:45");
        assert_eq!(tenth("de", 3.96), "4,0");
        assert_eq!(percent("en", 0.875), "88%");
    }
}
