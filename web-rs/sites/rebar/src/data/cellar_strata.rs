//! `lib/rebar-rutabaga/cellar-strata.ts`: the descent from the hall's slab to the oil store 3.2 m below, the ground it
//! passes through, the store's 1,400 bottles by region and one irregular speck per bottle. Its palette is the
//! stylesheet's.

use std::f64::consts::PI;
use std::fmt::Write;

use crate::organic::{js_round, rng};

pub const STORE_DEPTH_M: f64 = 3.2;
pub const HALL_TEMP_C: f64 = 19.0;
pub const STORE_TEMP_C: f64 = 11.0;

/// Depth (metres, to a tenth) and temperature at a fraction of the way down.
pub fn reading_at(p: f64) -> (f64, f64) {
    let q = p.clamp(0.0, 1.0);
    (js_round(q * STORE_DEPTH_M * 10.0) / 10.0, js_round(HALL_TEMP_C - q * (HALL_TEMP_C - STORE_TEMP_C)))
}

pub fn temp_at_depth(m: f64) -> f64 {
    reading_at(m / STORE_DEPTH_M).1
}

/// The first rack hangs 0.4 m down and each of the racks below it another 0.2 m.
pub fn rack_depth(i: usize) -> f64 {
    js_round((0.4 + i as f64 * 0.2) * 10.0) / 10.0
}

pub const WATER_DEPTH_M: f64 = 2.4;

/// The layers: id, and from and to in metres below the slab (the rock has no `to`).
pub const STRATA: [(&str, f64, Option<f64>); 6] = [
    ("fill", 0.0, Some(0.4)),
    ("crust", 0.4, Some(1.2)),
    ("clay", 1.2, Some(WATER_DEPTH_M)),
    ("water", WATER_DEPTH_M, Some(STORE_DEPTH_M)),
    ("store", STORE_DEPTH_M, Some(STORE_DEPTH_M)),
    ("rock", 50.0, None),
];

#[derive(Clone, Copy, PartialEq)]
pub enum SpeckKind {
    Shard,
    Lump,
    Burr,
}

pub struct Region {
    pub id: &'static str,
    pub n: usize,
    pub kind: SpeckKind,
    pub fill: [&'static str; 2],
}

const fn region(id: &'static str, n: usize, kind: SpeckKind, a: &'static str, b: &'static str) -> Region {
    Region { id, n, kind, fill: [a, b] }
}

pub const BOTTLE_REGIONS: [Region; 9] = [
    region("mosel", 260, SpeckKind::Shard, "#1ae9ff", "#7ff4ff"),
    region("loire", 240, SpeckKind::Lump, "#b9ff1f", "#e2ff8a"),
    region("jura", 220, SpeckKind::Burr, "#ff2bd1", "#ff86e6"),
    region("chablis", 200, SpeckKind::Shard, "#fff1cc", "#ffd76a"),
    region("rhone", 180, SpeckKind::Lump, "#ff6a2b", "#ffa36b"),
    region("burgenland", 90, SpeckKind::Burr, "#a97bff", "#d1b8ff"),
    region("champagne", 70, SpeckKind::Shard, "#eaa31b", "#ffe08a"),
    region("sweden", 40, SpeckKind::Lump, "#4dff9e", "#a8ffd0"),
    region("elsewhere", 100, SpeckKind::Burr, "#ff4f6d", "#ff9cab"),
];

/// The field is drawn in a 700 x 800 box: 35 places across and 40 down, scattered off any grid.
pub const FIELD_W: f64 = 700.0;
pub const FIELD_H: f64 = 800.0;

pub struct Speck {
    pub region: &'static str,
    pub tone: usize,
    pub x: i64,
    pub y: i64,
    /// The outline as relative steps from (x, y).
    pub steps: Vec<(i64, i64)>,
}

/// One speck per bottle, sorted into wavy strata by region.
pub fn bottle_specks() -> Vec<Speck> {
    let mut r = rng(1400);
    let (cols, rows) = (35_usize, 40_usize);
    let cw = FIELD_W / cols as f64;
    let ch = FIELD_H / rows as f64;
    let mut places: Vec<(f64, f64, f64)> = (0..cols * rows)
        .map(|i| {
            let cx = (i % cols) as f64 + 0.5;
            let cy = (i / cols) as f64 + 0.5;
            let x = (cx + (r.next() - 0.5) * 1.15) * cw;
            let y = (cy + (r.next() - 0.5) * 1.15) * ch;
            let wave = (x / 90.0 + 0.6).sin() * 46.0 + (x / 31.0 + 2.1).sin() * 14.0 + (r.next() - 0.5) * 30.0;
            (x, y, y + wave)
        })
        .collect();
    places.sort_by(|a, b| a.2.total_cmp(&b.2));
    let mut places = places.into_iter();
    let mut out = Vec::with_capacity(cols * rows);
    for reg in &BOTTLE_REGIONS {
        for _ in 0..reg.n {
            let Some((px, py, _)) = places.next() else { break };
            let size = 3.2 + r.next() * r.next() * 7.5;
            let n = if reg.kind == SpeckKind::Burr {
                8 + (r.next() * 2.0).floor() as usize * 2
            } else {
                5 + (r.next() * 4.0).floor() as usize
            };
            let a0 = r.next() * PI * 2.0;
            let stretch = 0.6 + r.next() * 0.8;
            let points: Vec<(i64, i64)> = (0..n)
                .map(|v| {
                    let a = a0 + ((v as f64 + (r.next() - 0.5) * 0.7) / n as f64) * PI * 2.0;
                    let rad = match reg.kind {
                        SpeckKind::Shard => size * (0.45 + r.next() * 0.95),
                        SpeckKind::Burr if v % 2 == 0 => size * (0.95 + r.next() * 0.5),
                        SpeckKind::Burr => size * (0.35 + r.next() * 0.25),
                        SpeckKind::Lump => size * (0.72 + r.next() * 0.5),
                    };
                    (js_round(px + a.cos() * rad * stretch) as i64, js_round(py + a.sin() * rad) as i64)
                })
                .collect();
            let steps = points.windows(2).map(|w| (w[1].0 - w[0].0, w[1].1 - w[0].1)).collect();
            let tone = usize::from(r.next() < 0.35);
            out.push(Speck { region: reg.id, tone, x: points[0].0, y: points[0].1, steps });
        }
    }
    out
}

/// The specks of one region and tone as one compound path.
pub fn speck_path(specks: &[Speck], region: &str, tone: usize) -> String {
    let mut d = String::new();
    for s in specks.iter().filter(|s| s.region == region && s.tone == tone) {
        let _ = write!(d, "M{} {}", s.x, s.y);
        for (dx, dy) in &s.steps {
            let _ = write!(d, "l{dx} {dy}");
        }
        d.push('z');
    }
    d
}
