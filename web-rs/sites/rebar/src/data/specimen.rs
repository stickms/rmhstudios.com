//! `lib/rebar-rutabaga/specimen.ts`: the geometry of a course's specimen, from a seeded PRNG, so a course is drawn the
//! same on every visit and the same as the TypeScript draws it.

use std::f64::consts::PI;
use std::fmt::Write;

use super::menu::Technique;
use crate::organic::{Rng, js_round, num, rng};

/// FNV-1a, so a course id becomes a seed.
pub fn hash_id(id: &str) -> u32 {
    id.encode_utf16().fold(2_166_136_261_u32, |h, c| (h ^ u32::from(c)).wrapping_mul(16_777_619))
}

/// x, y, r.
pub type Disc = (f64, f64, f64);
/// x1, y1, x2, y2.
pub type Needle = (f64, f64, f64, f64);

#[derive(Default)]
pub struct SpecimenShape {
    pub discs: Vec<Disc>,
    pub needles: Vec<Needle>,
    pub dots: Vec<Disc>,
}

fn gauss(r: &mut Rng) -> f64 {
    let a = r.next();
    let b = r.next();
    (-2.0 * (1.0 - a).ln()).sqrt() * (2.0 * PI * b).cos()
}

/// Dart-throws discs into a circle of radius `limit`, largest first, none overlapping.
fn pack(r: &mut Rng, radii: &[f64], limit: f64, gap: f64) -> Vec<Disc> {
    let mut out: Vec<Disc> = Vec::new();
    for &radius in radii {
        for _ in 0..60 {
            let a = r.next() * PI * 2.0;
            let d = r.next().sqrt() * (limit - radius);
            let (x, y) = (a.cos() * d, a.sin() * d);
            if out.iter().all(|&(ox, oy, or)| (x - ox).hypot(y - oy) >= radius + or + gap) {
                out.push((x, y, radius));
                break;
            }
        }
    }
    out
}

/// About 220 bubbles with a log-normal size distribution.
fn foam(r: &mut Rng) -> Vec<Disc> {
    let mut radii: Vec<f64> = (0..260).map(|_| (0.04_f64.ln() + 0.55 * gauss(r)).exp().clamp(0.014, 0.13)).collect();
    radii.sort_by(|a, b| b.total_cmp(a));
    pack(r, &radii, 0.93, 0.006)
}

/// A tight pack of eighteen small pearls.
fn pearl_pack(r: &mut Rng) -> Vec<Disc> {
    let mut radii: Vec<f64> = (0..18).map(|_| 0.17 + r.next() * 0.07).collect();
    radii.sort_by(|a, b| b.total_cmp(a));
    pack(r, &radii, 0.92, 0.01)
}

/// Frost needles radiating from the rim.
fn needles(r: &mut Rng) -> Vec<Needle> {
    let n = 28;
    (0..n)
        .map(|i| {
            let a = (f64::from(i) + (r.next() - 0.5) * 0.7) / f64::from(n) * PI * 2.0;
            let len = 0.08 + r.next() * 0.17;
            (a.cos() * 0.98, a.sin() * 0.98, a.cos() * (0.98 + len), a.sin() * (0.98 + len))
        })
        .collect()
}

/// About 900 dots, dense at the edge and thin in the middle.
fn stipple(r: &mut Rng) -> Vec<Disc> {
    (0..900)
        .map(|_| {
            let a = r.next() * PI * 2.0;
            let d = 0.97 * (1.0 - 0.92 * r.next().powf(2.2));
            (a.cos() * d, a.sin() * d, 0.006 + r.next() * 0.009)
        })
        .collect()
}

/// Three hundred pearls of 2 mm heaped on a spoon, in pixels.
fn caviar_heap(r: &mut Rng) -> Vec<Disc> {
    let (n, radius, half_w, h) = (300, 2.5, 80.0, 60.0);
    let mut out: Vec<Disc> = Vec::new();
    let mut tries = 0;
    while out.len() < n && tries < 60_000 {
        tries += 1;
        let x = (r.next() * 2.0 - 1.0) * half_w;
        let dome = h * (1.0 - (x / half_w).powi(2)).max(0.0).powf(0.75);
        let y = -r.next() * dome;
        if out.iter().all(|&(ox, oy, _)| (x - ox).hypot(y - oy) >= radius * 1.5) {
            out.push((x, y, radius));
        }
    }
    out
}

/// Everything one course needs drawn, by technique.
pub fn specimen_shape(id: &str, technique: Technique) -> SpecimenShape {
    let mut r = rng(hash_id(id));
    let none = SpecimenShape::default();
    match technique {
        Technique::Direct => SpecimenShape { discs: caviar_heap(&mut r), ..none },
        Technique::FrozenReverse => SpecimenShape { needles: needles(&mut r), ..none },
        Technique::FluidGel => SpecimenShape { discs: pearl_pack(&mut r), ..none },
        Technique::Espuma => SpecimenShape { discs: foam(&mut r), ..none },
        Technique::Aerogel => SpecimenShape { dots: stipple(&mut r), ..none },
        Technique::Reverse => none,
    }
}

/// The course title's size in px from the sphere's diameter: 48 for 2 mm to 96 for 38 mm.
pub fn title_size(diameter_mm: i32) -> i32 {
    js_round(48.0 + 48.0 * f64::from(diameter_mm - 2) / 36.0) as i32
}

/// The weight axis from the serving temperature, 400 to 900.
pub fn weight_axis(temp_c: i32) -> i32 {
    (400 + 5 * temp_c).clamp(400, 900)
}

/// The largest of 10, 5, 2, 1 mm whose bar at `px_per_mm` fits in 130 px.
pub fn scale_bar_mm(px_per_mm: f64) -> i32 {
    [10, 5, 2, 1].into_iter().find(|&s| f64::from(s) * px_per_mm <= 130.0).unwrap_or(1)
}

/// Where the mercury stands, 0 to 1, on the -20 to 70 degree tube.
pub fn mercury_level(temp_c: i32) -> f64 {
    (f64::from(temp_c + 20) / 90.0).clamp(0.0, 1.0)
}

fn r2(n: f64) -> String {
    num(n, 100.0)
}

fn step(d: &mut String, first: bool, x: f64, y: f64) {
    let _ = write!(d, "{}{} {}", if first { 'M' } else { 'L' }, r2(x), r2(y));
}

/// One lump: an irregular polygon (at least 7 sides) round `cx, cy`.
pub fn lump_path(cx: f64, cy: f64, radius: f64, seed: u32, n: usize, wander: f64) -> String {
    let mut r = rng(seed);
    let k = n.max(7);
    let turn = r.next() * PI * 2.0;
    let mut d = String::new();
    for i in 0..k {
        let a = turn + (i as f64 + (r.next() - 0.5) * 0.5) / k as f64 * PI * 2.0;
        let rr = radius * (1.0 + (r.next() * 2.0 - 1.0) * wander);
        step(&mut d, i == 0, cx + a.cos() * rr, cy + a.sin() * rr);
    }
    d.push('Z');
    d
}

/// Many discs as one path of lumps, each its own seed. `scale` maps the disc's units to px.
pub fn lumps_path(discs: &[Disc], scale: f64, seed: u32, min_r: f64) -> String {
    discs
        .iter()
        .enumerate()
        .map(|(i, &(x, y, r))| {
            let big = r * scale > 6.0;
            lump_path(
                x * scale,
                y * scale,
                min_r.max(r * scale),
                seed.wrapping_add((i as u32).wrapping_mul(7919)),
                if big { 11 } else { 7 },
                if big { 0.24 } else { 0.4 },
            )
        })
        .collect()
}

/// Climate Crisis's YEAR axis from the serving temperature: cold is 2050, hot is 1979.
pub fn year_axis(temp_c: i32) -> i32 {
    let w = f64::from(weight_axis(temp_c));
    js_round(2050.0 - (w - 400.0) / 500.0 * (2050.0 - 1979.0)) as i32
}

/// The sphere's outline: a lumpy closed polygon whose mean radius is exactly `radius`. `t` is the breath's phase.
pub fn lobed_path(seed: u32, cx: f64, cy: f64, radius: f64, t: f64, n: usize, amp: f64, aspect: f64) -> String {
    let mut r = rng(seed ^ 0x51ed);
    let oct = [(3.0, 0.036, 0.31), (5.0, 0.022, -0.23), (8.0, 0.013, 0.47), (13.0, 0.007, -0.61)]
        .map(|(k, a, v)| (k, a * amp, v, r.next() * PI * 2.0));
    let teeth: Vec<f64> = (0..n).map(|_| (r.next() * 2.0 - 1.0) * 0.004 * amp).collect();
    let mut d = String::new();
    for (i, tooth) in teeth.iter().enumerate() {
        let th = i as f64 / n as f64 * PI * 2.0;
        let f = oct.iter().fold(1.0 + tooth, |f, &(k, a, v, p)| f + a * (k * th + p + v * t).sin());
        step(&mut d, i == 0, cx + th.cos() * radius * f * aspect, cy + th.sin() * radius * f);
    }
    d.push('Z');
    d
}

/// A thermometer tube as a soft, uneven column with a lumpy cap. Origin at the tube's top centre.
// 6.28 is what the TypeScript multiplies by.
#[allow(clippy::approx_constant)]
pub fn tube_path(seed: u32, w: f64, h: f64) -> String {
    let steps = 48;
    let mut r = rng(seed ^ 0x7ab3);
    let ph = [r.next() * 6.28, r.next() * 6.28, r.next() * 6.28, r.next() * 6.28];
    let wall =
        |u: f64, s: usize| w / 2.0 * (1.0 + 0.34 * (u * 9.0 + ph[s]).sin() + 0.18 * (u * 23.0 + ph[s + 2]).sin());
    let at = |i: i32| f64::from(i) / f64::from(steps);
    let mut pts: Vec<(f64, f64)> = (0..=steps).map(|i| (-wall(at(i), 0), at(i) * h)).collect();
    pts.extend((0..=steps).rev().map(|i| (wall(at(i), 1), at(i) * h)));
    for i in 1..9 {
        let a = f64::from(i) / 9.0 * PI;
        let x = a.cos() * (w / 2.0) * (1.0 + (r.next() - 0.5) * 0.3);
        let y = -a.sin() * (w * 0.6) * (1.0 + (r.next() - 0.5) * 0.4);
        pts.push((x, y));
    }
    let parts: Vec<String> = pts.iter().map(|&(x, y)| format!("{} {}", r2(x), r2(y))).collect();
    format!("M{}Z", parts.join("L"))
}
