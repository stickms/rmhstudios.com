//! Shapes, centred where three.js centres them, facing outwards with the same winding.

use std::f32::consts::{PI, TAU};

use crate::math::{Mat4, Order, Vec3, vec3};

/// Corners, and which three make each face. `color` is empty unless each corner has its own.
#[derive(Clone, Debug, Default)]
pub struct Geometry {
    pub position: Vec<f32>,
    pub normal: Vec<f32>,
    pub uv: Vec<f32>,
    pub color: Vec<f32>,
    /// Empty: every three corners are a face (or every two a line).
    pub index: Vec<u32>,
}

impl Geometry {
    pub fn corners(&self) -> usize {
        self.position.len() / 3
    }

    pub fn push(&mut self, p: Vec3, n: Vec3, u: f32, v: f32) {
        self.position.extend([p.x, p.y, p.z]);
        self.normal.extend([n.x, n.y, n.z]);
        self.uv.extend([u, v]);
    }

    pub fn face(&mut self, a: u32, b: u32, c: u32) {
        self.index.extend([a, b, c]);
    }

    fn at(&self, i: usize) -> Vec3 {
        vec3(self.position[i * 3], self.position[i * 3 + 1], self.position[i * 3 + 2])
    }

    /// Moves every corner by `m`; normals turn with it.
    pub fn transform(mut self, m: Mat4) -> Self {
        let origin = m.at();
        // The cofactors of the upper 3 by 3, which keep a normal square to its face under an uneven scale.
        let a = m.apply(vec3(1.0, 0.0, 0.0)).0 - origin;
        let b = m.apply(vec3(0.0, 1.0, 0.0)).0 - origin;
        let c = m.apply(vec3(0.0, 0.0, 1.0)).0 - origin;
        let (x, y, z) = (b.cross(c), c.cross(a), a.cross(b));
        for i in 0..self.corners() {
            let p = m.apply(self.at(i)).0;
            self.position[i * 3..i * 3 + 3].copy_from_slice(&[p.x, p.y, p.z]);
            if self.normal.len() >= i * 3 + 3 {
                let n = &self.normal[i * 3..i * 3 + 3];
                let n = (x * n[0] + y * n[1] + z * n[2]).unit();
                self.normal[i * 3..i * 3 + 3].copy_from_slice(&[n.x, n.y, n.z]);
            }
        }
        self
    }

    pub fn rotate_x(self, a: f32) -> Self {
        self.transform(Mat4::compose(Vec3::ZERO, vec3(a, 0.0, 0.0), Order::Xyz, Vec3::ONE))
    }
    pub fn rotate_y(self, a: f32) -> Self {
        self.transform(Mat4::compose(Vec3::ZERO, vec3(0.0, a, 0.0), Order::Xyz, Vec3::ONE))
    }
    pub fn rotate_z(self, a: f32) -> Self {
        self.transform(Mat4::compose(Vec3::ZERO, vec3(0.0, 0.0, a), Order::Xyz, Vec3::ONE))
    }
    pub fn scaled(self, x: f32, y: f32, z: f32) -> Self {
        self.transform(Mat4::compose(Vec3::ZERO, Vec3::ZERO, Order::Xyz, vec3(x, y, z)))
    }
    pub fn translated(self, x: f32, y: f32, z: f32) -> Self {
        self.transform(Mat4::translation(vec3(x, y, z)))
    }

    /// Puts another shape into this one.
    pub fn add(&mut self, other: &Self) {
        let base = self.corners() as u32;
        if !other.index.is_empty() && self.index.is_empty() {
            self.index = (0..base).collect();
        }
        self.position.extend(&other.position);
        self.normal.extend(&other.normal);
        self.uv.extend(&other.uv);
        self.color.extend(&other.color);
        if other.index.is_empty() {
            if !self.index.is_empty() {
                self.index.extend(base..base + other.corners() as u32);
            }
        } else {
            self.index.extend(other.index.iter().map(|i| i + base));
        }
    }

    /// Each face by itself, lit flat.
    pub fn flat(&self) -> Self {
        let all: Vec<u32> =
            if self.index.is_empty() { (0..self.corners() as u32).collect() } else { self.index.clone() };
        let mut out = Self::default();
        for face in all.as_chunks::<3>().0 {
            let [a, b, c] = [face[0] as usize, face[1] as usize, face[2] as usize];
            let n = (self.at(b) - self.at(a)).cross(self.at(c) - self.at(a)).unit();
            for i in [a, b, c] {
                let (u, v) = if self.uv.is_empty() { (0.0, 0.0) } else { (self.uv[i * 2], self.uv[i * 2 + 1]) };
                out.push(self.at(i), n, u, v);
                if !self.color.is_empty() {
                    out.color.extend(&self.color[i * 3..i * 3 + 3]);
                }
            }
        }
        out
    }
}

/// Pairs of points, for lines.
pub fn lines(points: &[[f32; 3]]) -> Geometry {
    Geometry { position: points.iter().flatten().copied().collect(), ..Geometry::default() }
}

/// A grid of `across` by `down` cells over what `at(u, v)` says, `u` and `v` from 0 to 1.
fn sheet(out: &mut Geometry, across: u32, down: u32, at: impl Fn(f32, f32) -> (Vec3, Vec3, f32, f32)) {
    let base = out.corners() as u32;
    for y in 0..=down {
        for x in 0..=across {
            let (p, n, u, v) = at(x as f32 / across as f32, y as f32 / down as f32);
            out.push(p, n, u, v);
        }
    }
    for y in 0..down {
        for x in 0..across {
            let a = base + y * (across + 1) + x;
            let b = a + across + 1;
            out.face(a, b, a + 1);
            out.face(b, b + 1, a + 1);
        }
    }
}

/// `BoxGeometry`.
pub fn cuboid(w: f32, h: f32, d: f32) -> Geometry {
    let half = vec3(w / 2.0, h / 2.0, d / 2.0);
    let mut out = Geometry::default();
    let sides = [
        (vec3(1.0, 0.0, 0.0), vec3(0.0, 0.0, -1.0), vec3(0.0, -1.0, 0.0)),
        (vec3(-1.0, 0.0, 0.0), vec3(0.0, 0.0, 1.0), vec3(0.0, -1.0, 0.0)),
        (vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0), vec3(0.0, 0.0, 1.0)),
        (vec3(0.0, -1.0, 0.0), vec3(1.0, 0.0, 0.0), vec3(0.0, 0.0, -1.0)),
        (vec3(0.0, 0.0, 1.0), vec3(1.0, 0.0, 0.0), vec3(0.0, -1.0, 0.0)),
        (vec3(0.0, 0.0, -1.0), vec3(-1.0, 0.0, 0.0), vec3(0.0, -1.0, 0.0)),
    ];
    let size = |v: Vec3| vec3(v.x * half.x, v.y * half.y, v.z * half.z);
    for (n, right, down) in sides {
        sheet(&mut out, 1, 1, |u, v| (size(n + right * (u * 2.0 - 1.0) + down * (v * 2.0 - 1.0)), n, u, 1.0 - v));
    }
    out
}

/// `PlaneGeometry`: in X and Y, facing +Z.
pub fn plane(w: f32, h: f32) -> Geometry {
    let mut out = Geometry::default();
    sheet(&mut out, 1, 1, |u, v| (vec3((u - 0.5) * w, (0.5 - v) * h, 0.0), vec3(0.0, 0.0, 1.0), u, 1.0 - v));
    out
}

/// `RingGeometry`: flat, facing +Z. A circle is a ring with nothing left out.
pub fn ring(inner: f32, outer: f32, around: u32) -> Geometry {
    let mut out = Geometry::default();
    sheet(&mut out, around, 1, |u, v| {
        let (s, c) = (u * TAU).sin_cos();
        let r = inner + (outer - inner) * v;
        let (x, y) = (c * r, s * r);
        (vec3(x, y, 0.0), vec3(0.0, 0.0, 1.0), x / outer / 2.0 + 0.5, y / outer / 2.0 + 0.5)
    });
    out
}

/// `CircleGeometry`.
pub fn circle(r: f32, around: u32) -> Geometry {
    ring(0.0, r, around)
}

/// `SphereGeometry`.
pub fn sphere(r: f32, around: u32, down: u32) -> Geometry {
    let mut out = Geometry::default();
    sheet(&mut out, around, down, |u, v| {
        let (s, c) = (u * TAU).sin_cos();
        let (sv, cv) = (v * PI).sin_cos();
        let n = vec3(-c * sv, cv, s * sv);
        (n * r, n, u, 1.0 - v)
    });
    out
}

/// `CylinderGeometry`, closed at both ends.
pub fn cylinder(top: f32, bottom: f32, height: f32, around: u32) -> Geometry {
    let mut out = Geometry::default();
    let slope = (bottom - top) / height;
    sheet(&mut out, around, 1, |u, v| {
        let (s, c) = (u * TAU).sin_cos();
        let r = top + (bottom - top) * v;
        (vec3(r * s, height * (0.5 - v), r * c), vec3(s, slope, c).unit(), u, 1.0 - v)
    });
    for (r, y) in [(top, height / 2.0), (bottom, -height / 2.0)] {
        if r <= 0.0 {
            continue;
        }
        let n = vec3(0.0, y.signum(), 0.0);
        let middle = out.corners() as u32;
        out.push(vec3(0.0, y, 0.0), n, 0.5, 0.5);
        for i in 0..=around {
            let (s, c) = (i as f32 / around as f32 * TAU).sin_cos();
            out.push(vec3(r * s, y, r * c), n, c * 0.5 + 0.5, s * 0.5 * y.signum() + 0.5);
        }
        for i in 0..around {
            let a = middle + 1 + i;
            if y > 0.0 { out.face(a, a + 1, middle) } else { out.face(a + 1, a, middle) }
        }
    }
    out
}

/// `ConeGeometry`: the point is up.
pub fn cone(r: f32, height: f32, around: u32) -> Geometry {
    cylinder(0.0, r, height, around)
}

/// `TorusGeometry`: round the Z axis.
pub fn torus(r: f32, tube: f32, across: u32, around: u32) -> Geometry {
    let mut out = Geometry::default();
    sheet(&mut out, around, across, |u, v| {
        let (su, cu) = (u * TAU).sin_cos();
        let (sv, cv) = (v * TAU).sin_cos();
        let p = vec3((r + tube * cv) * cu, (r + tube * cv) * su, tube * sv);
        (p, (p - vec3(r * cu, r * su, 0.0)).unit(), u, v)
    });
    // The sheet runs the other way round the tube than the faces should.
    for face in out.index.as_chunks_mut::<3>().0 {
        face.swap(1, 2);
    }
    out
}

fn solid(points: &[[f32; 3]], faces: &[[u8; 3]], r: f32) -> Geometry {
    let mut out = Geometry::default();
    for face in faces {
        let [a, b, c] = face.map(|i| {
            let p = points[i as usize];
            vec3(p[0], p[1], p[2]).unit() * r
        });
        let n = (b - a).cross(c - a).unit();
        for (i, p) in [a, b, c].into_iter().enumerate() {
            out.push(p, n, if i == 1 { 1.0 } else { 0.0 }, if i == 2 { 1.0 } else { 0.0 });
        }
    }
    out
}

/// `OctahedronGeometry(r, 0)`.
pub fn octahedron(r: f32) -> Geometry {
    let p = [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];
    let f = [[0, 2, 4], [0, 4, 3], [0, 3, 5], [0, 5, 2], [1, 2, 5], [1, 5, 3], [1, 3, 4], [1, 4, 2]];
    solid(&p, &f, r)
}

const ICOSA_FACES: [[u8; 3]; 20] = [
    [0, 11, 5],
    [0, 5, 1],
    [0, 1, 7],
    [0, 7, 10],
    [0, 10, 11],
    [1, 5, 9],
    [5, 11, 4],
    [11, 10, 2],
    [10, 7, 6],
    [7, 1, 8],
    [3, 9, 4],
    [3, 4, 2],
    [3, 2, 6],
    [3, 6, 8],
    [3, 8, 9],
    [4, 9, 5],
    [2, 4, 11],
    [6, 2, 10],
    [8, 6, 7],
    [9, 8, 1],
];

fn icosa_points() -> [[f32; 3]; 12] {
    let t = (1.0 + 5.0_f32.sqrt()) / 2.0;
    [
        [-1.0, t, 0.0],
        [1.0, t, 0.0],
        [-1.0, -t, 0.0],
        [1.0, -t, 0.0],
        [0.0, -1.0, t],
        [0.0, 1.0, t],
        [0.0, -1.0, -t],
        [0.0, 1.0, -t],
        [t, 0.0, -1.0],
        [t, 0.0, 1.0],
        [-t, 0.0, -1.0],
        [-t, 0.0, 1.0],
    ]
}

/// `IcosahedronGeometry(r, 0)`.
pub fn icosahedron(r: f32) -> Geometry {
    solid(&icosa_points(), &ICOSA_FACES, r)
}

/// `DodecahedronGeometry(r, 0)`: a corner over each face of an icosahedron, a pentagon around each of its corners.
pub fn dodecahedron(r: f32) -> Geometry {
    let points = icosa_points().map(|p| vec3(p[0], p[1], p[2]));
    let middles: Vec<Vec3> = ICOSA_FACES
        .iter()
        .map(|f| (points[f[0] as usize] + points[f[1] as usize] + points[f[2] as usize]).unit() * r)
        .collect();
    let mut out = Geometry::default();
    for (corner, axis) in points.iter().enumerate() {
        let axis = axis.unit();
        let mut round: Vec<Vec3> =
            (0..20).filter(|&f| ICOSA_FACES[f].contains(&(corner as u8))).map(|f| middles[f]).collect();
        let middle = round.iter().fold(Vec3::ZERO, |a, &b| a + b) * 0.2;
        let x = (round[0] - middle).unit();
        let y = axis.cross(x);
        let angle = |p: &Vec3| (*p - middle).dot(y).atan2((*p - middle).dot(x));
        // Five: put in order by hand, so the standard sort is not in every game's download.
        for i in 1..round.len() {
            let mut j = i;
            while j > 0 && angle(&round[j - 1]) > angle(&round[j]) {
                round.swap(j - 1, j);
                j -= 1;
            }
        }
        for i in 1..round.len() - 1 {
            for p in [round[0], round[i], round[i + 1]] {
                out.push(p, axis, 0.0, 0.0);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every face turns its front the way its corners' normals point.
    fn outward(name: &str, g: &Geometry) {
        let all: Vec<u32> = if g.index.is_empty() { (0..g.corners() as u32).collect() } else { g.index.clone() };
        for f in all.chunks_exact(3) {
            let [a, b, c] = [f[0] as usize, f[1] as usize, f[2] as usize];
            let n = (g.at(b) - g.at(a)).cross(g.at(c) - g.at(a));
            if n.length() < 1e-5 {
                continue;
            }
            for i in [a, b, c] {
                let said = vec3(g.normal[i * 3], g.normal[i * 3 + 1], g.normal[i * 3 + 2]);
                assert!(n.dot(said) > 0.0, "{name}");
            }
        }
    }

    #[test]
    fn faces_point_outwards() {
        outward("cuboid", &cuboid(1.0, 2.0, 3.0));
        outward("plane", &plane(1.0, 2.0));
        outward("ring", &ring(0.5, 1.0, 12));
        outward("circle", &circle(1.0, 12));
        outward("sphere", &sphere(2.0, 12, 8));
        outward("cylinder", &cylinder(0.5, 1.0, 2.0, 9));
        outward("cone", &cone(1.0, 2.0, 6));
        outward("torus", &torus(3.0, 0.5, 6, 16));
        outward("octahedron", &octahedron(1.0));
        outward("icosahedron", &icosahedron(1.0));
        outward("dodecahedron", &dodecahedron(1.0));
        outward("turned", &cone(1.0, 2.0, 6).rotate_z(-1.0).scaled(1.0, 0.5, 2.0));
        assert_eq!(dodecahedron(1.0).corners(), 12 * 9);
    }
}
