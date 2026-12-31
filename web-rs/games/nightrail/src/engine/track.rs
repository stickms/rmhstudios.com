//! The track curve (`track.ts`): what the rules ask of it at a point, and its shape in the world for the picture.

use super::tables::{Level, Segment};

/// Spacing of the baked centre line, metres.
pub const BAKE_STEP: f64 = 4.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    pub curvature: f64,
    pub grade: f64,
    pub bank: f64,
}

pub fn length(segments: &[Segment]) -> f64 {
    segments.iter().fold(0.0, |total, segment| total + segment.length)
}

/// The curve's own facts at arc length `s`, held at both ends.
pub fn sample(segments: &[Segment], s: f64) -> Sample {
    let mut remaining = s;
    let mut found = segments.last();
    for segment in segments {
        if remaining < segment.length {
            found = Some(segment);
            break;
        }
        remaining -= segment.length;
    }
    found.map_or_else(Sample::default, |seg| Sample { curvature: seg.curvature, grade: seg.grade, bank: seg.bank })
}

/// A point of the centre line in the world: +X east, +Y up, +Z north.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub s: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub heading: f64,
    pub bank: f64,
    pub grade: f64,
    pub curvature: f64,
}

/// The curve as a line of points, made once for a level.
pub fn bake(level: &Level) -> Vec<Point> {
    let segments: &[Segment] = &level.segments;
    let total = length(segments);
    let mut points = Vec::new();
    let (mut x, mut y, mut z, mut heading) = (0.0, 0.0, 0.0, 0.0_f64);
    let mut s = 0.0;
    while s <= total {
        let at = sample(segments, s);
        points.push(Point { s, x, y, z, heading, bank: at.bank, grade: at.grade, curvature: at.curvature });
        let ds = BAKE_STEP.min(total - s);
        if ds <= 0.0 {
            break;
        }
        x += heading.sin() * ds;
        z += heading.cos() * ds;
        y += at.grade * ds;
        heading += at.curvature * ds;
        s += BAKE_STEP;
    }
    points
}

/// The line at arc length `s`, between its points.
pub fn point(points: &[Point], s: f64) -> Point {
    let Some(last) = points.len().checked_sub(1) else { return Point::default() };
    let raw = s / BAKE_STEP;
    let i = (raw.floor().max(0.0) as usize).min(last);
    let j = last.min(i + 1);
    let t = (raw - i as f64).clamp(0.0, 1.0);
    let (Some(a), Some(b)) = (points.get(i), points.get(j)) else { return Point::default() };
    let mix = |a: f64, b: f64| a + (b - a) * t;
    Point {
        s,
        x: mix(a.x, b.x),
        y: mix(a.y, b.y),
        z: mix(a.z, b.z),
        heading: mix(a.heading, b.heading),
        bank: mix(a.bank, b.bank),
        grade: mix(a.grade, b.grade),
        curvature: mix(a.curvature, b.curvature),
    }
}

/// Where `(s, lateral, height)` is in the world, with the curve's heading and bank there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seat {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub heading: f64,
    pub bank: f64,
}

pub fn rail_position(points: &[Point], s: f64, lateral: f64, height: f64) -> Seat {
    let p = point(points, s);
    let (sin, cos) = p.heading.sin_cos();
    let lift = p.bank.sin() * lateral;
    Seat { x: p.x + cos * lateral, y: p.y + height + lift, z: p.z - sin * lateral, heading: p.heading, bank: p.bank }
}

/// Lateral offset of a rail on a track with `count` rails.
pub fn rail_offset(rail: u32, count: u32, spacing: f64) -> f64 {
    (f64::from(rail) - (f64::from(count) - 1.0) / 2.0) * spacing
}
