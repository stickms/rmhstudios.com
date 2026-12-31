//! The few clock layouts Go's `time.Format` is asked for, all in UTC.

use std::time::{SystemTime, UNIX_EPOCH};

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
const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/// Unix milliseconds by the machine's clock.
pub fn unix_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

#[derive(Clone, Copy, Debug)]
pub struct Civil {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub milli: u32,
}

/// Days since 1970-01-01 of a date; a month outside 1..=12 and a day outside the month carry, as Go's `time.Date`.
pub fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = year + (month - 1).div_euclid(12);
    let month = (month - 1).rem_euclid(12) + 1;
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468 + day - 1
}

pub fn date_ms(year: i64, month: i64, day: i64) -> i64 {
    days_from_civil(year, month, day) * 86_400_000
}

pub fn civil(ms: i64) -> Civil {
    let days = ms.div_euclid(86_400_000);
    let rem = ms.rem_euclid(86_400_000) as u32;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    Civil {
        year: yoe + era * 400 + i64::from(month <= 2),
        month,
        day,
        hour: rem / 3_600_000,
        minute: rem / 60_000 % 60,
        second: rem / 1000 % 60,
        milli: rem % 1000,
    }
}

/// 0 is Sunday.
pub fn weekday(ms: i64) -> u32 {
    (ms.div_euclid(86_400_000) + 4).rem_euclid(7) as u32
}

pub fn year_day(ms: i64) -> i64 {
    let c = civil(ms);
    ms.div_euclid(86_400_000) - days_from_civil(c.year, 1, 1) + 1
}

/// Go's layout language, for the tokens this service uses. Anything else is copied.
pub fn format(ms: i64, layout: &str) -> String {
    use std::fmt::Write;
    let c = civil(ms);
    let month = MONTHS[(c.month - 1) as usize];
    let day_name = DAYS[weekday(ms) as usize];
    let mut out = String::with_capacity(layout.len() + 8);
    let mut rest = layout;
    while !rest.is_empty() {
        let (token, value): (&str, Option<String>) = if rest.starts_with("January") {
            ("January", Some(month.to_string()))
        } else if rest.starts_with("Jan") {
            ("Jan", Some(month[..3].to_string()))
        } else if rest.starts_with("Mon") {
            ("Mon", Some(day_name[..3].to_string()))
        } else if rest.starts_with("2006") {
            ("2006", Some(format!("{:04}", c.year)))
        } else if rest.starts_with("15") {
            ("15", Some(format!("{:02}", c.hour)))
        } else if rest.starts_with(".000") {
            (".000", Some(format!(".{:03}", c.milli)))
        } else if rest.starts_with("Z07:00") {
            ("Z07:00", Some("Z".to_string()))
        } else if rest.starts_with("-0700") {
            ("-0700", Some("+0000".to_string()))
        } else if rest.starts_with("01") {
            ("01", Some(format!("{:02}", c.month)))
        } else if rest.starts_with("02") {
            ("02", Some(format!("{:02}", c.day)))
        } else if rest.starts_with("04") {
            ("04", Some(format!("{:02}", c.minute)))
        } else if rest.starts_with("05") {
            ("05", Some(format!("{:02}", c.second)))
        } else if rest.starts_with('2') {
            ("2", Some(c.day.to_string()))
        } else {
            ("", None)
        };
        match value {
            Some(v) => {
                let _ = out.write_str(&v);
                rest = &rest[token.len()..];
            }
            None => {
                let ch = rest.chars().next().unwrap_or(' ');
                out.push(ch);
                rest = &rest[ch.len_utf8()..];
            }
        }
    }
    out
}

pub const ISO_MILLIS: &str = "2006-01-02T15:04:05.000Z07:00";
pub const RFC3339: &str = "2006-01-02T15:04:05Z07:00";
pub const RFC1123Z: &str = "Mon, 02 Jan 2006 15:04:05 -0700";
/// `http.TimeFormat`.
pub const HTTP_TIME: &str = "Mon, 02 Jan 2006 15:04:05 GMT";

pub fn iso(ms: i64) -> String {
    format(ms, ISO_MILLIS)
}

fn number(text: &str, len: usize) -> Option<i64> {
    (text.len() == len && text.bytes().all(|b| b.is_ascii_digit())).then(|| text.parse().ok()).flatten()
}

/// `time.Parse("2006-01", text)`: the first instant of that month.
pub fn parse_month(text: &str) -> Option<i64> {
    let (y, m) = text.split_once('-')?;
    let year = number(y, 4)?;
    let month = number(m, 2)?;
    (1..=12).contains(&month).then(|| date_ms(year, month, 1))
}

/// `2006-01-02T15:04:05.000Z`, as this service writes it.
pub fn parse_iso_millis(text: &str) -> Option<i64> {
    let (date, time) = text.strip_suffix('Z')?.split_once('T')?;
    let day = parse_day(date)?;
    let (clock, milli) = time.split_once('.')?;
    let mut parts = clock.split(':');
    let h = number(parts.next()?, 2)?;
    let m = number(parts.next()?, 2)?;
    let s = number(parts.next()?, 2)?;
    let milli = number(milli, 3)?;
    (parts.next().is_none() && h < 24 && m < 60 && s < 60).then(|| day + h * 3_600_000 + m * 60_000 + s * 1000 + milli)
}

/// `2006-01-02`.
pub fn parse_day(text: &str) -> Option<i64> {
    let mut parts = text.split('-');
    let y = number(parts.next()?, 4)?;
    let m = number(parts.next()?, 2)?;
    let d = number(parts.next()?, 2)?;
    if parts.next().is_some() || !(1..=12).contains(&m) || d < 1 {
        return None;
    }
    let ms = date_ms(y, m, d);
    (civil(ms).day == d as u32).then_some(ms)
}

/// An HTTP date in any of the three forms `http.ParseTime` takes.
pub fn parse_http_time(text: &str) -> Option<i64> {
    let month = |name: &str| MONTHS.iter().position(|m| &m[..3] == name).map(|i| i as i64 + 1);
    let fields: Vec<&str> = text.split([' ', ',', '-']).filter(|f| !f.is_empty()).collect();
    // "Mon, 02 Jan 2006 15:04:05 GMT", "Monday, 02-Jan-06 15:04:05 GMT", "Mon Jan  2 15:04:05 2006".
    let (d, m, y, clock) = match fields.as_slice() {
        [_, d, m, y, clock, "GMT"] if m.len() == 3 => {
            let mut y: i64 = y.parse().ok()?;
            if y < 100 {
                y += if y >= 69 { 1900 } else { 2000 };
            }
            (d.parse::<i64>().ok()?, month(m)?, y, *clock)
        }
        [_, m, d, clock, y] => (d.parse::<i64>().ok()?, month(m)?, y.parse().ok()?, *clock),
        _ => return None,
    };
    let mut parts = clock.split(':');
    let h: i64 = parts.next()?.parse().ok()?;
    let min: i64 = parts.next()?.parse().ok()?;
    let s: i64 = parts.next()?.parse().ok()?;
    ((1..=31).contains(&d) && h < 24 && min < 60 && s < 60)
        .then(|| date_ms(y, m, d) + h * 3_600_000 + min * 60_000 + s * 1000)
}
