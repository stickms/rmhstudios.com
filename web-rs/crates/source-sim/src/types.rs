//! A player's input for one tick and the answer to a trace (core/types.ts).

use crate::constants::*;
use source_formats::math::{QAngle, Vec3};
use std::sync::Arc;

/// One tick of input (CUserCmd). Built by the client, simulated by both.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct UserCmd {
    pub command_number: i32,
    pub tick_count: i32,
    pub view_angles: QAngle,
    /// -450 to 450; movement clamps it to the class speed.
    pub forward_move: f64,
    pub side_move: f64,
    pub up_move: f64,
    /// IN_* bits.
    pub buttons: u32,
    /// 0 for no change, else the weapon slot asked for, from 1.
    pub weapon_select: i32,
    /// Seed of this command's shared random stream.
    pub random_seed: i32,
}

/// The entity a trace reports for the world.
pub const WORLD_ENTITY: i32 = 0;
/// The entity a trace reports when it hit nothing.
pub const NO_ENTITY: i32 = -1;

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TracePlane {
    pub normal: Vec3,
    pub dist: f64,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TraceResult {
    /// 0 to 1 of the way before a hit; 1 is clear.
    pub fraction: f64,
    pub end_pos: Vec3,
    pub plane: TracePlane,
    pub start_solid: bool,
    pub all_solid: bool,
    /// CONTENTS_* of what was hit.
    pub contents: u32,
    /// SURF_* of the surface (0 for entities).
    pub surface_flags: u32,
    /// The material hit, `None` when unknown.
    pub surface_name: Option<Arc<str>>,
    pub entity: i32,
    /// HITGROUP_*.
    pub hit_group: i32,
}

impl Default for TraceResult {
    fn default() -> Self {
        TraceResult {
            fraction: 1.0,
            end_pos: Vec3::ZERO,
            plane: TracePlane::default(),
            start_solid: false,
            all_solid: false,
            contents: CONTENTS_EMPTY,
            surface_flags: 0,
            surface_name: None,
            entity: NO_ENTITY,
            hit_group: HITGROUP_GENERIC,
        }
    }
}
