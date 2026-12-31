//! The effects the simulation's effect events ask for (render/entities/effects.ts): particle systems by name, bullet
//! tracers, impacts by surface, explosions with scorch decals, heal beams, muzzle flashes and gibs.
//!
//! The particle simulation itself is the loadout's (lib/tf2-loadout/particles), reached through [`ParticleSim`].
//! Particles live in Source space. Systems are pooled per name and capped; one-shots far from the camera are not
//! spawned and loops there stop simulating. Tracers are one instanced draw of camera-facing streaks, decals one
//! instanced draw of quads laid on the hit plane, kept in a ring.

use crate::entities::common::{LightProbe, World};
use crate::entities::draw::DrawList;
use crate::entities::math::{
    Mat4, QUAT_IDENTITY, Quat, Rng, SOURCE_UNIT, V3, add, compose, cross, decompose, length, normalize, position,
    quat_axis, quat_between, quat_mul, quat_normalize, scale, src_to_three, sub, three_to_src,
};
use crate::entities::model_asset::ModelLibrary;
use crate::entities::model_instance::ModelInstance;
use source_formats::math::Vec3;
use source_sim::events::{EffectEvent, EffectKind};
use std::collections::HashMap;

pub use tf2_loadout::particles::draw::{Look as CardLook, STRIDE as CARD_STRIDE};

pub const MAX_LIVE_SYSTEMS: usize = 64;
/// System names `unusual:<effect id>[:<suffix>]` are unusual effects from the loadout channel.
pub const UNUSUAL_PREFIX: &str = "unusual:";
/// Source units: one-shots farther than this are skipped, loops stop simulating.
pub const LOD_DISTANCE: f64 = 3000.0;
pub const MAX_DECALS: usize = 128;
pub const MAX_TRACERS: usize = 64;
pub const TRACER_SPEED: f64 = 7000.0;
pub const TRACER_LENGTH: f64 = 220.0;
pub const TRACER_WIDTH: f64 = 1.4;
/// Longest a one-shot may emit before it is stopped, and live after that.
const ONE_SHOT_EMIT_MAX: f64 = 3.0;
const DRAIN_MAX: f64 = 5.0;
/// Seconds a one-shot may wait for its bundle to load.
const ONE_SHOT_WAIT: f64 = 0.5;
const GIB_LIFETIME: f64 = 10.0;
const GRAVITY: f64 = 800.0;
const TF_TEAM_BLUE: i32 = 3;

/// Systems worth loading before they are first needed.
pub const PRELOAD_SYSTEMS: &[&str] = &[
    "ExplosionCore_Wall",
    "ExplosionCore_MidAir",
    "ExplosionCore_buildings",
    "rockettrail",
    "critical_rocket_red",
    "critical_rocket_blue",
    "pipebombtrail_red",
    "pipebombtrail_blue",
    "stickybombtrail_red",
    "stickybombtrail_blue",
    "muzzle_scattergun",
    "muzzle_shotgun",
    "muzzle_minigun",
    "muzzle_pistol",
    "muzzle_smg",
    "muzzle_sniperrifle",
    "muzzle_revolver",
    "muzzle_sentry",
    "muzzle_sentry2",
    "impact_concrete",
    "impact_metal",
    "impact_wood",
    "impact_dirt",
    "blood_impact_red_01",
    "flamethrower",
    "flamethrower_blue",
    "medicgun_beam_red",
    "medicgun_beam_blue",
    "burningplayer_red",
    "burningplayer_blue",
];

/// The bullet impact system for a surface's name.
pub fn impact_system_for(surface: Option<&str>) -> &'static str {
    let s = surface.unwrap_or("").to_lowercase();
    let any = |words: &[&str]| words.iter().any(|w| s.contains(w));
    if any(&["metal", "grate", "vent", "chain", "pipe", "canister", "computer", "combine", "solidmetal"]) {
        "impact_metal"
    } else if any(&["wood", "crate", "plank", "ladder"]) {
        "impact_wood"
    } else if any(&["dirt", "grass", "sand", "gravel", "mud", "snow", "foliage", "antlion"]) {
        "impact_dirt"
    } else if s.is_empty() || any(&["concrete", "brick", "rock", "stone", "tile", "plaster", "default"]) {
        "impact_concrete"
    } else {
        "impact_generic_burst"
    }
}

// Decal kinds (drawn by the shader).
pub const DECAL_SCORCH: f32 = 0.0;
pub const DECAL_BULLET: f32 = 1.0;
pub const DECAL_BLOOD: f32 = 2.0;

/// The decal shader for `gl` (multiplied into the world).
pub const DECAL_VERTEX_SHADER: &str = include_str!("particles/decal.vert");
pub const DECAL_FRAGMENT_SHADER: &str = include_str!("particles/decal.frag");
pub const CARD_VERTEX_SHADER: &str = include_str!("particles/card.vert");
pub const CARD_FRAGMENT_SHADER: &str = include_str!("particles/card.frag");

/// A control point of a particle system, in Source space.
#[derive(Clone, Copy, Debug)]
pub struct ControlPoint {
    pub position: V3,
    pub previous: V3,
    pub rotation: Quat,
    pub previous_rotation: Quat,
}

impl Default for ControlPoint {
    fn default() -> Self {
        ControlPoint {
            position: [0.0; 3],
            previous: [0.0; 3],
            rotation: QUAT_IDENTITY,
            previous_rotation: QUAT_IDENTITY,
        }
    }
}

/// One particle as it is drawn.
#[derive(Clone, Copy, Debug)]
pub struct Sprite {
    /// Source units.
    pub position: V3,
    pub size: f64,
    /// Radians.
    pub rotation: f64,
    /// Linear colour and opacity.
    pub color: [f32; 4],
    pub additive: bool,
}

/// A picture of a card's material.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CardPicture {
    /// A file of the game's asset folder.
    pub file: String,
    /// Numbers, not colours.
    pub data: bool,
    pub repeats: [bool; 2],
    pub nearest: bool,
    pub mips: bool,
}

/// The cards of one renderer of a system.
#[derive(Clone, Debug)]
pub struct CardBatch {
    pub look: CardLook,
    /// The first picture, the second and the ramp.
    pub pictures: [Option<CardPicture>; 3],
    /// The pictures of its other frames, so that none is missing when its turn comes.
    pub ahead: Vec<CardPicture>,
    pub scroll: [f64; 2],
    pub alpha: f64,
    /// [`CARD_STRIDE`] numbers for each card.
    pub cards: Vec<f32>,
}

/// One running particle system.
pub trait ParticleSim {
    /// The point of an index, made if it is not there.
    fn point(&mut self, index: usize) -> &mut ControlPoint;
    /// The bundle's schema: `attachment`, `control_point_<n>`.
    fn schema(&self, key: &str) -> Option<&str>;
    fn advance(&mut self, dt: f64);
    /// What is alive, to draw.
    fn sprites(&self, _out: &mut Vec<Sprite>) {}
    /// What is alive as textured cards, seen from `eye_at` by a camera turned `eye_turn` (both the renderer's).
    fn cards(&self, _eye_at: [f64; 3], _eye_turn: [f64; 4], _out: &mut Vec<CardBatch>) {}
    fn stop_emission(&mut self);
    fn live_particles(&self) -> usize;
    /// Whether every emitter that ends has ended.
    fn emitters_finished(&self) -> bool;
    /// Back to the start, for another use.
    fn reset(&mut self);
}

/// What a bundle is now.
pub enum Loaded<S> {
    Loading,
    Missing,
    Ready(S),
}

/// Makes systems by name, loading their bundles as they are asked for.
pub trait ParticleSource {
    type Sim: ParticleSim;
    fn create(&mut self, system: &str) -> Loaded<Self::Sim>;
}

/// What effects ask of the entities.
pub trait EffectHost {
    /// An entity's attachment (or origin, for an empty name) in the renderer's space.
    fn attachment(&self, entity: i32, name: &str) -> Option<Mat4>;
    fn team(&self, entity: i32) -> i32;
}

/// Where an effect is, and what it follows.
#[derive(Clone, Debug, Default)]
pub struct FxPlacement {
    pub pos: Option<Vec3>,
    /// Orients control point 0.
    pub normal: Option<Vec3>,
    /// Follow an entity, at an attachment when given.
    pub entity: Option<i32>,
    pub attachment: Option<String>,
    /// The second control point: a position, or an entity.
    pub cp1: Option<Vec3>,
    pub cp1_entity: Option<i32>,
    pub cp1_attachment: Option<String>,
    /// Control points 0 to 7 at the attachments the bundle's schema names, looked up as `<prefix><name>`.
    pub schema_prefix: Option<String>,
    /// Constant control points (a value, not a place: the killstreak colour).
    pub cps: Vec<(usize, Vec3)>,
}

struct Fx<S> {
    system: String,
    sim: S,
    place: FxPlacement,
    key: Option<String>,
    viewmodel: bool,
    age: f64,
    stopped: bool,
    /// Control point 0, for the level of detail.
    at: V3,
}

struct Tracer {
    start: V3,
    dir: V3,
    length: f64,
    t: f64,
    color: [f32; 3],
}

#[derive(Clone, Copy, Debug)]
pub struct TracerInstance {
    pub matrix: Mat4,
    pub color: [f32; 3],
}

#[derive(Clone, Copy, Debug)]
pub struct DecalInstance {
    pub matrix: Mat4,
    pub kind: f32,
    pub fade: f32,
    pub seed: f32,
}

/// A sprite system, streaks or decals to draw.
pub enum EffectDraw<'a> {
    Particles { system: &'a str, sim: &'a dyn ParticleSim, viewmodel: bool },
    Tracers(&'a [TracerInstance]),
    Decals(&'a [DecalInstance]),
}

struct Gib {
    inst: ModelInstance,
    pos: V3,
    vel: V3,
    rot: Quat,
    spin: V3,
    age: f64,
    floor: f64,
    probe: LightProbe,
}

/// Gib models asked for and not here yet.
struct GibRequest {
    prefix: String,
    origin: Vec3,
    force: f64,
    paths: Option<Vec<String>>,
}

/// The GL-to-Source axis turn: Source (x, y, z) is the renderer's (z, x, y).
const GL_TO_SOURCE: Quat = [0.5, 0.5, 0.5, 0.5];

fn gl_to_source(p: V3) -> V3 {
    let v = three_to_src(p);
    [v.x, v.y, v.z]
}

fn arr(v: Vec3) -> V3 {
    [v.x, v.y, v.z]
}

/// A control point rotation whose +X (Source forward) points along a surface normal.
fn normal_rotation(n: Vec3) -> Quat {
    quat_between([1.0, 0.0, 0.0], normalize(arr(n)))
}

pub struct EffectSystem<P: ParticleSource> {
    pub particles: Option<P>,
    /// Systems alive at once.
    pub budget: usize,
    /// sv_gravity as the server replicates it: gibs fall by it.
    pub gravity: f64,
    live: Vec<Fx<P::Sim>>,
    pool: HashMap<String, Vec<P::Sim>>,
    /// Loops waiting for their bundle.
    pending: Vec<(String, String, FxPlacement, bool)>,
    /// One-shots waiting for theirs.
    waiting: Vec<(String, FxPlacement, bool, f64)>,
    tracers: Vec<Tracer>,
    decals: Vec<DecalInstance>,
    decal_next: usize,
    debris: Vec<Gib>,
    gib_requests: Vec<GibRequest>,
    streaks: Vec<TracerInstance>,
    /// The camera in Source space.
    camera: V3,
    pub rng: Rng,
}

impl<P: ParticleSource> EffectSystem<P> {
    pub fn new(particles: Option<P>) -> Self {
        EffectSystem {
            particles,
            budget: MAX_LIVE_SYSTEMS,
            gravity: GRAVITY,
            live: Vec::new(),
            pool: HashMap::new(),
            pending: Vec::new(),
            waiting: Vec::new(),
            tracers: Vec::new(),
            decals: Vec::new(),
            decal_next: 0,
            debris: Vec::new(),
            gib_requests: Vec::new(),
            streaks: Vec::new(),
            camera: [0.0; 3],
            rng: Rng::default(),
        }
    }

    pub fn live_systems(&self) -> usize {
        self.live.len()
    }
    pub fn tracer_count(&self) -> usize {
        self.tracers.len()
    }
    pub fn decals(&self) -> &[DecalInstance] {
        &self.decals
    }
    pub fn gib_count(&self) -> usize {
        self.debris.len()
    }

    fn distance(&self, p: V3) -> f64 {
        length(sub(p, self.camera))
    }

    /// A system that plays once, then drains and returns to the pool.
    pub fn one_shot(&mut self, system: &str, place: FxPlacement, viewmodel: bool, host: &dyn EffectHost) {
        if !viewmodel && place.pos.is_some_and(|p| self.distance(arr(p)) > LOD_DISTANCE) {
            return;
        }
        self.spawn(system, place, None, viewmodel, host);
    }

    /// A looping system under `key` until `stop(key)`.
    pub fn loop_(&mut self, key: &str, system: &str, place: FxPlacement, viewmodel: bool, host: &dyn EffectHost) {
        if let Some(fx) = self.live.iter_mut().find(|f| f.key.as_deref() == Some(key) && !f.stopped)
            && fx.system == system
        {
            fx.place = place;
            return;
        }
        self.stop(key);
        self.spawn(system, place, Some(key.to_owned()), viewmodel, host);
    }

    /// Stops a loop; what it emitted drains away.
    pub fn stop(&mut self, key: &str) {
        self.pending.retain(|p| p.0 != key);
        for fx in &mut self.live {
            if fx.key.as_deref() == Some(key) {
                fx.key = None;
                stop_emission(fx);
            }
        }
    }

    pub fn is_looping(&self, key: &str) -> bool {
        self.live.iter().any(|f| f.key.as_deref() == Some(key)) || self.pending.iter().any(|p| p.0 == key)
    }

    fn take(&mut self, system: &str) -> Loaded<P::Sim> {
        if let Some(mut sim) = self.pool.get_mut(system).and_then(Vec::pop) {
            sim.reset();
            return Loaded::Ready(sim);
        }
        match &mut self.particles {
            Some(p) => p.create(system),
            None => Loaded::Missing,
        }
    }

    fn spawn(&mut self, system: &str, place: FxPlacement, key: Option<String>, viewmodel: bool, host: &dyn EffectHost) {
        if self.particles.is_none() {
            return;
        }
        if self.live.len() >= self.budget && self.live.iter().all(|f| f.key.is_some()) {
            return;
        }
        match self.take(system) {
            Loaded::Ready(sim) => self.start(system, sim, place, key, viewmodel, host),
            // Loops wait for their bundle; one-shots wait a moment, then are dropped.
            Loaded::Loading => match key {
                Some(key) => {
                    self.pending.retain(|p| p.0 != key);
                    self.pending.push((key, system.to_owned(), place, viewmodel));
                }
                None => {
                    if self.waiting.len() < 32 {
                        self.waiting.push((system.to_owned(), place, viewmodel, 0.0));
                    }
                }
            },
            Loaded::Missing => {}
        }
    }

    fn start(
        &mut self,
        system: &str,
        sim: P::Sim,
        place: FxPlacement,
        key: Option<String>,
        viewmodel: bool,
        host: &dyn EffectHost,
    ) {
        if self.live.len() >= self.budget {
            // Retire the oldest one-shot.
            let Some(victim) = self.live.iter().position(|f| f.key.is_none()) else { return };
            self.retire(victim);
        }
        let mut fx =
            Fx { system: system.to_owned(), sim, place, key, viewmodel, age: 0.0, stopped: false, at: [0.0; 3] };
        place_fx(&mut fx, true, host);
        self.live.push(fx);
    }

    fn retire(&mut self, at: usize) {
        let fx = self.live.remove(at);
        let list = self.pool.entry(fx.system).or_default();
        if list.len() < 8 {
            list.push(fx.sim);
        }
    }

    /// A bullet tracer from `start` to `end`.
    pub fn tracer(&mut self, start: Vec3, end: Vec3, team: i32, crit: bool) {
        let s = src_to_three(start);
        let d = sub(src_to_three(end), s);
        let len = length(d);
        if len < 1e-3 {
            return;
        }
        if self.tracers.len() >= MAX_TRACERS {
            self.tracers.remove(0);
        }
        let color = match (crit, team == TF_TEAM_BLUE) {
            (true, true) => [0.4, 0.6, 1.6],
            (true, false) => [1.6, 0.4, 0.3],
            (false, _) => [1.4, 1.1, 0.6],
        };
        self.tracers.push(Tracer { start: s, dir: scale(d, 1.0 / len), length: len, t: 0.0, color });
    }

    /// A decal on a surface, sized in Source units.
    pub fn decal(&mut self, kind: f32, pos: Vec3, normal: Vec3, size: f64) {
        let n = normalize([normal.y, normal.z, normal.x]);
        if length(n) < 0.7 {
            return;
        }
        let p = add(src_to_three(pos), scale(n, 0.3 * SOURCE_UNIT));
        let up = if n[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let xa = normalize(cross(up, n));
        let ya = cross(n, xa);
        let angle = self.rng.next_f64() * std::f64::consts::TAU;
        let (s, c) = angle.sin_cos();
        let sz = size * SOURCE_UNIT;
        let x = scale(add(scale(xa, c), scale(ya, s)), sz);
        let y = scale(add(scale(ya, c), scale(xa, -s)), sz);
        let instance =
            DecalInstance { matrix: basis(x, y, n, p), kind, fade: 1.0, seed: (self.rng.next_f64() * 100.0) as f32 };
        if self.decal_next < self.decals.len() {
            self.decals[self.decal_next] = instance;
        } else {
            self.decals.push(instance);
        }
        self.decal_next = (self.decal_next + 1) % MAX_DECALS;
    }

    /// Player gibs: every gib model of the class, flung; a crit bursts too.
    pub fn gibs(&mut self, class: &str, origin: Vec3, crit: bool, host: &dyn EffectHost) {
        self.request_gibs(format!("models/player/gibs/{class}gib"), origin, 1.0);
        if crit {
            let pos = Some(Vec3 { z: origin.z + 40.0, ..origin });
            self.one_shot("ExplosionCore_MidAir", FxPlacement { pos, ..Default::default() }, false, host);
        }
    }

    /// Building gibs, from the building's model.
    pub fn building_gibs(&mut self, model: &str, origin: Vec3) {
        let lower = model.to_lowercase();
        let Some(rest) = lower.split_once("models/buildables/").map(|p| p.1) else { return };
        let Some(stem) = rest.strip_suffix(".mdl").or_else(|| rest.split_once(".mdl").map(|p| p.0)) else { return };
        if stem.is_empty() || !stem.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return;
        }
        let base = stem.strip_suffix("_light").or_else(|| stem.strip_suffix("_heavy")).unwrap_or(stem);
        let name = match base {
            "dispenser_lvl2" | "dispenser_lvl3" => "dispenser",
            other => other,
        };
        self.request_gibs(format!("models/buildables/gibs/{name}_gib"), origin, 0.7);
    }

    fn request_gibs(&mut self, prefix: String, origin: Vec3, force: f64) {
        self.gib_requests.push(GibRequest { prefix, origin, force, paths: None });
    }

    fn spawn_gibs(&mut self, models: &mut ModelLibrary) {
        if !models.index_loaded() {
            return;
        }
        let rng = &mut self.rng;
        let debris = &mut self.debris;
        self.gib_requests.retain_mut(|req| {
            let paths = req.paths.get_or_insert_with(|| {
                let mut p = models.paths_with_prefix(&req.prefix);
                p.truncate(12);
                p
            });
            paths.retain(|path| match models.peek(path) {
                crate::entities::model_asset::Peek::Loading => true,
                crate::entities::model_asset::Peek::Absent => false,
                crate::entities::model_asset::Peek::Ready(asset) => {
                    debris.push(new_gib(ModelInstance::new(asset, false), req.origin, req.force, rng));
                    false
                }
            });
            !paths.is_empty()
        });
    }

    fn update_gibs(&mut self, dt: f64, time: f64, world: Option<&dyn World>) {
        let gravity = self.gravity;
        self.debris.retain_mut(|g| {
            g.age += dt;
            if g.age > GIB_LIFETIME {
                return false;
            }
            g.vel[2] -= gravity * dt;
            let mut next = add(g.pos, scale(g.vel, dt));
            let v = |p: V3| Vec3 { x: p[0], y: p[1], z: p[2] };
            let mut hit = false;
            match world.map(|w| w.trace_box(v(g.pos), v(next), 0.0)) {
                Some(Some(tr)) => {
                    if tr.fraction < 1.0 {
                        let n = arr(tr.normal);
                        let vn = crate::entities::math::dot(g.vel, n);
                        g.vel = scale(add(g.vel, scale(n, -1.4 * vn)), 0.6);
                        g.pos = add(arr(tr.end_pos), n);
                        hit = true;
                    }
                }
                _ => {
                    if next[2] < g.floor + 2.0 {
                        next[2] = g.floor + 2.0;
                        g.vel = [g.vel[0] * 0.6, g.vel[1] * 0.6, g.vel[2].abs() * 0.35];
                        hit = true;
                    }
                }
            }
            if !hit {
                g.pos = next;
            } else {
                g.spin = scale(g.spin, 0.6);
            }
            let speed = length(g.spin);
            if speed * speed > 1e-6 {
                g.rot = quat_normalize(quat_mul(g.rot, quat_axis(normalize(g.spin), speed * dt)));
            }
            // Source position, the turn applied in model space.
            g.inst.root = compose(src_to_three(v(g.pos)), g.rot, [1.0; 3]);
            g.inst.look.alpha = if g.age > GIB_LIFETIME - 1.0 { (GIB_LIFETIME - g.age) as f32 } else { 1.0 };
            g.probe.update(world, time, &mut g.inst.look, v(g.pos), 8.0, false);
            g.inst.update_matrices();
            true
        });
    }

    /// One simulation effect event.
    pub fn handle(&mut self, ev: &EffectEvent, host: &dyn EffectHost) {
        let at = |pos: Vec3, normal: Option<Vec3>| FxPlacement { pos: Some(pos), normal, ..Default::default() };
        let system = ev.system.as_deref().unwrap_or("");
        match ev.kind {
            EffectKind::Particle => {
                if system.is_empty() {
                    return;
                }
                match (ev.entity, ev.value) {
                    (Some(e), Some(1.0)) => {
                        let place = FxPlacement {
                            entity: Some(e),
                            attachment: ev.attachment.clone(),
                            pos: Some(ev.pos),
                            ..Default::default()
                        };
                        self.loop_(&format!("p:{e}:{system}"), system, place, false, host);
                    }
                    (Some(e), Some(0.0)) => self.stop(&format!("p:{e}:{system}")),
                    _ => {
                        let attached = ev.attachment.as_ref().is_some_and(|a| !a.is_empty());
                        let place = FxPlacement {
                            entity: if attached { ev.entity } else { None },
                            attachment: ev.attachment.clone(),
                            ..at(ev.pos, ev.normal)
                        };
                        self.one_shot(system, place, false, host);
                    }
                }
            }
            EffectKind::MuzzleFlash => {
                if !system.is_empty() {
                    let place = FxPlacement {
                        entity: ev.entity,
                        attachment: Some(ev.attachment.clone().unwrap_or_else(|| "muzzle".to_owned())),
                        ..at(ev.pos, None)
                    };
                    self.one_shot(system, place, false, host);
                }
            }
            EffectKind::Tracer => {
                let team = ev.team.unwrap_or_else(|| ev.entity.map_or(0, |e| host.team(e)));
                // Tracers start at the shooter's muzzle when it is drawn.
                let muzzle = ev
                    .entity
                    .and_then(|e| host.attachment(e, ev.attachment.as_deref().unwrap_or("muzzle")))
                    .map(|m| three_to_src(position(&m)));
                let start = muzzle.or(ev.start).unwrap_or(ev.pos);
                self.tracer(start, ev.end.unwrap_or(ev.pos), team, ev.value.unwrap_or(0.0) >= 2.0);
            }
            EffectKind::Impact => {
                let system = impact_system_for(ev.material.as_deref());
                self.one_shot(system, at(ev.pos, ev.normal), false, host);
                if let Some(n) = ev.normal {
                    self.decal(DECAL_BULLET, ev.pos, n, 4.0);
                }
            }
            EffectKind::Blood => self.one_shot("blood_impact_red_01", at(ev.pos, ev.normal), false, host),
            EffectKind::Explosion => {
                let system = match (system, ev.normal) {
                    ("", Some(_)) => "ExplosionCore_Wall",
                    ("", None) => "ExplosionCore_MidAir",
                    (s, _) => s,
                };
                self.one_shot(system, at(ev.pos, ev.normal), false, host);
            }
            EffectKind::Decal => {
                if let Some(n) = ev.normal {
                    let lower = system.to_lowercase();
                    let (kind, size) = if lower.contains("scorch") {
                        (DECAL_SCORCH, 64.0)
                    } else if lower.contains("blood") {
                        (DECAL_BLOOD, 24.0)
                    } else {
                        (DECAL_BULLET, 4.0)
                    };
                    self.decal(kind, ev.pos, n, size);
                }
            }
            EffectKind::Beam => self.beam(ev, host),
            EffectKind::Spark => {
                let normal = ev.normal.unwrap_or(Vec3 { x: 0.0, y: 0.0, z: 1.0 });
                self.one_shot("impact_metal", at(ev.pos, Some(normal)), false, host);
            }
            EffectKind::Gibs if system.contains("buildables") => self.building_gibs(system, ev.pos),
            // Crit text, shake, fade and ragdoll are the HUD's, the camera's and the player renderer's.
            _ => {}
        }
    }

    fn beam(&mut self, ev: &EffectEvent, host: &dyn EffectHost) {
        let system = ev.system.as_deref().unwrap_or("");
        let entity = ev.entity.unwrap_or(0);
        let target = ev.value.unwrap_or(0.0) as i32;
        let place = |attachment: &str| FxPlacement {
            entity: ev.entity,
            attachment: Some(attachment.to_owned()),
            pos: Some(ev.pos),
            cp1_entity: Some(target),
            cp1_attachment: Some("chest".to_owned()),
            ..Default::default()
        };
        if system == "dispenser_heal_stop" {
            self.stop(&format!("beam:{entity}:{target}"));
        } else if system.starts_with("dispenser_heal") {
            self.loop_(&format!("beam:{entity}:{target}"), system, place("heal_origin"), false, host);
        } else {
            // Medi Gun: value is the target, 0 stops.
            let key = format!("beam:{entity}");
            if target == 0 {
                self.stop(&key);
            } else {
                self.loop_(&key, system, place("muzzle"), false, host);
            }
        }
    }

    /// One frame. `camera` is in the renderer's space.
    pub fn update(
        &mut self,
        dt: f64,
        time: f64,
        camera: V3,
        host: &dyn EffectHost,
        world: Option<&dyn World>,
        models: &mut ModelLibrary,
    ) {
        self.camera = gl_to_source(camera);
        // Loops whose bundle arrived.
        for (key, system, place, viewmodel) in std::mem::take(&mut self.pending) {
            self.spawn(&system, place, Some(key), viewmodel, host);
        }
        for (system, place, viewmodel, age) in std::mem::take(&mut self.waiting) {
            let age = age + dt;
            match self.take(&system) {
                Loaded::Ready(sim) => self.start(&system, sim, place, None, viewmodel, host),
                Loaded::Loading if age < ONE_SHOT_WAIT => self.waiting.push((system, place, viewmodel, age)),
                _ => {}
            }
        }
        let mut i = self.live.len();
        while i > 0 {
            i -= 1;
            let eye = self.camera;
            let fx = &mut self.live[i];
            fx.age += dt;
            if fx.key.is_none() && !fx.stopped && fx.age > ONE_SHOT_EMIT_MAX {
                stop_emission(fx);
            }
            place_fx(fx, false, host);
            if length(sub(fx.at, eye)) <= LOD_DISTANCE {
                fx.sim.advance(dt);
            }
            let ended = fx.stopped || fx.key.is_none();
            let done =
                ended && fx.age > 0.25 && (fx.sim.live_particles() == 0 || fx.age > ONE_SHOT_EMIT_MAX + DRAIN_MAX);
            if done && (fx.stopped || fx.sim.emitters_finished()) {
                self.retire(i);
            }
        }
        self.update_tracers(dt, camera);
        self.spawn_gibs(models);
        self.update_gibs(dt, time, world);
    }

    fn update_tracers(&mut self, dt: f64, camera: V3) {
        let length_gl = TRACER_LENGTH * SOURCE_UNIT;
        let width = TRACER_WIDTH * SOURCE_UNIT;
        let streaks = &mut self.streaks;
        streaks.clear();
        self.tracers.retain_mut(|t| {
            t.t += TRACER_SPEED * SOURCE_UNIT * dt;
            let head = t.t.min(t.length);
            let tail = (t.t - length_gl).max(0.0);
            if tail >= t.length {
                return false;
            }
            let a = add(t.start, scale(t.dir, tail));
            let side = scale(normalize(cross(t.dir, sub(camera, a))), width);
            let normal = normalize(cross(t.dir, side));
            streaks.push(TracerInstance { matrix: basis(scale(t.dir, head - tail), side, normal, a), color: t.color });
            true
        });
    }

    /// Stops every effect following an entity (it was removed).
    pub fn stop_entity(&mut self, id: i32) {
        let follows = |p: &FxPlacement| p.entity == Some(id) || p.cp1_entity == Some(id);
        let keys: Vec<String> = self.live.iter().filter(|f| follows(&f.place)).filter_map(|f| f.key.clone()).collect();
        for key in keys {
            self.stop(&key);
        }
        self.pending.retain(|p| p.2.entity != Some(id));
    }

    /// Where an effect under `key` has its first control point (Source space).
    pub fn loop_origin(&self, key: &str) -> Option<V3> {
        self.live.iter().find(|f| f.key.as_deref() == Some(key)).map(|f| f.at)
    }

    /// Hands what is alive to the drawing.
    pub fn draw(&self, list: &mut dyn DrawList) {
        if !self.decals.is_empty() {
            list.effect(EffectDraw::Decals(&self.decals));
        }
        for fx in &self.live {
            if fx.viewmodel || self.distance(fx.at) <= LOD_DISTANCE {
                list.effect(EffectDraw::Particles { system: &fx.system, sim: &fx.sim, viewmodel: fx.viewmodel });
            }
        }
        if !self.streaks.is_empty() {
            list.effect(EffectDraw::Tracers(&self.streaks));
        }
        for g in &self.debris {
            g.inst.draw(list, false);
        }
    }

    pub fn clear(&mut self) {
        self.live.clear();
        self.pool.clear();
        self.pending.clear();
        self.waiting.clear();
        self.tracers.clear();
        self.streaks.clear();
        self.debris.clear();
        self.gib_requests.clear();
    }
}

fn basis(x: V3, y: V3, z: V3, p: V3) -> Mat4 {
    Mat4([x[0], x[1], x[2], 0.0, y[0], y[1], y[2], 0.0, z[0], z[1], z[2], 0.0, p[0], p[1], p[2], 1.0])
}

fn new_gib(inst: ModelInstance, origin: Vec3, force: f64, rng: &mut Rng) -> Gib {
    let a = rng.next_f64() * std::f64::consts::TAU;
    let sp = (150.0 + rng.next_f64() * 250.0) * force;
    let (s, c) = a.sin_cos();
    let z = origin.z + 30.0 + rng.next_f64() * 30.0;
    let up = (250.0 + rng.next_f64() * 300.0) * force;
    let axis = normalize([rng.next_f64(), rng.next_f64(), rng.next_f64()]);
    let rot = quat_axis(axis, rng.next_f64() * 6.0);
    let spin = [rng.next_f64() - 0.5, rng.next_f64() - 0.5, rng.next_f64() - 0.5];
    Gib {
        inst,
        pos: [origin.x + c * 8.0, origin.y + s * 8.0, z],
        vel: [c * sp, s * sp, up],
        rot,
        spin: scale(spin, 14.0),
        age: 0.0,
        floor: origin.z,
        probe: LightProbe::default(),
    }
}

fn stop_emission<S: ParticleSim>(fx: &mut Fx<S>) {
    if !fx.stopped {
        fx.stopped = true;
        fx.sim.stop_emission();
    }
}

/// Moves control points to the effect's placement.
fn place_fx<S: ParticleSim>(fx: &mut Fx<S>, first: bool, host: &dyn EffectHost) {
    let p = &fx.place;
    let sim = &mut fx.sim;
    let mut placed = false;
    let follow = |sim: &mut S, i: usize, m: &Mat4| {
        let (pos, rot, _) = decompose(m);
        let cp = sim.point(i);
        cp.position = gl_to_source(pos);
        cp.rotation = quat_mul(GL_TO_SOURCE, rot);
    };
    let settle = |cp: &mut ControlPoint| {
        cp.previous = cp.position;
        cp.previous_rotation = cp.rotation;
    };
    if let (Some(prefix), Some(entity)) = (&p.schema_prefix, p.entity) {
        for i in 0..8 {
            let key = if i == 0 { "attachment".to_owned() } else { format!("control_point_{i}") };
            let Some(name) = sim.schema(&key).filter(|n| !n.is_empty()) else { continue };
            let name = format!("{prefix}{}", name.to_lowercase());
            let Some(m) = host.attachment(entity, &name) else { continue };
            follow(sim, i, &m);
            if first {
                settle(sim.point(i));
            }
            placed |= i == 0;
        }
    }
    for &(i, v) in &p.cps {
        let cp = sim.point(i);
        cp.position = arr(v);
        cp.previous = cp.position;
    }
    if !placed
        && let Some(entity) = p.entity
        && let Some(m) = host.attachment(entity, p.attachment.as_deref().unwrap_or(""))
    {
        follow(sim, 0, &m);
        placed = true;
    }
    if !placed && let Some(pos) = p.pos {
        let cp = sim.point(0);
        cp.position = arr(pos);
        if let Some(n) = p.normal {
            cp.rotation = normal_rotation(n);
        }
    }
    if p.cp1.is_some() || p.cp1_entity.is_some() {
        let held = p.cp1_entity.and_then(|e| host.attachment(e, p.cp1_attachment.as_deref().unwrap_or("")));
        let cp = sim.point(1);
        match (held, p.cp1) {
            (Some(m), _) => cp.position = gl_to_source(position(&m)),
            (None, Some(v)) => cp.position = arr(v),
            _ => {}
        }
        if first {
            settle(cp);
        }
    }
    let cp0 = sim.point(0);
    if first {
        settle(cp0);
    }
    fx.at = cp0.position;
}
