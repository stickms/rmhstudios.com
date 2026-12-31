//! What changes every frame: the camera, the avatar and the input (`runtime.ts`).

use super::avatar::Avatar;
use super::store::ViewKind;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Intent {
    pub forward: f64,
    pub right: f64,
    pub run: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Runtime {
    /// 0 is the view from above, 1 the one on foot.
    pub progress: f64,
    pub avatar: Avatar,
    /// Eased, so that a step up or down is not a snap.
    pub avatar_y: f64,
    /// The point the camera above looks at.
    pub iso_center: (f64, f64),
    pub iso_distance: f64,
    pub cam_yaw: f64,
    /// Of the thumb stick: forward and right in [-1, 1].
    pub input: Intent,
    /// Which view was last asked for.
    pub last_view: ViewKind,
}

impl Runtime {
    pub fn new(x: f64, z: f64) -> Self {
        Self {
            progress: 0.0,
            avatar: Avatar { x, z, yaw: 0.8, speed: 0.0 },
            avatar_y: 0.0,
            iso_center: (x, z),
            iso_distance: 150.0,
            cam_yaw: 0.8,
            input: Intent::default(),
            last_view: ViewKind::Iso,
        }
    }
}

/// Intent as the camera sees it, turned into the world's directions.
pub fn camera_relative_move(forward: f64, right: f64, cam_yaw: f64) -> (f64, f64) {
    let f = if forward.is_finite() { forward } else { 0.0 };
    let r = if right.is_finite() { right } else { 0.0 };
    let (fx, fz) = (libm::sin(cam_yaw), libm::cos(cam_yaw));
    (fx * f - libm::cos(cam_yaw) * r, fz * f + libm::sin(cam_yaw) * r)
}
