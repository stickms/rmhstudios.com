//! What is in the scene from the start: the sky, the road and what stands beside it, what can be in the road, the
//! weather, the cabin and the other cars. The numbers are `renderer3d.ts`'s.

use std::f32::consts::{PI, TAU};

use gl::{
    Blend, Geometry, Id, Instances, Light, Material, Node, Scene, Shader, Side, Vec3, hex, shape, turn, vec2, vec3,
};
use kit::js::mulberry32;

use super::textures;
use crate::engine::constants::{CAR_LENGTH, CAR_WIDTH, EYE_X, GUARDRAIL_HEIGHT};

pub const ROAD_LENGTH: f32 = 1440.0;
pub const ROAD_BEHIND: f32 = 220.0;
pub const RAIN_COUNT: usize = 900;
pub const STREAK_COUNT: usize = 110;
pub const STAR_COUNT: usize = 900;
pub const MAX_GHOSTS: usize = 8;

/// One mesh drawn many times.
#[derive(Clone, Copy)]
pub struct Many {
    pub node: Id<Node>,
    pub material: Id<Material>,
    pub all: Id<Instances>,
}

/// One mesh of its own.
#[derive(Clone, Copy)]
pub struct One {
    pub node: Id<Node>,
    pub material: Id<Material>,
}

pub struct Ghost {
    pub node: Id<Node>,
    pub body: Id<Material>,
    pub label: Many,
    /// The name its label says.
    pub name: String,
}

pub struct Lines {
    pub one: One,
    pub geometry: Id<Geometry>,
    /// Two ends for each line.
    pub points: Vec<Vec3>,
}

pub struct Parts {
    pub root: Id<Node>,
    pub rig: Id<Node>,
    pub sky: One,
    pub sun: One,
    pub stars: Many,
    pub ground: One,
    pub road: One,
    pub rail: Id<Material>,
    pub rails: [Id<Node>; 2],
    pub neons: [One; 2],
    pub arches: [Many; 2],
    pub posts: Many,
    pub lamp_poles: Many,
    pub lamp_heads: Many,
    pub lamp_glows: Many,
    pub buildings: Many,
    pub hemi: Id<Node>,
    pub key: Id<Node>,
    pub headlights: [Id<Node>; 2],
    pub impact: Id<Node>,
    pub cones: Many,
    pub barriers: Many,
    pub debris: Many,
    pub bodies: Many,
    pub cabins: Many,
    pub tails: Many,
    pub signals: Many,
    pub glows: Many,
    pub slicks: Many,
    pub pads: Many,
    pub beams: Many,
    pub orbs: Many,
    pub sparks: Many,
    pub rain: Lines,
    pub streaks: Lines,
    pub windshield: Id<Node>,
    pub wheel: Id<Node>,
    pub hood: Id<Material>,
    pub boss: Id<Material>,
    pub ghosts: Vec<Ghost>,
    /// The seeds of the rain's and the streaks' lines.
    pub rain_seeds: Vec<f32>,
    pub streak_seeds: Vec<(f32, f32)>,
}

fn many(scene: &mut Scene, parent: Id<Node>, geometry: Geometry, material: Material) -> Many {
    let geometry = scene.geometry(geometry);
    let material = scene.material(material);
    let all = scene.instances(Instances::default());
    Many { node: scene.add(parent, Node::many(geometry, material, all)), material, all }
}

fn sprites(scene: &mut Scene, parent: Id<Node>, material: Material) -> Many {
    let material = scene.material(material);
    let all = scene.instances(Instances::default());
    Many { node: scene.add(parent, Node::sprites(material, all)), material, all }
}

fn one(scene: &mut Scene, parent: Id<Node>, geometry: Geometry, material: Material, node: Node) -> One {
    let geometry = scene.geometry(geometry);
    let material = scene.material(material);
    let mut node = node;
    node.what = gl::What::Mesh(geometry, material);
    One { node: scene.add(parent, node), material }
}

/// A box that stands on its place.
fn standing() -> Geometry {
    shape::cuboid(1.0, 1.0, 1.0).moved(0.0, 0.5, 0.0)
}

/// A square that lies on the road.
fn lying() -> Geometry {
    shape::plane(1.0, 1.0, 1, 1).turned(-PI / 2.0, 0.0, 0.0)
}

/// Light that neither fog of the tone curve nor shadow touches.
fn neon(color: u32) -> Material {
    let mut material = Material::basic(hex(color));
    material.toned = false;
    material
}

fn additive(mut material: Material, opacity: f32) -> Material {
    material.opacity = opacity;
    material.blend = Blend::Add;
    material.writes_depth = Some(false);
    material
}

fn lines(scene: &mut Scene, parent: Id<Node>, points: Vec<Vec3>, material: Material) -> Lines {
    let geometry = scene.geometry(Geometry::lines(points.clone()).lively());
    let material = scene.material(material);
    let node = Node::mesh(geometry, material).always();
    Lines { one: One { node: scene.add(parent, node), material }, geometry, points }
}

pub fn parts(scene: &mut Scene) -> Parts {
    let root = scene.add(None, Node::group());
    let rig = scene.add(root, Node::group());
    let white = Vec3::ONE;

    // ── Lights ──
    let hemi = scene.add(root, Node::light(Light::Sky { sky: white, ground: hex(0x222233) }));
    let key = scene.add(root, Node::light(Light::sun(white)).at(-0.4, 1.0, 0.6));
    let headlights = [-1.0_f32, 1.0].map(|side| {
        let spot = Light::Spot {
            color: Vec3::ZERO,
            target: Vec3::ZERO,
            distance: 240.0,
            decay: 1.4,
            angle: 0.44,
            penumbra: 0.6,
            shadow: None,
        };
        scene.add(rig, Node::light(spot).at(side * 0.68, 0.62, -(CAR_LENGTH as f32) / 2.0))
    });
    let impact = scene.add(root, Node::light(Light::Lamp { color: Vec3::ZERO, distance: 45.0, decay: 2.0 }));

    // ── Sky, sun, stars ──
    let shader = scene.shader(Shader::whole(include_str!("sky.vert.glsl"), include_str!("sky.frag.glsl")));
    let mut material = Material::custom(shader);
    material.side = Side::Back;
    material.writes_depth = Some(false);
    material.fogged = false;
    let sky = one(scene, root, shape::sphere(3200.0, 24, 16), material, Node::group().order(-2).always());
    let mut material = Material::basic(hex(0xfff0b0));
    material.fogged = false;
    material.opacity = 0.95;
    material.blend = Blend::Alpha;
    material.side = Side::Both;
    let sun = one(scene, root, shape::circle(1.0, 40), material, Node::group().order(-1).always().hidden());
    let mut material = Material::basic(hex(0xdde6ff));
    material.fogged = false;
    material.opacity = 0.85;
    material.blend = Blend::Alpha;
    let stars = sprites(scene, root, material);
    let mut dice = 17;
    // A point of three.js is so many pixels at a distance: as a square of the world it is this much smaller.
    let size = 9.0 * 0.6;
    scene[stars.all].0 = (0..STAR_COUNT)
        .map(|_| {
            let theta = mulberry32(&mut dice) as f32 * TAU;
            let phi = (mulberry32(&mut dice) as f32 * 0.85 + 0.05).acos();
            let at = vec3(phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin()) * 2600.0;
            gl::Instance::new(gl::place(at, gl::Quat::IDENTITY, Vec3::splat(size)))
        })
        .collect();
    scene[stars.node].order = -1;

    // ── The road and its sides ──
    let along = ROAD_BEHIND - ROAD_LENGTH / 2.0;
    let ground = one(
        scene,
        root,
        shape::plane(2400.0, ROAD_LENGTH, 1, 1).turned(-PI / 2.0, 0.0, 0.0),
        Material::standard(hex(0x3a3038)).rough(1.0).metal(0.0),
        Node::group().at(0.0, -0.06, along),
    );
    let road = one(
        scene,
        root,
        shape::plane(1.0, ROAD_LENGTH, 1, 1).turned(-PI / 2.0, 0.0, 0.0),
        Material::standard(white).rough(0.9).metal(0.1),
        Node::group().at(0.0, 0.0, along),
    );
    let rail = scene.material(Material::standard(hex(0x9a9aa5)).rough(0.5).metal(0.65));
    let beam = scene.geometry(shape::cuboid(0.14, 0.34, ROAD_LENGTH));
    let rails =
        [-1.0_f32, 1.0].map(|side| scene.add(root, Node::mesh(beam, rail).at(side, GUARDRAIL_HEIGHT as f32, along)));
    let neons = [-1.0_f32, 1.0].map(|side| {
        one(scene, root, shape::cuboid(0.22, 0.12, ROAD_LENGTH), neon(0xff9ecb), Node::group().at(side, 0.16, along))
    });
    let arches =
        [0xff9ecb_u32, 0x8fe3ff].map(|color| many(scene, root, shape::torus_part(1.0, 0.018, 6, 28, PI), neon(color)));
    let posts = many(scene, root, standing(), Material::standard(hex(0x9a9aa5)).rough(0.6).metal(0.4));
    let lamp_poles = many(scene, root, standing(), Material::standard(hex(0x30303c)).rough(0.8).metal(0.3));
    let lamp_heads = many(scene, root, shape::cuboid(1.0, 1.0, 1.0), neon(0xffd9a0));
    let halo = scene.texture(textures::halo());
    let lamp_glows = many(scene, root, shape::plane(1.0, 1.0, 1, 1), additive(neon(0xffd9a0).map(halo), 0.55));
    let windows = scene.texture(textures::windows());
    let mut material = Material::standard(hex(0x241c2b)).rough(0.85).metal(0.1);
    material.emissive_map = Some(windows);
    material.emissive = white * 1.4;
    material.uv = gl::vec4(3.0, 6.0, 0.0, 0.0);
    let buildings = many(scene, root, standing(), material);

    // ── What can be in the road ──
    let cone = shape::cone(0.5, 1.0, 10).moved(0.0, 0.5, 0.0);
    let cones =
        many(scene, root, cone, Material::standard(hex(0xff8a3a)).glow(hex(0xff5a1a) * 1.6).rough(0.7).metal(0.0));
    let stripes = scene.texture(textures::barrier());
    let material = Material::standard(white).map(stripes).glow(hex(0xff4466) * 0.9).rough(0.75).metal(0.0);
    let barriers = many(scene, root, standing(), material);
    let material = Material::standard(hex(0x8a8a99)).glow(hex(0x442255) * 0.8).rough(0.95).metal(0.0).flat();
    let debris = many(scene, root, shape::ball(0.5, 0), material);
    let bodies = many(scene, root, standing(), Material::standard(white).rough(0.35).metal(0.6));
    let cabins = many(scene, root, standing(), Material::standard(hex(0x0b1420)).rough(0.12).metal(0.85));
    let tails = many(scene, root, shape::cuboid(1.0, 1.0, 1.0), neon(0xff5566));
    let signals = many(scene, root, shape::cuboid(1.0, 1.0, 1.0), neon(0xffd166));
    let glows = many(scene, root, lying(), additive(neon(0xff9ecb).map(halo), 0.75));
    let mut material = Material::standard(hex(0x4a8fd6)).rough(0.05).metal(0.95);
    material.opacity = 0.55;
    material.blend = Blend::Alpha;
    let slicks = many(scene, root, lying(), material);
    let pads = many(scene, root, lying(), neon(0xff8fd0));
    let mut material = Material::basic(hex(0xff5cf0)).clear(0.22).side(Side::Both);
    material.writes_depth = Some(false);
    let tube = shape::cylinder_part(0.5, 0.5, 1.0, 10, 1, true, 0.0, TAU);
    let beams = many(scene, root, tube, material);
    let orbs = many(scene, root, shape::ball(0.5, 1), neon(0xd08cff));

    // ── Sparks, rain, streaks ──
    let mut material = Material::basic(white).clear(1.0);
    material.writes_depth = Some(false);
    let sparks = sprites(scene, root, material);

    let mut dice = 19;
    let mut roll = move || mulberry32(&mut dice) as f32;
    let mut rain_seeds = Vec::with_capacity(RAIN_COUNT);
    let mut points = Vec::with_capacity(RAIN_COUNT * 2);
    for _ in 0..RAIN_COUNT {
        rain_seeds.push(roll());
        let at = vec3((roll() - 0.5) * 32.0, roll() * 14.0, -(roll() * 52.0 - 6.0));
        points.extend([at, at + vec3(0.0, -1.0, 0.5)]);
    }
    let mut material = neon(0xdce9ff).clear(0.55);
    material.writes_depth = Some(false);
    let rain = lines(scene, root, points, material);
    let mut streak_seeds = Vec::with_capacity(STREAK_COUNT);
    let mut points = Vec::with_capacity(STREAK_COUNT * 2);
    for _ in 0..STREAK_COUNT {
        let (a, b) = (roll(), roll());
        streak_seeds.push((a, b));
        let (angle, radius) = (b * TAU, 2.5 + a * 9.0);
        let at = vec3(angle.cos() * radius, 1.2 + angle.sin() * radius * 0.5, -roll() * 90.0);
        points.extend([at, at + vec3(0.0, 0.0, 6.0)]);
    }
    let streaks = lines(scene, root, points, additive(Material::basic(white), 0.3));

    // ── The cabin ──
    let (hood, boss, wheel, windshield) = cockpit(scene, rig);

    // ── Other cars ──
    let box_ = scene.geometry(shape::cuboid(CAR_WIDTH as f32, 1.35, CAR_LENGTH as f32).moved(0.0, 0.675, 0.0));
    let ghosts = (0..MAX_GHOSTS)
        .map(|_| {
            let node = scene.add(root, Node::group().hidden());
            let mut material = Material::standard(hex(0x64b4ff)).glow(hex(0x1a4a80) * 0.6).clear(0.45).metal(0.0);
            material.writes_depth = Some(false);
            let body = scene.material(material);
            scene.add(node, Node::mesh(box_, body));
            let mut material = Material::basic(white).clear(1.0);
            material.tests_depth = false;
            material.fogged = false;
            let label = sprites(scene, node, material);
            scene[label.node].visible = false;
            scene[label.all].0 =
                vec![gl::Instance::new(gl::place(vec3(0.0, 2.3, 0.0), gl::Quat::IDENTITY, vec3(3.4, 0.85, 1.0)))];
            Ghost { node, body, label, name: String::new() }
        })
        .collect();

    Parts {
        root,
        rig,
        sky,
        sun,
        stars,
        ground,
        road,
        rail,
        rails,
        neons,
        arches,
        posts,
        lamp_poles,
        lamp_heads,
        lamp_glows,
        buildings,
        hemi,
        key,
        headlights,
        impact,
        cones,
        barriers,
        debris,
        bodies,
        cabins,
        tails,
        signals,
        glows,
        slicks,
        pads,
        beams,
        orbs,
        sparks,
        rain,
        streaks,
        windshield,
        wheel,
        hood,
        boss,
        ghosts,
        rain_seeds,
        streak_seeds,
    }
}

/// The cabin around the driver, proportioned from the eye: the bonnet just under the horizon, the doors' tops below it,
/// and no rear glass, so that looking over a shoulder works.
fn cockpit(scene: &mut Scene, rig: Id<Node>) -> (Id<Material>, Id<Material>, Id<Node>, Id<Node>) {
    const ROOF: f32 = 1.62;
    const SILL: f32 = 0.94;
    // A little glow keeps the cabin from being a black void on the unlit night level.
    let shell =
        scene.material(Material::standard(hex(0x4b4b5c)).rough(0.9).metal(0.05).glow(hex(0x14141d)).side(Side::Both));
    let trim = scene.material(Material::standard(hex(0x5a5a6b)).rough(0.55).metal(0.3).glow(hex(0x17171f)));
    let mirror = scene.material(Material::standard(hex(0x8fa6c0)).rough(0.15).metal(0.9));
    let add = |scene: &mut Scene, geometry: Geometry, material: Id<Material>, at: [f32; 3], x: f32, y: f32| {
        let geometry = scene.geometry(geometry);
        scene.add(rig, Node::mesh(geometry, material).at(at[0], at[1], at[2]).turned(x, y, 0.0))
    };
    let panel = |w, h| shape::plane(w, h, 1, 1);

    add(scene, panel(2.25, 3.1), shell, [0.0, ROOF, 0.95], PI / 2.0, 0.0);
    for side in [-1.0_f32, 1.0] {
        add(scene, panel(3.2, SILL - 0.12), shell, [side * 1.08, (SILL + 0.18) / 2.0, 0.6], 0.0, side * PI / 2.0);
        add(scene, shape::cuboid(0.09, 0.07, 3.2), trim, [side * 1.08, SILL, 0.6], 0.0, 0.0);
        add(scene, shape::cuboid(0.16, 0.03, 0.03), trim, [side * 1.18, SILL + 0.12, -1.0], 0.0, 0.0);
        add(scene, shape::cuboid(0.05, 0.15, 0.26), mirror, [side * 1.3, SILL + 0.14, -1.0], 0.0, 0.0);
        let pillar = [side * 1.02, (SILL + ROOF) / 2.0 + 0.02, -1.05];
        add(scene, shape::cuboid(0.075, 0.95, 0.09), trim, pillar, 0.24, 0.0);
        add(scene, shape::cuboid(0.09, 0.7, 0.12), trim, [side * 1.02, (SILL + ROOF) / 2.0, 2.2], -0.35, 0.0);
    }
    add(scene, panel(2.2, 0.85), shell, [0.0, 0.55, 2.35], 0.0, 0.0);
    add(scene, panel(2.2, 0.8), shell, [0.0, 0.97, 1.95], -PI / 2.0, 0.0);
    add(scene, panel(2.2, 4.6), shell, [0.0, 0.18, -0.15], -PI / 2.0, 0.0);
    add(scene, shape::cuboid(2.2, 0.1, 0.18), trim, [0.0, ROOF - 0.04, -0.78], 0.0, 0.0);
    let rear_view = scene.material(Material::standard(hex(0x2a3542)).rough(0.2).metal(0.8));
    let at = [EYE_X as f32 + 0.12, ROOF - 0.14, -0.72];
    add(scene, shape::cuboid(0.42, 0.1, 0.04), rear_view, at, 0.0, 0.0);
    add(scene, shape::cuboid(2.2, 0.74, 0.78), trim, [0.0, 0.53, -1.05], 0.0, 0.0);
    let strip = scene.material(neon(0x8fe3ff));
    add(scene, shape::cuboid(2.1, 0.02, 0.05), strip, [0.0, 0.875, -0.68], 0.0, 0.0);
    let hood = scene.material(Material::standard(hex(0x00c8ff)).rough(0.32).metal(0.55));
    add(scene, shape::cuboid(1.94, 0.07, 1.15), hood, [0.0, 0.9, -1.78], -0.05, 0.0);

    // The wheel, in a group of its own: tipped back, and turned about its own axis each frame.
    let wheel = scene.add(rig, Node::group().at(EYE_X as f32, 0.72, -0.72).turned(1.1, 0.0, 0.0));
    let rim = scene.geometry(shape::torus(0.19, 0.024, 8, 24));
    scene.add(wheel, Node::mesh(rim, trim));
    let spoke = scene.geometry(shape::cuboid(0.18, 0.024, 0.02));
    for i in 0..3 {
        let angle = i as f32 * TAU / 3.0;
        let mut node = Node::mesh(spoke, trim).at(angle.cos() * 0.095, angle.sin() * 0.095, 0.0);
        node.rot = turn(0.0, 0.0, angle);
        scene.add(wheel, node);
    }
    let boss = scene.material(Material::basic(hex(0x00d5ff)).side(Side::Both));
    let disc = scene.geometry(shape::circle(0.052, 16));
    scene.add(wheel, Node::mesh(disc, boss).at(0.0, 0.0, -0.014));

    // Rain on the glass, on the car and not on the head.
    let drops = scene.texture(textures::droplets());
    let mut material = Material::basic(Vec3::ONE).map(drops).clear(0.5);
    material.writes_depth = Some(false);
    let glass = scene.material(material);
    let size = vec2(1.9, 1.1);
    let geometry = scene.geometry(shape::plane(size.x, size.y, 1, 1));
    let windshield = scene.add(rig, Node::mesh(geometry, glass).at(0.0, 1.22, -0.98).turned(0.4, 0.0, 0.0).hidden());
    (hood, boss, wheel, windshield)
}
