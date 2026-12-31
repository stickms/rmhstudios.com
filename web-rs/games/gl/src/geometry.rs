//! What a mesh is made of. [`shape`](crate::shape) makes the usual ones.

use glam::{Mat3, Mat4, Vec2, Vec3, Vec4};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Topology {
    #[default]
    Triangles,
    /// Pairs of ends, one pixel wide.
    Lines,
    /// Squares that face the camera; the shader says `gl_PointSize`.
    Points,
}

/// Numbers of a game's own for each corner: `in vec2 aName;` in its [`Shader`](crate::Shader).
#[derive(Clone, Debug)]
pub struct Attribute {
    pub name: &'static str,
    /// Numbers for one corner, 1 to 4.
    pub size: u8,
    pub data: Vec<f32>,
}

/// Corners and what each has. A list is empty where there is none. Changing one through `scene[id]` sends it to the
/// graphics card again; one that changes every frame says `lively`.
#[derive(Clone, Debug, Default)]
pub struct Geometry {
    pub topology: Topology,
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub uvs: Vec<Vec2>,
    /// Linear colour and opacity; used by a material with `vertex_colors`.
    pub colors: Vec<Vec4>,
    /// Which bones move a corner, as numbers in its skin, and how much of each.
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<Vec4>,
    pub extra: Vec<Attribute>,
    /// Three corners to a triangle. Empty: the corners as they come.
    pub index: Vec<u32>,
    pub lively: bool,
    /// Draws only so many corners (or indices), from the first. None: all.
    pub count: Option<u32>,
}

impl Geometry {
    pub fn new(positions: Vec<Vec3>, normals: Vec<Vec3>, uvs: Vec<Vec2>, index: Vec<u32>) -> Self {
        Self { positions, normals, uvs, index, ..Self::default() }
    }

    pub fn lines(positions: Vec<Vec3>) -> Self {
        Self { topology: Topology::Lines, positions, ..Self::default() }
    }

    pub fn points(positions: Vec<Vec3>) -> Self {
        Self { topology: Topology::Points, positions, ..Self::default() }
    }

    pub fn lively(mut self) -> Self {
        self.lively = true;
        self
    }

    pub fn with(mut self, name: &'static str, size: u8, data: Vec<f32>) -> Self {
        self.extra.push(Attribute { name, size, data });
        self
    }

    /// `applyMatrix4`.
    pub fn transform(mut self, by: Mat4) -> Self {
        for p in &mut self.positions {
            *p = by.transform_point3(*p);
        }
        let turned = Mat3::from_mat4(by).inverse().transpose();
        for n in &mut self.normals {
            *n = (turned * *n).normalize_or_zero();
        }
        self
    }

    pub fn moved(self, x: f32, y: f32, z: f32) -> Self {
        self.transform(Mat4::from_translation(Vec3::new(x, y, z)))
    }
    pub fn scaled(self, x: f32, y: f32, z: f32) -> Self {
        self.transform(Mat4::from_scale(Vec3::new(x, y, z)))
    }
    pub fn turned(self, x: f32, y: f32, z: f32) -> Self {
        self.transform(Mat4::from_quat(crate::turn(x, y, z)))
    }

    /// All of one colour.
    pub fn painted(mut self, color: Vec3) -> Self {
        self.colors = vec![color.extend(1.0); self.positions.len()];
        self
    }

    /// `toNonIndexed`: a corner of its own for each corner of each triangle.
    pub fn unshared(self) -> Self {
        fn pick<T: Copy>(from: &[T], index: &[u32]) -> Vec<T> {
            if from.is_empty() { Vec::new() } else { index.iter().map(|i| from[*i as usize]).collect() }
        }
        if self.index.is_empty() {
            return self;
        }
        let i = &self.index;
        let extra = self.extra.iter().map(|a| {
            let size = usize::from(a.size);
            let data = i.iter().flat_map(|i| a.data[*i as usize * size..][..size].iter().copied()).collect();
            Attribute { data, ..*a }
        });
        Self {
            positions: pick(&self.positions, i),
            normals: pick(&self.normals, i),
            uvs: pick(&self.uvs, i),
            colors: pick(&self.colors, i),
            joints: pick(&self.joints, i),
            weights: pick(&self.weights, i),
            extra: extra.collect(),
            index: Vec::new(),
            ..self
        }
    }

    /// `computeVertexNormals`: shared corners are smooth, unshared ones flat.
    pub fn compute_normals(&mut self) {
        let mut sums = vec![Vec3::ZERO; self.positions.len()];
        self.each_triangle(|_, [a, b, c]| {
            let [pa, pb, pc] = [a, b, c].map(|i| self.positions[i]);
            let n = (pc - pb).cross(pa - pb);
            for i in [a, b, c] {
                sums[i] += n;
            }
        });
        self.normals = sums.into_iter().map(Vec3::normalize_or_zero).collect();
    }

    /// `mergeGeometries`: a list only some of them have is filled with zeros (colours with white).
    pub fn merge(parts: impl IntoIterator<Item = Self>) -> Self {
        let mut all = Self::default();
        for part in parts {
            let (from, count) = (all.positions.len(), part.positions.len());
            fn join<T: Clone>(all: &mut Vec<T>, more: Vec<T>, from: usize, count: usize, none: T) {
                if all.is_empty() && more.is_empty() {
                    return;
                }
                all.resize(from, none.clone());
                all.extend(more);
                all.resize(from + count, none);
            }
            let flat = |count: usize| 0..count as u32;
            if from > 0 && all.index.is_empty() != part.index.is_empty() && all.index.is_empty() {
                all.index = flat(from).collect();
            }
            if part.index.is_empty() && !all.index.is_empty() {
                all.index.extend(flat(count).map(|i| i + from as u32));
            } else {
                all.index.extend(part.index.iter().map(|i| i + from as u32));
            }
            all.topology = part.topology;
            join(&mut all.normals, part.normals, from, count, Vec3::ZERO);
            join(&mut all.uvs, part.uvs, from, count, Vec2::ZERO);
            join(&mut all.colors, part.colors, from, count, Vec4::ONE);
            join(&mut all.joints, part.joints, from, count, [0; 4]);
            join(&mut all.weights, part.weights, from, count, Vec4::ZERO);
            all.positions.extend(part.positions);
        }
        all
    }

    /// The least and greatest corner.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let none = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        self.positions.iter().fold(none, |(low, high), p| (low.min(*p), high.max(*p)))
    }

    /// A ball around it: its middle and its radius.
    pub fn sphere(&self) -> (Vec3, f32) {
        if self.positions.is_empty() {
            return (Vec3::ZERO, 0.0);
        }
        let (low, high) = self.bounds();
        let middle = (low + high) * 0.5;
        (middle, self.positions.iter().map(|p| p.distance_squared(middle)).fold(0.0, f32::max).sqrt())
    }

    pub(crate) fn each_triangle(&self, mut each: impl FnMut(usize, [usize; 3])) {
        if self.index.is_empty() {
            for t in 0..self.positions.len() / 3 {
                each(t, [t * 3, t * 3 + 1, t * 3 + 2]);
            }
        } else {
            for (t, abc) in self.index.as_chunks::<3>().0.iter().enumerate() {
                each(t, [abc[0] as usize, abc[1] as usize, abc[2] as usize]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape;

    #[test]
    fn merged_parts_keep_their_triangles() {
        let one = Geometry::new(vec![Vec3::ZERO, Vec3::X, Vec3::Y], vec![], vec![], vec![]);
        let two = shape::cuboid(1.0, 1.0, 1.0);
        for parts in [vec![one.clone(), two.clone(), one.clone()], vec![two, one.clone(), one]] {
            let all = Geometry::merge(parts);
            assert_eq!(all.index.len(), 3 + 36 + 3);
            assert_eq!((all.positions.len(), all.normals.len()), (30, 30));
            let mut most = 0;
            all.each_triangle(|_, t| most = most.max(t[0].max(t[1]).max(t[2])));
            assert_eq!(most, 29);
        }
    }

    #[test]
    fn a_ball_faces_out() {
        let mut ball = shape::ball(1.0, 1).unshared();
        ball.compute_normals();
        assert!(ball.positions.iter().zip(&ball.normals).all(|(p, n)| p.dot(*n) > 0.8));
    }
}
