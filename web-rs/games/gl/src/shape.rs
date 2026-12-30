//! The usual shapes, corner for corner as three.js makes them (its `geometries/`, MIT licence, © three.js authors), so
//! that a scene built from them looks the same and a texture lies the same.

use std::f32::consts::{PI, TAU};

use glam::{Mat4, Quat, Vec2, Vec3, vec2, vec3};

use crate::geometry::Geometry;

/// Two triangles for each square of a grid whose rows have `across + 1` corners; `skip` leaves out one of the two.
fn grid(index: &mut Vec<u32>, from: u32, across: u32, down: u32, skip: impl Fn(u32) -> (bool, bool)) {
    for y in 0..down {
        for x in 0..across {
            let (a, b) = (from + y * (across + 1) + x, from + (y + 1) * (across + 1) + x);
            let (no_first, no_second) = skip(y);
            if !no_first {
                index.extend([a, b, a + 1]);
            }
            if !no_second {
                index.extend([b, b + 1, a + 1]);
            }
        }
    }
}

/// `BoxGeometry(w, h, d)`.
pub fn cuboid(w: f32, h: f32, d: f32) -> Geometry {
    cuboid_in(w, h, d, [1, 1, 1])
}

/// The same with each side in so many parts, along x, y and z.
pub fn cuboid_in(w: f32, h: f32, d: f32, [nx, ny, nz]: [u32; 3]) -> Geometry {
    let mut g = Geometry::default();
    let sides: [(Vec3, Vec3, Vec3, u32, u32); 6] = [
        (vec3(0.0, 0.0, -d), vec3(0.0, -h, 0.0), vec3(w, 0.0, 0.0), nz, ny),
        (vec3(0.0, 0.0, d), vec3(0.0, -h, 0.0), vec3(-w, 0.0, 0.0), nz, ny),
        (vec3(w, 0.0, 0.0), vec3(0.0, 0.0, d), vec3(0.0, h, 0.0), nx, nz),
        (vec3(w, 0.0, 0.0), vec3(0.0, 0.0, -d), vec3(0.0, -h, 0.0), nx, nz),
        (vec3(w, 0.0, 0.0), vec3(0.0, -h, 0.0), vec3(0.0, 0.0, d), nx, ny),
        (vec3(-w, 0.0, 0.0), vec3(0.0, -h, 0.0), vec3(0.0, 0.0, -d), nx, ny),
    ];
    for (right, down, out, across, rows) in sides {
        let from = g.positions.len() as u32;
        for y in 0..=rows {
            for x in 0..=across {
                let (u, v) = (x as f32 / across as f32, y as f32 / rows as f32);
                g.positions.push(right * (u - 0.5) + down * (v - 0.5) + out * 0.5);
                g.normals.push(out.normalize_or_zero());
                g.uvs.push(vec2(u, 1.0 - v));
            }
        }
        grid(&mut g.index, from, across, rows, |_| (false, false));
    }
    g
}

/// `CylinderGeometry(top, bottom, height, sides)`.
pub fn cylinder(top: f32, bottom: f32, height: f32, sides: u32) -> Geometry {
    cylinder_part(top, bottom, height, sides, 1, false, 0.0, TAU)
}

/// All of its arguments: `rows` up its side, `open` without lids, from an angle over so much of a turn.
pub fn cylinder_part(
    top: f32,
    bottom: f32,
    height: f32,
    sides: u32,
    rows: u32,
    open: bool,
    start: f32,
    length: f32,
) -> Geometry {
    let mut g = Geometry::default();
    let slope = (bottom - top) / height;
    let round = |x: u32| (start + x as f32 / sides as f32 * length).sin_cos();
    for y in 0..=rows {
        let v = y as f32 / rows as f32;
        let r = v * (bottom - top) + top;
        for x in 0..=sides {
            let (sin, cos) = round(x);
            g.positions.push(vec3(r * sin, height * (0.5 - v), r * cos));
            g.normals.push(vec3(sin, slope, cos).normalize());
            g.uvs.push(vec2(x as f32 / sides as f32, 1.0 - v));
        }
    }
    // Side by side and then down, as three.js has them.
    for x in 0..sides {
        for y in 0..rows {
            let (a, b) = (y * (sides + 1) + x, (y + 1) * (sides + 1) + x);
            if top > 0.0 || y != 0 {
                g.index.extend([a, b, a + 1]);
            }
            if bottom > 0.0 || y != rows - 1 {
                g.index.extend([b, b + 1, a + 1]);
            }
        }
    }
    for (r, sign) in [(top, 1.0), (bottom, -1.0)] {
        if open || r <= 0.0 {
            continue;
        }
        let middle = g.positions.len() as u32;
        for _ in 0..sides {
            g.positions.push(vec3(0.0, height * 0.5 * sign, 0.0));
            g.uvs.push(vec2(0.5, 0.5));
        }
        let edge = middle + sides;
        for x in 0..=sides {
            let (sin, cos) = round(x);
            g.positions.push(vec3(r * sin, height * 0.5 * sign, r * cos));
            g.uvs.push(vec2(cos * 0.5 + 0.5, sin * 0.5 * sign + 0.5));
        }
        g.normals.resize(g.positions.len(), vec3(0.0, sign, 0.0));
        for x in 0..sides {
            let (c, i) = (middle + x, edge + x);
            g.index.extend(if sign > 0.0 { [i, i + 1, c] } else { [i + 1, i, c] });
        }
    }
    g
}

/// `ConeGeometry(r, height, sides)`.
pub fn cone(r: f32, height: f32, sides: u32) -> Geometry {
    cylinder(0.0, r, height, sides)
}

/// `SphereGeometry(r, across, down)`.
pub fn sphere(r: f32, across: u32, down: u32) -> Geometry {
    sphere_part(r, across, down, (0.0, TAU), (0.0, PI))
}

/// From an angle over so much: around, and from the top down.
pub fn sphere_part(r: f32, across: u32, down: u32, around: (f32, f32), fall: (f32, f32)) -> Geometry {
    let (across, down) = (across.max(3), down.max(2));
    let end = (fall.0 + fall.1).min(PI);
    let mut g = Geometry::default();
    for y in 0..=down {
        let v = y as f32 / down as f32;
        let (sin, cos) = (fall.0 + v * fall.1).sin_cos();
        let shift = match y {
            0 if fall.0 == 0.0 => 0.5 / across as f32,
            _ if y == down && end == PI => -0.5 / across as f32,
            _ => 0.0,
        };
        for x in 0..=across {
            let u = x as f32 / across as f32;
            let phi = around.0 + u * around.1;
            let n = vec3(-sin.abs() * phi.cos(), cos, sin.abs() * phi.sin());
            g.positions.push(n * r);
            g.normals.push(n);
            g.uvs.push(vec2(u + shift, 1.0 - v));
        }
    }
    for y in 0..down {
        for x in 0..across {
            let (b, c) = (y * (across + 1) + x, (y + 1) * (across + 1) + x);
            if y != 0 || fall.0 > 0.0 {
                g.index.extend([b + 1, b, c + 1]);
            }
            if y != down - 1 || end < PI {
                g.index.extend([b, c, c + 1]);
            }
        }
    }
    g
}

/// `CapsuleGeometry(r, length, caps, sides)`: a cylinder with round ends.
pub fn capsule(r: f32, length: f32, caps: u32, sides: u32) -> Geometry {
    let arc = |from: f32, y: f32| {
        (0..=caps).map(move |i| {
            let a = from + i as f32 / caps as f32 * PI * 0.5;
            vec2(r * a.cos(), r * a.sin() + y)
        })
    };
    lathe(&arc(-PI * 0.5, -length * 0.5).chain(arc(0.0, length * 0.5)).collect::<Vec<_>>(), sides)
}

/// `LatheGeometry(points, sides)`: a line from the bottom up, turned round the y axis.
pub fn lathe(line: &[Vec2], sides: u32) -> Geometry {
    let mut g = Geometry::default();
    let rows = line.len() as u32 - 1;
    for x in 0..=sides {
        let (sin, cos) = (x as f32 / sides as f32 * TAU).sin_cos();
        for (y, p) in line.iter().enumerate() {
            g.positions.push(vec3(p.x * sin, p.y, p.x * cos));
            g.uvs.push(vec2(x as f32 / sides as f32, y as f32 / rows as f32));
            let along = line[(y + 1).min(rows as usize)] - line[y.saturating_sub(1)];
            g.normals.push(vec3(along.y * sin, -along.x, along.y * cos).normalize_or_zero());
        }
    }
    for x in 0..sides {
        for y in 0..rows {
            let (a, b) = (x * (rows + 1) + y, (x + 1) * (rows + 1) + y);
            g.index.extend([a, b, a + 1, b + 1, a + 1, b]);
        }
    }
    g
}

/// `PlaneGeometry(w, h, across, down)`: upright, facing +z.
pub fn plane(w: f32, h: f32, across: u32, down: u32) -> Geometry {
    let mut g = Geometry::default();
    for y in 0..=down {
        for x in 0..=across {
            let (u, v) = (x as f32 / across as f32, y as f32 / down as f32);
            g.positions.push(vec3((u - 0.5) * w, (0.5 - v) * h, 0.0));
            g.uvs.push(vec2(u, 1.0 - v));
        }
    }
    g.normals = vec![Vec3::Z; g.positions.len()];
    grid(&mut g.index, 0, across, down, |_| (false, false));
    g
}

/// `CircleGeometry(r, sides)`, facing +z.
pub fn circle(r: f32, sides: u32) -> Geometry {
    let sides = sides.max(3);
    let mut g = Geometry { positions: vec![Vec3::ZERO], uvs: vec![vec2(0.5, 0.5)], ..Geometry::default() };
    for s in 0..=sides {
        let (sin, cos) = (s as f32 / sides as f32 * TAU).sin_cos();
        g.positions.push(vec3(r * cos, r * sin, 0.0));
        g.uvs.push(vec2(cos + 1.0, sin + 1.0) * 0.5);
    }
    g.normals = vec![Vec3::Z; g.positions.len()];
    g.index = (1..=sides).flat_map(|i| [i, i + 1, 0]).collect();
    g
}

/// `RingGeometry(inner, outer, sides)`, facing +z.
pub fn ring(inner: f32, outer: f32, sides: u32) -> Geometry {
    ring_part(inner, outer, sides, 1, 0.0, TAU)
}

pub fn ring_part(inner: f32, outer: f32, sides: u32, rows: u32, start: f32, length: f32) -> Geometry {
    let mut g = Geometry::default();
    for y in 0..=rows {
        let r = inner + (outer - inner) * y as f32 / rows as f32;
        for x in 0..=sides {
            let (sin, cos) = (start + x as f32 / sides as f32 * length).sin_cos();
            g.positions.push(vec3(r * cos, r * sin, 0.0));
            g.uvs.push((vec2(r * cos, r * sin) / outer + 1.0) * 0.5);
        }
    }
    g.normals = vec![Vec3::Z; g.positions.len()];
    grid(&mut g.index, 0, sides, rows, |_| (false, false));
    g
}

/// `TorusGeometry(r, tube, sides, rings)`: lies in the xy plane.
pub fn torus(r: f32, tube: f32, sides: u32, rings: u32) -> Geometry {
    torus_part(r, tube, sides, rings, TAU)
}

pub fn torus_part(r: f32, tube: f32, sides: u32, rings: u32, arc: f32) -> Geometry {
    let mut g = Geometry::default();
    for j in 0..=sides {
        let (vs, vc) = (j as f32 / sides as f32 * TAU).sin_cos();
        for i in 0..=rings {
            let (us, uc) = (i as f32 / rings as f32 * arc).sin_cos();
            let out = r + tube * vc;
            g.positions.push(vec3(out * uc, out * us, tube * vs));
            g.normals.push(vec3(vc * uc, vc * us, vs));
            g.uvs.push(vec2(i as f32 / rings as f32, j as f32 / sides as f32));
        }
    }
    for j in 1..=sides {
        for i in 1..=rings {
            let (a, b) = ((rings + 1) * j + i - 1, (rings + 1) * (j - 1) + i - 1);
            g.index.extend([a, b, a + 1, b, b + 1, a + 1]);
        }
    }
    g
}

/// `IcosahedronGeometry(r, detail)`: a ball of nearly equal triangles, none of which share a corner.
pub fn ball(r: f32, detail: u32) -> Geometry {
    let t = f32::midpoint(1.0, 5f32.sqrt());
    let corners = [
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
    ];
    const SIDES: [u8; 60] = [
        0, 11, 5, 0, 5, 1, 0, 1, 7, 0, 7, 10, 0, 10, 11, 1, 5, 9, 5, 11, 4, 11, 10, 2, 10, 7, 6, 7, 1, 8, 3, 9, 4, 3,
        4, 2, 3, 2, 6, 3, 6, 8, 3, 8, 9, 4, 9, 5, 2, 4, 11, 6, 2, 10, 8, 6, 7, 9, 8, 1,
    ];
    many_sided(&corners, &SIDES, r, detail)
}

/// `OctahedronGeometry(r, detail)`.
pub fn octahedron(r: f32, detail: u32) -> Geometry {
    let corners =
        [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];
    const SIDES: [u8; 24] = [0, 2, 4, 0, 4, 3, 0, 3, 5, 0, 5, 2, 1, 2, 5, 1, 5, 3, 1, 3, 4, 1, 4, 2];
    many_sided(&corners, &SIDES, r, detail)
}

/// `TetrahedronGeometry(r, detail)`.
pub fn tetrahedron(r: f32, detail: u32) -> Geometry {
    let corners = [[1.0, 1.0, 1.0], [-1.0, -1.0, 1.0], [-1.0, 1.0, -1.0], [1.0, -1.0, -1.0]];
    many_sided(&corners, &[2, 1, 0, 0, 3, 2, 1, 3, 0, 2, 3, 1], r, detail)
}

/// `DodecahedronGeometry(r, detail)`.
pub fn dodecahedron(r: f32, detail: u32) -> Geometry {
    let t = f32::midpoint(1.0, 5f32.sqrt());
    let s = 1.0 / t;
    let corners = [
        [-1.0, -1.0, -1.0],
        [-1.0, -1.0, 1.0],
        [-1.0, 1.0, -1.0],
        [-1.0, 1.0, 1.0],
        [1.0, -1.0, -1.0],
        [1.0, -1.0, 1.0],
        [1.0, 1.0, -1.0],
        [1.0, 1.0, 1.0],
        [0.0, -s, -t],
        [0.0, -s, t],
        [0.0, s, -t],
        [0.0, s, t],
        [-s, -t, 0.0],
        [-s, t, 0.0],
        [s, -t, 0.0],
        [s, t, 0.0],
        [-t, 0.0, -s],
        [t, 0.0, -s],
        [-t, 0.0, s],
        [t, 0.0, s],
    ];
    const SIDES: [u8; 108] = [
        3, 11, 7, 3, 7, 15, 3, 15, 13, 7, 19, 17, 7, 17, 6, 7, 6, 15, 17, 4, 8, 17, 8, 10, 17, 10, 6, 8, 0, 16, 8, 16,
        2, 8, 2, 10, 0, 12, 1, 0, 1, 18, 0, 18, 16, 6, 10, 2, 6, 2, 13, 6, 13, 15, 2, 16, 18, 2, 18, 3, 2, 3, 13, 18,
        1, 9, 18, 9, 11, 18, 11, 3, 4, 14, 12, 4, 12, 0, 4, 0, 8, 11, 9, 5, 11, 5, 19, 11, 19, 7, 19, 5, 14, 19, 14, 4,
        19, 4, 17, 1, 12, 14, 1, 14, 5, 1, 5, 9,
    ];
    many_sided(&corners, &SIDES, r, detail)
}

fn many_sided(corners: &[[f32; 3]], sides: &[u8], r: f32, detail: u32) -> Geometry {
    let mut g = Geometry::default();
    let cols = detail + 1;
    for abc in sides.as_chunks::<3>().0 {
        let [a, b, c] = [abc[0], abc[1], abc[2]].map(|i| Vec3::from(corners[usize::from(i)]));
        let at = |i: u32, j: u32| {
            let k = i as f32 / cols as f32;
            let (aj, bj, rows) = (a.lerp(c, k), b.lerp(c, k), cols - i);
            if rows == 0 { aj } else { aj.lerp(bj, j as f32 / rows as f32) }
        };
        for i in 0..cols {
            for j in 0..2 * (cols - i) - 1 {
                let k = j / 2;
                let three = if j % 2 == 0 {
                    [at(i, k + 1), at(i + 1, k), at(i, k)]
                } else {
                    [at(i, k + 1), at(i + 1, k + 1), at(i + 1, k)]
                };
                g.positions.extend(three.map(|p| p.normalize() * r));
            }
        }
    }
    let around = |p: Vec3| p.z.atan2(-p.x);
    for three in g.positions.as_chunks::<3>().0 {
        let middle = around((three[0] + three[1] + three[2]) / 3.0);
        let mut uv = [Vec2::ZERO; 3];
        for (uv, p) in uv.iter_mut().zip(three) {
            let up = (-p.y).atan2(p.x.hypot(p.z)) / PI + 0.5;
            let mut u = around(*p) / TAU + 0.5;
            if p.x == 0.0 && p.z == 0.0 {
                u = middle / TAU + 0.5;
            } else if middle < 0.0 && u == 1.0 {
                u = 0.0;
            }
            *uv = vec2(u, 1.0 - up);
        }
        let (low, high) = uv.iter().fold((9.0f32, -9.0f32), |(l, h), uv| (l.min(uv.x), h.max(uv.x)));
        if high > 0.9 && low < 0.1 {
            for uv in &mut uv {
                uv.x += f32::from(u8::from(uv.x < 0.2));
            }
        }
        g.uvs.extend(uv);
    }
    if detail == 0 {
        g.compute_normals();
    } else {
        g.normals = g.positions.iter().map(|p| p.normalize()).collect();
    }
    g
}

/// A line drawn by hand, for [`flat`] and [`extrude`] (`Shape`).
#[derive(Clone, Debug, Default)]
pub struct Outline(pub Vec<Vec2>);

impl Outline {
    pub fn from(x: f32, y: f32) -> Self {
        Self(vec![vec2(x, y)])
    }
    pub fn line(mut self, x: f32, y: f32) -> Self {
        self.0.push(vec2(x, y));
        self
    }
    /// `quadraticCurveTo`, in 12 parts.
    pub fn curve(mut self, cx: f32, cy: f32, x: f32, y: f32) -> Self {
        let (a, b, c) = (self.0.last().copied().unwrap_or_default(), vec2(cx, cy), vec2(x, y));
        self.0.extend((1..=12).map(|i| {
            let k = i as f32 / 12.0;
            a.lerp(b, k).lerp(b.lerp(c, k), k)
        }));
        self
    }
    /// `bezierCurveTo`, in 12 parts.
    pub fn bezier(mut self, c1: Vec2, c2: Vec2, to: Vec2) -> Self {
        let a = self.0.last().copied().unwrap_or_default();
        self.0.extend((1..=12).map(|i| {
            let (k, l) = (i as f32 / 12.0, 1.0 - i as f32 / 12.0);
            a * l * l * l + c1 * 3.0 * l * l * k + c2 * 3.0 * l * k * k + to * k * k * k
        }));
        self
    }
    /// `absarc`, in 24 parts.
    pub fn arc(mut self, x: f32, y: f32, r: f32, from: f32, to: f32) -> Self {
        self.0.extend((0..=24).map(|i| vec2(x, y) + Vec2::from_angle(from + (to - from) * i as f32 / 24.0) * r));
        self
    }

    /// Its corners against the clock, none twice, and the triangles that fill it.
    fn filled(&self) -> (Vec<Vec2>, Vec<u32>) {
        let mut points = self.0.clone();
        points.dedup_by(|a, b| a.distance_squared(*b) < 1e-12);
        if points.len() > 1 && points[0].distance_squared(points[points.len() - 1]) < 1e-12 {
            points.pop();
        }
        let area: f32 = (0..points.len()).map(|i| points[i].perp_dot(points[(i + 1) % points.len()])).sum();
        if area < 0.0 {
            points.reverse();
        }
        // Ears are cut off one by one. Our outlines have some dozens of corners.
        let (mut left, mut index): (Vec<u32>, Vec<u32>) = ((0..points.len() as u32).collect(), Vec::new());
        while left.len() > 2 {
            let n = left.len();
            let ear = (0..n).find(|i| {
                let [a, b, c] = [left[(i + n - 1) % n], left[*i], left[(i + 1) % n]];
                let [pa, pb, pc] = [a, b, c].map(|i| points[i as usize]);
                (pb - pa).perp_dot(pc - pb) > 0.0
                    && !left.iter().any(|i| {
                        let p = points[*i as usize];
                        ![a, b, c].contains(i)
                            && (pb - pa).perp_dot(p - pa) >= 0.0
                            && (pc - pb).perp_dot(p - pb) >= 0.0
                            && (pa - pc).perp_dot(p - pc) >= 0.0
                    })
            });
            let i = ear.unwrap_or(0);
            if ear.is_some() {
                index.extend([left[(i + n - 1) % n], left[i], left[(i + 1) % n]]);
            }
            left.remove(i);
        }
        (points, index)
    }
}

/// `ShapeGeometry(outline)`, facing +z.
pub fn flat(outline: &Outline) -> Geometry {
    let (points, index) = outline.filled();
    let positions: Vec<Vec3> = points.iter().map(|p| p.extend(0.0)).collect();
    Geometry::new(positions, vec![Vec3::Z; points.len()], points, index)
}

/// `ExtrudeGeometry(outline, { depth, bevelEnabled: false })`: from z 0 to `depth`. No corner is shared.
pub fn extrude(outline: &Outline, depth: f32) -> Geometry {
    let (points, index) = outline.filled();
    let mut g = Geometry::default();
    let mut put = |p: Vec2, z: f32, uv: Vec2| {
        g.positions.push(p.extend(z));
        g.uvs.push(uv);
    };
    for abc in index.as_chunks::<3>().0 {
        for i in [abc[2], abc[1], abc[0]] {
            put(points[i as usize], 0.0, points[i as usize]);
        }
    }
    for i in &index {
        put(points[*i as usize], depth, points[*i as usize]);
    }
    for i in 0..points.len() {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        let along = |p: Vec2, z: f32| {
            if (a.y - b.y).abs() < (a.x - b.x).abs() { vec2(p.x, 1.0 - z) } else { vec2(p.y, 1.0 - z) }
        };
        for (p, z) in [(a, 0.0), (b, 0.0), (a, depth), (b, 0.0), (b, depth), (a, depth)] {
            put(p, z, along(p, z));
        }
    }
    g.compute_normals();
    g
}

/// `TubeGeometry` along a line of points, `sides` round.
pub fn along(line: &[Vec3], r: f32, sides: u32) -> Geometry {
    let mut g = Geometry::default();
    let last = line.len() - 1;
    let way = |i: usize| (line[(i + 1).min(last)] - line[i.saturating_sub(1)]).normalize_or(Vec3::Y);
    let mut side = way(0).any_orthonormal_vector();
    for (i, p) in line.iter().enumerate() {
        let to = way(i);
        side = (side - to * side.dot(to)).normalize_or(to.any_orthonormal_vector());
        let up = to.cross(side);
        for x in 0..=sides {
            let (sin, cos) = (x as f32 / sides as f32 * TAU).sin_cos();
            let n = side * cos + up * sin;
            g.positions.push(*p + n * r);
            g.normals.push(n);
            g.uvs.push(vec2(i as f32 / last as f32, x as f32 / sides as f32));
        }
    }
    for y in 0..last as u32 {
        for x in 0..sides {
            let (a, b) = (y * (sides + 1) + x, (y + 1) * (sides + 1) + x);
            g.index.extend([a, a + 1, b, b, a + 1, b + 1]);
        }
    }
    g
}

/// `EdgesGeometry(of, degrees)`: a line at each edge where two triangles meet at more than so many degrees.
pub fn edges(of: &Geometry, degrees: f32) -> Geometry {
    use std::collections::BTreeMap;
    let key = |p: Vec3| (p * 1e4).round().to_array().map(|v| v as i32);
    let (mut open, mut lines) = (BTreeMap::new(), Vec::new());
    let least = degrees.to_radians().cos();
    of.each_triangle(|_, abc| {
        let p = abc.map(|i| of.positions[i]);
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        if n == Vec3::ZERO {
            return;
        }
        for i in 0..3 {
            let (a, b) = (p[i], p[(i + 1) % 3]);
            match open.remove(&(key(b), key(a))) {
                Some((_, _, other)) if n.dot(other) > least => {}
                Some(_) => lines.extend([a, b]),
                None => {
                    open.insert((key(a), key(b)), (a, b, n));
                }
            }
        }
    });
    lines.extend(open.into_values().flat_map(|(a, b, _)| [a, b]));
    Geometry::lines(lines)
}

/// The turn and size that make `cylinder(r, r, 1.0, …)` reach from `a` to `b`.
pub fn bar(a: Vec3, b: Vec3) -> Mat4 {
    let way = b - a;
    let turned = Quat::from_rotation_arc(Vec3::Y, way.normalize_or(Vec3::Y));
    Mat4::from_scale_rotation_translation(vec3(1.0, way.length(), 1.0), turned, a.midpoint(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every edge of a closed shape is walked once each way, and its volume is above 0: nothing is inside out.
    fn closed(name: &str, g: &Geometry, volume: f32) {
        let mut edges = std::collections::BTreeMap::new();
        let key = |i: usize| (g.positions[i] * 1e3).round().to_array().map(|v| v as i32);
        let mut sum = 0.0;
        g.each_triangle(|_, t| {
            let [a, b, c] = t.map(|i| g.positions[i]);
            sum += a.dot(b.cross(c)) / 6.0;
            for i in 0..3 {
                let (a, b) = (key(t[i]), key(t[(i + 1) % 3]));
                if a != b {
                    *edges.entry((a, b)).or_insert(0) += 1;
                    *edges.entry((b, a)).or_insert(0) -= 1;
                }
            }
        });
        assert!(edges.values().all(|n| *n == 0), "{name} is open");
        assert!((sum / volume - 1.0).abs() < 0.12, "{name}: {sum} for {volume}");
        assert_eq!(g.normals.len(), g.positions.len(), "{name}");
        assert_eq!(g.uvs.len(), g.positions.len(), "{name}");
        g.each_triangle(|_, t| {
            let [a, b, c] = t.map(|i| g.positions[i]);
            let out = (b - a).cross(c - a);
            let mean: Vec3 = t.iter().map(|i| g.normals[*i]).sum();
            assert!(out.length() < 1e-6 || out.dot(mean) > 0.0, "{name}: a normal looks in");
        });
    }

    #[test]
    fn solid_shapes_are_closed_and_face_out() {
        closed("cuboid", &cuboid_in(1.0, 2.0, 3.0, [2, 3, 4]), 6.0);
        closed("cylinder", &cylinder(1.0, 1.0, 2.0, 48), TAU);
        closed("cone", &cone(1.0, 3.0, 48), PI);
        closed("sphere", &sphere(1.0, 32, 20), 4.19);
        closed("ball", &ball(1.0, 3), 4.19);
        closed("octahedron", &octahedron(1.0, 4), 4.19);
        closed("tetrahedron", &tetrahedron(1.0, 5), 4.0);
        closed("dodecahedron", &dodecahedron(1.0, 0), 2.785);
        closed("torus", &torus(2.0, 0.5, 24, 48), TAU * 2.0 * PI * 0.25);
        closed("capsule", &capsule(1.0, 2.0, 12, 32), TAU + 4.19);
        let bow = Outline::from(0.0, 0.0).line(2.0, 0.0).line(2.0, 2.0).line(1.0, 0.5).line(0.0, 2.0);
        closed("extrude", &extrude(&bow, 2.0), 5.0);
        let round = Outline(bow.0.iter().rev().copied().collect());
        closed("extrude the other way", &extrude(&round, 2.0), 5.0);
    }

    #[test]
    fn a_box_has_twelve_edges() {
        assert_eq!(edges(&cuboid(1.0, 1.0, 1.0), 1.0).positions.len(), 24);
    }
}
