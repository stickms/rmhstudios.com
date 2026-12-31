//! Line of sight and bullets on the block-stepped map.

use super::ids::{BuildingId, TerrainKind, WeaponId};
use super::math::{draw, round};
use super::types::{WATER_LEVEL, World};

pub const EYE: f64 = 0.9;
pub const CHEST: f64 = 0.6;
const FOREST_HEIGHT: f64 = 3.0;
pub const HIT_RADIUS: f64 = 0.4;

fn ground(w: &World, x: i64, z: i64) -> f64 {
    let i = (z * w.size + x) as usize;
    (if w.terrain[i] == TerrainKind::Water { WATER_LEVEL } else { w.height[i] }) as f64
}

/// The top of whatever stands on a tile.
fn surface(w: &World, x: i64, z: i64) -> f64 {
    let mut top = ground(w, x, z);
    if w.terrain[(z * w.size + x) as usize] == TerrainKind::Forest {
        top += FOREST_HEIGHT;
    }
    for b in &w.buildings {
        if b.x == x && b.z == z {
            top += match b.kind {
                BuildingId::Cottage => 2.6,
                BuildingId::Kitchen => 2.2,
                BuildingId::Harvester => 1.6,
                BuildingId::Stall => 1.3,
                _ => 0.0,
            };
        }
    }
    top
}

pub struct Sight {
    pub clear: bool,
    pub x: i64,
    pub z: i64,
}

/// Can an eye on tile A see a chest on tile B?
pub fn sight_line(w: &World, ax: f64, az: f64, bx: f64, bz: f64) -> Sight {
    let n = w.size;
    let clamp = |v: f64| (round(v) as i64).max(0).min(n - 1);
    let (x0, z0, x1, z1) = (clamp(ax), clamp(az), clamp(bx), clamp(bz));
    let steps = (x1 - x0).abs().max((z1 - z0).abs());
    let h0 = ground(w, x0, z0) + EYE;
    let h1 = ground(w, x1, z1) + CHEST;
    let (mut px, mut pz) = (x0, z0);
    for i in 1..=steps {
        let x = x0 + round(((x1 - x0) * i) as f64 / steps as f64) as i64;
        let z = z0 + round(((z1 - z0) * i) as f64 / steps as f64) as i64;
        if x != px && z != pz {
            let h_mid = h0 + ((h1 - h0) * (i as f64 - 0.5)) / steps as f64;
            if surface(w, x, pz) > h_mid && surface(w, px, z) > h_mid {
                return Sight { clear: false, x, z: pz };
            }
        }
        px = x;
        pz = z;
        if i < steps && surface(w, x, z) > h0 + ((h1 - h0) * i as f64) / steps as f64 {
            return Sight { clear: false, x, z };
        }
    }
    Sight { clear: true, x: x1, z: z1 }
}

pub struct Target<T> {
    pub id: T,
    pub x: f64,
    pub z: f64,
}

pub struct Shot<T> {
    /// Who was struck, and for how much.
    pub hits: Vec<(T, i64)>,
    /// Where the first pellet ended.
    pub end_x: f64,
    pub end_z: f64,
}

/// Fire a weapon toward the aim point. One draw per pellet, always.
#[allow(clippy::too_many_arguments)]
pub fn resolve_shot<T: Clone + PartialEq>(
    w: &mut World,
    from: (f64, f64),
    aim: (f64, f64),
    gun: WeaponId,
    damage_mul: f64,
    spread_mul: f64,
    targets: &[Target<T>],
) -> Shot<T> {
    let gun = gun.def();
    let (dx, dz) = (aim.0 - from.0, aim.1 - from.1);
    let len = (dx * dx + dz * dz).sqrt();
    let len = if len == 0.0 { 1.0 } else { len };
    let (ux, uz) = (dx / len, dz / len);
    let mut hits: Vec<(T, i64)> = Vec::new();
    let (mut end_x, mut end_z) = (from.0 + ux * gun.range, from.1 + uz * gun.range);
    for p in 0..gun.pellets {
        let lat = (draw(&mut w.rng) * 2.0 - 1.0) * gun.spread * spread_mul;
        let norm = (1.0 + lat * lat).sqrt();
        let (vx, vz) = ((ux - uz * lat) / norm, (uz + ux * lat) / norm);
        let mut best: Option<(&Target<T>, f64)> = None;
        for t in targets {
            let (rx, rz) = (t.x - from.0, t.z - from.1);
            let along = rx * vx + rz * vz;
            if along <= 0.0 || along > gun.range {
                continue;
            }
            let off = -rx * vz + rz * vx;
            if off * off > HIT_RADIUS * HIT_RADIUS || best.is_some_and(|(_, had)| along >= had) {
                continue;
            }
            if !sight_line(w, from.0, from.1, t.x, t.z).clear {
                continue;
            }
            best = Some((t, along));
        }
        if let Some((t, along)) = best {
            let raw = gun.damage * damage_mul * (1.0 - gun.falloff * (along / gun.range));
            let damage = (round(raw) as i64).max(1);
            match hits.iter_mut().find(|(id, _)| *id == t.id) {
                Some(seen) => seen.1 += damage,
                None => hits.push((t.id.clone(), damage)),
            }
            if p == 0 {
                (end_x, end_z) = (t.x, t.z);
            }
        } else if p == 0 {
            let s = sight_line(w, from.0, from.1, end_x, end_z);
            if !s.clear {
                (end_x, end_z) = (s.x as f64, s.z as f64);
            }
        }
    }
    Shot { hits, end_x, end_z }
}
