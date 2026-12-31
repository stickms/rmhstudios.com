//! Everything that stands, walks or flies on the sea floor, modelled in code. Models face +Z with their feet at y 0.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use gl::{Geometry, Id, Light, Material, Node, Scene, Side, Vec3, hex, lerp, shape, smoothstep, turn, vec3};
use kit::js::mulberry32;

use super::build::{Builder, Kit, at, glow};
use super::palette::{
    BONE, BRASS, CLOTH, COAT, COAT_TIP, CORAL, CORAL_TIP, HULL, HULL_DARK, LAMP, PLANK, RUST, SAILS, SALT, VERDIGRIS,
};
use crate::engine::motion::hull;
use crate::engine::terrain::height_at;

const SIDES: [f32; 2] = [-1.0, 1.0];

/// Draws of `engine/terrain.ts`'s `rng`, for a scene.
pub struct Dice(pub i32);
impl Dice {
    pub fn roll(&mut self) -> f32 {
        mulberry32(&mut self.0) as f32
    }
}

pub fn ground(x: f32, z: f32) -> f32 {
    height_at(f64::from(x), f64::from(z)) as f32
}

// ── The salt diver ──────────────────────────────────────────────────────────

pub struct Diver {
    pub root: Id<Node>,
    body: Id<Node>,
    legs: [Id<Node>; 2],
    arms: [Id<Node>; 2],
    scarf: Id<Geometry>,
    cutter: Id<Node>,
    beam: Id<Node>,
    phase: f32,
}

impl Diver {
    pub fn new(scene: &mut Scene, kit: &Kit, sail: usize) -> Self {
        let color = SAILS[sail % SAILS.len()];
        let root = scene.add(None, Node::group());
        let body = scene.add(root, Node::group());
        // Long waxed coat, air tank and rolled sail on the back.
        let coat = Builder::default()
            .tube2(0.2, 0.42, 0.78, 8, COAT, at(0.0, 0.98, 0.0), COAT_TIP)
            .tube(0.27, 0.2, 0.18, 8, COAT_TIP, at(0.0, 1.42, 0.0))
            .tube(0.29, 0.29, 0.07, 8, 0x2b_2a_30, at(0.0, 1.06, 0.0))
            .cuboid(0.34, 0.4, 0.2, PLANK, at(0.0, 1.22, -0.27))
            .tube(0.09, 0.09, 0.78, 7, color, at(0.0, 1.5, -0.3).turned(0.0, 0.0, FRAC_PI_2))
            .mesh(scene, kit.solid);
        scene.add(body, coat);
        // A brass diving helmet: collar, dome, three ports.
        let helmet = Builder::default()
            .tube(0.22, 0.28, 0.08, 10, BRASS, at(0.0, 1.53, 0.0))
            .add(shape::ball(0.245, 2), BRASS, at(0.0, 1.76, 0.0).sized(1.0, 1.06, 1.0))
            .tube(0.13, 0.15, 0.07, 10, VERDIGRIS, at(0.0, 1.77, 0.215).turned(FRAC_PI_2, 0.0, 0.0))
            .tube(0.075, 0.09, 0.06, 8, VERDIGRIS, at(0.22, 1.79, 0.04).turned(0.0, 0.0, -FRAC_PI_2))
            .tube(0.075, 0.09, 0.06, 8, VERDIGRIS, at(-0.22, 1.79, 0.04).turned(0.0, 0.0, FRAC_PI_2))
            .tube(0.12, 0.12, 0.5, 8, VERDIGRIS, at(0.12, 1.2, -0.42))
            .tube(0.12, 0.12, 0.5, 8, BRASS, at(-0.12, 1.2, -0.42))
            .mesh(scene, kit.brass);
        scene.add(body, helmet);
        let (port, light) = (scene.geometry(shape::circle(0.115, 12)), glow(scene, LAMP, 1.7));
        scene.add(body, Node::mesh(port, light).at(0.0, 1.77, 0.254));

        let limbs = SIDES.map(|side| {
            let leg = scene.add(body, Node::group().at(side * 0.13, 0.78, 0.0));
            let mesh = Builder::default()
                .tube(0.1, 0.085, 0.62, 6, 0x4c_46_50, at(0.0, -0.32, 0.0))
                .cuboid(0.17, 0.16, 0.32, 0x2d_29_30, at(0.0, -0.7, 0.05))
                .mesh(scene, kit.solid);
            scene.add(leg, mesh);
            let arm = scene.add(body, Node::group().at(side * 0.29, 1.42, 0.0));
            let mesh = Builder::default()
                .tube(0.085, 0.07, 0.56, 6, COAT_TIP, at(0.0, -0.26, 0.0))
                .ball(0.085, RUST, at(0.0, -0.58, 0.0))
                .mesh(scene, kit.solid);
            scene.add(arm, mesh);
            (leg, arm)
        });

        let scarf = scene.geometry(shape::plane(0.3, 1.05, 2, 7).moved(0.0, -0.52, 0.0).lively());
        let cloth = scene.material(Material::standard(hex(color)).side(Side::Both).rough(0.9));
        scene.add(body, Node::mesh(scarf, cloth).at(0.0, 1.5, -0.2).casting());

        let cutter = scene.add(body, Node::group().at(-0.16, 1.12, 0.3));
        let tool = Builder::default()
            .bar([0.0, 0.0, -0.3], [0.0, 0.0, 0.75], 0.045, PLANK)
            .tube(0.1, 0.1, 0.22, 7, BRASS, at(0.0, 0.0, 0.2).turned(FRAC_PI_2, 0.0, 0.0))
            .bar([0.0, 0.0, 0.7], [0.0, 0.17, 1.02], 0.028, VERDIGRIS)
            .bar([0.0, 0.0, 0.7], [0.0, -0.17, 1.02], 0.028, VERDIGRIS)
            .mesh(scene, kit.solid);
        scene.add(cutter, tool);
        let (beam, light) = (scene.geometry(shape::cylinder(0.012, 0.012, 0.36, 5)), glow(scene, SALT, 4.0));
        let beam = scene.add(cutter, Node::mesh(beam, light).at(0.0, 0.0, 1.02));
        let (legs, arms) = ([limbs[0].0, limbs[1].0], [limbs[0].1, limbs[1].1]);
        Self { root, body, legs, arms, scarf, cutter, beam, phase: 0.0 }
    }

    pub fn update(&mut self, scene: &mut Scene, dt: f32, speed: f32, cut: bool, seated: bool, t: f32) {
        self.phase += dt * (3.0 + speed * 1.15);
        let k = (speed / 4.0).min(1.0);
        let swing = self.phase.sin() * k * if speed > 6.0 { 0.95 } else { 0.6 };
        let still = cut || seated;
        for (i, way) in [1.0, -1.0].into_iter().enumerate() {
            scene[self.legs[i]].rot = turn(if seated { -1.4 } else { swing * way }, 0.0, 0.0);
        }
        scene[self.arms[0]].rot = turn(if still { -1.05 } else { -swing * 0.8 }, 0.0, if cut { 0.35 } else { -0.08 });
        scene[self.arms[1]].rot = turn(if still { -1.2 } else { swing * 0.8 }, 0.0, if cut { -0.4 } else { 0.08 });
        let body = &mut scene[self.body];
        body.at.y = if seated { -0.4 } else { self.phase.cos().abs() * 0.06 * k };
        body.rot = turn(if speed > 6.0 { 0.2 } else { speed * 0.018 }, 0.0, 0.0);
        let cutter = &mut scene[self.cutter];
        cutter.visible = !seated;
        cutter.rot = turn(if cut { 0.32 } else { 1.0 }, if cut { (t * 7.0).sin() * 0.12 } else { 0.5 }, 0.0);
        scene[self.beam].visible = cut;
        for (i, p) in scene[self.scarf].positions.iter_mut().enumerate() {
            let y = -p.y;
            p.z = -y * (0.25 + k * 0.75) + (t * 7.0 - y * 5.0).sin() * 0.12 * y;
            p.x = (i % 3) as f32 * 0.15 - 0.15;
            p.x = p.x * (1.0 - y * 0.25) + (t * 4.0 + y * 3.0).sin() * 0.07 * y;
        }
    }
}

// ── The mothwing ────────────────────────────────────────────────────────────

/// A fan of ribs from the shoulder; the cloth sags between them into scallops.
fn wing(len: f32, chord: f32, points: u32, sail: u32) -> Geometry {
    let (base, edge, dark) = (hex(0xf0_df_ca), hex(sail), hex(0x43_30_3f));
    let (steps, rings, points) = (points * 6, 7, points as f32);
    let rib = |k: f32| (k * points * PI).sin().abs();
    let corner = |i: u32, j: u32| {
        let (k, r) = (i as f32 / steps as f32, j as f32 / rings as f32);
        let (sin, cos) = (k * 1.35 - 0.22).sin_cos();
        let out = len * (1.0 - 0.13 * rib(k)) * (1.0 - 0.36 * k * k);
        let rim = vec3(cos * out, -0.16 * rib(k), -sin * out * (chord / len) * 1.5);
        rim * r + vec3(0.0, (r * PI).sin() * 0.22, (1.0 - r) * 0.55 * (0.5 - k))
    };
    let shade = |i: u32, j: u32| {
        let (k, r) = (i as f32 / steps as f32, j as f32 / rings as f32);
        let mut c = base.lerp(edge, smoothstep(r, 0.35, 0.85));
        // A pale eye spot, ringed dark, and a dark hem.
        let eye = ((r - 0.62) * 1.25).hypot((k - 0.42) * 1.5);
        if eye < 0.2 {
            c = c.lerp(dark, 0.85);
        }
        if eye < 0.115 {
            c = hex(0xf6_ea_d2);
        }
        if r > 0.93 {
            c = c.lerp(dark, 0.7);
        }
        if rib(k) < 0.18 {
            c = c.lerp(dark, 0.35);
        }
        c.extend(1.0)
    };
    let mut g = Geometry::default();
    for i in 0..steps {
        for j in 0..rings {
            for (a, b) in [(i, j), (i, j + 1), (i + 1, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)] {
                g.positions.push(corner(a, b));
                g.colors.push(shade(a, b));
            }
        }
    }
    g
}

/// A two-seat glider: a boat's hull hung under four cloth wings patterned like a moth's.
pub struct Moth {
    pub root: Id<Node>,
    pub seats: [Id<Node>; 2],
    /// Node, side, whether it is a rear one.
    wings: Vec<(Id<Node>, f32, bool)>,
    beat: f32,
    open: f32,
}

impl Moth {
    pub fn new(scene: &mut Scene, kit: &Kit, sail: usize) -> Self {
        let color = SAILS[sail % SAILS.len()];
        let root = scene.add(None, Node::group());
        // Clinker-built boat hull: stacked strakes that narrow toward both ends.
        let hull = Builder::default().each(0..4, |b, i| {
            let k = i as f32;
            let strake = shape::sphere_part(1.0, 10, 6, (0.0, TAU), (FRAC_PI_2, FRAC_PI_2));
            let to = at(0.0, 1.0 + k * 0.13, 0.0).sized(0.62 + k * 0.09, 0.8, 2.3 + k * 0.16);
            b.add(strake, if i % 2 > 0 { HULL } else { HULL_DARK }, to)
        });
        let hull = hull
            .tube(0.88, 0.88, 0.1, 14, PLANK, at(0.0, 1.43, 0.0).sized(1.0, 1.0, 2.9))
            .cuboid(0.7, 0.12, 0.6, CLOTH, at(0.0, 1.5, 0.75))
            .cuboid(0.7, 0.5, 0.12, CLOTH, at(0.0, 1.75, 0.42).turned(-0.2, 0.0, 0.0))
            .cuboid(0.7, 0.12, 0.6, CLOTH, at(0.0, 1.5, -0.85))
            .cuboid(0.7, 0.5, 0.12, CLOTH, at(0.0, 1.75, -1.2).turned(-0.2, 0.0, 0.0))
            // Furred thorax ruff that hides the wing shoulders.
            .ball(0.62, BONE, at(0.0, 1.95, -0.2).sized(1.35, 0.5, 0.75))
            .bar([0.5, 1.45, 1.3], [0.62, 0.0, 1.5], 0.06, BRASS)
            .bar([-0.5, 1.45, 1.3], [-0.62, 0.0, 1.5], 0.06, BRASS)
            .bar([0.0, 1.3, -1.8], [0.0, 0.0, -2.2], 0.06, BRASS)
            .cuboid(0.24, 0.07, 0.75, PLANK, at(0.62, 0.04, 1.5))
            .cuboid(0.24, 0.07, 0.75, PLANK, at(-0.62, 0.04, 1.5))
            .cuboid(0.24, 0.07, 0.75, PLANK, at(0.0, 0.04, -2.2))
            // Tail boom with a banded abdomen.
            .tube(0.34, 0.44, 1.0, 9, BONE, at(0.0, 1.45, -2.9).turned(-1.45, 0.0, 0.0))
            .tube(0.24, 0.35, 0.9, 9, color, at(0.0, 1.57, -3.75).turned(-1.45, 0.0, 0.0))
            .tube(0.08, 0.25, 0.9, 9, BONE, at(0.0, 1.68, -4.6).turned(-1.45, 0.0, 0.0))
            .mesh(scene, kit.solid);
        scene.add(root, hull);

        let mut wings = Vec::new();
        for side in SIDES {
            // Feathered antennae, each with a lamp at the tip.
            let tip = [side * 1.05, 2.7, 3.7];
            let feeler = Builder::default().bar([side * 0.25, 1.6, 2.5], tip, 0.035, BRASS).each(1..9, |b, i| {
                let k = i as f32 / 9.0;
                let [x, y, z] = [side * (0.25 + 0.8 * k), 1.6 + 1.1 * k, 2.5 + 1.2 * k];
                let w = 0.42 * (k * PI).sin() + 0.06;
                b.bar_in([x, y, z], [x + side * w, y - 0.12, z - 0.12], 0.014, BONE, 4, 0.014).bar_in(
                    [x, y, z],
                    [x - side * w * 0.7, y + 0.22, z - 0.1],
                    0.014,
                    BONE,
                    4,
                    0.014,
                )
            });
            let feeler = feeler.mesh(scene, kit.solid);
            scene.add(root, feeler);
            let (lamp, light) = (scene.geometry(shape::ball(0.11, 1)), glow(scene, LAMP, 3.0));
            scene.add(root, Node::mesh(lamp, light).at(tip[0], tip[1], tip[2]));

            for rear in [false, true] {
                // Thin cloth: some light comes through from behind.
                let cloth = Material::standard(Vec3::ONE).vertex_colors().side(Side::Both).rough(0.8);
                let cloth = scene.material(cloth.glow(hex(color) * 0.1));
                let g = scene.add(root, Node::group().at(side * 0.42, 1.98, if rear { -0.95 } else { 0.35 }));
                let (len, chord, n) = if rear { (4.5, 4.4, 4) } else { (6.3, 4.6, 5) };
                let mut sail = wing(len, chord, n, color);
                for p in &mut sail.positions {
                    p.x *= side;
                }
                sail.compute_normals();
                let sail = scene.geometry(sail);
                scene.add(g, Node::mesh(sail, cloth).casting());
                let ribs = Builder::default().each(0..=n, |b, i| {
                    let k = i as f32 / n as f32;
                    let (sin, cos) = (k * 1.35 - 0.22).sin_cos();
                    let r = len * (1.0 - 0.36 * k * k);
                    let end = [side * cos * r, 0.05, -sin * r * (chord / len) * 1.5];
                    b.bar_in([0.0, 0.03, 0.0], end, 0.055, PLANK, 4, 0.018)
                });
                let ribs = ribs.mesh(scene, kit.solid);
                scene.add(g, ribs);
                wings.push((g, side, rear));
            }
        }
        let seats = [0.7, -0.9].map(|z| scene.add(root, Node::group().at(0.0, 1.15, z)));
        Self { root, seats, wings, beat: 0.0, open: 0.0 }
    }

    /// `flying` opens the wings; `effort` from 0 to 1 sets how hard they beat.
    pub fn update(&mut self, scene: &mut Scene, dt: f32, flying: bool, effort: f32) {
        self.open += (f32::from(u8::from(flying)) - self.open) * (dt * 2.6).min(1.0);
        self.beat += dt * (4.2 + effort * 9.0) * if flying { 1.0 } else { 0.15 };
        let amp = (0.24 + effort * 0.34) * self.open + 0.02;
        for &(g, side, rear) in &self.wings {
            let beat = self.beat - if rear { 0.75 } else { 0.0 };
            // At rest the wings fold back over the tail like a roof.
            let (folded, spread) = if rear { (0.62, 0.2) } else { (0.95, -0.06) };
            scene[g].rot = turn(
                -beat.cos() * amp * 0.3,
                side * lerp(folded, spread, self.open),
                side * (beat.sin() * amp + lerp(-0.12, 0.14, self.open)),
            );
        }
    }
}

// ── The rake ────────────────────────────────────────────────────────────────

pub struct Rake {
    pub root: Id<Node>,
    drums: [Id<Node>; 2],
    turned: f32,
    fill: Id<Node>,
}

impl Rake {
    pub fn new(scene: &mut Scene, kit: &Kit) -> Self {
        let root = scene.add(None, Node::group());
        let frame = Builder::default()
            .add2(shape::cuboid(4.4, 1.3, 7.2), HULL, at(0.0, 1.5, 0.0), VERDIGRIS)
            .cuboid(4.7, 0.25, 7.5, HULL_DARK, at(0.0, 2.2, 0.0))
            .cuboid(3.2, 1.7, 1.7, BONE, at(0.0, 3.1, -2.4))
            .cuboid(3.5, 0.2, 2.1, CLOTH, at(0.0, 4.05, -2.4))
            .tube(0.34, 0.44, 2.6, 8, RUST, at(1.3, 4.9, -2.7))
            .tube(0.5, 0.36, 0.3, 8, HULL_DARK, at(1.3, 6.2, -2.7))
            .bar([-1.9, 2.3, 3.2], [0.0, 6.1, 0.2], 0.09, BRASS)
            .bar([1.9, 2.3, 3.2], [0.0, 6.1, 0.2], 0.09, BRASS)
            .bar([-1.9, 2.3, -1.3], [0.0, 6.1, 0.2], 0.09, BRASS)
            .bar([1.9, 2.3, -1.3], [0.0, 6.1, 0.2], 0.09, BRASS)
            .add(shape::torus(0.42, 0.11, 6, 12), BRASS, at(0.0, 6.5, 0.2))
            .tube(1.35, 1.15, 0.2, 10, BRASS, at(0.0, 2.35, 0.9))
            .tube(1.45, 1.45, 0.16, 10, BRASS, at(0.0, 4.0, 0.9))
            .each(SIDES, |b, s| {
                b.each(0..3, |b, i| {
                    let to = at(s * 2.55, 0.85, -2.4 + i as f32 * 2.4).turned(0.0, 0.0, FRAC_PI_2);
                    b.tube(0.85, 0.85, 0.65, 9, HULL_DARK, to)
                })
                .cuboid(0.3, 0.5, 2.4, RUST, at(s * 1.9, 1.7, 4.4))
                .cuboid(0.55, 0.12, 0.55, BRASS, at(s * 1.2, 3.3, -1.5))
            })
            .mesh(scene, kit.solid);
        scene.add(root, frame);
        // Combing drums, front and low, studded with tines.
        let drums = [(1.0, 5.4), (1.9, 4.4)].map(|(y, z)| {
            let core = Builder::default()
                .tube(0.42, 0.42, 3.7, 8, HULL_DARK, at(0.0, 0.0, 0.0).turned(0.0, 0.0, FRAC_PI_2))
                .each(0..26, |b, i| {
                    let a = i as f32 * 2.4;
                    let to = at(-1.7 + i as f32 * 0.136, a.cos() * 0.62, a.sin() * 0.62).turned(a, 0.0, 0.0);
                    b.tube(0.02, 0.09, 0.62, 4, BONE, to)
                })
                .mesh(scene, kit.solid);
            scene.add(root, core.at(0.0, y, z))
        });
        let glass = Material::standard(hex(0xbf_e8_de)).clear(0.25).rough(0.1).side(Side::Both);
        let glass = scene.material(glass);
        let jar = scene.geometry(shape::cylinder_part(1.25, 1.1, 1.6, 10, 1, true, 0.0, TAU));
        let salt = scene.geometry(shape::cylinder(1.12, 1.02, 1.5, 10).moved(0.0, 0.75, 0.0));
        let light = glow(scene, SALT, 1.15);
        let fill = scene.add(root, Node::mesh(salt, light).at(0.0, 2.45, 0.9));
        scene.add(root, Node::mesh(jar, glass).at(0.0, 3.2, 0.9));
        Self { root, drums, turned: 0.0, fill }
    }

    pub fn update(&mut self, scene: &mut Scene, dt: f32, raking: bool, fill: f32) {
        if raking {
            self.turned = (self.turned + dt * 7.0) % TAU;
            scene[self.drums[0]].rot = turn(self.turned, 0.0, 0.0);
            scene[self.drums[1]].rot = turn(-self.turned, 0.0, 0.0);
        }
        let salt = &mut scene[self.fill];
        salt.visible = fill > 0.01;
        salt.scale.y = fill.max(0.01);
    }
}

// ── Salt, dew, buoys ────────────────────────────────────────────────────────

/// A bloom of singing salt: hexagonal needles fanned out of a white crust. Its root, and the needles.
pub fn bloom(scene: &mut Scene, kit: &Kit, seed: u32) -> (Id<Node>, Id<Node>) {
    let mut dice = Dice((seed * 977) as i32);
    let root = scene.add(None, Node::group());
    let needles = Builder::default().each(0..26, |b, _| {
        let a = dice.roll() * 6.28;
        let d = dice.roll().sqrt() * 3.4;
        let h = (3.9 - d * 0.85) * (0.55 + dice.roll() * 0.75);
        let r = 0.13 + dice.roll() * 0.22;
        let lean = d * 0.17;
        let (rx, ry, rz) = (a.sin() * lean, dice.roll() * 3.0, -a.cos() * lean);
        let foot = [a.cos() * d, h * 0.36, a.sin() * d];
        let tip =
            [foot[0] + (-rz).sin() * h * 0.5, foot[1] + (h / 2.0 + r) * lean.cos(), foot[2] + rx.sin() * (h / 2.0)];
        b.tube(r, r * 0.85, h, 6, 0xff_ff_ff, at(foot[0], foot[1], foot[2]).turned(rx, ry, rz)).tube(
            0.0,
            r,
            r * 2.0,
            6,
            0xff_ff_ff,
            at(tip[0], tip[1], tip[2]).turned(rx, ry, rz),
        )
    });
    let mut needles = needles.geometry();
    needles.colors.clear();
    let needles = scene.geometry(needles);
    let needles = scene.add(root, Node::mesh(needles, kit.salt).casting());
    let crust = Builder::default().each(0..9, |b, i| {
        let a = i as f32 / 9.0 * 6.28;
        let d = 2.2 + dice.roll() * 2.6;
        let r = 0.7 + dice.roll() * 0.7;
        b.ball(r, 0xee_f4_ee, at(a.cos() * d, -0.15, a.sin() * d).sized(1.5, 0.32, 1.2))
    });
    let crust = crust.mesh(scene, kit.solid);
    scene.add(root, crust);
    (root, needles)
}

/// A pod of dew: its root, and the drop.
pub fn dew(scene: &mut Scene, kit: &Kit) -> (Id<Node>, Id<Node>) {
    let root = scene.add(None, Node::group());
    let leaves = Builder::default().each(0..7, |b, i| {
        let (sin, cos) = (i as f32 / 7.0 * 6.28).sin_cos();
        let to = at(cos * 0.55, 0.3, sin * 0.55).turned(sin * 0.8, 0.0, -cos * 0.8).sized(0.4, 1.35, 0.4);
        b.add2(shape::sphere(0.5, 6, 5), 0x3f_7a_6e, to, 0x9a_d0_a8)
    });
    let leaves = leaves.mesh(scene, kit.solid);
    scene.add(root, leaves);
    let water = Material::standard(hex(0x8f_dc_ff)).glow(hex(0x2a_8f_c0) * 0.8).rough(0.05);
    let (drop, water) = (scene.geometry(shape::ball(0.36, 2)), scene.material(water));
    let drop = scene.add(root, Node::mesh(drop, water).at(0.0, 0.72, 0.0));
    (root, drop)
}

/// A bell buoy: its root, and the bell.
pub fn buoy(scene: &mut Scene, kit: &Kit) -> (Id<Node>, Id<Node>) {
    let root = scene.add(None, Node::group());
    let float = Builder::default()
        .tube(0.75, 0.55, 0.5, 9, CLOTH, at(0.0, 0.25, 0.0))
        .tube(0.8, 0.8, 0.12, 9, BONE, at(0.0, 0.5, 0.0))
        .each(0..4, |b, i| {
            let (sin, cos) = (i as f32 / 4.0 * 6.28 + 0.78).sin_cos();
            b.bar([cos * 0.62, 0.5, sin * 0.62], [cos * 0.14, 2.3, sin * 0.14], 0.045, BRASS)
        })
        .mesh(scene, kit.solid);
    scene.add(root, float);
    let bell = Builder::default()
        .tube(0.1, 0.36, 0.5, 10, BRASS, at(0.0, -0.32, 0.0))
        .tube(0.38, 0.38, 0.06, 10, BRASS, at(0.0, -0.57, 0.0))
        .mesh(scene, kit.brass);
    let bell = scene.add(root, bell.at(0.0, 2.1, 0.0));
    let (lamp, light) = (scene.geometry(shape::ball(0.14, 1)), glow(scene, CLOTH, 5.0));
    scene.add(root, Node::mesh(lamp, light).at(0.0, 2.45, 0.0));
    (root, bell)
}

// ── Places ──────────────────────────────────────────────────────────────────

/// Coral pillar: stacked, twisted slabs with pale tube coral on top. One height high, instanced.
pub fn pillar() -> Geometry {
    let mut dice = Dice(41);
    let (mut y, mut r) = (0.0, 1.08);
    let slabs = Builder::default().each(0..6, |b, i| {
        let h = 0.11 + dice.roll() * 0.12;
        let top = r * (0.86 + dice.roll() * 0.12);
        let x = (dice.roll() - 0.5) * 0.16;
        let z = (dice.roll() - 0.5) * 0.16;
        let (spin, tilt) = (dice.roll() * 3.0, (dice.roll() - 0.5) * 0.12);
        let color = if i % 2 > 0 { 0x7d_51_60 } else { CORAL };
        let b = b.tube2(top, r, h, 7, color, at(x, y + h / 2.0, z).turned(0.0, spin, tilt), CORAL_TIP);
        y += h * 0.93;
        r *= 0.93 + dice.roll() * 0.05;
        b
    });
    let all = slabs.each(0..9, |b, _| {
        let a = dice.roll() * 6.28;
        let d = dice.roll().sqrt() * 0.62;
        let h = 0.12 + dice.roll() * 0.25;
        let (sin, cos) = a.sin_cos();
        let to = at(cos * d, y + h / 2.0 - 0.03, sin * d).turned(sin * 0.3, 0.0, -cos * 0.3);
        b.tube2(0.1 + dice.roll() * 0.07, 0.06, h, 6, CORAL_TIP, to, 0xf6_d9_c8)
    });
    all.geometry().scaled(1.0, 1.0 / (y + 0.2), 1.0)
}

/// A ship's bare ribs, half swallowed by the sand.
pub fn wreck(scene: &mut Scene, kit: &Kit, seed: i32, length: f32) -> Node {
    let mut dice = Dice(seed);
    let n = (length / 3.0).round() as u32;
    let half = length / 2.0;
    let keel = Builder::default().bar([0.0, 0.4, -half], [0.0, 0.4, half], 0.6, HULL_DARK);
    let ribs = keel.each(0..=n, |b, i| {
        let k = i as f32 / n as f32;
        let z = (k - 0.5) * length;
        let w = (PI * (0.12 + k * 0.8)).sin() * length * 0.2;
        b.each(SIDES, |b, s| {
            if dice.roll() < 0.14 {
                return b;
            }
            let cut = 0.55 + dice.roll() * 0.45;
            let mut prev = [0.0, 0.4, z];
            b.each(1..=5, |b, j| {
                let j = j as f32;
                let (sin, cos) = (j / 5.0 * 1.75 * cut).sin_cos();
                let next = [s * sin * w, 0.4 + (1.0 - cos) * w * 1.05, z];
                let from = std::mem::replace(&mut prev, next);
                b.bar(from, next, 0.34 - j * 0.03, if j > 3.0 { PLANK } else { HULL })
            })
        })
    });
    ribs.bar_in([0.0, 0.5, half], [0.0, length * 0.3, length * 0.62], 0.55, HULL_DARK, 5, 0.2).mesh(scene, kit.solid)
}

/// The hull, the yard and the great lantern.
pub struct Outpost {
    pub root: Id<Node>,
    flame: Id<Material>,
    beacon: Id<Node>,
    salt: Id<Node>,
}

impl Outpost {
    pub fn new(scene: &mut Scene, kit: &Kit, pads: &[(f64, f64, f64)]) -> Self {
        let root = scene.add(None, Node::group());
        let (hx, hz) = (hull::X as f32, hull::Z as f32);
        let y0 = ground(hx, hz);
        let ship = Node::group().at(hx, y0 - 0.6, hz).turned(0.0, hull::YAW as f32, 0.0);
        let ship = scene.add(root, ship);
        // Lofted hull: eleven stations, four strakes a side.
        const LENGTH: f32 = hull::HALF as f32 * 2.0;
        let plate = |i: u32, j: u32, s: f32| {
            let k = i as f32 / 10.0;
            let w = 6.0 * (PI * (0.14 + 0.72 * k).powf(0.9)).sin();
            let h = 8.4 + 3.4 * (k - 0.45) * (k - 0.45) * 4.0;
            let keel = 0.2 + 2.6 * (k - 0.8).max(0.0) * 5.0 * 0.4;
            let up = j as f32 / 4.0;
            [s * w * (up * FRAC_PI_2).sin().powf(0.75), keel + (h - keel) * up.powf(1.25), (k - 0.5) * LENGTH]
        };
        const STRAKES: [u32; 4] = [RUST, HULL, HULL_DARK, VERDIGRIS];
        let sides = Builder::default().each(SIDES, |b, s| {
            b.each(0..10, |b, i| {
                let b = b.each(0..4, |b, j| {
                    // Missing plates by the workshop side let the lamplight out.
                    if s > 0.0 && (j == 1 || j == 2) && (i == 4 || i == 5) {
                        return b;
                    }
                    let [p, q, r, t] = [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)].map(|(i, j)| plate(i, j, s));
                    let six = if s > 0.0 { [p, r, q, q, r, t] } else { [p, q, r, r, q, t] };
                    let six = six.map(Vec3::from).to_vec();
                    let color = STRAKES[(j as usize + usize::from(i == 7)) % 4];
                    b.add(Geometry { positions: six, ..Geometry::default() }, color, at(0.0, 0.0, 0.0))
                });
                let (r, t) = (plate(i, 4, s), plate(i + 1, 4, s));
                let b = b.bar(r, t, 0.22, PLANK);
                if i % 2 > 0 { b.bar(r, [r[0], r[1] + 1.2, r[2]], 0.07, BRASS) } else { b }
            })
        });
        let decks = sides
            .cuboid(9.6, 0.25, LENGTH * 0.74, PLANK, at(0.0, 8.1, 0.0))
            .add2(shape::cuboid(7.0, 3.6, 8.0), BONE, at(0.0, 10.0, -10.0), 0xc9_bb_a8)
            .cuboid(8.0, 0.35, 9.0, CLOTH, at(0.0, 12.0, -10.0))
            .cuboid(5.0, 2.4, 5.0, VERDIGRIS, at(0.0, 13.3, -10.6))
            .tube(3.2, 3.2, 0.3, 8, RUST, at(0.0, 14.6, -10.6))
            .tube(1.2, 1.4, 6.0, 9, CLOTH, at(0.0, 12.0, -3.0).turned(-0.12, 0.0, 0.0))
            .tube(1.3, 1.3, 0.9, 9, HULL_DARK, at(0.0, 15.0, -3.35).turned(-0.12, 0.0, 0.0))
            .bar_in([0.0, 8.0, 7.0], [0.0, 31.0, 6.0], 0.5, PLANK, 7, 0.24)
            .bar([-4.4, 22.0, 6.4], [4.4, 22.0, 6.4], 0.16, PLANK)
            .bar_in([0.0, 30.0, 6.0], [0.0, 11.0, 20.5], 0.05, HULL_DARK, 4, 0.05)
            .bar_in([0.0, 30.0, 6.0], [0.0, 12.0, -8.0], 0.05, HULL_DARK, 4, 0.05)
            .bar_in([4.4, 22.0, 6.4], [5.4, 9.0, 6.4], 0.05, HULL_DARK, 4, 0.05)
            .bar_in([-4.4, 22.0, 6.4], [-5.4, 9.0, 6.4], 0.05, HULL_DARK, 4, 0.05)
            .mesh(scene, kit.hull);
        scene.add(ship, decks);
        // The great lantern on the masthead: a cage of brass round a salt-fed flame.
        let cage = Builder::default()
            .tube(0.3, 1.5, 0.9, 8, BRASS, at(0.0, 34.4, 6.0))
            .tube(1.5, 1.1, 0.4, 8, BRASS, at(0.0, 31.0, 6.0))
            .each(0..8, |b, i| {
                let (sin, cos) = (i as f32 / 8.0 * 6.28).sin_cos();
                let (x, z) = (cos * 1.4, 6.0 + sin * 1.4);
                b.bar_in([x, 31.0, z], [x, 34.0, z], 0.07, BRASS, 4, 0.07)
            })
            .mesh(scene, kit.solid);
        scene.add(ship, cage);
        let flame = scene.material(Material::basic(Vec3::ONE));
        let fire = scene.geometry(shape::ball(1.05, 1));
        scene.add(ship, Node::mesh(fire, flame).at(0.0, 32.5, 6.0));
        let light = |color: Vec3, distance: f32, decay: f32| Node::light(Light::Lamp { color, distance, decay });
        let beacon = scene.add(ship, light(Vec3::ZERO, 220.0, 1.4).at(0.0, 32.5, 6.0));
        // Windows and the open workshop.
        let plain = |scene: &mut Scene, b: Builder, power: f32| {
            let light = glow(scene, LAMP, power);
            let geometry = scene.geometry(b.geometry());
            Node::mesh(geometry, light)
        };
        let windows = Builder::default().each(0..3, |b, i| {
            let z = -12.6 + i as f32 * 2.6;
            b.cuboid(0.06, 0.9, 1.2, 0xff_ff_ff, at(3.54, 10.2, z)).cuboid(
                0.06,
                0.9,
                1.2,
                0xff_ff_ff,
                at(-3.54, 10.2, z),
            )
        });
        let windows = plain(scene, windows, 2.2);
        scene.add(ship, windows);
        scene.add(ship, light(hex(LAMP) * 160.0, 34.0, 1.7).at(3.0, 4.4, 0.0));

        // The yard: landing decks, a salt vat, awnings and a line of lamps.
        let (mut yard, mut lamps) = (Builder::default(), Builder::default());
        for (x, z) in pads.iter().map(|p| (p.0 as f32, p.1 as f32)).chain([(34.0, 34.0)]) {
            let y = ground(x, z);
            yard = yard
                .tube(5.2, 5.5, 0.5, 12, PLANK, at(x, y - 0.2, z))
                .tube(4.2, 4.2, 0.06, 12, BONE, at(x, y + 0.06, z))
                .tube(3.7, 3.7, 0.07, 12, PLANK, at(x, y + 0.07, z));
            lamps = lamps.each(0..4, |b, i| {
                let (sin, cos) = (i as f32 / 4.0 * 6.28 + 0.78).sin_cos();
                b.ball(0.12, 0xff_ff_ff, at(x + cos * 5.0, y + 0.35, z + sin * 5.0))
            });
        }
        for (x, z, w, color) in [(-6.0, 4.0, 2.4, CLOTH), (-13.0, 8.0, 2.0, 0xf2_b4_41), (18.0, -12.0, 2.6, VERDIGRIS)]
        {
            let y = ground(x, z);
            yard = yard.each([(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)], |b, (sx, sz): (f32, f32)| {
                let (px, pz) = (x + sx * w, z + sz * 1.7);
                b.bar([px, y - 0.5, pz], [px, y + if sz > 0.0 { 2.5 } else { 3.3 }, pz], 0.07, PLANK)
            });
            yard = yard
                .cuboid(w * 2.0 + 0.6, 0.09, 4.1, color, at(x, y + 2.95, z).turned(0.22, 0.0, 0.0))
                .cuboid(w * 1.6, 0.9, 1.1, PLANK, at(x, y + 0.45, z))
                .cuboid(0.7, 0.7, 0.7, HULL, at(x + w * 0.5, y + 1.25, z).turned(0.0, 0.4, 0.0))
                .tube(0.24, 0.24, 0.6, 8, BRASS, at(x - w * 0.4, y + 1.2, z));
            lamps = lamps.ball(0.16, 0xff_ff_ff, at(x, y + 2.5, z + 0.4));
        }
        let vy = ground(9.0, -7.0);
        yard = yard
            .tube(2.3, 2.5, 0.5, 12, BRASS, at(9.0, vy + 0.1, -7.0))
            .tube(2.4, 2.3, 0.3, 12, BRASS, at(9.0, vy + 4.5, -7.0))
            .bar([11.0, vy + 0.4, -8.4], [14.0, vy + 0.2, -11.0], 0.18, VERDIGRIS)
            .each(0..6, |b, i| {
                let (sin, cos) = (i as f32 / 6.0 * 6.28).sin_cos();
                let (x, z) = (9.0 + cos * 2.25, -7.0 + sin * 2.25);
                b.bar([x, vy, z], [x, vy + 4.5, z], 0.09, BRASS)
            });
        let salt = scene.geometry(shape::cylinder(2.05, 2.05, 4.0, 14).moved(0.0, 2.0, 0.0));
        let light = glow(scene, SALT, 0.85);
        let salt = scene.add(root, Node::mesh(salt, light).at(9.0, vy + 0.35, -7.0));
        // Lamp strings from the hull to a post and to the vat.
        let mast = vec3(-13.0, y0 + 9.0, -12.0);
        let post = ground(-3.0, 21.0);
        yard = yard.bar([-3.0, post - 0.5, 21.0], [-3.0, post + 6.5, 21.0], 0.13, PLANK);
        for end in [vec3(-3.0, post + 6.4, 21.0), vec3(9.0, vy + 4.8, -7.0)] {
            let mut prev = mast;
            for i in 1..=12 {
                let k = i as f32 / 12.0;
                let mut p = mast.lerp(end, k);
                p.y -= (k * PI).sin() * 2.2;
                yard = yard.bar_in(prev.into(), p.into(), 0.025, HULL_DARK, 3, 0.025);
                if i < 12 {
                    lamps = lamps.ball(0.13, 0xff_ff_ff, at(p.x, p.y - 0.14, p.z));
                }
                prev = p;
            }
        }
        let yard = yard.mesh(scene, kit.solid);
        scene.add(root, yard);
        let lamps = plain(scene, lamps, 2.4);
        scene.add(root, lamps);
        Self { root, flame, beacon, salt }
    }

    /// Turns the great lantern on.
    pub fn light(&self, scene: &mut Scene, on: f32) {
        scene[self.flame].color = if on > 0.0 { hex(SALT) * (1.0 + on * 5.0) } else { hex(0x3b_4a_48) };
        scene[self.beacon].what =
            gl::What::Light(Light::Lamp { color: hex(SALT) * on * 1400.0, distance: 220.0, decay: 1.4 });
    }

    pub fn fill(&self, scene: &mut Scene, k: f32) {
        scene[self.salt].scale.y = k.clamp(0.01, 1.0);
    }
}
