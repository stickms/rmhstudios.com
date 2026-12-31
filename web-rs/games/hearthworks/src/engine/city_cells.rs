//! A packed cell: bit 0 road, bits 1-2 zone, bits 3-4 level, bits 5-7 utility (`world/city-cells.ts`).

use super::ids::{UtilityId, ZoneId};
use super::types::{City, Stats, World};

pub const CELL_ROAD: i64 = 1;
pub const FLAG_CONNECTED: i64 = 1;
pub const FLAG_POWERED: i64 = 2;
pub const FLAG_WATERED: i64 = 4;
pub const ROAD_MAX_GRADE: i64 = 1;
pub const DEFAULT_TAX_RATE: i64 = 9;

pub fn cell_road(c: i64) -> bool {
    c & CELL_ROAD != 0
}
pub fn cell_zone(c: i64) -> Option<ZoneId> {
    ZoneId::ALL.get(usize::try_from(((c >> 1) & 3) - 1).ok()?).copied()
}
pub fn cell_level(c: i64) -> i64 {
    (c >> 3) & 3
}
pub fn cell_utility(c: i64) -> Option<UtilityId> {
    UtilityId::ALL.get(usize::try_from(((c >> 5) & 7) - 1).ok()?).copied()
}
pub fn zone_cell(zone: ZoneId) -> i64 {
    (zone.index() as i64 + 1) << 1
}
pub fn utility_cell(utility: UtilityId) -> i64 {
    (utility.index() as i64 + 1) << 5
}

pub fn empty_stats() -> Stats {
    Stats { power_cover: 100, water_cover: 100, happiness: 50, ..Stats::default() }
}

pub fn create_city(size: i64) -> City {
    let tiles = (size * size).max(0) as usize;
    City {
        cells: vec![0; tiles],
        flags: vec![0; tiles],
        road_count: 0,
        dirty: true,
        population: 0,
        peak_population: 0,
        day: 0,
        reached: Vec::new(),
        claimed: Vec::new(),
        tax_rate: DEFAULT_TAX_RATE,
        event: None,
        stats: empty_stats(),
    }
}

fn inside(w: &World, x: i64, z: i64) -> bool {
    x >= 0 && z >= 0 && x < w.size && z < w.size
}

/// The cell at a tile (0 off the map).
pub fn cell_at(w: &World, x: i64, z: i64) -> i64 {
    if inside(w, x, z) { w.city.cells.get((z * w.size + x) as usize).copied().unwrap_or(0) } else { 0 }
}

/// Whether a developed lot or a utility stands here.
pub fn city_solid_at(w: &World, x: i64, z: i64) -> bool {
    let c = cell_at(w, x, z);
    cell_level(c) > 0 || cell_utility(c).is_some()
}

/// Whether a step between two neighbours stays on the road.
pub fn road_link(w: &World, ax: i64, az: i64, bx: i64, bz: i64) -> bool {
    if (ax - bx).abs() + (az - bz).abs() != 1 || !cell_road(cell_at(w, ax, az)) || !cell_road(cell_at(w, bx, bz)) {
        return false;
    }
    (w.height[(az * w.size + ax) as usize] - w.height[(bz * w.size + bx) as usize]).abs() <= ROAD_MAX_GRADE
}
