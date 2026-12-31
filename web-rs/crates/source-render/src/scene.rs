//! One frame as the renderer sees it: interpolated, in Source units and axes (Z up). Whoever runs the game fills it.

use source_formats::math::{QAngle, Vec3};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default)]
pub struct View {
    /// The eye.
    pub origin: Vec3,
    pub angles: QAngle,
    /// The horizontal field of view in degrees at 4:3, as `fov_desired`.
    pub fov: f64,
    pub viewmodel_fov: f64,
}

#[derive(Clone, Debug, Default)]
pub struct EntityDraw {
    pub id: i32,
    /// Changes when the slot is reused.
    pub serial: i32,
    /// The MDL path.
    pub model: Arc<str>,
    pub origin: Vec3,
    pub angles: QAngle,
    pub velocity: Vec3,
    pub skin: u16,
    pub body: u32,
    pub scale: f32,
    /// RGBA.
    pub color: [u8; 4],
    pub team: i32,
    pub sequence: Option<Arc<str>>,
    pub cycle: f32,
    pub pose: Vec<(Arc<str>, f32)>,
    /// Drawn on this entity's skeleton (a weapon, a hat).
    pub bonemerge: Option<i32>,
}

/// A brush entity where it is now.
#[derive(Clone, Copy, Debug, Default)]
pub struct BrushDraw {
    pub model: usize,
    pub origin: Vec3,
    pub angles: QAngle,
    pub visible: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Scene {
    /// Seconds of game time.
    pub time: f64,
    pub view: View,
    /// Drawn over the world with `view.viewmodel_fov`, relative to the eye.
    pub viewmodel: Vec<EntityDraw>,
    pub entities: Vec<EntityDraw>,
    pub brushes: Vec<BrushDraw>,
}
