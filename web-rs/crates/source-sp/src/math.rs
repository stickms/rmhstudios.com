//! `math.ts`: quaternions and 3×3 matrices whose columns are forward, left, up (AngleMatrix,
//! AngleQuaternion, MatrixAngles), and JavaScript's ways of writing a number.

use source_formats::math::js;
pub use source_formats::math::{QAngle, Vec3, vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quat {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub w: f64,
}

impl Quat {
    pub const IDENTITY: Quat = Quat { x: 0.0, y: 0.0, z: 0.0, w: 1.0 };

    /// The inverse of a unit quaternion.
    pub fn inverse(self) -> Quat {
        Quat { x: -self.x, y: -self.y, z: -self.z, w: self.w }
    }
}

/// Row-major.
pub type Mat3 = [f64; 9];

const D2R: f64 = std::f64::consts::PI / 180.0;
const R2D: f64 = 180.0 / std::f64::consts::PI;

pub fn quat_from_angles(a: Vec3) -> Quat {
    let sy = js::sin(a.y * D2R * 0.5);
    let cy = js::cos(a.y * D2R * 0.5);
    let sp = js::sin(a.x * D2R * 0.5);
    let cp = js::cos(a.x * D2R * 0.5);
    let sr = js::sin(a.z * D2R * 0.5);
    let cr = js::cos(a.z * D2R * 0.5);
    Quat {
        x: sr * cp * cy - cr * sp * sy,
        y: cr * sp * cy + sr * cp * sy,
        z: cr * cp * sy - sr * sp * cy,
        w: cr * cp * cy + sr * sp * sy,
    }
}

pub fn mat_from_quat(q: Quat) -> Mat3 {
    let Quat { x, y, z, w } = q;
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

pub fn mat_from_angles(a: Vec3) -> Mat3 {
    let sy = js::sin(a.y * D2R);
    let cy = js::cos(a.y * D2R);
    let sp = js::sin(a.x * D2R);
    let cp = js::cos(a.x * D2R);
    let sr = js::sin(a.z * D2R);
    let cr = js::cos(a.z * D2R);
    [
        cp * cy,
        sr * sp * cy + cr * -sy,
        cr * sp * cy + -sr * -sy,
        cp * sy,
        sr * sp * sy + cr * cy,
        cr * sp * sy + -sr * cy,
        -sp,
        sr * cp,
        cr * cp,
    ]
}

pub fn angles_from_mat(m: &Mat3) -> QAngle {
    let xy = (m[0] * m[0] + m[3] * m[3]).sqrt();
    let pitch = js::atan2(-m[6], xy) * R2D;
    if xy > 0.001 {
        vec3(pitch, js::atan2(m[3], m[0]) * R2D, js::atan2(m[7], m[8]) * R2D)
    } else {
        vec3(pitch, js::atan2(-m[1], m[4]) * R2D, 0.0)
    }
}

pub fn angles_from_quat(q: Quat) -> QAngle {
    angles_from_mat(&mat_from_quat(q))
}

/// M · v.
pub fn mat_mul_vec(m: &Mat3, v: Vec3) -> Vec3 {
    vec3(
        m[0] * v.x + m[1] * v.y + m[2] * v.z,
        m[3] * v.x + m[4] * v.y + m[5] * v.z,
        m[6] * v.x + m[7] * v.y + m[8] * v.z,
    )
}

/// Mᵀ · v, the inverse rotation.
pub fn mat_t_mul_vec(m: &Mat3, v: Vec3) -> Vec3 {
    vec3(
        m[0] * v.x + m[3] * v.y + m[6] * v.z,
        m[1] * v.x + m[4] * v.y + m[7] * v.z,
        m[2] * v.x + m[5] * v.y + m[8] * v.z,
    )
}

/// A · B.
pub fn mat_mul(a: &Mat3, b: &Mat3) -> Mat3 {
    std::array::from_fn(|k| {
        let (i, j) = (k / 3, k % 3);
        a[i * 3] * b[j] + a[i * 3 + 1] * b[3 + j] + a[i * 3 + 2] * b[6 + j]
    })
}

pub fn transpose(m: &Mat3) -> Mat3 {
    std::array::from_fn(|k| m[(k % 3) * 3 + k / 3])
}

/// Turns `v` by `q`.
pub fn quat_rotate(q: Quat, v: Vec3) -> Vec3 {
    let Quat { x, y, z, w } = q;
    let tx = 2.0 * (y * v.z - z * v.y);
    let ty = 2.0 * (z * v.x - x * v.z);
    let tz = 2.0 * (x * v.y - y * v.x);
    vec3(v.x + w * tx + (y * tz - z * ty), v.y + w * ty + (z * tx - x * tz), v.z + w * tz + (x * ty - y * tx))
}

/// a ⊗ b.
pub fn quat_mul(a: Quat, b: Quat) -> Quat {
    Quat {
        x: a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y,
        y: a.w * b.y - a.x * b.z + a.y * b.w + a.z * b.x,
        z: a.w * b.z + a.x * b.y - a.y * b.x + a.z * b.w,
        w: a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
    }
}

pub fn quat_from_mat(m: &Mat3) -> Quat {
    let tr = m[0] + m[4] + m[8];
    if tr > 0.0 {
        let s = (tr + 1.0).sqrt() * 2.0;
        Quat { w: 0.25 * s, x: (m[7] - m[5]) / s, y: (m[2] - m[6]) / s, z: (m[3] - m[1]) / s }
    } else if m[0] > m[4] && m[0] > m[8] {
        let s = (1.0 + m[0] - m[4] - m[8]).sqrt() * 2.0;
        Quat { w: (m[7] - m[5]) / s, x: 0.25 * s, y: (m[1] + m[3]) / s, z: (m[2] + m[6]) / s }
    } else if m[4] > m[8] {
        let s = (1.0 + m[4] - m[0] - m[8]).sqrt() * 2.0;
        Quat { w: (m[2] - m[6]) / s, x: (m[1] + m[3]) / s, y: 0.25 * s, z: (m[5] + m[7]) / s }
    } else {
        let s = (1.0 + m[8] - m[0] - m[4]).sqrt() * 2.0;
        Quat { w: (m[3] - m[1]) / s, x: (m[2] + m[6]) / s, y: (m[5] + m[7]) / s, z: 0.25 * s }
    }
}

pub fn hypot3(v: Vec3) -> f64 {
    js::hypot(&[v.x, v.y, v.z])
}

pub fn hypot2(x: f64, y: f64) -> f64 {
    js::hypot(&[x, y])
}

/// The fewest digits that read back as `n`, in the form "1.25e-3". Two of them can lie equally near; Rust takes the
/// upper one and JavaScript the even one.
fn shortest(n: f64) -> String {
    let s = format!("{n:e}");
    let (digits, exponent) = s.split_once('e').expect("an exponent");
    let last = digits.as_bytes()[digits.len() - 1];
    if last.is_multiple_of(2) {
        return s;
    }
    let below = format!("{}{}", &digits[..digits.len() - 1], char::from(last - 1));
    let places = digits.split_once('.').map_or(0, |(_, d)| d.len());
    let exact = format!("{:.*e}", places + 60, n);
    let point = if places == 0 { "." } else { "" };
    let between = exact.strip_prefix(&format!("{below}{point}5")).and_then(|rest| rest.split_once('e'));
    let even = format!("{below}e{exponent}");
    let tie = between.is_some_and(|(rest, _)| rest.bytes().all(|b| b == b'0')) && even.parse() == Ok(n);
    if tie { even } else { s }
}

/// "1.25e-3" written out.
fn plain(s: &str) -> String {
    let (digits, exponent) = s.split_once('e').expect("an exponent");
    let (sign, digits) = digits.strip_prefix('-').map_or(("", digits), |d| ("-", d));
    let e: i32 = exponent.parse().expect("a number");
    let digits = digits.replace('.', "");
    let whole = e + 1;
    if whole <= 0 {
        return format!("{sign}0.{}{digits}", "0".repeat(whole.unsigned_abs() as usize));
    }
    let whole = whole as usize;
    if digits.len() <= whole {
        return format!("{sign}{digits}{}", "0".repeat(whole - digits.len()));
    }
    format!("{sign}{}.{}", &digits[..whole], &digits[whole..])
}

/// `String(n)`.
pub fn js_number_to_string(n: f64) -> String {
    if n.is_nan() {
        return "NaN".into();
    }
    if n == 0.0 {
        return "0".into();
    }
    if n.is_infinite() {
        return if n > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    let s = shortest(n);
    if (1e-6..1e21).contains(&n.abs()) {
        return plain(&s);
    }
    match s.split_once("e-") {
        Some(_) => s,
        None => s.replace('e', "e+"),
    }
}

/// `n.toFixed(digits)`: halves of the exact value go away from zero.
pub fn js_to_fixed(n: f64, digits: usize) -> String {
    if n.is_nan() || n.abs() >= 1e21 {
        return js_number_to_string(n);
    }
    // A tie ends one digit further on, so this many digits show it exactly.
    let exact = format!("{:.*}", digits + 60, n.abs());
    let dot = exact.find('.').expect("a decimal point");
    let mut kept: Vec<u8> = exact.as_bytes()[..dot + 1 + digits].to_vec();
    if exact.as_bytes()[dot + 1 + digits] >= b'5' {
        let mut carry = true;
        for c in kept.iter_mut().rev() {
            match *c {
                b'.' => {}
                b'9' => *c = b'0',
                _ => {
                    *c += 1;
                    carry = false;
                    break;
                }
            }
        }
        if carry {
            kept.insert(0, b'1');
        }
    }
    if digits == 0 {
        kept.pop();
    }
    let text = String::from_utf8(kept).expect("digits");
    if n < 0.0 { format!("-{text}") } else { text }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_as_javascript_writes_them() {
        for (n, s) in [
            (0.0, "0"),
            (-0.0, "0"),
            (1.5, "1.5"),
            (1e21, "1e+21"),
            (123456789012345680000.0, "123456789012345680000"),
            (1e-7, "1e-7"),
            (0.000001, "0.000001"),
            (-1.25e-9, "-1.25e-9"),
        ] {
            assert_eq!(js_number_to_string(n), s);
        }
        assert_eq!(js_to_fixed(0.0078125, 6), "0.007813");
        assert_eq!(js_to_fixed(-0.0078125, 6), "-0.007813");
        assert_eq!(js_to_fixed(9.9999999, 6), "10.000000");
        assert_eq!(js_to_fixed(1.005, 2), "1.00");
        assert_eq!(js_to_fixed(2.5, 0), "3");
    }
}
