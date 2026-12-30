//! `core/types.ts`: a tick of input, a trace, and the world traces go through.

use super::vec::{QAngle, Vec3, ZERO};
use std::sync::Arc;

/// One tick of player input (CUserCmd).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UserCmd {
    pub command_number: i64,
    pub tick_count: i64,
    pub view_angles: QAngle,
    pub forward_move: f64,
    pub side_move: f64,
    pub up_move: f64,
    /// IN_* bits.
    pub buttons: u32,
    /// 0 = no change, else the weapon slot asked for (1-based).
    pub weapon_select: i32,
    pub random_seed: i32,
}

/// Entity index meaning "the world".
pub const WORLD_ENTITY: i32 = 0;
/// Entity index meaning "nothing was hit".
pub const NO_ENTITY: i32 = -1;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TracePlane {
    pub normal: Vec3,
    pub dist: f64,
}

/// A material name; `None` is the TypeScript's `''`.
pub type SurfaceName = Option<Arc<str>>;

#[derive(Clone, Debug, PartialEq)]
pub struct TraceResult {
    pub fraction: f64,
    pub end_pos: Vec3,
    pub plane: TracePlane,
    pub start_solid: bool,
    pub all_solid: bool,
    pub contents: u32,
    pub surface_flags: u32,
    pub surface_name: SurfaceName,
    /// WORLD_ENTITY, an entity id, or NO_ENTITY when fraction is 1.
    pub entity: i32,
    pub hit_group: i32,
}

impl Default for TraceResult {
    fn default() -> Self {
        Self {
            fraction: 1.0,
            end_pos: ZERO,
            plane: TracePlane::default(),
            start_solid: false,
            all_solid: false,
            contents: 0,
            surface_flags: 0,
            surface_name: None,
            entity: NO_ENTITY,
            hit_group: 0,
        }
    }
}

pub const HITGROUP_GENERIC: i32 = 0;
pub const HITGROUP_HEAD: i32 = 1;
pub const HITGROUP_CHEST: i32 = 2;
pub const HITGROUP_STOMACH: i32 = 3;
pub const HITGROUP_LEFTARM: i32 = 4;
pub const HITGROUP_RIGHTARM: i32 = 5;
pub const HITGROUP_LEFTLEG: i32 = 6;
pub const HITGROUP_RIGHTLEG: i32 = 7;

/// Whether a trace may hit an entity (ITraceFilter::ShouldHitEntity).
pub type TraceFilter<'a> = Option<&'a dyn Fn(i32, u32) -> bool>;

/// Everything a trace can hit (IEngineTrace). The map half is the collision crate's; the game world
/// composes it with entity boxes. A trace overwrites `out` whole.
pub trait CollisionWorld {
    #[allow(clippy::too_many_arguments)]
    fn trace_hull(
        &self,
        start: Vec3,
        end: Vec3,
        mins: Vec3,
        maxs: Vec3,
        mask: u32,
        filter: TraceFilter,
        out: &mut TraceResult,
    );

    fn trace_line(&self, start: Vec3, end: Vec3, mask: u32, filter: TraceFilter, out: &mut TraceResult) {
        self.trace_hull(start, end, ZERO, ZERO, mask, filter, out);
    }

    /// CONTENTS_* at a point.
    fn point_contents(&self, point: Vec3) -> u32;
}
