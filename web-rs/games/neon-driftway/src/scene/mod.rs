//! The road from the driver's seat: `renderer3d.ts` on `games/gl`. Everything but the renderer itself works in a plain
//! `cargo test`.

mod build;
mod textures;

use std::f32::consts::TAU;

use gl::{
    Camera, Clear, Environment, Fog, Frame, Id, Instance, Light, Quat, Scene, Texture, Tone, Vec3, View, hex, place,
    turn, turn_yxz, vec3, vec4,
};
use kit::js::mulberry32;

use crate::engine::assist::{COLOR_SAFE_BOOST, Flags};
use crate::engine::constants::{
    BOOST_MAX, EYE_HEIGHT, EYE_X, EYE_Z, GUARDRAIL_HEIGHT, METRES_PER_DISTANCE, MPS_PER_UNIT, SHOULDER_WIDTH,
    STEER_MAX_LATERAL, V_MAX_BOOST, V_MAX_NORMAL, level, road_half,
};
use crate::engine::game::Engine;
use crate::engine::livery::Livery;
use crate::engine::look;
use crate::engine::tables::Kind;
use crate::ui::PhotoCamera as Camera6;
use build::{Lines, Many, Parts, RAIN_COUNT, STREAK_COUNT};
use textures::{ROAD_TILE, colour};

const BASE_VFOV: f32 = 62.0;
const STEREO_VFOV: f32 = 74.0;
const MIN_HFOV: f32 = 70.0;
const NEAR: f32 = 0.06;
const FAR: f32 = 4200.0;
/// Between the eyes, in metres.
const IPD: f32 = 0.064;
const HEADLIGHT: f32 = 420.0;

const POST_SPACING: f64 = 12.0;
const LAMP_SPACING: f64 = 44.0;
const BUILDING_SPACING: f64 = 34.0;
const ARCH_SPACING: f64 = 95.0;
const PROP_DISTANCE: f64 = 620.0;
const PROP_BEHIND: f64 = 80.0;
/// What the menu's and the pause's still road is drawn at.
/// `MENU_BACKDROP_FPS`, a little short so that a 60 Hz screen keeps every frame.
#[cfg(target_arch = "wasm32")]
const BACKDROP_MS: f64 = 1000.0 / 60.0 - 1.0;

/// What a frame is drawn from, besides the engine.
pub struct Sight {
    pub look: look::Quat,
    /// The car's, for the bob of the head.
    pub speed: f64,
    /// Milliseconds since 1970, for the other cars' way between two words of the hub.
    pub clock: f64,
    pub stereo: bool,
    pub width: f32,
    pub height: f32,
    /// Whether there are pixels to spare for bloom.
    pub bloom: bool,
    /// Photo mode's camera, on top of the seat's.
    pub photo: Option<Camera6>,
}

/// A number from 0 to 1 that a slot of the road always has.
fn hash01(n: f64) -> f64 {
    let x = (n * 127.1 + 311.7).sin() * 43758.5453;
    x - x.floor()
}

fn at(position: Vec3, scale: Vec3) -> Instance {
    Instance::new(place(position, Quat::IDENTITY, scale))
}

fn turned(position: Vec3, x: f32, y: f32, z: f32, scale: Vec3) -> Instance {
    Instance::new(place(position, turn(x, y, z), scale))
}

/// The vertical field of view: fixed on a wide screen, opened on a tall one until the road shows either side.
pub fn field_of_view(width: f32, height: f32, stereo: bool) -> f32 {
    let aspect = if stereo { (width / 2.0).max(1.0) / height } else { width / height };
    let mut fov = if stereo { STEREO_VFOV } else { BASE_VFOV };
    let half = |degrees: f32| (degrees.to_radians() / 2.0).tan();
    if 2.0 * (half(fov) * aspect).atan().to_degrees() < MIN_HFOV {
        fov = 2.0 * (half(MIN_HFOV) / aspect).atan().to_degrees();
    }
    fov.clamp(38.0, 104.0)
}

pub struct Road {
    pub scene: Scene,
    parts: Parts,
    surroundings: Option<Id<Texture>>,
    road_maps: Vec<Id<Texture>>,
    /// The level, the assists' two looks and the livery the scene is dressed in.
    level: u8,
    safe: bool,
    safe_maps: Option<(Id<Texture>, Id<Texture>)>,
    stock_barrier: Option<Id<Texture>>,
    livery: Option<(String, Id<Texture>)>,
    time: f64,
    head_bob: f64,
    lightning: f32,
    lightning_timer: f64,
    bloom: f32,
    dice: i32,
    #[cfg(target_arch = "wasm32")]
    pub renderer: gl::Renderer,
    #[cfg(target_arch = "wasm32")]
    pub governor: gl::Governor,
    pub drawn: f64,
}

impl Road {
    pub fn new() -> Self {
        let mut scene = Scene::new();
        let parts = build::parts(&mut scene);
        #[cfg(target_arch = "wasm32")]
        let governor = gl::Governor::for_device();
        #[cfg(target_arch = "wasm32")]
        let renderer = {
            let mut quality = governor.quality();
            (quality.samples, quality.shadows) = (0, false);
            gl::Renderer::new(quality)
        };
        Self {
            scene,
            parts,
            surroundings: None,
            road_maps: Vec::new(),
            level: 0,
            safe: false,
            safe_maps: None,
            stock_barrier: None,
            livery: None,
            time: 0.0,
            head_bob: 0.0,
            lightning: 0.0,
            lightning_timer: 6.0,
            bloom: 0.5,
            dice: 23,
            #[cfg(target_arch = "wasm32")]
            renderer,
            #[cfg(target_arch = "wasm32")]
            governor,
            drawn: 0.0,
        }
    }

    fn random(&mut self) -> f64 {
        mulberry32(&mut self.dice)
    }

    /// `setLevel`: the colours, the road, the sky and what metal mirrors.
    fn set_level(&mut self, id: u8) {
        self.level = id;
        let level = level(id);
        let v = &level.visuals;
        let (s, p) = (&mut self.scene, &self.parts);
        let uniforms = &mut s[p.sky.material].uniforms;
        uniforms.set("uTop", colour(&v.sky_top));
        uniforms.set("uHorizon", colour(&v.horizon));
        uniforms.set("uBottom", colour(&v.fog_color));
        match &v.sun {
            Some(sun) => {
                s[p.sun.material].color = colour(&sun.color);
                let node = &mut s[p.sun.node];
                node.visible = true;
                node.scale = Vec3::splat(sun.size as f32);
                node.at = vec3(0.0, sun.height as f32 * 2600.0, -2600.0);
            }
            None => s[p.sun.node].visible = false,
        }
        s[p.stars.node].visible = v.stars;

        if let Some(had) = self.surroundings.take() {
            s.drop_texture(had);
        }
        self.surroundings = Some(s.texture(textures::surroundings(level)));
        for had in self.road_maps.drain(..) {
            s.drop_texture(had);
        }
        let (surface, glow) = textures::road(level);
        let (surface, glow) = (s.texture(surface), s.texture(glow));
        self.road_maps = vec![surface, glow];
        let road = &mut s[p.road.material];
        road.map = Some(surface);
        road.emissive_map = Some(glow);
        road.emissive = Vec3::ONE * v.lane_glow as f32;
        road.roughness = 1.0 - v.wetness as f32 * 0.85;
        road.metalness = 0.05 + v.wetness as f32 * 0.65;

        let half = (road_half(level.lanes) + SHOULDER_WIDTH) as f32;
        s[p.road.node].scale.x = half * 2.0;
        s[p.rails[0]].at.x = -half;
        s[p.rails[1]].at.x = half;
        s[p.neons[0].node].at.x = -half + 0.16;
        s[p.neons[1].node].at.x = half - 0.16;
        s[p.rail].color = colour(&v.guardrail_color);
        s[p.posts.material].color = colour(&v.guardrail_color);
        s[p.ground.material].color = colour(&v.shoulder_color);

        // The first accent down the left edge, the second down the right: the sides can be told apart at a glance.
        let neon = v.neon as f32;
        let (first, second) = (colour(&v.accent), colour(&v.accent2));
        s[p.neons[0].material].color = first * neon;
        s[p.neons[1].material].color = second * neon;
        s[p.arches[0].material].color = first * neon;
        s[p.arches[1].material].color = second * neon;
        s[p.lamp_heads.material].color = second * neon * 0.8;
        s[p.lamp_glows.material].color = second;
        s[p.glows.material].color = first * neon * 0.7;
        let buildings = &mut s[p.buildings.material];
        buildings.color = if v.roadside.0 == "neon" { hex(0x1a1533) } else { hex(0x33283f) };
        buildings.emissive = Vec3::ONE * (0.9 + neon * 0.6);
        s[p.rain.one.node].visible = v.rain > 0.0;
        s[p.rain.one.material].opacity = 0.3 + v.rain as f32 * 0.35;
        s[p.windshield].visible = v.rain > 0.0;
    }

    /// Colour-safe: hazards striped and boost pads with chevrons, in a pair that is not red against green.
    fn set_safe(&mut self, on: bool) {
        self.safe = on;
        let (s, p) = (&mut self.scene, &self.parts);
        let maps = on.then(|| {
            *self
                .safe_maps
                .get_or_insert_with(|| (s.texture(textures::safe_hazard()), s.texture(textures::safe_boost())))
        });
        let hazard = maps.map(|m| m.0);
        let stripe = colour(crate::engine::assist::COLOR_SAFE_HAZARD);
        let cones = &mut s[p.cones.material];
        cones.color = if on { Vec3::ONE } else { hex(0xff8a3a) };
        cones.map = hazard;
        cones.emissive = if on { stripe } else { hex(0xff5a1a) } * 1.6;
        let stock = *self
            .stock_barrier
            .get_or_insert_with(|| s[p.barriers.material].map.unwrap_or_else(|| s.texture(textures::barrier())));
        let barriers = &mut s[p.barriers.material];
        barriers.map = Some(hazard.unwrap_or(stock));
        barriers.emissive = if on { stripe } else { hex(0xff4466) } * 0.9;
        let debris = &mut s[p.debris.material];
        debris.color = if on { Vec3::ONE } else { hex(0x8a8a99) };
        debris.map = hazard;
        debris.emissive = if on { stripe } else { hex(0x442255) } * 0.8;
        let pads = &mut s[p.pads.material];
        pads.color = if on { Vec3::ONE } else { hex(0xff8fd0) };
        pads.map = maps.map(|m| m.1);
        s[p.beams.material].color = if on { colour(COLOR_SAFE_BOOST) } else { hex(0xff5cf0) };
    }

    /// `setLivery`: the bonnet and the wheel's hub. The stock car has no paint of its own.
    fn set_livery(&mut self, livery: &Livery) {
        let code = livery.is_custom().then(|| livery.encode());
        if code.as_deref() == self.livery.as_ref().map(|had| had.0.as_str()) {
            return;
        }
        let (s, p) = (&mut self.scene, &self.parts);
        if let Some((_, had)) = self.livery.take() {
            s.drop_texture(had);
        }
        match code {
            Some(code) => {
                let paint = s.texture(textures::livery(livery));
                s[p.hood].map = Some(paint);
                s[p.hood].color = Vec3::ONE;
                s[p.boss].color = colour(&livery.accent1);
                self.livery = Some((code, paint));
            }
            None => {
                s[p.hood].map = None;
                s[p.hood].color = hex(0x00c8ff);
                s[p.boss].color = hex(0x00d5ff);
            }
        }
    }

    /// Moves everything to where the engine says, and gives the picture to draw.
    pub fn frame(&mut self, engine: &Engine, livery: &Livery, sight: &Sight, dt: f64) -> Frame {
        if engine.level_id != self.level {
            self.set_level(engine.level_id);
        }
        if engine.assist.color_safe != self.safe {
            self.set_safe(engine.assist.color_safe);
        }
        self.set_livery(livery);
        self.time += dt;
        let rig = self.car(engine, dt);
        self.roadside(engine);
        self.obstacles(engine);
        self.ghosts(engine, sight.clock);
        self.sparks(engine);
        self.weather(engine, dt);
        self.lighting(engine, rig, dt);
        self.picture(engine.assist, sight, rig)
    }

    fn car(&mut self, engine: &Engine, dt: f64) -> gl::Mat4 {
        let car = &engine.car;
        let calm = engine.assist.calm;
        let shake = if calm { 0.0 } else { 1.0 };
        let fast = car.speed / V_MAX_BOOST;
        self.head_bob += dt * (6.0 + fast * 10.0);
        // The road never moves: its markings scroll, so that what is on it stays put.
        self.scene[self.parts.road.material].uv =
            vec4(1.0, build::ROAD_LENGTH / ROAD_TILE, 0.0, (-(engine.world_z / f64::from(ROAD_TILE)) % 1.0) as f32);
        let steer = (car.vx / STEER_MAX_LATERAL).clamp(-1.0, 1.0) as f32;
        self.scene[self.parts.wheel].rot = turn(1.1, 0.0, -steer * 2.2);
        if self.livery.is_none() {
            self.scene[self.parts.hood].color = colour(&car.body_color);
        }
        let node = &mut self.scene[self.parts.rig];
        node.at = vec3((car.x + engine.shake_x * shake) as f32, (engine.shake_y * shake) as f32, 0.0);
        node.rot = turn(car.pitch as f32, car.yaw as f32, car.roll as f32);
        place(node.at, node.rot, Vec3::ONE)
    }

    /// Where the eye is in the rig: a bob that grows with speed keeps the cabin alive.
    fn eye(&self, speed: f64, flags: Flags) -> Vec3 {
        let bob = if flags.motion_effects_allowed(false) { 0.006 + speed / V_MAX_BOOST * 0.012 } else { 0.0 };
        vec3(EYE_X as f32, (EYE_HEIGHT + self.head_bob.sin() * bob) as f32, EYE_Z as f32)
    }

    fn put(&mut self, many: Many, all: Vec<Instance>) {
        self.scene[many.all].0 = all;
    }

    fn roadside(&mut self, engine: &Engine) {
        let world = engine.world_z;
        let level = level(engine.level_id);
        let half = (road_half(level.lanes) + SHOULDER_WIDTH) as f32;
        let slots = |spacing: f64, ahead: f64| {
            let first = ((world - PROP_BEHIND) / spacing).ceil() as i64;
            let count = ((ahead + PROP_BEHIND) / spacing).floor() as i64;
            (first..first + count).map(move |slot| (slot, -(slot as f64 * spacing - world) as f32))
        };
        let parts = &self.parts;
        let (posts_of, poles_of, heads_of, halos_of, arches_of, buildings_of) =
            (parts.posts, parts.lamp_poles, parts.lamp_heads, parts.lamp_glows, parts.arches, parts.buildings);

        let posts = slots(POST_SPACING, PROP_DISTANCE * 0.55)
            .flat_map(|(_, z)| {
                [-1.0, 1.0].map(|side| at(vec3(side * half, 0.0, z), vec3(0.12, GUARDRAIL_HEIGHT as f32, 0.12)))
            })
            .collect();
        self.put(posts_of, posts);

        let (mut poles, mut heads, mut halos) = (Vec::new(), Vec::new(), Vec::new());
        for (slot, z) in slots(LAMP_SPACING, PROP_DISTANCE) {
            let side = if slot.rem_euclid(2) == 0 { -1.0 } else { 1.0 };
            poles.push(at(vec3(side * (half + 1.6), 0.0, z), vec3(0.16, 8.5, 0.16)));
            heads.push(at(vec3(side * (half + 0.7), 8.2, z), vec3(1.7, 0.22, 0.5)));
            halos.push(at(vec3(side * (half + 0.7), 8.2, z - 0.4), vec3(6.0, 6.0, 1.0)));
        }
        self.put(poles_of, poles);
        self.put(heads_of, heads);
        self.put(halos_of, halos);

        let radius = half + 1.5;
        let mut arches = [Vec::new(), Vec::new()];
        for (slot, z) in slots(ARCH_SPACING, PROP_DISTANCE) {
            arches[slot.rem_euclid(2) as usize].push(at(vec3(0.0, 0.0, z), vec3(radius, radius * 0.55, radius)));
        }
        for (many, all) in arches_of.into_iter().zip(arches) {
            self.put(many, all);
        }

        // The skyline's heights come from the slot, so a stretch of road always looks the same and nothing pops.
        let tall = match level.visuals.roadside.0 {
            "neon" => 40.0,
            "storm" => 24.0,
            _ => 15.0,
        };
        let mut buildings = Vec::new();
        for (slot, z) in slots(BUILDING_SPACING, PROP_DISTANCE) {
            let slot = slot as f64;
            for side in [-1.0_f64, 1.0] {
                let seed = hash01(slot * 2.0 + if side > 0.0 { 1.0 } else { 0.0 });
                let height = 6.0 + seed * tall;
                let offset = 24.0 + hash01(slot * 7.0 + side) * 46.0;
                let size =
                    vec3((8.0 + seed * 12.0) as f32, height as f32, (8.0 + hash01(slot + side * 3.0) * 14.0) as f32);
                let position = vec3(side as f32 * (half + offset as f32), 0.0, z);
                buildings.push(turned(position, 0.0, (seed * 0.4) as f32, 0.0, size));
            }
        }
        self.put(buildings_of, buildings);
    }

    fn obstacles(&mut self, engine: &Engine) {
        let mut cones = Vec::new();
        let mut barriers = Vec::new();
        let mut debris = Vec::new();
        let (mut bodies, mut cabins, mut tails, mut glows, mut signals) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let (mut slicks, mut pads, mut beams, mut orbs) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let blink = (self.time * 12.0).sin() > 0.0;
        for o in engine.obstacles.iter().filter(|o| o.active) {
            // The engine counts ahead as +Z; the camera looks down -Z.
            let (x, z) = (o.x as f32, -o.z as f32);
            let (w, h, l, yaw) = (o.width as f32, o.height as f32, o.length as f32, o.yaw as f32);
            match o.kind {
                Kind::Cone => cones.push(at(vec3(x, 0.0, z), vec3(w, h, w))),
                Kind::Barrier => barriers.push(turned(vec3(x, 0.0, z), 0.0, yaw, 0.0, vec3(w, h, l))),
                Kind::Debris => {
                    debris.push(turned(vec3(x, h * 0.45, z), yaw * 0.7, yaw, yaw * 0.4, vec3(w, h, l)));
                }
                Kind::Puddle | Kind::HydroStrip => slicks.push(at(vec3(x, 0.015, z), vec3(w, 1.0, l))),
                Kind::BoostPad => {
                    pads.push(at(vec3(x, 0.02, z), vec3(w, 1.0, l)));
                    beams.push(at(vec3(x, 1.6, z), vec3(w * 0.8, 3.2, w * 0.8)));
                }
                Kind::AbilitySlowdown => {
                    let time = self.time as f32;
                    let y = 1.1 + (time * 3.0 + o.id as f32).sin() * 0.18;
                    orbs.push(turned(vec3(x, y, z), time * 0.8, time * 1.3, 0.0, Vec3::splat(w)));
                }
                Kind::TrafficSlow | Kind::TrafficLaneChange | Kind::TrafficAggressive | Kind::TrafficTruck => {
                    let truck = o.kind == Kind::TrafficTruck;
                    let body = h * if truck { 0.78 } else { 0.62 };
                    let paint = colour(&o.color);
                    bodies.push(turned(vec3(x, 0.0, z), 0.0, yaw, 0.0, vec3(w, body, l)).tinted(paint));
                    cabins.push(if truck {
                        // A truck's cab sits ahead of the trailer, not on it.
                        turned(vec3(x, 0.0, z - l * 0.42), 0.0, yaw, 0.0, vec3(w * 0.96, h, l * 0.22))
                    } else {
                        turned(vec3(x, body, z + l * 0.05), 0.0, yaw, 0.0, vec3(w * 0.88, h - body, l * 0.46))
                    });
                    // Tail lights face the player: traffic drives away.
                    tails.push(turned(
                        vec3(x, body * 0.6, z + l / 2.0 + 0.02),
                        0.0,
                        yaw,
                        0.0,
                        vec3(w * 0.82, 0.16, 0.06),
                    ));
                    glows.push(turned(vec3(x, 0.03, z), 0.0, yaw, 0.0, vec3(w * 1.5, 1.0, l * 1.2)));
                    if o.signaling && blink {
                        let side = if o.target_lane > o.lane { 1.0 } else { -1.0 };
                        let position = vec3(x + side * w * 0.5, body * 0.62, z + l * 0.3);
                        signals.push(turned(position, 0.0, yaw, 0.0, vec3(0.1, 0.16, 0.5)));
                    }
                }
            }
        }
        let p = &self.parts;
        let into = [
            (p.cones, cones),
            (p.barriers, barriers),
            (p.debris, debris),
            (p.bodies, bodies),
            (p.cabins, cabins),
            (p.tails, tails),
            (p.glows, glows),
            (p.signals, signals),
            (p.slicks, slicks),
            (p.pads, pads),
            (p.beams, beams),
            (p.orbs, orbs),
        ];
        for (many, all) in into {
            self.put(many, all);
        }
    }

    fn ghosts(&mut self, engine: &Engine, clock: f64) {
        for (i, ghost) in self.parts.ghosts.iter_mut().enumerate() {
            let Some(remote) = engine.remote.get(i) else {
                self.scene[ghost.node].visible = false;
                continue;
            };
            // A hundred milliseconds between two words of a car that speaks ten times a second.
            let t = ((clock - remote.last_update) / 100.0).clamp(0.0, 1.0);
            let x = remote.prev_x + (remote.target_x - remote.prev_x) * t;
            let distance = remote.prev_distance + (remote.target_distance - remote.prev_distance) * t;
            let raw = (distance - engine.distance) * METRES_PER_DISTANCE;
            // One that ran away waits at the edge of sight, so that it can still be seen who is ahead.
            let z = -raw.clamp(-90.0, 260.0);
            let node = &mut self.scene[ghost.node];
            node.visible = true;
            node.at = vec3(x as f32, 0.0, z as f32);
            let fade = 1.0 - ((raw.abs() - z.abs()) / 400.0).clamp(0.0, 0.75);
            self.scene[ghost.body].opacity = (0.45 * fade) as f32;
            self.scene[ghost.label.material].opacity = fade as f32;
            if ghost.name != remote.name {
                ghost.name.clone_from(&remote.name);
                if let Some(had) = self.scene[ghost.label.material].map.take() {
                    self.scene.drop_texture(had);
                }
                if let Some(label) = label(&remote.name) {
                    let label = self.scene.texture(label);
                    self.scene[ghost.label.material].map = Some(label);
                    self.scene[ghost.label.node].visible = true;
                }
            }
        }
    }

    fn sparks(&mut self, engine: &Engine) {
        // A point of three.js is so many pixels at a distance: as a square of the world it is this much smaller.
        const SIZE: f32 = 0.22 * 0.6;
        let all = engine
            .particles
            .iter()
            .filter(|p| p.active)
            .map(|p| {
                let fade = if p.max_life > 0.0 { p.life / p.max_life } else { 0.0 };
                at(vec3(p.x as f32, p.y as f32, -p.z as f32), Vec3::splat(SIZE)).tinted(colour(&p.color) * fade as f32)
            })
            .collect();
        self.put(self.parts.sparks, all);
    }

    #[allow(clippy::needless_range_loop)] // Each line is two ends and a seed.
    fn weather(&mut self, engine: &Engine, dt: f64) {
        let v = &level(engine.level_id).visuals;
        let car_x = engine.car.x as f32;
        let speed = (engine.car.speed / V_MAX_NORMAL).clamp(0.0, 1.4);
        let step = dt as f32;

        if v.rain > 0.0 {
            let fall = (26.0 + speed * 20.0) as f32;
            let drift = (engine.car.speed * MPS_PER_UNIT * 0.35) as f32;
            let length = 0.9 + speed as f32 * 2.2;
            let rain = &mut self.parts.rain;
            for i in 0..RAIN_COUNT {
                let seed = self.parts.rain_seeds[i];
                let [a, b] = [2 * i, 2 * i + 1];
                let mut y = rain.points[a].y - fall * step;
                let mut z = rain.points[a].z + drift * step;
                if y < -1.0 || z > 12.0 {
                    y = 11.0 + seed * 8.0;
                    z = -(4.0 + seed * 46.0);
                    rain.points[a].x = car_x + (seed - 0.5) * 32.0;
                    rain.points[b].x = rain.points[a].x;
                }
                (rain.points[a].y, rain.points[a].z) = (y, z);
                (rain.points[b].y, rain.points[b].z) = (y - length, z + length * 0.55);
            }
            send(&mut self.scene, rain);
        }

        // Streaks only once the car is quick.
        let from = V_MAX_NORMAL * 0.62;
        let strength = ((engine.car.speed - from) / (V_MAX_BOOST - from)).clamp(0.0, 1.0) as f32;
        let shown = strength > 0.02 && engine.assist.motion_effects_allowed(false);
        self.scene[self.parts.streaks.one.node].visible = shown;
        if shown {
            self.scene[self.parts.streaks.one.material].opacity = strength * 0.5;
            let rush = 60.0 + strength * 190.0;
            let streaks = &mut self.parts.streaks;
            for i in 0..STREAK_COUNT {
                let (a_seed, b_seed) = self.parts.streak_seeds[i];
                let [a, b] = [2 * i, 2 * i + 1];
                let mut z = streaks.points[a].z + rush * step;
                if z > 6.0 {
                    z = -(40.0 + a_seed * 60.0);
                    let (angle, radius) = (b_seed * TAU, 2.5 + a_seed * 9.0);
                    let at = vec3(car_x + angle.cos() * radius, 1.2 + angle.sin() * radius * 0.5, z);
                    streaks.points[a] = at;
                    streaks.points[b] = at;
                }
                streaks.points[a].z = z;
                streaks.points[b].z = z + 4.0 + strength * 10.0;
            }
            send(&mut self.scene, streaks);
        }

        // Lightning far off on the storm level: never where a full-screen flash is the wrong thing.
        if v.rain > 0.0 && engine.assist.lightning_allowed(false) {
            self.lightning_timer -= dt;
            if self.lightning_timer <= 0.0 {
                self.lightning_timer = 5.0 + self.random() * 11.0;
                self.lightning = 1.0;
            }
            self.lightning = (self.lightning - step * 4.5).max(0.0);
        } else {
            self.lightning = 0.0;
        }
    }

    fn lighting(&mut self, engine: &Engine, rig: gl::Mat4, dt: f64) {
        let level = level(engine.level_id);
        let v = &level.visuals;
        // Headlights carry levels 2 and 3; the first is bright enough without them.
        let wanted = level.headlights_enabled || v.rain > 0.0 || v.ambient < 0.6;
        let strength =
            if level.headlights_enabled { if engine.headlight_flicker_dim { 0.45 } else { 1.0 } } else { 0.7 };
        let p = &self.parts;
        for (side, node) in [-1.0_f32, 1.0].into_iter().zip(p.headlights) {
            self.scene[node].visible = wanted;
            let target_at = rig.transform_point3(vec3(side * 2.2, 0.0, -95.0));
            if let gl::What::Light(Light::Spot { color, target, .. }) = &mut self.scene[node].what {
                *color = hex(0xfff2d0) * (HEADLIGHT * strength);
                *target = target_at;
            }
        }
        if let gl::What::Light(Light::Sky { sky, ground }) = &mut self.scene[p.hemi].what {
            let by = v.ambient as f32 + self.lightning * 1.6;
            (*sky, *ground) = (colour(&v.sky_top) * by, colour(&v.road_color) * by);
        }
        if let gl::What::Light(Light::Sun { color, .. }) = &mut self.scene[p.key].what {
            *color = colour(&v.key_color) * (v.key_light as f32 + self.lightning * 0.8);
        }
        // A crash flashes for a moment after a hit.
        let flash = ((engine.car.invincible_until - engine.elapsed_ms) / 600.0).clamp(0.0, 1.0);
        let power = flash * 260.0 * engine.assist.crash_flash_scale();
        self.scene[p.impact].at = vec3(engine.car.x as f32, 1.4, -2.5);
        if let gl::What::Light(Light::Lamp { color, .. }) = &mut self.scene[p.impact].what {
            *color = hex(0xff9a3c) * power as f32;
        }
        let boosting = engine.car.speed > V_MAX_NORMAL;
        let target = if v.roadside.0 == "neon" { 0.75 } else { 0.45 }
            + if boosting { 0.35 } else { 0.0 }
            + engine.car.boost_meter / BOOST_MAX * 0.1;
        self.bloom += (engine.assist.bloom_target(target) as f32 - self.bloom) * (dt as f32 * 4.0).min(1.0);
    }

    fn picture(&mut self, flags: Flags, sight: &Sight, rig: gl::Mat4) -> Frame {
        let level = level(self.level);
        let v = &level.visuals;
        let q = sight.look;
        let look = Quat::from_xyzw(q.x as f32, q.y as f32, q.z as f32, q.w as f32);
        let (_, rig_turn, _) = rig.to_scale_rotation_translation();
        let mut camera = Camera::new(field_of_view(sight.width, sight.height, sight.stereo), NEAR, FAR);
        camera.at = rig.transform_point3(self.eye(sight.speed, flags));
        camera.rot = rig_turn * look;
        if let Some(p) = sight.photo {
            // Seat-relative: look around, or rise and pull back far enough to frame the bonnet and the road.
            camera = Camera::new(p.fov as f32, NEAR, FAR);
            camera.at = rig.transform_point3(vec3(EYE_X as f32, (EYE_HEIGHT + p.rise) as f32, (EYE_Z + p.back) as f32));
            let rad = |degrees: f64| degrees.to_radians() as f32;
            camera.rot = rig_turn * turn_yxz(rad(p.pitch), rad(p.yaw), rad(p.roll));
        }
        let fog = colour(&v.fog_color);
        let view = |camera: Camera, root, around: Option<Id<Texture>>| {
            let mut view = View::new(root, camera).clear(Clear::Color(fog)).fog(Fog::Linear {
                color: fog,
                near: v.fog_near as f32,
                far: v.fog_far as f32,
            });
            if let Some(around) = around {
                view = view.environment(Environment::Round(around), 1.0);
            }
            view
        };
        let (root, around) = (self.parts.root, self.surroundings);
        if sight.stereo {
            // Two eyes, apart along the camera's own right. No bloom: a phone in a viewer has none to spare.
            let right = camera.rot * Vec3::X * (IPD / 2.0);
            let eye = |sign: f32, from: f32| {
                let mut eye = camera;
                eye.at += right * sign;
                let mut view = view(eye, root, around);
                view.part = Some(vec4(from, 0.0, 0.5, 1.0));
                view
            };
            return Frame::of(eye(-1.0, 0.0)).and(eye(1.0, 0.5)).tone(Tone::Aces, 1.15);
        }
        let frame = Frame::of(view(camera, root, around)).tone(Tone::Aces, 1.15);
        if sight.bloom { frame.bloom(self.bloom, 0.7, 0.85) } else { frame }
    }
}

/// Lines that moved, sent to the card again.
fn send(scene: &mut Scene, lines: &Lines) {
    scene[lines.geometry].positions.clone_from(&lines.points);
}

/// A name over a car: words need the browser's own canvas.
#[cfg(target_arch = "wasm32")]
fn label(name: &str) -> Option<Texture> {
    let said: String = name.chars().take(12).collect();
    Some(Texture::drawn(256, 64, |pen| {
        pen.set_fill_style_str("rgba(0,0,0,0.55)");
        pen.fill_rect(0.0, 0.0, 256.0, 64.0);
        pen.set_fill_style_str("#e8f6ff");
        pen.set_font("bold 30px system-ui, sans-serif");
        pen.set_text_align("center");
        pen.set_text_baseline("middle");
        let _ = pen.fill_text(&said, 128.0, 34.0);
    }))
}

#[cfg(not(target_arch = "wasm32"))]
fn label(_name: &str) -> Option<Texture> {
    None
}

/// The frame the page asks for: moves the scene on and draws it.
#[cfg(target_arch = "wasm32")]
pub fn draw(game: &mut crate::ui::Driftway, on: &kit::browser::Canvas) {
    let now = kit::browser::now();
    let still = game.backdrop();
    let wanted = game.photo.as_mut().and_then(|photo| photo.wanted.take());
    let road = game.road.get_or_insert_with(|| Box::new(Road::new()));
    // A still road behind the menus is drawn less often, unless the reader's head moves it or the canvas is new.
    if still && !on.fresh && wanted.is_none() && now - road.drawn < BACKDROP_MS {
        return;
    }
    let dt = if road.drawn > 0.0 { ((now - road.drawn) / 1000.0).min(0.1) } else { 0.0 };
    road.drawn = now;
    if !still && road.governor.tick(now) {
        let mut quality = road.governor.quality();
        (quality.samples, quality.shadows) = (0, false);
        road.renderer.quality = quality;
    }
    let sight = Sight {
        look: game.look.quat,
        speed: game.engine.car.speed,
        clock: js_sys::Date::now(),
        stereo: game.view_mode == crate::ui::View::Vr,
        width: on.width as f32,
        height: on.height as f32,
        bloom: road.renderer.quality.scale > 1.0,
        photo: game.photo.as_ref().map(|photo| photo.camera),
    };
    let frame = road.frame(&game.engine, &game.livery.livery, &sight, dt);
    if let Some(filter) = wanted {
        // One picture at up to twice the screen's pixels, never past what a texture holds (`photoPixelRatio`).
        let ratio = (on.scale * 2.0).min(4096.0 / on.width.max(on.height).max(1.0)).max(1.0);
        let (width, height) = (on.element.width(), on.element.height());
        on.element.set_width((on.width * ratio).round() as u32);
        on.element.set_height((on.height * ratio).round() as u32);
        road.renderer.draw(on, &mut road.scene, &frame);
        crate::ui::device::snapshot(on.element.as_ref(), filter);
        on.element.set_width(width);
        on.element.set_height(height);
    }
    let drawn = road.renderer.draw(on, &mut road.scene, &frame);
    game.lost = !drawn && !road.renderer.missing();
    if road.renderer.missing() {
        game.device.webgl = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::game::{Input, Phase};

    /// A run of each level moves the whole scene without a card to draw it.
    #[test]
    fn every_level_is_dressed_and_moved() {
        let mut road = Road::new();
        for id in [1, 2, 3] {
            let mut engine = Engine::default();
            engine.start_level(id, 7);
            engine.state = Phase::Playing;
            engine.car.hp = 1000;
            let input = Input { up: true, boost: true, ..Input::default() };
            let sight = Sight {
                look: look::Quat::IDENTITY,
                speed: 0.0,
                clock: 0.0,
                stereo: id == 3,
                width: 400.0,
                height: 800.0,
                bloom: true,
                photo: (id == 2).then(Camera6::default),
            };
            for _ in 0..600 {
                engine.update(1.0 / 60.0, &input);
                let frame = road.frame(&engine, &Livery::default(), &sight, 1.0 / 60.0);
                assert_eq!(frame.views.len(), if id == 3 { 2 } else { 1 });
            }
            assert!(!road.scene[road.parts.posts.all].0.is_empty());
        }
        assert!(field_of_view(400.0, 800.0, false) > BASE_VFOV);
        assert!((field_of_view(1600.0, 900.0, false) - BASE_VFOV).abs() < 1e-6);
    }
}
