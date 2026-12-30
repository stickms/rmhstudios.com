//! The 4×4 matrices the renderer needs, column-major as WebGL reads them, computed in `f64` in the order three.js
//! computes them so that placements equal the TypeScript's.

use std::ops::Mul;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat4(pub [f64; 16]);

impl Default for Mat4 {
    fn default() -> Self {
        Mat4::IDENTITY
    }
}

impl Mat4 {
    pub const IDENTITY: Mat4 = Mat4([1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);

    /// From rows, as one writes a matrix down.
    pub fn from_rows(r: [[f64; 4]; 4]) -> Mat4 {
        let mut m = [0.0; 16];
        for (row, values) in r.iter().enumerate() {
            for (col, v) in values.iter().enumerate() {
                m[col * 4 + row] = *v;
            }
        }
        Mat4(m)
    }

    pub fn translation(x: f64, y: f64, z: f64) -> Mat4 {
        let mut m = Mat4::IDENTITY;
        m.0[12] = x;
        m.0[13] = y;
        m.0[14] = z;
        m
    }

    pub fn scale(x: f64, y: f64, z: f64) -> Mat4 {
        let mut m = Mat4::IDENTITY;
        m.0[0] = x;
        m.0[5] = y;
        m.0[10] = z;
        m
    }

    pub fn transform_point(&self, p: [f64; 3]) -> [f64; 3] {
        let e = &self.0;
        [
            e[0] * p[0] + e[4] * p[1] + e[8] * p[2] + e[12],
            e[1] * p[0] + e[5] * p[1] + e[9] * p[2] + e[13],
            e[2] * p[0] + e[6] * p[1] + e[10] * p[2] + e[14],
        ]
    }

    pub fn transform_vector(&self, p: [f64; 3]) -> [f64; 3] {
        let e = &self.0;
        [
            e[0] * p[0] + e[4] * p[1] + e[8] * p[2],
            e[1] * p[0] + e[5] * p[1] + e[9] * p[2],
            e[2] * p[0] + e[6] * p[1] + e[10] * p[2],
        ]
    }

    /// The inverse of a rotation and translation (no scale): a camera's view matrix from its placement.
    pub fn rigid_inverse(&self) -> Mat4 {
        let e = &self.0;
        let t = [e[12], e[13], e[14]];
        let col = |c: usize| [e[c * 4], e[c * 4 + 1], e[c * 4 + 2]];
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let (x, y, z) = (col(0), col(1), col(2));
        Mat4::from_rows([
            [x[0], x[1], x[2], -dot(x, t)],
            [y[0], y[1], y[2], -dot(y, t)],
            [z[0], z[1], z[2], -dot(z, t)],
            [0.0, 0.0, 0.0, 1.0],
        ])
    }

    /// three's PerspectiveCamera projection: vertical field of view in degrees, GL depth.
    pub fn perspective(fov_y_degrees: f64, aspect: f64, near: f64, far: f64) -> Mat4 {
        let top = near * source_formats::math::js::tan(fov_y_degrees.to_radians() * 0.5);
        let height = 2.0 * top;
        let width = aspect * height;
        Mat4::from_rows([
            [2.0 * near / width, 0.0, 0.0, 0.0],
            [0.0, 2.0 * near / height, 0.0, 0.0],
            [0.0, 0.0, -(far + near) / (far - near), -2.0 * far * near / (far - near)],
            [0.0, 0.0, -1.0, 0.0],
        ])
    }

    pub fn to_f32(&self) -> [f32; 16] {
        std::array::from_fn(|i| self.0[i] as f32)
    }
}

impl Mul for Mat4 {
    type Output = Mat4;
    fn mul(self, b: Mat4) -> Mat4 {
        let a = &self.0;
        let b = &b.0;
        Mat4(std::array::from_fn(|i| {
            let (col, row) = (i / 4, i % 4);
            a[row] * b[col * 4]
                + a[4 + row] * b[col * 4 + 1]
                + a[8 + row] * b[col * 4 + 2]
                + a[12 + row] * b[col * 4 + 3]
        }))
    }
}
