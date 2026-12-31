//! Calendar days as the site keys them, `YYYY-MM-DD`, and the day it is in New York, when the daily games turn over
//! (`lib/calendar/tz.ts`, `lib/daily-puzzles/seed.ts`).

use crate::js::{At, DAY};

/// `dayString`, of a number of days since 1970.
pub fn key(day: i64) -> String {
    let mut text = At(day * DAY).to_string();
    text.truncate(10);
    text
}

/// `parseDay`: the number of a day that there is, or nothing for any other text.
pub fn number(text: &str) -> Option<i64> {
    if !is_shaped(text) {
        return None;
    }
    let day = At::parse(text)?.0.div_euclid(DAY);
    (key(day) == text).then_some(day)
}

/// `/^\d{4}-\d{2}-\d{2}$/`, which a day that there is not passes too.
pub fn is_shaped(text: &str) -> bool {
    text.len() == 10
        && text.bytes().enumerate().all(|(at, byte)| match at {
            4 | 7 => byte == b'-',
            _ => byte.is_ascii_digit(),
        })
}

/// The first Sunday of a month, as a day's number. 1 January 1970 was a Thursday.
fn first_sunday(year: i64, month: i64) -> i64 {
    let first = At::parse(&format!("{year:04}-{month:02}-01")).map_or(0, |at| at.0 / DAY);
    first + (7 - (first + 4).rem_euclid(7)) % 7
}

/// The day it is in New York at `at`. Summer time, by the rule of 2007, runs from 2:00 on the second Sunday of March to
/// 2:00 on the first Sunday of November.
pub fn new_york(at: At) -> i64 {
    let (year, _, _) = at.date();
    let from = (first_sunday(year, 3) + 7) * DAY + 7 * 3_600_000;
    let to = first_sunday(year, 11) * DAY + 6 * 3_600_000;
    let behind = if at.0 >= from && at.0 < to { 4 } else { 5 };
    (at.0 - behind * 3_600_000).div_euclid(DAY)
}

/// Today's, as a number.
pub fn today() -> i64 {
    new_york(At::now())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_in_new_york_turns_at_its_midnight() {
        let day = |at: &str| key(new_york(At::parse(at).unwrap()));
        assert_eq!(day("2026-01-10T04:59:59Z"), "2026-01-09");
        assert_eq!(day("2026-01-10T05:00:00Z"), "2026-01-10");
        assert_eq!(day("2026-07-10T03:59:59Z"), "2026-07-09");
        assert_eq!(day("2026-07-10T04:00:00Z"), "2026-07-10");
        // Summer time begins on 8 March 2026 and ends on 1 November.
        assert_eq!(day("2026-03-09T04:30:00Z"), "2026-03-09");
        assert_eq!(day("2026-03-08T04:30:00Z"), "2026-03-07");
        assert_eq!(day("2026-11-01T04:30:00Z"), "2026-11-01");
        assert_eq!(day("2026-11-02T04:30:00Z"), "2026-11-01");
    }

    #[test]
    fn only_a_day_there_is_has_a_number() {
        assert_eq!(number("2024-02-29").map(key).as_deref(), Some("2024-02-29"));
        for bad in ["2026-02-29", "2026-04-31", "2026-13-01", "2026-1-01", "2026-01-01 ", "x026-01-01", ""] {
            assert_eq!(number(bad), None, "{bad}");
        }
    }
}
