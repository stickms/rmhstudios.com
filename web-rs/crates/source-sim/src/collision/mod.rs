//! What movement, weapons and bots trace through (core/types.ts, world/). The traits are the contract; [`map`] is the
//! map's implementation.

pub mod bvh;
pub mod convex;
pub mod map;
pub mod prop;

use crate::types::TraceResult;
use source_formats::math::{QAngle, Vec3};

/// Whether a trace may hit an entity (ITraceFilter::ShouldHitEntity): `(entity id, contents mask)`. The world is
/// always tested.
pub type TraceFilter<'a> = &'a dyn Fn(i32, u32) -> bool;

/// Everything a trace can hit: the map (brushes, displacements, static props, brush entities where they are now) and,
/// in the game world's implementation, the entities' boxes too. Takes `&self` so that a filter may read the entities
/// while tracing; an implementation keeps its scratch in cells.
pub trait CollisionWorld {
    /// Sweeps an axis-aligned box from `start` to `end`. `out` is overwritten.
    #[allow(clippy::too_many_arguments)]
    fn trace_hull(
        &self,
        start: Vec3,
        end: Vec3,
        mins: Vec3,
        maxs: Vec3,
        mask: u32,
        filter: Option<TraceFilter<'_>>,
        out: &mut TraceResult,
    );
    /// A trace of no size.
    fn trace_line(&self, start: Vec3, end: Vec3, mask: u32, filter: Option<TraceFilter<'_>>, out: &mut TraceResult);
    /// CONTENTS_* at a point (the map only, brush entities included).
    fn point_contents(&self, point: Vec3) -> u32;
}

/// The map half, whose brush entities the game moves (doors, lifts, respawn walls). Model 0 is the world.
pub trait MapWorld: CollisionWorld {
    fn model_count(&self) -> usize;
    fn set_model_transform(&mut self, model: usize, origin: Vec3, angles: QAngle);
    fn model_transform(&self, model: usize) -> (Vec3, QAngle);
    fn set_model_solid(&mut self, model: usize, solid: bool);
    fn is_model_solid(&self, model: usize) -> bool;
    /// `None` goes back to the brushes' own contents.
    fn set_model_contents(&mut self, model: usize, contents: Option<u32>);
    /// The entity a hit on this model reports.
    fn set_model_entity(&mut self, model: usize, entity: i32);
    fn point_in_model(&self, model: usize, point: Vec3) -> bool;
    /// Whether a box touches the model's brushes (triggers).
    fn box_touches_model(&self, model: usize, mins: Vec3, maxs: Vec3) -> bool;
    fn model_bounds(&self, model: usize) -> (Vec3, Vec3);
    /// Everything the setters changed, to take back after prediction or lag compensation.
    fn capture_model_state(&self) -> BrushModelState;
    /// False if the state is of another map.
    fn restore_model_state(&mut self, state: &BrushModelState) -> bool;
}

/// world/map-collision.ts BrushModelState: one entry a model.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct BrushModelState {
    pub origin: Vec<Vec3>,
    pub angles: Vec<QAngle>,
    pub solid: Vec<bool>,
    pub contents: Vec<Option<u32>>,
    pub entity: Vec<i32>,
}
