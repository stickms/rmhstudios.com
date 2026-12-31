//! The picture (`renderer3d.ts`) as a `gl::Scene`: the rules know only `(s, lateral, height)`, and this file is the one
//! place that turns that into a world, through `track::rail_position`. Plain data, so a test can build and move it.

use std::f64::consts::PI;

use gl::glam::Vec3;
use gl::texture::{Format, Source};
use gl::{
    Blend, Camera, Clear, Environment, Fog, Frame, Geometry, Id, Instance, Instances, Light, Material, Node, Scene,
    Shader, Side, Texture, Tone, View, hex, place, shape, turn_yxz, vec2, vec3, vec4,
};

use super::photo;
use crate::engine::game::{Feature, Mode, Run, Train};
use crate::engine::tables::{FeatureKind, Level, Scenery};
use crate::engine::track::{self, Point, Seat, rail_offset, rail_position};
use crate::engine::{MAX_PARTICLES, RAIL_SPACING, TRAIN_HEIGHT, TRAIN_LENGTH};

const BASE_VFOV: f64 = 58.0;
/// A portrait screen opens its vertical view until this much is seen across.
const MIN_HFOV: f64 = 68.0;
const NEAR: f32 = 0.12;
const FAR: f32 = 4200.0;
const FOV_PUNCH: f64 = 9.0;
const FOV_BOOST: f64 = 5.0;
const CAM_BACK: f64 = 13.5;
const CAM_HEIGHT: f64 = 5.4;
const CAM_BACK_SPEED: f64 = 6.5;
const LOOK_AHEAD: f64 = 40.0;
const CAM_POS_DAMP: f64 = 7.5;
const CAM_LOOK_DAMP: f64 = 5.0;
const CAM_ROLL_DAMP: f64 = 4.5;
const CAM_FOV_DAMP: f64 = 3.5;
const CAM_ROLL_FOLLOW: f64 = 0.16;
const CAM_ROLL_MAX: f64 = 0.42;
const CAM_LATERAL_FOLLOW: f64 = 0.62;
const SHAKE_DECAY: f64 = 3.2;
const SHAKE_AMPLITUDE: f64 = 0.75;
const HEADLIGHT: f32 = 900.0;

const CHUNK_LENGTH: f64 = 320.0;
const DECK_STEP: f64 = 4.0;
const TRACK_BEHIND: f64 = 90.0;
const DECK_MARGIN: f64 = 1.7;
const DECK_Y: f64 = -0.2;
const SKIRT_DEPTH: f64 = 1.8;
const RAIL_WIDTH: f64 = 0.26;
const RAIL_TOP: f64 = 0.02;
const SLEEPER_TILE: f64 = 3.2;

const CAR_COUNT: usize = 3;
const CAR_SPACING: f64 = TRAIN_LENGTH + 1.8;
const CAR_LENGTH: f64 = TRAIN_LENGTH * 0.82;
const CAR_WIDTH: f64 = RAIL_SPACING * 0.72;
const HISTORY_SLOTS: usize = 160;
const HISTORY_STEP: f64 = 0.5;
const CRATE_CAPACITY: usize = 12;

const FEATURE_CAP: usize = 128;
const FEATURE_CAP_SMALL: usize = 48;
const PROP_BLOCK_CAP: usize = 220;
const PROP_TALL_CAP: usize = 160;
const PROP_GLOW_CAP: usize = 160;
const PROP_ARCH_CAP: usize = 96;
const SCENERY_RANGE: f64 = 420.0;
const SCENERY_BEHIND: f64 = 90.0;
/// A long feature is cut so that it bends with the track.
const FEATURE_SEGMENT: f64 = 9.0;

const RAIN_COUNT: usize = 700;
const RAIN_RADIUS: f64 = 22.0;
const RAIN_TOP: f64 = 18.0;
const STREAK_COUNT: usize = 96;
const STAR_COUNT: usize = 700;

/// A 0 to 1 hash, so a place always dresses itself the same.
fn hash01(n: f64) -> f64 {
    let x = (n * 127.1 + 311.7).sin() * 43758.5453;
    x - x.floor()
}

fn damp(rate: f64, dt: f64) -> f64 {
    1.0 - (-rate * dt).exp()
}

fn v3(x: f64, y: f64, z: f64) -> Vec3 {
    vec3(x as f32, y as f32, z as f32)
}

fn rgb(text: &str) -> u32 {
    text.strip_prefix('#').and_then(|digits| u32::from_str_radix(digits, 16).ok()).unwrap_or(0xff_ff_ff)
}

fn colour(text: &str) -> Vec3 {
    hex(rgb(text))
}

fn bytes(colour: u32) -> [f64; 3] {
    [16, 8, 0].map(|shift| f64::from((colour >> shift) & 255))
}

/// A picture made of numbers: `at(x, y)` with y from the top, as a canvas is painted.
fn painted(width: u32, height: u32, at: impl Fn(f64, f64) -> [f64; 4]) -> Texture {
    let mut data = Vec::with_capacity((width * height * 4) as usize);
    for row in (0..height).rev() {
        for x in 0..width {
            let pixel = at(f64::from(x) + 0.5, f64::from(row) + 0.5);
            data.extend(pixel.map(|c| c.round().clamp(0.0, 255.0) as u8));
        }
    }
    let mut texture = Texture::new(Source::Pixels { width, height, format: Format::Rgba8, data });
    texture.flip = false;
    texture
}

/// A canvas gradient: `stops` of (place, rgb, alpha) in order.
fn gradient(stops: &[(f64, [f64; 3], f64)], at: f64) -> [f64; 4] {
    let mut before = stops.first().copied().unwrap_or((0.0, [0.0; 3], 0.0));
    for &(to, color, alpha) in stops {
        if at <= to {
            let (from, was, had) = before;
            let k = if to > from { ((at - from) / (to - from)).clamp(0.0, 1.0) } else { 1.0 };
            let mix = |a: f64, b: f64| a + (b - a) * k;
            return [mix(was[0], color[0]), mix(was[1], color[1]), mix(was[2], color[2]), mix(had, alpha) * 255.0];
        }
        before = (to, color, alpha);
    }
    let (_, c, a) = before;
    [c[0], c[1], c[2], a * 255.0]
}

fn solid(colour: u32) -> [f64; 4] {
    let [r, g, b] = bytes(colour);
    [r, g, b, 255.0]
}

fn sleepers() -> Texture {
    let mut texture = painted(64, 64, |_, y| {
        let row = y % 32.0;
        solid(if row < 13.0 {
            0x3b3d4d
        } else if row < 15.0 {
            0x1e1f28
        } else {
            0x2a2b36
        })
    });
    texture.wrap = (gl::texture::Wrap::Clamp, gl::texture::Wrap::Repeat);
    texture
}

fn stripes(base: u32) -> Texture {
    painted(64, 16, move |x, _| solid(if x % 16.0 < 8.0 { 0xf2f2f2 } else { base }))
}

fn dots() -> Texture {
    painted(32, 32, |x, y| solid(if (x - 16.0).hypot(y - 16.0) <= 7.0 { 0xf2f2f2 } else { 0x6b4a78 }))
}

fn halo() -> Texture {
    let white = [255.0; 3];
    painted(64, 64, move |x, y| {
        gradient(&[(0.0, white, 1.0), (0.35, white, 0.55), (1.0, white, 0.0)], (x - 32.0).hypot(y - 32.0) / 32.0)
    })
}

/// Bright at the edges, clear in the middle.
fn vignette() -> Texture {
    let white = [255.0; 3];
    painted(128, 128, move |x, y| {
        let at = ((x - 64.0).hypot(y - 64.0) - 10.0) / 54.0;
        gradient(&[(0.0, white, 0.0), (0.62, white, 0.06), (1.0, white, 0.85)], at.clamp(0.0, 1.0))
    })
}

fn clouds() -> Texture {
    let puffs: Vec<(f64, f64, f64)> = (0..90)
        .map(f64::from)
        .map(|i| (hash01(i * 1.7) * 128.0, hash01(i * 3.3) * 128.0, 6.0 + hash01(i * 5.9) * 18.0))
        .collect();
    painted(128, 128, move |x, y| {
        let mut at = bytes(0x0b1226);
        for &(px, py, r) in &puffs {
            let far = (x - px).hypot(y - py);
            if far >= r {
                continue;
            }
            let alpha = 0.32 * (1.0 - far / r);
            for (c, over) in at.iter_mut().zip([120.0, 150.0, 220.0]) {
                *c += (over - *c) * alpha;
            }
        }
        [at[0], at[1], at[2], 255.0]
    })
    .repeat()
}

/// The level's own sky, as what shiny things mirror.
fn surroundings(level: &Level) -> Texture {
    let v = &level.visuals;
    let stops = [(0.0, &v.sky_top), (0.44, &v.horizon), (0.54, &v.fog_color), (1.0, &v.structure_color)]
        .map(|(at, text)| (at, bytes(rgb(text)), 1.0));
    let accent = bytes(rgb(&v.accent));
    painted(128, 64, move |_, y| {
        let mut pixel = gradient(&stops, y / 64.0);
        if (30.0..33.0).contains(&y) {
            for (c, over) in pixel.iter_mut().zip(accent) {
                *c += (over - *c) * 0.55;
            }
        }
        pixel
    })
}

/// A unit ramp: flat at -z, one metre high at +z, every face flat.
fn wedge() -> Geometry {
    let a = [-0.5, 0.0, -0.5];
    let b = [0.5, 0.0, -0.5];
    let e = [-0.5, 0.0, 0.5];
    let f = [0.5, 0.0, 0.5];
    let d = [-0.5, 1.0, 0.5];
    let c = [0.5, 1.0, 0.5];
    let corners: [[f32; 3]; 24] = [a, b, c, a, c, d, f, e, d, f, d, c, a, e, f, a, f, b, a, d, e, b, c, f];
    let mut out = Geometry::new(corners.iter().map(|p| Vec3::from_array(*p)).collect(), vec![], vec![], vec![]);
    out.compute_normals();
    out
}

/// A shape standing on its place instead of around it.
fn standing(w: f32, h: f32, d: f32) -> Geometry {
    shape::cuboid(w, h, d).moved(0.0, h / 2.0, 0.0)
}

/// A mesh drawn many times over, and what has been put of it this frame.
struct Many {
    instances: Id<Instances>,
    material: Id<Material>,
    cap: usize,
    now: Vec<Instance>,
}

impl Many {
    fn new(scene: &mut Scene, parent: Id<Node>, geometry: Geometry, material: Material, cap: usize) -> Self {
        let geometry = scene.geometry(geometry);
        let material = scene.material(material);
        let instances = scene.instances(Instances::default());
        scene.add(parent, Node::many(geometry, material, instances));
        Self { instances, material, cap, now: Vec::new() }
    }

    fn put(&mut self, matrix: gl::Mat4, tint: Vec3) {
        if self.now.len() < self.cap {
            self.now.push(Instance::new(matrix).tinted(tint));
        }
    }

    fn full(&self) -> bool {
        self.now.len() >= self.cap
    }

    fn commit(&mut self, scene: &mut Scene) {
        let all = &mut scene[self.instances].0;
        if all.is_empty() && self.now.is_empty() {
            return;
        }
        std::mem::swap(all, &mut self.now);
        self.now.clear();
    }
}

/// An instance turned as `dummy.rotation` with the order `YXZ`.
fn at(seat: Seat, pitch: f64, yaw: f64, roll: f64, scale: (f64, f64, f64)) -> gl::Mat4 {
    place(v3(seat.x, seat.y, seat.z), turn_yxz(pitch as f32, yaw as f32, roll as f32), v3(scale.0, scale.1, scale.2))
}

struct Chunk {
    group: Id<Node>,
    geometries: [Id<Geometry>; 4],
    from: f64,
    to: f64,
}

/// What a picture is asked to be.
pub struct Look<'a> {
    pub run: &'a Run,
    /// The train between two steps.
    pub train: Train,
    /// Seconds since the last picture.
    pub dt: f64,
    /// Width by height.
    pub aspect: f64,
    pub reduced: bool,
    pub calm: bool,
    pub color_safe: bool,
    pub photo: Option<photo::Camera>,
}

pub struct World {
    pub scene: Scene,
    root: Id<Node>,

    sky_group: Id<Node>,
    sky: Id<Node>,
    sky_material: Id<Material>,
    stars: Id<Node>,
    ground: Id<Node>,
    ground_material: Id<Material>,
    cloud: Id<Texture>,
    env: Id<Texture>,
    hemi: Id<Node>,
    key: Id<Node>,
    crash: Id<Node>,

    track_group: Id<Node>,
    chunks: Vec<Chunk>,
    deck: Id<Material>,
    skirt: Id<Material>,
    rail: Id<Material>,
    edge: Id<Material>,

    block: Many,
    tall: Many,
    glow: Many,
    arch: Many,

    barrier: Many,
    ceiling: Many,
    grind: Many,
    kicker: Many,
    charm: Many,
    boostpad: Many,
    checkpoint: Many,
    freight: Many,
    lamp: Many,
    safe_maps: [Id<Texture>; 2],

    lead: Id<Node>,
    cone: Id<Node>,
    headlight: Id<Node>,
    decks: Many,
    frames: Many,
    bogies: Many,
    crates: Many,

    sparks: Id<Node>,
    spark_geometry: Id<Geometry>,
    rain_group: Id<Node>,
    rain: Id<Node>,
    rain_geometry: Id<Geometry>,
    rain_material: Id<Material>,
    rain_drops: Vec<[f64; 3]>,
    streaks: Id<Node>,
    streak_geometry: Id<Geometry>,
    streak_material: Id<Material>,
    streak_lines: Vec<[f64; 4]>,
    wash: Id<Node>,
    wash_material: Id<Material>,

    level: u8,
    points: Vec<Point>,
    total: f64,
    rails: u32,
    half: f64,

    history: [(f64, f64, f64); HISTORY_SLOTS],
    history_count: usize,
    history_head: usize,
    anchor: f64,

    cam_pos: Vec3,
    cam_look: Vec3,
    camera: Camera,
    was_at: Vec3,
    cam_roll: f64,
    fov: f64,
    shake: f64,
    immune: f64,
    placed: bool,
    photo_base: Option<Camera>,
    bloom: f64,
    time: f64,
}

/// Points that keep their size in the world, as `PointsMaterial` with `sizeAttenuation`.
fn dust(scene: &mut Scene, size: f32) -> Material {
    let shader = scene.shader(Shader {
        vertex_head: "uniform float uSize;".into(),
        vertex_world: "gl_PointSize = uSize * uScreen.y * 0.5 / max(-(uView * vec4(vWorld, 1.0)).z, 0.001);".into(),
        ..Shader::default()
    });
    Material::basic(Vec3::ONE).shader(shader).set("uSize", size)
}

fn unfogged(mut material: Material) -> Material {
    material.fogged = false;
    material
}

fn untoned(mut material: Material) -> Material {
    material.toned = false;
    material
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

impl World {
    #[allow(clippy::too_many_lines)]
    pub fn new() -> Self {
        let mut scene = Scene::new();
        let root = scene.add(None, Node::group());
        let hidden = |node: Node| node.hidden();

        // The sky: a gradient dome that meets the fog at the horizon, glued to the eye.
        let sky_group = scene.add(root, Node::group());
        let shader = scene.shader(Shader {
            fragment_head: "uniform vec3 uTop, uHorizon, uBottom;".into(),
            color: "float h = normalize(vWorld - uEye).y;
                vec3 sky = mix(uHorizon, uTop, smoothstep(0.0, 0.85, h));
                base = vec4(mix(uBottom, sky, smoothstep(-0.16, 0.05, h)), 1.0);"
                .into(),
            ..Shader::default()
        });
        let sky_material =
            scene.material(unfogged(Material::basic(Vec3::ONE)).side(Side::Back).depth(false).shader(shader));
        let dome = scene.geometry(shape::sphere(3000.0, 24, 16));
        let sky = scene.add(sky_group, Node::mesh(dome, sky_material).order(-2).always());

        let stars: Vec<Vec3> = (0..STAR_COUNT)
            .map(|i| i as f64)
            .map(|i| {
                let theta = hash01(i * 1.3) * PI * 2.0;
                let phi = (hash01(i * 2.7) * 0.9 + 0.05).acos();
                let r = 2400.0;
                v3(r * phi.sin() * theta.cos(), r * phi.cos(), r * phi.sin() * theta.sin())
            })
            .collect();
        let stars = scene.geometry(Geometry::points(stars));
        let twinkle = dust(&mut scene, 8.0);
        let twinkle = scene.material(Material { color: hex(0xdf_e8_ff), ..unfogged(twinkle) }.clear(0.85));
        let stars = scene.add(sky_group, hidden(Node::mesh(stars, twinkle)).order(-1).always());

        // One plane for water, ground or the cloud deck, under the eye.
        let cloud = scene.texture(clouds());
        let ground_material = scene.material(Material::standard(hex(0x0b_10_20)).rough(0.4).metal(0.5));
        let flat = scene.geometry(shape::plane(6000.0, 6000.0, 1, 1).turned(-std::f32::consts::FRAC_PI_2, 0.0, 0.0));
        let ground = scene.add(root, Node::mesh(flat, ground_material).always());

        let env = scene.texture(surroundings(crate::engine::first_level()));
        let hemi = scene.add(root, Node::light(Light::Sky { sky: Vec3::ONE, ground: hex(0x1a_1a_26) }));
        let key = scene.add(root, Node::light(Light::sun(Vec3::ONE)).at(-0.5, 1.0, 0.4));
        let crash = scene.add(root, Node::light(Light::lamp(Vec3::ZERO, 60.0)));

        let track_group = scene.add(root, Node::group());
        let sleeper = scene.texture(sleepers());
        let deck = scene.material(Material::standard(Vec3::ONE).map(sleeper).rough(0.85).metal(0.08));
        let skirt = scene.material(Material::standard(hex(0x2a_2f_42)).rough(0.9).metal(0.15).side(Side::Both));
        let rail = scene.material(Material::standard(hex(0xb9_c0_cf)).rough(0.32).metal(0.85));
        let edge = scene.material(untoned(Material::basic(hex(0x8f_d7_ff))).side(Side::Both));

        let scenery = scene.add(root, Node::group());
        let glow_map = scene.texture(halo());
        let block = Many::new(
            &mut scene,
            scenery,
            standing(1.0, 1.0, 1.0),
            Material::standard(Vec3::ONE).rough(0.82).metal(0.12),
            PROP_BLOCK_CAP,
        );
        let tall = Many::new(
            &mut scene,
            scenery,
            standing(1.0, 1.0, 1.0),
            Material::standard(hex(0x23_28_39)).rough(0.9).metal(0.1),
            PROP_TALL_CAP,
        );
        let shine = untoned(Material::basic(Vec3::ONE).map(glow_map))
            .clear(0.9)
            .blend(Blend::Add)
            .side(Side::Both)
            .depth(false);
        let glow = Many::new(&mut scene, scenery, shape::plane(1.0, 1.0, 1, 1), shine, PROP_GLOW_CAP);
        let arch = Many::new(
            &mut scene,
            scenery,
            shape::torus_part(1.0, 0.08, 6, 22, std::f32::consts::PI),
            Material::standard(hex(0x2b_31_45)).rough(0.85).metal(0.2),
            PROP_ARCH_CAP,
        );

        let features = scene.add(root, Node::group());
        let stripe_map = scene.texture(stripes(0xc6_2b_4a));
        let lit = |map| untoned(Material::basic(map));
        let barrier = Many::new(
            &mut scene,
            features,
            standing(1.0, 1.0, 1.0),
            Material::standard(Vec3::ONE).map(stripe_map).glow(hex(0xff_33_55) * 0.7).rough(0.7),
            FEATURE_CAP,
        );
        let ceiling = Many::new(
            &mut scene,
            features,
            shape::cuboid(1.0, 1.0, 1.0),
            Material::standard(hex(0x30_36_4c)).rough(0.9).metal(0.2),
            FEATURE_CAP,
        );
        let grind = Many::new(&mut scene, features, standing(1.0, 1.0, 1.0), lit(hex(0x7c_f6_d0)), FEATURE_CAP);
        let kicker = Many::new(
            &mut scene,
            features,
            wedge(),
            Material::standard(hex(0x39_40_5c)).glow(hex(0x2b_6c_ff) * 0.5).rough(0.6).flat(),
            FEATURE_CAP_SMALL,
        );
        let charm = Many::new(&mut scene, features, shape::octahedron(0.5, 0), lit(hex(0xff_d3_5c)), FEATURE_CAP_SMALL);
        let boostpad = Many::new(
            &mut scene,
            features,
            shape::plane(1.0, 1.0, 1, 1).turned(-std::f32::consts::FRAC_PI_2, 0.0, 0.0),
            lit(hex(0x4f_e6_a8)).clear(0.85).depth(false),
            FEATURE_CAP,
        );
        let checkpoint = Many::new(
            &mut scene,
            features,
            shape::torus_part(1.0, 0.07, 6, 26, std::f32::consts::PI),
            lit(hex(0x6f_f0_e0)),
            FEATURE_CAP_SMALL,
        );
        let freight = Many::new(
            &mut scene,
            features,
            standing(1.0, 1.0, 1.0),
            Material::standard(hex(0x4a_33_50)).glow(hex(0x22_0a_1a)).rough(0.65).metal(0.35),
            FEATURE_CAP,
        );
        let beam = untoned(Material::basic(hex(0xff_f0_c0)).map(glow_map))
            .clear(1.0)
            .blend(Blend::Add)
            .side(Side::Both)
            .depth(false);
        let lamp = Many::new(&mut scene, features, shape::plane(1.0, 1.0, 1, 1), beam, FEATURE_CAP_SMALL);
        let safe_maps = [scene.texture(dots()), scene.texture(stripes(0x4a_52_72))];

        // The locomotive is a group, because it spins through tricks.
        let train = scene.add(root, Node::group());
        let lead = scene.add(train, Node::group());
        let shell = scene.material(Material::standard(hex(0x2f_35_50)).rough(0.5).metal(0.45).glow(hex(0x0e_11_20)));
        let glass =
            scene.material(Material::standard(hex(0x0d_15_24)).rough(0.1).metal(0.9).glow(hex(0x1b_3a_55) * 0.8));
        let (w, h, l) = (RAIL_SPACING as f32, TRAIN_HEIGHT as f32, TRAIN_LENGTH as f32);
        let body = scene.geometry(shape::cuboid(w * 0.78, h * 0.7, l * 0.94));
        scene.add(lead, Node::mesh(body, shell).at(0.0, h * 0.35 + 0.35, 0.0).always());
        let cab = scene.geometry(shape::cuboid(w * 0.66, h * 0.42, l * 0.3));
        scene.add(lead, Node::mesh(cab, glass).at(0.0, h * 0.86, -l * 0.18).always());
        let nose = scene.geometry(shape::cuboid(w * 0.6, h * 0.42, l * 0.18));
        scene.add(lead, Node::mesh(nose, shell).at(0.0, h * 0.3, l * 0.5).always());
        // The beam: apex at the lamp, its mouth a unit ahead.
        let cone = scene.geometry(
            shape::cylinder_part(0.0, 1.0, 1.0, 16, 1, true, 0.0, std::f32::consts::TAU)
                .turned(-std::f32::consts::FRAC_PI_2, 0.0, 0.0)
                .moved(0.0, 0.0, 0.5),
        );
        let haze = scene.material(
            untoned(Material::basic(hex(0xff_f0_c8))).clear(0.09).blend(Blend::Add).side(Side::Both).depth(false),
        );
        let cone = scene.add(lead, Node::mesh(cone, haze).at(0.0, 1.5, l * 0.5).scaled(4.5, 3.4, 46.0).always());
        let headlight = scene.add(
            lead,
            Node::light(Light::Spot {
                color: hex(0xff_f3_d6) * HEADLIGHT,
                target: Vec3::Z,
                distance: 190.0,
                decay: 1.5,
                angle: 0.4,
                penumbra: 0.65,
                shadow: None,
            })
            .at(0.0, 1.6, l * 0.45),
        );
        let paint = |colour: u32, rough, metal| Material::standard(hex(colour)).rough(rough).metal(metal);
        let decks = Many::new(&mut scene, train, standing(1.0, 1.0, 1.0), paint(0x27_2c_40, 0.7, 0.35), CAR_COUNT);
        let frames = Many::new(&mut scene, train, standing(1.0, 1.0, 1.0), paint(0x1a_1e_2c, 0.85, 0.2), CAR_COUNT);
        let bogies = Many::new(
            &mut scene,
            train,
            shape::cuboid(1.0, 1.0, 1.0).moved(0.0, -0.2, 0.0),
            paint(0x14_16_1f, 0.9, 0.3),
            CAR_COUNT * 2 + 2,
        );
        let crates = Many::new(
            &mut scene,
            train,
            standing(1.15, 1.05, 1.5),
            paint(0xb0_8a_52, 0.85, 0.05).glow(hex(0x26_1a_0c)),
            CRATE_CAPACITY,
        );

        let spark_geometry = scene.geometry(Geometry::points(Vec::new()).lively());
        let ember = dust(&mut scene, 0.28);
        let ember = scene.material(untoned(ember).vertex_colors().clear(1.0).blend(Blend::Add).depth(false));
        let sparks = scene.add(root, hidden(Node::mesh(spark_geometry, ember)).always());

        // Rain as short lines: cheaper and more legible than points.
        let rain_drops: Vec<[f64; 3]> = (0..RAIN_COUNT)
            .map(|i| i as f64)
            .map(|i| {
                let angle = hash01(i * 1.87) * PI * 2.0;
                let radius = hash01(i * 3.11) * RAIN_RADIUS;
                [angle.cos() * radius, hash01(i * 5.23) * RAIN_TOP, angle.sin() * radius]
            })
            .collect();
        let rain_group = scene.add(root, Node::group());
        let rain_geometry = scene.geometry(Geometry::lines(Vec::new()).lively());
        let rain_material = scene.material(untoned(Material::basic(hex(0xd7_e6_ff))).clear(0.5));
        let rain = scene.add(rain_group, hidden(Node::mesh(rain_geometry, rain_material)).always());

        // Speed lines and the boost wash stand before the eye.
        let streak_lines: Vec<[f64; 4]> = (0..STREAK_COUNT)
            .map(|i| i as f64)
            .map(|i| {
                let (far, around) = (hash01(i * 7.3), hash01(i * 11.9));
                let angle = around * PI * 2.0;
                let radius = 2.2 + far * 10.0;
                [angle.cos() * radius, angle.sin() * radius * 0.6, -hash01(i * 13.7) * 90.0, 5.0]
            })
            .collect();
        let streak_geometry = scene.geometry(Geometry::lines(Vec::new()).lively());
        let streak_material =
            scene.material(untoned(Material::basic(Vec3::ONE)).clear(0.3).blend(Blend::Add).depth(false));
        let streaks = scene.add(root, hidden(Node::mesh(streak_geometry, streak_material)).always());

        let edge_map = scene.texture(vignette());
        let mut wash =
            unfogged(untoned(Material::basic(Vec3::ONE).map(edge_map))).clear(0.0).blend(Blend::Add).depth(false);
        wash.tests_depth = false;
        let wash_material = scene.material(wash);
        let quad = scene.geometry(shape::plane(1.0, 1.0, 1, 1));
        let wash = scene.add(root, hidden(Node::mesh(quad, wash_material)).order(10).always());

        Self {
            scene,
            root,
            sky_group,
            sky,
            sky_material,
            stars,
            ground,
            ground_material,
            cloud,
            env,
            hemi,
            key,
            crash,
            track_group,
            chunks: Vec::new(),
            deck,
            skirt,
            rail,
            edge,
            block,
            tall,
            glow,
            arch,
            barrier,
            ceiling,
            grind,
            kicker,
            charm,
            boostpad,
            checkpoint,
            freight,
            lamp,
            safe_maps,
            lead,
            cone,
            headlight,
            decks,
            frames,
            bogies,
            crates,
            sparks,
            spark_geometry,
            rain_group,
            rain,
            rain_geometry,
            rain_material,
            rain_drops,
            streaks,
            streak_geometry,
            streak_material,
            streak_lines,
            wash,
            wash_material,
            level: 0,
            points: Vec::new(),
            total: 0.0,
            rails: 3,
            half: RAIL_SPACING,
            history: [(0.0, 0.0, 0.0); HISTORY_SLOTS],
            history_count: 0,
            history_head: 0,
            anchor: 0.0,
            cam_pos: Vec3::ZERO,
            cam_look: Vec3::ZERO,
            camera: Camera::new(BASE_VFOV as f32, NEAR, FAR),
            was_at: Vec3::ZERO,
            cam_roll: 0.0,
            fov: BASE_VFOV,
            shake: 0.0,
            immune: 0.0,
            placed: false,
            photo_base: None,
            bloom: 0.6,
            time: 0.0,
        }
    }

    /// Dresses the scene for a line and builds its railbed.
    pub fn set_level(&mut self, level: &'static Level) {
        self.level = level.id;
        self.rails = level.rails.max(1);
        self.half = rail_offset(self.rails - 1, self.rails, RAIL_SPACING) + DECK_MARGIN;
        self.points = track::bake(level);
        self.total = self.points.last().map_or(0.0, |point| point.s);

        let v = &level.visuals;
        let scene = &mut self.scene;
        let sky = &mut scene[self.sky_material].uniforms;
        sky.set("uTop", colour(&v.sky_top));
        sky.set("uHorizon", colour(&v.horizon));
        sky.set("uBottom", colour(&v.sky_bottom));
        scene[self.hemi].what = gl::What::Light(Light::Sky {
            sky: colour(&v.sky_top) * v.ambient as f32,
            ground: colour(&v.structure_color) * v.ambient as f32,
        });
        scene[self.key].what = gl::What::Light(Light::sun(colour(&v.key_color) * v.key_light as f32));
        // A tunnel is its own horizon.
        let enclosed = v.scenery == Scenery::Tunnel;
        scene[self.stars].visible = v.stars && !enclosed;
        scene[self.sky].visible = !enclosed;
        scene[self.ground].visible = !enclosed;

        let neon = v.neon as f32;
        let wet = v.wetness as f32;
        let deck = &mut scene[self.deck];
        (deck.color, deck.roughness, deck.metalness) = (colour(&v.sleeper_color), 1.0 - wet * 0.82, 0.06 + wet * 0.6);
        scene[self.skirt].color = colour(&v.structure_color);
        let rail = &mut scene[self.rail];
        (rail.color, rail.roughness) = (colour(&v.rail_color), 0.34 - wet * 0.22);
        scene[self.edge].color = colour(&v.accent) * neon;
        scene[self.tall.material].color = colour(&v.structure_color);
        scene[self.arch.material].color = colour(&v.structure_color);
        scene[self.ceiling.material].color = colour(&v.structure_color);
        scene[self.grind.material].color = colour(&v.accent2) * neon;
        scene[self.checkpoint.material].color = colour(&v.accent2) * neon;
        scene[self.boostpad.material].color = colour(&v.accent) * (neon * 0.9);
        scene[self.glow.material].opacity = (0.35 + neon * 0.4).clamp(0.2, 1.0);

        // Water and cloud mirror; solid ground does not.
        let mirrors = matches!(v.scenery, Scenery::Viaduct | Scenery::Harbor);
        let ground = &mut scene[self.ground_material];
        ground.color = colour(&v.fog_color);
        ground.roughness = if mirrors { 0.08 + (1.0 - wet) * 0.2 } else { 0.9 };
        ground.metalness = if mirrors { 0.9 } else { 0.05 };
        ground.map = (v.scenery == Scenery::Skybridge).then_some(self.cloud);

        scene[self.rain].visible = v.rain > 0.0;
        scene[self.rain_material].opacity = 0.25 + v.rain as f32 * 0.4;
        scene[self.env] = surroundings(level);
        self.rebuild_track(level);

        (self.history_count, self.history_head) = (0, 0);
        (self.placed, self.shake, self.immune) = (false, 0.0, 0.0);
        self.photo_base = None;
    }

    // ── The railbed ─────────────────────────────────────────────────────────

    fn corner(&self, s: f64, lateral: f64, height: f64) -> Vec3 {
        let w = rail_position(&self.points, s, lateral, height);
        v3(w.x, w.y, w.z)
    }

    fn rebuild_track(&mut self, level: &'static Level) {
        for chunk in std::mem::take(&mut self.chunks) {
            self.scene.remove(chunk.group);
            for geometry in chunk.geometries {
                self.scene.drop_geometry(geometry);
            }
        }
        if self.points.len() < 2 {
            return;
        }
        let gaps: Vec<_> = level.features.0.iter().filter(|f| f.kind == FeatureKind::Gap).collect();
        let rails = self.rails;
        let half = self.half;
        // A column of deck for each rail, so a gap on one takes only that strip.
        let mut bounds = vec![-half];
        bounds.extend((1..rails).map(|r| rail_offset(r - 1, rails, RAIL_SPACING) + RAIL_SPACING / 2.0));
        bounds.push(half);
        let gap_at = |s: f64, rail: u32| {
            gaps.iter().any(|g| s >= g.s && s <= g.s + g.length && (g.rails.is_empty() || g.rails.contains(&rail)))
        };

        let chunks = (self.total / CHUNK_LENGTH).ceil().max(1.0) as u32;
        for c in 0..chunks {
            let from = f64::from(c) * CHUNK_LENGTH;
            let to = self.total.min(from + CHUNK_LENGTH);
            if to - from < DECK_STEP {
                continue;
            }
            let rows = (((to - from) / DECK_STEP + 0.5).floor() as u32 + 1).max(2);
            let row = |r: u32| from + (to - from) * f64::from(r) / f64::from(rows - 1);
            let middle = |r: u32| from + (to - from) * (f64::from(r) + 0.5) / f64::from(rows - 1);
            let mut parts: [Geometry; 4] = Default::default();
            let [deck, skirt, rail_bars, edges] = &mut parts;

            let cols = bounds.len() as u32;
            for r in 0..rows {
                for (k, &lateral) in bounds.iter().enumerate() {
                    deck.positions.push(self.corner(row(r), lateral, DECK_Y));
                    deck.uvs.push(vec2(k as f32 / (cols - 1) as f32, (row(r) / SLEEPER_TILE) as f32));
                }
                for lateral in [-half, half] {
                    skirt.positions.push(self.corner(row(r), lateral, DECK_Y));
                    skirt.positions.push(self.corner(row(r), lateral, DECK_Y - SKIRT_DEPTH));
                }
                for rail in 0..rails {
                    let lat = rail_offset(rail, rails, RAIL_SPACING);
                    for (side, height) in [(-1.0, DECK_Y), (-1.0, RAIL_TOP), (1.0, RAIL_TOP), (1.0, DECK_Y)] {
                        rail_bars.positions.push(self.corner(row(r), lat + side * RAIL_WIDTH / 2.0, height));
                    }
                }
                for sign in [-1.0, 1.0] {
                    edges.positions.push(self.corner(row(r), sign * half, DECK_Y + 0.04));
                    edges.positions.push(self.corner(row(r), sign * (half - 0.22), DECK_Y + 0.04));
                }
            }
            for r in 0..rows - 1 {
                let s = middle(r);
                for k in 0..cols - 1 {
                    if !gap_at(s, k) {
                        let a = r * cols + k;
                        let (b, c, d) = (a + 1, a + cols, a + cols + 1);
                        deck.index.extend([a, c, b, b, c, d]);
                    }
                }
                let base = r * 4;
                if !gap_at(s, 0) {
                    skirt.index.extend([base, base + 1, base + 4, base + 1, base + 5, base + 4]);
                    edges.index.extend([base, base + 4, base + 1, base + 1, base + 4, base + 5]);
                }
                if !gap_at(s, rails - 1) {
                    skirt.index.extend([base + 2, base + 6, base + 3, base + 3, base + 6, base + 7]);
                    edges.index.extend([base + 2, base + 3, base + 6, base + 3, base + 7, base + 6]);
                }
                for rail in 0..rails {
                    if gap_at(s, rail) {
                        continue;
                    }
                    // Three faces: left, head, right.
                    let a = r * rails * 4 + rail * 4;
                    let b = a + rails * 4;
                    for q in 0..3 {
                        rail_bars.index.extend([a + q, b + q, a + q + 1, a + q + 1, b + q, b + q + 1]);
                    }
                }
            }
            let group = self.scene.add(self.track_group, Node::group());
            let materials = [self.deck, self.skirt, self.rail, self.edge];
            let mut geometries = Vec::with_capacity(4);
            for (mut part, material) in parts.into_iter().zip(materials) {
                part.compute_normals();
                let geometry = self.scene.geometry(part);
                self.scene.add(group, Node::mesh(geometry, material));
                geometries.push(geometry);
            }
            if let Ok(geometries) = geometries.try_into() {
                self.chunks.push(Chunk { group, geometries, from, to });
            }
        }
    }

    // ── A picture ───────────────────────────────────────────────────────────

    /// Moves everything to where the run says, and gives the picture to draw.
    pub fn frame(&mut self, look: &Look<'_>) -> Frame {
        let level = look.run.level;
        if level.id != self.level {
            self.set_level(level);
        }
        self.time += look.dt;
        self.history(&look.train);
        self.chase(look);
        let eye = self.camera(look);
        self.track(look.train.s, level.visuals.fog_far);
        self.scenery(look.train.s, level, eye.at);
        self.features(look.run, look.train.s);
        self.consist(look);
        self.sparks(look.run);
        self.weather(look, &eye);
        self.lighting(look);
        self.safe(look.color_safe);

        let v = &level.visuals;
        let fog = colour(&v.fog_color);
        let view = View::new(self.root, eye)
            .clear(Clear::Color(fog))
            .fog(Fog::Linear { color: fog, near: v.fog_near as f32, far: v.fog_far as f32 })
            .environment(Environment::Round(self.env), 1.0);
        Frame::of(view).tone(Tone::Aces, 1.1).bloom(self.bloom as f32, 0.75, 0.82)
    }

    fn history(&mut self, train: &Train) {
        if self.history_count > 0 {
            let last = (self.history_head + HISTORY_SLOTS - 1) % HISTORY_SLOTS;
            if let Some(slot) = self.history.get_mut(last)
                && train.s - slot.0 < HISTORY_STEP
            {
                (slot.1, slot.2) = (train.lateral, train.height);
                return;
            }
        }
        if let Some(slot) = self.history.get_mut(self.history_head) {
            *slot = (train.s, train.lateral, train.height);
        }
        self.history_head = (self.history_head + 1) % HISTORY_SLOTS;
        self.history_count = (self.history_count + 1).min(HISTORY_SLOTS);
    }

    /// `(s, lateral, height)` the lead car had nearest to `s`.
    fn then(&self, s: f64) -> Option<(f64, f64, f64)> {
        let mut best = None;
        let mut near = f64::INFINITY;
        for n in 0..self.history_count {
            let slot = *self.history.get((self.history_head + HISTORY_SLOTS * 2 - 1 - n) % HISTORY_SLOTS)?;
            let away = (slot.0 - s).abs();
            if away < near {
                near = away;
                best = Some(slot);
            } else if slot.0 < s {
                break;
            }
        }
        best
    }

    /// The vertical view for this shape of screen.
    fn base_fov(aspect: f64) -> f64 {
        let half = |degrees: f64| (degrees.to_radians() / 2.0).tan();
        let across = (2.0 * (half(BASE_VFOV) * aspect).atan()).to_degrees();
        let fov = if across < MIN_HFOV { (2.0 * (half(MIN_HFOV) / aspect).atan()).to_degrees() } else { BASE_VFOV };
        fov.clamp(40.0, 100.0)
    }

    /// The camera behind the train: every aim is eased, and the lag is the weight.
    fn chase(&mut self, look: &Look<'_>) {
        let level = look.run.level;
        let train = &look.train;
        let dt = look.dt;
        let first = !self.placed;
        let motion = if look.reduced { 0.12 } else { 1.0 };
        let speed = (train.speed / level.max_speed.max(1.0)).clamp(0.0, 1.25);
        let back = CAM_BACK + speed * CAM_BACK_SPEED * motion;
        let seat = rail_position(
            &self.points,
            train.s - back,
            train.lateral * CAM_LATERAL_FOLLOW,
            CAM_HEIGHT + train.height * 0.5,
        );
        let ahead = rail_position(
            &self.points,
            (train.s + LOOK_AHEAD).min(self.total),
            train.lateral * 0.4,
            1.6 + train.height * 0.7,
        );
        let target = v3(seat.x, seat.y, seat.z);
        let aim = v3(ahead.x, ahead.y, ahead.z);
        if first {
            (self.cam_pos, self.cam_look, self.placed) = (target, aim, true);
        } else {
            self.cam_pos = self.cam_pos.lerp(target, damp(CAM_POS_DAMP, dt) as f32);
            self.cam_look = self.cam_look.lerp(aim, damp(CAM_LOOK_DAMP, dt) as f32);
        }
        if train.immune_for > self.immune + 0.01 && !look.calm {
            self.shake = 1.0;
        }
        if look.calm {
            self.shake = 0.0;
        }
        self.immune = train.immune_for;
        self.shake = (self.shake - dt * SHAKE_DECAY).max(0.0);

        self.was_at = self.camera.at;
        let mut at = self.cam_pos;
        if self.shake > 0.0 {
            let amp = self.shake * self.shake * SHAKE_AMPLITUDE * motion;
            let t = self.time;
            at += v3((t * 61.0).sin() * amp, (t * 47.0 + 1.7).sin() * amp, (t * 53.0 + 3.1).sin() * amp * 0.5);
        }
        if first {
            self.was_at = at;
        }
        self.camera.at = at;

        let roll = (seat.bank * 0.8 + train.roll * CAM_ROLL_FOLLOW).clamp(-CAM_ROLL_MAX, CAM_ROLL_MAX) * motion;
        self.cam_roll += (roll - self.cam_roll) * damp(CAM_ROLL_DAMP, dt);
        let forward = self.cam_look - at;
        if forward.length_squared() > 1e-6 {
            let up = gl::Quat::from_axis_angle(forward.normalize(), self.cam_roll as f32) * Vec3::Y;
            self.camera.aim(self.cam_look, up);
        }
        let boosting = if train.boost_time > 0.0 { 1.0 } else { 0.0 };
        let wanted = Self::base_fov(look.aspect) + (speed * FOV_PUNCH + boosting * FOV_BOOST) * motion;
        if first {
            self.fov = wanted;
        } else {
            self.fov += (wanted - self.fov) * damp(CAM_FOV_DAMP, dt);
        }
        self.camera.fov = self.fov as f32;
    }

    /// The camera the picture is taken with: the chase's own, or photo mode's offsets from the pose it froze.
    fn camera(&mut self, look: &Look<'_>) -> Camera {
        let Some(p) = look.photo else {
            self.photo_base = None;
            return self.camera;
        };
        let base = *self.photo_base.get_or_insert(self.camera);
        let mut eye = base;
        eye.at += base.rot * v3(0.0, p.rise, p.back);
        let by = |x: f64, y: f64, z: f64| gl::turn(x.to_radians() as f32, y.to_radians() as f32, z.to_radians() as f32);
        eye.rot = base.rot * by(0.0, p.yaw, 0.0) * by(p.pitch, 0.0, 0.0) * by(0.0, 0.0, p.roll);
        eye.fov = p.fov as f32;
        eye
    }

    fn track(&mut self, s: f64, fog_far: f64) {
        let far = fog_far + CHUNK_LENGTH;
        for chunk in &self.chunks {
            self.scene[chunk.group].visible = chunk.to > s - TRACK_BEHIND && chunk.from < s + far;
        }
    }

    fn stripe(points: &[Point], many: &mut Many, from: f64, to: f64, lateral: f64, y: f64, width: f64, height: f64) {
        let total = (to - from).max(0.6);
        let parts = (total / FEATURE_SEGMENT).ceil().max(1.0) as u32;
        let each = total / f64::from(parts);
        for i in 0..parts {
            if many.full() {
                break;
            }
            let w = rail_position(points, from + each * (f64::from(i) + 0.5), lateral, y);
            many.put(at(w, 0.0, w.heading, w.bank, (width, height, each * 1.04)), Vec3::ONE);
        }
    }

    fn one(points: &[Point], many: &mut Many, s: f64, lateral: f64, y: f64, scale: (f64, f64, f64)) {
        let w = rail_position(points, s, lateral, y);
        many.put(at(w, 0.0, w.heading, w.bank, scale), Vec3::ONE);
    }

    /// Everything on the track inside the fog, laid anew each picture, so that freight simply lands elsewhere.
    fn features(&mut self, run: &Run, s0: f64) {
        let far = run.level.visuals.fog_far;
        let rails = self.rails;
        let points = &self.points;
        let near = |f: &&Feature| f.s + f.length >= s0 - TRACK_BEHIND && f.s <= s0 + far;
        for f in run.features.iter().filter(near) {
            let each = (0..rails).filter(|&rail| f.covers(rail)).map(|rail| rail_offset(rail, rails, RAIL_SPACING));
            match f.kind {
                // Already a hole in the deck.
                FeatureKind::Gap => {}
                FeatureKind::Barrier => {
                    for lat in each {
                        let (w, h) = (RAIL_SPACING * 0.78, f.clearance.max(0.6));
                        Self::stripe(points, &mut self.barrier, f.s, f.s + f.length, lat, 0.0, w, h);
                    }
                }
                FeatureKind::Freight => {
                    for lat in each {
                        let h = f.clearance.max(1.2);
                        Self::stripe(points, &mut self.freight, f.s, f.s + f.length, lat, 0.0, RAIL_SPACING * 0.82, h);
                        // A lamp on the face that comes at the player.
                        let size = RAIL_SPACING * 0.7;
                        Self::one(points, &mut self.lamp, f.s, lat, h * 0.6, (size, size, 1.0));
                    }
                }
                FeatureKind::Ceiling => {
                    let y = f.clearance.max(1.5);
                    Self::stripe(points, &mut self.ceiling, f.s, f.s + f.length, 0.0, y, self.half * 2.0, 0.6);
                }
                FeatureKind::Grindrail => {
                    for lat in each {
                        Self::stripe(points, &mut self.grind, f.s, f.s + f.length, lat, 0.18, 0.24, 0.5);
                    }
                }
                FeatureKind::Kicker => {
                    for lat in each {
                        let size = (RAIL_SPACING * 0.82, 1.15, f.length.max(3.0));
                        Self::one(points, &mut self.kicker, f.s + f.length / 2.0, lat, 0.0, size);
                    }
                }
                FeatureKind::Charm => {
                    if f.consumed {
                        continue;
                    }
                    for lat in each {
                        let bob = (self.time * 2.4 + f64::from(f.id)).sin() * 0.22;
                        let w = rail_position(points, f.s + f.length / 2.0, lat, 1.7 + bob);
                        let spin = w.heading + self.time * 2.1;
                        self.charm.put(at(w, 0.0, spin, w.bank, (0.85, 0.85, 0.85)), Vec3::ONE);
                    }
                }
                FeatureKind::Boostpad => {
                    if f.consumed {
                        continue;
                    }
                    for lat in each {
                        let to = f.s + f.length.max(3.0);
                        Self::stripe(points, &mut self.boostpad, f.s, to, lat, 0.05, RAIL_SPACING * 0.82, 1.0);
                    }
                }
                // One arch over the whole track.
                FeatureKind::Checkpoint => {
                    let r = self.half + 1.1;
                    Self::one(points, &mut self.checkpoint, f.s, 0.0, DECK_Y, (r, r, r * 0.35));
                }
            }
        }
        for many in [
            &mut self.barrier,
            &mut self.ceiling,
            &mut self.grind,
            &mut self.kicker,
            &mut self.charm,
            &mut self.boostpad,
            &mut self.checkpoint,
            &mut self.freight,
            &mut self.lamp,
        ] {
            many.commit(&mut self.scene);
        }
    }

    /// The curve, run on behind its start, so that the train stands as a train on the line.
    fn behind(&self, s: f64, lateral: f64, height: f64) -> Seat {
        let mut w = rail_position(&self.points, s.max(0.0), lateral, height);
        if s < 0.0 {
            w.x += w.heading.sin() * s;
            w.z += w.heading.cos() * s;
        }
        w
    }

    /// Each car samples the curve at its own place and the lead car's history, so the train bends.
    fn consist(&mut self, look: &Look<'_>) {
        let train = &look.train;
        let pitched = -track::point(&self.points, train.s).grade.atan();
        let lead = rail_position(&self.points, train.s, train.lateral, train.height);
        let node = &mut self.scene[self.lead];
        node.at = v3(lead.x, lead.y, lead.z);
        node.rot = turn_yxz(
            (pitched + train.pitch) as f32,
            (lead.heading + train.yaw) as f32,
            (lead.bank + train.roll) as f32,
        );

        for end in [-1.0, 1.0] {
            let w = self.behind(train.s + end * TRAIN_LENGTH * 0.3, train.lateral, train.height);
            let size = (RAIL_SPACING * 0.7, 0.45, 1.7);
            let m = at(w, pitched + train.pitch, w.heading + train.yaw, w.bank + train.roll, size);
            self.bogies.put(m, Vec3::ONE);
        }
        let per_car = (train.max_cargo.max(1) as usize).min(CRATE_CAPACITY).div_ceil(CAR_COUNT);
        for i in 0..CAR_COUNT {
            let s = train.s - TRAIN_LENGTH * 0.6 - CAR_SPACING * (i as f64 + 0.5);
            let (lat, h) = self.then(s).map_or((train.lateral, 0.0), |had| (had.1, had.2));
            let w = self.behind(s, lat, h);
            // A spin travels down the train and never turns a wagon over.
            let decay = 0.45_f64.powi(i as i32 + 1);
            let pitch = pitched + train.pitch * decay;
            let roll = w.bank + train.roll * decay;
            let yaw = w.heading + train.yaw * decay;
            self.decks.put(at(w, pitch, yaw, roll, (CAR_WIDTH, 1.15, CAR_LENGTH)), Vec3::ONE);
            self.frames.put(at(w, pitch, yaw, roll, (CAR_WIDTH * 0.86, 0.5, CAR_LENGTH * 0.94)), Vec3::ONE);
            for end in [-1.0, 1.0] {
                let bw = self.behind(s + end * CAR_LENGTH * 0.32, lat, h);
                self.bogies.put(at(bw, pitch, bw.heading, bw.bank, (CAR_WIDTH * 0.92, 0.42, 1.5)), Vec3::ONE);
            }
            // The crates are the health bar: the train empties from the back.
            for j in 0..per_car {
                let slot = i * per_car + j;
                if slot as i64 >= i64::from(train.cargo) || self.crates.full() {
                    break;
                }
                let offset = if j % 2 == 0 { -1.0 } else { 1.0 } * CAR_WIDTH * 0.24;
                let along = s + ((j / 2) as f64 - (per_car as f64 - 1.0) / 4.0) * 1.9;
                let cw = self.behind(along, lat + offset, h + 1.15);
                self.crates.put(at(cw, pitch, cw.heading + train.yaw * decay, roll, (1.0, 1.0, 1.0)), Vec3::ONE);
            }
        }
        for many in [&mut self.decks, &mut self.frames, &mut self.bogies, &mut self.crates] {
            many.commit(&mut self.scene);
        }

        let wrecked = train.mode == Mode::Wrecked;
        self.scene[self.cone].visible = !wrecked;
        if let gl::What::Light(Light::Spot { color, target, .. }) = &mut self.scene[self.headlight].what {
            *color = hex(0xff_f3_d6) * if wrecked { 0.0 } else { HEADLIGHT };
            let rot = turn_yxz(
                (pitched + train.pitch) as f32,
                (lead.heading + train.yaw) as f32,
                (lead.bank + train.roll) as f32,
            );
            *target = v3(lead.x, lead.y, lead.z) + rot * vec3(0.0, -0.4, 90.0);
        }
        // Through its immunity the locomotive blinks, at 2.5 Hz; not when things are asked to hold still.
        let blink = !look.reduced && !look.calm && train.immune_for > 0.0 && (self.time * 16.0).sin() > 0.0;
        self.scene[self.lead].visible = !blink;
    }

    // ── Along the sides ─────────────────────────────────────────────────────

    /// Walks the places inside the window, `spacing` apart.
    fn slots(&self, spacing: f64) -> impl Iterator<Item = (i64, f64)> + use<> {
        let first = ((self.anchor - SCENERY_BEHIND) / spacing).ceil() as i64;
        let count = ((SCENERY_RANGE + SCENERY_BEHIND) / spacing).floor() as i64;
        let total = self.total;
        (first..first + count)
            .map(move |slot| (slot, slot as f64 * spacing))
            .filter(move |&(_, s)| s >= 0.0 && s <= total)
    }

    #[allow(clippy::too_many_lines)]
    fn scenery(&mut self, s0: f64, level: &Level, eye: Vec3) {
        self.anchor = s0;
        let half = self.half;
        let v = &level.visuals;
        // Palette: 0 the accent, 1 the second, past that the structure.
        let tint = |index: f64| {
            colour(if index < 0.5 {
                &v.accent
            } else if index < 1.5 {
                &v.accent2
            } else {
                &v.structure_color
            })
        };
        let side = |slot: i64| if slot.rem_euclid(2) == 0 { -1.0 } else { 1.0 };
        let odd = |slot: i64| (slot % 2) as f64;
        macro_rules! stream {
            ($many:ident, $spacing:expr, |$slot:ident, $s:ident| $place:block) => {
                for ($slot, $s) in self.slots($spacing) {
                    if self.$many.full() {
                        break;
                    }
                    let (seat, pitch, yaw, roll, scale, color): (Seat, f64, f64, f64, (f64, f64, f64), Vec3) = $place;
                    self.$many.put(at(seat, pitch, yaw, roll, scale), color);
                }
            };
        }
        let seat = |points: &[Point], s: f64, lateral: f64, y: f64| rail_position(points, s, lateral, y);
        let white = Vec3::ONE;
        match v.scenery {
            Scenery::Harbor => {
                // Containers along the quay, and cranes over them.
                stream!(block, 13.0, |slot, s| {
                    let h = hash01(slot as f64);
                    let stack = 1.0 + (h * 3.0).floor();
                    let w = seat(&self.points, s, side(slot) * (half + 4.5 + h * 8.0), DECK_Y - 1.2);
                    let size = (2.6, 2.5 * stack, 6.2);
                    (w, 0.0, w.heading + (h - 0.5) * 0.3, 0.0, size, tint(hash01(slot as f64 * 3.7) * 3.0))
                });
                stream!(tall, 96.0, |slot, s| {
                    let w = seat(&self.points, s, side(slot) * (half + 13.0), DECK_Y - 1.2);
                    (w, 0.0, w.heading, 0.0, (1.3, 24.0, 1.3), white)
                });
                stream!(block, 96.0, |slot, s| {
                    let w = seat(&self.points, s, side(slot) * (half + 5.0), 22.0);
                    (w, 0.0, w.heading, 0.0, (19.0, 1.1, 1.6), tint(0.08))
                });
                stream!(glow, 48.0, |slot, s| {
                    let w = seat(&self.points, s, side(slot) * (half + 12.6), 23.5);
                    let color = tint(if slot % 4 == 0 { 1.0 } else { 0.0 });
                    (w, 0.0, w.heading, 0.0, (1.6, 1.6, 1.0), color)
                });
            }
            Scenery::City => {
                stream!(tall, 14.0, |slot, s| {
                    let h = hash01(slot as f64);
                    let h2 = hash01(slot as f64 * 5.1);
                    let w = seat(&self.points, s, side(slot) * (half + 11.0 + h * 26.0), DECK_Y - 26.0);
                    let size = (6.0 + h2 * 7.0, 30.0 + h * 62.0, 6.0 + h * 6.0);
                    (w, 0.0, w.heading + (h2 - 0.5) * 0.5, 0.0, size, white)
                });
                // Signs on the tower faces, in turn.
                stream!(glow, 14.0, |slot, s| {
                    let h = hash01(slot as f64);
                    let w = seat(&self.points, s, side(slot) * (half + 10.4 + h * 26.0), 6.0 + h * 26.0);
                    let face = w.heading + if side(slot) < 0.0 { PI / 2.0 } else { -PI / 2.0 };
                    (w, 0.0, face, 0.0, (3.0 + h * 4.0, 7.0 + h * 9.0, 1.0), tint(odd(slot)))
                });
            }
            Scenery::Viaduct => {
                // Piers down into the water, each braced.
                stream!(tall, 26.0, |_slot, s| {
                    let w = seat(&self.points, s, 0.0, DECK_Y - SKIRT_DEPTH - 44.0);
                    (w, 0.0, w.heading, 0.0, (3.4, 44.0, 3.4), white)
                });
                stream!(block, 26.0, |_slot, s| {
                    let w = seat(&self.points, s, 0.0, DECK_Y - SKIRT_DEPTH - 5.0);
                    (w, 0.0, w.heading, 0.0, (half * 1.9, 1.1, 1.4), tint(0.05))
                });
                stream!(glow, 26.0, |slot, s| {
                    let w = seat(&self.points, s, side(slot) * (half + 0.25), 1.5);
                    (w, 0.0, w.heading, 0.0, (0.6, 0.6, 1.0), tint(odd(slot)))
                });
            }
            Scenery::Tunnel => {
                stream!(arch, 8.0, |_slot, s| {
                    let r = half + 1.4;
                    let w = seat(&self.points, s, 0.0, DECK_Y);
                    (w, 0.0, w.heading, w.bank, (r, r * 0.85, r * 0.28), white)
                });
                // Half a panel apart and in turn: each wall is one overlapping run.
                stream!(block, 4.0, |slot, s| {
                    let w = seat(&self.points, s, side(slot) * (half + 1.1), DECK_Y);
                    (w, 0.0, w.heading, w.bank, (0.8, 6.0, 8.3), tint(0.02))
                });
                stream!(glow, 16.0, |slot, s| {
                    let w = seat(&self.points, s, 0.0, 5.4);
                    let color = tint(if slot % 3 == 0 { 1.0 } else { 0.0 });
                    (w, PI / 2.0, w.heading, 0.0, (2.6, 0.5, 1.0), color)
                });
            }
            Scenery::Skybridge => {
                stream!(tall, 29.0, |slot, s| {
                    let w = seat(&self.points, s, side(slot) * (half + 2.6), 0.0);
                    (w, 0.0, w.heading, w.bank, (1.2, 28.0, 1.2), white)
                });
                stream!(block, 58.0, |_slot, s| {
                    let w = seat(&self.points, s, 0.0, DECK_Y - SKIRT_DEPTH - 30.0);
                    (w, 0.0, w.heading, 0.0, (2.6, 30.0, 2.6), tint(0.04))
                });
                stream!(glow, 29.0, |slot, s| {
                    let w = seat(&self.points, s, side(slot) * (half + 2.6), 27.0);
                    (w, 0.0, w.heading, 0.0, (1.1, 1.1, 1.0), tint(odd(slot)))
                });
            }
        }
        for many in [&mut self.block, &mut self.tall, &mut self.glow, &mut self.arch] {
            many.commit(&mut self.scene);
        }

        // The sky and the ground come along with the eye; the cloud deck scrolls the other way under it.
        self.scene[self.sky_group].at = eye;
        let anchor = rail_position(&self.points, s0, 0.0, 0.0);
        let below = match v.scenery {
            Scenery::Viaduct => -28.0,
            Scenery::Skybridge => -74.0,
            Scenery::Harbor => -8.0,
            _ => -6.0,
        };
        self.scene[self.ground].at = v3(f64::from(eye.x), anchor.y + below, f64::from(eye.z));
        self.scene[self.ground_material].uv = if v.scenery == Scenery::Skybridge {
            vec4(24.0, 24.0, eye.x / 260.0, eye.z / 260.0)
        } else {
            vec4(1.0, 1.0, 0.0, 0.0)
        };
    }

    // ── Effects ─────────────────────────────────────────────────────────────

    fn sparks(&mut self, run: &Run) {
        let points = &self.points;
        let geometry = &mut self.scene[self.spark_geometry];
        geometry.positions.clear();
        geometry.colors.clear();
        for p in run.particles.iter().filter(|p| p.active).take(MAX_PARTICLES) {
            let w = rail_position(points, p.s, p.lateral, p.height);
            geometry.positions.push(v3(w.x, w.y, w.z));
            let fade = if p.max_life > 0.0 { (p.life / p.max_life) as f32 } else { 0.0 };
            geometry.colors.push((colour(&p.color) * fade).extend(1.0));
        }
        let any = !geometry.positions.is_empty();
        self.scene[self.sparks].visible = any;
    }

    /// Rain hangs in the world inside a group that rides with the eye; speed lines live before it.
    fn weather(&mut self, look: &Look<'_>, eye: &Camera) {
        let level = look.run.level;
        let v = &level.visuals;
        let train = &look.train;
        let dt = look.dt;
        let speed = (train.speed / level.max_speed.max(1.0)).clamp(0.0, 1.3);
        self.scene[self.rain_group].at = eye.at;
        if v.rain > 0.0 {
            let moved = eye.at - self.was_at;
            let fall = (24.0 + speed * 16.0) * dt;
            let length = 0.9 + speed * 2.6;
            let second = self.time.floor();
            let geometry = &mut self.scene[self.rain_geometry];
            geometry.positions.clear();
            for (i, [x, y, z]) in self.rain_drops.iter_mut().enumerate() {
                *x -= f64::from(moved.x);
                *y -= f64::from(moved.y) + fall;
                *z -= f64::from(moved.z);
                if *y < -10.0 || *x * *x + *z * *z > RAIN_RADIUS * RAIN_RADIUS {
                    let seed = hash01(i as f64 * 0.61);
                    let angle = seed * PI * 2.0 + self.time * 0.7;
                    let radius = 2.0 + hash01(i as f64 + second) * RAIN_RADIUS;
                    (*x, *z) = (angle.cos() * radius, angle.sin() * radius);
                    *y = RAIN_TOP * (0.4 + seed * 0.6);
                }
                geometry.positions.push(v3(*x, *y, *z));
                geometry.positions.push(v3(*x, *y - length, *z));
            }
        }

        let boosting = train.boost_time > 0.0;
        let strength = (speed * 0.8 + if boosting { 0.45 } else { 0.0 } - 0.35).clamp(0.0, 1.0);
        let streaks = strength > 0.02 && !look.reduced && !look.calm;
        let node = &mut self.scene[self.streaks];
        (node.visible, node.at, node.rot) = (streaks, eye.at, eye.rot);
        if streaks {
            let material = &mut self.scene[self.streak_material];
            material.opacity = (strength * 0.45) as f32;
            material.color = if boosting { colour(&v.accent) } else { Vec3::ONE };
            let rush = (55.0 + strength * 210.0) * dt;
            let geometry = &mut self.scene[self.streak_geometry];
            geometry.positions.clear();
            for (i, [x, y, z, length]) in self.streak_lines.iter_mut().enumerate() {
                *z += rush;
                if *z > 2.0 {
                    let (far, around) = (hash01(i as f64 * 7.3), hash01(i as f64 * 11.9));
                    let angle = around * PI * 2.0;
                    let radius = 2.2 + far * 10.0;
                    *z = -(30.0 + far * 70.0);
                    (*x, *y) = (angle.cos() * radius, angle.sin() * radius * 0.6);
                }
                *length = 3.0 + strength * 12.0;
                geometry.positions.push(v3(*x, *y, *z));
                geometry.positions.push(v3(*x, *y, *z + *length));
            }
        }

        let wanted = if look.reduced { 0.0 } else { (train.boost_time * 1.6).clamp(0.0, 1.0) * 0.55 };
        let material = &mut self.scene[self.wash_material];
        material.opacity += (wanted as f32 - material.opacity) * damp(6.0, dt) as f32;
        material.color = colour(&v.accent);
        let shown = material.opacity > 0.01;
        // A metre before the eye, covering the whole view however wide it opens.
        let h = 2.0 * (self.fov.to_radians() / 2.0).tan() * 1.05;
        let node = &mut self.scene[self.wash];
        node.visible = shown;
        node.at = eye.at + eye.rot * vec3(0.0, 0.0, -1.0);
        node.rot = eye.rot;
        node.scale = v3(h * look.aspect, h, 1.0);
    }

    fn lighting(&mut self, look: &Look<'_>) {
        let lead = self.scene[self.lead].at;
        let flash = (self.shake * self.shake * 900.0) as f32;
        let node = &mut self.scene[self.crash];
        node.at = lead + vec3(0.0, 1.5, 0.0);
        node.what = gl::What::Light(Light::Lamp { color: hex(0xff_8a_3c) * flash, distance: 60.0, decay: 2.0 });
        let boost = if look.train.boost_time > 0.0 { 0.3 } else { 0.0 };
        let target = 0.32 + look.run.level.visuals.neon * 0.45 + boost + look.train.drift_charge * 0.2;
        self.bloom += (target - self.bloom) * damp(4.0, look.dt);
    }

    /// Colour-safe: freight and roofs carry a pattern as well as a colour (barriers already have stripes).
    fn safe(&mut self, on: bool) {
        let [freight, ceiling] = self.safe_maps;
        for (material, map) in [(self.freight.material, freight), (self.ceiling.material, ceiling)] {
            let wanted = on.then_some(map);
            if self.scene[material].map != wanted {
                self.scene[material].map = wanted;
            }
        }
    }

    /// How many of each thing on the track the last picture had, for the tests.
    pub fn shown(&self) -> [usize; 4] {
        let count = |many: &Many| self.scene.get_instances(many.instances).map_or(0, |all| all.0.len());
        [count(&self.barrier), count(&self.charm), count(&self.crates), count(&self.tall) + count(&self.block)]
    }
}
