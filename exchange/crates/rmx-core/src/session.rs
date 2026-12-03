//! Market hours in America/New_York, computed from US DST rules (no tz database, no IO).
//!
//! Stocks: Monday–Friday 09:30–16:00 local, no holidays (v1). Crypto: always open; its "session day"
//! (used only to expire `Day` orders) ends at local midnight.
//!
//! shortcut: hard-codes the post-2007 US DST rule (second Sunday of March 02:00 to first Sunday of
//! November 02:00); switch to a tz database if the rule changes or holidays are added.

use crate::instruments::Kind;
use crate::Ts;

const MIN: i64 = 60_000;
const HOUR: i64 = 60 * MIN;
const DAY: i64 = 24 * HOUR;
const OPEN_MIN: i64 = 9 * 60 + 30;
const CLOSE_MIN: i64 = 16 * 60;

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant's algorithm).
pub(crate) fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Year of a day count since the epoch.
fn year_of(days: i64) -> i64 {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    yoe + era * 400 + i64::from(m <= 2)
}

/// 0 = Sunday … 6 = Saturday.
fn weekday(days: i64) -> i64 {
    (days + 4).rem_euclid(7)
}

/// Day number of the `n`th (1-based) Sunday of month `m` in year `y`.
fn nth_sunday(y: i64, m: i64, n: i64) -> i64 {
    let first = days_from_civil(y, m, 1);
    first + (7 - weekday(first)) % 7 + 7 * (n - 1)
}

/// UTC offset of New York at instant `t`, in ms (-4h in DST, -5h otherwise).
fn ny_offset(t: Ts) -> i64 {
    let y = year_of(t.div_euclid(DAY));
    // 02:00 EST = 07:00 UTC; 02:00 EDT = 06:00 UTC.
    let start = nth_sunday(y, 3, 2) * DAY + 7 * HOUR;
    let end = nth_sunday(y, 11, 1) * DAY + 6 * HOUR;
    if (start..end).contains(&t) {
        -4 * HOUR
    } else {
        -5 * HOUR
    }
}

/// UTC instant of local New York wall time `minute` (minutes after midnight) on local day `day`.
/// Exact for every wall time used here (none falls in the 02:00–03:00 gap or overlap).
fn ny_local_to_utc(day: i64, minute: i64) -> Ts {
    let naive = day * DAY + minute * MIN;
    // Guess with the offset at the naive instant, then correct once.
    let guess = naive - ny_offset(naive);
    naive - ny_offset(guess)
}

/// Whether a market of `kind` matches orders at instant `t`.
pub fn is_open(kind: Kind, t: Ts) -> bool {
    match kind {
        Kind::Crypto => true,
        Kind::Stock => {
            let local = t + ny_offset(t);
            let day = local.div_euclid(DAY);
            let minute = local.rem_euclid(DAY) / MIN;
            (1..=5).contains(&weekday(day)) && (OPEN_MIN..CLOSE_MIN).contains(&minute)
        }
    }
}

/// The next instant strictly after `t` at which a stock market opens or closes, and whether it is
/// open after that instant. For crypto: the next local midnight (a session-day boundary; the market
/// stays open).
pub fn next_change(kind: Kind, t: Ts) -> (Ts, bool) {
    let local_day = (t + ny_offset(t)).div_euclid(DAY);
    match kind {
        Kind::Crypto => {
            for d in local_day..local_day + 3 {
                let m = ny_local_to_utc(d, 0);
                if m > t {
                    return (m, true);
                }
            }
            unreachable!("a local midnight occurs within three days")
        }
        Kind::Stock => {
            for d in local_day..local_day + 8 {
                if !(1..=5).contains(&weekday(d)) {
                    continue;
                }
                let open = ny_local_to_utc(d, OPEN_MIN);
                if open > t {
                    return (open, true);
                }
                let close = ny_local_to_utc(d, CLOSE_MIN);
                if close > t {
                    return (close, false);
                }
            }
            unreachable!("a weekday occurs within eight days")
        }
    }
}

/// UTC day number of `t` (used for 30-day volume buckets).
pub(crate) fn utc_day(t: Ts) -> i64 {
    t.div_euclid(DAY)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(y: i64, mo: i64, d: i64, h: i64, mi: i64) -> Ts {
        days_from_civil(y, mo, d) * DAY + h * HOUR + mi * MIN
    }

    #[test]
    fn civil_round_trip() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2026, 12, 3), 20_790);
        assert_eq!(year_of(20_790), 2026);
        assert_eq!(weekday(days_from_civil(2026, 12, 3)), 4); // Thursday
    }

    #[test]
    fn dst_boundaries_2026() {
        // DST 2026: starts Sun 8 Mar 07:00 UTC, ends Sun 1 Nov 06:00 UTC.
        assert_eq!(ny_offset(utc(2026, 3, 8, 6, 59)), -5 * HOUR);
        assert_eq!(ny_offset(utc(2026, 3, 8, 7, 0)), -4 * HOUR);
        assert_eq!(ny_offset(utc(2026, 11, 1, 5, 59)), -4 * HOUR);
        assert_eq!(ny_offset(utc(2026, 11, 1, 6, 0)), -5 * HOUR);
    }

    #[test]
    fn stock_hours_winter_and_summer() {
        // Thu 3 Dec 2026 (EST): open 14:30 UTC, close 21:00 UTC.
        assert!(!is_open(Kind::Stock, utc(2026, 12, 3, 14, 29)));
        assert!(is_open(Kind::Stock, utc(2026, 12, 3, 14, 30)));
        assert!(is_open(Kind::Stock, utc(2026, 12, 3, 20, 59)));
        assert!(!is_open(Kind::Stock, utc(2026, 12, 3, 21, 0)));
        // Wed 1 Jul 2026 (EDT): open 13:30 UTC.
        assert!(is_open(Kind::Stock, utc(2026, 7, 1, 13, 30)));
        assert!(!is_open(Kind::Stock, utc(2026, 7, 1, 20, 0)));
        // Saturday.
        assert!(!is_open(Kind::Stock, utc(2026, 12, 5, 16, 0)));
        assert!(is_open(Kind::Crypto, utc(2026, 12, 5, 16, 0)));
    }

    #[test]
    fn next_change_walks_weekends_and_dst() {
        // Friday after close -> Monday open.
        let fri = utc(2026, 12, 4, 22, 0);
        assert_eq!(
            next_change(Kind::Stock, fri),
            (utc(2026, 12, 7, 14, 30), true)
        );
        // During session -> close.
        assert_eq!(
            next_change(Kind::Stock, utc(2026, 12, 3, 15, 0)),
            (utc(2026, 12, 3, 21, 0), false)
        );
        // Exactly at open -> that day's close.
        assert_eq!(
            next_change(Kind::Stock, utc(2026, 12, 3, 14, 30)),
            (utc(2026, 12, 3, 21, 0), false)
        );
        // Friday 6 Mar 2026 after close (EST) -> Monday 9 Mar open in EDT (13:30 UTC).
        assert_eq!(
            next_change(Kind::Stock, utc(2026, 3, 6, 22, 0)),
            (utc(2026, 3, 9, 13, 30), true)
        );
        // Crypto: next NY midnight (05:00 UTC in winter).
        assert_eq!(
            next_change(Kind::Crypto, utc(2026, 12, 3, 15, 0)),
            (utc(2026, 12, 4, 5, 0), true)
        );
        assert_eq!(
            next_change(Kind::Crypto, utc(2026, 12, 4, 5, 0)),
            (utc(2026, 12, 5, 5, 0), true)
        );
    }
}
