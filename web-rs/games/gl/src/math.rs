//! Vectors, matrices and colours, column by column as WebGL reads them.

use std::ops::{Add, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

pub const fn vec3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3 { x, y, z }
}

impl Add for Vec3 {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        vec3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl Sub for Vec3 {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        vec3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Mul<f32> for Vec3 {
    type Output = Self;
    fn mul(self, s: f32) -> Self {
        vec3(self.x * s, self.y * s, self.z * s)
    }
}
impl Neg for Vec3 {
    type Output = Self;
    fn neg(self) -> Self {
        self * -1.0
    }
}

impl Vec3 {
    pub const ZERO: Self = vec3(0.0, 0.0, 0.0);
    pub const ONE: Self = vec3(1.0, 1.0, 1.0);
    pub const UP: Self = vec3(0.0, 1.0, 0.0);

    pub fn splat(v: f32) -> Self {
        vec3(v, v, v)
    }
    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: Self) -> Self {
        vec3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }
    /// Itself at length 1; nothing stays nothing.
    pub fn unit(self) -> Self {
        let length = self.length();
        if length > 0.0 { self * (1.0 / length) } else { self }
    }
    pub fn lerp(self, to: Self, t: f32) -> Self {
        self + (to - self) * t
    }
}

/// In which order the three turns of an Euler rotation are applied, as three.js names them.
#[derive(Clone, Copy, Debug, Default)]
pub enum Order {
    #[default]
    Xyz,
    /// Yaw, then pitch, then roll.
    Yxz,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat4(pub [f32; 16]);

impl Default for Mat4 {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Mul for Mat4 {
    type Output = Self;
    fn mul(self, b: Self) -> Self {
        let mut out = [0.0; 16];
        for c in 0..4 {
            for r in 0..4 {
                out[c * 4 + r] = (0..4).map(|k| self.0[k * 4 + r] * b.0[c * 4 + k]).sum();
            }
        }
        Self(out)
    }
}

impl Mat4 {
    pub const IDENTITY: Self = Self([1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);

    fn columns(x: Vec3, y: Vec3, z: Vec3, at: Vec3) -> Self {
        Self([x.x, x.y, x.z, 0.0, y.x, y.y, y.z, 0.0, z.x, z.y, z.z, 0.0, at.x, at.y, at.z, 1.0])
    }

    pub fn translation(at: Vec3) -> Self {
        Self::compose(at, Vec3::ZERO, Order::Xyz, Vec3::ONE)
    }

    /// Scaled, then turned (radians, as `Object3D.rotation`), then put at `at`.
    pub fn compose(at: Vec3, turn: Vec3, order: Order, scale: Vec3) -> Self {
        let (sx, cx) = turn.x.sin_cos();
        let (sy, cy) = turn.y.sin_cos();
        let (sz, cz) = turn.z.sin_cos();
        let rx = Self([1.0, 0.0, 0.0, 0.0, 0.0, cx, sx, 0.0, 0.0, -sx, cx, 0.0, 0.0, 0.0, 0.0, 1.0]);
        let ry = Self([cy, 0.0, -sy, 0.0, 0.0, 1.0, 0.0, 0.0, sy, 0.0, cy, 0.0, 0.0, 0.0, 0.0, 1.0]);
        let rz = Self([cz, sz, 0.0, 0.0, -sz, cz, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
        let mut m = match order {
            Order::Xyz => rx * ry * rz,
            Order::Yxz => ry * rx * rz,
        };
        for r in 0..3 {
            m.0[r] *= scale.x;
            m.0[4 + r] *= scale.y;
            m.0[8 + r] *= scale.z;
        }
        m.0[12] = at.x;
        m.0[13] = at.y;
        m.0[14] = at.z;
        m
    }

    /// An object at `at` whose +Z points to `to` (`Object3D.lookAt`).
    pub fn facing(at: Vec3, to: Vec3, up: Vec3) -> Self {
        let z = (to - at).unit();
        let x = up.cross(z).unit();
        Self::columns(x, z.cross(x), z, at)
    }

    /// What a camera at `eye` sees looking at `target`, rolled by `roll` radians about its own axis.
    pub fn view(eye: Vec3, target: Vec3, up: Vec3, roll: f32) -> Self {
        let z = (eye - target).unit();
        let x = up.cross(z).unit();
        let y = z.cross(x);
        let (s, c) = roll.sin_cos();
        let (x, y) = (x * c + y * s, y * c - x * s);
        Self([x.x, y.x, z.x, 0.0, x.y, y.y, z.y, 0.0, x.z, y.z, z.z, 0.0, -x.dot(eye), -y.dot(eye), -z.dot(eye), 1.0])
    }

    /// `fov` is the vertical one, in degrees, as `PerspectiveCamera`'s.
    pub fn perspective(fov: f32, aspect: f32, near: f32, far: f32) -> Self {
        let f = 1.0 / (fov.to_radians() / 2.0).tan();
        let mut m = [0.0; 16];
        m[0] = f / aspect;
        m[5] = f;
        m[10] = (far + near) / (near - far);
        m[11] = -1.0;
        m[14] = 2.0 * far * near / (near - far);
        Self(m)
    }

    /// The point, and the `w` it is divided by.
    pub fn apply(&self, p: Vec3) -> (Vec3, f32) {
        let m = &self.0;
        let row = |r: usize| m[r] * p.x + m[4 + r] * p.y + m[8 + r] * p.z + m[12 + r];
        (vec3(row(0), row(1), row(2)), row(3))
    }

    pub fn at(&self) -> Vec3 {
        vec3(self.0[12], self.0[13], self.0[14])
    }
}

/// Red, green, blue, as light adds them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

fn linear(v: f32) -> f32 {
    if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

impl Color {
    pub const BLACK: Self = Self { r: 0.0, g: 0.0, b: 0.0 };
    pub const WHITE: Self = Self { r: 1.0, g: 1.0, b: 1.0 };

    pub fn hex(rgb: u32) -> Self {
        let part = |shift: u32| linear(((rgb >> shift) & 255) as f32 / 255.0);
        Self { r: part(16), g: part(8), b: part(0) }
    }

    /// `#rgb`, `#rrggbb` or `rgb(…)`/`rgba(…)`; anything else is white.
    pub fn css(text: &str) -> Self {
        let text = text.trim();
        if let Some(digits) = text.strip_prefix('#') {
            let Ok(value) = u32::from_str_radix(digits, 16) else { return Self::WHITE };
            return match digits.len() {
                3 => Self::hex(((value >> 8) * 17) << 16 | (((value >> 4) & 15) * 17) << 8 | ((value & 15) * 17)),
                6 => Self::hex(value),
                _ => Self::WHITE,
            };
        }
        let inside = text.split_once('(').map(|(_, rest)| rest.trim_end_matches(')'));
        let mut parts = inside.unwrap_or("").split(',').map(|p| p.trim().parse::<f32>().ok());
        match (parts.next().flatten(), parts.next().flatten(), parts.next().flatten()) {
            (Some(r), Some(g), Some(b)) => Self { r: linear(r / 255.0), g: linear(g / 255.0), b: linear(b / 255.0) },
            _ => Self::WHITE,
        }
    }

    pub fn scale(self, s: f32) -> Self {
        Self { r: self.r * s, g: self.g * s, b: self.b * s }
    }

    pub fn lerp(self, to: Self, t: f32) -> Self {
        Self { r: self.r + (to.r - self.r) * t, g: self.g + (to.g - self.g) * t, b: self.b + (to.b - self.b) * t }
    }

    pub fn array(self) -> [f32; 3] {
        [self.r, self.g, self.b]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_ahead_of_the_camera_is_in_the_middle() {
        let eye = vec3(3.0, 4.0, 5.0);
        let target = vec3(-2.0, 0.0, -7.0);
        let both = Mat4::perspective(60.0, 1.5, 0.1, 100.0) * Mat4::view(eye, target, Vec3::UP, 0.3);
        let (p, w) = both.apply(target);
        assert!((p.x / w).abs() < 1e-4 && (p.y / w).abs() < 1e-4 && w > 0.0);
    }

    #[test]
    fn a_quarter_turn_about_y_sends_x_to_minus_z() {
        let m = Mat4::compose(Vec3::ZERO, vec3(0.0, std::f32::consts::FRAC_PI_2, 0.0), Order::Xyz, Vec3::ONE);
        let (p, _) = m.apply(vec3(1.0, 0.0, 0.0));
        assert!((p - vec3(0.0, 0.0, -1.0)).length() < 1e-6);
        assert_eq!(Color::css("#fff"), Color::WHITE);
        assert_eq!(Color::css("rgb(255, 0, 0)"), Color::hex(0xff0000));
    }
}
