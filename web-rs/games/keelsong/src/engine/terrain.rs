//! The dry sea floor: one height function, and the reefs, pillars and salt sites that stand on it. The hub reads the
//! TypeScript one, so a foot, a server check and a pixel agree only as long as both are equal.

use std::f64::consts::PI;
use std::sync::LazyLock;

use kit::js::mulberry32;

use super::config::WORLD_RADIUS;
use super::sum::{cos, hypot, sin, sqrt};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reef {
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub h: f64,
}

const fn reef(x: f64, z: f64, r: f64, h: f64) -> Reef {
    Reef { x, z, r, h }
}

/// Solid coral ground. The keelback cannot dig under it and a squall breaks against it. The first is the outpost.
pub const REEFS: [Reef; 10] = [
    reef(0.0, 0.0, 62.0, 9.0),
    reef(250.0, -120.0, 40.0, 11.0),
    reef(-210.0, -230.0, 46.0, 13.0),
    reef(-330.0, 140.0, 54.0, 15.0),
    reef(110.0, 310.0, 38.0, 10.0),
    reef(480.0, 210.0, 50.0, 14.0),
    reef(330.0, -470.0, 44.0, 12.0),
    reef(-120.0, -580.0, 48.0, 12.0),
    reef(-640.0, -150.0, 56.0, 16.0),
    reef(-260.0, 560.0, 46.0, 12.0),
];
pub const OUTPOST: Reef = REEFS[0];

fn hash(ix: i32, iz: i32) -> f64 {
    let h = ix.wrapping_mul(374_761_393).wrapping_add(iz.wrapping_mul(668_265_263)) as u32;
    let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    f64::from(h ^ (h >> 16)) / 4_294_967_296.0
}

pub fn noise(x: f64, z: f64) -> f64 {
    let (fx, fz) = (x.floor(), z.floor());
    let (ix, iz) = (fx as i32, fz as i32);
    let (fx, fz) = (x - fx, z - fz);
    let (u, v) = (fx * fx * (3.0 - 2.0 * fx), fz * fz * (3.0 - 2.0 * fz));
    let (a, b, c, d) = (hash(ix, iz), hash(ix + 1, iz), hash(ix, iz + 1), hash(ix + 1, iz + 1));
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

pub fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// One train of dunes: a long windward slope, a knife crest, a short slip face.
fn dune_train(phase: f64) -> f64 {
    let f = phase - phase.floor();
    if f < 0.72 { smooth(0.0, 0.8, f) * 1.02 } else { 1.0 - smooth(0.72, 1.0, f) }
}

pub fn height_at(x: f64, z: f64) -> f64 {
    let swell = (noise(x / 310.0 + 7.0, z / 310.0 - 3.0) - 0.5) * 26.0;
    let warp = noise(x / 170.0 + 40.0, z / 170.0 + 11.0) * 2.6;
    let field = smooth(0.28, 0.72, noise(x / 260.0 - 9.0, z / 260.0 + 21.0));
    let big = dune_train((x * 0.86 + z * 0.51) / 108.0 + warp) * (4.0 + 13.0 * field);
    let small =
        dune_train((x * 0.62 - z * 0.78) / 41.0 + noise(x / 60.0, z / 60.0) * 1.4) * 2.1 * (1.0 - field * 0.6);
    let mut h = swell + big + small;
    for (i, reef) in REEFS.iter().enumerate() {
        let (dx, dz) = (x - reef.x, z - reef.z);
        let reach = reef.r * 1.7;
        if dx * dx + dz * dz > reach * reach {
            continue;
        }
        let d = hypot(&[dx, dz]) + (noise(x / 17.0, z / 17.0) - 0.5) * reef.r * 0.3;
        let k = 1.0 - smooth(reef.r * 0.8, reef.r * 1.35, d);
        let top = reef.h + (noise(x / 13.0 + 3.0, z / 13.0) - 0.5) * if i == 0 { 1.0 } else { 3.0 };
        h += (top - h) * k;
    }
    h
}

/// True on coral: safe from the keelback, sheltered from the squall.
pub fn on_reef(x: f64, z: f64) -> bool {
    REEFS.iter().any(|r| (x - r.x) * (x - r.x) + (z - r.z) * (z - r.z) < r.r * r.r)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pillar {
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub h: f64,
    pub spin: f64,
}

pub static PILLARS: LazyLock<Vec<Pillar>> = LazyLock::new(|| {
    let mut out = Vec::new();
    let mut dice = 1187;
    for (which, reef) in REEFS.iter().enumerate() {
        let home = which == 0;
        let n = if home { 9 } else { 11 };
        for i in 0..n {
            let mut rand = || mulberry32(&mut dice);
            let a = f64::from(i) / f64::from(n) * PI * 2.0 + rand() * 0.45;
            // The outpost keeps its middle clear for the hull, the landing deck and the way in.
            let d = reef.r * if home { 0.78 + rand() * 0.16 } else { 0.25 + rand() * 0.66 };
            let r = 2.2 + rand() * 4.2;
            if home && cos(a - 1.2) > 0.72 {
                continue;
            }
            let (x, z) = (reef.x + cos(a) * d, reef.z + sin(a) * d);
            let h = r * (1.6 + rand() * 2.6);
            out.push(Pillar { x, z, r, h, spin: rand() * 6.28 });
        }
    }
    out
});

/// Pods of dew that grow in reef shade, two or three to a reef.
pub static DEW: LazyLock<Vec<(f64, f64)>> = LazyLock::new(|| {
    let mut out = Vec::new();
    let mut dice = 77;
    for reef in &REEFS[1..] {
        for _ in 0..3 {
            for _ in 0..20 {
                let a = mulberry32(&mut dice) * 6.28;
                let d = reef.r * (0.2 + mulberry32(&mut dice) * 0.5);
                let (x, z) = (reef.x + cos(a) * d, reef.z + sin(a) * d);
                if PILLARS.iter().any(|p| hypot(&[p.x - x, p.z - z]) < p.r + 1.5) {
                    continue;
                }
                out.push((x, z));
                break;
            }
        }
    }
    out
});

/// A bloom needs open sand, well off every reef.
pub fn pick_bloom_site(dice: &mut i32, taken: &[(f64, f64)]) -> (f64, f64) {
    let mut best = (150.0, 60.0);
    for _ in 0..60 {
        let a = mulberry32(dice) * PI * 2.0;
        let d = 130.0 + sqrt(mulberry32(dice)) * (WORLD_RADIUS - 260.0);
        let (x, z) = (cos(a) * d, sin(a) * d);
        if REEFS.iter().any(|r| hypot(&[r.x - x, r.z - z]) < r.r + 45.0) {
            continue;
        }
        best = (x, z);
        if taken.iter().all(|t| hypot(&[t.0 - x, t.1 - z]) > 90.0) {
            break;
        }
    }
    best
}
