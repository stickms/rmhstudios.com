//! Five-field crons in UTC, as cron-parser reads the ones this site writes: `*`, numbers, names of months and days,
//! ranges, steps and lists. `L`, `W`, `#`, `H` and a seconds field are refused, so that such a schedule is not fired at
//! the wrong time.

use site_api::js::At;

pub struct Cron {
    minute: u64,
    hour: u64,
    day: u64,
    month: u64,
    weekday: u64,
    /// Both the day of the month and the day of the week are restricted: either will do. A field is unrestricted only
    /// when it is written `*` or `?`: `*/1` is a restriction.
    either: bool,
}

const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
const DAYS: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];

fn value(text: &str, names: &[&str], first: u32) -> Option<u32> {
    match names.iter().position(|name| name.eq_ignore_ascii_case(text)) {
        Some(at) => u32::try_from(at).ok().map(|at| at + first),
        None if text.bytes().all(|b| b.is_ascii_digit()) => text.parse().ok(),
        None => None,
    }
}

/// The bits of the values a field names, within `low..=high`.
fn field(text: &str, low: u32, high: u32, names: &[&str]) -> Option<u64> {
    let mut bits = 0;
    for part in text.split(',') {
        let (range, step) = match part.split_once('/') {
            Some((range, step)) => (range, Some(value(step, &[], 0).filter(|step| *step > 0)?)),
            None => (part, None),
        };
        let (from, to) = match range.split_once('-') {
            _ if range == "*" || range == "?" => (low, high),
            Some((from, to)) => (value(from, names, low)?, value(to, names, low)?),
            None => {
                let from = value(range, names, low)?;
                (from, if step.is_some() { high } else { from })
            }
        };
        if from < low || to > high || from > to {
            return None;
        }
        let step = usize::try_from(step.unwrap_or(1)).ok()?;
        for at in (from..=to).step_by(step) {
            bits |= 1u64 << at;
        }
    }
    Some(bits)
}

impl Cron {
    pub fn parse(text: &str) -> Option<Cron> {
        let fields: Vec<&str> = text.split_whitespace().collect();
        let [minute, hour, day, month, weekday] = fields.as_slice() else { return None };
        let mut weekday = field(weekday, 0, 7, &DAYS)?;
        // 7 is Sunday too.
        weekday = (weekday | (weekday >> 7)) & 0x7f;
        let either = [fields.get(2), fields.get(4)].iter().all(|field| !matches!(field.copied(), Some("*" | "?")));
        Some(Cron {
            minute: field(minute, 0, 59, &[])?,
            hour: field(hour, 0, 23, &[])?,
            day: field(day, 1, 31, &[])?,
            month: field(month, 1, 12, &MONTHS)?,
            weekday,
            either,
        })
    }

    /// Whether the minute that `at` falls in is one of this cron's.
    pub fn matches(&self, at: At) -> bool {
        let has = |bits: u64, value: i64| u32::try_from(value).is_ok_and(|value| bits & (1 << value) != 0);
        let minutes = at.0.div_euclid(60_000);
        let days = minutes.div_euclid(1440);
        let of_day = minutes.rem_euclid(1440);
        let (_, month, day) = at.date();
        // The first of January 1970 was a Thursday.
        let by_day = has(self.day, day);
        let by_weekday = has(self.weekday, (days + 4).rem_euclid(7));
        let date = if self.either { by_day || by_weekday } else { by_day && by_weekday };
        has(self.minute, of_day % 60) && has(self.hour, of_day / 60) && has(self.month, month) && date
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(cron: &str, moment: &str) -> bool {
        Cron::parse(cron).zip(At::parse(moment)).is_some_and(|(cron, at)| cron.matches(at))
    }

    #[test]
    fn a_cron_matches_its_minutes() {
        assert!(at("1-59/2 * * * *", "2026-12-31T10:03:59Z"));
        assert!(!at("1-59/2 * * * *", "2026-12-31T10:04:00Z"));
        assert!(at("35 5 * * 0,3", "2026-12-30T05:35:00Z"));
        assert!(at("0 0 1 * 1", "2026-12-28T00:00:00Z"));
        assert!(Cron::parse("0 0 L * *").is_none());
        assert!(Cron::parse("* * * * * *").is_none());
    }
}
