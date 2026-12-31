//! `lib/rebar-rutabaga/home-almanac.ts`: the front page's margin almanac and the nine spheres' cousins. Every
//! function takes the instant it is asked about (milliseconds since the epoch). Sources and methods are named there.
//!
//! Only `super::hours` is reached from here, so the script (`browser/index.rs`) compiles it too.

use std::f64::consts::PI;

use super::hours::{Closure, DAY_MS, Status, Ymd, day_number, from_day_number, status_at, stockholm_now};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tonight {
    /// A service night: `before`, `doors-first`, `first`, `doors-second`, `second` or `done`.
    Service(&'static str),
    /// Tuesday: private dining only; `next` is the next public night.
    Private(Ymd),
    /// Shut tonight; the reason names a closure, or is `None` for Sunday and Monday.
    Closed(Option<Closure>, Ymd),
}

/// What tonight holds at the restaurant, in Stockholm time.
pub fn tonight_at(ms: i64) -> Tonight {
    match status_at(ms) {
        Status::Before { .. } => Tonight::Service("before"),
        Status::Doors { seating, .. } => Tonight::Service(if seating == 0 { "doors-first" } else { "doors-second" }),
        Status::Seating { seating, .. } => Tonight::Service(if seating == 0 { "first" } else { "second" }),
        Status::Done { .. } => Tonight::Service("done"),
        Status::Private { next, .. } => Tonight::Private(next),
        Status::Closed { reason, next, .. } => Tonight::Closed(reason, next),
    }
}

/// Meeus table 27.B, and the season each turn of the year begins.
const EVENTS: [(&str, &str, [f64; 5]); 4] = [
    ("march-equinox", "spring", [2451623.80984, 365242.37404, 0.05169, -0.00411, -0.00057]),
    ("june-solstice", "summer", [2451716.56767, 365241.62603, 0.00325, 0.00888, -0.0003]),
    ("september-equinox", "autumn", [2451810.21715, 365242.01767, -0.11575, 0.00337, 0.00078]),
    ("december-solstice", "winter", [2451900.05952, 365242.74049, -0.06223, -0.00823, 0.00032]),
];

/// The instant (to within the hour) of the `event`th equinox or solstice of a year, March first.
pub fn season_event_at(year: i32, event: usize) -> i64 {
    let y = f64::from(year - 2000) / 1000.0;
    let [c0, c1, c2, c3, c4] = EVENTS[event % 4].2;
    let jd = c0 + c1 * y + c2 * y * y + c3 * y.powi(3) + c4 * y.powi(4);
    ((jd - 2440587.5) * DAY_MS as f64) as i64
}

fn stockholm_day(ms: i64) -> Ymd {
    stockholm_now(ms).date()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SeasonInfo {
    /// `spring`, `summer`, `autumn` or `winter`.
    pub season: &'static str,
    /// The next equinox or solstice, such as `march-equinox`.
    pub next: &'static str,
    pub next_at: i64,
    pub next_day: Ymd,
    /// Calendar days from today (Stockholm) to that date; 0 on the day itself.
    pub days_to_next: i64,
}

/// The astronomical season in the northern hemisphere at an instant, and the next turn of the year.
pub fn season_at(ms: i64) -> SeasonInfo {
    let year = stockholm_now(ms).y;
    let all: Vec<(usize, i64)> = [year - 1, year, year + 1]
        .into_iter()
        .flat_map(|y| (0..4).map(move |event| (event, season_event_at(y, event))))
        .collect();
    let at = all.iter().position(|&(_, when)| when > ms).unwrap_or(all.len() - 1).max(1);
    let (last, (next, next_at)) = (all[at - 1].0, all[at]);
    let next_day = stockholm_day(next_at);
    SeasonInfo {
        season: EVENTS[last].1,
        next: EVENTS[next].0,
        next_at,
        next_day,
        days_to_next: day_number(next_day) - day_number(stockholm_day(ms)),
    }
}

/// Göteborg, Gustaf Adolfs torg: the point the daylight is reckoned for.
pub const GOTEBORG_LAT: f64 = 57.7072;
pub const GOTEBORG_LON: f64 = 11.9668;

/// Minutes from sunrise to sunset on a date at a latitude (NOAA's series at local noon). 0 in polar night.
pub fn daylight_minutes(day: Ymd, lat: f64) -> i64 {
    let leap = (day.y % 4 == 0 && day.y % 100 != 0) || day.y % 400 == 0;
    let doy = day_number(day) - day_number(Ymd { y: day.y, m: 1, d: 1 }) + 1;
    let g = (2.0 * PI / if leap { 366.0 } else { 365.0 }) * (doy - 1) as f64;
    let decl = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2.0 * g).cos()
        + 0.000907 * (2.0 * g).sin()
        - 0.002697 * (3.0 * g).cos()
        + 0.00148 * (3.0 * g).sin();
    let phi = lat.to_radians();
    let cos_h = 90.833_f64.to_radians().cos() / (phi.cos() * decl.cos()) - phi.tan() * decl.tan();
    if cos_h >= 1.0 {
        return 0;
    }
    if cos_h <= -1.0 {
        return 24 * 60;
    }
    (8.0 * cos_h.acos().to_degrees()).round() as i64
}

/// Today's daylight in Göteborg, and how it changed since yesterday (minutes, signed).
pub fn daylight_at(ms: i64) -> (i64, i64) {
    let today = stockholm_day(ms);
    let minutes = daylight_minutes(today, GOTEBORG_LAT);
    let previous = daylight_minutes(from_day_number(day_number(today) - 1), GOTEBORG_LAT);
    (minutes, minutes - previous)
}

pub const SYNODIC_DAYS: f64 = 29.530588853;
/// New moon of 2000-01-06 18:14 UTC, as a Julian day.
const NEW_MOON_JD: f64 = 2451550.25972;

const PHASES: [&str; 8] = [
    "new",
    "waxing-crescent",
    "first-quarter",
    "waxing-gibbous",
    "full",
    "waning-gibbous",
    "last-quarter",
    "waning-crescent",
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Moon {
    /// Mean age in days.
    pub age: f64,
    /// The phase in eighths, such as `waxing-gibbous`.
    pub phase: &'static str,
    /// The lit share of the disc, whole per cent.
    pub lit: i64,
}

pub fn moon_at(ms: i64) -> Moon {
    let jd = ms as f64 / DAY_MS as f64 + 2440587.5;
    let age = (jd - NEW_MOON_JD).rem_euclid(SYNODIC_DAYS);
    let phase = PHASES[(age / SYNODIC_DAYS * 8.0 + 0.5).floor() as usize % 8];
    let lit = ((1.0 - (2.0 * PI * age / SYNODIC_DAYS).cos()) / 2.0 * 100.0).round() as i64;
    Moon { age, phase, lit }
}

/// Mean diameters in km: twice the mean radius in JPL's tables.
pub fn body_km(body: &str) -> f64 {
    match body {
        "Mimas" => 396.4,
        "Titan" => 5149.52,
        "Pluto" => 2376.6,
        "Moon" => 3474.8,
        "Earth" => 12742.02,
        "Europa" => 3121.6,
        "Triton" => 2705.2,
        "Io" => 3642.98,
        "Charon" => 1212.0,
        "Enceladus" => 504.2,
        "Uranus" => 50724.0,
        "Jupiter" => 139822.0,
        _ => 0.0,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Cousin {
    /// The sphere's own cousin, drawn beside it.
    pub body: &'static str,
    /// The other course this one is measured against, and that course's stand-in.
    pub against: &'static str,
    pub against_body: &'static str,
}

const fn cousin(body: &'static str, against: &'static str, against_body: &'static str) -> Cousin {
    Cousin { body, against, against_body }
}

/// Each sphere and a body of the solar system whose size against another body matches.
pub const COUSINS: [(&str, Cousin); 9] = [
    ("birch-caviar", cousin("Mimas", "rye-espuma", "Titan")),
    ("rye-espuma", cousin("Pluto", "rutabaga-400", "Moon")),
    ("oyster-reverse", cousin("Earth", "marrow-pearls", "Moon")),
    ("rutabaga-400", cousin("Moon", "reindeer-smoke", "Europa")),
    ("cod-nitro", cousin("Europa", "rye-espuma", "Triton")),
    ("marrow-pearls", cousin("Io", "birch-caviar", "Charon")),
    ("reindeer-smoke", cousin("Titan", "gravel", "Charon")),
    ("cloudberry-frozen", cousin("Enceladus", "oyster-reverse", "Mimas")),
    ("gravel", cousin("Uranus", "oyster-reverse", "Jupiter")),
];

pub fn cousin_of(id: &str) -> Option<Cousin> {
    COUSINS.iter().find(|(course, _)| *course == id).map(|(_, cousin)| *cousin)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Values the TypeScript gives.
    #[test]
    fn the_sky_as_the_typescript_has_it() {
        let at = 1_799_857_200_000;
        assert_eq!((moon_at(at).phase, moon_at(at).lit), ("first-quarter", 33));
        assert_eq!(daylight_at(at), (426, 3));
        assert_eq!(season_at(at).days_to_next, 66);
    }
}
