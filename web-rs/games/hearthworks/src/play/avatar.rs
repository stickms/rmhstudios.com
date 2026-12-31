//! Walking about (`avatar/controller.ts`, `avatar/collision.ts`).

use std::f64::consts::PI;

use crate::engine::city_cells::city_solid_at;
use crate::engine::ids::*;
use crate::engine::math::{hypot, round};
use crate::engine::types::World;

/// Tiles a second.
pub const WALK_SPEED: f64 = 1.6;
pub const RUN_SPEED: f64 = 3.0;
const ACCEL: f64 = 11.0;
const TURN_RATE: f64 = 14.0;
/// In tiles.
const RADIUS: f64 = 0.12;
/// Block levels hopped up, and dropped down.
const MAX_STEP_UP: f64 = 1.0;
const MAX_FALL: f64 = 3.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Avatar {
    pub x: f64,
    pub z: f64,
    /// 0 faces +z, growing toward +x.
    pub yaw: f64,
    pub speed: f64,
}

fn level_at(w: &World, x: f64, z: f64) -> f64 {
    let at = z * w.size as f64 + x;
    if at >= 0.0 && at.fract() == 0.0 { w.height.get(at as usize).map_or(f64::NAN, |&h| h as f64) } else { f64::NAN }
}

/// Off the map, water, trees, or a solid building.
pub fn tile_blocked(w: &World, x: f64, z: f64) -> bool {
    let size = w.size as f64;
    if x < 0.0 || z < 0.0 || x >= size || z >= size {
        return true;
    }
    let (x, z) = (x as i64, z as i64);
    let kind = w.terrain[(z * w.size + x) as usize];
    if matches!(kind, TerrainKind::Water | TerrainKind::Forest) || city_solid_at(w, x, z) {
        return true;
    }
    use BuildingId as B;
    w.buildings
        .iter()
        .any(|b| b.x == x && b.z == z && matches!(b.kind, B::Cottage | B::Stall | B::Kitchen | B::Harvester))
}

/// Can an avatar at (x, z) stand there, having come from tile (from_x, from_z)?
pub fn can_stand(w: &World, x: f64, z: f64, from_x: f64, from_z: f64, lenient: bool) -> bool {
    if !x.is_finite() || !z.is_finite() {
        return false;
    }
    let most = (w.size - 1) as f64;
    // Already inside something solid: any move on the map, so that the way out stays open.
    if lenient {
        return x >= 0.0 && z >= 0.0 && x <= most && z <= most;
    }
    let from = level_at(w, from_x, from_z);
    for ox in [-RADIUS, RADIUS] {
        for oz in [-RADIUS, RADIUS] {
            let (tx, tz) = (round(x + ox), round(z + oz));
            if tile_blocked(w, tx, tz) {
                return false;
            }
            let rise = level_at(w, tx, tz) - from;
            if rise > MAX_STEP_UP || rise < -MAX_FALL {
                return false;
            }
        }
    }
    true
}

fn wrap_pi(a: f64) -> f64 {
    let mut r = a % (2.0 * PI);
    if r > PI {
        r -= 2.0 * PI;
    }
    if r < -PI {
        r += 2.0 * PI;
    }
    r
}

/// `input` is in the world's directions, no longer than 1.
pub fn step_avatar(w: &World, s: Avatar, input: (f64, f64), run: bool, dt_ms: f64) -> Avatar {
    let dt = if dt_ms.is_finite() && dt_ms > 0.0 { dt_ms.min(100.0) / 1000.0 } else { 0.0 };
    if dt == 0.0 {
        return s;
    }
    let mut ix = if input.0.is_finite() { input.0 } else { 0.0 };
    let mut iz = if input.1.is_finite() { input.1 } else { 0.0 };
    let mag = hypot(ix, iz);
    if mag > 1.0 {
        ix /= mag;
        iz /= mag;
    }
    let m = mag.min(1.0);
    let target = m * if run { RUN_SPEED } else { WALK_SPEED };
    let speed = s.speed + (-ACCEL * dt).max((ACCEL * dt).min(target - s.speed));
    let mut yaw = s.yaw;
    if m > 0.05 {
        let heading = libm::atan2(ix, iz);
        yaw = wrap_pi(yaw + wrap_pi(heading - yaw) * (1.0 - libm::exp(-TURN_RATE * dt)));
    }
    // Along the way faced, one axis at a time, so that a wall is slid along.
    let (from_x, from_z) = (round(s.x), round(s.z));
    let (mut x, mut z) = (s.x, s.z);
    let dx = libm::sin(yaw) * speed * dt;
    let dz = libm::cos(yaw) * speed * dt;
    let stuck = !can_stand(w, s.x, s.z, from_x, from_z, false);
    if can_stand(w, x + dx, z, from_x, from_z, stuck) {
        x += dx;
    }
    if can_stand(w, x, z + dz, from_x, from_z, stuck) {
        z += dz;
    }
    let moved = hypot(x - s.x, z - s.z) / dt;
    Avatar { x, z, yaw, speed: speed.min(moved + 0.001) }
}

fn smoothstep(a: f64, b: f64, v: f64) -> f64 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much of standing, walking and running to play at this speed: they sum to 1.
pub fn locomotion_blend(speed: f64) -> [f64; 3] {
    let v = if speed.is_finite() { speed.max(0.0) } else { 0.0 };
    let moving = smoothstep(0.1, 0.9, v);
    let running = smoothstep(WALK_SPEED + 0.2, RUN_SPEED - 0.2, v);
    [1.0 - moving, moving * (1.0 - running), moving * running]
}
