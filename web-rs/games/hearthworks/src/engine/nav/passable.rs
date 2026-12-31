//! What a walker can do, tile to tile: level ground and slopes are walks, up one block is a jump, down two or three a
//! fall, one tile of water can be jumped, and nobody cuts a corner through something solid.

use crate::engine::city_cells::{city_solid_at, road_link};
use crate::engine::ids::{BuildingId, MoveKind, TerrainKind};
use crate::engine::math::round;
use crate::engine::types::{Tile, WATER_LEVEL, World};

pub const MAX_STEP_UP: i64 = 1;
pub const MAX_FALL: i64 = 3;
pub const ROAD_STEP_COST: f64 = 0.55;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move {
    pub kind: MoveKind,
    /// Planning cost.
    pub cost: f64,
}

/// Cells that are for a while off limits.
pub type Blocker<'a> = Option<&'a dyn Fn(i64, i64) -> bool>;

/// The block level a walker stands at on a tile (`collision.ts`).
pub fn level_at(w: &World, x: i64, z: i64) -> i64 {
    if x < 0 || z < 0 || x >= w.size || z >= w.size {
        return WATER_LEVEL;
    }
    let i = (z * w.size + x) as usize;
    if w.terrain[i] == TerrainKind::Water { WATER_LEVEL } else { w.height[i] }
}

/// Water and trees cannot be entered, and solid buildings, developed lots and utilities cannot be walked through.
pub fn tile_blocked(w: &World, x: i64, z: i64) -> bool {
    if x < 0 || z < 0 || x >= w.size || z >= w.size {
        return true;
    }
    let t = w.terrain[(z * w.size + x) as usize];
    if t == TerrainKind::Water || t == TerrainKind::Forest {
        return true;
    }
    if city_solid_at(w, x, z) {
        return true;
    }
    w.buildings.iter().any(|b| {
        b.x == x
            && b.z == z
            && matches!(b.kind, BuildingId::Cottage | BuildingId::Stall | BuildingId::Kitchen | BuildingId::Harvester)
    })
}

pub fn walkable(w: &World, x: i64, z: i64, extra: Blocker) -> bool {
    !tile_blocked(w, x, z) && !extra.is_some_and(|blocked| blocked(x, z))
}

fn step_cost(rise: i64, diagonal: bool) -> Option<Move> {
    let d = if diagonal { std::f64::consts::SQRT_2 } else { 1.0 };
    let (kind, cost) = match rise {
        _ if rise > MAX_STEP_UP => return None,
        1 => (MoveKind::Jump, d * 2.2),
        0 => (MoveKind::Walk, d),
        -1 => (MoveKind::Walk, d * 1.15),
        _ if rise >= -MAX_FALL => (MoveKind::Fall, d * (1.6 - rise as f64 * 0.9)),
        _ => return None,
    };
    Some(Move { kind, cost })
}

/// The move from a tile to one of the eight beside it.
pub fn adjacent_move(w: &World, ax: i64, az: i64, bx: i64, bz: i64, extra: Blocker) -> Option<Move> {
    let (dx, dz) = (bx - ax, bz - az);
    if dx.abs() > 1 || dz.abs() > 1 || (dx == 0 && dz == 0) {
        return None;
    }
    if !walkable(w, bx, bz, extra) {
        return None;
    }
    let diagonal = dx != 0 && dz != 0;
    if diagonal {
        for (cx, cz) in [(ax + dx, az), (ax, az + dz)] {
            if !walkable(w, cx, cz, extra) {
                return None;
            }
            let lc = level_at(w, cx, cz);
            if (lc - level_at(w, ax, az)).abs() > MAX_STEP_UP || (lc - level_at(w, bx, bz)).abs() > MAX_STEP_UP {
                return None;
            }
        }
    }
    // Road is the cheap way round.
    if !diagonal && road_link(w, ax, az, bx, bz) {
        return Some(Move { kind: MoveKind::Walk, cost: ROAD_STEP_COST });
    }
    step_cost(level_at(w, bx, bz) - level_at(w, ax, az), diagonal)
}

/// A straight jump over one tile of water.
pub fn gap_move(w: &World, ax: i64, az: i64, bx: i64, bz: i64, extra: Blocker) -> Option<Move> {
    let (dx, dz) = (bx - ax, bz - az);
    if !((dx.abs() == 2 && dz == 0) || (dz.abs() == 2 && dx == 0)) {
        return None;
    }
    let (mx, mz) = (ax + dx / 2, az + dz / 2);
    if !(mx >= 0 && mz >= 0 && mx < w.size && mz < w.size) {
        return None;
    }
    if w.terrain[(mz * w.size + mx) as usize] != TerrainKind::Water || !walkable(w, bx, bz, extra) {
        return None;
    }
    let rise = level_at(w, bx, bz) - level_at(w, ax, az);
    (-MAX_FALL..=MAX_STEP_UP).contains(&rise).then_some(Move { kind: MoveKind::Jump, cost: 3.6 })
}

pub fn move_between(w: &World, ax: i64, az: i64, bx: i64, bz: i64, extra: Blocker) -> Option<Move> {
    adjacent_move(w, ax, az, bx, bz, extra).or_else(|| gap_move(w, ax, az, bx, bz, extra))
}

/// The open tile closest to a spot, searching outward.
pub fn nearest_walkable(w: &World, x: f64, z: f64, extra: Blocker, max_ring: i64) -> Option<Tile> {
    let (cx, cz) = (round(x) as i64, round(z) as i64);
    for r in 0..=max_ring {
        let mut best: Option<Tile> = None;
        for dz in -r..=r {
            for dx in -r..=r {
                if dx.abs().max(dz.abs()) != r || !walkable(w, cx + dx, cz + dz, extra) {
                    continue;
                }
                if best.is_none_or(|b| dz < b.z - cz || (dz == b.z - cz && dx < b.x - cx)) {
                    best = Some(Tile { x: cx + dx, z: cz + dz });
                }
            }
        }
        if best.is_some() {
            return best;
        }
    }
    None
}
