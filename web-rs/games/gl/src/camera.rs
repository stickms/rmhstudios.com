//! The eye.

use glam::{Mat3, Mat4, Quat, Vec2, Vec3};

use crate::ray::Ray;

/// `PerspectiveCamera`, or a flat one when `flat` says how high it sees. It stands outside the scene: to fix it to a
/// node, `camera.at` and `camera.rot` from `scene.world(node)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub at: Vec3,
    pub rot: Quat,
    /// Degrees from the top to the bottom.
    pub fov: f32,
    /// Width by height. None: as the canvas (or the view's part of it) is.
    pub aspect: Option<f32>,
    pub near: f32,
    pub far: f32,
    /// `OrthographicCamera`: half of the height it sees.
    pub flat: Option<f32>,
}

impl Camera {
    pub fn new(fov: f32, near: f32, far: f32) -> Self {
        Self { at: Vec3::ZERO, rot: Quat::IDENTITY, fov, aspect: None, near, far, flat: None }
    }

    /// Stands at `eye` and looks at `target`, its head up.
    pub fn look(mut self, eye: Vec3, target: Vec3) -> Self {
        self.at = eye;
        self.aim(target, Vec3::Y);
        self
    }

    /// `lookAt`.
    pub fn aim(&mut self, target: Vec3, up: Vec3) {
        let z = (self.at - target).normalize_or(Vec3::Z);
        let x = up
            .cross(z)
            .try_normalize()
            .unwrap_or_else(|| up.cross(z + Vec3::new(0.0, 0.0, 1e-4)).normalize_or(Vec3::X));
        self.rot = Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z));
    }

    /// `rotateZ`.
    pub fn roll(&mut self, by: f32) {
        self.rot *= Quat::from_rotation_z(by);
    }

    pub fn forward(&self) -> Vec3 {
        self.rot * Vec3::NEG_Z
    }

    pub fn view(&self) -> Mat4 {
        Mat4::from_rotation_translation(self.rot, self.at).inverse()
    }

    /// `aspect` where the camera has none of its own.
    pub fn projection(&self, aspect: f32) -> Mat4 {
        let aspect = self.aspect.unwrap_or(aspect);
        match self.flat {
            Some(half) => Mat4::orthographic_rh_gl(-half * aspect, half * aspect, -half, half, self.near, self.far),
            None => Mat4::perspective_rh_gl(self.fov.to_radians(), aspect, self.near, self.far),
        }
    }

    /// Where a point of the world is on the screen: -1 to 1 from left to right and from bottom to top, and its depth.
    /// None behind the eye. For words of the page that stand at a thing.
    pub fn project(&self, point: Vec3, aspect: f32) -> Option<Vec3> {
        let clip = self.projection(aspect) * self.view() * point.extend(1.0);
        (clip.w > 0.0).then(|| clip.truncate() / clip.w)
    }

    /// The ray through a point of the screen, -1 to 1 (`setFromCamera`).
    pub fn ray(&self, on: Vec2, aspect: f32) -> Ray {
        let back = (self.projection(aspect) * self.view()).inverse();
        let far = back.project_point3(on.extend(0.5));
        let from = if self.flat.is_some() { back.project_point3(on.extend(-1.0)) } else { self.at };
        Ray { from, way: (far - from).normalize() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_ray_hits_is_where_it_was_drawn() {
        for flat in [None, Some(5.0)] {
            let camera = Camera { flat, ..Camera::new(60.0, 0.1, 100.0).look(Vec3::new(3.0, 4.0, 8.0), Vec3::ONE) };
            let seen = camera.project(Vec3::new(0.5, 0.0, -1.0), 1.6).unwrap();
            let ray = camera.ray(seen.truncate(), 1.6);
            let away = (Vec3::new(0.5, 0.0, -1.0) - ray.from).cross(ray.way).length();
            assert!(away < 1e-3, "{away}");
        }
        assert!((Camera::new(60.0, 0.1, 9.0).look(Vec3::Z, Vec3::ZERO).forward() - Vec3::NEG_Z).length() < 1e-6);
    }
}
