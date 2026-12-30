//! `engine/obstacle-avoidance.ts`.

use super::spatial_hash::SpatialHash;
use super::tile_generator::DestructibleProp;

/// (vx, vy)
pub fn avoid_obstacles(
    x: f64,
    y: f64,
    radius: f64,
    desired_vx: f64,
    desired_vy: f64,
    speed: f64,
    prop_hash: &SpatialHash<DestructibleProp>,
) -> (f64, f64) {
    todo!()
}
