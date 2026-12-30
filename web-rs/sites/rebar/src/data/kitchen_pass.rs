//! `lib/rebar-rutabaga/kitchen-pass.ts`: which docket is on the pass, read in Stockholm time, and how far each supplier
//! is as the crow flies. It stands alone (no crate paths), so the script reads the same file.

use std::f64::consts::PI;

/// Minutes after the guest sits down that each course leaves the pass.
pub const LEAVES_PASS_MIN: [i64; 9] = [12, 24, 41, 62, 80, 98, 118, 140, 158];
pub const SEATING_MIN: i64 = 170;
/// A docket is "on the pass now" this many minutes before it leaves.
pub const PLATING_MIN: i64 = 4;
/// `SEATING_START_MIN` of `hours.ts`.
const SEATING_START_MIN: [i64; 2] = [17 * 60 + 30, 20 * 60 + 45];

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Ymd {
    pub y: i64,
    pub m: i64,
    pub d: i64,
}

/// Days since 1 January 1970 (Howard Hinnant's `days_from_civil`).
pub fn days(a: Ymd) -> i64 {
    let y = if a.m <= 2 { a.y - 1 } else { a.y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * ((a.m + 9) % 12) + 2) / 5 + a.d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

pub fn civil(z: i64) -> Ymd {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    Ymd { y: yoe + era * 400 + i64::from(m <= 2), m, d: doy - (153 * mp + 2) / 5 + 1 }
}

/// 0 is Sunday.
pub fn day_of_week(a: Ymd) -> i64 {
    (days(a) + 4).rem_euclid(7)
}

/// Minutes Stockholm is ahead of UTC: summer time runs from 01:00 UTC on March's last Sunday to October's.
pub fn stockholm_offset(ms: i64) -> i64 {
    let y = civil(ms.div_euclid(86_400_000)).y;
    let change = |m| {
        let end = Ymd { y, m, d: 31 };
        (days(end) - day_of_week(end)) * 86_400_000 + 3_600_000
    };
    if ms >= change(3) && ms < change(10) { 120 } else { 60 }
}

/// The wall clock in Stockholm: the date and the minutes after midnight.
pub fn stockholm(ms: i64) -> (Ymd, i64) {
    let local = ms + stockholm_offset(ms) * 60_000;
    (civil(local.div_euclid(86_400_000)), local.rem_euclid(86_400_000) / 60_000)
}

/// `closureOn`: July, 22 December to 7 January, and the week of midsummer.
fn closed(a: Ymd) -> bool {
    if a.m == 7 || (a.m == 12 && a.d >= 22) || (a.m == 1 && a.d <= 7) {
        return true;
    }
    let eve = (19..=25).find(|&d| day_of_week(Ymd { y: a.y, m: 6, d }) == 5).unwrap_or(19);
    let eve = days(Ymd { y: a.y, m: 6, d: eve });
    (eve - 4..=eve + 2).contains(&days(a))
}

fn service(a: Ymd) -> bool {
    (3..=6).contains(&day_of_week(a)) && !closed(a)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Docket {
    Pass { leaves: i64 },
    Gone { left: i64, ago: i64 },
    Due { leaves: i64, in_min: i64 },
    Later { leaves: i64, day: Ymd, today: bool, seating: usize },
}

impl Docket {
    pub fn kind(self) -> &'static str {
        match self {
            Self::Pass { .. } => "pass",
            Self::Gone { .. } => "gone",
            Self::Due { .. } => "due",
            Self::Later { .. } => "later",
        }
    }
}

pub struct Board {
    pub now: i64,
    pub day: Ymd,
    pub today: bool,
    pub live: bool,
    pub on_pass: Option<usize>,
    pub dockets: [Docket; 9],
}

/// `passBoard`: the ticket rail at an instant (milliseconds since 1970).
pub fn pass_board(ms: i64) -> Board {
    let (today, min) = stockholm(ms);
    let serving = service(today);
    let (mut seating, mut day) = (0, today);
    if serving && min < SEATING_START_MIN[0] + SEATING_MIN {
    } else if serving && min < SEATING_START_MIN[1] + SEATING_MIN {
        seating = 1;
    } else {
        day = civil(days(today) + 1);
        for _ in 0..400 {
            if service(day) {
                break;
            }
            day = civil(days(day) + 1);
        }
    }
    let is_today = day == today;
    let start = SEATING_START_MIN[seating];
    let live = is_today && min >= start;
    let mut on_pass = None;
    let dockets = std::array::from_fn(|i| {
        let at = start + LEAVES_PASS_MIN[i];
        if !live {
            Docket::Later { leaves: at, day, today: is_today, seating }
        } else if min >= at {
            Docket::Gone { left: at, ago: min - at }
        } else if min >= at - PLATING_MIN {
            on_pass = Some(i);
            Docket::Pass { leaves: at }
        } else {
            Docket::Due { leaves: at, in_min: at - min }
        }
    });
    Board { now: min, day, today: is_today, live, on_pass, dockets }
}

/// `nextDocket`.
pub fn next_docket(b: &Board) -> Option<usize> {
    b.dockets.iter().position(|d| !matches!(d, Docket::Gone { .. }))
}

/// `clockText`: "17:15".
pub fn clock_text(min: i64) -> String {
    format!("{:02}:{:02}", min / 60, min % 60)
}

/// Great-circle kilometres from Verkstadsgatan to where a supplier's ingredient starts (`SUPPLIER_PLACES`).
pub fn crow_km(id: &str) -> i64 {
    let (lat, lon): (f64, f64) = match id {
        "birch" => (57.9303, 12.5334),
        "oyster" => (58.6913, 11.2525),
        "swede" => (57.1056, 12.2508),
        "cod" => (57.7089, 11.9443),
        "marrow" => (57.056, 12.54),
        "lingon" => (58.7, 12.467),
        "reindeer" => (67.05, 17.55),
        "cloud" => (65.6, 20.3),
        "rye" => (58.25, 13.35),
        "beer" => (57.671, 12.372),
        _ => (57.6996, 11.9272),
    };
    let (home_lat, home_lon) = (57.7089, 11.9746);
    let rad = |d: f64| d * PI / 180.0;
    let h = (rad(lat - home_lat) / 2.0).sin().powi(2)
        + rad(home_lat).cos() * rad(lat).cos() * (rad(lon - home_lon) / 2.0).sin().powi(2);
    (2.0 * 6371.0088 * h.sqrt().min(1.0).asin()).round() as i64
}
