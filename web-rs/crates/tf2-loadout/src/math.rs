//! Vectors, turns and matrices in doubles, each sum done as three.js does it: the simulation has to come out the same,
//! and it adds up over thousands of steps. `gl` has its own in singles, for drawing.

use std::ops::{Add, AddAssign, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

pub const fn v3(x: f64, y: f64, z: f64) -> V3 {
    V3 { x, y, z }
}

impl From<[f64; 3]> for V3 {
    fn from([x, y, z]: [f64; 3]) -> Self {
        v3(x, y, z)
    }
}
impl Add for V3 {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        v3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl AddAssign for V3 {
    fn add_assign(&mut self, o: Self) {
        *self = *self + o;
    }
}
impl Sub for V3 {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        v3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Mul<f64> for V3 {
    type Output = Self;
    fn mul(self, by: f64) -> Self {
        v3(self.x * by, self.y * by, self.z * by)
    }
}
/// Each part by the other's.
impl Mul for V3 {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        v3(self.x * o.x, self.y * o.y, self.z * o.z)
    }
}

impl V3 {
    pub const ZERO: Self = v3(0.0, 0.0, 0.0);
    pub const ONE: Self = v3(1.0, 1.0, 1.0);
    pub const X: Self = v3(1.0, 0.0, 0.0);
    pub const Y: Self = v3(0.0, 1.0, 0.0);
    pub const Z: Self = v3(0.0, 0.0, 1.0);

    pub fn array(self) -> [f64; 3] {
        [self.x, self.y, self.z]
    }
    pub fn map(self, f: impl Fn(f64) -> f64) -> Self {
        v3(f(self.x), f(self.y), f(self.z))
    }
    /// Nothing for a part there is none of.
    pub fn part(self, i: usize) -> f64 {
        self.array().get(i).copied().unwrap_or(0.0)
    }
    pub fn part_mut(&mut self, i: usize) -> Option<&mut f64> {
        match i {
            0 => Some(&mut self.x),
            1 => Some(&mut self.y),
            2 => Some(&mut self.z),
            _ => None,
        }
    }
    pub fn dot(self, o: Self) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: Self) -> Self {
        v3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }
    pub fn distance(self, o: Self) -> f64 {
        (self - o).length()
    }
    pub fn over(self, by: f64) -> Self {
        self * (1.0 / by)
    }
    /// Nothing stays nothing.
    pub fn normal(self) -> Self {
        let length = self.length();
        self.over(if length == 0.0 { 1.0 } else { length })
    }
    pub fn lerp(self, to: Self, t: f64) -> Self {
        self + (to - self) * t
    }
}

/// A turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quat {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub w: f64,
}

impl Default for Quat {
    fn default() -> Self {
        Self::IDENTITY
    }
}

/// `a * b` turns by `b` first.
impl Mul for Quat {
    type Output = Self;
    fn mul(self, b: Self) -> Self {
        let a = self;
        quat(
            a.x * b.w + a.w * b.x + a.y * b.z - a.z * b.y,
            a.y * b.w + a.w * b.y + a.z * b.x - a.x * b.z,
            a.z * b.w + a.w * b.z + a.x * b.y - a.y * b.x,
            a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
        )
    }
}

pub const fn quat(x: f64, y: f64, z: f64, w: f64) -> Quat {
    Quat { x, y, z, w }
}

impl Quat {
    pub const IDENTITY: Self = quat(0.0, 0.0, 0.0, 1.0);

    pub fn array(self) -> [f64; 4] {
        [self.x, self.y, self.z, self.w]
    }
    pub fn axis(axis: V3, angle: f64) -> Self {
        let (sin, cos) = (angle / 2.0).sin_cos();
        quat(axis.x * sin, axis.y * sin, axis.z * sin, cos)
    }
    /// The way back.
    pub fn back(self) -> Self {
        quat(-self.x, -self.y, -self.z, self.w)
    }
    fn times(self, by: f64) -> Self {
        quat(self.x * by, self.y * by, self.z * by, self.w * by)
    }
    fn dot(self, o: Self) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z + self.w * o.w
    }
    fn normal(self) -> Self {
        let length = self.dot(self).sqrt();
        if length == 0.0 { Self::IDENTITY } else { self.times(1.0 / length) }
    }
    /// From one direction to another, both of length 1.
    pub fn between(from: V3, to: V3) -> Self {
        let r = from.dot(to) + 1.0;
        let turn = if r >= 1e-8 {
            let c = from.cross(to);
            quat(c.x, c.y, c.z, r)
        } else if from.x.abs() > from.z.abs() {
            quat(-from.y, from.x, 0.0, 0.0)
        } else {
            quat(0.0, -from.z, from.y, 0.0)
        };
        turn.normal()
    }
    pub fn slerp(self, to: Self, t: f64) -> Self {
        let dot = self.dot(to);
        let (to, dot) = if dot < 0.0 { (to.times(-1.0), -dot) } else { (to, dot) };
        let mix = |a: f64, b: f64| {
            let from = self.times(a);
            let to = to.times(b);
            quat(from.x + to.x, from.y + to.y, from.z + to.z, from.w + to.w)
        };
        if dot < 0.9995 {
            let angle = dot.acos();
            let sin = angle.sin();
            mix(((1.0 - t) * angle).sin() / sin, (t * angle).sin() / sin)
        } else {
            mix(1.0 - t, t).normal()
        }
    }
    pub fn turn(self, v: V3) -> V3 {
        let q = v3(self.x, self.y, self.z);
        let t = q.cross(v) * 2.0;
        v + t * self.w + q.cross(t)
    }
}

/// Four columns of four, one after the other, as three.js, glTF and WebGL have them: the last is where it is.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
pub struct Mat4(pub [f64; 16]);

impl Default for Mat4 {
    fn default() -> Self {
        Self::IDENTITY
    }
}

/// `a * b` moves by `b` first.
impl Mul for Mat4 {
    type Output = Self;
    fn mul(self, b: Self) -> Self {
        let a = &self.0;
        Self(std::array::from_fn(|i| (0..4).map(|k| a[k * 4 + i % 4] * b.0[i / 4 * 4 + k]).sum()))
    }
}

impl Mat4 {
    pub const IDENTITY: Self =
        Self([1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);

    pub fn place(at: V3, turn: Quat, scale: V3) -> Self {
        let Quat { x, y, z, w } = turn;
        let (x2, y2, z2) = (x + x, y + y, z + z);
        let (xx, xy, xz) = (x * x2, x * y2, x * z2);
        let (yy, yz, zz) = (y * y2, y * z2, z * z2);
        let (wx, wy, wz) = (w * x2, w * y2, w * z2);
        let a = v3(1.0 - (yy + zz), xy + wz, xz - wy) * scale.x;
        let b = v3(xy - wz, 1.0 - (xx + zz), yz + wx) * scale.y;
        let c = v3(xz + wy, yz - wx, 1.0 - (xx + yy)) * scale.z;
        Self([a.x, a.y, a.z, 0.0, b.x, b.y, b.z, 0.0, c.x, c.y, c.z, 0.0, at.x, at.y, at.z, 1.0])
    }

    /// The first three of a column.
    pub fn column(&self, i: usize) -> V3 {
        v3(self.0[i * 4], self.0[i * 4 + 1], self.0[i * 4 + 2])
    }
    pub fn at(&self) -> V3 {
        self.column(3)
    }

    pub fn point(&self, p: V3) -> V3 {
        self.column(0) * p.x + self.column(1) * p.y + self.column(2) * p.z + self.at()
    }

    /// The turn in it, whatever its size.
    pub fn turn(&self) -> Quat {
        let columns = [self.column(0), self.column(1), self.column(2)];
        let det = columns[0].dot(columns[1].cross(columns[2]));
        if det == 0.0 {
            return Quat::IDENTITY;
        }
        // One that mirrors is taken to be turned over along its first side.
        let sizes = columns.map(V3::length);
        let x = columns[0] * (1.0 / if det < 0.0 { -sizes[0] } else { sizes[0] });
        let (y, z) = (columns[1] * (1.0 / sizes[1]), columns[2] * (1.0 / sizes[2]));
        let trace = x.x + y.y + z.z;
        if trace > 0.0 {
            let s = 0.5 / (trace + 1.0).sqrt();
            quat((y.z - z.y) * s, (z.x - x.z) * s, (x.y - y.x) * s, 0.25 / s)
        } else if x.x > y.y && x.x > z.z {
            let s = 2.0 * (1.0 + x.x - y.y - z.z).sqrt();
            quat(0.25 * s, (y.x + x.y) / s, (z.x + x.z) / s, (y.z - z.y) / s)
        } else if y.y > z.z {
            let s = 2.0 * (1.0 + y.y - x.x - z.z).sqrt();
            quat((y.x + x.y) / s, 0.25 * s, (z.y + y.z) / s, (z.x - x.z) / s)
        } else {
            let s = 2.0 * (1.0 + z.z - x.x - y.y).sqrt();
            quat((z.x + x.z) / s, (z.y + y.z) / s, 0.25 * s, (x.y - y.x) / s)
        }
    }

    /// The way back of one that moves, turns and sizes. One with no way back gives nothing but zeros.
    pub fn back(&self) -> Self {
        let (a, b, c) = (self.column(0), self.column(1), self.column(2));
        let det = a.dot(b.cross(c));
        if det == 0.0 {
            return Self([0.0; 16]);
        }
        let rows = [b.cross(c), c.cross(a), a.cross(b)].map(|row| row * (1.0 / det));
        let at = self.at();
        let [x, y, z] = rows;
        Self([
            x.x, y.x, z.x, 0.0, x.y, y.y, z.y, 0.0, x.z, y.z, z.z, 0.0, -x.dot(at), -y.dot(at), -z.dot(at), 1.0,
        ])
    }

    /// Of its three sides the longest.
    pub fn size(&self) -> f64 {
        [0, 1, 2].map(|i| self.column(i).dot(self.column(i))).into_iter().fold(0.0, f64::max).sqrt()
    }
}

/// `a + (b - a) * t`, past its ends too.
pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// Where low is above high it is low. What is no number stays none.
pub fn clamp(v: f64, low: f64, high: f64) -> f64 {
    if v.is_nan() { v } else { low.max(high.min(v)) }
}

/// A box along the axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: V3,
    pub max: V3,
}

/// One with nothing in it.
impl Default for Bounds {
    fn default() -> Self {
        Self { min: V3::ONE * f64::INFINITY, max: V3::ONE * f64::NEG_INFINITY }
    }
}

impl Bounds {
    fn empty(&self) -> bool {
        self.max.x < self.min.x || self.max.y < self.min.y || self.max.z < self.min.z
    }
    pub fn size(&self) -> V3 {
        if self.empty() { V3::ZERO } else { self.max - self.min }
    }
    pub fn middle(&self) -> V3 {
        if self.empty() { V3::ZERO } else { (self.min + self.max) * 0.5 }
    }
    pub fn has(&self, p: V3) -> bool {
        (0..3).all(|i| p.part(i) >= self.min.part(i) && p.part(i) <= self.max.part(i))
    }
}
