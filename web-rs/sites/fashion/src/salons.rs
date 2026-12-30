//! The three salons' hours (`lib/fashion/salons.ts`), for the server's first drawing and the script's clocks.

// The server draws from the table alone; the rules are the script's (and the tests').
#![cfg_attr(feature = "ssr", allow(dead_code))]

#[cfg(feature = "ssr")]
pub struct Salon {
    pub id: &'static str,
    /// The IANA zone it keeps.
    pub zone: &'static str,
    /// Days it opens, 0 = Sunday.
    pub days: &'static [u32],
    /// Opening and closing time in whole hours.
    pub open: u32,
    pub close: u32,
}

#[cfg(feature = "ssr")]
pub const SALONS: [Salon; 3] = [
    Salon { id: "galerie", zone: "Europe/Paris", days: &[2, 3, 4, 5, 6], open: 10, close: 19 },
    Salon { id: "trianon", zone: "Europe/Stockholm", days: &[3, 4, 5, 6, 0], open: 11, close: 18 },
    Salon { id: "orangerie", zone: "Europe/London", days: &[1, 2, 3, 4, 5, 6], open: 9, close: 20 },
];

#[derive(Debug, PartialEq)]
pub enum Status {
    Open { closes_at: u32 },
    Closed { opens_day: u32, opens_at: u32, days_ahead: u32 },
}

/// Whether a salon opening on `days` from `open` to `close` is open at `day` and `minutes` of its own wall clock, and if
/// not, when it next opens.
pub fn status(days: &[u32], open: u32, close: u32, day: u32, minutes: u32) -> Status {
    if days.contains(&day) && minutes >= open * 60 && minutes < close * 60 {
        return Status::Open { closes_at: close };
    }
    for ahead in 0..=7 {
        let d = (day + ahead) % 7;
        // Not a day it opens, or today's opening has gone.
        if !days.contains(&d) || (ahead == 0 && minutes >= open * 60) {
            continue;
        }
        return Status::Closed { opens_day: d, opens_at: open, days_ahead: ahead };
    }
    Status::Closed { opens_day: days.first().copied().unwrap_or(0), opens_at: open, days_ahead: 7 }
}

/// Whether a salon opening on `days` opens on a date given as `YYYY-MM-DD` (the value of a date input).
pub fn opens_on_date(days: &[u32], ymd: &str) -> bool {
    let bytes = ymd.as_bytes();
    let shaped = bytes.len() == 10
        && bytes.iter().enumerate().all(|(i, b)| if i == 4 || i == 7 { *b == b'-' } else { b.is_ascii_digit() });
    if !shaped {
        return false;
    }
    let number = |from: usize, to: usize| ymd.get(from..to).and_then(|n| n.parse::<i64>().ok()).unwrap_or(0);
    days.contains(&weekday(number(0, 4), number(5, 7), number(8, 10)))
}

/// `new Date(Date.UTC(year, month - 1, date)).getUTCDay()`, months and dates past their ends rolling over as there.
fn weekday(year: i64, month: i64, date: i64) -> u32 {
    // `Date.UTC` reads the years 0 to 99 as 1900 to 1999.
    let year = if year < 100 { year + 1900 } else { year };
    let year = year + (month - 1).div_euclid(12);
    let month = (month - 1).rem_euclid(12) + 1;
    // Days from 1970-01-01 (a Thursday) to the first of the month.
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let first = era * 146_097 + doe - 719_468;
    (first + date - 1 + 4).rem_euclid(7) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_salon_is_open_or_says_when_it_next_is() {
        let paris: &[u32] = &[2, 3, 4, 5, 6];
        assert_eq!(status(paris, 10, 19, 2, 600), Status::Open { closes_at: 19 });
        assert_eq!(status(paris, 10, 19, 2, 599), Status::Closed { opens_day: 2, opens_at: 10, days_ahead: 0 });
        assert_eq!(status(paris, 10, 19, 6, 1140), Status::Closed { opens_day: 2, opens_at: 10, days_ahead: 3 });
    }

    #[test]
    fn a_date_is_checked_against_the_days() {
        // 30 December 2026 is a Wednesday, 3 January 2027 a Sunday.
        assert!(opens_on_date(&[3], "2026-12-30"));
        assert!(opens_on_date(&[0], "2027-01-03"));
        assert!(!opens_on_date(&[1, 2, 3, 4, 5, 6], "2027-01-03"));
        assert!(!opens_on_date(&[3], "30/12/2026"));
    }
}
