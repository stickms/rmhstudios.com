//! What the server draws from and the script computes with: the fleet (`bodies.rs`), the sections a body is lofted
//! from (`lib/rideshare/car-hull.ts`) and the tariff (`lib/rideshare/geo.ts`, `lib/rmh-cars/meter.ts`).

mod bodies;
pub use bodies::BODIES;

pub struct Section {
    pub t: f64,
    pub half_width: f64,
    pub top: f64,
    pub floor: f64,
    pub round: f64,
    pub crown: f64,
}

pub struct Axle {
    pub t: f64,
    pub half_track: f64,
    pub radius: f64,
}

pub struct Rotor {
    pub y: f64,
    pub t: f64,
    pub radius: f64,
    /// Only the script reads it.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub blades: u32,
}

pub struct Body {
    pub slug: &'static str,
    pub name: &'static str,
    pub seats: usize,
    pub multiplier: f64,
    pub eta: (u32, u32),
    pub length: f64,
    /// Only the script reads it.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub accent: f64,
    pub sections: &'static [Section],
    pub axles: &'static [Axle],
    pub rotor: Option<Rotor>,
}

pub fn index_of(slug: &str) -> Option<usize> {
    BODIES.iter().position(|body| body.slug == slug)
}

/// A number as JavaScript prints it in the ranges drawn here.
pub fn js(n: f64) -> String {
    if n == 0.0 { "0".into() } else { n.to_string() }
}

/// `Math.round`.
pub fn round(n: f64) -> f64 {
    (n + 0.5).floor()
}

/// To the millimetre.
pub fn r3(n: f64) -> f64 {
    round(n * 1000.0) / 1000.0
}

/// A number with its decimal mark in the reader's language. Nothing drawn here reaches a thousand.
pub fn number(language: &str, n: f64) -> String {
    let said = js(n);
    if ["es", "fr", "pt", "ru"].iter().any(|code| language.starts_with(code)) { said.replace('.', ",") } else { said }
}

/* ── the sections ── */

/// The monotone cubic of `lib/loft/grid.ts`.
fn spline(sections: &[Section], field: impl Fn(&Section) -> f64, x: f64) -> f64 {
    let n = sections.len();
    let xs = |i: usize| sections[i].t;
    let ys = |i: usize| field(&sections[i]);
    if x <= xs(0) {
        return ys(0);
    }
    if x >= xs(n - 1) {
        return ys(n - 1);
    }
    let h = |i: usize| xs(i + 1) - xs(i);
    let delta = |i: usize| (ys(i + 1) - ys(i)) / h(i);
    let slope = |i: usize| {
        if i == 0 {
            delta(0)
        } else if i == n - 1 {
            delta(n - 2)
        } else if delta(i - 1) * delta(i) <= 0.0 {
            0.0
        } else {
            let (w1, w2) = (2.0 * h(i) + h(i - 1), h(i) + 2.0 * h(i - 1));
            (w1 + w2) / (w1 / delta(i - 1) + w2 / delta(i))
        }
    };
    let mut i = 0;
    while i < n - 2 && x > xs(i + 1) {
        i += 1;
    }
    let t = (x - xs(i)) / h(i);
    let (t2, t3) = (t * t, t * t * t);
    ys(i) * (2.0 * t3 - 3.0 * t2 + 1.0)
        + slope(i) * h(i) * (t3 - 2.0 * t2 + t)
        + ys(i + 1) * (-2.0 * t3 + 3.0 * t2)
        + slope(i + 1) * h(i) * (t3 - t2)
}

/// The cross-section at `t` (0 the nose, 1 the tail).
pub fn section_at(body: &Body, t: f64) -> Section {
    let s = body.sections;
    Section {
        t,
        half_width: spline(s, |s| s.half_width, t).max(0.0),
        top: spline(s, |s| s.top, t),
        floor: spline(s, |s| s.floor, t),
        round: spline(s, |s| s.round, t).max(2.0),
        crown: spline(s, |s| s.crown, t).max(0.0),
    }
}

/// Where the rotor's hub stands: along the body, and above the ground.
pub fn rotor_hub(body: &Body, rotor: &Rotor) -> (f64, f64) {
    (body.length * (0.5 - rotor.t), rotor.y)
}

/// Each wheel: along, up, across, and its radius.
pub fn wheels(body: &Body) -> Vec<(f64, f64, f64, f64)> {
    let mut out = Vec::new();
    for axle in body.axles {
        let x = body.length * (0.5 - axle.t);
        let sides: &[f64] = if axle.half_track == 0.0 { &[0.0] } else { &[1.0, -1.0] };
        out.extend(sides.iter().map(|side| (x, axle.radius, side * axle.half_track, axle.radius)));
    }
    out
}

/* ── the showroom's figures (`lib/rmh-cars/specs.ts`) ── */

pub struct Dimensions {
    pub length: f64,
    pub width: f64,
    pub height: f64,
    pub wheelbase: f64,
    pub wheel: f64,
    pub rotor: Option<f64>,
}

pub fn dimensions(body: &Body) -> Dimensions {
    let round2 = |n: f64| round(n * 100.0) / 100.0;
    let half_width = body.sections.iter().fold(0.0_f64, |m, s| m.max(s.half_width));
    let crown = body.sections.iter().fold(0.0_f64, |m, s| m.max(s.top));
    let first = body.axles.iter().fold(f64::INFINITY, |m, a| m.min(a.t));
    let last = body.axles.iter().fold(f64::NEG_INFINITY, |m, a| m.max(a.t));
    let wheelbase = if body.axles.len() > 1 { (last - first) * body.length } else { 0.0 };
    Dimensions {
        length: round2(body.length),
        width: round2(half_width * 2.0),
        height: round2(crown.max(body.rotor.as_ref().map_or(0.0, |r| r.y))),
        wheelbase: round2(wheelbase),
        wheel: round2(body.axles.iter().fold(0.0_f64, |m, a| m.max(a.radius)) * 2.0),
        rotor: body.rotor.as_ref().map(|r| round2(r.radius * 2.0)),
    }
}

pub fn metres(m: f64) -> String {
    format!("{m:.2}\u{2009}m")
}

/* ── the tariff ── */

pub const BASE_CENTS: f64 = 250.0;
pub const PER_KM_CENTS: f64 = 120.0;
pub const PER_MIN_CENTS: f64 = 22.0;
pub const MINIMUM_CENTS: f64 = 400.0;
pub const SERVICE_FEE_RATE: f64 = 0.2;
pub const INSURANCE_RATE: f64 = 0.06;
pub const INSURANCE_MIN_CENTS: f64 = 100.0;
pub const MAX_TIP_CENTS: f64 = 50_000.0;
pub const TIP_PERCENTS: [f64; 3] = [0.1, 0.15, 0.2];
/// How long after a trip it can be reported (`lib/rideshare/report-window.ts`).
pub const REPORT_WINDOW_DAYS: u32 = 30;
/// The city speed the kerb meter assumes, km/h.
pub const RANK_KMH: f64 = 30.0;

/// The three reference trips: metres and seconds (`components/rmh-cars/trips.ts`).
pub const SAMPLE_TRIPS: [(f64, f64); 3] = [(3000.0, 480.0), (8000.0, 1080.0), (20000.0, 2100.0)];

/// The total of `fareBreakdown`, in cents.
pub fn fare(metres: f64, seconds: f64, multiplier: f64) -> f64 {
    let raw = (BASE_CENTS + PER_KM_CENTS * (metres / 1000.0) + PER_MIN_CENTS * (seconds / 60.0)) * multiplier;
    MINIMUM_CENTS.max(round(raw))
}

pub fn usd(cents: f64) -> String {
    format!("${:.2}", cents / 100.0)
}

/// The tariff page's reading (`meterReading`).
pub struct Reading {
    pub flag: f64,
    pub distance: f64,
    pub time: f64,
    pub subtotal: f64,
    pub by_class: f64,
    pub total: f64,
    /// Only the script reads it.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub minimum: bool,
}

pub fn reading(km: f64, minutes: f64, multiplier: f64) -> Reading {
    let (flag, distance, time) = (BASE_CENTS, round(PER_KM_CENTS * km), round(PER_MIN_CENTS * minutes));
    let subtotal = flag + distance + time;
    let by_class = round(subtotal * multiplier);
    Reading {
        flag,
        distance,
        time,
        subtotal,
        by_class,
        total: fare(km * 1000.0, minutes * 60.0, multiplier),
        minimum: by_class < MINIMUM_CENTS,
    }
}

/// The lit segments of each digit of the meter.
pub const SEGMENTS: [&str; 10] =
    ["abcdef", "bc", "abged", "abgcd", "fgbc", "afgcd", "afgedc", "abc", "abcdefg", "abcdfg"];

/// The display's six cells: leading zeros blank, the dollars digit always shown, all nines when too big.
pub fn meter_digits(cents: f64) -> [Option<usize>; 6] {
    let value = round(cents).clamp(0.0, 999_999.0) as usize;
    let mut cells = [None; 6];
    let mut rest = value;
    for (i, cell) in cells.iter_mut().enumerate().rev() {
        if rest > 0 || i >= 3 {
            *cell = Some(rest % 10);
        }
        rest /= 10;
    }
    cells
}

/// Whether a driver's vehicle fits a class (`fits` in `OwnershipPage.tsx`).
pub fn fits(slug: &str, class_seats: usize, kind: &str, seats: usize) -> bool {
    match slug {
        "bike" => kind == "ebike",
        "heli" => kind == "heli" && seats >= class_seats,
        _ => {
            let car = matches!(kind, "petrol" | "hybrid" | "electric");
            car && seats >= class_seats && (slug != "green" || kind != "petrol")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_meter_is_the_apps_sum() {
        assert_eq!(usd(reading(8.0, 18.0, 1.0).total), "$16.06");
        assert_eq!(usd(fare(3000.0, 480.0, 0.55)), "$4.32");
        assert!(reading(1.0, 1.0, 0.55).minimum);
        assert_eq!(meter_digits(1606.0), [None, None, Some(1), Some(6), Some(0), Some(6)]);
        assert_eq!(meter_digits(5.0), [None, None, None, Some(0), Some(0), Some(5)]);
    }

    #[test]
    fn a_car_fits_its_class() {
        assert!(fits("x", 4, "petrol", 4));
        assert!(!fits("green", 4, "petrol", 4));
        assert!(!fits("xl", 6, "hybrid", 4));
        assert!(fits("bike", 1, "ebike", 1));
    }
}
