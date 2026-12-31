//! The debt terrain's, the four dimensions' and the globe's arithmetic (`hyper.ts`, `globe.ts`, `lib/globe.ts`,
//! `lib/fluid.ts`).

use std::f64::consts::TAU;

use super::debt::category_index;
use super::stats::{Grid, value_now};

/// `xy xz yz xw yw zw`, and the two coordinates each mixes.
pub const PLANES: [(&str, usize, usize); 6] =
    [("xy", 0, 1), ("xz", 0, 2), ("yz", 1, 2), ("xw", 0, 3), ("yw", 1, 3), ("zw", 2, 3)];
/// Radians a second, for the three planes through `w`.
pub const RATES: [f64; 6] = [0.0, 0.0, 0.0, 0.19, 0.11, 0.07];
pub const MEASURES: [&str; 6] = ["time", "category", "count", "principal", "accrued", "average"];
/// `time`, `accrued`, `category`, `count`.
pub const BINDING: [usize; 4] = [0, 4, 1, 2];

pub fn advance(rotation: &mut [f64; 6], dt: f64) {
    for (angle, rate) in rotation.iter_mut().zip(RATES) {
        if rate != 0.0 {
            *angle = (*angle + rate * dt) % TAU;
        }
    }
}

pub struct Projected {
    pub x: f64,
    pub y: f64,
    pub depth: f64,
    pub scale: f64,
    pub w: f64,
}

/// Turns a point in four dimensions, then divides twice.
pub fn project(point: [f64; 4], rotation: &[f64; 6], radius: f64) -> Projected {
    let mut p = point;
    for ((_, a, b), angle) in PLANES.iter().zip(rotation) {
        if *angle != 0.0 {
            let (sin, cos) = angle.sin_cos();
            let (va, vb) = (p[*a], p[*b]);
            p[*a] = va * cos - vb * sin;
            p[*b] = va * sin + vb * cos;
        }
    }
    let four = 2.6 / (2.6 - p[3]).max(0.35);
    let (x, y, z) = (p[0] * four, p[1] * four, p[2] * four);
    let three = 3.4 / (3.4 - z).max(0.35);
    Projected { x: x * three * radius, y: -(y * three * radius), depth: z, scale: four * three, w: p[3] }
}

/// The 32 edges of the tesseract: two corners, and the coordinate they differ in.
pub fn edges() -> Vec<(usize, usize, usize)> {
    let mut out = Vec::with_capacity(32);
    for a in 0..16 {
        for bit in 0..4 {
            let b = a ^ (1 << bit);
            if b > a {
                out.push((a, b, bit));
            }
        }
    }
    out
}

pub fn corner(i: usize) -> [f64; 4] {
    std::array::from_fn(|axis| if i & (1 << axis) != 0 { 1.0 } else { -1.0 })
}

/// One full cell of the grid as a point: its six measures, each from -1 to 1, and what the readout says.
#[derive(Clone, Debug)]
pub struct Datum {
    pub measures: [f64; 6],
    pub category: usize,
    pub start_ms: f64,
    pub count: f64,
    pub principal: f64,
    pub accrued: f64,
}

fn normalise(value: f64, min: f64, max: f64, log: bool) -> f64 {
    if max <= min {
        return 0.0;
    }
    if log {
        let lo = min.max(1.0).log10();
        let hi = max.max(10.0).log10();
        if hi <= lo {
            return 0.0;
        }
        return (value.max(1.0).log10() - lo) / (hi - lo) * 2.0 - 1.0;
    }
    (value - min) / (max - min) * 2.0 - 1.0
}

pub fn hyper_data(grid: &Grid, at_ms: f64) -> Vec<Datum> {
    let mut out: Vec<Datum> = grid
        .cells
        .iter()
        .enumerate()
        .filter(|(_, cell)| cell.count != 0.0)
        .map(|(i, cell)| {
            let category = category_index(&cell.category);
            let accrued = value_now(cell.basis_cents, at_ms);
            Datum {
                measures: [
                    (i / 8) as f64,
                    category as f64,
                    cell.count,
                    cell.principal_cents,
                    accrued,
                    cell.principal_cents / cell.count.max(1.0),
                ],
                category,
                start_ms: cell.start_ms,
                count: cell.count,
                principal: cell.principal_cents,
                accrued,
            }
        })
        .collect();
    let extent: [(f64, f64); 6] = std::array::from_fn(|m| match m {
        0 => (0.0, (grid.months.len().max(1) - 1) as f64),
        1 => (0.0, 7.0),
        _ if out.is_empty() => (0.0, 0.0),
        _ => out
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), d| (lo.min(d.measures[m]), hi.max(d.measures[m]))),
    });
    for datum in &mut out {
        for (m, (min, max)) in extent.iter().enumerate() {
            datum.measures[m] = normalise(datum.measures[m], *min, *max, m > 1);
        }
    }
    out
}

pub const GLOBE_PERSP: f64 = 3.1;
pub const LAT_SPAN_DEG: f64 = 54.0;
pub const PITCH_LIMIT: f64 = 62.0;
pub const MERIDIANS: [f64; 6] = [0.0, 30.0, 60.0, 90.0, 120.0, 150.0];
pub const PARALLELS: [f64; 7] = [-60.0, -40.0, -20.0, 0.0, 20.0, 40.0, 60.0];
pub const RING_SAMPLES: usize = 64;
pub const RIPPLE_LIFE: f64 = 1.15;
const RIPPLE_SPEED: f64 = 3.4;

pub fn globe_k(z: f64) -> f64 {
    GLOBE_PERSP / (GLOBE_PERSP - z * 0.5)
}

/// The direction of a place: x right, y down, z to the viewer.
pub fn anchor(lat_deg: f64, lon_deg: f64) -> [f64; 3] {
    let (lat, lon) = (lat_deg.to_radians(), lon_deg.to_radians());
    [lat.cos() * lon.sin(), -lat.sin(), lat.cos() * lon.cos()]
}

pub fn category_latitude(index: usize) -> f64 {
    LAT_SPAN_DEG - 2.0 * LAT_SPAN_DEG * index as f64 / 7.0
}

pub fn time_longitude(index: usize, count: usize) -> f64 {
    if count <= 1 { 0.0 } else { -180.0 + 360.0 * index as f64 / count as f64 }
}

pub fn lift(value: f64, max: f64) -> f64 {
    if !(max > 0.0 && value > 0.0) { 0.02 } else { 0.02 + (value / max).sqrt() * 0.42 }
}

pub fn ripple_wave(age: f64, distance: f64) -> f64 {
    if !(0.0..RIPPLE_LIFE).contains(&age) || !distance.is_finite() {
        return 0.0;
    }
    let q = (distance - RIPPLE_SPEED * age) / 0.34;
    if !(-4.0..=4.0).contains(&q) {
        return 0.0;
    }
    let decay = 1.0 - age / RIPPLE_LIFE;
    0.055 * (1.0 - q * q) * (-0.5 * q * q).exp() * decay * decay
}

pub fn ripple_front(age: f64) -> f64 {
    age.max(0.0) * RIPPLE_SPEED
}

/// The place on the near face that is drawn at `x`, `y` (in radii).
pub fn unproject(x: f64, y: f64) -> Option<[f64; 3]> {
    let r2 = x * x + y * y;
    if r2.is_nan() || r2 > 1.0 {
        return None;
    }
    let mut z = (1.0 - r2).sqrt();
    let (mut px, mut py) = (x, y);
    for _ in 0..8 {
        let k = globe_k(z);
        (px, py) = (x / k, y / k);
        let planar = px * px + py * py;
        if planar >= 1.0 {
            return None;
        }
        z = (1.0 - planar).sqrt();
    }
    Some([px, py, z])
}

pub fn unrotate(v: [f64; 3], yaw_deg: f64, pitch_deg: f64) -> [f64; 3] {
    let (sy, cy) = yaw_deg.to_radians().sin_cos();
    let (sp, cp) = pitch_deg.to_radians().sin_cos();
    let y1 = v[1] * cp + v[2] * sp;
    let z1 = -v[1] * sp + v[2] * cp;
    [v[0] * cy - z1 * sy, y1, v[0] * sy + z1 * cy]
}
