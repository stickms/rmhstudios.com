//! `lib/elections/calendar.ts`: election days, computed. `calendar_cases.json` holds what the TypeScript says
//! (`cases.ts` beside it writes it).

use serde::{Deserialize, Serialize};

const DAY: i64 = 86_400_000;
const COUNTING_WINDOW_DAYS: i64 = 21;
/// The first polls close at 6 p.m. Eastern.
const FIRST_CLOSE_HOUR_ET: i64 = 18;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cycle {
    pub year: i64,
    /// `presidential`, `midterm` or `other`.
    pub kind: String,
    /// `YYYY-MM-DD`.
    pub date: String,
    pub title: String,
    pub short_title: String,
}

impl Cycle {
    pub fn general(&self) -> bool {
        self.kind != "other"
    }

    /// The `?cycle=` value (`cycleParamOf`).
    pub fn param(&self) -> String {
        if self.general() { self.year.to_string() } else { self.date.clone() }
    }
}

/// Howard Hinnant's `days_from_civil`: days since 1970-01-01.
pub fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let month = (month + 9) % 12;
    let of_year = (153 * month + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// 0 is Sunday.
fn weekday(day: i64) -> i64 {
    (day + 4).rem_euclid(7)
}

fn year_of(ms: i64) -> i64 {
    let day = ms.div_euclid(DAY);
    let mut year = 1970 + day / 366;
    while days(year + 1, 1, 1) <= day {
        year += 1;
    }
    while days(year, 1, 1) > day {
        year -= 1;
    }
    year
}

pub fn general_election_date(year: i64) -> String {
    let first = weekday(days(year, 11, 1));
    let monday = 1 + (8 - first) % 7;
    format!("{year}-11-{:02}", monday + 1)
}

pub fn cycle_for_year(year: i64) -> Cycle {
    let presidential = year % 4 == 0;
    Cycle {
        year,
        kind: if presidential { "presidential" } else { "midterm" }.to_owned(),
        date: general_election_date(year),
        title: if presidential { format!("{year} Presidential Election") } else { format!("{year} Midterm Elections") },
        short_title: if presidential { format!("{year} Presidential") } else { format!("{year} Midterms") },
    }
}

fn valid_year(year: i64) -> bool {
    (2020..=2100).contains(&year) && year % 2 == 0
}

fn digits(text: &str) -> Option<i64> {
    text.bytes().all(|b| b.is_ascii_digit()).then(|| text.parse().ok()).flatten()
}

fn parts(date: &str) -> Option<(i64, i64, i64)> {
    let b = date.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    Some((digits(date.get(..4)?)?, digits(date.get(5..7)?)?, digits(date.get(8..)?)?))
}

/// A general cycle (a year, or its date) or any other election day (a date).
pub fn parse_day(raw: &str) -> Option<Cycle> {
    // `parseCycle`: the first four characters as a number, then the bare year or that cycle's date.
    if let Some(year) = raw.get(..4).or(Some(raw)).and_then(digits)
        && valid_year(year)
        && (raw.len() == 4 || raw == general_election_date(year))
    {
        return Some(cycle_for_year(year));
    }
    let (y, m, d) = parts(raw)?;
    if !(2000..=2100).contains(&y) || !(1..=12).contains(&m) || d < 1 {
        return None;
    }
    let next = if m == 12 { days(y + 1, 1, 1) } else { days(y, m + 1, 1) };
    if d > next - days(y, m, 1) {
        return None;
    }
    if y % 2 == 0 && valid_year(y) && raw == general_election_date(y) {
        return Some(cycle_for_year(y));
    }
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let pretty = format!("{} {d}, {y}", MONTHS[m as usize - 1]);
    Some(Cycle {
        year: y,
        kind: "other".to_owned(),
        date: raw.to_owned(),
        title: format!("{pretty} Elections"),
        short_title: pretty,
    })
}

/// The `n`th Sunday of a month, counted from 0; a negative `n` counts from the month's end.
fn sunday(year: i64, month: i64, n: i64) -> i64 {
    if n >= 0 {
        let first = days(year, month, 1);
        first + (7 - weekday(first)) % 7 + 7 * n
    } else {
        let last = days(year, month + 1, 1) - 1;
        last - weekday(last) + 7 * (n + 1)
    }
}

/// The instant a day starts in New York, in ms.
pub fn et_day_start(date: &str) -> Option<i64> {
    let (y, m, d) = parts(date)?;
    let day = days(y, m, d);
    // The offset is the one at 05:00 UTC of that day: the hour the clocks change at has not come yet in either case.
    let (from, to) = if y >= 2007 { (sunday(y, 3, 1), sunday(y, 11, 0)) } else { (sunday(y, 4, 0), sunday(y, 10, -1)) };
    let summer = day > from && day <= to;
    Some(day * DAY + if summer { 4 } else { 5 } * 3_600_000)
}

/// `upcoming`, `election-day`, `counting` or `archive`.
pub fn phase_of(date: &str, now: i64) -> &'static str {
    let start = et_day_start(date).unwrap_or(0);
    if now < start {
        "upcoming"
    } else if now < start + DAY {
        "election-day"
    } else if now < start + (1 + COUNTING_WINDOW_DAYS) * DAY {
        "counting"
    } else {
        "archive"
    }
}

pub fn current_cycle(now: i64) -> Cycle {
    let year = year_of(now);
    let mut year = year - year % 2;
    for _ in 0..4 {
        let cycle = cycle_for_year(year);
        if phase_of(&cycle.date, now) != "archive" {
            return cycle;
        }
        year += 2;
    }
    cycle_for_year(year)
}

/// What the switcher offers: the one before, the current one, and the next two.
pub fn cycle_options(now: i64) -> Vec<Cycle> {
    let year = current_cycle(now).year;
    [year - 2, year, year + 2, year + 4].into_iter().map(cycle_for_year).collect()
}

/// Whole days until the first polls close on `date`; zero once past.
pub fn days_to_first_close(date: &str, now: i64) -> i64 {
    let close = et_day_start(date).unwrap_or(0) + FIRST_CLOSE_HOUR_ET * 3_600_000;
    (close - now).max(0) / DAY
}
