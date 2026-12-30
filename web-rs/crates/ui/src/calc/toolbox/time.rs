//! The date and clock tools (`lib/toolbox/{date-calc,age,duration,timecard,timestamp,countdown,pomodoro}.ts`).
//! A date is its day number: days since 1 January 1970.

const DAY_MS: f64 = 86_400_000.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Date {
    pub year: i64,
    pub month: i64,
    pub day: i64,
}

fn civil_days(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// `Date.UTC` in days: a month or day past its range runs on, and the years 0 to 99 are 1900 to 1999.
fn utc(year: i64, month0: i64, day: i64) -> i64 {
    let year = if (0..=99).contains(&year) { 1900 + year } else { year };
    civil_days(year + month0.div_euclid(12), month0.rem_euclid(12) + 1, 1) + day - 1
}

pub fn from_days(days: i64) -> Date {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    Date { year: yoe + era * 400 + i64::from(month <= 2), month, day: doy - (153 * mp + 2) / 5 + 1 }
}

pub fn days_in_month(year: i64, month: i64) -> i64 {
    from_days(utc(year, month, 0)).day
}

pub fn days(d: Date) -> i64 {
    utc(d.year, d.month - 1, d.day)
}

/// 0 is Sunday.
pub fn weekday(day: i64) -> i64 {
    (day + 4).rem_euclid(7)
}

/// `yyyy-mm-dd`, a date there is.
pub fn parse_date(s: &str) -> Option<Date> {
    let mut parts = s.trim().split('-');
    let mut part = |len: usize| {
        parts.next().filter(|p| p.len() == len && p.bytes().all(|b| b.is_ascii_digit()))?.parse::<i64>().ok()
    };
    let d = Date { year: part(4)?, month: part(2)?, day: part(2)? };
    (parts.next().is_none() && (1..=12).contains(&d.month) && d.day >= 1 && d.day <= days_in_month(d.year, d.month))
        .then_some(d)
}

/// Years, months and days from `a` to `b`.
pub fn calendar_difference(a: Date, b: Date) -> (i64, i64, i64) {
    let (mut years, mut months, mut left) = (b.year - a.year, b.month - a.month, b.day - a.day);
    if left < 0 {
        months -= 1;
        let (year, month) = if b.month == 1 { (b.year - 1, 12) } else { (b.year, b.month - 1) };
        left += days_in_month(year, month);
        if left < 0 {
            left = b.day;
        }
    }
    if months < 0 {
        years -= 1;
        months += 12;
    }
    (years, months, left)
}

/// Monday to Friday from day `start` up to, not with, day `end`.
pub fn business_days(start: i64, end: i64) -> i64 {
    let weeks = (end - start).div_euclid(7);
    let rest = (start + weeks * 7..end).filter(|&n| !matches!(weekday(n), 0 | 6)).count();
    weeks * 5 + rest as i64
}

pub struct Difference {
    pub days: i64,
    pub weeks: i64,
    pub rest: i64,
    pub calendar: (i64, i64, i64),
    pub business: i64,
}

pub fn difference(start: Date, end: Date, inclusive: bool) -> Difference {
    let forward = days(end) >= days(start);
    let (a, b) = if forward { (start, end) } else { (end, start) };
    let to = days(b) + i64::from(inclusive);
    let span = to - days(a);
    let sign = if forward { 1 } else { -1 };
    Difference {
        days: sign * span,
        weeks: span.div_euclid(7),
        rest: span % 7,
        calendar: calendar_difference(a, from_days(to)),
        business: sign * business_days(days(a), to),
    }
}

/// Past this there is no date in the browser either.
const FAR: i64 = 100_000_000;

/// Month ends are kept: 31 January and a month is the end of February.
pub fn add(d: Date, years: i64, months: i64, weeks: i64, more: i64) -> Option<Date> {
    let total = d.year.checked_mul(12)?.checked_add(d.month - 1)?;
    let total = total.checked_add(years.checked_mul(12)?)?.checked_add(months)?;
    let (year, month) = (total.div_euclid(12), total.rem_euclid(12) + 1);
    if year.abs() > 275_000 {
        return None;
    }
    let day = d.day.min(days_in_month(year, month));
    let day = days(Date { year, month, day }).checked_add(weeks.checked_mul(7)?)?.checked_add(more)?;
    (day.abs() <= FAR).then(|| from_days(day))
}

pub fn add_business_days(d: Date, n: i64) -> Date {
    let (mut day, mut left) = (days(d), n.unsigned_abs());
    let step = if n >= 0 { 1 } else { -1 };
    while left > 0 {
        day += step;
        if !matches!(weekday(day), 0 | 6) {
            left -= 1;
        }
    }
    from_days(day)
}

pub struct Age {
    pub years: i64,
    pub months: i64,
    pub days: i64,
    pub total_days: i64,
    pub total_weeks: i64,
    pub total_months: i64,
    pub born_weekday: i64,
}

pub fn age_on(birth: Date, on: Date) -> Option<Age> {
    let total = days(on) - days(birth);
    if total < 0 {
        return None;
    }
    let (years, months, left) = calendar_difference(birth, on);
    Some(Age {
        years,
        months,
        days: left,
        total_days: total,
        total_weeks: total / 7,
        total_months: years * 12 + months,
        born_weekday: weekday(days(birth)),
    })
}

fn birthday_in(birth: Date, year: i64) -> Date {
    if birth.month == 2 && birth.day == 29 && days_in_month(year, 2) < 29 {
        Date { year, month: 3, day: 1 }
    } else {
        Date { year, ..birth }
    }
}

/// The date, the days until it and the age then.
pub fn next_birthday(birth: Date, from: Date) -> (Date, i64, i64) {
    let mut date = birthday_in(birth, from.year);
    if days(date) < days(from) {
        date = birthday_in(birth, from.year + 1);
    }
    (date, days(date) - days(from), date.year - birth.year)
}

/// Years, months, weeks, days, hours, minutes, seconds.
pub type Parts = [f64; 7];

pub const SECONDS: [f64; 7] = [31_556_952.0, 2_629_746.0, 604_800.0, 86_400.0, 3_600.0, 60.0, 1.0];

/// `P1Y2M3W4DT5H6M7S`, with decimals by point or comma.
pub fn parse_duration(input: &str) -> Option<Parts> {
    let text = input.trim().to_ascii_uppercase();
    let mut rest = text.strip_prefix('P')?;
    if rest.is_empty() || text.ends_with('T') {
        return None;
    }
    let mut parts = [0.0; 7];
    // The designators that may still come, and where each goes.
    let mut left: &[(u8, usize)] = &[(b'Y', 0), (b'M', 1), (b'W', 2), (b'D', 3)];
    let mut timed = false;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix('T') {
            if timed {
                return None;
            }
            (rest, timed, left) = (after, true, &[(b'H', 4), (b'M', 5), (b'S', 6)]);
            continue;
        }
        let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
        let whole = digits(rest);
        let mut end = whole;
        if whole > 0 && matches!(rest.as_bytes().get(end), Some(b'.' | b',')) {
            let fraction = digits(&rest[end + 1..]);
            if fraction > 0 {
                end += 1 + fraction;
            }
        }
        if whole == 0 {
            return None;
        }
        let designator = *rest.as_bytes().get(end)?;
        let at = left.iter().position(|(d, _)| *d == designator)?;
        parts[left[at].1] = number(&rest[..end].replace(',', "."))?;
        left = &left[at + 1..];
        rest = &rest[end + 1..];
    }
    Some(parts)
}

/// The browser reads numbers itself: Rust's float parsing is weight in its file.
fn number(text: &str) -> Option<f64> {
    #[cfg(feature = "hydrate")]
    return Some(js_sys::Number::from(wasm_bindgen::JsValue::from_str(text)).value_of());
    #[cfg(not(feature = "hydrate"))]
    text.parse().ok()
}

pub fn total_seconds(p: &Parts) -> f64 {
    p.iter().zip(SECONDS).map(|(n, s)| n * s).sum()
}

/// Days, hours, minutes and seconds. The seconds are whole thousandths.
pub fn from_seconds(total: f64) -> Parts {
    let mut rest = total.max(0.0);
    let mut parts = [0.0; 7];
    for at in 3..6 {
        parts[at] = (rest / SECONDS[at]).floor();
        rest -= parts[at] * SECONDS[at];
    }
    parts[6] = super::money::round(rest * 1000.0) / 1000.0;
    parts
}

/// Minutes since midnight of `h:mm`.
pub fn parse_time(s: &str) -> Option<u32> {
    let (h, m) = s.trim().split_once(':')?;
    let digits = |p: &str, least: usize| {
        (p.len() >= least && p.len() <= 2 && p.bytes().all(|b| b.is_ascii_digit())).then(|| p.parse::<u32>().ok())?
    };
    let (h, m) = (digits(h, 1)?, digits(m, 2)?);
    (h <= 23 && m <= 59).then_some(h * 60 + m)
}

/// Minutes worked. An end before the start ran past midnight.
pub fn shift_minutes(start: &str, end: &str, pause: f64) -> Option<f64> {
    let (start, end) = (parse_time(start)?, parse_time(end)?);
    let span = if end >= start { end - start } else { end + 24 * 60 - start };
    let pause = if pause.is_nan() { 0.0 } else { pause.max(0.0) };
    Some((f64::from(span) - pause).max(0.0))
}

pub struct Timecard {
    pub total: f64,
    pub regular: f64,
    pub overtime: f64,
    pub pay: f64,
}

pub fn timecard(minutes: &[Option<f64>], rate: f64, overtime_after: f64, multiplier: f64) -> Timecard {
    let total: f64 = minutes.iter().map(|m| m.unwrap_or(0.0)).sum();
    let limit = if overtime_after > 0.0 { overtime_after * 60.0 } else { f64::INFINITY };
    let regular = total.min(limit);
    let overtime = (total - limit).max(0.0);
    let pay = (regular / 60.0) * rate + (overtime / 60.0) * rate * multiplier;
    Timecard { total, regular, overtime, pay }
}

/// `h:mm`.
pub fn hours(minutes: f64) -> String {
    [&((minutes / 60.0).floor() as i64).to_string(), ":", &two(super::money::round(minutes % 60.0) as u64)].concat()
}

pub fn two(n: u64) -> String {
    let text = n.to_string();
    if text.len() < 2 { ["0", &text].concat() } else { text }
}

/// The unit a bare number of seconds is in, by how long it is: the power of ten it is in per millisecond.
pub fn guess_unit(digits: &str) -> usize {
    let n = digits.trim_start_matches(['-', '+']).split('.').next().unwrap_or_default().len();
    match n {
        0..=11 => 0,
        12..=14 => 1,
        15..=17 => 2,
        _ => 3,
    }
}

/// How many of each unit make a millisecond.
pub const PER_MS: [f64; 4] = [1e-3, 1.0, 1e3, 1e6];

pub const MAX_MS: f64 = 8.64e15;

/// `[-+]?\d+(\.\d+)?`.
pub fn is_number(s: &str) -> bool {
    let s = s.strip_prefix(['-', '+']).unwrap_or(s);
    let digits = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    match s.split_once('.') {
        Some((whole, part)) => digits(whole) && digits(part),
        None => digits(s),
    }
}

/// The day of the year (UTC) of an instant, and its ISO week with the year that week is of.
pub fn year_and_week(ms: f64) -> (i64, i64, i64) {
    let day = (ms / DAY_MS).floor() as i64;
    let of_year = day - utc(from_days(day).year, 0, 1) + 1;
    let iso = (day + 3).rem_euclid(7) + 1;
    let thursday = day + 4 - iso;
    let year = from_days(thursday).year;
    (of_year, year, (thursday - utc(year, 0, 1)) / 7 + 1)
}

/// The largest unit the time between two instants has one of, and how many: an index of year, month, week, day, hour,
/// minute, second.
pub fn relative(ms: f64, now: f64) -> (f64, usize) {
    const UNITS: [f64; 7] =
        [365.2425 * DAY_MS, 30.436875 * DAY_MS, 7.0 * DAY_MS, DAY_MS, 3_600_000.0, 60_000.0, 1000.0];
    let diff = ms - now;
    UNITS.iter().position(|unit| diff.abs() >= *unit).map_or((0.0, 6), |at| ((diff / UNITS[at]).trunc(), at))
}

/// Days, hours, minutes and seconds left, or gone by.
pub fn remaining(target: f64, now: f64) -> (bool, [u64; 4]) {
    let total = ((target - now).abs() / 1000.0).floor() as u64;
    (target - now <= 0.0, [total / 86_400, total % 86_400 / 3600, total % 3600 / 60, total % 60])
}

/// `mm:ss.t`, with hours when there are any.
pub fn stopwatch(ms: f64) -> String {
    let ms = ms.max(0.0) as u64;
    [&minutes_seconds(ms / 1000), ".", &(ms / 100 % 10).to_string()].concat()
}

/// `mm:ss`, a part of a second counting as one.
pub fn clock(ms: f64) -> String {
    minutes_seconds((ms / 1000.0).ceil().max(0.0) as u64)
}

pub fn minutes_seconds(total: u64) -> String {
    let (h, m, s) = (total / 3600, total / 60 % 60, total % 60);
    let tail = [&two(m), ":", &two(s)].concat();
    if h > 0 { [&h.to_string(), ":", &tail].concat() } else { tail }
}

/// 0 focus, 1 short break, 2 long break.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Pomodoro {
    pub phase: usize,
    pub completed: u32,
    pub total: u32,
}

pub fn next_block(state: Pomodoro, rounds: u32) -> Pomodoro {
    if state.phase != 0 {
        return Pomodoro { phase: 0, completed: if state.phase == 2 { 0 } else { state.completed }, ..state };
    }
    let completed = state.completed + 1;
    Pomodoro { phase: if completed >= rounds.max(1) { 2 } else { 1 }, completed, total: state.total + 1 }
}
