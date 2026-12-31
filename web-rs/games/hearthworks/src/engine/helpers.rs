use super::math::round;
use super::types::*;

pub fn index(w: &World, x: i64, z: i64) -> usize {
    (z * w.size + x) as usize
}

pub fn in_bounds(w: &World, x: i64, z: i64) -> bool {
    x >= 0 && z >= 0 && x < w.size && z < w.size
}

/// A coordinate a command brought, if it is a whole number on the map's side of anything.
pub fn whole(x: f64) -> Option<i64> {
    (x.fract() == 0.0 && x.abs() < 9e15).then_some(x as i64)
}

/// `inBounds` of what a command brought.
pub fn spot(w: &World, x: f64, z: f64) -> Option<Tile> {
    let (x, z) = (whole(x)?, whole(z)?);
    in_bounds(w, x, z).then_some(Tile { x, z })
}

pub fn building_at(w: &World, x: i64, z: i64) -> Option<usize> {
    w.buildings.iter().position(|b| b.x == x && b.z == z)
}

pub fn crop_stage(tick: i64, crop: &Crop) -> i64 {
    let def = crop.kind.def();
    def.stages.min((((tick - crop.planted_tick) * TICK_MS as i64) as f64 / def.stage_ms as f64).floor() as i64)
}

pub fn crop_ripe(tick: i64, crop: &Crop) -> bool {
    crop_stage(tick, crop) >= crop.kind.def().stages
}

/// Chebyshev (king-move) tile distance.
pub fn tile_distance(ax: f64, az: f64, bx: f64, bz: f64) -> f64 {
    (round(ax) - round(bx)).abs().max((round(az) - round(bz)).abs())
}

pub fn chebyshev(ax: i64, az: i64, bx: i64, bz: i64) -> i64 {
    (ax - bx).abs().max((az - bz).abs())
}

/// Whether any player stands on a tile.
pub fn player_on(w: &World, x: i64, z: i64) -> bool {
    w.players.values().any(|p| round(p.x) == x as f64 && round(p.z) == z as f64)
}
