//! `portal/portal-math.ts`: a portal is a 64 × 112 rectangle on a surface, facing out of it. The passage from
//! A to B expresses a point in A's frame, turns it half a revolution about A's up axis and places it in B's
//! frame; velocities use the same rotation, so speed is kept.

use crate::math::{
    Mat3, Quat, angles_from_mat, hypot3, mat_from_angles, mat_mul, mat_mul_vec, quat_from_mat, quat_mul, transpose,
};
use source_formats::math::{QAngle, Vec3, js, vec3};

pub const PORTAL_HALF_WIDTH: f64 = 32.0;
pub const PORTAL_HALF_HEIGHT: f64 = 56.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PortalFrame {
    /// The centre, on the surface.
    pub origin: Vec3,
    /// Columns forward, left, up.
    pub m: Mat3,
}

fn norm(v: Vec3) -> Vec3 {
    let mut l = hypot3(v);
    if l == 0.0 || l.is_nan() {
        l = 1.0;
    }
    vec3(v.x / l, v.y / l, v.z / l)
}

impl PortalFrame {
    pub fn from_angles(origin: Vec3, angles: QAngle) -> Self {
        PortalFrame { origin, m: mat_from_angles(angles) }
    }

    /// From a surface normal and an up direction, made square to it.
    pub fn from_normal_up(origin: Vec3, forward: Vec3, up_hint: Vec3) -> Self {
        let f = norm(forward);
        let d = up_hint.x * f.x + up_hint.y * f.y + up_hint.z * f.z;
        let u = norm(vec3(up_hint.x - f.x * d, up_hint.y - f.y * d, up_hint.z - f.z * d));
        let l = vec3(u.y * f.z - u.z * f.y, u.z * f.x - u.x * f.z, u.x * f.y - u.y * f.x);
        PortalFrame { origin, m: [f.x, l.x, u.x, f.y, l.y, u.y, f.z, l.z, u.z] }
    }

    pub fn angles(&self) -> QAngle {
        angles_from_mat(&self.m)
    }
    pub fn forward(&self) -> Vec3 {
        vec3(self.m[0], self.m[3], self.m[6])
    }
    pub fn left(&self) -> Vec3 {
        vec3(self.m[1], self.m[4], self.m[7])
    }
    pub fn up(&self) -> Vec3 {
        vec3(self.m[2], self.m[5], self.m[8])
    }

    /// How far a point is in front of the plane.
    pub fn plane_distance(&self, p: Vec3) -> f64 {
        (p.x - self.origin.x) * self.m[0] + (p.y - self.origin.y) * self.m[3] + (p.z - self.origin.z) * self.m[6]
    }

    /// Along the left and up axes.
    pub fn plane_coords(&self, p: Vec3) -> (f64, f64) {
        let d = p - self.origin;
        let m = &self.m;
        (d.x * m[1] + d.y * m[4] + d.z * m[7], d.x * m[2] + d.y * m[5] + d.z * m[8])
    }

    /// Whether a point's projection lies in the rectangle, shrunk by `margin`.
    pub fn within_rect(&self, p: Vec3, margin: f64) -> bool {
        let (left, up) = self.plane_coords(p);
        left.abs() <= PORTAL_HALF_WIDTH - margin && up.abs() <= PORTAL_HALF_HEIGHT - margin
    }

    /// Where a segment goes from the front to the back inside the rectangle, as a fraction of it.
    pub fn segment_enters(&self, start: Vec3, end: Vec3, margin: f64) -> Option<f64> {
        let d0 = self.plane_distance(start);
        let d1 = self.plane_distance(end);
        if !(d0 >= 0.0 && d1 < 0.0) {
            return None;
        }
        let t = d0 / (d0 - d1);
        self.within_rect(start.lerp(end, t), margin).then_some(t)
    }

    fn corners(&self) -> [Vec3; 4] {
        [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)].map(|(sl, su)| {
            let c = |o: f64, l: f64, u: f64| o + l * sl * PORTAL_HALF_WIDTH + u * su * PORTAL_HALF_HEIGHT;
            let m = &self.m;
            vec3(c(self.origin.x, m[1], m[2]), c(self.origin.y, m[4], m[5]), c(self.origin.z, m[7], m[8]))
        })
    }
}

/// p' = r·p + t.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PortalTransform {
    pub r: Mat3,
    pub t: Vec3,
}

const HALF_TURN: Mat3 = [-1.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 1.0];

impl PortalTransform {
    pub fn new(a: &PortalFrame, b: &PortalFrame) -> Self {
        let r = mat_mul(&mat_mul(&b.m, &HALF_TURN), &transpose(&a.m));
        let t = |row: usize| r[row] * a.origin.x + r[row + 1] * a.origin.y + r[row + 2] * a.origin.z;
        let t = vec3(b.origin.x - t(0), b.origin.y - t(3), b.origin.z - t(6));
        PortalTransform { r, t }
    }

    pub fn point(&self, p: Vec3) -> Vec3 {
        let (r, t) = (&self.r, self.t);
        vec3(
            r[0] * p.x + r[1] * p.y + r[2] * p.z + t.x,
            r[3] * p.x + r[4] * p.y + r[5] * p.z + t.y,
            r[6] * p.x + r[7] * p.y + r[8] * p.z + t.z,
        )
    }

    pub fn vector(&self, v: Vec3) -> Vec3 {
        mat_mul_vec(&self.r, v)
    }

    pub fn angles(&self, angles: QAngle) -> QAngle {
        angles_from_mat(&mat_mul(&self.r, &mat_from_angles(angles)))
    }

    pub fn quat(&self, q: Quat) -> Quat {
        quat_mul(quat_from_mat(&self.r), q)
    }
}

/// Whether two portals' rectangles overlap on one plane.
pub fn rects_overlap(a: &PortalFrame, b: &PortalFrame) -> bool {
    let dn = a.m[0] * b.m[0] + a.m[3] * b.m[3] + a.m[6] * b.m[6];
    if dn < 0.99 || a.plane_distance(b.origin).abs() > 2.0 {
        return false;
    }
    let (ca, cb) = (a.corners(), b.corners());
    // Separating axes: each rectangle's left and up.
    [a.left(), a.up(), b.left(), b.up()].iter().all(|ax| {
        let span = |cs: &[Vec3; 4]| {
            cs.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), c| {
                let d = c.x * ax.x + c.y * ax.y + c.z * ax.z;
                (js::min(lo, d), js::max(hi, d))
            })
        };
        let ((amin, amax), (bmin, bmax)) = (span(&ca), span(&cb));
        !(amax <= bmin + 0.01 || bmax <= amin + 0.01)
    })
}
