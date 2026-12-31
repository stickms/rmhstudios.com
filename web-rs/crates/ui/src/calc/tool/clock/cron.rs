//! Five-field cron expressions as crontab(5) reads them (`lib/toolbox/cron.ts`), and one built from plain choices
//! (`lib/toolbox/cron-build.ts`).

use crate::calc::toolbox::time::{Date, days, from_days, weekday};

pub const MINUTE: usize = 0;
pub const HOUR: usize = 1;
pub const DAY: usize = 2;
pub const MONTH: usize = 3;
pub const WEEKDAY: usize = 4;

/// The fields by the names they have in addresses and in the page.
pub const FIELDS: [&str; 5] = ["minute", "hour", "day", "month", "weekday"];
const RANGES: [(u64, u64); 5] = [(0, 59), (0, 23), (1, 31), (1, 12), (0, 7)];
/// What a choice may hold: Sunday is only 0 here.
pub const LIMITS: [(i64, i64); 5] = [(0, 59), (0, 23), (1, 31), (1, 12), (0, 6)];

const MONTHS: [&str; 12] = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"];
const DAYS: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];

pub const MACROS: [(&str, &str); 7] = [
    ("@yearly", "0 0 1 1 *"),
    ("@annually", "0 0 1 1 *"),
    ("@monthly", "0 0 1 * *"),
    ("@weekly", "0 0 * * 0"),
    ("@daily", "0 0 * * *"),
    ("@midnight", "0 0 * * *"),
    ("@hourly", "0 * * * *"),
];

#[derive(Clone, PartialEq, Debug)]
pub struct Cron {
    pub fields: [Vec<u32>; 5],
    /// The field was `*`: it matters for the day-of-month and day-of-week rule.
    pub wildcard: [bool; 5],
    /// The five fields, with any shortcut written out.
    pub expression: String,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Error {
    FieldCount(usize),
    BadValue(usize, String),
    OutOfRange(usize, String, u64, u64),
    BadStep(usize, String),
    UnknownMacro(String),
}

/// Digits, however many; None for anything else.
fn digits(text: &str) -> Option<u64> {
    (!text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())).then(|| text.parse().unwrap_or(u64::MAX))
}

fn value(field: usize, token: &str) -> Option<u64> {
    let upper = token.to_uppercase();
    let named = match field {
        MONTH => MONTHS.iter().position(|m| *m == upper).map(|i| i as u64 + 1),
        WEEKDAY => DAYS.iter().position(|d| *d == upper).map(|i| i as u64),
        _ => None,
    };
    named.or_else(|| digits(token))
}

fn parse_field(field: usize, text: &str) -> Result<(Vec<u32>, bool), Error> {
    let (min, max) = RANGES[field];
    let mut set = [false; 60];
    let mut wildcard = false;
    for part in text.split(',') {
        let mut pieces = part.split('/');
        let range = pieces.next().unwrap_or_default();
        let step_text = pieces.next();
        let step = match step_text {
            None => 1,
            Some(text) => digits(text).filter(|n| *n > 0).ok_or_else(|| Error::BadStep(field, part.to_owned()))?,
        };
        let (lo, hi);
        if range == "*" {
            (lo, hi) = (min, max);
            wildcard |= step == 1;
        } else {
            let mut ends = range.split('-');
            let bad = || Error::BadValue(field, part.to_owned());
            let a = value(field, ends.next().unwrap_or_default()).ok_or_else(bad)?;
            let b = match ends.next() {
                Some(text) => Some(value(field, text).ok_or_else(bad)?),
                None => None,
            };
            lo = a;
            // `5/15` means from 5 to the end, in steps of 15.
            hi = b.unwrap_or(if step_text.is_some() { max } else { a });
            if lo < min || hi > max || lo > max || hi < min {
                return Err(Error::OutOfRange(field, part.to_owned(), min, max));
            }
            if lo > hi {
                return Err(bad());
            }
        }
        let mut v = lo;
        while v <= hi {
            set[if field == WEEKDAY && v == 7 { 0 } else { v as usize }] = true;
            v = v.saturating_add(step);
        }
    }
    Ok(((0..60).filter(|v| set[*v]).map(|v| v as u32).collect(), wildcard))
}

pub fn parse(input: &str) -> Result<Cron, Error> {
    let mut text = input.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.starts_with('@') {
        let lower = text.to_lowercase();
        let found = MACROS.iter().find(|(name, _)| *name == lower);
        text = found.ok_or_else(|| Error::UnknownMacro(text.clone()))?.1.to_owned();
    }
    let parts: Vec<&str> = text.split(' ').filter(|p| !p.is_empty()).collect();
    if parts.len() != 5 {
        return Err(Error::FieldCount(parts.len()));
    }
    let mut cron = Cron { fields: Default::default(), wildcard: [false; 5], expression: text.clone() };
    for (i, part) in parts.iter().enumerate() {
        (cron.fields[i], cron.wildcard[i]) = parse_field(i, part)?;
    }
    Ok(cron)
}

/// A moment as a wall clock reads it.
#[derive(Clone, Copy)]
pub struct Parts {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    /// 0 is Sunday.
    pub weekday: u32,
}

/// Whose wall clock a schedule is read on.
pub trait Clock {
    fn parts(&self, ms: f64) -> Parts;
    /// Midnight at the start of the day after `p`'s.
    fn next_day(&self, p: &Parts) -> f64;
}

pub struct Utc;

impl Clock for Utc {
    fn parts(&self, ms: f64) -> Parts {
        let minutes = (ms / 60_000.0).floor() as i64;
        let day = minutes.div_euclid(1440);
        let of_day = minutes.rem_euclid(1440);
        let date = from_days(day);
        Parts {
            year: date.year,
            month: date.month as u32,
            day: date.day as u32,
            hour: (of_day / 60) as u32,
            minute: (of_day % 60) as u32,
            weekday: weekday(day) as u32,
        }
    }

    fn next_day(&self, p: &Parts) -> f64 {
        let date = Date { year: p.year, month: i64::from(p.month), day: i64::from(p.day) };
        (days(date) + 1) as f64 * 86_400_000.0
    }
}

/// When both day fields are set, a day matches if either does.
fn day_matches(cron: &Cron, p: &Parts) -> bool {
    let dom = cron.fields[DAY].contains(&p.day);
    let dow = cron.fields[WEEKDAY].contains(&p.weekday);
    match (cron.wildcard[DAY], cron.wildcard[WEEKDAY]) {
        (true, true) => true,
        (true, false) => dow,
        (false, true) => dom,
        (false, false) => dom || dow,
    }
}

pub fn matches(cron: &Cron, ms: f64, clock: &impl Clock) -> bool {
    let p = clock.parts(ms);
    cron.fields[MINUTE].contains(&p.minute)
        && cron.fields[HOUR].contains(&p.hour)
        && cron.fields[MONTH].contains(&p.month)
        && day_matches(cron, &p)
}

/// The next `count` times after `from` (ms) that the schedule fires, looking `horizon` years on.
pub fn next_runs(cron: &Cron, from: f64, count: usize, clock: &impl Clock, horizon: u32) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    let mut t = (from / 60_000.0).floor() * 60_000.0 + 60_000.0;
    let end = from + f64::from(horizon) * 366.0 * 86_400_000.0;
    while out.len() < count && t <= end {
        let p = clock.parts(t);
        if !cron.fields[MONTH].contains(&p.month) || !day_matches(cron, &p) {
            let next = clock.next_day(&p);
            t = if next > t { next } else { t + 60_000.0 };
        } else if !cron.fields[HOUR].contains(&p.hour) {
            t += f64::from(60 - p.minute) * 60_000.0;
        } else {
            if cron.fields[MINUTE].contains(&p.minute) {
                out.push(t);
            }
            t += 60_000.0;
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Every,
    Step,
    List,
    Range,
}

pub const MODES: [&str; 4] = ["every", "step", "list", "range"];

impl Mode {
    pub fn read(text: &str) -> Mode {
        match text {
            "step" => Mode::Step,
            "list" => Mode::List,
            "range" => Mode::Range,
            _ => Mode::Every,
        }
    }

    pub fn id(self) -> &'static str {
        MODES[self as usize]
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Choice {
    pub mode: Mode,
    pub step: f64,
    pub values: Vec<i64>,
    pub from: f64,
    pub to: f64,
}

pub fn default_choice(field: usize) -> Choice {
    let (min, max) = LIMITS[field];
    Choice { mode: Mode::Every, step: 5.0, values: vec![min], from: min as f64, to: max as f64 }
}

pub fn field_text(field: usize, c: &Choice) -> String {
    let (min, max) = LIMITS[field];
    let whole = |n: f64| format!("{}", n as i64);
    match c.mode {
        Mode::Every => "*".to_owned(),
        Mode::Step if c.step > 1.0 => format!("*/{}", whole((c.step + 0.5).floor().max(1.0))),
        Mode::Step => "*".to_owned(),
        Mode::List => {
            let mut values: Vec<i64> = c.values.iter().copied().filter(|v| (min..=max).contains(v)).collect();
            values.sort_unstable();
            values.dedup();
            if values.is_empty() {
                "*".to_owned()
            } else {
                values.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
            }
        }
        Mode::Range => {
            let clamp = |n: f64| if n.is_nan() { min as f64 } else { n.max(min as f64).min(max as f64) };
            let (from, to) = (clamp(c.from).trunc(), clamp(c.to).trunc());
            if from == to { whole(from) } else { format!("{}-{}", whole(from.min(to)), whole(from.max(to))) }
        }
    }
}

pub fn build(choices: &[Choice; 5]) -> String {
    (0..5).map(|f| field_text(f, &choices[f])).collect::<Vec<_>>().join(" ")
}

/// The schedules offered to start from, and the one the builder opens on (`weekdays`).
pub const PRESETS: [&str; 5] = ["every-5", "hourly", "daily", "weekdays", "monthly"];

pub fn preset(id: &str) -> [Choice; 5] {
    let list = |field, value| Choice { mode: Mode::List, values: vec![value], ..default_choice(field) };
    let mut out = [
        list(MINUTE, 0),
        list(HOUR, 9),
        default_choice(DAY),
        default_choice(MONTH),
        Choice { mode: Mode::Range, from: 1.0, to: 5.0, ..default_choice(WEEKDAY) },
    ];
    if id != "weekdays" {
        out[WEEKDAY] = default_choice(WEEKDAY);
    }
    match id {
        "every-5" => {
            out[MINUTE] = Choice { mode: Mode::Step, step: 5.0, ..default_choice(MINUTE) };
            out[HOUR] = default_choice(HOUR);
        }
        "hourly" => out[HOUR] = default_choice(HOUR),
        "monthly" => out[DAY] = list(DAY, 1),
        _ => {}
    }
    out
}

/// The holes of one field of the card: one a value, punched where the schedule has it. `names` label them where they
/// have names.
pub fn holes(field: usize, cron: Option<&Cron>, names: &[String]) -> String {
    let (min, max) = LIMITS[field];
    (min..=max)
        .enumerate()
        .map(|(i, v)| {
            let on = cron.is_some_and(|c| c.fields[field].contains(&(v as u32)));
            let label = names.get(i).map_or_else(|| v.to_string(), |name| crate::calc::html::esc(name));
            format!(r#"<i{}>{label}</i>"#, if on { " data-on" } else { "" })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cron(s: &str) -> Cron {
        parse(s).expect(s)
    }

    fn at(y: i64, mo: i64, d: i64, h: i64, mi: i64) -> f64 {
        (days(Date { year: y, month: mo, day: d }) * 1440 + h * 60 + mi) as f64 * 60_000.0
    }

    #[test]
    fn expands_steps_ranges_lists_and_names() {
        let c = cron("*/15 9-17/4 1,15 JAN-MAR mon-fri");
        assert_eq!(c.fields[0], [0, 15, 30, 45]);
        assert_eq!(c.fields[1], [9, 13, 17]);
        assert_eq!(c.fields[2], [1, 15]);
        assert_eq!(c.fields[3], [1, 2, 3]);
        assert_eq!(c.fields[4], [1, 2, 3, 4, 5]);
        assert_eq!(cron("0 0 * * 7").fields[4], [0]);
        assert_eq!(cron("5/20 * * * *").fields[0], [5, 25, 45]);
        assert_eq!(cron("@weekly").expression, "0 0 * * 0");
        assert_eq!(cron("  0\t0 * * *  ").expression, "0 0 * * *");
    }

    #[test]
    fn explains_what_is_wrong() {
        assert_eq!(parse("@sometimes"), Err(Error::UnknownMacro("@sometimes".to_owned())));
        assert_eq!(parse("* * *"), Err(Error::FieldCount(3)));
        assert_eq!(parse(""), Err(Error::FieldCount(0)));
        assert_eq!(parse("60 * * * *"), Err(Error::OutOfRange(0, "60".to_owned(), 0, 59)));
        assert!(matches!(parse("*/0 * * * *"), Err(Error::BadStep(..))));
        assert!(matches!(parse("* * * FOO *"), Err(Error::BadValue(3, _))));
        assert!(matches!(parse("5-1 * * * *"), Err(Error::BadValue(..))));
        assert!(matches!(parse("99999999999999999999999 * * * *"), Err(Error::OutOfRange(..))));
        assert_eq!(cron("*/99999999999999999999999 * * * *").fields[0], [0]);
    }

    #[test]
    fn either_day_field_is_enough_when_both_are_set() {
        let c = cron("0 12 13 * 5");
        assert!(matches(&c, at(2026, 11, 13, 12, 0), &Utc));
        assert!(matches(&c, at(2026, 11, 20, 12, 0), &Utc));
        assert!(matches(&c, at(2026, 12, 13, 12, 0), &Utc));
        assert!(!matches(&c, at(2026, 11, 19, 12, 0), &Utc));
    }

    #[test]
    fn lists_the_next_runs() {
        let c = cron("30 9 * * 1-5");
        assert_eq!(
            next_runs(&c, at(2026, 11, 20, 10, 0), 3, &Utc, 5),
            [at(2026, 11, 23, 9, 30), at(2026, 11, 24, 9, 30), at(2026, 11, 25, 9, 30)]
        );
        // Strictly after the given time.
        assert_eq!(
            next_runs(&cron("* * * * *"), at(2026, 1, 1, 0, 0), 2, &Utc, 5),
            [at(2026, 1, 1, 0, 1), at(2026, 1, 1, 0, 2)]
        );
        assert_eq!(
            next_runs(&cron("0 0 29 2 *"), at(2026, 3, 1, 0, 0), 2, &Utc, 8),
            [at(2028, 2, 29, 0, 0), at(2032, 2, 29, 0, 0)]
        );
        assert!(next_runs(&cron("0 0 30 2 *"), at(2026, 1, 1, 0, 0), 1, &Utc, 5).is_empty());
        assert_eq!(
            next_runs(&cron("0 6 31 * *"), at(2026, 1, 31, 7, 0), 2, &Utc, 5),
            [at(2026, 3, 31, 6, 0), at(2026, 5, 31, 6, 0)]
        );
    }

    #[test]
    fn builds_from_choices() {
        assert_eq!(field_text(MINUTE, &default_choice(MINUTE)), "*");
        let step = Choice { mode: Mode::Step, step: 15.0, ..default_choice(MINUTE) };
        assert_eq!(field_text(MINUTE, &step), "*/15");
        let list = Choice { mode: Mode::List, values: vec![9, 17, 9, 99], ..default_choice(HOUR) };
        assert_eq!(field_text(HOUR, &list), "9,17");
        let range = Choice { mode: Mode::Range, from: 1.0, to: 5.0, ..default_choice(WEEKDAY) };
        assert_eq!(field_text(WEEKDAY, &range), "1-5");
        let mut choices = preset("weekdays");
        choices[MINUTE].values = vec![30];
        choices[HOUR].values = vec![8];
        assert_eq!(build(&choices), "30 8 * * 1-5");
        assert!(parse(&build(&choices)).is_ok());
        let built: Vec<String> = PRESETS.iter().map(|id| build(&preset(id))).collect();
        assert_eq!(built, ["*/5 * * * *", "0 * * * *", "0 9 * * *", "0 9 * * 1-5", "0 9 1 * *"]);
    }
}
