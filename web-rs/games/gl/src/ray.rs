//! What a line through the scene meets.

use glam::{Mat4, Vec3};

use crate::geometry::{Geometry, Topology};
use crate::material::Side;
use crate::pool::Id;
use crate::scene::{Node, Scene, What};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub from: Vec3,
    /// Of length 1.
    pub way: Vec3,
}

impl Ray {
    pub fn at(&self, distance: f32) -> Vec3 {
        self.from + self.way * distance
    }

    /// Where it meets the plane through `point`, if ahead.
    pub fn plane(&self, point: Vec3, normal: Vec3) -> Option<f32> {
        let along = normal.dot(self.way);
        let t = (along.abs() > 1e-9).then(|| normal.dot(point - self.from) / along)?;
        (t >= 0.0).then_some(t)
    }

    pub fn sphere(&self, middle: Vec3, radius: f32) -> Option<f32> {
        let to = middle - self.from;
        let along = to.dot(self.way);
        let off = radius * radius - (to.length_squared() - along * along);
        let half = (off >= 0.0).then(|| off.sqrt())?;
        [along - half, along + half].into_iter().find(|t| *t >= 0.0)
    }

    pub fn cuboid(&self, low: Vec3, high: Vec3) -> Option<f32> {
        let one = Vec3::ONE / self.way;
        let (a, b) = ((low - self.from) * one, (high - self.from) * one);
        let (near, far) = (a.min(b).max_element(), a.max(b).min_element());
        (far >= near.max(0.0)).then_some(near.max(0.0))
    }

    /// Distance, and whether it is the front it meets.
    pub fn triangle(&self, a: Vec3, b: Vec3, c: Vec3) -> Option<(f32, bool)> {
        let (ab, ac) = (b - a, c - a);
        let p = self.way.cross(ac);
        let det = ab.dot(p);
        if det.abs() < 1e-12 {
            return None;
        }
        let s = self.from - a;
        let u = s.dot(p) / det;
        let q = s.cross(ab);
        let v = self.way.dot(q) / det;
        let t = ac.dot(q) / det;
        (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t >= 0.0).then_some((t, det > 0.0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub node: Id<Node>,
    /// Which instance, of a node that has them.
    pub instance: usize,
    pub distance: f32,
    pub point: Vec3,
    /// Of the triangle, in the world.
    pub normal: Vec3,
}

impl Scene {
    /// What a ray meets under `root`, nearest first: triangles of nodes that are seen, bones not reckoned with. Call
    /// `Scene::settle` first if nodes moved since the last picture.
    pub fn hits(&self, ray: &Ray, root: Id<Node>) -> Vec<Hit> {
        let mut found = Vec::new();
        self.walk(root, &mut |id, node| {
            let one = [crate::Instance::default()];
            let (geometry, material, all) = match node.what {
                What::Mesh(g, m) => (g, m, &one[..]),
                What::Many(g, m, i) => (g, m, self.many(i)),
                _ => return,
            };
            let Some(geometry) = self.get_geometry(geometry).filter(|g| g.topology == Topology::Triangles) else {
                return;
            };
            let side = self.get_material(material).map_or(Side::Front, |m| m.side);
            let ball = geometry.sphere();
            for (i, one) in all.iter().enumerate() {
                if let Some((distance, normal)) = nearest(ray, geometry, ball, side, node.world * one.at) {
                    found.push(Hit { node: id, instance: i, distance, point: ray.at(distance), normal });
                }
            }
        });
        found.sort_unstable_by(|a, b| a.distance.total_cmp(&b.distance));
        found
    }
}

fn nearest(ray: &Ray, of: &Geometry, ball: (Vec3, f32), side: Side, at: Mat4) -> Option<(f32, Vec3)> {
    let most = at.x_axis.truncate().length().max(at.y_axis.truncate().length()).max(at.z_axis.truncate().length());
    ray.sphere(at.transform_point3(ball.0), ball.1 * most)?;
    let mut best: Option<(f32, Vec3)> = None;
    of.each_triangle(|_, abc| {
        let [a, b, c] = abc.map(|i| at.transform_point3(of.positions[i]));
        let Some((t, front)) = ray.triangle(a, b, c) else { return };
        if !(side == Side::Both || front == (side == Side::Front)) || best.is_some_and(|(had, _)| had <= t) {
            return;
        }
        best = Some((t, (b - a).cross(c - a).normalize_or_zero()));
    });
    best
}
