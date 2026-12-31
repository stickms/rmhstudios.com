//! RMH Datacenter: the estate's figures and the arithmetic of its drawings, calculators and trip planner
//! (`lib/datacenter/`). No text is written here; callers format numbers, each with what its side has.

/// One campus (`lib/datacenter/campuses.ts`). Its words are the pages'.
pub struct Campus {
    pub id: &'static str,
    pub code: &'static str,
    pub region: &'static str,
    pub halls: u32,
    pub megawatts: u32,
    pub tier: &'static str,
    pub pue: f64,
    pub certs: &'static str,
    pub committed: f64,
    pub hall: Hall,
    pub opened: u32,
    pub carriers: u32,
    pub land_bank_mw: u32,
    pub supply: &'static str,
    pub renewable: f64,
    pub wue: f64,
    pub cooling: &'static str,
    pub heat_export_gwh: u32,
}

#[derive(Clone, Copy)]
pub struct Hall {
    pub length: f64,
    pub width: f64,
    pub height: f64,
    pub square: f64,
    pub pitch: f64,
}

#[allow(clippy::too_many_arguments)]
const fn hall(length: f64, width: f64, height: f64, square: f64, pitch: f64) -> Hall {
    Hall { length, width, height, square, pitch }
}

pub const CAMPUSES: [Campus; 6] = [
    Campus {
        id: "ash-01",
        code: "ASH-01",
        region: "us-east",
        halls: 4,
        megawatts: 62,
        tier: "Tier IV",
        pue: 1.09,
        certs: "SOC 2 Type II · ISO 27001 · PCI DSS · HIPAA",
        committed: 0.87,
        hall: hall(96.0, 38.0, 16.0, 7.0, 0.2),
        opened: 2014,
        carriers: 14,
        land_bank_mw: 60,
        supply: "solar-wind-ppa",
        renewable: 1.0,
        wue: 0.42,
        cooling: "rdhx",
        heat_export_gwh: 0,
    },
    Campus {
        id: "dub-02",
        code: "DUB-02",
        region: "eu-west",
        halls: 3,
        megawatts: 28,
        tier: "Tier III+",
        pue: 1.06,
        certs: "SOC 2 Type II · ISO 27001 · ISO 50001 · GDPR",
        committed: 0.71,
        hall: hall(74.0, 34.0, 14.0, 6.4, 0.24),
        opened: 2017,
        carriers: 9,
        land_bank_mw: 30,
        supply: "wind-ppa",
        renewable: 1.0,
        wue: 0.05,
        cooling: "free",
        heat_export_gwh: 0,
    },
    Campus {
        id: "sin-01",
        code: "SIN-01",
        region: "ap-southeast",
        halls: 2,
        megawatts: 18,
        tier: "Tier III+",
        pue: 1.28,
        certs: "SOC 2 Type II · ISO 27001 · MTCS Level 3",
        committed: 0.84,
        hall: hall(58.0, 32.0, 18.0, 7.6, 0.14),
        opened: 2019,
        carriers: 11,
        land_bank_mw: 12,
        supply: "solar-import",
        renewable: 0.7,
        wue: 0.12,
        cooling: "dlc",
        heat_export_gwh: 0,
    },
    Campus {
        id: "fra-03",
        code: "FRA-03",
        region: "eu-central",
        halls: 3,
        megawatts: 22,
        tier: "Tier III+",
        pue: 1.11,
        certs: "SOC 2 Type II · ISO 27001 · C5 · GDPR",
        committed: 0.58,
        hall: hall(70.0, 30.0, 15.0, 6.8, 0.22),
        opened: 2018,
        carriers: 18,
        land_bank_mw: 28,
        supply: "wind-ppa",
        renewable: 1.0,
        wue: 0.45,
        cooling: "adiabatic",
        heat_export_gwh: 14,
    },
    Campus {
        id: "pdx-01",
        code: "PDX-01",
        region: "us-west",
        halls: 2,
        megawatts: 10,
        tier: "Tier III",
        pue: 1.1,
        certs: "SOC 2 Type II · ISO 27001",
        committed: 0.46,
        hall: hall(52.0, 28.0, 13.0, 6.0, 0.26),
        opened: 2021,
        carriers: 6,
        land_bank_mw: 40,
        supply: "hydro",
        renewable: 1.0,
        wue: 0.21,
        cooling: "evaporative",
        heat_export_gwh: 0,
    },
    Campus {
        id: "gru-01",
        code: "GRU-01",
        region: "sa-east",
        halls: 2,
        megawatts: 8,
        tier: "Tier III",
        pue: 1.19,
        certs: "SOC 2 Type II · ISO 27001 · LGPD",
        committed: 0.38,
        hall: hall(48.0, 30.0, 13.0, 6.2, 0.18),
        opened: 2024,
        carriers: 7,
        land_bank_mw: 40,
        supply: "spot-grid",
        renewable: 0.0,
        wue: 0.55,
        cooling: "chilled",
        heat_export_gwh: 0,
    },
];

pub const PUE_TARGET: f64 = 1.2;

pub fn campus(id: &str) -> Option<&'static Campus> {
    CAMPUSES.iter().find(|c| c.id == id)
}

pub fn total_mw() -> u32 {
    CAMPUSES.iter().map(|c| c.megawatts).sum()
}

/// A figure weighted by contracted power.
pub fn weighted(of: impl Fn(&Campus) -> f64) -> f64 {
    CAMPUSES.iter().map(|c| of(c) * f64::from(c.megawatts)).sum::<f64>() / f64::from(total_mw())
}

pub fn percent(ratio: f64) -> u32 {
    (ratio * 100.0).round() as u32
}

/* The hall as cabinets (`campus-model.ts`). */

pub const ROW_PITCH_M: f64 = 3.6;
pub const ROW_FILL: f64 = 0.8;

pub struct Racks {
    pub rows: u32,
    pub total: u32,
    pub lit: u32,
}

pub fn racks(c: &Campus) -> Racks {
    let rows = ((c.hall.width - 8.0) / ROW_PITCH_M).floor().max(1.0);
    let per_row = (c.hall.length * ROW_FILL / 0.9).round().max(1.0);
    let total = rows * per_row;
    Racks { rows: rows as u32, total: total as u32, lit: (total * c.committed).round() as u32 }
}

/// The width axis the campus code is set in, 62 to 150, from the hall's aspect.
pub fn code_stretch(hall: &Hall) -> u32 {
    let t = ((hall.length / hall.width - 1.6) / (2.6 - 1.6)).clamp(0.0, 1.0);
    (62.0 + t * (150.0 - 62.0)).round() as u32
}

pub fn pue_fraction(pue: f64) -> f64 {
    ((pue - 1.0) / (1.4 - 1.0)).clamp(0.0, 1.0)
}

/* The hall's wireframe (`lib/datacenter/hall-hull.ts` through `lib/loft/grid.ts`). */

const STATIONS: usize = 26;
const SAMPLES: usize = 24;
const PROFILE_T: [f64; 7] = [0.0, 0.018, 0.06, 0.5, 0.94, 0.982, 1.0];
const PROFILE_V: [f64; 7] = [0.0, 0.88, 1.0, 1.0, 1.0, 0.88, 0.0];

/// The monotone cubic through the length profile.
fn profile(x: f64) -> f64 {
    let (xs, ys) = (PROFILE_T, PROFILE_V);
    let mut h = [0.0; 6];
    let mut delta = [0.0; 6];
    for i in 0..6 {
        h[i] = xs[i + 1] - xs[i];
        delta[i] = (ys[i + 1] - ys[i]) / h[i];
    }
    let mut m = [0.0; 7];
    m[0] = delta[0];
    m[6] = delta[5];
    for i in 1..6 {
        if delta[i - 1] * delta[i] > 0.0 {
            let w1 = 2.0 * h[i] + h[i - 1];
            let w2 = h[i] + 2.0 * h[i - 1];
            m[i] = (w1 + w2) / (w1 / delta[i - 1] + w2 / delta[i]);
        }
    }
    if x <= xs[0] {
        return ys[0];
    }
    if x >= xs[6] {
        return ys[6];
    }
    let mut i = 0;
    while i < 5 && x > xs[i + 1] {
        i += 1;
    }
    let t = (x - xs[i]) / h[i];
    let (t2, t3) = (t * t, t * t * t);
    ys[i] * (2.0 * t3 - 3.0 * t2 + 1.0)
        + m[i] * h[i] * (t3 - 2.0 * t2 + t)
        + ys[i + 1] * (-2.0 * t3 + 3.0 * t2)
        + m[i + 1] * h[i] * (t3 - t2)
}

fn signed_pow(v: f64, e: f64) -> f64 {
    let a = v.abs();
    if a < 1e-9 { 0.0 } else { v.signum() * a.powf(e) }
}

/// The hull's vertices, kept as `f32` as the TypeScript keeps them.
fn positions(spec: &Hall) -> Vec<[f32; 3]> {
    let mut out = Vec::with_capacity(STATIONS * SAMPLES);
    let e = 2.0 / spec.square.max(2.0);
    let crown = spec.pitch.max(0.0);
    for s in 0..STATIONS {
        let t = s as f64 / (STATIONS - 1) as f64;
        let p = if s == 0 || s == STATIONS - 1 { 0.0 } else { profile(t).max(0.0) };
        let (half_right, half_up) = ((spec.width / 2.0) * p, (spec.height / 2.0) * p);
        let x = (t - 0.5) * spec.length;
        for r in 0..SAMPLES {
            let theta = (r as f64 / SAMPLES as f64) * std::f64::consts::PI * 2.0;
            let up = signed_pow(theta.sin(), e);
            let taper = if up > 0.0 { 1.0 - crown * up * up } else { 1.0 };
            let across = half_right * signed_pow(theta.cos(), e) * taper;
            out.push([x as f32, (half_up * up) as f32, across as f32]);
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum WireKind {
    Bay,
    Run,
    Major,
}

pub struct Wire {
    pub kind: WireKind,
    pub points: Vec<(f64, f64)>,
    /// 0 furthest from the eye, 1 nearest.
    pub depth: f64,
}

pub struct Wireframe {
    pub wires: Vec<Wire>,
    pub width: f64,
    pub height: f64,
    /// Metres per viewBox unit.
    pub scale: f64,
    cy: f64,
    sy: f64,
    cp: f64,
    sp: f64,
    min_x: f64,
    min_y: f64,
    k: f64,
}

const WIDTH: f64 = 1000.0;
const PAD: f64 = 12.0;
pub const HOME_YAW: f64 = -0.62;
pub const HOME_PITCH: f64 = 0.34;

impl Wireframe {
    /// A point in hall space (metres) on the drawing.
    pub fn project(&self, x: f64, y: f64, z: f64) -> (f64, f64) {
        let rx = x * self.cy + z * self.sy;
        let rz = -x * self.sy + z * self.cy;
        let py = y * self.cp - rz * self.sp;
        (PAD + (rx - self.min_x) * self.k, self.height - PAD - (py - self.min_y) * self.k)
    }
}

pub fn wireframe(spec: &Hall, yaw: f64, pitch: f64, bay_every: usize, run_every: usize) -> Wireframe {
    let positions = positions(spec);
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for v in &positions {
        for i in 0..3 {
            lo[i] = lo[i].min(f64::from(v[i]));
            hi[i] = hi[i].max(f64::from(v[i]));
        }
    }
    let centre = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
    let (cy, sy, cp, sp) = (yaw.cos(), yaw.sin(), pitch.cos(), pitch.sin());
    let flat: Vec<[f64; 3]> = positions
        .iter()
        .map(|v| {
            let x = f64::from(v[0]) - centre[0];
            let y = f64::from(v[1]) - centre[1];
            let z = f64::from(v[2]) - centre[2];
            let rx = x * cy + z * sy;
            let rz = -x * sy + z * cy;
            [rx, y * cp - rz * sp, y * sp + rz * cp]
        })
        .collect();
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for p in &flat {
        for i in 0..3 {
            min[i] = min[i].min(p[i]);
            max[i] = max[i].max(p[i]);
        }
    }
    let span = |i: usize| if max[i] - min[i] == 0.0 { 1.0 } else { max[i] - min[i] };
    let k = (WIDTH - PAD * 2.0) / span(0);
    let height = span(1) * k + PAD * 2.0;
    let span_d = span(2);
    let wire = |kind: WireKind, vs: &mut dyn Iterator<Item = usize>| {
        let mut depth = 0.0;
        let points: Vec<(f64, f64)> = vs
            .filter_map(|v| flat.get(v))
            .map(|p| {
                depth += (p[2] - min[2]) / span_d;
                (PAD + (p[0] - min[0]) * k, height - PAD - (p[1] - min[1]) * k)
            })
            .collect();
        let depth = depth / points.len().max(1) as f64;
        Wire { kind, points, depth }
    };
    let mut wires = Vec::new();
    for s in 1..STATIONS - 1 {
        if s % bay_every != 0 && s != 1 && s != STATIONS - 2 {
            continue;
        }
        wires.push(wire(WireKind::Bay, &mut (0..=SAMPLES).map(|r| s * SAMPLES + r % SAMPLES)));
    }
    for r in 0..SAMPLES {
        let major = r % (SAMPLES / 4) == 0;
        if !major && r % run_every != 0 {
            continue;
        }
        let kind = if major { WireKind::Major } else { WireKind::Run };
        wires.push(wire(kind, &mut (0..STATIONS).map(|s| s * SAMPLES + r)));
    }
    Wireframe {
        wires,
        width: WIDTH,
        height,
        scale: span(0) / (WIDTH - PAD * 2.0),
        cy,
        sy,
        cp,
        sp,
        min_x: min[0],
        min_y: min[1],
        k,
    }
}

/// The lines the campus model adds to the wireframe, and the box that holds them all.
pub struct Model {
    /// Each row: where the lit share starts, ends, and where the row ends.
    pub racks: Vec<[(f64, f64); 3]>,
    pub fibres: Vec<[(f64, f64); 3]>,
    /// `viewBox`: x, y, width, height.
    pub view: [f64; 4],
}

pub fn model(c: &Campus, wf: &Wireframe) -> Model {
    let hall = &c.hall;
    let rows = racks(c).rows;
    let racks = (0..rows)
        .map(|row| {
            let z = (f64::from(row) - f64::from(rows - 1) / 2.0) * ROW_PITCH_M;
            let half = hall.length * ROW_FILL / 2.0;
            let y = -hall.height / 2.0 + 1.1;
            [wf.project(-half, y, z), wf.project(-half + 2.0 * half * c.committed, y, z), wf.project(half, y, z)]
        })
        .collect();
    let y = -hall.height / 2.0;
    let fibres: Vec<[(f64, f64); 3]> = (0..c.carriers)
        .map(|i| {
            let u = if c.carriers == 1 { 0.0 } else { f64::from(i) / f64::from(c.carriers - 1) - 0.5 };
            [
                wf.project(-hall.length / 2.0 - 40.0, y, u * (hall.width + 46.0)),
                wf.project(-hall.length / 2.0 - 14.0, y, u * (hall.width + 46.0)),
                wf.project(-hall.length / 2.0, y, u * hall.width * 0.7),
            ]
        })
        .collect();
    let (mut x0, mut y0, mut x1, mut y1) = (0.0f64, 0.0f64, wf.width, wf.height);
    // The TypeScript reads the size back from the viewBox text, which has one decimal.
    x1 = (x1 * 10.0).round() / 10.0;
    y1 = (y1 * 10.0).round() / 10.0;
    for [(px, py), _, _] in &fibres {
        x0 = x0.min(*px);
        x1 = x1.max(*px);
        y0 = y0.min(*py);
        y1 = y1.max(*py);
    }
    let m = 14.0;
    Model { racks, fibres, view: [x0 - m, y0 - m, x1 - x0 + 2.0 * m, y1 - y0 + 2.0 * m] }
}

/* Service levels (`sla.ts`). */

pub const POWER_COOLING_SLA: f64 = 0.99999;
/// (availability below, credit).
pub const CREDIT_TIERS: [(f64, f64); 4] = [(0.99999, 0.1), (0.9999, 0.25), (0.999, 0.5), (0.995, 1.0)];

fn month_seconds(days: f64) -> f64 {
    days * 86400.0
}

pub fn availability(down_seconds: f64, days: f64) -> f64 {
    let total = month_seconds(days);
    if total <= 0.0 {
        return 1.0;
    }
    let down = if down_seconds.is_finite() { down_seconds.clamp(0.0, total) } else { 0.0 };
    1.0 - down / total
}

pub fn credit_for(availability: f64) -> f64 {
    CREDIT_TIERS.iter().filter(|(below, _)| availability < *below).map(|(_, credit)| *credit).next_back().unwrap_or(0.0)
}

pub fn allowance(target: f64, days: f64) -> f64 {
    month_seconds(days) * (1.0 - target)
}

/* The thermal model of one hall (`thermal.ts`) and its palette (`iron.ts`). */

pub const HALL_ROWS: usize = 6;
pub const HALL_RACKS: usize = 12;
pub const ASHRAE_LOW_C: f64 = 18.0;
pub const ASHRAE_HIGH_C: f64 = 27.0;
/// (supply °C, share of a rack's heat captured): open aisles, rear doors, direct liquid.
pub const COOLING_MODES: [(f64, f64); 3] = [(18.0, 0.0), (22.0, 0.85), (24.0, 0.92)];

pub fn rack_kw(r: usize, c: usize) -> u32 {
    if r == 2 || r == 3 { 40 } else { 8 + ((r * 7 + c * 5) % 4) as u32 * 2 }
}

pub fn inlet(mode: usize, r: usize, c: usize) -> f64 {
    let (supply, capture) = COOLING_MODES[mode.min(2)];
    let wrap = if c == 0 || c == HALL_RACKS - 1 { 1.35 } else { 1.0 };
    let t = supply + 0.45 * f64::from(rack_kw(r, c)) * (1.0 - capture) * wrap;
    (t * 10.0).round() / 10.0
}

/// The hottest rack, the first of equals.
pub fn hottest(mode: usize) -> (usize, usize) {
    let mut best = (0, 0);
    for r in 0..HALL_ROWS {
        for c in 0..HALL_RACKS {
            if inlet(mode, r, c) > inlet(mode, best.0, best.1) {
                best = (r, c);
            }
        }
    }
    best
}

/// The hottest inlet, and the share of racks inside the ASHRAE envelope.
pub fn hall_summary(mode: usize) -> (f64, f64) {
    let (mut max, mut ok) = (f64::NEG_INFINITY, 0);
    for r in 0..HALL_ROWS {
        for c in 0..HALL_RACKS {
            let t = inlet(mode, r, c);
            max = max.max(t);
            ok += usize::from((ASHRAE_LOW_C..=ASHRAE_HIGH_C).contains(&t));
        }
    }
    (max, ok as f64 / (HALL_ROWS * HALL_RACKS) as f64)
}

/// cool, warm, hot, over.
pub fn thermal_band(c: f64) -> usize {
    if c <= 22.5 {
        0
    } else if c <= ASHRAE_HIGH_C {
        1
    } else if c <= 32.0 {
        2
    } else {
        3
    }
}

pub const IRON_STOPS: [[f64; 3]; 5] =
    [[42.0, 10.0, 94.0], [138.0, 28.0, 124.0], [232.0, 85.0, 58.0], [255.0, 179.0, 71.0], [255.0, 246.0, 214.0]];

pub fn iron_fraction(c: f64) -> f64 {
    ((c - 16.0) / (44.0 - 16.0)).clamp(0.0, 1.0)
}

pub fn iron_rgb(c: f64) -> [u32; 3] {
    let x = iron_fraction(c) * 4.0;
    let i = (x.floor() as usize).min(3);
    let f = x - i as f64;
    let (a, b) = (IRON_STOPS[i], IRON_STOPS[i + 1]);
    [0, 1, 2].map(|k| (a[k] + (b[k] - a[k]) * f).round() as u32)
}

/* The backbone (`network.ts`, `network-route.ts`). Campuses are their places in [`CAMPUSES`]. */

/// Median round trips, ms, by place in [`CAMPUSES`]: ASH, DUB, SIN, FRA, PDX, GRU.
const RTT: [[u32; 6]; 6] = [
    [0, 68, 214, 82, 61, 118],
    [68, 0, 186, 21, 128, 174],
    [214, 186, 0, 162, 168, 328],
    [82, 21, 162, 0, 142, 196],
    [61, 128, 168, 142, 0, 176],
    [118, 174, 328, 196, 176, 0],
];

pub fn rtt(a: usize, b: usize) -> Option<u32> {
    if a == b { None } else { RTT.get(a)?.get(b).copied() }
}

pub struct Route {
    pub path: Vec<usize>,
    pub ms: u32,
    pub direct: Option<u32>,
    pub relayed: bool,
}

/// The quickest path by summed round trip: on six campuses, every way through the others is tried.
pub fn best_route(from: usize, to: usize) -> Route {
    if from == to {
        return Route { path: vec![from], ms: 0, direct: None, relayed: false };
    }
    let mut best: (u32, Vec<usize>) = (rtt(from, to).unwrap_or_default(), vec![from, to]);
    let mut open = vec![(0u32, vec![from])];
    while let Some((ms, path)) = open.pop() {
        let Some(&last) = path.last() else { continue };
        for next in 0..6 {
            let Some(leg) = rtt(last, next) else { continue };
            let total = ms + leg;
            if path.contains(&next) || total >= best.0 {
                continue;
            }
            let mut longer = path.clone();
            longer.push(next);
            if next == to {
                best = (total, longer);
            } else {
                open.push((total, longer));
            }
        }
    }
    let relayed = best.1.len() > 2;
    Route { ms: best.0, path: best.1, direct: rtt(from, to), relayed }
}

/* The front page's descent (`globe-view.ts`). */

/// Camera distance at a fractional stop, between the distances either side.
pub fn distance_at(distances: &[f64], s: f64) -> f64 {
    let Some(last) = distances.len().checked_sub(2) else { return distances.first().copied().unwrap_or(1.0) };
    let clamped = s.clamp(0.0, (last + 1) as f64);
    let i = (clamped.floor() as usize).min(last);
    let t = clamped - i as f64;
    let t = t * t * (3.0 - 2.0 * t);
    distances[i] + (distances[i + 1] - distances[i]) * t
}

pub fn altitude_km(distance: f64) -> u32 {
    (((distance - 1.0) * 6371.0) / 10.0).round() as u32 * 10
}

#[cfg(test)]
mod tests;

/* The two drawings of the backbone (`NetworkPage.tsx`): where the stations and lines sit. */

pub mod map {
    pub type Point = (i32, i32);

    pub struct Layout {
        pub view_box: &'static str,
        /// By place in [`super::CAMPUSES`].
        pub station: [Point; 6],
        /// The five lines, A to E: the campuses at its ends, the drawn path, and where its label sits.
        pub trunk: [(usize, usize, &'static [Point], Point); 5],
        /// Where each station's name sits from it, and its `text-anchor`.
        pub name: [(i32, i32, &'static str); 6],
    }

    pub const WIDE: Layout = Layout {
        view_box: "0 50 1000 370",
        station: [(320, 200), (520, 120), (900, 280), (680, 120), (120, 200), (390, 360)],
        trunk: [
            (0, 4, &[(320, 200), (120, 200)], (220, 200)),
            (0, 1, &[(320, 200), (400, 120), (520, 120)], (462, 120)),
            (1, 3, &[(520, 120), (680, 120)], (600, 120)),
            (3, 2, &[(680, 120), (740, 120), (900, 280)], (820, 200)),
            (0, 5, &[(320, 200), (320, 290), (390, 360)], (320, 248)),
        ],
        name: [
            (-22, -42, "end"),
            (0, -42, "middle"),
            (0, 52, "middle"),
            (0, -42, "middle"),
            (0, 56, "middle"),
            (26, 4, "start"),
        ],
    };

    pub const TALL: Layout = Layout {
        view_box: "0 0 400 560",
        station: [(180, 330), (260, 160), (320, 430), (260, 40), (50, 330), (230, 510)],
        trunk: [
            (0, 4, &[(180, 330), (50, 330)], (115, 330)),
            (0, 1, &[(180, 330), (180, 240), (260, 160)], (180, 285)),
            (1, 3, &[(260, 160), (260, 40)], (260, 100)),
            (3, 2, &[(260, 40), (320, 100), (320, 430)], (320, 270)),
            (0, 5, &[(180, 330), (180, 460), (230, 510)], (180, 385)),
        ],
        name: [
            (24, -4, "start"),
            (-22, -14, "end"),
            (0, 46, "middle"),
            (-24, 8, "end"),
            (-22, -46, "start"),
            (-26, 8, "end"),
        ],
    };

    /// The path of one leg of a trip: along its trunk, or a diagonal and then straight on.
    pub fn hop(layout: &Layout, a: usize, b: usize) -> Vec<Point> {
        for &(x, y, path, _) in &layout.trunk {
            if (x, y) == (a, b) {
                return path.to_vec();
            }
            if (x, y) == (b, a) {
                return path.iter().rev().copied().collect();
            }
        }
        let (p, q) = (layout.station[a], layout.station[b]);
        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
        let d = dx.abs().min(dy.abs());
        vec![p, (p.0 + dx.signum() * d, p.1 + dy.signum() * d), q]
    }

    /// The points as an SVG path.
    pub fn path(points: &[Point]) -> String {
        points.iter().enumerate().map(|(i, (x, y))| format!("{}{x} {y}", if i == 0 { "M" } else { "L" })).collect()
    }
}
