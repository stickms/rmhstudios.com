//! The person and what they wear: the figure (`lib/fashion/figure.ts`), the coverage of each garment
//! (`garments.ts`), the hull that turns coverage into surface (`garment-hull.ts`) and the loft it is stitched by
//! (`lib/loft/grid.ts`).

use std::f64::consts::TAU;

use crate::data::{DEFAULT_FIGURE, Figure};

pub type V3 = [f64; 3];

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn scale(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn unit(a: V3) -> V3 {
    let length = dot(a, a).sqrt();
    if length > 0.0 { scale(a, 1.0 / length) } else { a }
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/* ── the figure ── */

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Seg {
    Head,
    Neck,
    Torso,
    UpperArm,
    Forearm,
    Hand,
    Thigh,
    Shin,
    Foot,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Centre,
    Left,
    Right,
}

#[derive(Clone, Copy)]
struct Node {
    t: f64,
    p: V3,
    rx: f64,
    rz: f64,
}

fn n(t: f64, p: V3, rx: f64, rz: f64) -> Node {
    Node { t, p, rx, rz }
}

pub struct Segment {
    pub id: Seg,
    pub side: Side,
    nodes: Vec<Node>,
    pub round: f64,
    cap_start: bool,
}

pub fn normalise(spec: Figure) -> Figure {
    let finite = |v: f64, d: f64| if v.is_finite() { v } else { d };
    Figure {
        height: finite(spec.height, DEFAULT_FIGURE.height).clamp(crate::data::HEIGHT_MIN, crate::data::HEIGHT_MAX),
        build: finite(spec.build, DEFAULT_FIGURE.build).clamp(0.0, 1.0),
        taper: finite(spec.taper, DEFAULT_FIGURE.taper).clamp(0.0, 1.0),
    }
}

/// Every segment of the figure: the centre ones, then the left, then the right.
pub fn figure(input: Figure) -> Vec<Segment> {
    let spec = normalise(input);
    let h = spec.height;
    let girth = |a: f64, b: f64| lerp(a, b, spec.build) * h;
    let (crown, chin, shoulder, chest, waist) = (h, 0.867 * h, 0.818 * h, 0.73 * h, 0.63 * h);
    let (hip, crotch, knee, ankle) = (0.53 * h, 0.475 * h, 0.285 * h, 0.045 * h);
    let t = spec.taper - 0.5;
    let shoulder_w = girth(0.105, 0.135) * (1.0 + 0.18 * t);
    let chest_w = girth(0.088, 0.122) * (1.0 + 0.12 * t);
    let waist_w = girth(0.072, 0.108) * (1.0 - 0.14 * t);
    let hip_w = girth(0.088, 0.116) * (1.0 - 0.06 * t);
    let chest_d = girth(0.05, 0.07);
    let waist_d = girth(0.042, 0.062);
    let hip_d = girth(0.048, 0.066);

    let centre = |id, round, cap_start, nodes| Segment { id, side: Side::Centre, nodes, round, cap_start };
    let head_w = girth(0.044, 0.05);
    let head_d = girth(0.052, 0.058);
    let head_mid = (chin + crown) / 2.0;
    let neck = girth(0.021, 0.028);
    let mut out = vec![
        centre(
            Seg::Head,
            2.2,
            true,
            vec![
                n(0.0, [0.0, chin, 0.004], 0.0, 0.0),
                n(0.18, [0.0, lerp(chin, head_mid, 0.36), 0.006], head_w * 0.72, head_d * 0.78),
                n(0.5, [0.0, head_mid, 0.004], head_w, head_d),
                n(0.82, [0.0, lerp(head_mid, crown, 0.64), -0.002], head_w * 0.86, head_d * 0.88),
                n(1.0, [0.0, crown, -0.006], 0.0, 0.0),
            ],
        ),
        centre(
            Seg::Neck,
            2.1,
            false,
            vec![
                n(0.0, [0.0, shoulder - 0.01 * h, 0.004], neck * 1.18, neck * 1.2),
                n(1.0, [0.0, chin + 0.004 * h, 0.006], neck, neck * 1.02),
            ],
        ),
        centre(
            Seg::Torso,
            3.1,
            true,
            vec![
                n(0.0, [0.0, hip - 0.035 * h, 0.0], hip_w * 0.72, hip_d * 0.76),
                n(0.14, [0.0, hip, 0.0], hip_w, hip_d),
                n(0.42, [0.0, waist, -0.004 * h], waist_w, waist_d),
                n(0.72, [0.0, chest, 0.006 * h], chest_w, chest_d),
                n(0.93, [0.0, shoulder, 0.002 * h], shoulder_w, chest_d * 0.9),
                n(1.0, [0.0, shoulder + 0.022 * h, 0.0], shoulder_w * 0.82, chest_d * 0.66),
            ],
        ),
    ];

    let arm_top = shoulder - 0.012 * h;
    let elbow = waist + 0.012 * h;
    let wrist = crotch + 0.02 * h;
    let shoulder_x = shoulder_w * 0.9;
    let elbow_x = shoulder_x + 0.055 * h;
    let wrist_x = elbow_x + 0.028 * h;
    let upper = girth(0.019, 0.028);
    let fore = girth(0.016, 0.023);
    let wr = girth(0.012, 0.016);
    let thigh = girth(0.033, 0.046);
    let kn = girth(0.024, 0.032);
    let calf = girth(0.024, 0.033);
    let an = girth(0.014, 0.018);

    let limbs: [(Seg, f64, Vec<Node>); 6] = [
        (
            Seg::UpperArm,
            2.2,
            vec![
                n(0.0, [shoulder_x, arm_top, 0.004], upper * 1.12, upper * 1.12),
                n(1.0, [elbow_x, elbow, -0.004], upper * 0.82, upper * 0.86),
            ],
        ),
        (
            Seg::Forearm,
            2.2,
            vec![n(0.0, [elbow_x, elbow, -0.004], fore, fore), n(1.0, [wrist_x, wrist, 0.006], wr, wr * 1.05)],
        ),
        (
            Seg::Hand,
            2.6,
            vec![
                n(0.0, [wrist_x, wrist, 0.006], wr * 1.05, wr * 0.9),
                n(0.55, [wrist_x + 0.004 * h, wrist - 0.05 * h, 0.008], wr * 1.3, wr * 0.72),
                n(1.0, [wrist_x + 0.006 * h, wrist - 0.105 * h, 0.008], wr * 0.5, wr * 0.4),
            ],
        ),
        (
            Seg::Thigh,
            2.3,
            vec![
                n(0.0, [hip_w * 0.5, hip - 0.02 * h, 0.0], thigh * 1.06, thigh * 1.1),
                n(1.0, [hip_w * 0.42, knee, 0.004], kn, kn * 1.05),
            ],
        ),
        (
            Seg::Shin,
            2.3,
            vec![
                n(0.0, [hip_w * 0.42, knee, 0.004], kn * 0.96, calf),
                n(0.42, [hip_w * 0.4, lerp(knee, ankle, 0.42), -0.006], calf, calf * 1.12),
                n(1.0, [hip_w * 0.38, ankle, 0.002], an, an * 1.1),
            ],
        ),
        (
            Seg::Foot,
            3.0,
            vec![
                n(0.0, [hip_w * 0.38, ankle, -0.028 * h], an * 1.05, an * 1.2),
                n(0.45, [hip_w * 0.38, ankle * 0.62, 0.03 * h], an * 1.2, an * 1.5),
                n(1.0, [hip_w * 0.36, ankle * 0.42, 0.098 * h], an * 0.9, an * 0.7),
            ],
        ),
    ];
    for (side, flip) in [(Side::Left, 1.0), (Side::Right, -1.0)] {
        for (id, round, nodes) in &limbs {
            let nodes = nodes.iter().map(|m| Node { p: [m.p[0] * flip, m.p[1], m.p[2]], ..*m }).collect();
            out.push(Segment { id: *id, side, nodes, round: *round, cap_start: false });
        }
    }
    out
}

/// A monotone cubic (Fritsch–Carlson) through the knots, clamped outside them.
fn spline(nodes: &[Node], y: impl Fn(&Node) -> f64, x: f64) -> f64 {
    let len = nodes.len();
    let (first, last) = (&nodes[0], &nodes[len - 1]);
    if x <= first.t {
        return y(first);
    }
    if x >= last.t {
        return y(last);
    }
    let h = |i: usize| nodes[i + 1].t - nodes[i].t;
    let delta = |i: usize| (y(&nodes[i + 1]) - y(&nodes[i])) / h(i);
    let slope = |i: usize| {
        if i == 0 {
            delta(0)
        } else if i == len - 1 {
            delta(len - 2)
        } else if delta(i - 1) * delta(i) <= 0.0 {
            0.0
        } else {
            let w1 = 2.0 * h(i) + h(i - 1);
            let w2 = h(i) + 2.0 * h(i - 1);
            (w1 + w2) / (w1 / delta(i - 1) + w2 / delta(i))
        }
    };
    let mut i = 0;
    while i < len - 2 && x > nodes[i + 1].t {
        i += 1;
    }
    let t = (x - nodes[i].t) / h(i);
    let (t2, t3) = (t * t, t * t * t);
    y(&nodes[i]) * (2.0 * t3 - 3.0 * t2 + 1.0)
        + slope(i) * h(i) * (t3 - 2.0 * t2 + t)
        + y(&nodes[i + 1]) * (-2.0 * t3 + 3.0 * t2)
        + slope(i + 1) * h(i) * (t3 - t2)
}

impl Segment {
    /// The spine point, half-width and half-depth at `t`.
    pub fn sample(&self, t: f64) -> (V3, f64, f64) {
        let at = |f: &dyn Fn(&Node) -> f64| spline(&self.nodes, f, t);
        ([at(&|m| m.p[0]), at(&|m| m.p[1]), at(&|m| m.p[2])], at(&|m| m.rx).max(0.0), at(&|m| m.rz).max(0.0))
    }

    /// The frame of a section standing across the spine at `t`: across and up.
    fn frame(&self, t: f64, eps: f64) -> (V3, V3) {
        let a = self.sample((t - eps).max(0.0)).0;
        let b = self.sample((t + eps).min(1.0)).0;
        let tangent = unit(sub(b, a));
        let reference = if tangent[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [0.0, 0.0, 1.0] };
        let right = unit(cross(reference, tangent));
        (right, unit(cross(tangent, right)))
    }
}

pub fn find(segments: &[Segment], id: Seg, side: Side) -> Option<&Segment> {
    segments.iter().find(|s| s.id == id && s.side == side)
}

/// How wide the standing figure is, from its far left to its far right.
pub fn width(segments: &[Segment]) -> f64 {
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    for segment in segments {
        for i in 0..=16 {
            let t = f64::from(i) / 16.0;
            let (p, rx, rz) = segment.sample(t);
            let (right, up) = segment.frame(t, 0.01);
            let extent = right[0].abs() * rx + up[0].abs() * rz;
            low = low.min(p[0] - extent);
            high = high.max(p[0] + extent);
        }
    }
    high - low
}

/* ── coverage ── */

#[derive(Clone, Copy)]
struct Piece {
    segment: Seg,
    from: f64,
    to: f64,
    scale: f64,
    flare_from: f64,
    flare_to: f64,
    bias: V3,
}

const fn p(segment: Seg, from: f64, to: f64) -> Piece {
    Piece { segment, from, to, scale: 1.0, flare_from: 0.0, flare_to: 0.0, bias: [0.0; 3] }
}

const fn shaped(segment: Seg, from: f64, to: f64, scale: f64, flare_from: f64, flare_to: f64, bias: V3) -> Piece {
    Piece { segment, from, to, scale, flare_from, flare_to, bias }
}

enum Sleeve {
    None,
    Full,
    Short,
    ThreeQuarter,
}

/// What a garment covers, and how square its section is.
fn coverage(id: &str) -> (Option<f64>, Vec<Piece>) {
    use Seg::{Foot, Forearm, Hand, Head, Neck, Shin, Thigh, Torso, UpperArm};
    let with = |mut list: Vec<Piece>, sleeve: Sleeve, legs: bool| {
        match sleeve {
            Sleeve::None => {}
            Sleeve::Full => list.extend([p(UpperArm, 0.0, 1.0), p(Forearm, 0.0, 0.92)]),
            Sleeve::Short => list.push(p(UpperArm, 0.0, 0.48)),
            Sleeve::ThreeQuarter => list.extend([p(UpperArm, 0.0, 1.0), p(Forearm, 0.0, 0.55)]),
        }
        if legs {
            list.extend([p(Thigh, 0.0, 1.0), p(Shin, 0.0, 0.96)]);
        }
        list
    };
    let top = |from: f64, sleeve: Sleeve| with(vec![p(Torso, from, 1.0)], sleeve, false);
    let skirted = |from: f64, to: f64, scale: f64, flare: f64| {
        vec![p(Torso, from, 1.0), shaped(Thigh, 0.0, to, scale, 0.0, flare, [0.0; 3])]
    };
    let flat = [0.0; 3];
    match id {
        "cap" => (Some(2.4), vec![p(Head, 0.52, 1.0), shaped(Head, 0.52, 0.6, 1.05, 0.0, 0.055, [0.0, 0.0, 0.055])]),
        "beanie" => (Some(2.2), vec![shaped(Head, 0.4, 1.0, 1.0, 0.006, 0.0, flat)]),
        "bucket-hat" => (Some(2.3), vec![p(Head, 0.5, 1.0), shaped(Head, 0.48, 0.56, 1.0, 0.075, 0.02, flat)]),
        "headband" => (None, vec![p(Head, 0.52, 0.66)]),
        "hood" => (
            Some(2.4),
            vec![shaped(Head, 0.34, 1.0, 1.12, 0.02, 0.0, flat), shaped(Neck, 0.0, 1.0, 1.5, 0.0, 0.0, flat)],
        ),
        "face-mask" => (None, vec![shaped(Head, 0.06, 0.34, 1.02, 0.0, 0.0, flat)]),
        "scarf" => (
            Some(2.2),
            vec![
                shaped(Neck, 0.0, 1.0, 1.0, 0.012, 0.0, flat),
                shaped(Torso, 0.9, 1.0, 0.5, 0.0, 0.0, [0.0, 0.0, 0.05]),
            ],
        ),
        "tank-top" => (None, vec![p(Torso, 0.26, 0.94)]),
        "t-shirt" => (None, top(0.22, Sleeve::Short)),
        "long-sleeve-tee" => (None, top(0.22, Sleeve::Full)),
        "polo-shirt" => (None, top(0.2, Sleeve::Short)),
        "shirt" => (Some(2.6), top(0.14, Sleeve::Full)),
        "blouse" => (None, with(vec![shaped(Torso, 0.16, 1.0, 1.0, 0.012, 0.0, flat)], Sleeve::ThreeQuarter, false)),
        "jumper" => (Some(2.3), top(0.16, Sleeve::Full)),
        "hoodie" => (Some(2.3), {
            let mut list = top(0.14, Sleeve::Full);
            list.push(shaped(Torso, 0.92, 1.0, 0.9, 0.0, 0.03, [0.0, 0.02, -0.05]));
            list
        }),
        "cardigan" => (None, top(0.1, Sleeve::Full)),
        "sweatshirt" => (Some(2.3), top(0.18, Sleeve::Full)),
        "jacket" => (Some(2.6), top(0.1, Sleeve::Full)),
        "blazer" => (Some(2.8), top(0.04, Sleeve::Full)),
        "coat" => (Some(2.5), with(skirted(0.0, 0.55, 1.75, 0.03), Sleeve::Full, false)),
        "parka" => (Some(2.4), with(skirted(0.0, 0.34, 1.7, 0.02), Sleeve::Full, false)),
        "raincoat" => (Some(2.5), with(skirted(0.0, 0.48, 1.8, 0.04), Sleeve::Full, false)),
        "gilet" => (Some(2.4), top(0.12, Sleeve::None)),
        "trousers" => (Some(2.4), with(vec![p(Torso, 0.0, 0.34)], Sleeve::None, true)),
        "jeans" => (Some(2.5), with(vec![p(Torso, 0.0, 0.32)], Sleeve::None, true)),
        "joggers" => (
            Some(2.2),
            vec![
                p(Torso, 0.0, 0.34),
                shaped(Thigh, 0.0, 1.0, 1.0, 0.014, 0.0, flat),
                shaped(Shin, 0.0, 0.9, 1.0, 0.012, -0.004, flat),
            ],
        ),
        "shorts" => (Some(2.4), vec![p(Torso, 0.0, 0.3), shaped(Thigh, 0.0, 0.55, 1.0, 0.0, 0.014, flat)]),
        "skirt" => (Some(2.2), vec![p(Torso, 0.0, 0.28), shaped(Thigh, 0.0, 0.5, 1.5, 0.0, 0.05, flat)]),
        "leggings" => (None, with(vec![p(Torso, 0.0, 0.3)], Sleeve::None, true)),
        "dress" => (Some(2.2), with(skirted(0.12, 0.62, 1.6, 0.06), Sleeve::Short, false)),
        "jumpsuit" => (Some(2.4), with(vec![p(Torso, 0.0, 1.0)], Sleeve::Full, true)),
        "socks" => (None, vec![p(Shin, 0.72, 1.0), p(Foot, 0.0, 0.9)]),
        "trainers" => (
            Some(2.8),
            vec![shaped(Shin, 0.88, 1.0, 1.0, 0.0, 0.008, flat), shaped(Foot, 0.0, 1.0, 1.0, 0.012, 0.0, flat)],
        ),
        "boots" => (
            Some(2.7),
            vec![shaped(Shin, 0.58, 1.0, 1.0, 0.01, 0.0, flat), shaped(Foot, 0.0, 1.0, 1.0, 0.012, 0.0, flat)],
        ),
        "dress-shoes" => (Some(3.0), vec![p(Shin, 0.93, 1.0), shaped(Foot, 0.0, 1.0, 1.0, 0.008, 0.0, flat)]),
        "sandals" => (Some(3.2), vec![shaped(Foot, 0.1, 0.95, 1.0, 0.006, 0.0, flat)]),
        "gloves" => (None, vec![p(Forearm, 0.88, 1.0), p(Hand, 0.0, 1.0)]),
        "watch" => (Some(3.0), vec![p(Forearm, 0.86, 0.94)]),
        "bracelet" => (None, vec![p(Forearm, 0.9, 0.94)]),
        "belt" => (Some(3.0), vec![p(Torso, 0.24, 0.32)]),
        "backpack" => (Some(2.8), vec![shaped(Torso, 0.5, 0.96, 0.72, 0.0, 0.0, [0.0, 0.0, -0.1])]),
        "tote-bag" => (Some(3.0), vec![shaped(Torso, 0.34, 0.72, 0.5, 0.0, 0.0, [0.24, -0.04, 0.02])]),
        "crossbody-bag" => (Some(2.8), vec![shaped(Torso, 0.36, 0.6, 0.44, 0.0, 0.0, [0.18, 0.0, 0.08])]),
        _ => (None, Vec::new()),
    }
}

/* ── the loft ── */

/// Points round each section.
const SAMPLES: usize = 20;
const RING_EVERY: usize = 2;
const MERIDIAN_EVERY: usize = 2;

/// One drawn surface: several lofted pieces under one set of buffers.
#[derive(Default)]
pub struct Mesh {
    pub positions: Vec<V3>,
    pub normals: Vec<V3>,
    /// From the chest to each vertex: the ripple's coordinate.
    pub rays: Vec<V3>,
    pub radii: Vec<f64>,
    pub indices: Vec<u16>,
    /// Minor, parallel, major: the order they are drawn in.
    pub cage: [Vec<u16>; 3],
}

fn signed_pow(v: f64, e: f64) -> f64 {
    if v.abs() < 1e-9 { 0.0 } else { v.signum() * v.abs().powf(e) }
}

/// Lofts one piece over one segment onto the end of `mesh`: the body's section plus the garment's thickness.
fn loft(mesh: &mut Mesh, segment: &Segment, piece: &Piece, offset: f64, round: f64, origin: V3) {
    let count = (8.0 + (piece.to - piece.from).abs() * 18.0).round().clamp(8.0, 26.0) as usize;
    let flip = if segment.side == Side::Right { -1.0 } else { 1.0 };
    let cap_from = piece.from <= 0.001 && segment.cap_start;
    let cap_to = piece.to >= 0.999 && matches!(segment.id, Seg::Head | Seg::Hand | Seg::Foot);
    let base = mesh.positions.len();
    let e = 2.0 / round.max(2.0);

    for i in 0..count {
        let u = i as f64 / (count - 1) as f64;
        let t = piece.from + (piece.to - piece.from) * u;
        let (spine, rx, rz) = segment.sample(t);
        let (right, up) = segment.frame(t, 0.004);
        let flare = piece.flare_from * (1.0 - u) + piece.flare_to * u;
        let pole = (cap_from && i == 0) || (cap_to && i == count - 1);
        let centre = add(spine, [piece.bias[0] * flip, piece.bias[1], piece.bias[2]]);
        let half = |r: f64| if pole { 0.0 } else { (r * piece.scale + offset + flare).max(0.0) };
        let (half_right, half_up) = (half(rx), half(rz));
        for r in 0..SAMPLES {
            let theta = r as f64 / SAMPLES as f64 * TAU;
            let across = half_right * signed_pow(theta.cos(), e);
            let rise = half_up * signed_pow(theta.sin(), e);
            mesh.positions.push(add(centre, add(scale(right, across), scale(up, rise))));
        }
    }

    for v in base..mesh.positions.len() {
        let d = sub(mesh.positions[v], origin);
        let length = dot(d, d).sqrt();
        let length = if length > 0.0 { length } else { 1.0 };
        mesh.rays.push(scale(d, 1.0 / length));
        mesh.radii.push(length);
    }

    for s in 0..count {
        for r in 0..SAMPLES {
            let at = |s: usize, r: usize| mesh.positions[base + s * SAMPLES + r % SAMPLES];
            let along = sub(at((s + 1).min(count - 1), r), at(s.saturating_sub(1), r));
            let round = sub(at(s, r + 1), at(s, r + SAMPLES - 1));
            let normal = cross(along, round);
            let ray = mesh.rays[base + s * SAMPLES + r];
            mesh.normals.push(if dot(normal, normal).sqrt() < 1e-7 {
                ray
            } else {
                let normal = unit(normal);
                if dot(normal, ray) < 0.0 { scale(normal, -1.0) } else { normal }
            });
        }
    }

    let v = |s: usize, r: usize| (base + s * SAMPLES + r % SAMPLES) as u16;
    for s in 0..count - 1 {
        for r in 0..SAMPLES {
            let (a, b, c, d) = (v(s, r), v(s, r + 1), v(s + 1, r), v(s + 1, r + 1));
            mesh.indices.extend([a, c, b, b, c, d]);
        }
    }
    let [minor, parallel, major] = &mut mesh.cage;
    for r in 0..SAMPLES {
        let is_major = r % (SAMPLES / 4) == 0;
        if !is_major && r % MERIDIAN_EVERY != 0 {
            continue;
        }
        let tier = if is_major { &mut *major } else { &mut *minor };
        for s in 0..count - 1 {
            tier.extend([v(s, r), v(s + 1, r)]);
        }
    }
    for s in (0..count).step_by(RING_EVERY) {
        for r in 0..SAMPLES {
            parallel.extend([v(s, r), v(s, r + 1)]);
        }
    }
}

/// Where the ripple's angles are measured from: the middle of the chest.
pub fn origin(segments: &[Segment]) -> V3 {
    find(segments, Seg::Torso, Side::Centre).map_or([0.0, 1.0, 0.0], |t| t.sample(0.62).0)
}

pub fn body(segments: &[Segment], origin: V3) -> Mesh {
    let mut mesh = Mesh::default();
    for segment in segments {
        loft(&mut mesh, segment, &p(segment.id, 0.0, 1.0), 0.0, segment.round, origin);
    }
    mesh
}

/// One garment on the figure. A piece naming a paired segment covers both sides.
pub fn garment(id: &str, offset: f64, segments: &[Segment], origin: V3) -> Mesh {
    let mut mesh = Mesh::default();
    let (round, pieces) = coverage(id);
    for piece in &pieces {
        for side in [Side::Centre, Side::Left, Side::Right] {
            let Some(segment) = find(segments, piece.segment, side) else { continue };
            loft(&mut mesh, segment, piece, offset, round.unwrap_or(segment.round), origin);
        }
    }
    mesh
}

/* ── trinkets ── */

fn ring(out: &mut Vec<V3>, centre: V3, right: V3, up: V3, radius: f64, samples: usize) {
    for i in 0..samples {
        for k in [i, i + 1] {
            let a = k as f64 / samples as f64 * TAU;
            out.push(add(centre, scale(add(scale(right, a.cos()), scale(up, a.sin())), radius)));
        }
    }
}

/// A wire accessory as pairs of points, or None for a garment that is a surface.
pub fn trinket(id: &str, segments: &[Segment]) -> Option<Vec<V3>> {
    if !matches!(id, "glasses" | "sunglasses" | "earrings" | "ring" | "necklace" | "chain") {
        return None;
    }
    let mut out = Vec::new();
    let head = find(segments, Seg::Head, Side::Centre);
    let x = [1.0, 0.0, 0.0];
    let y = [0.0, 1.0, 0.0];
    let z = [0.0, 0.0, 1.0];
    match id {
        "glasses" | "sunglasses" => {
            if let Some(head) = head {
                let (brow, rx, rz) = head.sample(0.44);
                let lens = rx * 0.44;
                let front = brow[2] + rz * 0.94;
                let level = brow[1];
                for side in [-1.0, 1.0] {
                    let c = [side * rx * 0.46, level, front];
                    ring(&mut out, c, x, y, lens, 16);
                    if id == "sunglasses" {
                        ring(&mut out, c, x, y, lens * 0.62, 16);
                    }
                    out.extend([
                        [side * rx * 0.9, level, front - lens * 0.4],
                        [side * rx * 0.98, level, brow[2] - rz * 0.5],
                    ]);
                }
                out.extend([[-rx * 0.08, level, front], [rx * 0.08, level, front]]);
            }
        }
        "earrings" => {
            if let Some(head) = head {
                let (ear, rx, rz) = head.sample(0.46);
                for side in [-1.0, 1.0] {
                    ring(&mut out, [side * rx, ear[1] - rz * 0.16, ear[2] - rz * 0.1], z, y, rx * 0.16, 12);
                }
            }
        }
        "necklace" | "chain" => {
            if let Some(torso) = find(segments, Seg::Torso, Side::Centre) {
                let drop = if id == "necklace" { 0.86 } else { 0.8 };
                let (s, rx, rz) = torso.sample(drop);
                ring(&mut out, s, x, z, rx.max(rz) * 0.78, 26);
                if id == "necklace" {
                    let (pendant, _, depth) = torso.sample(drop - 0.06);
                    ring(&mut out, [0.0, pendant[1], pendant[2] + depth], x, y, rx * 0.09, 10);
                }
            }
        }
        _ => {
            if let Some(hand) = find(segments, Seg::Hand, Side::Left) {
                let (s, rx, _) = hand.sample(0.72);
                ring(&mut out, [s[0] + rx * 0.5, s[1], s[2]], y, z, rx * 0.3, 12);
            }
        }
    }
    Some(out)
}
