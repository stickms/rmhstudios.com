//! Vectors and turns, only what the lane needs.

use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V(pub f64, pub f64, pub f64);

impl Add for V {
    type Output = V;
    fn add(self, o: V) -> V {
        V(self.0 + o.0, self.1 + o.1, self.2 + o.2)
    }
}
impl Sub for V {
    type Output = V;
    fn sub(self, o: V) -> V {
        V(self.0 - o.0, self.1 - o.1, self.2 - o.2)
    }
}
impl Mul<f64> for V {
    type Output = V;
    fn mul(self, k: f64) -> V {
        V(self.0 * k, self.1 * k, self.2 * k)
    }
}
impl Neg for V {
    type Output = V;
    fn neg(self) -> V {
        self * -1.0
    }
}
impl AddAssign for V {
    fn add_assign(&mut self, o: V) {
        *self = *self + o;
    }
}
impl SubAssign for V {
    fn sub_assign(&mut self, o: V) {
        *self = *self - o;
    }
}

impl V {
    pub fn dot(self, o: V) -> f64 {
        self.0 * o.0 + self.1 * o.1 + self.2 * o.2
    }
    pub fn cross(self, o: V) -> V {
        V(self.1 * o.2 - self.2 * o.1, self.2 * o.0 - self.0 * o.2, self.0 * o.1 - self.1 * o.0)
    }
    pub fn len(self) -> f64 {
        self.dot(self).sqrt()
    }
    /// A direction of length one; `or` for what has none.
    pub fn unit_or(self, or: V) -> V {
        let len = self.len();
        if len > 1e-9 { self * (1.0 / len) } else { or }
    }
    pub fn array(self) -> [f64; 3] {
        [self.0, self.1, self.2]
    }
}

/// A turn, as a unit quaternion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Q {
    pub v: V,
    pub w: f64,
}

impl Default for Q {
    fn default() -> Self {
        Q { v: V::default(), w: 1.0 }
    }
}

impl Q {
    pub fn turn(self, p: V) -> V {
        let t = self.v.cross(p) * 2.0;
        p + t * self.w + self.v.cross(t)
    }
    /// The turn back.
    pub fn back(self, p: V) -> V {
        Q { v: -self.v, w: self.w }.turn(p)
    }
    /// After turning at `spin` (rad/s, in the world) for `h` seconds.
    pub fn spun(self, spin: V, h: f64) -> Q {
        let v = self.v + (spin * self.w + spin.cross(self.v)) * (h / 2.0);
        let w = self.w - spin.dot(self.v) * (h / 2.0);
        let len = (v.dot(v) + w * w).sqrt();
        Q { v: v * (1.0 / len), w: w / len }
    }
    pub fn array(self) -> [f64; 4] {
        [self.v.0, self.v.1, self.v.2, self.w]
    }
}
