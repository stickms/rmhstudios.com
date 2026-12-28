//! A free trackball: orientation is a quaternion, a drag the exact arcball (`lib/trackball.ts`). Axes are the
//! screen's: x right, y down, z toward the viewer. Rotation vectors are degrees.

use super::math::{atan2, cos, hypot, hypot3, sin};

pub type Quat = [f64; 4];
pub type Mat3 = [f64; 9];
pub type Vec3 = [f64; 3];

const DEG: f64 = std::f64::consts::PI / 180.0;
pub const IDENTITY: Quat = [1.0, 0.0, 0.0, 0.0];

pub fn mul(a: Quat, b: Quat) -> Quat {
    let [aw, ax, ay, az] = a;
    let [bw, bx, by, bz] = b;
    [
        aw * bw - ax * bx - ay * by - az * bz,
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
    ]
}

pub fn normalize(q: Quat) -> Quat {
    let [w, x, y, z] = q;
    let n = (w * w + x * x + y * y + z * z).sqrt();
    let n = if n == 0.0 { 1.0 } else { n };
    [w / n, x / n, y / n, z / n]
}

pub fn from_rotvec(x: f64, y: f64, z: f64) -> Quat {
    let angle = hypot3(x, y, z) * DEG;
    if angle < 1e-12 {
        return IDENTITY;
    }
    let s = sin(angle / 2.0) / (angle / DEG);
    [cos(angle / 2.0), x * s, y * s, z * s]
}

pub fn rotvec_of(q: Quat) -> Vec3 {
    let [mut w, mut x, mut y, mut z] = q;
    if w < 0.0 {
        (w, x, y, z) = (-w, -x, -y, -z);
    }
    let s = hypot3(x, y, z);
    if s < 1e-12 {
        return [2.0 * x / DEG, 2.0 * y / DEG, 2.0 * z / DEG];
    }
    let k = 2.0 * atan2(s, w) / s / DEG;
    [x * k, y * k, z * k]
}

/// Row-major 3x3.
pub fn matrix_of(q: Quat) -> Mat3 {
    let [w, x, y, z] = q;
    [
        1.0 - 2.0 * (y * y + z * z),
        2.0 * (x * y - w * z),
        2.0 * (x * z + w * y),
        2.0 * (x * y + w * z),
        1.0 - 2.0 * (x * x + z * z),
        2.0 * (y * z - w * x),
        2.0 * (x * z - w * y),
        2.0 * (y * z + w * x),
        1.0 - 2.0 * (x * x + y * y),
    ]
}

/// The shortest turn that brings the direction (x, y, z) to the front.
pub fn to_front(x: f64, y: f64, z: f64) -> Quat {
    let w = 1.0 + z;
    // Antipodal has no unique shortest arc; any half turn about a screen axis does.
    if w < 1e-9 {
        return [0.0, 0.0, 1.0, 0.0];
    }
    normalize([w, y, -x, 0.0])
}

/// The turn that carries the point under the pointer from (ax, ay) to (bx, by), in radii from the centre.
pub fn drag_rotvec(ax: f64, ay: f64, bx: f64, by: f64) -> Vec3 {
    let ra2 = ax * ax + ay * ay;
    let rb2 = bx * bx + by * by;
    if ra2 <= 1.0 && rb2 <= 1.0 {
        let az = (1.0 - ra2).sqrt();
        let bz = (1.0 - rb2).sqrt();
        let cx = ay * bz - az * by;
        let cy = az * bx - ax * bz;
        let cz = ax * by - ay * bx;
        let s = hypot3(cx, cy, cz);
        if s < 1e-12 {
            return [0.0; 3];
        }
        let k = atan2(s, ax * bx + ay * by + az * bz) / s / DEG;
        return [cx * k, cy * k, cz * k];
    }
    let mx = (ax + bx) / 2.0;
    let my = (ay + by) / 2.0;
    let r = hypot(mx, my);
    let r = if r == 0.0 { 1.0 } else { r };
    let (dx, dy) = (bx - ax, by - ay);
    let radial = (dx * mx + dy * my) / r;
    let tangential = (dx * -my + dy * mx) / r;
    let rx = radial * mx / r;
    let ry = radial * my / r;
    [-ry / DEG, rx / DEG, tangential / r / DEG]
}
