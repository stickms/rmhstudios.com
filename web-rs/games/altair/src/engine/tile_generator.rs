//! `engine/tile-generator.ts` without `renderTiles`/`renderProps` (`render`'s, which reads the lists).

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU32, Ordering};

use super::data::SPRITES;
use super::types::Camera;
use super::types::PickupType;

kit::names!(TileType { DarkGrass = "dark_grass", CrackedStone = "cracked_stone", GraveyardPath = "graveyard_path" });
kit::names!(PropType {
    Tombstone = "tombstone",
    Barrel = "barrel",
    Urn = "urn",
    FenceH = "fence_h",
    FenceV = "fence_v",
    FencePost = "fence_post",
    Wall = "wall",
    WallV = "wall_v",
    Hedge = "hedge",
    Crate = "crate",
    Well = "well",
});

pub const PROP_COLLISION_OFFSET_Y: f64 = -8.0;

#[derive(Clone, Copy, Debug)]
pub struct Tile {
    pub x: f64,
    pub y: f64,
    pub kind: TileType,
    pub variant: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct DestructibleProp {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    pub half_w: f64,
    pub half_h: f64,
    pub radius: f64,
    pub kind: PropType,
    pub hp: f64,
    pub destroyed: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct PendingPickup {
    pub x: f64,
    pub y: f64,
    pub kind: PickupType,
    pub value: f64,
}

// ---- Props ------------------------------------------------------------------

/// (half width, half height), in pixels at the 2x render scale.
fn prop_hitbox(kind: PropType) -> (f64, f64) {
    match kind {
        PropType::Tombstone => (8.0, 12.0),
        PropType::Barrel => (12.0, 12.0),
        PropType::Urn => (7.0, 8.0),
        PropType::FenceH => (24.0, 6.0),
        PropType::FenceV => (6.0, 24.0),
        PropType::FencePost => (8.0, 8.0),
        PropType::Wall => (24.0, 14.0),
        PropType::WallV => (14.0, 24.0),
        PropType::Hedge => (20.0, 20.0),
        PropType::Crate => (13.0, 13.0),
        PropType::Well => (14.0, 14.0),
    }
}

pub fn prop_default_hp(kind: PropType) -> f64 {
    match kind {
        PropType::Tombstone | PropType::Barrel | PropType::Urn => 2.0,
        PropType::FenceH | PropType::FenceV => 5.0,
        PropType::FencePost => 8.0,
        PropType::Wall | PropType::WallV => 12.0,
        PropType::Hedge => 3.0,
        PropType::Crate => 4.0,
        PropType::Well => 999.0,
    }
}

// ---- Cell keys and the hash -------------------------------------------------

fn cell_key(x: i64, y: i64) -> i64 {
    x * 131072 + (y + 65536)
}

/// (x, y) of a key.
fn cell_of(key: i64) -> (i64, i64) {
    let x = key.div_euclid(131072);
    (x, key - x * 131072 - 65536)
}

/// Script's `ToInt32` of a finite number below 2^63.
fn to_int32(x: f64) -> i32 {
    (x as i64) as i32
}

/// `hashCoord`: the products are doubles (rounded past 2^53), then cut to 32 bits.
fn hash_coord(x: f64, y: f64) -> u32 {
    let a = to_int32(x * 374_761_393.0 + y * 668_265_263.0);
    let b = f64::from(a ^ (a >> 13)) * 1_274_126_177.0;
    let c = to_int32(b);
    (c ^ (c >> 16)) as u32
}

// ---- Constants --------------------------------------------------------------

pub const TILE_SIZE: f64 = 64.0;
const GENERATION_MARGIN: f64 = 3.0;
const CLEANUP_MARGIN: i64 = 8;
const PROP_CHANCE: f64 = 0.04;
const STRUCTURE_PROP_STEP: f64 = 48.0;
const STRUCTURE_ZONE_JITTER: i64 = 18;
const STRUCTURE_ZONE_SIZE: i64 = 12;
const STRUCTURE_CHANCE: f64 = 0.25;
const STRUCTURE_SPAWN_EXCLUSION: i64 = 1;
const STRUCTURE_TEMPLATE_COUNT: u32 = 5;

// ---- Structure templates ----------------------------------------------------

struct Template {
    width: i64,
    height: i64,
    /// dx, dy, type
    props: Vec<(i64, i64, PropType)>,
    /// dx, dy, type, value
    pickups: &'static [(i64, i64, PickupType, f64)],
}

/// The fence of the enclosure and the graveyard: posts, then top, bottom (gate at 3 and 4), left, right.
fn fenced(w: i64, h: i64) -> Vec<(i64, i64, PropType)> {
    let mut props = vec![
        (0, 0, PropType::FencePost),
        (w - 1, 0, PropType::FencePost),
        (0, h - 1, PropType::FencePost),
        (w - 1, h - 1, PropType::FencePost),
    ];
    props.extend((1..w - 1).map(|x| (x, 0, PropType::FenceH)));
    props.extend((1..w - 1).filter(|x| *x != 3 && *x != 4).map(|x| (x, h - 1, PropType::FenceH)));
    props.extend((1..h - 1).map(|y| (0, y, PropType::FenceV)));
    props.extend((1..h - 1).map(|y| (w - 1, y, PropType::FenceV)));
    props
}

fn fenced_enclosure() -> Template {
    let mut props = fenced(8, 6);
    props.push((2, 2, PropType::Barrel));
    props.push((5, 3, PropType::Crate));
    Template {
        width: 8,
        height: 6,
        props,
        pickups: &[
            (3, 2, PickupType::Coin, 1.0),
            (4, 2, PickupType::Coin, 1.0),
            (3, 3, PickupType::Food, 0.0),
            (5, 2, PickupType::XpMedium, 5.0),
        ],
    }
}

fn ruined_building() -> Template {
    let mut props: Vec<(i64, i64, PropType)> = (0..6).map(|x| (x, 0, PropType::Wall)).collect();
    props.push((0, 1, PropType::WallV));
    props.push((0, 3, PropType::WallV));
    props.extend((1..4).map(|y| (5, y, PropType::WallV)));
    props.extend([0, 1, 4, 5].map(|x| (x, 4, PropType::Wall)));
    props.push((1, 2, PropType::Barrel));
    props.push((4, 1, PropType::Crate));
    props.push((3, 3, PropType::Crate));
    Template { width: 6, height: 5, props, pickups: &[(2, 2, PickupType::Coin, 1.0), (3, 2, PickupType::Food, 0.0)] }
}

fn hedge_maze() -> Template {
    // 1 = hedge, 0 = path
    const MAZE: [&[u8; 10]; 10] = [
        b"1111111111",
        b"1000100001",
        b"1010101101",
        b"1010000101",
        b"1011110101",
        b"1000000101",
        b"1110111101",
        b"1000100001",
        b"1010001011",
        b"1111011111",
    ];
    let mut props = Vec::new();
    for (y, row) in (0..).zip(MAZE) {
        for (x, cell) in (0..).zip(row) {
            if *cell == b'1' {
                props.push((x, y, PropType::Hedge));
            }
        }
    }
    Template {
        width: 10,
        height: 10,
        props,
        pickups: &[(4, 5, PickupType::Chest, 0.0), (7, 1, PickupType::Coin, 1.0), (1, 7, PickupType::XpMedium, 5.0)],
    }
}

fn graveyard_cluster() -> Template {
    let (w, h) = (8, 6);
    let mut props = fenced(w, h);
    for row in 0..3 {
        let y = 1 + row * 2;
        if y >= h - 1 {
            break;
        }
        props.extend((0..4).map(|col| (2 + col, y, PropType::Urn)));
    }
    Template {
        width: w,
        height: h,
        props,
        pickups: &[(3, 2, PickupType::XpMedium, 5.0), (5, 4, PickupType::XpMedium, 5.0)],
    }
}

fn barrel_fort() -> Template {
    const RING: [(i64, i64); 11] =
        [(1, 0), (2, 0), (3, 0), (0, 1), (4, 1), (0, 2), (4, 2), (0, 3), (4, 3), (1, 4), (3, 4)];
    let mut props: Vec<(i64, i64, PropType)> = RING
        .iter()
        .enumerate()
        .map(|(i, &(dx, dy))| (dx, dy, if i % 3 == 0 { PropType::Crate } else { PropType::Barrel }))
        .collect();
    props.push((2, 2, PropType::Well));
    Template { width: 5, height: 5, props, pickups: &[(1, 2, PickupType::Coin, 1.0), (3, 2, PickupType::Food, 0.0)] }
}

fn template(index: u32) -> Template {
    match index {
        0 => fenced_enclosure(),
        1 => ruined_building(),
        2 => hedge_maze(),
        3 => graveyard_cluster(),
        _ => barrel_fort(),
    }
}

// ---- The generator ----------------------------------------------------------

/// The tiles around a camera, `margin` beyond its edges: (min_tx, max_tx, min_ty, max_ty).
fn window(camera: &Camera, margin: f64) -> (i64, i64, i64, i64) {
    let half_w = camera.width / 2.0;
    let half_h = camera.height / 2.0;
    (
        (((camera.x - half_w) / TILE_SIZE).floor() - margin) as i64,
        (((camera.x + half_w) / TILE_SIZE).ceil() + margin) as i64,
        (((camera.y - half_h) / TILE_SIZE).floor() - margin) as i64,
        (((camera.y + half_h) / TILE_SIZE).ceil() + margin) as i64,
    )
}

/// A prop from a hash is a copy: after damage ask [`TileGenerator::prop`] whether it still stands.
#[derive(Clone, Debug, Default)]
pub struct TileGenerator {
    /// Which generator this is, for `SimRuntime::prop_hash_source`.
    pub serial: u32,
    pub tiles: HashMap<i64, Tile>,
    /// In the order made, so by id.
    pub props: Vec<DestructibleProp>,
    /// Random props by tile key, as prop ids.
    pub props_map: HashMap<i64, u32>,
    pub next_prop_id: u32,
    pub generated_structures: HashSet<i64>,
    pub structure_tiles: HashSet<i64>,
    pub pending_pickups: Vec<PendingPickup>,
    pub revision: i64,
    /// The window `update` last made and pruned for.
    last_window: Option<(i64, i64, i64, i64)>,
}

impl TileGenerator {
    pub fn new() -> Self {
        static SERIAL: AtomicU32 = AtomicU32::new(0);
        Self { serial: SERIAL.fetch_add(1, Ordering::Relaxed), next_prop_id: 1, ..Self::default() }
    }

    /// Makes the tiles around the camera and prunes distant ones.
    pub fn update(&mut self, camera: &Camera) {
        let now = window(camera, GENERATION_MARGIN);
        if self.last_window == Some(now) {
            return;
        }
        self.last_window = Some(now);
        let (min_tx, max_tx, min_ty, max_ty) = now;

        for tx in min_tx..=max_tx {
            for ty in min_ty..=max_ty {
                let key = cell_key(tx, ty);
                if !self.tiles.contains_key(&key) {
                    self.generate_tile(tx, ty, key);
                }
            }
        }

        let clean_min_tx = min_tx - CLEANUP_MARGIN;
        let clean_max_tx = max_tx + CLEANUP_MARGIN;
        let clean_min_ty = min_ty - CLEANUP_MARGIN;
        let clean_max_ty = max_ty + CLEANUP_MARGIN;
        let outside =
            |tx: i64, ty: i64| tx < clean_min_tx || tx > clean_max_tx || ty < clean_min_ty || ty > clean_max_ty;

        // What is removed does not depend on the order the map is walked in.
        let far: Vec<i64> =
            self.tiles.iter().filter(|(_, t)| outside(t.x as i64, t.y as i64)).map(|(key, _)| *key).collect();
        for key in far {
            self.tiles.remove(&key);
            if let Some(id) = self.props_map.remove(&key)
                && let Ok(at) = self.props.binary_search_by_key(&id, |p| p.id)
            {
                self.props.remove(at);
                self.revision += 1;
            }
            self.structure_tiles.remove(&key);
        }

        // Structure props and zones out of range
        for i in (0..self.props.len()).rev() {
            let p = self.props[i];
            if p.destroyed {
                self.props.remove(i);
                continue;
            }
            if outside((p.x / TILE_SIZE).floor() as i64, (p.y / TILE_SIZE).floor() as i64) {
                self.props.remove(i);
                self.revision += 1;
            }
        }

        self.generated_structures.retain(|&zone| {
            let (zx, zy) = cell_of(zone);
            let x0 = zx * STRUCTURE_ZONE_SIZE;
            let x1 = x0 + STRUCTURE_ZONE_SIZE - 1;
            let y0 = zy * STRUCTURE_ZONE_SIZE;
            let y1 = y0 + STRUCTURE_ZONE_SIZE - 1;
            !(x1 < clean_min_tx || x0 > clean_max_tx || y1 < clean_min_ty || y0 > clean_max_ty)
        });
    }

    pub fn get_visible_tiles(&self, camera: &Camera) -> Vec<Tile> {
        let (min_tx, max_tx, min_ty, max_ty) = window(camera, 1.0);
        let mut visible = Vec::new();
        for tx in min_tx..=max_tx {
            for ty in min_ty..=max_ty {
                if let Some(tile) = self.tiles.get(&cell_key(tx, ty)) {
                    visible.push(*tile);
                }
            }
        }
        visible
    }

    /// Changes when the set of collidable or damageable props does.
    pub fn props_revision(&self) -> i64 {
        self.revision
    }

    /// Standing props one collides with (not urns).
    pub fn get_props(&self) -> Vec<DestructibleProp> {
        self.props.iter().filter(|p| !p.destroyed && p.kind != PropType::Urn).copied().collect()
    }

    /// Standing props that can be damaged.
    pub fn get_damageable_props(&self) -> Vec<DestructibleProp> {
        self.props.iter().filter(|p| !p.destroyed).copied().collect()
    }

    pub fn prop(&self, id: u32) -> Option<&DestructibleProp> {
        self.props.binary_search_by_key(&id, |p| p.id).ok().map(|at| &self.props[at])
    }

    /// True if this hit destroyed it. A hit takes 1 hp, whatever `damage` says.
    pub fn damage_prop(&mut self, prop_id: u32, _damage: f64) -> bool {
        let Some(prop) = self.props.iter_mut().find(|p| p.id == prop_id && !p.destroyed) else {
            return false;
        };
        if prop.kind == PropType::Well {
            return false;
        }
        prop.hp -= 1.0;
        if prop.hp <= 0.0 {
            prop.destroyed = true;
            self.revision += 1;
            return true;
        }
        false
    }

    pub fn drain_pending_pickups(&mut self) -> Vec<PendingPickup> {
        std::mem::take(&mut self.pending_pickups)
    }

    fn push_prop(&mut self, x: f64, y: f64, kind: PropType) -> u32 {
        let (half_w, half_h) = prop_hitbox(kind);
        let id = self.next_prop_id;
        self.next_prop_id += 1;
        self.props.push(DestructibleProp {
            id,
            x,
            y,
            half_w,
            half_h,
            radius: half_w.max(half_h),
            kind,
            hp: prop_default_hp(kind),
            destroyed: false,
        });
        id
    }

    fn generate_tile(&mut self, tx: i64, ty: i64, key: i64) {
        let h = hash_coord(tx as f64, ty as f64);

        let all = SPRITES.all_tile_frames.0;
        let frame = all[h as usize % all.len()];
        let mut kind = TileType::DarkGrass;
        let mut variant = 0;
        for tile_type in [TileType::DarkGrass, TileType::CrackedStone, TileType::GraveyardPath] {
            let at = SPRITES.tile_frames.get(tile_type.word()).and_then(|f| f.iter().position(|f| *f == frame));
            if let Some(at) = at {
                kind = tile_type;
                variant = at as u32;
                break;
            }
        }

        self.tiles.insert(key, Tile { x: tx as f64, y: ty as f64, kind, variant });

        let zx = tx.div_euclid(STRUCTURE_ZONE_SIZE);
        let zy = ty.div_euclid(STRUCTURE_ZONE_SIZE);
        if self.generated_structures.insert(cell_key(zx, zy)) {
            self.try_generate_structure(zx, zy);
        }

        // No random prop inside a structure
        if self.structure_tiles.contains(&key) {
            return;
        }

        // The shifts are script's: on the hash as a signed number.
        let signed = h as i32;
        let near_spawn = tx.abs() <= 2 && ty.abs() <= 2;
        let prop_roll = f64::from((signed >> 16) % 1000) / 1000.0;
        if !near_spawn && prop_roll < PROP_CHANCE && !self.props_map.contains_key(&key) {
            let type_roll = (signed >> 20) % 20;
            let prop_type = if type_roll < 10 { PropType::Barrel } else { PropType::Urn };

            let offset_x = f64::from(((signed >> 12) % 20) - 10);
            let offset_y = f64::from(((signed >> 14) % 20) - 10);

            let id = self.push_prop(
                tx as f64 * TILE_SIZE + TILE_SIZE / 2.0 + offset_x,
                ty as f64 * TILE_SIZE + TILE_SIZE / 2.0 + offset_y,
                prop_type,
            );
            self.props_map.insert(key, id);
            self.revision += 1;
        }
    }

    fn try_generate_structure(&mut self, zx: i64, zy: i64) {
        if zx.abs() <= STRUCTURE_SPAWN_EXCLUSION && zy.abs() <= STRUCTURE_SPAWN_EXCLUSION {
            return;
        }

        let zh = hash_coord((zx * 7919) as f64, (zy * 7907) as f64);
        let roll = f64::from(zh % 1000) / 1000.0;
        if roll >= STRUCTURE_CHANCE {
            return;
        }

        let template = template(zh % STRUCTURE_TEMPLATE_COUNT);

        // Centred in the zone
        let base_tx = zx * STRUCTURE_ZONE_SIZE + (STRUCTURE_ZONE_SIZE - template.width) / 2;
        let base_ty = zy * STRUCTURE_ZONE_SIZE + (STRUCTURE_ZONE_SIZE - template.height) / 2;
        let base_x = base_tx as f64 * TILE_SIZE + TILE_SIZE / 2.0;
        let base_y = base_ty as f64 * TILE_SIZE + TILE_SIZE / 2.0;
        let jitter_span = (STRUCTURE_ZONE_JITTER * 2 + 1) as u32;
        let jitter_x = i64::from((zh >> 8) % jitter_span) - STRUCTURE_ZONE_JITTER;
        let jitter_y = i64::from((zh >> 14) % jitter_span) - STRUCTURE_ZONE_JITTER;
        let origin_x = base_x + jitter_x as f64;
        let origin_y = base_y + jitter_y as f64;

        for dy in 0..template.height {
            for dx in 0..template.width {
                self.structure_tiles.insert(cell_key(base_tx + dx, base_ty + dy));
            }
        }

        for &(dx, dy, kind) in &template.props {
            self.push_prop(
                origin_x + dx as f64 * STRUCTURE_PROP_STEP,
                origin_y + dy as f64 * STRUCTURE_PROP_STEP,
                kind,
            );
        }
        self.revision += 1;

        for &(dx, dy, kind, value) in template.pickups {
            self.pending_pickups.push(PendingPickup {
                x: origin_x + dx as f64 * STRUCTURE_PROP_STEP,
                y: origin_y + dy as f64 * STRUCTURE_PROP_STEP,
                kind,
                value,
            });
        }
    }
}
