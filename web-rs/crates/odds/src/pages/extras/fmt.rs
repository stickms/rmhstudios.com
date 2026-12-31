//! `lib/sohumtracker/config.ts` and `dates.ts`, for the server's drawing and the browser's counters. All in English,
//! as React writes them.
#![allow(dead_code)] // The browser uses a few of these.

use site_ui::dates::Moment;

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
const WEEKDAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const DAY_MS: i64 = 86_400_000;

/// `4h 12m` / `38m` / `—`.
pub fn duration(seconds: f64) -> String {
    if !seconds.is_finite() || seconds <= 0.0 {
        return "—".into();
    }
    let total = seconds as u64;
    let (hours, minutes) = (total / 3600, total % 3600 / 60);
    match (hours, minutes) {
        (0, 0) => format!("{total}s"),
        (0, m) => format!("{m}m"),
        (h, 0) => format!("{h}h"),
        (h, m) => format!("{h}h {m}m"),
    }
}

/// `603d 6h`, past two days.
pub fn span(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 172_800.0 {
        return duration(seconds);
    }
    let total = seconds as u64;
    let (days, hours) = (total / 86_400, total % 86_400 / 3600);
    let days = count(days as f64);
    if hours > 0 { format!("{days}d {hours}h") } else { format!("{days}d") }
}

/// `4:12:07`.
pub fn clock(seconds: f64) -> String {
    let total = seconds.max(0.0) as u64;
    let (h, m, s) = (total / 3600, total % 3600 / 60, total % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// `2h ago` / `just now`.
pub fn ago(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 45.0 {
        return "just now".into();
    }
    let minutes = seconds as u64 / 60;
    let hours = minutes / 60;
    match (minutes, hours, hours / 24) {
        (m, ..) if m < 60 => format!("{m}m ago"),
        (_, h, _) if h < 24 => format!("{h}h ago"),
        (_, _, 1) => "yesterday".into(),
        (_, _, d) => format!("{d}d ago"),
    }
}

/// `1,284`.
pub fn count(value: f64) -> String {
    let digits = (value.max(0.0).round() as u64).to_string();
    let mut out = String::with_capacity(digits.len() + 4);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `02:45` from a fractional hour.
pub fn hour_of_day(hour: f64) -> String {
    let wrapped = hour.rem_euclid(24.0);
    let hours = wrapped.floor();
    let minutes = ((wrapped - hours) * 60.0).round() as u32;
    let carry = u32::from(minutes == 60);
    format!("{:02}:{:02}", (hours as u32 + carry) % 24, if carry == 1 { 0 } else { minutes })
}

/// The days since 1970 of a `YYYY-MM-DD` key.
pub fn day_number(key: &str) -> Option<i64> {
    Moment::read(&[key, "T00:00:00Z"].concat()).map(|m| m.ms().div_euclid(DAY_MS))
}

pub fn day_key(number: i64) -> String {
    let mut iso = Moment::from_ms(number * DAY_MS).iso();
    iso.truncate(10);
    iso
}

/// 0 is Monday.
pub fn monday_index(number: i64) -> usize {
    (number + 3).rem_euclid(7) as usize
}

pub fn iso_week_key(key: &str) -> Option<String> {
    let day = day_number(key)?;
    let thursday = day + 3 - monday_index(day) as i64;
    let year: i64 = day_key(thursday).get(..4)?.parse().ok()?;
    let jan4 = day_number(&format!("{year:04}-01-04"))?;
    let week = (thursday - (jan4 - monday_index(jan4) as i64)) / 7 + 1;
    Some(format!("{year:04}-W{week:02}"))
}

fn week_start(week_key: &str) -> Option<i64> {
    let (year, week) = week_key.split_once("-W")?;
    let jan4 = day_number(&format!("{year}-01-04"))?;
    Some(jan4 - monday_index(jan4) as i64 + (week.parse::<i64>().ok()? - 1) * 7)
}

fn month_and_day(key: &str) -> Option<(usize, u32)> {
    let month: usize = key.get(5..7)?.parse().ok()?;
    let day: u32 = key.get(8..10).unwrap_or("1").parse().ok()?;
    (1..=12).contains(&month).then_some((month - 1, day))
}

/// `Tuesday, August 11`.
pub fn day_long(key: &str) -> String {
    match (day_number(key), month_and_day(key)) {
        (Some(n), Some((m, d))) => format!("{}, {} {d}", WEEKDAYS[monday_index(n)], MONTHS[m]),
        _ => key.into(),
    }
}

/// `Aug 11`.
pub fn day_short(key: &str) -> String {
    match month_and_day(key) {
        Some((m, d)) => format!("{} {d}", &MONTHS[m][..3]),
        None => key.into(),
    }
}

/// `August 2026`.
pub fn month_long(key: &str) -> String {
    match (month_and_day(key), key.get(..4)) {
        (Some((m, _)), Some(year)) => format!("{} {year}", MONTHS[m]),
        _ => key.into(),
    }
}

/// `Aug 10 – Aug 16`.
pub fn week_range(week_key: &str) -> String {
    match week_start(week_key) {
        Some(monday) => format!("{} – {}", day_short(&day_key(monday)), day_short(&day_key(monday + 6))),
        None => week_key.into(),
    }
}

/// `2026-12` and 1 is `2027-01`.
pub fn shift_month(key: &str, by: i32) -> String {
    let year: i32 = key.get(..4).and_then(|y| y.parse().ok()).unwrap_or(1970);
    let month: i32 = key.get(5..7).and_then(|m| m.parse().ok()).unwrap_or(1);
    let all = year * 12 + month - 1 + by;
    format!("{:04}-{:02}", all.div_euclid(12), all.rem_euclid(12) + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    // The numbers are what `config.ts`, `dates.ts` and `analytics.ts` answer.
    #[test]
    fn as_the_typescript_writes_them() {
        assert_eq!([0.0, 45.0, 90.0, 3600.0, 3725.0, 90000.0].map(duration), ["—", "45s", "1m", "1h", "1h 2m", "25h"]);
        assert_eq!([200_000.0, 3_703_701.0].map(span), ["2d 7h", "42d 20h"]);
        assert_eq!([5.0, 3725.0].map(clock), ["0:05", "1:02:05"]);
        assert_eq!(
            [10.0, 120.0, 7200.0, 90000.0, 200_000.0].map(ago),
            ["just now", "2m ago", "2h ago", "yesterday", "2d ago"]
        );
        assert_eq!(count(1_234_567.5), "1,234,568");
        assert_eq!([2.75, 23.999, -1.0].map(hour_of_day), ["02:45", "00:00", "23:00"]);
    }

    #[test]
    fn dates_as_the_typescript_writes_them() {
        let weeks = ["2026-01-01", "2027-01-01", "2026-12-31", "2024-12-30"].map(|k| iso_week_key(k).unwrap());
        assert_eq!(weeks, ["2026-W01", "2026-W53", "2026-W53", "2025-W01"]);
        assert_eq!(day_long("2026-12-31"), "Thursday, December 31");
        assert_eq!(day_short("2026-08-11"), "Aug 11");
        assert_eq!(month_long("2026-08"), "August 2026");
        assert_eq!(week_range("2026-W33"), "Aug 10 – Aug 16");
        assert_eq!(monday_index(day_number("2026-12-31").unwrap()), 3);
        assert_eq!(shift_month("2026-12", 1), "2027-01");
    }
}
