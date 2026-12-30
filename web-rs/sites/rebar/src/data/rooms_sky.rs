//! `lib/rebar-rutabaga/rooms-sky.ts`: a constellation for each room, and the sun at seven in the evening. The script
//! reads the same file, beside its own `kitchen_pass`.

use std::f64::consts::PI;

use super::kitchen_pass::{Ymd, days, stockholm, stockholm_offset};

/// Right ascension (hours), declination (degrees), magnitude.
pub type Star = (f64, f64, f64);

pub struct Constellation {
    pub latin: &'static str,
    pub stars: &'static [Star],
    pub lines: &'static [(usize, usize)],
    /// The brightest star: its designation and declination.
    pub brightest: (&'static str, f64),
}

pub const LIBRA: Constellation = Constellation {
    latin: "Libra",
    stars: &[
        (14.848, -16.04, 2.75),
        (15.283, -9.383, 2.61),
        (15.592, -14.79, 3.9),
        (15.068, -25.28, 3.25),
        (15.617, -28.14, 3.6),
        (15.645, -29.78, 3.66),
    ],
    lines: &[(3, 0), (0, 1), (1, 2), (2, 0), (2, 4), (4, 5)],
    brightest: ("β Librae (Zubeneschamali)", -9.383),
};

pub const FORNAX: Constellation = Constellation {
    latin: "Fornax",
    stars: &[(3.201, -28.99, 3.9), (2.818, -32.41, 4.45), (2.075, -29.3, 4.69)],
    lines: &[(0, 1), (1, 2)],
    brightest: ("α Fornacis (Dalim)", -28.988),
};

pub const AQUARIUS: Constellation = Constellation {
    latin: "Aquarius",
    stars: &[
        (20.795, -9.5, 3.77),
        (21.526, -5.571, 2.87),
        (22.096, -0.32, 2.95),
        (22.361, -1.39, 3.84),
        (22.48, -0.02, 3.65),
        (22.589, -0.12, 4.04),
        (22.421, 1.38, 4.66),
        (22.28, -7.78, 4.16),
        (22.877, -7.58, 3.73),
        (22.827, -13.59, 4.05),
        (22.911, -15.82, 3.27),
        (23.157, -21.17, 3.66),
    ],
    lines: &[(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (4, 6), (2, 7), (7, 8), (8, 9), (9, 10), (10, 11)],
    brightest: ("β Aquarii (Sadalsuud)", -5.571),
};

pub const NORMA: Constellation = Constellation {
    latin: "Norma",
    stars: &[(16.054, -49.23, 4.65), (16.331, -50.155, 4.02), (16.453, -47.55, 4.46), (16.108, -45.17, 4.72)],
    lines: &[(0, 1), (1, 2), (2, 3), (3, 0)],
    brightest: ("γ² Normae", -50.155),
};

/// `CONSTELLATIONS[ROOM_CONSTELLATION[id]]`.
pub fn of_room(id: &str) -> &'static Constellation {
    match id {
        "weighbridge" => &LIBRA,
        "hall" => &FORNAX,
        "bath" => &AQUARIUS,
        _ => &NORMA,
    }
}

const GOTEBORG: (f64, f64) = (57.7072, 11.9668);

fn rad(d: f64) -> f64 {
    d * PI / 180.0
}

fn r2(n: f64) -> f64 {
    (n * 100.0 + 0.5).floor() / 100.0
}

/// `chartPoints`: the stars laid flat in a box, east to the left: x, y, magnitude.
pub fn chart_points(c: &Constellation, w: f64, h: f64, pad: f64) -> Vec<(f64, f64, f64)> {
    let mean = c.stars.iter().map(|s| s.1).sum::<f64>() / c.stars.len() as f64;
    let k = rad(mean).cos();
    let raw: Vec<(f64, f64, f64)> = c.stars.iter().map(|s| (-s.0 * 15.0 * k, -s.1, s.2)).collect();
    let low = |f: &dyn Fn(&(f64, f64, f64)) -> f64| raw.iter().map(f).fold(f64::INFINITY, f64::min);
    let high = |f: &dyn Fn(&(f64, f64, f64)) -> f64| raw.iter().map(f).fold(f64::NEG_INFINITY, f64::max);
    let (x0, x1, y0, y1) = (low(&|p| p.0), high(&|p| p.0), low(&|p| p.1), high(&|p| p.1));
    let scale = ((w - pad * 2.0) / (x1 - x0).max(1e-6)).min((h - pad * 2.0) / (y1 - y0).max(1e-6));
    let ox = (w - (x1 - x0) * scale) / 2.0;
    let oy = (h - (y1 - y0) * scale) / 2.0;
    raw.iter().map(|p| (r2(ox + (p.0 - x0) * scale), r2(oy + (p.1 - y0) * scale), p.2)).collect()
}

/// How high a star of this declination climbs over Göteborg.
pub fn highest_altitude(dec: f64) -> f64 {
    90.0 - (GOTEBORG.0 - dec).abs()
}

/// NOAA's general solar position, geometric, at an instant.
fn sun_altitude(ms: i64) -> f64 {
    let day = ms.div_euclid(86_400_000);
    let y = super::kitchen_pass::civil(day).y;
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let doy = (day - days(Ymd { y, m: 1, d: 1 }) + 1) as f64;
    let hour = (ms.rem_euclid(86_400_000) / 1000) as f64 / 3600.0;
    let g = 2.0 * PI / if leap { 366.0 } else { 365.0 } * (doy - 1.0 + (hour - 12.0) / 24.0);
    let eqtime = 229.18
        * (0.000075 + 0.001868 * g.cos()
            - 0.032077 * g.sin()
            - 0.014615 * (2.0 * g).cos()
            - 0.040849 * (2.0 * g).sin());
    let decl = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2.0 * g).cos()
        + 0.000907 * (2.0 * g).sin()
        - 0.002697 * (3.0 * g).cos()
        + 0.00148 * (3.0 * g).sin();
    let tst = hour * 60.0 + eqtime + 4.0 * GOTEBORG.1;
    let ha = rad(tst / 4.0 - 180.0);
    let phi = rad(GOTEBORG.0);
    let cos_z = phi.sin() * decl.sin() + phi.cos() * decl.cos() * ha.cos();
    90.0 - cos_z.clamp(-1.0, 1.0).acos() * 180.0 / PI
}

/// The sun's altitude at 19:00 Stockholm time on a date, to one decimal.
fn at_seven(day: Ymd) -> f64 {
    let noon = days(day) * 86_400_000 + 12 * 3_600_000;
    let at = days(day) * 86_400_000 + (19 * 60 - stockholm_offset(noon)) * 60_000;
    (sun_altitude(at) * 10.0 + 0.5).floor() / 10.0
}

#[derive(Clone, Copy)]
pub struct SevenPm {
    pub alt: f64,
    /// At 19:00 on 21 June and 21 December of that year.
    pub june: f64,
    pub december: f64,
}

/// `lightFor`: the twilight band, as the end of its key (`rooms.max.band*`).
pub fn light(alt: f64) -> usize {
    [6.0, 0.0, -6.0, -12.0, -18.0].iter().position(|&low| alt >= low).unwrap_or(5)
}

/// `sevenPmAt`.
pub fn seven_pm(ms: i64) -> SevenPm {
    let day = stockholm(ms).0;
    SevenPm {
        alt: at_seven(day),
        june: at_seven(Ymd { y: day.y, m: 6, d: 21 }),
        december: at_seven(Ymd { y: day.y, m: 12, d: 21 }),
    }
}
