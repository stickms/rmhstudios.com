//! `lib/rebar-rutabaga/hours.ts`: when the doors are open, in the restaurant's own time (Europe/Stockholm). An
//! instant is milliseconds since the Unix epoch, as `Date#getTime` has it. No dependency: Sweden has kept the EU's
//! summer time since 1996 (UTC+2 from the last Sunday of March to the last Sunday of October, changing at 01:00 UTC),
//! UTC+1 otherwise.
//!
//! Nothing here reaches outside this file, so the script (`browser/shell.rs`) compiles it too.

/// Doors, in minutes after midnight: first and second seating.
pub const DOORS_MIN: [u32; 2] = [17 * 60 + 15, 20 * 60 + 30];
/// Seatings start 15 minutes after the doors.
pub const SEATING_START_MIN: [u32; 2] = [17 * 60 + 30, 20 * 60 + 45];
/// A seating's length at the table, minutes.
pub const SEATING_LENGTH_MIN: u32 = 170;
/// Service days: Wednesday to Saturday (0 is Sunday).
pub const SERVICE_DOW: [u32; 4] = [3, 4, 5, 6];

pub const DAY_MS: i64 = 86_400_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ymd {
    pub y: i32,
    pub m: u32,
    pub d: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Local {
    pub y: i32,
    pub m: u32,
    pub d: u32,
    /// Day of week, 0 Sunday to 6 Saturday.
    pub dow: u32,
    /// Minutes after midnight.
    pub min: u32,
}

impl Local {
    pub fn date(self) -> Ymd {
        Ymd { y: self.y, m: self.m, d: self.d }
    }
}

/// Days since 1970-01-01 of a date of the proleptic Gregorian calendar.
pub fn day_number(a: Ymd) -> i64 {
    let y = i64::from(a.y) - i64::from(a.m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (i64::from(a.m) + 9) % 12;
    let doy = (153 * mp + 2) / 5 + i64::from(a.d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The date of a day number.
pub fn from_day_number(days: i64) -> Ymd {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    Ymd { y: (yoe + era * 400 + i64::from(m <= 2)) as i32, m, d }
}

/// The date `days` after `a`.
pub fn add_days(a: Ymd, days: i64) -> Ymd {
    from_day_number(day_number(a) + days)
}

pub fn day_of_week(a: Ymd) -> u32 {
    (day_number(a) + 4).rem_euclid(7) as u32
}

/// 01:00 UTC on the last Sunday of a month of 31 days.
fn last_sunday_at_one(y: i32, m: u32) -> i64 {
    let last = Ymd { y, m, d: 31 };
    (day_number(last) - i64::from(day_of_week(last))) * DAY_MS + 3_600_000
}

/// Stockholm's offset from UTC at an instant, in minutes.
pub fn offset_min(ms: i64) -> i64 {
    let y = from_day_number(ms.div_euclid(DAY_MS)).y;
    if ms >= last_sunday_at_one(y, 3) && ms < last_sunday_at_one(y, 10) { 120 } else { 60 }
}

/// The wall-clock date and time in Stockholm for an instant.
pub fn stockholm_now(ms: i64) -> Local {
    let local = ms + offset_min(ms) * 60_000;
    let days = local.div_euclid(DAY_MS);
    let date = from_day_number(days);
    Local { y: date.y, m: date.m, d: date.d, dow: day_of_week(date), min: (local.rem_euclid(DAY_MS) / 60_000) as u32 }
}

/// Midsummer Eve: the Friday from 19 to 25 June.
pub fn midsummer_eve(y: i32) -> Ymd {
    (19..=25).map(|d| Ymd { y, m: 6, d }).find(|&a| day_of_week(a) == 5).unwrap_or(Ymd { y, m: 6, d: 19 })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Closure {
    July,
    Midsummer,
    Winter,
}

impl Closure {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::July => "july",
            Self::Midsummer => "midsummer",
            Self::Winter => "winter",
        }
    }
}

/// Why the house is shut on a date for the whole day, or `None` if it is not.
pub fn closure_on(a: Ymd) -> Option<Closure> {
    if a.m == 7 {
        return Some(Closure::July);
    }
    if (a.m == 12 && a.d >= 22) || (a.m == 1 && a.d <= 7) {
        return Some(Closure::Winter);
    }
    // The week of midsummer: Monday to Sunday round the Eve.
    let eve = day_number(midsummer_eve(a.y));
    (eve - 4..=eve + 2).contains(&day_number(a)).then_some(Closure::Midsummer)
}

/// The next date, from `from` inclusive, on which doors open.
pub fn next_service_day(from: Ymd) -> Ymd {
    let mut a = from;
    for _ in 0..400 {
        if SERVICE_DOW.contains(&day_of_week(a)) && closure_on(a).is_none() {
            return a;
        }
        a = add_days(a, 1);
    }
    a
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    /// Before the first doors on a service day.
    Before { doors: u32 },
    /// Doors are open, the seating `seating` (0 or 1) has not begun.
    Doors { seating: u8, start: u32 },
    /// A seating is under way; `next` is the start of the second seating when the first is on.
    Seating { seating: u8, next: Option<u32> },
    /// A service day, all done: the next doors are on `next`.
    Done { next: Ymd, doors: u32 },
    /// Tuesday: the house is open to private dining only.
    Private { next: Ymd, doors: u32 },
    /// Closed for the day (Sunday or Monday), or all day by a closure.
    Closed { reason: Option<Closure>, next: Ymd, doors: u32 },
}

/// The status of the house at an instant.
pub fn status_at(ms: i64) -> Status {
    let l = stockholm_now(ms);
    let today = l.date();
    let next = || next_service_day(add_days(today, 1));
    let [d1, d2] = DOORS_MIN;
    let [s1, s2] = SEATING_START_MIN;
    if let Some(reason) = closure_on(today) {
        return Status::Closed { reason: Some(reason), next: next(), doors: d1 };
    }
    if l.dow == 2 {
        return Status::Private { next: next(), doors: d1 };
    }
    if !SERVICE_DOW.contains(&l.dow) {
        return Status::Closed { reason: None, next: next(), doors: d1 };
    }
    match l.min {
        m if m < d1 => Status::Before { doors: d1 },
        m if m < s1 => Status::Doors { seating: 0, start: s1 },
        m if m < d2 => Status::Seating { seating: 0, next: Some(s2) },
        m if m < s2 => Status::Doors { seating: 1, start: s2 },
        m if m < s2 + SEATING_LENGTH_MIN => Status::Seating { seating: 1, next: None },
        _ => Status::Done { next: next(), doors: d1 },
    }
}

/// "17:15" for minutes after midnight. Latin digits on purpose: a clock face, like the sign on the door.
pub fn clock_text(min: u32) -> String {
    format!("{:02}:{:02}", min / 60, min % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Values the TypeScript gives, across both changes of the clock.
    #[test]
    fn stockholm_as_the_typescript_has_it() {
        let clock = |ms| {
            let l = stockholm_now(ms);
            (l.y, l.m, l.d, l.dow, l.min)
        };
        assert_eq!(clock(1_806_195_540_000), (2027, 3, 28, 0, 119));
        assert_eq!(clock(1_806_195_600_000), (2027, 3, 28, 0, 180));
        assert_eq!(clock(1_792_889_940_000), (2026, 10, 25, 0, 179));
        assert_eq!(clock(1_792_890_000_000), (2026, 10, 25, 0, 120));
        assert_eq!(status_at(1_799_857_200_000), Status::Doors { seating: 0, start: 1050 });
        let next = Ymd { y: 2027, m: 3, d: 31 };
        assert_eq!(status_at(1_806_195_600_000), Status::Closed { reason: None, next, doors: 1035 });
    }
}
