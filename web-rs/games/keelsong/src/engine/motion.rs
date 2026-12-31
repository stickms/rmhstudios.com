//! How a diver runs and a moth flies. The world only checks that the result is possible.

use std::sync::LazyLock;

use super::config::{WORLD_RADIUS, diver, moth};
use super::sum::{atan2, cos, exp, hypot, sin};
use super::terrain::{PILLARS, height_at};
use super::world::wrap;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    /// Forward and right, -1 to 1.
    pub fwd: f64,
    pub side: f64,
    pub run: bool,
    pub sneak: bool,
    pub up: bool,
    pub cut: bool,
    /// Where the camera looks. Pitch is positive upward.
    pub yaw: f64,
    pub pitch: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
    /// Ground speed on foot, airspeed in a moth.
    pub speed: f64,
    pub vy: f64,
    pub ground: bool,
}

impl Default for Body {
    fn default() -> Self {
        Self { x: 6.0, y: 0.0, z: 10.0, yaw: 0.9, pitch: 0.0, roll: 0.0, speed: 0.0, vy: 0.0, ground: true }
    }
}

/// Where the hull stands: circles along its keel.
pub mod hull {
    pub const X: f64 = -20.0;
    pub const Z: f64 = -22.0;
    pub const YAW: f64 = 1.02;
    pub const HALF: f64 = 21.0;
    pub const R: f64 = 6.2;
}

struct Solid {
    x: f64,
    z: f64,
    r: f64,
    /// Its top, in the world.
    top: f64,
}

static SOLIDS: LazyLock<Vec<Solid>> = LazyLock::new(|| {
    let solid = |x: f64, z: f64, r: f64, h: f64| Solid { x, z, r, top: height_at(x, z) + h };
    let posts = (0..9).map(|i| {
        let i = f64::from(i);
        let k = (i / 8.0 - 0.5) * hull::HALF * 1.8;
        let r = hull::R * (1.0 - 0.35 * (i / 4.0 - 1.0).abs());
        solid(hull::X + sin(hull::YAW) * k, hull::Z + cos(hull::YAW) * k, r, 12.0)
    });
    let vat = solid(9.0, -7.0, 2.6, 5.0);
    PILLARS.iter().map(|p| solid(p.x, p.z, p.r, p.h)).chain(posts).chain([vat]).collect()
});

fn push_out(b: &mut Body, pad: f64) {
    for s in SOLIDS.iter() {
        let (dx, dz) = (b.x - s.x, b.z - s.z);
        let r = s.r * 0.95 + pad;
        let d2 = dx * dx + dz * dz;
        if d2 >= r * r || b.y > s.top {
            continue;
        }
        let d = if d2 > 0.0 { d2.sqrt() } else { 1e-3 };
        b.x = s.x + dx / d * r;
        b.z = s.z + dz / d * r;
    }
}

fn fence(b: &mut Body) {
    let d = hypot(&[b.x, b.z]);
    if d > WORLD_RADIUS {
        b.x *= WORLD_RADIUS / d;
        b.z *= WORLD_RADIUS / d;
    }
}

pub fn walk(b: &mut Body, c: &Controls, dt: f64) {
    let push = hypot(&[c.fwd, c.side]).min(1.0);
    let pace = match (c.cut, c.sneak, c.run) {
        (true, ..) => 0.0,
        (_, true, _) => diver::SNEAK,
        (_, _, true) => diver::RUN,
        _ => diver::WALK,
    };
    let mut want = push * pace;
    if push > 0.05 && !c.cut {
        let heading = c.yaw + atan2(-c.side, c.fwd);
        b.yaw = wrap(b.yaw + wrap(heading - b.yaw) * (dt * 11.0).min(1.0));
    } else if c.cut {
        b.yaw = wrap(b.yaw + wrap(c.yaw - b.yaw) * (dt * 9.0).min(1.0));
    }
    // Slip faces carry a runner; climbing them costs speed.
    let slope = height_at(b.x + sin(b.yaw), b.z + cos(b.yaw)) - height_at(b.x, b.z);
    want *= if slope < 0.0 { 1.0 + (-slope * 0.45).min(0.2) } else { (1.0 - slope * 0.75).max(0.5) };
    b.speed += (want - b.speed) * (dt * if want > b.speed { 7.0 } else { 11.0 }).min(1.0);
    if b.speed < 0.02 {
        b.speed = 0.0;
    }
    b.x += sin(b.yaw) * b.speed * dt;
    b.z += cos(b.yaw) * b.speed * dt;
    push_out(b, 0.45);
    fence(b);
    let g = height_at(b.x, b.z);
    if b.ground && c.up {
        (b.vy, b.ground) = (6.2, false);
    }
    if b.ground {
        b.y = g;
    } else {
        b.vy -= 17.0 * dt;
        b.y += b.vy * dt;
        if b.y <= g {
            (b.y, b.vy, b.ground) = (g, 0.0, true);
        }
    }
    (b.pitch, b.roll) = (0.0, 0.0);
}

pub struct Wings {
    pub charge: f64,
    /// Storm wings are built.
    pub storm_proof: bool,
    pub storm: f64,
    pub loaded: bool,
}

pub fn fly(b: &mut Body, c: &Controls, dt: f64, o: &Wings) {
    let floor = height_at(b.x, b.z);
    let power = o.charge > 0.0;
    let high = b.y - floor;
    let airborne = high > 0.6;
    let top = match (c.run, o.storm_proof) {
        (true, true) => moth::STORM_SPEED,
        (true, false) => moth::BOOST,
        _ => moth::SPEED,
    };
    let top = top * if o.loaded { 0.72 } else { 1.0 } * 0.96;
    let want = match (airborne, power) {
        (false, _) => 0.0,
        (_, true) => c.fwd.max(0.0) * top,
        _ => 16.0,
    };
    b.speed += (want - b.speed) * (dt * if want > b.speed { 0.85 } else { 1.25 }).min(1.0);
    let turn = wrap(c.yaw - b.yaw);
    if airborne {
        b.yaw = wrap(b.yaw + (turn * 2.6).clamp(-1.9, 1.9) * dt);
    }
    let bank = if airborne { (turn * -1.5).clamp(-0.95, 0.95) } else { 0.0 };
    b.roll += (bank - b.roll) * (dt * 4.0).min(1.0);
    let k = b.speed / moth::SPEED;
    let mut climb = sin(c.pitch) * b.speed;
    if c.up && power {
        climb += 13.0;
    }
    if c.sneak || c.fwd < 0.0 {
        climb -= 11.0;
    }
    if !power {
        climb = climb.min(0.0) - 6.0;
    }
    climb -= o.storm * 5.0;
    b.vy += (climb - b.vy) * (dt * 3.0).min(1.0);
    let nose = if airborne { atan2(b.vy, 26.0).clamp(-0.7, 0.7) } else { 0.0 };
    b.pitch += (nose - 0.1 * k.min(1.0) - b.pitch) * (dt * 4.0).min(1.0);
    // Sideways slip lets a pilot line up over the rake.
    let slip = if airborne { c.side * 9.0 * (1.0 - (k * 0.6).min(0.7)) } else { 0.0 };
    let back = if airborne && c.fwd < 0.0 && power { 4.0 } else { 0.0 };
    b.x += (sin(b.yaw) * (b.speed - back) - cos(b.yaw) * slip) * dt;
    b.z += (cos(b.yaw) * (b.speed - back) + sin(b.yaw) * slip) * dt;
    if airborne && high < 20.0 {
        push_out(b, 2.4);
    }
    fence(b);
    let g = height_at(b.x, b.z);
    b.y = (g + moth::CEILING).min(b.y + b.vy * dt);
    // Slung under the hull, the rake needs its own clearance.
    let min = g + if o.loaded && b.speed > 6.0 { 10.0 } else { 0.0 };
    if b.y <= min {
        b.y += (min - b.y) * if min > g { (dt * 5.0).min(1.0) } else { 1.0 };
        if b.vy < 0.0 {
            b.vy = 0.0;
        }
        if min == g {
            b.speed *= exp(-dt * 3.5);
            b.pitch = 0.0;
        }
    }
    b.ground = b.y - g < 0.6;
}
