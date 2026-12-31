//! The keelback: a plated burrower with a ship-prow skull and a ridge of keel fins down its spine. Under the sand only
//! the fins show. When it breaches, the whole body follows one arc out of the ground and back in.

use std::f32::consts::{FRAC_PI_2, PI};

use gl::{Geometry, Id, Instance, Instances, Mat3, Material, Node, Quat, Scene, Vec3, hex, place, shape, turn, vec3};
use shape::Outline;

use super::build::{Builder, Kit, at, glow};
use super::models::ground;
use super::palette::{BONE, GUT, HIDE, HIDE_TIP};
use crate::engine::world::{BREACH_SPAN, Keel, KeelIs};

const SEGMENTS: usize = 30;
const GAP: f32 = 3.1;
const PEAK: f32 = 36.0;
const SIDES: [f32; 2] = [-1.0, 1.0];

fn radius_at(i: usize) -> f32 {
    let k = i as f32 / (SEGMENTS - 1) as f32;
    4.3 * (0.78 + 0.32 * ((k * 2.6).min(1.0) * PI * 0.72).sin()) * (1.0 - 0.82 * k.powf(1.7))
}

/// Overlapping armour bell, flattened, with side ridges and a pale belly plate.
fn segment() -> Geometry {
    let lying = |z: f32| at(0.0, 0.0, z).turned(-FRAC_PI_2, 0.0, 0.0).sized(1.12, 0.86, 1.0);
    Builder::default()
        .add2(shape::cylinder(0.86, 1.07, 0.98, 12), HIDE, lying(0.0), 0x5c_52_69)
        .add(shape::cylinder(1.0, 1.13, 0.2, 12), HIDE_TIP, lying(-0.4))
        .cuboid(0.95, 0.2, 0.86, 0xcb_b7_ae, at(0.0, -0.86, 0.0))
        .each(SIDES, |b, s| {
            let (low, high) = (at(s * 1.2, 0.12, -0.28), at(s * 0.78, 0.66, -0.3));
            b.add2(shape::cone(0.2, 0.75, 5), HIDE_TIP, low.turned(-1.1, 0.0, s * -0.75), 0xe6_d8_cc).add2(
                shape::cone(0.13, 0.5, 5),
                HIDE_TIP,
                high.turned(-1.15, 0.0, s * -0.5),
                0xe6_d8_cc,
            )
        })
        .geometry()
}

fn fin() -> Geometry {
    let line = Outline::from(-0.55, 0.0).curve(-0.25, 0.75, -0.72, 1.25).curve(0.2, 1.0, 0.55, 0.0);
    let blade = shape::extrude(&line, 0.12).moved(0.0, 0.0, -0.06).turned(0.0, -FRAC_PI_2, 0.0);
    Builder::default().add2(blade, HIDE, at(0.0, 0.0, 0.0), BONE).geometry()
}

pub struct Keelback {
    pub root: Id<Node>,
    head: Id<Node>,
    plates: Id<Instances>,
    fins: Id<Instances>,
    gills: Id<Instances>,
    jaws: [Id<Node>; 2],
    /// Node, segment, side.
    flippers: Vec<(Id<Node>, usize, f32)>,
    trail: Vec<(f32, f32)>,
    spine: [Vec3; SEGMENTS + 1],
}

impl Keelback {
    pub fn new(scene: &mut Scene, kit: &Kit) -> Self {
        let root = scene.add(None, Node::group());
        let rest = || Instances(vec![Instance::default(); SEGMENTS]);
        let [plates, fins, gills] = [(); 3].map(|()| scene.instances(rest()));
        for (shape, many) in [(segment(), plates), (fin(), fins)] {
            let shape = scene.geometry(shape);
            scene.add(root, Node::many(shape, kit.hide, many).casting());
        }
        let slit = Builder::default().cuboid(0.05, 0.62, 0.16, 0xff_ff_ff, at(1.03, -0.14, 0.1)).cuboid(
            0.05,
            0.62,
            0.16,
            0xff_ff_ff,
            at(-1.03, -0.14, 0.1),
        );
        let (slit, light) = (scene.geometry(slit.geometry()), glow(scene, 0x54_e8_c4, 1.8));
        scene.add(root, Node::many(slit, light, gills));

        // Skull: a wedge like the bow of a ship, with a raised stem running into the first fin.
        let head = scene.add(root, Node::group());
        let wedge = shape::cylinder_part(0.0, 4.4, 11.0, 7, 3, false, 0.0, std::f32::consts::TAU);
        let stem = at(0.0, 2.35, 3.6).turned(FRAC_PI_2 - 0.05, 0.78, 0.0).sized(0.55, 1.0, 1.3);
        let skull = Builder::default()
            .add2(wedge, 0x5c_52_69, at(0.0, 1.0, 4.6).turned(FRAC_PI_2, 0.45, 0.0).sized(1.08, 1.0, 0.52), HIDE_TIP)
            .add2(shape::cone(1.0, 10.5, 4), HIDE_TIP, stem, BONE)
            .tube(4.35, 4.5, 2.2, 10, HIDE, at(0.0, 0.2, -1.4).turned(FRAC_PI_2, 0.0, 0.0).sized(1.08, 1.0, 0.86))
            .each(SIDES, |b, s| {
                b.each(0..3, |b, i| {
                    let i = i as f32;
                    let to = at(s * (3.9 - i * 0.6), 2.0 - i * 0.8, -1.8 - i * 0.2).turned(-1.25, 0.0, s * -0.6);
                    b.add2(shape::cone(0.55, 3.4 - i * 0.5, 5), HIDE_TIP, to, BONE)
                })
            })
            .mesh(scene, kit.hide);
        scene.add(head, skull);
        let eyes = Builder::default().each(SIDES, |b, s| {
            b.each(0..3, |b, i| {
                let i = i as f32;
                b.ball(0.34 - i * 0.07, 0xff_ff_ff, at(s * (3.05 - i * 0.62), 1.55 + i * 0.05, 3.2 + i * 1.5))
            })
        });
        let (eyes, light) = (scene.geometry(eyes.geometry()), glow(scene, 0xff_a6_3d, 4.0));
        scene.add(head, Node::mesh(eyes, light));
        // The gullet, and a lower jaw that splits left and right behind curtains of baleen.
        let throat = scene.material(Material::standard(hex(GUT)).glow(hex(0x8a_24_30) * 0.55).rough(0.4));
        let gullet = scene.geometry(shape::sphere(3.3, 12, 8));
        scene.add(head, Node::mesh(gullet, throat).at(0.0, -0.5, 0.8).scaled(1.0, 0.55, 1.1));
        let jaws = SIDES.map(|s| {
            let jaw = scene.add(head, Node::group().at(s * 2.3, -1.2, -0.6));
            let bone = at(s * -0.3, -0.55, 4.6).turned(FRAC_PI_2, 0.3, 0.0).sized(0.85, 1.0, 0.5);
            let mesh = Builder::default()
                .add2(shape::cone(2.1, 10.4, 5), HIDE, bone, HIDE_TIP)
                .each(0..11, |b, i| {
                    let i = i as f32;
                    let to = at(s * (-0.5 - i * 0.04), 0.75, 0.9 + i * 0.72).turned(0.12, 0.0, s * 0.12);
                    b.add(shape::cone(0.17, 2.1 - i * 0.12, 4), BONE, to)
                })
                .mesh(scene, kit.hide);
            scene.add(jaw, mesh);
            jaw
        });

        let paddle = Outline::from(0.0, -1.4).curve(5.0, -1.6, 8.6, -5.4).curve(8.0, 0.2, 0.0, 1.6);
        let mut flippers = Vec::new();
        for (segment, size) in [(3, 1.0), (9, 0.72), (15, 0.5)] {
            for side in SIDES {
                let blade = shape::extrude(&paddle, 0.5).moved(0.0, 0.0, -0.25).turned(FRAC_PI_2, 0.0, 0.0);
                let blade = blade.scaled(size, size, size);
                let mut mesh = Builder::default().add(blade, HIDE, at(0.0, 0.0, 0.0)).mesh(scene, kit.hide);
                if side < 0.0 {
                    mesh = mesh.turned(0.0, 0.0, PI);
                }
                let g = scene.add(root, Node::group());
                scene.add(g, mesh);
                flippers.push((g, segment, side));
            }
        }
        let spine = [Vec3::ZERO; SEGMENTS + 1];
        Self { root, head, plates, fins, gills, jaws, flippers, trail: Vec::new(), spine }
    }

    /// Lays the body along the spine, head first. `open` spreads the jaws.
    fn pose(&self, scene: &mut Scene, open: f32, t: f32, buried: bool) {
        let points = &self.spine;
        scene[self.head].visible = !buried;
        for i in 0..SEGMENTS {
            let z = (points[i] - points[i + 1]).normalize_or(Vec3::Z);
            // Keep the back up: build the side axis from the heading, which never flips through a leap.
            let mut flat = points[0] - points[SEGMENTS];
            flat.y = 0.0;
            if z.y.abs() < 0.8 {
                flat = vec3(z.x, 0.0, z.z);
            }
            if flat.length_squared() < 1e-4 {
                flat = Vec3::Z;
            }
            let y = z.cross(vec3(flat.z, 0.0, -flat.x).normalize()).normalize();
            let x = y.cross(z).normalize();
            let q = Quat::from_mat3(&Mat3::from_cols(x, y, z));
            let (r, p) = (radius_at(i), points[i]);
            scene[self.plates].0[i].at = place(p, q, vec3(r, r, GAP * 1.12));
            scene[self.gills].0[i].at = place(p, q, vec3(r, if i < 16 { r } else { 0.001 }, GAP));
            let lift = (i as f32 * 1.3).sin();
            let f = r * (0.62 + 0.24 * lift * lift) * if buried { 1.55 } else { 1.0 };
            scene[self.fins].0[i].at = place(p + y * r * 0.76, q, Vec3::splat(f));
            if i == 0 {
                let head = &mut scene[self.head];
                (head.at, head.rot) = (p + z * GAP * 0.55, q);
            }
            for &(g, segment, side) in &self.flippers {
                if segment == i {
                    let paddle = side * ((t * 4.0 - i as f32).sin() * 0.3 + 0.12);
                    let g = &mut scene[g];
                    g.at = p + x * side * r * 0.95 - y * r * 0.2;
                    g.rot = q * Quat::from_rotation_z(paddle);
                }
            }
        }
        for (jaw, side) in self.jaws.iter().zip(SIDES) {
            scene[*jaw].rot = turn(open * 0.62, side * open * 0.42, 0.0);
        }
    }

    pub fn update(&mut self, scene: &mut Scene, k: &Keel, t: f32) {
        let (x, z, time, anger) = (k.x as f32, k.z as f32, k.t as f32, k.anger as f32);
        let (sin, cos) = (k.yaw as f32).sin_cos();
        if k.st == KeelIs::Breach {
            // On the leap 0 leaves the sand and 1 re-enters it. Outside that the path runs straight down.
            let lead = (time - 0.22) / 2.05;
            for (i, p) in self.spine.iter_mut().enumerate() {
                let u = lead - i as f32 * (GAP / 108.0);
                let c = u.clamp(0.0, 1.0);
                let d = c * BREACH_SPAN as f32;
                let (px, pz) = (x + sin * d, z + cos * d);
                let under = (-u).max(u - 1.0).max(0.0);
                *p = vec3(px, ground(px, pz) - 5.0 + 4.0 * PEAK * c * (1.0 - c) - under * 118.0, pz);
            }
            let open = if lead < 0.62 { 1.0 } else { (1.0 - (lead - 0.62) * 4.0).max(0.15) };
            self.pose(scene, open, t, false);
            scene[self.root].visible = lead < 2.0;
            self.trail.clear();
            return;
        }
        // Under the sand: follow the path the head has taken, deep on patrol, fins out on the hunt.
        if self.trail.first().is_some_and(|last| (last.0 - x).hypot(last.1 - z) > 80.0) {
            self.trail.clear();
        }
        if self.trail.is_empty() {
            self.trail.extend((0..70).map(|i| (x - sin * i as f32 * 1.5, z - cos * i as f32 * 1.5)));
        }
        if (self.trail[0].0 - x).hypot(self.trail[0].1 - z) > 1.5 {
            self.trail.insert(0, (x, z));
            self.trail.truncate(90);
        }
        let hunting = k.st == KeelIs::Hunt;
        let seen = hunting || (k.st == KeelIs::Patrol && anger > 0.1);
        scene[self.root].visible = seen;
        if !seen {
            return;
        }
        let sink = if hunting { 0.62 } else { 1.5 - anger };
        let mut cursor = vec3(x, 0.0, z);
        self.spine[0] = cursor;
        let mut segment = 0;
        for p in &mut self.spine[1..] {
            let mut need = GAP;
            while let Some(to) = self.trail.get(segment) {
                let to = vec3(to.0, 0.0, to.1);
                let d = cursor.distance(to);
                if d >= need {
                    cursor = cursor.lerp(to, need / d);
                    break;
                }
                cursor = to;
                need -= d;
                segment += 1;
            }
            *p = cursor;
        }
        for (i, p) in self.spine.iter_mut().enumerate() {
            let r = radius_at(i.min(SEGMENTS - 1));
            p.y = ground(p.x, p.z) - r * (0.62 + sink) + (t * 3.0 - i as f32 * 0.7).sin() * 0.4;
            p.y += if hunting { 2.5 } else { 0.0 } - if i < 2 { 1.6 } else { 0.0 };
        }
        self.pose(scene, 0.0, t, true);
    }

    /// The museum pose used by the field guide.
    pub fn display(&mut self, scene: &mut Scene, t: f32) {
        for (i, p) in self.spine.iter_mut().enumerate() {
            let k = i as f32;
            let a = k * 0.115;
            *p = vec3(
                (a * 1.7 + t * 0.4).sin() * 5.0 * (k / 6.0).min(1.0),
                3.0 + (k * 0.3 - t).sin() * 1.6 + 5.0 * (-k * 0.35).exp(),
                18.0 - k * GAP * 0.92,
            );
        }
        self.pose(scene, 0.45 + (t * 0.9).sin() * 0.35, t, false);
    }
}
