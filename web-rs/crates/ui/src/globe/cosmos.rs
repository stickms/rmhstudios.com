//! Where the pastel debris of the supernova and the black hole goes (`components/shell/globe-cosmos.ts`).
//! `browser::globe::cosmos` plays it. Distances are percentages of the ball's diameter.

use std::f64::consts::PI;

use super::math::{atan2, cos, hypot, sin};

pub const BITS: usize = 28;
pub const MOTES: usize = 18;
/// The fall into the black hole, and the hole's whole life, ms.
pub const FALL_MS: f64 = 520.0;
pub const HOLE_LIFE_MS: f64 = 860.0;

/// The site's one seeded generator (`lib/core/rng.ts`), in [0, 1).
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed)
    }

    pub fn draw(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let s = self.0;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

/// One piece of the blast: where it ends, how big it is, and when it flies.
pub struct Bit {
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub ms: f64,
    pub delay: f64,
}

pub fn bit(rng: &mut Rng) -> Bit {
    let a = rng.draw() * PI * 2.0;
    let reach = 90.0 + rng.draw() * 150.0;
    let size = 2.2 + rng.draw() * 3.0;
    let ms = 900.0 + rng.draw() * 600.0;
    let delay = 170.0 + rng.draw() * 120.0;
    Bit { x: cos(a) * reach, y: sin(a) * reach, size, ms, delay }
}

/// One mote of light falling down a spiral into the hole.
pub struct Mote {
    angle: f64,
    radius: f64,
    turn: f64,
    pub width: f64,
    pub height: f64,
    pub ms: f64,
    pub delay: f64,
}

pub fn mote(rng: &mut Rng) -> Mote {
    let angle = rng.draw() * PI * 2.0;
    let radius = 90.0 + rng.draw() * 90.0;
    let turn = 1.4 + rng.draw() * 0.8;
    let width = 3.0 + rng.draw() * 3.0;
    let height = 3.0 + rng.draw() * 3.0;
    let ms = FALL_MS * (0.8 + rng.draw() * 0.3);
    let delay = rng.draw() * 120.0;
    Mote { angle, radius, turn, width, height, ms, delay }
}

impl Mote {
    /// Its place `k` of the way down.
    pub fn at(&self, k: f64) -> (f64, f64) {
        let angle = self.angle + self.turn * k;
        let radius = self.radius * (1.0 - k);
        (cos(angle) * radius, sin(angle) * radius)
    }
}

/// The line home for an open ball translated (tx, ty) from its dock, in degrees.
pub fn home_angle(tx: f64, ty: f64) -> f64 {
    if hypot(tx, ty) > 1.0 { atan2(-ty, -tx) * 180.0 / PI } else { 90.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `mulberry32(7)` in the TypeScript.
    #[test]
    fn the_same_seed_throws_the_same_debris() {
        let mut rng = Rng::new(7);
        for expected in [0.011704753153026104, 0.06195825757458806, 0.97690763277933] {
            assert!((rng.draw() - expected).abs() < 1e-12);
        }
    }

    #[test]
    fn a_mote_ends_at_the_centre_and_the_line_home_has_a_way() {
        let m = mote(&mut Rng::new(1));
        let (x, y) = m.at(1.0);
        assert!(x.abs() < 1e-9 && y.abs() < 1e-9);
        assert_eq!(home_angle(0.0, 0.0), 90.0);
        assert_eq!(home_angle(-10.0, 0.0), 0.0);
    }
}
