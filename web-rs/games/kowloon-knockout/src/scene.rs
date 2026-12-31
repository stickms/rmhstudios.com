//! The arena in three dimensions, on `games/gl` (`components/kowloon-knockout/arena/`): the ring, its lights, the
//! skyline and its signs, the camera that keeps everyone in the picture and the procedural fighters.
//!
//! **Not built.** `games/gl` is not in this tree yet, so `lib.rs` leaves this module out. To build it: add
//! `gl = { path = "../gl" }` to `Cargo.toml`, `pub mod scene;` to `lib.rs`, give `ui::App` an [`Arena`] and a
//! `gl::Renderer`, call [`Arena::step`] from `frame` and draw [`Arena::frame`] in `draw`.
//!
//! Ported of the React arena: `Arena3D`, `Environment`, `Lighting`, `Skyline`, `CameraRig` without impacts and
//! `StickFighter`. Not yet: the skinned fighters (`SkeletalFighter`, `SourceFighter` with their clips, poses and
//! fingers), the impact bus and its effects, rain, fog banks, atmosphere, the nameplates and the post effects.

use gl::{
    Camera, Fog, Frame, Id, Instance, Instances, Light, Material, Node, Scene, Shadow, Tone, View, hex, shape, vec3,
};

use crate::engine::fighter::{ARENA_RADIUS, State};
use crate::engine::{Punch, fighter_def};
use crate::net::session::Drawn;

const NEON: [u32; 6] = [0xff3366, 0x33ccff, 0xffcc00, 0x33ff99, 0xcc33ff, 0xff6633];

/// One sign's flicker (`render/signage.ts`).
struct Sign {
    material: Id<Material>,
    color: gl::Vec3,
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
            let at = gl::place(vec3(a.cos() * far, h / 2.0 - 1.0, a.sin() * far), gl::Quat::IDENTITY, vec3(w, h, w));
            Instance::new(at).tinted(color)
        })
        .collect()
}

/// One fighter's parts, which move.
struct Body {
    seat: u8,
    root: Id<Node>,
    torso: Id<Node>,
    arms: [Id<Node>; 2],
    legs: [Id<Node>; 2],
    skin: [Id<Material>; 2],
    color: gl::Vec3,
    yaw: f32,
}

pub struct Arena {
    pub scene: Scene,
    root: Id<Node>,
    surroundings: Id<Node>,
    rope: Id<Material>,
    signs: Vec<Sign>,
    bodies: Vec<Body>,
    camera: gl::Vec3,
    look: gl::Vec3,
    time: f32,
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

impl Arena {
    /// `layers` of skyline: 3 on ultra, 2 on high, 1 on medium.
    pub fn new(layers: u32, shadow: u32) -> Self {
        let mut scene = Scene::new();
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
            panel.side = gl::Side::Both;
            let panel = scene.material(panel);
            let node = mesh(&mut scene, surroundings, shape::plane(size[0], size[1], 1, 1), panel);
            scene[node].at = vec3(at[0], at[1], at[2]);
            scene[node].rot = gl::turn(turn, 0.0, 0.0);
        }

        scene.add(root, Node::light(Light::Ambient(hex(0x3a2f5a) * 0.12)));
        let sun = Light::sun(hex(0xffe0c0) * 1.4).shadow(Shadow::square(shadow, 12.0).bias(-0.0004, 0.0));
        scene.add(root, Node::light(sun).at(6.0, 14.0, 8.0));
        scene.add(root, Node::light(Light::lamp(hex(0x33ccff) * 50.0, 40.0)).at(-8.0, 6.0, -4.0));
        scene.add(root, Node::light(Light::lamp(hex(0xff3366) * 50.0, 40.0)).at(8.0, 6.0, 4.0));

        let floor = standard(&mut scene, 0x0d0a16, 0.25, 0.6);
        scene[floor].environment = 1.4;
        let node = mesh(&mut scene, root, shape::circle(radius, 48), floor);
        scene[node].rot = gl::turn(flat, 0.0, 0.0);
        let mut court = Material::basic(hex(0xff3366)).clear(0.55);
        court.side = gl::Side::Both;
        let court = scene.material(court);
        let node = mesh(&mut scene, root, shape::ring(radius - 1.2, radius - 1.0, 48), court);
        scene[node].rot = gl::turn(flat, 0.0, 0.0);
        scene[node].at.y = 0.02;
        let rope = neon(&mut scene, 0x33ccff, 1.8);
        let upper = neon(&mut scene, 0xff3366, 1.5);
        for (material, height, tube) in [(rope, 0.6, 0.06), (upper, 1.1, 0.05)] {
            let node = mesh(&mut scene, root, shape::torus(radius, tube, 8, 64), material);
            scene[node].rot = gl::turn(flat, 0.0, 0.0);
            scene[node].at.y = height;
        }
        let post = neon(&mut scene, 0xffcc00, 0.7);
        scene[post].flat = true;
        for i in 0..4 {
            let a = i as f32 / 4.0 * std::f32::consts::TAU + std::f32::consts::FRAC_PI_4;
            let node = mesh(&mut scene, root, shape::cylinder(0.12, 0.14, 1.5, 6), post);
            scene[node].at = vec3(a.cos() * radius, 0.7, a.sin() * radius);
        }

        let block = scene.geometry(shape::cuboid(1.0, 1.0, 1.0));
        let mut wall = Material::basic(hex(0xffffff));
        wall.toned = false;
        let wall = scene.material(wall);
        for layer in 0..layers {
            let instances = scene.instances(Instances(towers(layer, layers)));
            scene.add(root, Node::many(block, wall, instances));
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
                let node = mesh(&mut scene, root, shape::cuboid(0.4, h, 0.1), material);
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

        let camera = vec3(0.0, 9.0, 15.0);
        Self {
            scene,
            root,
            surroundings,
            rope,
            signs,
            bodies: Vec::new(),
            camera,
            look: vec3(0.0, 1.0, 0.0),
            time: 0.0,
        }
    }

    /// `StickFighter`: +Z is where it punches, +Y up.
    fn body(&mut self, fighter: &Drawn) -> Body {
        let def = fighter_def(fighter.class);
        let color = |word: &str| hex(u32::from_str_radix(word.trim_start_matches('#'), 16).unwrap_or(0xcccccc));
        let (main, accent) = (color(&def.color), color(&def.accent));
        let scene = &mut self.scene;
        let paint =
            |scene: &mut Scene, color: gl::Vec3| scene.material(Material::standard(color).rough(0.6).metal(0.2));
        let limb = paint(scene, main);
        let trim = paint(scene, accent);
        let torso_paint = paint(scene, main);
        let head_paint = paint(scene, accent);
        let root = scene.add(self.root, Node::group());
        let legs = [-0.16, 0.16].map(|x| {
            let leg = scene.add(root, Node::group().at(x, 0.78, 0.0));
            let node = mesh(scene, leg, shape::cylinder(0.07, 0.05, 0.78, 6), limb);
            scene[node].at.y = -0.39;
            leg
        });
        let torso = scene.add(root, Node::group().at(0.0, 0.9, 0.0));
        for (geometry, material, y) in [
            (shape::cylinder(0.13, 0.18, 0.62, 7), torso_paint, 0.28),
            (shape::cylinder(0.19, 0.19, 0.08, 8), trim, 0.0),
            (shape::sphere(0.2, 10, 8), head_paint, 0.78),
        ] {
            let node = mesh(scene, torso, geometry, material);
            scene[node].at.y = y;
        }
        let tail = mesh(scene, torso, shape::cuboid(0.06, 0.02, 0.22), limb);
        scene[tail].at = vec3(0.0, 0.82, -0.18);
        scene[tail].rot = gl::turn(0.4, 0.0, 0.0);
        let arms = [-0.26, 0.26].map(|x| {
            let arm = scene.add(torso, Node::group().at(x, 0.5, 0.0));
            let node = mesh(scene, arm, shape::cylinder(0.055, 0.045, 0.52, 6), limb);
            scene[node].at.y = -0.26;
            let glove = mesh(scene, arm, shape::sphere(0.1, 8, 6), trim);
            scene[glove].at.y = -0.54;
            arm
        });
        Body { seat: fighter.seat, root, torso, arms, legs, skin: [torso_paint, head_paint], color: main, yaw: 0.0 }
    }

    /// `dt` seconds: the fighters take their places and poses, and the camera follows.
    pub fn step(&mut self, fighters: &[Drawn], dt: f32) {
        self.time += dt;
        let t = self.time;
        // A part of the way at 60 a second is the same part of the way at any rate.
        let ease = |part: f32| 1.0 - (1.0 - part).powf(dt * 60.0);
        for fighter in fighters {
            if !self.bodies.iter().any(|body| body.seat == fighter.seat) {
                let body = self.body(fighter);
                let at = &mut self.scene[body.root].at;
                (at.x, at.z) = (fighter.x as f32, fighter.z as f32);
                self.bodies.push(body);
            }
            let Some(body) = self.bodies.iter_mut().find(|body| body.seat == fighter.seat) else { continue };
            let face = (fighter.yaw.cos()).atan2(fighter.yaw.sin()) as f32;
            let turn = std::f32::consts::TAU;
            body.yaw += ((face - body.yaw + turn / 2.0).rem_euclid(turn) - turn / 2.0) * ease(0.4);
            let root = &mut self.scene[body.root];
            root.at.x += (fighter.x as f32 - root.at.x) * ease(0.5);
            root.at.z += (fighter.z as f32 - root.at.z) * ease(0.5);
            root.rot = gl::turn(0.0, body.yaw, 0.0);

            // The guard.
            let (mut y, mut pitch, mut roll) = (0.0, 0.0, 0.0);
            let mut left = (-1.15, 0.25);
            let mut right = (-1.15, -0.25);
            let mut step = 0.0;
            match fighter.state {
                State::Walking => {
                    step = (t * 9.0).sin() * 0.5;
                    y = (t * 9.0).sin().abs() * 0.04;
                }
                State::Punching => {
                    let out = ((fighter.punch_frame as f32 / 10.0).min(1.0) * std::f32::consts::PI).sin();
                    match fighter.punch {
                        Some(Punch::Uppercut) => {
                            right.0 = -1.15 - out * 1.2;
                            pitch = -out * 0.15;
                        }
                        Some(Punch::Hook) => {
                            left = (-1.4, 0.25 + out * 0.9);
                            roll = out * 0.25;
                        }
                        Some(Punch::Jab) => left.0 = -1.15 - out * 1.3,
                        _ => {
                            right.0 = -1.15 - out * 1.3;
                            pitch = -out * 0.08;
                        }
                    }
                }
                State::Blocking => {
                    left = (-2.0, 0.5);
                    right = (-2.0, -0.5);
                    y = -0.05;
                }
                State::Hit => {
                    pitch = 0.25;
                    left.0 = -0.7;
                    right.0 = -0.7;
                }
                State::Stunned => {
                    roll = (t * 22.0).sin() * 0.12;
                    left.0 = -0.6;
                    right.0 = -0.6;
                }
                State::KnockedOut => {
                    let k = (fighter.state_frame as f32 / 35.0).min(1.0);
                    pitch = k * std::f32::consts::FRAC_PI_2 * 0.92;
                    y = -k * 0.45;
                }
                State::Idle => {
                    y = (t * 2.0).sin() * 0.025;
                    left.0 = -1.15 + (t * 2.0).sin() * 0.04;
                    right.0 = -1.15 + (t * 2.0 + 1.0).sin() * 0.04;
                }
            }
            // Each joint goes a part of the way to where the pose has it.
            let toward = |node: &mut Node, x: f32, z: f32, part: f32| {
                node.rot = node.rot.slerp(gl::turn(x, 0.0, z), part);
            };
            self.scene[body.torso].at.y = 0.9 + y;
            toward(&mut self.scene[body.torso], pitch, roll, ease(0.4));
            toward(&mut self.scene[body.arms[0]], left.0, left.1, ease(0.45));
            toward(&mut self.scene[body.arms[1]], right.0, right.1, ease(0.45));
            toward(&mut self.scene[body.legs[0]], step, 0.0, ease(0.4));
            toward(&mut self.scene[body.legs[1]], -step, 0.0, ease(0.4));

            let flash = if fighter.hit_flash > 0 { (fighter.hit_flash as f32 / 8.0).min(1.0) } else { 0.0 };
            for skin in body.skin {
                self.scene[skin].emissive = hex(0xff2244) * flash * 0.9;
            }
            self.scene[body.skin[0]].color = body.color * if fighter.alive { 1.0 } else { 0.4 };
        }

        self.scene[self.rope].emissive = hex(0x33ccff) * (1.6 + (t * 4.0).sin() * 0.4);
        for sign in &self.signs {
            let raw = (t * sign.speed + sign.phase).sin() * 0.5 + 0.5;
            let light = match sign.pattern {
                2 if raw < 0.15 => 0.04,
                1 => 0.4 + raw * 0.6,
                _ => raw,
            };
            self.scene[sign.material].color = sign.color * light;
        }
        self.follow(fighters, dt);
    }

    /// `CameraRig`: everyone still up in the picture, further off as they spread.
    fn follow(&mut self, fighters: &[Drawn], dt: f32) {
        let mut pool: Vec<&Drawn> = fighters.iter().filter(|f| f.alive).collect();
        if pool.is_empty() {
            pool = fighters.iter().collect();
        }
        if pool.is_empty() {
            return;
        }
        let n = pool.len() as f32;
        let cx = pool.iter().map(|f| f.x as f32).sum::<f32>() / n;
        let cz = pool.iter().map(|f| f.z as f32).sum::<f32>() / n;
        let spread = pool.iter().fold(4.0_f32, |spread, f| spread.max((f.x as f32 - cx).hypot(f.z as f32 - cz) * 2.0));
        let far = (spread * 1.25 + 7.0).clamp(9.0, 22.0);
        let part = ((1.0 - 0.001_f32.powf(dt)) * 1.4).min(1.0);
        self.camera = self.camera.lerp(vec3(cx * 0.6, far * 0.62, cz * 0.6 + far), part);
        self.look = self.look.lerp(vec3(cx, 1.1, cz), part);
    }

    pub fn frame(&self) -> Frame {
        let camera = Camera::new(50.0, 0.1, 120.0).look(self.camera, self.look);
        let view = View::new(self.root, camera)
            .clear(gl::Clear::Color(hex(0x070010)))
            .fog(Fog::Linear { color: hex(0x0a0118), near: 16.0, far: 55.0 })
            .environment(gl::Environment::Of(self.surroundings), 1.0);
        Frame::of(view).tone(Tone::Aces, 1.0).bloom(0.6, 0.4, 0.85)
    }
}
