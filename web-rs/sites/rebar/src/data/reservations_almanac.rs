//! `lib/rebar-rutabaga/reservations-almanac.ts`: each night's moon, the ISO weeks of the open month, and Arla's
//! Swedish calendar of the season (components/rebar-rutabaga/sources/reservations.md).
//!
//! The script (`browser/reservations.rs`) compiles this too, beside its own `hours`.

use crate::organic::{Blob, Pt, blob_points, num, rng};
use std::f64::consts::PI;

use super::hours::{self, Ymd};

pub const SYNODIC_DAYS: f64 = 29.530588853;
/// New moon of 2000-01-06 18:14 UTC, as a Julian day.
const NEW_MOON_JD: f64 = 2_451_550.259_72;

/// The eight phases, from new.
pub const PHASES: [&str; 8] = [
    "new",
    "waxing-crescent",
    "first-quarter",
    "waxing-gibbous",
    "full",
    "waning-gibbous",
    "last-quarter",
    "waning-crescent",
];

pub struct NightMoon {
    /// Its place in [`PHASES`].
    pub phase: usize,
    /// Lit share of the disc, whole per cent.
    pub lit: u32,
    pub waxing: bool,
}

/// The moon at the first seating (17:30 UTC) of a date (`moonAt` of `home-almanac.ts`).
pub fn night_moon(date: Ymd) -> NightMoon {
    let ms = hours::day_number(date) * hours::DAY_MS + 63_000_000;
    let jd = ms as f64 / 86_400_000.0 + 2_440_587.5;
    let age = (((jd - NEW_MOON_JD) % SYNODIC_DAYS) + SYNODIC_DAYS) % SYNODIC_DAYS;
    let phase = ((age / SYNODIC_DAYS) * 8.0 + 0.5).floor() as usize % 8;
    let lit = (((1.0 - ((2.0 * PI * age) / SYNODIC_DAYS).cos()) / 2.0) * 100.0 + 0.5).floor() as u32;
    NightMoon { phase, lit, waxing: age < SYNODIC_DAYS / 2.0 }
}

fn path(points: &[Pt]) -> String {
    let mut out: String = points
        .iter()
        .enumerate()
        .map(|(i, (x, y))| format!("{}{} {}", if i == 0 { 'M' } else { 'L' }, num(*x, 100.0), num(*y, 100.0)))
        .collect();
    out.push('Z');
    out
}

/// The lumpy dark disc and the lit part laid on it (empty under about 2 per cent).
pub fn moon_shape(lit: u32, waxing: bool, seed: u32, r: f64) -> (String, String) {
    let body = blob_points(Blob {
        seed,
        cx: r,
        cy: r,
        r: r * 0.84,
        roughness: 0.28,
        spikes: 0.1,
        points: 56,
        ..Default::default()
    });
    let disc = path(&body);
    let k = (f64::from(lit) / 100.0).clamp(0.0, 1.0);
    if k < 0.02 {
        return (disc, String::new());
    }
    let side = if waxing { 1.0 } else { -1.0 };
    let mut wob = rng(seed + 11);
    // The limb: the body's own points on the lit side, top to bottom.
    let mut limb: Vec<(Pt, f64)> = body
        .iter()
        .map(|&(x, y)| ((x, y), (y - r).atan2(side * (x - r))))
        .filter(|(_, a)| a.abs() <= PI / 2.0)
        .collect();
    limb.sort_by(|p, q| p.1.total_cmp(&q.1));
    let mut points: Vec<Pt> = limb.iter().map(|(p, _)| *p).collect();
    let (Some(top), Some(bottom)) = (points.first().copied(), points.last().copied()) else {
        return (disc, String::new());
    };
    // The terminator, bottom to top, ragged: past half lit it bulges to the dark side.
    let half = r * 0.84 * (1.0 - 2.0 * k);
    let n = 14;
    for i in (1..n).rev() {
        let f = f64::from(i) / f64::from(n);
        let y = top.1 + (bottom.1 - top.1) * f;
        let a = ((y - r) / (r * 0.84)).clamp(-1.0, 1.0).asin();
        let jag = (wob.next() - 0.5) * r * 0.26 + if i % 2 == 1 { 1.0 } else { -1.0 } * r * 0.05;
        points.push((r + side * (a.cos() * half + jag), y));
    }
    (disc, path(&points))
}

/// The ISO 8601 week of a date: its year (which can differ from the date's), number and Thursday.
pub fn iso_week(date: Ymd) -> (i32, i64, Ymd) {
    let day = hours::day_number(date);
    let monday0 = |n: i64| i64::from((hours::day_of_week(hours::from_day_number(n)) + 6) % 7);
    let thursday = day + 3 - monday0(day);
    let year = hours::from_day_number(thursday).y;
    let jan4 = hours::day_number(Ymd { y: year, m: 1, d: 4 });
    let week1_monday = jan4 - monday0(jan4);
    ((year), (thursday - 3 - week1_monday).div_euclid(7) + 1, hours::from_day_number(thursday))
}

pub struct BookWeek {
    pub year: i32,
    pub week: i64,
    /// The month its Thursday falls in, whose produce list it reads.
    pub month: (i32, u32),
    pub nights: Vec<Ymd>,
}

/// Dates in order, grouped into their ISO weeks.
pub fn weeks_of(dates: &[Ymd]) -> Vec<BookWeek> {
    let mut out: Vec<BookWeek> = Vec::new();
    for &date in dates {
        let (year, week, thursday) = iso_week(date);
        match out.last_mut() {
            Some(last) if last.year == year && last.week == week => last.nights.push(date),
            _ => out.push(BookWeek { year, week, month: (thursday.y, thursday.m), nights: vec![date] }),
        }
    }
    out
}

/// Arla's calendar, January to December, in the calendar's order: each crop by a stable id.
pub const PRODUCE_BY_MONTH: [&str; 12] = [
    "brysselkal champinjon gronkal jordartskocka kalrot lok morot vitkal palsternacka potatis rotselleri rattika \
     rodbeta pepparrot polkabeta rodkal",
    "brysselkal champinjon gronkal gulbeta jordartskocka kalrot lok morot palsternacka pepparrot persiljerot potatis \
     rotselleri rodbeta rodkal vitkal",
    "gronkal gurka jordartskocka kalrot lok morot palsternacka potatis rotselleri rodbeta vitkal",
    "aubergine gurka lok morot nasslor palsternacka persilja potatis purjolok rabarber ramslok rotselleri sparris \
     tomat apple",
    "farskpotatis gurka graslok lok palsternacka pepparrot rabarber ramslok ruccola radisor sparris spenat spetskal \
     tomat",
    "blomkal broccoli chili dill flader fankal farskpotatis gurka jordgubbar lok morot persilja ruccola ramslok \
     selleri sparris spetskal tomat arter",
    "bigarraer blomkal blabar bondbona broccoli brytbona fikon flader farskpotatis gurka hallon jordgubbar kantareller \
     kronartskocka korsbar morot savoykal selleri sockerarta tomat zucchini",
    "bigarraer blomkal blabar bondbona broccoli brytbona fikon fankal graslok gurka hallon havtorn karljohan krondill \
     kronartskocka lingon majrova majs morot pepparrot plommon potatis purjolok selleri squash tomat zucchini arter",
    "blomkal broccoli fikon fankal farskpotatis gulbeta gurka kantareller kronartskocka kalrabbi kalrot lok \
     palsternacka pepparrot plommon polkabeta pumpa purjolok ruccola rodbeta selleri spenat tomat",
    "blomkal broccoli fankal gulbeta gurka hallon havtorn kantareller kastanjer kronartskocka kalrabbi kalrot korsbar \
     lingon lok morot nypon palsternacka pepparrot persilja plommon polkabeta potatis pumpa purjolok paron rotselleri \
     rattika rodbeta rodkal sallat savoykal selleri spetskal stjalkselleri tomat vitkal apple",
    "blomkal brysselkal dill gronkal gullok jordartskocka kantareller kastanjer kalrot lok morot palsternacka persilja \
     potatis pumpa purjolok rotselleri rodlok rodbeta rodkal savoykal spetskal svartrot vitkal apple",
    "brysselkal endive gronkal jordartskocka kastanjer kalrot morot pumpa rotselleri rattika rodbeta rodkal savoykal \
     spetskal svartrot vitkal apple",
];

/// The calendar's list for a month, 1 to 12.
pub fn produce_in(month: u32) -> Vec<&'static str> {
    PRODUCE_BY_MONTH[(month.clamp(1, 12) - 1) as usize].split_whitespace().collect()
}

/// A crop's Swedish name as the calendar prints it.
pub fn produce_sv(id: &str) -> &'static str {
    match id {
        "brysselkal" => "brysselkål",
        "champinjon" => "champinjon",
        "gronkal" => "grönkål",
        "jordartskocka" => "jordärtskocka",
        "kalrot" => "kålrot",
        "lok" => "lök",
        "morot" => "morötter",
        "vitkal" => "vitkål",
        "palsternacka" => "palsternacka",
        "potatis" => "potatis",
        "rotselleri" => "rotselleri",
        "rattika" => "rättika",
        "rodbeta" => "rödbetor",
        "pepparrot" => "pepparrot",
        "polkabeta" => "polkabeta",
        "rodkal" => "rödkål",
        "gulbeta" => "gulbeta",
        "persiljerot" => "persiljerot",
        "gurka" => "gurka",
        "aubergine" => "aubergine",
        "nasslor" => "nässlor",
        "persilja" => "persilja",
        "purjolok" => "purjolök",
        "rabarber" => "rabarber",
        "ramslok" => "ramslök",
        "sparris" => "sparris",
        "tomat" => "tomat",
        "apple" => "äpplen",
        "farskpotatis" => "färskpotatis",
        "graslok" => "gräslök",
        "ruccola" => "ruccola",
        "radisor" => "rädisor",
        "spenat" => "spenat",
        "spetskal" => "spetskål",
        "blomkal" => "blomkål",
        "broccoli" => "broccoli",
        "chili" => "chili",
        "dill" => "dill",
        "flader" => "fläder",
        "fankal" => "fänkål",
        "jordgubbar" => "jordgubbar",
        "selleri" => "selleri",
        "arter" => "ärter",
        "bigarraer" => "bigarråer",
        "blabar" => "blåbär",
        "bondbona" => "bondböna",
        "brytbona" => "brytböna",
        "fikon" => "fikon",
        "hallon" => "hallon",
        "kantareller" => "kantareller",
        "kronartskocka" => "kronärtskocka",
        "korsbar" => "körsbär",
        "savoykal" => "savoykål",
        "sockerarta" => "sockerärta",
        "zucchini" => "zucchini",
        "havtorn" => "havtorn",
        "karljohan" => "Karl Johan-svamp",
        "krondill" => "krondill",
        "lingon" => "lingon",
        "majrova" => "majrova",
        "majs" => "majs",
        "plommon" => "plommon",
        "squash" => "squash",
        "kalrabbi" => "kålrabbi",
        "pumpa" => "pumpa",
        "kastanjer" => "kastanjer",
        "nypon" => "nypon",
        "paron" => "päron",
        "sallat" => "sallat",
        "stjalkselleri" => "stjälkselleri",
        "gullok" => "gul lök",
        "rodlok" => "rödlök",
        "svartrot" => "svartrot",
        "endive" => "endive",
        _ => "",
    }
}

pub struct WeekProduce {
    pub in_season: Vec<&'static str>,
    /// The kitchen's pick of the week (house).
    pub pick: &'static str,
    /// In the last week shown of a month: what the next month's list adds, and what it drops.
    pub arriving: Vec<&'static str>,
    pub leaving: Vec<&'static str>,
}

pub fn week_produce(week: &BookWeek, last: bool) -> WeekProduce {
    let list = produce_in(week.month.1);
    let pick = list[(week.week * 5) as usize % list.len()];
    let (mut arriving, mut leaving) = (Vec::new(), Vec::new());
    if last {
        let next = produce_in(week.month.1 % 12 + 1);
        arriving = next.iter().copied().filter(|p| !list.contains(p)).collect();
        leaving = list.iter().copied().filter(|p| !next.contains(p)).collect();
    }
    WeekProduce { in_season: list, pick, arriving, leaving }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The expected values are `reservations-almanac.ts`'s (`pnpm exec tsx`).
    #[test]
    fn a_months_weeks_and_their_produce() {
        #[allow(clippy::type_complexity)]
        let cases: [(i32, i64, (i32, u32), usize, &str, &[&str], &[&str]); 5] = [
            (2026, 53, (2026, 12), 2, "rodbeta", &[], &[]),
            (2027, 1, (2027, 1), 4, "lok", &[], &[]),
            (2027, 2, (2027, 1), 4, "rotselleri", &[], &[]),
            (2027, 3, (2027, 1), 4, "rodkal", &[], &[]),
            (2027, 4, (2027, 1), 4, "kalrot", &["gulbeta", "persiljerot"], &["rattika", "polkabeta"]),
        ];
        let weeks = weeks_of(&crate::data::booking::service_dates_in((2027, 1)));
        assert_eq!(weeks.len(), cases.len());
        for (at, (week, case)) in weeks.iter().zip(cases).enumerate() {
            let produce = week_produce(week, at + 1 == cases.len());
            assert_eq!((week.year, week.week, week.month, week.nights.len()), (case.0, case.1, case.2, case.3));
            assert_eq!((produce.pick, &produce.arriving[..], &produce.leaving[..]), (case.4, case.5, case.6));
        }
    }

    #[test]
    fn every_crop_has_a_swedish_name() {
        for month in 1..=12 {
            assert!(produce_in(month).iter().all(|id| !produce_sv(id).is_empty()), "{month}");
        }
    }

    #[test]
    fn the_moon_of_a_night() {
        let cases = [
            ((2027, 2, 3), "waning-crescent", 8, false),
            ((2027, 2, 6), "new", 0, true),
            ((2027, 2, 20), "full", 100, true),
            ((2026, 12, 30), "last-quarter", 59, false),
        ];
        for ((y, m, d), phase, lit, waxing) in cases {
            let moon = night_moon(Ymd { y, m, d });
            assert_eq!((PHASES[moon.phase], moon.lit, moon.waxing), (phase, lit, waxing), "{y}-{m}-{d}");
        }
    }

    #[test]
    fn the_moon_is_drawn_as_the_typescript_draws_it() {
        let (disc, light) = moon_shape(30, true, 300, 12.0);
        assert_eq!(
            disc,
            "M24.15 12L23.94 12.78L23.7 13.54L22.64 14.12L23.23 15.01L22.55 15.58L21.99 16.14L21.78 16.82L20.66 17L19.39 16.94L18.67 17.11L18.65 17.83L17.69 17.69L17.58 18.37L17.17 18.74L16.78 19.15L16.27 19.4L15.91 19.93L15.36 20.11L14.92 20.61L14.53 21.42L13.89 21.51L13.1 20.38L12.6 21.14L12 21.09L11.51 19.5L10.97 19.83L10.43 19.91L9.88 19.93L9.34 19.85L8.6 20.22L8.29 19.52L7.16 20.39L6.35 20.45L5.82 20.05L5.11 19.86L4.03 19.97L3.28 19.65L3.31 18.67L2.17 18.57L2.3 17.6L2.24 16.81L1.42 16.38L1.81 15.46L1.72 14.75L1.18 14.15L0.66 13.49L-0.4 12.81L0.03 12L0.19 11.23L0.03 10.42L1.55 9.92L2.3 9.4L2.79 8.87L4 8.69L3.52 7.82L3.51 7.1L3.95 6.62L4.51 6.26L5.44 6.25L5.27 5.27L5.83 4.97L5.92 4.08L6.9 4.36L7.43 4.09L8.18 4.24L8.63 3.87L8.88 2.82L9.57 2.92L10.21 3.02L10.89 3.61L11.42 3.15L12 3.4L12.56 3.39L13.09 3.75L13.74 3.24L14.25 3.59L14.6 4.33L15.33 3.97L15.53 4.85L15.98 5.1L16.55 5.19L16.71 5.87L17.6 5.61L17.94 6.06L19.04 5.83L19.83 6L20.42 6.38L21.51 6.51L21.66 7.24L21.48 8.07L21.85 8.66L21.96 9.33L22.66 9.88L23.02 10.55L23.28 11.26Z"
        );
        assert_eq!(
            light,
            "M12.56 3.39L13.09 3.75L13.74 3.24L14.25 3.59L14.6 4.33L15.33 3.97L15.53 4.85L15.98 5.1L16.55 5.19L16.71 5.87L17.6 5.61L17.94 6.06L19.04 5.83L19.83 6L20.42 6.38L21.51 6.51L21.66 7.24L21.48 8.07L21.85 8.66L21.96 9.33L22.66 9.88L23.02 10.55L23.28 11.26L24.15 12L23.94 12.78L23.7 13.54L22.64 14.12L23.23 15.01L22.55 15.58L21.99 16.14L21.78 16.82L20.66 17L19.39 16.94L18.67 17.11L18.65 17.83L17.69 17.69L17.58 18.37L17.17 18.74L16.78 19.15L16.27 19.4L15.91 19.93L15.36 20.11L14.92 20.61L14.53 21.42L13.89 21.51L13.1 20.38L12.6 21.14L12 21.09L15.42 19.83L15.02 18.56L15.73 17.3L15.77 16.03L15.13 14.77L14.25 13.5L15.69 12.24L14.88 10.97L17.78 9.71L13.98 8.44L16.6 7.18L13.46 5.91L15.25 4.65Z"
        );
        let (disc, light) = moon_shape(80, false, 307, 12.0);
        assert_eq!(
            disc,
            "M21.4 12L21.42 12.62L21.63 13.27L21.54 13.9L21.37 14.51L20.94 15.04L20.92 15.69L20.69 16.28L20.58 16.95L20.25 17.52L19.57 17.81L20.06 19.07L19.74 19.74L19.67 20.75L19.18 21.36L18.62 21.9L18.01 22.4L17.18 22.51L16.26 22.29L15.95 23.63L15.1 23.58L14.29 23.51L13.6 24.12L12.76 23.6L12 23.55L11.29 22.83L10.6 22.64L9.91 22.49L9.43 21.6L8.57 22.11L8.09 21.44L7.97 20.17L7.37 20.02L6.54 20.18L5.46 20.53L4.99 19.99L4.57 19.43L3.67 19.3L3.01 18.9L2.94 18.05L2.25 17.63L2.97 16.45L2.23 16.05L1.71 15.49L2.82 14.46L2.46 13.9L2.39 13.27L1.63 12.68L3.13 12L2.69 11.39L3.09 10.83L2.43 10.1L3.06 9.6L3.87 9.24L4.15 8.75L3.87 7.99L3.5 7.09L4.68 7.11L4.86 6.52L5.06 5.91L5.79 5.79L5.69 4.8L5.93 4.09L6.64 3.97L6.87 3.11L7.21 2.29L7.65 1.49L8.61 2.02L9.13 1.3L9.71 0.49L10.54 0.91L11.29 1.18L12 0.42L12.76 0.37L13.54 0.32L14.31 0.39L15.11 0.41L15.93 0.43L16.49 1.15L17.51 0.83L17.93 1.74L18.22 2.69L18.7 3.27L19.49 3.46L19.39 4.61L19.97 5.01L20.82 5.23L20.74 6.16L20.2 7.27L21.15 7.49L21.07 8.24L20.92 8.97L21.37 9.49L21.43 10.12L22.16 10.66L20.75 11.43Z"
        );
        assert_eq!(
            light,
            "M12 0.42L11.29 1.18L10.54 0.91L9.71 0.49L9.13 1.3L8.61 2.02L7.65 1.49L7.21 2.29L6.87 3.11L6.64 3.97L5.93 4.09L5.69 4.8L5.79 5.79L5.06 5.91L4.86 6.52L4.68 7.11L3.5 7.09L3.87 7.99L4.15 8.75L3.87 9.24L3.06 9.6L2.43 10.1L3.09 10.83L2.69 11.39L3.13 12L1.63 12.68L2.39 13.27L2.46 13.9L2.82 14.46L1.71 15.49L2.23 16.05L2.97 16.45L2.25 17.63L2.94 18.05L3.01 18.9L3.67 19.3L4.57 19.43L4.99 19.99L5.46 20.53L6.54 20.18L7.37 20.02L7.97 20.17L8.09 21.44L8.57 22.11L9.43 21.6L9.91 22.49L10.6 22.64L11.29 22.83L12 23.55L13.86 21.89L17.02 20.24L15.28 18.59L16.79 16.94L15.67 15.29L17.78 13.64L16.54 11.98L18.54 10.33L17.66 8.68L18.5 7.03L17.25 5.38L15.74 3.72L12.96 2.07Z"
        );
    }
}
