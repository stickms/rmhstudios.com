//! The game camera (render/camera.ts). Source's `fov` is a horizontal angle for a 4:3 screen, widened for wider ones
//! (the SDK's ScaleFOVByWidthRatio), which keeps the vertical angle the same whatever the aspect.

use crate::coords::{SOURCE_UNIT, camera_rotation, src_to_gl};
use crate::matrix::Mat4;
use source_formats::math::{DEG2RAD, QAngle, RAD2DEG, Vec3, js};

/// Widens a 4:3 horizontal FOV for `ratio` = aspect / (4/3).
pub fn scale_fov_by_width_ratio(fov_degrees: f64, ratio: f64) -> f64 {
    let t = js::tan(fov_degrees * 0.5 * DEG2RAD) * ratio;
    libm::atan(t) * RAD2DEG * 2.0
}

/// The horizontal FOV (degrees) the engine shows for a Source `fov` at `aspect` (width / height).
pub fn source_horizontal_fov(fov_degrees: f64, aspect: f64) -> f64 {
    scale_fov_by_width_ratio(fov_degrees, aspect / (4.0 / 3.0))
}

/// The vertical FOV (degrees) of a Source `fov`, at any aspect.
pub fn source_fov_to_vertical(fov_degrees: f64) -> f64 {
    2.0 * libm::atan(js::tan(fov_degrees * 0.5 * DEG2RAD) * 0.75) * RAD2DEG
}

/// An r_nearz-like near plane and the far plane of the world pass, in Source units.
pub const NEAR_UNITS: f64 = 4.0;
pub const FAR_UNITS: f64 = 32768.0;

/// A camera driven in Source terms.
#[derive(Clone, Copy, Debug)]
pub struct SourceCamera {
    pub origin: Vec3,
    pub angles: QAngle,
    pub fov: f64,
    pub aspect: f64,
    /// Metres.
    pub near: f64,
    pub far: f64,
}

impl Default for SourceCamera {
    fn default() -> Self {
        SourceCamera {
            origin: Vec3::ZERO,
            angles: Vec3::ZERO,
            fov: 90.0,
            aspect: 16.0 / 9.0,
            near: NEAR_UNITS * SOURCE_UNIT,
            far: FAR_UNITS * SOURCE_UNIT,
        }
    }
}

impl SourceCamera {
    /// Takes a view; a `fov` of zero or less keeps the last one.
    pub fn set(&mut self, origin: Vec3, angles: QAngle, fov: f64) {
        self.origin = origin;
        self.angles = angles;
        if fov > 0.0 {
            self.fov = fov;
        }
    }

    /// The eye in GL space.
    pub fn position(&self) -> [f64; 3] {
        src_to_gl(self.origin)
    }

    /// Camera → world.
    pub fn world(&self) -> Mat4 {
        let [x, y, z] = self.position();
        Mat4::translation(x, y, z) * camera_rotation(self.angles)
    }

    /// World → camera.
    pub fn view(&self) -> Mat4 {
        self.world().rigid_inverse()
    }

    pub fn projection(&self) -> Mat4 {
        Mat4::perspective(source_fov_to_vertical(self.fov), self.aspect, self.near, self.far)
    }
}
