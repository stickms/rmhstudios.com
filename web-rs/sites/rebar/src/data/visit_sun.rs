//! `lib/rebar-rutabaga/visit-sun.ts`: when the sun sets over the door on Verkstadsgatan, by NOAA's "General Solar
//! Position Calculations", and how that sits against the doors at 17:15. With it the part of `home-almanac.ts` the
//! Visit page reads: the astronomical seasons (Meeus, table 27.B).
//!
//! It reaches only for its two neighbours `hours` and `visit_way`, so the script (`browser/visit.rs`) compiles it too.

use super::hours::{Closure, DAY_MS, DOORS_MIN, Status, Ymd, day_number, stockholm_now};
use super::visit_way::VISIT_POINT;

fn rad(d: f64) -> f64 {
    d * std::f64::consts::PI / 180.0
}

/// NOAA's equation of time (minutes) and declination (radians) for a day of the year at an hour UTC.
fn solar(a: Ymd, hour_utc: f64) -> (f64, f64) {
    let leap = (a.y % 4 == 0 && a.y % 100 != 0) || a.y % 400 == 0;
    let day_of_year = (day_number(a) - day_number(Ymd { y: a.y, m: 1, d: 1 }) + 1) as f64;
    let g =
        2.0 * std::f64::consts::PI / if leap { 366.0 } else { 365.0 } * (day_of_year - 1.0 + (hour_utc - 12.0) / 24.0);
    let eq_time = 229.18
        * (0.000075 + 0.001868 * g.cos()
            - 0.032077 * g.sin()
            - 0.014615 * (2.0 * g).cos()
            - 0.040849 * (2.0 * g).sin());
    let decl = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2.0 * g).cos()
        + 0.000907 * (2.0 * g).sin()
        - 0.002697 * (3.0 * g).cos()
        + 0.00148 * (3.0 * g).sin();
    (eq_time, decl)
}

/// Sunset in minutes after midnight UTC for one guess of the hour, or `None` when the sun does not set or rise.
fn sunset_utc_min(a: Ymd, hour_utc: f64) -> Option<f64> {
    let (eq_time, decl) = solar(a, hour_utc);
    let phi = rad(VISIT_POINT.lat);
    let cos_h = rad(90.833).cos() / (phi.cos() * decl.cos()) - phi.tan() * decl.tan();
    if !(-1.0..=1.0).contains(&cos_h) {
        return None;
    }
    let ha = cos_h.acos() * 180.0 / std::f64::consts::PI;
    Some(720.0 - 4.0 * (VISIT_POINT.lon - ha) - eq_time)
}

#[derive(Clone, Copy, Debug)]
pub struct Sunset {
    /// The instant of sunset, in milliseconds since the epoch.
    pub at: i64,
    /// Stockholm wall time of sunset, minutes after midnight.
    pub min: u32,
    /// Minutes from sunset to the first doors (17:15): positive when the sun is down before the doors open.
    pub before_doors: i32,
}

/// Sunset on a calendar date over the door, in Stockholm time. `None` only in polar day or night.
pub fn sunset_on(a: Ymd) -> Option<Sunset> {
    let first = sunset_utc_min(a, 15.0)?;
    // Refine once at the hour just found: the series moves a little through the day.
    let m = sunset_utc_min(a, first / 60.0).unwrap_or(first);
    let at = day_number(a) * DAY_MS + (m * 60_000.0).round() as i64;
    let min = stockholm_now(at).min;
    Some(Sunset { at, min, before_doors: DOORS_MIN[0] as i32 - min as i32 })
}

/// Tonight's sunset: the Stockholm date of `now`.
pub fn sunset_tonight(now: i64) -> Option<Sunset> {
    sunset_on(stockholm_now(now).date())
}

/// The equinoxes and solstices, named for the season each begins, in their order through a year.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

impl Season {
    pub const ALL: [Season; 4] = [Self::Spring, Self::Summer, Self::Autumn, Self::Winter];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Spring => "spring",
            Self::Summer => "summer",
            Self::Autumn => "autumn",
            Self::Winter => "winter",
        }
    }
}

/// The instant (to within the hour) of the equinox or solstice that begins a season in a year: `seasonEventAt`.
pub fn season_event_at(year: i32, season: Season) -> i64 {
    let y = f64::from(year - 2000) / 1000.0;
    let [c0, c1, c2, c3, c4] = match season {
        Season::Spring => [2451623.80984, 365242.37404, 0.05169, -0.00411, -0.00057],
        Season::Summer => [2451716.56767, 365241.62603, 0.00325, 0.00888, -0.0003],
        Season::Autumn => [2451810.21715, 365242.01767, -0.11575, 0.00337, 0.00078],
        Season::Winter => [2451900.05952, 365242.74049, -0.06223, -0.00823, 0.00032],
    };
    let jd = c0 + c1 * y + c2 * y * y + c3 * y.powi(3) + c4 * y.powi(4);
    // `new Date` drops the fraction of a millisecond.
    ((jd - 2440587.5) * DAY_MS as f64) as i64
}

/// The astronomical season in the northern hemisphere at an instant (`seasonAt(now).season`).
pub fn season_at(now: i64) -> Season {
    let year = stockholm_now(now).y;
    let mut season = Season::Winter;
    for y in [year - 1, year, year + 1] {
        for s in Season::ALL {
            if season_event_at(y, s) <= now {
                season = s;
            }
        }
    }
    season
}

/// The Stockholm date an equinox or solstice falls on, and the sunset that evening.
pub fn season_sunset(year: i32, season: Season) -> (Ymd, Option<Sunset>) {
    let day = stockholm_now(season_event_at(year, season)).date();
    (day, sunset_on(day))
}

/// The sunset on the coming equinox or solstice of a season (this year's if it is still ahead, else next year's).
pub fn coming_sunset(now: i64, season: Season) -> Option<Sunset> {
    let today = stockholm_now(now).date();
    let (day, sunset) = season_sunset(today.y, season);
    if day_number(day) < day_number(today) { season_sunset(today.y + 1, season).1 } else { sunset }
}

/// The sign's two lines for a status (`signText` of `VisitPage.tsx`): which words, and what goes in their `{{time}}`
/// and `{{day}}`. The page draws it and the script keeps it current.
pub struct Sign {
    pub main: &'static str,
    pub sub: &'static str,
    pub main_time: Option<u32>,
    pub sub_time: Option<u32>,
    pub day: Option<Ymd>,
}

/// The names of the sign's words.
pub const SIGN_WORDS: [&str; 15] = [
    "before",
    "before-sub",
    "doors",
    "doors-sub",
    "open-last",
    "open-last-sub",
    "open",
    "open-sub",
    "done",
    "next",
    "private",
    "july",
    "midsummer",
    "winter",
    "shut",
];

pub fn sign_for(status: Status) -> Sign {
    let sign = |main, sub| Sign { main, sub, main_time: None, sub_time: None, day: None };
    let next = |main, day, doors| Sign { sub_time: Some(doors), day: Some(day), ..sign(main, "next") };
    match status {
        Status::Before { doors } => Sign { main_time: Some(doors), ..sign("before", "before-sub") },
        Status::Doors { start, .. } => Sign { sub_time: Some(start), ..sign("doors", "doors-sub") },
        Status::Seating { next: None, .. } => sign("open-last", "open-last-sub"),
        Status::Seating { next: Some(at), .. } => Sign { sub_time: Some(at), ..sign("open", "open-sub") },
        Status::Done { next: day, doors } => next("done", day, doors),
        Status::Private { next: day, doors } => next("private", day, doors),
        Status::Closed { reason, next: day, doors } => {
            let why = match reason {
                Some(Closure::July) => "july",
                Some(Closure::Midsummer) => "midsummer",
                Some(Closure::Winter) => "winter",
                None => "shut",
            };
            next(why, day, doors)
        }
    }
}

#[cfg(all(test, feature = "ssr"))]
mod tests {
    use super::*;

    // The values are `pnpm exec tsx` over visit-sun.ts and home-almanac.ts.
    #[test]
    fn sunsets_as_the_typescript_has_them() {
        let cases = [
            ((2026, 12, 30), 1_798_641_157_844, 932, 103),
            ((2027, 3, 27), 1_806_169_168_061, 1119, -84),
            ((2027, 3, 28), 1_806_255_698_771, 1181, -146),
            ((2027, 6, 21), 1_813_608_990_206, 1336, -301),
            ((2027, 10, 30), 1_824_910_370_721, 1052, -17),
            ((2027, 10, 31), 1_824_996_627_989, 990, 45),
            ((2028, 2, 29), 1_835_455_259_796, 1060, -25),
        ];
        for ((y, m, d), at, min, before) in cases {
            let sunset = sunset_on(Ymd { y, m, d }).unwrap();
            assert_eq!((sunset.at, sunset.min, sunset.before_doors), (at, min, before), "{y}-{m}-{d}");
        }
    }

    #[test]
    fn seasons_as_the_typescript_has_them() {
        let days = [
            (2026, [(3, 20, 1104), (6, 21, 1336), (9, 23, 1151), (12, 21, 926)]),
            (2027, [(3, 20, 1104), (6, 21, 1336), (9, 23, 1151), (12, 22, 926)]),
        ];
        for (year, expected) in days {
            for (season, (m, d, min)) in Season::ALL.into_iter().zip(expected) {
                let (day, sunset) = season_sunset(year, season);
                assert_eq!((day.m, day.d, sunset.unwrap().min), (m, d, min), "{year} {}", season.as_str());
            }
        }
        let at = |y, m, d, hour: i64| day_number(Ymd { y, m, d }) * DAY_MS + hour * 3_600_000;
        assert_eq!(season_at(at(2026, 3, 20, 10)), Season::Winter);
        assert_eq!(season_at(at(2026, 3, 21, 0)), Season::Spring);
        assert_eq!(season_at(at(2026, 12, 30, 12)), Season::Winter);
    }

    #[test]
    fn walks_as_the_typescript_has_them() {
        use super::super::visit_way::{
            LANDMARKS, PARKING_ROSENLUND, PARKING_SKEPPSBRON, STOPS, metres_from, walk_minutes,
        };
        let walks: Vec<(i64, i64)> = STOPS
            .iter()
            .map(|s| s.at)
            .chain(LANDMARKS.iter().map(|l| l.1))
            .chain([PARKING_SKEPPSBRON, PARKING_ROSENLUND])
            .map(|p| (walk_minutes(p), metres_from(p)))
            .collect();
        assert_eq!(
            walks,
            [
                (3, 160),
                (8, 440),
                (9, 510),
                (3, 180),
                (7, 380),
                (9, 510),
                (9, 540),
                (18, 1070),
                (20, 1190),
                (1, 30),
                (6, 330)
            ]
        );
    }
}
