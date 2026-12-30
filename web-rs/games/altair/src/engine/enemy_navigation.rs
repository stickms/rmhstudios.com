//! `engine/enemy-navigation.ts`. Its module state is `NavState` (`SimRuntime::nav`).

use std::collections::HashMap;

use super::spatial_hash::SpatialHash;
use super::tile_generator::DestructibleProp;
use super::types::EnemyEntity;

#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug)]
pub struct EnemyNavState {
    pub path: Vec<Point>,
    pub next_index: usize,
    pub repath_timer: f64,
    pub target_x: f64,
    pub target_y: f64,
}

/// Add the search's scratch buffers here as needed. `default()` is `resetEnemyNavigation()`.
#[derive(Clone, Debug, Default)]
pub struct NavState {
    pub by_enemy: HashMap<u32, EnemyNavState>,
    pub generation: u32,
}

pub fn begin_enemy_navigation_frame(nav: &mut NavState, enemies: &[EnemyEntity]) {
    todo!()
}
/// (vx, vy)
pub fn compute_path_velocity(
    nav: &mut NavState,
    enemy: &EnemyEntity,
    target_x: f64,
    target_y: f64,
    speed: f64,
    delta: f64,
    prop_hash: &SpatialHash<DestructibleProp>,
) -> (f64, f64) {
    todo!()
}
