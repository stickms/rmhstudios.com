//! `engine/tile-generator.ts` without `renderTiles`/`renderProps` (`render`'s, which reads the lists).

use std::collections::{HashMap, HashSet};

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
}

impl TileGenerator {
    pub fn new() -> Self {
        todo!()
    }
    pub fn update(&mut self, camera: &Camera) {
        todo!()
    }
    pub fn get_visible_tiles(&self, camera: &Camera) -> Vec<Tile> {
        todo!()
    }
    pub fn props_revision(&self) -> i64 {
        self.revision
    }
    pub fn get_props(&self) -> Vec<DestructibleProp> {
        todo!()
    }
    pub fn get_damageable_props(&self) -> Vec<DestructibleProp> {
        todo!()
    }
    pub fn prop(&self, id: u32) -> Option<&DestructibleProp> {
        self.props.binary_search_by_key(&id, |p| p.id).ok().map(|at| &self.props[at])
    }
    pub fn damage_prop(&mut self, prop_id: u32, damage: f64) -> bool {
        todo!()
    }
    pub fn drain_pending_pickups(&mut self) -> Vec<PendingPickup> {
        todo!()
    }
}
