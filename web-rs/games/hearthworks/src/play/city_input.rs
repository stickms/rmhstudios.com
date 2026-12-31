//! A drag from one tile to another, as commands (`city-input.ts`). The preview and the commands are one thing.

use super::store::me;
use crate::engine::city_commands::{ROAD_RUN_MAX, ZONE_BRUSH_MAX};
use crate::engine::ids::ZoneId;
use crate::engine::types::{Command, Tile};

fn sign(n: i64) -> i64 {
    n.signum()
}

/// The straight runs of the L from `a` to `b`, the longer leg first: one when they share a row or column.
pub fn road_runs(a: Tile, b: Tile) -> Vec<[i64; 4]> {
    let (dx, dz) = ((b.x - a.x).abs(), (b.z - a.z).abs());
    if dx == 0 || dz == 0 {
        return vec![[a.x, a.z, b.x, b.z]];
    }
    let (cx, cz) = if dx >= dz { (b.x, a.z) } else { (a.x, b.z) };
    vec![[a.x, a.z, cx, cz], [cx, cz, b.x, b.z]]
}

/// Every tile the L passes through, in order, the corner once.
pub fn road_tiles(a: Tile, b: Tile) -> Vec<Tile> {
    let mut out: Vec<Tile> = Vec::new();
    for [x, z, x2, z2] in road_runs(a, b) {
        for k in 0..=(x2 - x).abs().max((z2 - z).abs()) {
            let tile = Tile { x: x + sign(x2 - x) * k, z: z + sign(z2 - z) * k };
            if out.last() != Some(&tile) {
                out.push(tile);
            }
        }
    }
    out
}

/// The commands for a finished road drag. A leg longer than one command may lay is split.
pub fn road_commands(a: Tile, b: Tile, remove: bool) -> Vec<Command> {
    let mut out = Vec::new();
    for [x, z, x2, z2] in road_runs(a, b) {
        let len = (x2 - x).abs().max((z2 - z).abs()) + 1;
        let (sx, sz) = (sign(x2 - x), sign(z2 - z));
        let most = ROAD_RUN_MAX as i64;
        for from in (0..len).step_by(most as usize) {
            let to = (len - 1).min(from + most - 1);
            let player_id = me();
            let (x, z, x2, z2) =
                ((x + sx * from) as f64, (z + sz * from) as f64, (x + sx * to) as f64, (z + sz * to) as f64);
            out.push(if remove {
                Command::RemoveRoad { player_id, x, z, x2: Some(x2), z2: Some(z2) }
            } else {
                Command::PlaceRoad { player_id, x, z, x2: Some(x2), z2: Some(z2) }
            });
        }
    }
    out
}

/// The rectangle between two corners, cut short from the far one so that it is never larger than the brush.
pub fn brush_rect(a: Tile, b: Tile) -> [i64; 4] {
    let (sx, sz) = (if b.x >= a.x { 1 } else { -1 }, if b.z >= a.z { 1 } else { -1 });
    let (mut w, mut h) = ((b.x - a.x).abs() + 1, (b.z - a.z).abs() + 1);
    let most = ZONE_BRUSH_MAX as i64;
    if w * h > most {
        // The longer side stays as dragged, as far as it may; the other is trimmed to fit.
        if w >= h {
            w = w.min(most);
            h = h.min(most / w).max(1);
        } else {
            h = h.min(most);
            w = w.min(most / h).max(1);
        }
    }
    [a.x, a.z, a.x + sx * (w - 1), a.z + sz * (h - 1)]
}

pub fn zone_command(zone: ZoneId, a: Tile, b: Tile) -> Command {
    let [x, z, x2, z2] = brush_rect(a, b).map(|n| n as f64);
    Command::Zone { player_id: me(), zone, x, z, x2: Some(x2), z2: Some(z2) }
}
