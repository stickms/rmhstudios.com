//! The vector, quaternion and matrix sums the entity renderer does in model and world space (metres, Y up), and the
//! mapping from Source space (render/coords.ts). Column major, as the GPU and the GLB have them.

pub use crate::coords::{SOURCE_UNIT, gl_to_src as three_to_src, src_dir_to_gl as src_dir_to_three, src_to_gl as src_to_three};
pub use crate::matrix::Mat4;

pub type V3 = [f64; 3];
/// xyzw.
pub type Quat = [f64; 4];
pub const QUAT_IDENTITY: Quat = [0.0, 0.0, 0.0, 1.0];
pub const IDENTITY: Mat4 = Mat4::IDENTITY;

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn scale(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn length(a: V3) -> f64 {
    dot(a, a).sqrt()
}
pub fn distance(a: V3, b: V3) -> f64 {
    length(sub(a, b))
}
pub fn normalize(a: V3) -> V3 {
    let l = length(a);
    if l > 0.0 { scale(a, 1.0 / l) } else { a }
}
pub fn lerp(a: V3, b: V3, t: f64) -> V3 {
    add(a, scale(sub(b, a), t))
}

pub fn quat_axis(axis: V3, angle: f64) -> Quat {
    let (s, c) = (angle * 0.5).sin_cos();
    [axis[0] * s, axis[1] * s, axis[2] * s, c]
}

pub fn quat_mul(a: Quat, b: Quat) -> Quat {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        ax * bw + aw * bx + ay * bz - az * by,
        ay * bw + aw * by + az * bx - ax * bz,
        az * bw + aw * bz + ax * by - ay * bx,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

pub fn quat_conj(q: Quat) -> Quat {
    [-q[0], -q[1], -q[2], q[3]]
}

pub fn quat_normalize(q: Quat) -> Quat {
    let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if l == 0.0 { QUAT_IDENTITY } else { [q[0] / l, q[1] / l, q[2] / l, q[3] / l] }
}

/// The shortest arc from `a` toward `b` (QuaternionSlerp).
pub fn quat_slerp(a: Quat, b: Quat, t: f64) -> Quat {
    let mut b = b;
    let mut cos = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    if cos < 0.0 {
        cos = -cos;
        b = [-b[0], -b[1], -b[2], -b[3]];
    }
    let (s0, s1) = if cos > 0.9999 {
        (1.0 - t, t)
    } else {
        let omega = cos.min(1.0).acos();
        let sin = omega.sin();
        (((1.0 - t) * omega).sin() / sin, (t * omega).sin() / sin)
    };
    let q =
        [s0 * a[0] + s1 * b[0], s0 * a[1] + s1 * b[1], s0 * a[2] + s1 * b[2], s0 * a[3] + s1 * b[3]];
    quat_normalize(q)
}

/// The turn that takes unit vector `from` onto unit vector `to`.
pub fn quat_between(from: V3, to: V3) -> Quat {
    let r = dot(from, to) + 1.0;
    let q = if r < f64::EPSILON {
        if from[0].abs() > from[2].abs() {
            [-from[1], from[0], 0.0, 0.0]
        } else {
            [0.0, -from[2], from[1], 0.0]
        }
    } else {
        let c = cross(from, to);
        [c[0], c[1], c[2], r]
    };
    quat_normalize(q)
}

pub fn rotate(q: Quat, v: V3) -> V3 {
    let u = [q[0], q[1], q[2]];
    let t = scale(cross(u, v), 2.0);
    add(add(v, scale(t, q[3])), cross(u, t))
}

pub fn compose(pos: V3, q: Quat, s: V3) -> Mat4 {
    let [x, y, z, w] = q;
    let (x2, y2, z2) = (x + x, y + y, z + z);
    let (xx, xy, xz) = (x * x2, x * y2, x * z2);
    let (yy, yz, zz) = (y * y2, y * z2, z * z2);
    let (wx, wy, wz) = (w * x2, w * y2, w * z2);
    Mat4([
        (1.0 - (yy + zz)) * s[0],
        (xy + wz) * s[0],
        (xz - wy) * s[0],
        0.0,
        (xy - wz) * s[1],
        (1.0 - (xx + zz)) * s[1],
        (yz + wx) * s[1],
        0.0,
        (xz + wy) * s[2],
        (yz - wx) * s[2],
        (1.0 - (xx + yy)) * s[2],
        0.0,
        pos[0],
        pos[1],
        pos[2],
        1.0,
    ])
}

pub fn mat_from(pos: V3, q: Quat) -> Mat4 {
    compose(pos, q, [1.0; 3])
}

/// `a * b`: `b` first.
pub fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    *a * *b
}

pub fn position(m: &Mat4) -> V3 {
    [m.0[12], m.0[13], m.0[14]]
}

pub fn set_position(m: &mut Mat4, p: V3) {
    m.0[12] = p[0];
    m.0[13] = p[1];
    m.0[14] = p[2];
}

pub fn transform_point(m: &Mat4, p: V3) -> V3 {
    m.transform_point(p)
}

/// The upper 3x3 applied to a direction, not normalised.
pub fn transform_dir(m: &Mat4, v: V3) -> V3 {
    m.transform_vector(v)
}

pub fn determinant(m: &Mat4) -> f64 {
    let [a, b, c, d, e, f, g, h, i, j, k, l, m0, n, o, p] = m.0;
    let s0 = a * f - b * e;
    let s1 = a * g - c * e;
    let s2 = a * h - d * e;
    let s3 = b * g - c * f;
    let s4 = b * h - d * f;
    let s5 = c * h - d * g;
    let c5 = k * p - l * o;
    let c4 = j * p - l * n;
    let c3 = j * o - k * n;
    let c2 = i * p - l * m0;
    let c1 = i * o - k * m0;
    let c0 = i * n - j * m0;
    s0 * c5 - s1 * c4 + s2 * c3 + s3 * c2 - s4 * c1 + s5 * c0
}

/// The inverse; all zeros when there is none.
pub fn invert(m: &Mat4) -> Mat4 {
    let [a, b, c, d, e, f, g, h, i, j, k, l, m0, n, o, p] = m.0;
    let s0 = a * f - b * e;
    let s1 = a * g - c * e;
    let s2 = a * h - d * e;
    let s3 = b * g - c * f;
    let s4 = b * h - d * f;
    let s5 = c * h - d * g;
    let c5 = k * p - l * o;
    let c4 = j * p - l * n;
    let c3 = j * o - k * n;
    let c2 = i * p - l * m0;
    let c1 = i * o - k * m0;
    let c0 = i * n - j * m0;
    let det = s0 * c5 - s1 * c4 + s2 * c3 + s3 * c2 - s4 * c1 + s5 * c0;
    if det == 0.0 {
        return Mat4([0.0; 16]);
    }
    let r = 1.0 / det;
    Mat4([
        (f * c5 - g * c4 + h * c3) * r,
        (-b * c5 + c * c4 - d * c3) * r,
        (n * s5 - o * s4 + p * s3) * r,
        (-j * s5 + k * s4 - l * s3) * r,
        (-e * c5 + g * c2 - h * c1) * r,
        (a * c5 - c * c2 + d * c1) * r,
        (-m0 * s5 + o * s2 - p * s1) * r,
        (i * s5 - k * s2 + l * s1) * r,
        (e * c4 - f * c2 + h * c0) * r,
        (-a * c4 + b * c2 - d * c0) * r,
        (m0 * s4 - n * s2 + p * s0) * r,
        (-i * s4 + j * s2 - l * s0) * r,
        (-e * c3 + f * c1 - g * c0) * r,
        (a * c3 - b * c1 + c * c0) * r,
        (-m0 * s3 + n * s1 - o * s0) * r,
        (i * s3 - j * s1 + k * s0) * r,
    ])
}

/// The rotation of a matrix whose upper 3x3 has no scale.
pub fn quat_from_mat(m: &Mat4) -> Quat {
    let m = &m.0;
    let (m11, m12, m13) = (m[0], m[4], m[8]);
    let (m21, m22, m23) = (m[1], m[5], m[9]);
    let (m31, m32, m33) = (m[2], m[6], m[10]);
    let trace = m11 + m22 + m33;
    if trace > 0.0 {
        let s = 0.5 / (trace + 1.0).sqrt();
        [(m32 - m23) * s, (m13 - m31) * s, (m21 - m12) * s, 0.25 / s]
    } else if m11 > m22 && m11 > m33 {
        let s = 2.0 * (1.0 + m11 - m22 - m33).sqrt();
        [0.25 * s, (m12 + m21) / s, (m13 + m31) / s, (m32 - m23) / s]
    } else if m22 > m33 {
        let s = 2.0 * (1.0 + m22 - m11 - m33).sqrt();
        [(m12 + m21) / s, 0.25 * s, (m23 + m32) / s, (m13 - m31) / s]
    } else {
        let s = 2.0 * (1.0 + m33 - m11 - m22).sqrt();
        [(m13 + m31) / s, (m23 + m32) / s, 0.25 * s, (m21 - m12) / s]
    }
}

/// Position, rotation and scale of a matrix.
pub fn decompose(m: &Mat4) -> (V3, Quat, V3) {
    let mut s = [
        length([m.0[0], m.0[1], m.0[2]]),
        length([m.0[4], m.0[5], m.0[6]]),
        length([m.0[8], m.0[9], m.0[10]]),
    ];
    if determinant(m) < 0.0 {
        s[0] = -s[0];
    }
    let mut r = *m;
    for c in 0..3 {
        let k = if s[c] != 0.0 { 1.0 / s[c] } else { 0.0 };
        for row in 0..3 {
            r.0[c * 4 + row] *= k;
        }
    }
    (position(m), quat_from_mat(&r), s)
}

/// A small generator for what need not repeat anywhere else (scatter, spin, which sequence of an activity).
#[derive(Clone, Debug)]
pub struct Rng(pub u64);

impl Default for Rng {
    fn default() -> Self {
        Rng(0x9e37_79b9_7f4a_7c15)
    }
}

impl Rng {
    /// A number in [0, 1).
    pub fn next_f64(&mut self) -> f64 {
        // splitmix64
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}
