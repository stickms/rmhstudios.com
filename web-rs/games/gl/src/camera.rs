//! The eye.

use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec4};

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
    /// A plane of the world (normal and distance: what is behind it is below 0) in place of the near one, whatever way
    /// it stands: the view out of a portal or a mirror begins there. Every shader keeps to it, unlike `View::cut`.
    pub begins: Option<Vec4>,
}

impl Camera {
    pub fn new(fov: f32, near: f32, far: f32) -> Self {
        Self { at: Vec3::ZERO, rot: Quat::IDENTITY, fov, aspect: None, near, far, flat: None, begins: None }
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
        let straight = match self.flat {
            Some(half) => Mat4::orthographic_rh_gl(-half * aspect, half * aspect, -half, half, self.near, self.far),
            None => Mat4::perspective_rh_gl(self.fov.to_radians(), aspect, self.near, self.far),
        };
        self.begins.map_or(straight, |plane| {
            // A plane goes over to the eye's space by the transpose of the way back from it.
            let world = Mat4::from_rotation_translation(self.rot, self.at);
            oblique(straight, world.transpose() * plane)
        })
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

/// Lengyel's oblique near plane, as three.js's `Reflector` has it. The plane is in the eye's space.
fn oblique(mut projection: Mat4, plane: Vec4) -> Mat4 {
    let e = projection.to_cols_array();
    let sign = |n: f32| if n == 0.0 { 0.0 } else { n.signum() };
    let corner =
        Vec4::new((sign(plane.x) + e[8]) / e[0], (sign(plane.y) + e[9]) / e[5], -1.0, (1.0 + e[10]) / e[14]);
    let near = plane * (2.0 / plane.dot(corner));
    projection.x_axis.z = near.x;
    projection.y_axis.z = near.y;
    projection.z_axis.z = near.z + 1.0;
    projection.w_axis.z = near.w;
    projection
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

    #[test]
    fn a_view_begins_at_the_plane_it_is_given() {
        let mut camera = Camera::new(70.0, 0.1, 100.0).look(Vec3::new(1.0, 2.0, 9.0), Vec3::ZERO);
        let straight = camera.project(Vec3::new(0.5, 1.0, -3.0), 1.5).unwrap();
        // Everything with z below 2 is seen, what is nearer is not.
        camera.begins = Some(Vec4::new(0.0, 0.0, -1.0, 2.0));
        let seen = |z: f32| camera.project(Vec3::new(0.5, 1.0, z), 1.5).unwrap();
        assert!((seen(2.0).z + 1.0).abs() < 1e-3 && seen(2.5).z < -1.0 && seen(-3.0).z > -1.0 && seen(-3.0).z < 1.0);
        assert!((seen(-3.0).truncate() - straight.truncate()).length() < 1e-5);
    }
}
