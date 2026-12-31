//! The match in three dimensions (`arena/{Arena3D,Environment,Lighting,Skyline,Atmosphere,Rain,Fog,PostFx,
//! CameraRig,RenderTierContext,Governor}.tsx`, the training overlay of `TrainingRoom.tsx`, and `render/{tier,governor,
//! signage}.ts`, `render/particles/{budget,seed}.ts`).

use gl::{
    Blend, Camera, Environment, Fog, Frame, Id, Instance, Instances, Light, Material, Node, Scene, Shader, Shadow,
    Side, Texture, Tone, Vec3, View, hex, place, shape, texture::Format, vec3, vec4,
};

use super::fighter::{Fighter, Library, Shown, Sources};
use super::impact::{Bus, Effects, impact_of};
use crate::engine::fighter::{ARENA_RADIUS, FIGHTER_RADIUS, HIT_ARC_COS, RANGE_SCALE, State};
use crate::engine::punch_def;
use crate::engine::world::Event;

const NEON: [u32; 6] = [0xff3366, 0x33ccff, 0xffcc00, 0x33ff99, 0xcc33ff, 0xff6633];
/// What the floor is on: the mirror does not see it.
const FLOOR: u32 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    Low,
    #[default]
    Medium,
    High,
    Ultra,
}

impl Tier {
    /// The choice of the graphics panel; None for "auto".
    pub fn of(word: &str) -> Option<Self> {
        Some(match word {
            "low" => Self::Low,
            "medium" => Self::Medium,
            "high" => Self::High,
            "ultra" => Self::Ultra,
            _ => return None,
        })
    }

    pub fn lower(self) -> Self {
        match self {
            Self::Ultra => Self::High,
            Self::High => Self::Medium,
            _ => Self::Low,
        }
    }

    /// (rain, fog, debris and smoke).
    fn particles(self) -> (usize, usize, usize) {
        match self {
            Self::Ultra => (1800, 2400, 1500),
            Self::High => (1200, 1500, 1000),
            Self::Medium => (600, 0, 600),
            Self::Low => (0, 0, 300),
        }
    }

    pub fn shadow(self) -> u32 {
        match self {
            Self::Ultra => 4096,
            Self::High => 2048,
            _ => 1024,
        }
    }
}

/// Steps the automatic tier down when frames stay late (`FrametimeMonitor`).
#[derive(Default)]
pub struct Watch {
    samples: Vec<f32>,
}

impl Watch {
    /// `ms` of a frame. True when a tier is to be given up.
    pub fn tick(&mut self, ms: f32) -> bool {
        self.samples.push(ms.min(100.0));
        if self.samples.len() > 90 {
            self.samples.remove(0);
        }
        let average = self.samples.iter().sum::<f32>() / self.samples.len() as f32;
        // 50 frames a second, at the least.
        let late = (self.samples.len() >= 90 && average > 20.0) || (self.samples.len() >= 6 && average >= 95.0);
        if late {
            self.samples.clear();
        }
        late
    }

    pub fn rest(&mut self) {
        self.samples.clear();
    }
}

struct Sign {
    material: Id<Material>,
    color: Vec3,
    phase: f32,
    speed: f32,
    pattern: u32,
}

fn hash01(n: u32) -> f64 {
    let mut t = n ^ 0x9e37_79b9;
    t = (t ^ (t >> 16)).wrapping_mul(0x45d_9f3b);
    t = (t ^ (t >> 16)).wrapping_mul(0x45d_9f3b);
    f64::from(t ^ (t >> 16)) / 4_294_967_296.0
}

/// The towers of one layer (`render/skyline.ts`): where, how large and what colour, from a seed.
fn towers(layer: u32, layers: u32) -> Vec<Instance> {
    let mut state = (1337 * 1000 + layer) as i32;
    let mut rand = || kit::js::mulberry32(&mut state) as f32;
    let count = 36 + layer * 18;
    let dim = 1.0 - layer as f32 / (layers.max(2) - 1) as f32 * 0.7;
    (0..count)
        .map(|i| {
            let a = i as f32 / count as f32 * std::f32::consts::TAU + rand() * 0.12;
            let far = 22.0 + layer as f32 * 18.0 + rand() * 14.0;
            let h = 8.0 + rand() * (30.0 + layer as f32 * 18.0);
            let w = 2.5 + rand() * 3.5;
            let color = hex(NEON[((rand() * 6.0) as usize).min(5)]) * dim;
            let at = place(vec3(a.cos() * far, h / 2.0 - 1.0, a.sin() * far), gl::Quat::IDENTITY, vec3(w, h, w));
            Instance::new(at).tinted(color)
        })
        .collect()
}

fn mesh(scene: &mut Scene, parent: Id<Node>, geometry: gl::Geometry, material: Id<Material>) -> Id<Node> {
    let geometry = scene.geometry(geometry);
    scene.add(parent, Node::mesh(geometry, material).solid())
}

fn standard(scene: &mut Scene, color: u32, rough: f32, metal: f32) -> Id<Material> {
    scene.material(Material::standard(hex(color)).rough(rough).metal(metal))
}

fn neon(scene: &mut Scene, color: u32, strength: f32) -> Id<Material> {
    let mut material = Material::standard(hex(color)).glow(hex(color) * strength);
    material.toned = false;
    scene.material(material)
}

fn flat_paint(scene: &mut Scene, color: Vec3, opacity: f32, blend: Blend) -> Id<Material> {
    let mut material = Material::basic(color).side(Side::Both);
    (material.opacity, material.blend, material.toned) = (opacity, blend, false);
    if blend != Blend::None {
        material.writes_depth = Some(false);
    }
    scene.material(material)
}

/// A soft round mote, fading from its middle to its rim.
fn soft_dot(scene: &mut Scene) -> Id<Texture> {
    const N: u32 = 32;
    let mut data = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            let (u, v) = ((x as f32 + 0.5) / N as f32 - 0.5, (y as f32 + 0.5) / N as f32 - 0.5);
            let k = (1.0 - u.hypot(v) / 0.5).clamp(0.0, 1.0);
            let a = k * k * (3.0 - 2.0 * k);
            data.extend([255, 255, 255, (a * 255.0) as u8]);
        }
    }
    let mut texture = Texture::data(N, N, Format::Rgba8, data);
    texture.mips = false;
    scene.texture(texture)
}

struct Drop {
    at: Vec3,
    speed: Vec3,
}

/// Seeded in a cylinder of `radius` between `floor` and `ceiling` (`seedRain`, `seedFog`).
fn seed(count: usize, radius: f32, floor: f32, ceiling: f32, seed: i32, speed: impl Fn([f32; 3]) -> Vec3) -> Vec<Drop> {
    let mut state = seed;
    let mut rand = || kit::js::mulberry32(&mut state) as f32;
    (0..count)
        .map(|_| {
            let r = rand().sqrt() * radius;
            let a = rand() * std::f32::consts::TAU;
            let y = floor + rand() * (ceiling - floor);
            let dice = [rand(), rand(), rand()];
            Drop { at: vec3(a.cos() * r, y, a.sin() * r), speed: speed(dice) }
        })
        .collect()
}

/// What a tier adds or takes away.
struct Extras {
    group: Id<Node>,
    rain: Vec<Drop>,
    rain_drawn: Id<Instances>,
    fog: Vec<Drop>,
    fog_drawn: Id<Instances>,
    shafts: Vec<Id<Material>>,
}

struct Plate {
    hurt: Id<Node>,
    strike: Id<Node>,
}

/// A nameplate's place on the picture, in parts of its width and height.
#[derive(Clone, Debug)]
pub struct Nameplate {
    pub seat: u8,
    pub x: f64,
    pub y: f64,
    pub scale: f64,
}

pub struct Arena {
    pub root: Id<Node>,
    surroundings: Id<Node>,
    rope: Id<Material>,
    floor: Id<Material>,
    sun: Id<Node>,
    signs: Vec<Sign>,
    pub fighters: Vec<Fighter>,
    pub bus: Bus,
    pub effects: Effects,
    hitboxes: Vec<Plate>,
    extras: Extras,
    mirror: Id<Texture>,
    mirrored: Id<Shader>,
    pub tier: Tier,
    eye: Vec3,
    look: Vec3,
    camera: Camera,
    time: f32,
}

impl Arena {
    pub fn new(scene: &mut Scene, tier: Tier) -> Self {
        let root = scene.add(None, Node::group());
        let radius = ARENA_RADIUS as f32;
        let flat = -std::f32::consts::FRAC_PI_2;

        // The three panels that light by reflection (`Lightformer`s), seen only by the environment map.
        let surroundings = scene.add(None, Node::group());
        for (color, strength, at, turn, size) in [
            (0x33ccff, 2.5, [-6.0, 4.0, -4.0], 0.0, [6.0, 10.0]),
            (0xff3366, 2.5, [6.0, 4.0, 4.0], 0.0, [6.0, 10.0]),
            (0xffcc88, 1.2, [0.0, 8.0, 0.0], std::f32::consts::FRAC_PI_2, [10.0, 10.0]),
        ] {
            let mut panel = Material::basic(hex(color) * strength);
            panel.side = Side::Both;
            let panel = scene.material(panel);
            let node = mesh(scene, surroundings, shape::plane(size[0], size[1], 1, 1), panel);
            scene[node].at = vec3(at[0], at[1], at[2]);
            scene[node].rot = gl::turn(turn, 0.0, 0.0);
        }

        scene.add(root, Node::light(Light::Ambient(hex(0x3a2f5a) * 0.12)));
        let sun = Light::sun(hex(0xffe0c0) * 1.4).shadow(Shadow::square(tier.shadow(), 12.0).bias(-0.0004, 0.0));
        let sun = scene.add(root, Node::light(sun).at(6.0, 14.0, 8.0));
        scene.add(root, Node::light(Light::lamp(hex(0x33ccff) * 50.0, 40.0)).at(-8.0, 6.0, -4.0));
        scene.add(root, Node::light(Light::lamp(hex(0xff3366) * 50.0, 40.0)).at(8.0, 6.0, 4.0));

        let mirror = scene.texture(Texture::target(640, 360));
        let mirrored = scene.shader(Shader {
            fragment_head: "uniform sampler2D uWetRoof;".to_owned(),
            color: "base.rgb = mix(base.rgb, texture(uWetRoof, vec2(gl_FragCoord.x / uScreen.x, 1.0 - gl_FragCoord.y / uScreen.y)).rgb, 0.35);".to_owned(),
            ..Shader::default()
        });
        let floor = standard(scene, 0x0d0a16, 0.25, 0.6);
        scene[floor].environment = 1.4;
        let node = mesh(scene, root, shape::circle(radius, 48), floor);
        scene[node].rot = gl::turn(flat, 0.0, 0.0);
        scene[node].layers = FLOOR;
        let court = flat_paint(scene, hex(0xff3366), 0.55, Blend::Alpha);
        scene[court].toned = true;
        let node = mesh(scene, root, shape::ring(radius - 1.2, radius - 1.0, 48), court);
        scene[node].rot = gl::turn(flat, 0.0, 0.0);
        scene[node].at.y = 0.02;
        scene[node].layers = FLOOR;
        let rope = neon(scene, 0x33ccff, 1.8);
        let upper = neon(scene, 0xff3366, 1.5);
        for (material, height, tube) in [(rope, 0.6, 0.06), (upper, 1.1, 0.05)] {
            let node = mesh(scene, root, shape::torus(radius, tube, 8, 64), material);
            scene[node].rot = gl::turn(flat, 0.0, 0.0);
            scene[node].at.y = height;
        }
        let post = neon(scene, 0xffcc00, 0.7);
        scene[post].flat = true;
        for i in 0..4 {
            let a = i as f32 / 4.0 * std::f32::consts::TAU + std::f32::consts::FRAC_PI_4;
            let node = mesh(scene, root, shape::cylinder(0.12, 0.14, 1.5, 6), post);
            scene[node].at = vec3(a.cos() * radius, 0.7, a.sin() * radius);
        }

        // The signs' places are dice in React; here they are the same on every match.
        let mut state = 97;
        let mut rand = || kit::js::mulberry32(&mut state) as f32;
        let signs = (0..14u32)
            .map(|i| {
                let a = i as f32 / 14.0 * std::f32::consts::TAU;
                let far = 14.0 + rand() * 6.0;
                let y = 3.0 + rand() * 9.0;
                let h = 2.0 + rand() * 4.0;
                let color = hex(NEON[((rand() * 6.0) as usize).min(5)]);
                let mut material = Material::basic(color);
                material.toned = false;
                let material = scene.material(material);
                let node = mesh(scene, root, shape::cuboid(0.4, h, 0.1), material);
                scene[node].at = vec3(a.cos() * far, y, a.sin() * far);
                Sign {
                    material,
                    color,
                    phase: (hash01(i * 2 + 1) * std::f64::consts::TAU) as f32,
                    speed: (0.5 + hash01(i * 2 + 7) * 2.5) as f32,
                    pattern: (hash01(i * 13 + 3) * 3.0) as u32,
                }
            })
            .collect();

        let ring = shape::ring((FIGHTER_RADIUS - 0.04) as f32, FIGHTER_RADIUS as f32, 32);
        let ring = scene.geometry(ring);
        let arc = (HIT_ARC_COS as f32).acos();
        let mut corners = vec![Vec3::ZERO];
        corners.extend((0..=14).map(|i| {
            let a = -arc + 2.0 * arc * i as f32 / 14.0;
            vec3(a.cos(), 0.0, a.sin())
        }));
        let index = (1..=14u32).flat_map(|i| [0, i + 1, i]).collect();
        let normals = vec![Vec3::Y; corners.len()];
        let uvs = vec![gl::Vec2::ZERO; corners.len()];
        let wedge = scene.geometry(gl::Geometry::new(corners, normals, uvs, index));
        let blue = flat_paint(scene, hex(0x33ccff), 1.0, Blend::None);
        scene[blue].writes_depth = Some(false);
        let orange = flat_paint(scene, hex(0xff6633), 0.4, Blend::Alpha);
        let hitboxes = (0..4)
            .map(|_| {
                let flat = gl::turn(flat, 0.0, 0.0);
                let mut hurt = Node::mesh(ring, blue).at(0.0, 0.05, 0.0).hidden();
                hurt.rot = flat;
                let hurt = scene.add(root, hurt);
                let strike = scene.add(root, Node::mesh(wedge, orange).at(0.0, 0.06, 0.0).hidden());
                Plate { hurt, strike }
            })
            .collect();

        let (_, _, bits) = tier.particles();
        let effects = Effects::new(scene, root, spark_cap(bits), bits, tier == Tier::Low);
        let extras = Self::extras(scene, root, tier);
        let mut arena = Self {
            root,
            surroundings,
            rope,
            floor,
            sun,
            signs,
            fighters: Vec::new(),
            bus: Bus::default(),
            effects,
            hitboxes,
            extras,
            mirror,
            mirrored,
            tier,
            eye: vec3(0.0, 9.0, 15.0),
            look: vec3(0.0, 1.0, 0.0),
            camera: Camera::new(50.0, 0.1, 120.0),
            time: 0.0,
        };
        arena.dress(scene);
        arena.camera = arena.camera.look(arena.eye, arena.look);
        arena
    }

    fn extras(scene: &mut Scene, root: Id<Node>, tier: Tier) -> Extras {
        let group = scene.add(root, Node::group());
        let block = scene.geometry(shape::cuboid(1.0, 1.0, 1.0));
        let layers = match tier {
            Tier::Ultra => 3,
            Tier::High => 2,
            Tier::Medium => 1,
            Tier::Low => 0,
        };
        if layers > 0 {
            let mut wall = Material::basic(Vec3::ONE);
            wall.toned = false;
            let wall = scene.material(wall);
            for layer in 0..layers {
                let instances = scene.instances(Instances(towers(layer, layers)));
                scene.add(group, Node::many(block, wall, instances));
            }
        } else {
            // Dark towers lit from within, one layer.
            let paints = NEON.map(|color| {
                let mut paint = Material::standard(hex(0x0a0a14)).glow(hex(color) * 0.5);
                (paint.flat, paint.toned) = (true, false);
                scene.material(paint)
            });
            let mut state = 46;
            let mut rand = || kit::js::mulberry32(&mut state) as f32;
            for i in 0..46 {
                let a = i as f32 / 46.0 * std::f32::consts::TAU + rand() * 0.1;
                let far = 22.0 + rand() * 16.0;
                let h = 8.0 + rand() * 30.0;
                let w = 2.5 + rand() * 3.5;
                let paint = paints[((rand() * 6.0) as usize).min(5)];
                let mut node = Node::mesh(block, paint).at(a.cos() * far, h / 2.0 - 1.0, a.sin() * far);
                node.scale = vec3(w, h, w);
                scene.add(group, node);
            }
        }

        let (rain, fog, _) = tier.particles();
        let drizzle = flat_paint(scene, hex(0x7fd4ff), 0.3, Blend::Add);
        let rain_drawn = scene.instances(Instances::default());
        if rain > 0 {
            scene.add(group, Node::many(block, drizzle, rain_drawn));
        }
        let rain =
            seed(rain, 16.0, 0.0, 18.0, 5150, |d| vec3((d[0] - 0.5) * 1.5, -(9.0 + d[1] * 6.0), (d[2] - 0.5) * 1.5));

        let fog_drawn = scene.instances(Instances::default());
        if fog > 0 {
            let dot = soft_dot(scene);
            let haze = flat_paint(scene, hex(0x3a2f5a), 0.06, Blend::Add);
            scene[haze].map = Some(dot);
            scene.add(group, Node::sprites(haze, fog_drawn).order(4));
        }
        let fog = seed(fog, 13.0, 0.1, 2.5, 909, |_| Vec3::ZERO);

        let mut shafts = Vec::new();
        if tier >= Tier::High {
            let cone = scene.geometry(shape::cylinder_part(0.0, 2.2, 9.0, 16, 1, true, 0.0, std::f32::consts::TAU));
            for i in 0..5 {
                let a = i as f32 / 5.0 * std::f32::consts::TAU;
                let paint = flat_paint(scene, hex(NEON[i % NEON.len()]), 0.08, Blend::Add);
                let node = Node::mesh(cone, paint).at(a.cos() * 9.0, 7.0, a.sin() * 9.0);
                scene.add(group, node.turned(0.0, -a, std::f32::consts::PI + 0.25));
                shafts.push(paint);
            }
        }
        Extras { group, rain, rain_drawn, fog, fog_drawn, shafts }
    }

    /// The floor and the shadow of the tier.
    fn dress(&mut self, scene: &mut Scene) {
        let wet = self.tier == Tier::Ultra;
        let floor = &mut scene[self.floor];
        (floor.roughness, floor.metalness) = if wet { (0.08, 0.9) } else { (0.25, 0.6) };
        floor.shader = wet.then_some(self.mirrored);
        floor.uniforms.set("uWetRoof", gl::Value::Tex(self.mirror));
        if let gl::What::Light(light) = &mut scene[self.sun].what {
            *light =
                Light::sun(hex(0xffe0c0) * 1.4).shadow(Shadow::square(self.tier.shadow(), 12.0).bias(-0.0004, 0.0));
        }
    }

    pub fn set_tier(&mut self, scene: &mut Scene, tier: Tier) {
        if tier == self.tier {
            return;
        }
        self.tier = tier;
        scene.remove(self.extras.group);
        self.extras = Self::extras(scene, self.root, tier);
        let (_, _, bits) = tier.particles();
        (self.effects.spark_cap, self.effects.bit_cap, self.effects.lite) = (spark_cap(bits), bits, tier == Tier::Low);
        self.dress(scene);
    }

    /// Another match: nobody of the last one is on the floor.
    pub fn new_match(&mut self, scene: &mut Scene) {
        for fighter in self.fighters.drain(..) {
            fighter.remove(scene);
        }
        self.bus = Bus::default();
        self.eye = vec3(0.0, 9.0, 15.0);
        self.look = vec3(0.0, 1.0, 0.0);
    }

    /// One frame: the blows are heard, the fighters take their places and poses, and the camera follows. `dt` seconds,
    /// `now` milliseconds; `still`: the reader has asked for no motion.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        scene: &mut Scene,
        library: &mut Library,
        sources: &Sources,
        shown: &[Shown],
        events: &[Event],
        hitboxes: bool,
        dt: f32,
        now: f64,
        still: bool,
    ) {
        library.take(scene);
        self.time += dt;
        let t = self.time;
        self.bus.step(dt, now);
        let at: Vec<(u8, f32, f32, bool)> =
            shown.iter().map(|f| (f.now.seat, f.now.x as f32, f.now.z as f32, f.now.alive)).collect();
        for impact in events.iter().filter_map(|event| impact_of(event, &at)) {
            let prof = if still { self.bus.calm(&impact) } else { self.bus.emit(&impact, now) };
            self.effects.show(&impact, &prof);
        }

        for shown in shown {
            let at = self.fighters.iter().position(|f| f.seat == shown.now.seat);
            let at = match at {
                Some(at) if self.fighters[at].model == shown.now.model => at,
                other => {
                    if let Some(at) = other {
                        self.fighters.remove(at).remove(scene);
                    }
                    self.fighters.push(Fighter::new(scene, self.root, shown));
                    self.fighters.len() - 1
                }
            };
            self.fighters[at].step(scene, library, sources, shown, &self.bus, dt, now, None);
        }

        scene[self.rope].emissive = hex(0x33ccff) * (1.6 + (t * 4.0).sin() * 0.4);
        for sign in &self.signs {
            let raw = (t * sign.speed + sign.phase).sin() * 0.5 + 0.5;
            let light = match sign.pattern {
                2 if raw < 0.15 => 0.04,
                1 => 0.4 + raw * 0.6,
                _ => raw,
            };
            scene[sign.material].color = sign.color * light;
        }
        self.weather(scene, dt.min(0.05), still);

        for (i, plate) in self.hitboxes.iter().enumerate() {
            let fighter = shown.get(i).filter(|_| hitboxes).map(|f| &f.now);
            scene[plate.hurt].visible = fighter.is_some();
            let punch = fighter.filter(|f| f.state == State::Punching).and_then(|f| f.punch);
            scene[plate.strike].visible = punch.is_some();
            let Some(f) = fighter else { continue };
            let (x, z) = (f.x as f32, f.z as f32);
            (scene[plate.hurt].at.x, scene[plate.hurt].at.z) = (x, z);
            if let Some(punch) = punch {
                let reach = (punch_def(punch).range * RANGE_SCALE + FIGHTER_RADIUS * 2.0) as f32;
                let strike = &mut scene[plate.strike];
                (strike.at.x, strike.at.z) = (x, z);
                strike.rot = gl::turn(0.0, -f.yaw as f32, 0.0);
                strike.scale = vec3(reach, 1.0, reach);
            }
        }

        self.follow(shown, dt, now);
        let slow = self.bus.slow_at(now);
        self.effects.step(scene, dt.min(0.05) * slow, self.camera.rot);
    }

    fn weather(&mut self, scene: &mut Scene, dt: f32, still: bool) {
        let dt = if still { 0.0 } else { dt };
        let t = self.time;
        let extras = &mut self.extras;
        for (i, shaft) in extras.shafts.iter().enumerate() {
            let rate = 1.5 + i as f32 * 0.4;
            scene[*shaft].opacity = 0.06 + 0.03 * (0.5 + 0.5 * (t * rate + i as f32 * 1.3).sin());
        }
        if !extras.rain.is_empty() {
            let drawn = &mut scene[extras.rain_drawn].0;
            drawn.clear();
            drawn.extend(extras.rain.iter_mut().map(|drop| {
                drop.at += drop.speed * dt;
                if drop.at.y < 0.0 {
                    drop.at.y = 18.0;
                }
                Instance::new(place(drop.at, gl::Quat::IDENTITY, vec3(0.02, 0.5, 0.02)))
            }));
        }
        if !extras.fog.is_empty() {
            let drawn = &mut scene[extras.fog_drawn].0;
            drawn.clear();
            drawn.extend(extras.fog.iter_mut().map(|mote| {
                // A slow swirl, round and round in the haze.
                let p = mote.at * 0.15 + vec3(t * 0.05, 0.0, t * 0.04);
                let flow = vec3((p.z * 2.1 + p.y).sin(), (p.x * 1.7 - p.z).sin() * 0.4, (p.x * 2.3 + p.y).cos());
                mote.at += flow * 0.4 * dt;
                mote.at.y = 0.1 + (mote.at.y - 0.1).rem_euclid(2.4);
                Instance::new(place(mote.at, gl::Quat::IDENTITY, Vec3::splat(3.5)))
            }));
        }
    }

    /// `CameraRig`: everyone still up in the picture, further off as they spread.
    fn follow(&mut self, shown: &[Shown], dt: f32, now: f64) {
        let mut pool: Vec<_> = shown.iter().map(|f| &f.now).filter(|f| f.alive).collect();
        if pool.is_empty() {
            pool = shown.iter().map(|f| &f.now).collect();
        }
        if pool.is_empty() {
            return;
        }
        let n = pool.len() as f32;
        let cx = pool.iter().map(|f| f.x as f32).sum::<f32>() / n;
        let cz = pool.iter().map(|f| f.z as f32).sum::<f32>() / n;
        let spread = pool.iter().fold(4.0_f32, |spread, f| spread.max((f.x as f32 - cx).hypot(f.z as f32 - cz) * 2.0));
        let far = (spread * 1.25 + 7.0).clamp(9.0, 22.0);
        let dt = dt * self.bus.slow_at(now);
        let part = ((1.0 - 0.001_f32.powf(dt)) * 1.4).min(1.0);
        self.eye = self.eye.lerp(vec3(cx * 0.6, far * 0.62, cz * 0.6 + far), part);
        self.look = self.look.lerp(vec3(cx, 1.1, cz), part);
        let mut camera = Camera::new(50.0 - self.bus.fov_kick, 0.1, 120.0).look(self.eye, self.look);
        let (x, y, roll) = self.bus.shaken();
        camera.at += camera.rot * vec3(x, y, 0.0);
        camera.roll(roll);
        self.camera = camera;
    }

    pub fn frame(&self) -> Frame {
        let mut view = View::new(self.root, self.camera)
            .clear(gl::Clear::Color(hex(0x070010)))
            .fog(Fog::Linear { color: hex(0x0a0118), near: 16.0, far: 55.0 })
            .environment(Environment::Of(self.surroundings), 1.0);
        view.layers = 1 | FLOOR;
        let mut frame = Frame::of(view);
        if self.tier == Tier::Ultra {
            // The same picture from under the floor: the wet roof's sheen.
            let under = vec3(1.0, -1.0, 1.0);
            let mut mirrored = view.into(self.mirror);
            mirrored.layers = 1;
            mirrored.camera = Camera::new(self.camera.fov, 0.1, 120.0).look(self.eye * under, self.look * under);
            mirrored.cut = Some(vec4(0.0, 1.0, 0.0, -0.001));
            frame.views.insert(0, mirrored);
        }
        let mut frame = frame.tone(Tone::Aces, 1.05);
        // React's renderer mixes fog in light and tones the finished picture, at every tier: so the picture is made in
        // light and worked on even where nothing else is done to it (a vignette too faint to be seen asks for that).
        frame.post.vignette = 1e-6;
        if self.tier >= Tier::Medium {
            frame = frame.bloom(0.9, 0.4, 0.85);
        }
        if self.tier >= Tier::High {
            frame.post.corners = Some((0.6, 0.5));
        }
        frame
    }

    /// Where the nameplates stand, on a picture `aspect` wide.
    pub fn plates(&self, scene: &Scene, aspect: f32) -> Vec<Nameplate> {
        self.fighters
            .iter()
            .filter_map(|fighter| {
                let at = scene.get(fighter.root)?.at + vec3(0.0, 2.5, 0.0);
                let seen = self.camera.project(at, aspect)?;
                // drei's `distanceFactor`.
                let far = (at - self.camera.at).length().max(0.1);
                let scale = 9.0 / (2.0 * (self.camera.fov.to_radians() / 2.0).tan() * far);
                let (x, y) = ((seen.x + 1.0) / 2.0, (1.0 - seen.y) / 2.0);
                Some(Nameplate { seat: fighter.seat, x: x.into(), y: y.into(), scale: scale.into() })
            })
            .collect()
    }
}

fn spark_cap(bits: usize) -> usize {
    ((bits as f32 * 0.2).round() as usize).clamp(60, 240)
}
