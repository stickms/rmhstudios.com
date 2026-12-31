//! The fighters (`arena/{Fighter,SkeletalFighter,SourceFighter,StickFighter,FighterTrappings}.tsx`,
//! `arena/useFighterMotion.ts` and `render/fighter/{clips,clipDriver,stateMachine,locomotion,damp,reactionPose}.ts`):
//! the chosen model of another game where the site holds it, else the Y-Bot, else a figure of sticks.

use std::collections::{HashMap, HashSet};

use gl::load::Loader;
use gl::{Blend, Clip, Id, Material, Mixer, Node, Path, Quat, Scene, Side, Vec3, hex, shape, vec3};
use serde::Deserialize;

use super::impact::{Bus, Kind};
use super::rig::{self, Family};
use super::{SCENE, color};
use crate::engine::fighter::State;
use crate::engine::{DEFAULT_MODEL, Punch, fighter_def, model};
use crate::net::session::Drawn;

const HEIGHT: f32 = 1.8;
const RIG_FILE: &str = "/kowloon/fighter/ybot.glb";
const ANIMS: &str = "/api/tf2-loadout/models/anims.json";

// The clips, by their place in `SCENE.clips` (`CLIP_KEYS`).
const IDLE: usize = 0;
const WALK: usize = 1;
const STRAFE: usize = 2;
const JAB: usize = 3;
const BLOCK: usize = 7;
const HIT: usize = 8;
const STUNNED: usize = 9;
const KO: usize = 10;
const DANCE: usize = 11;

fn one_shot(clip: usize) -> bool {
    !SCENE.clips[clip].loops
}

/// `resolveClip`.
pub fn clip_of(state: State, punch: Option<Punch>) -> usize {
    match state {
        State::Walking => WALK,
        State::Punching => JAB + punch.map_or(0, |punch| punch as usize),
        State::Blocking => BLOCK,
        State::Hit => HIT,
        State::Stunned => STUNNED,
        State::KnockedOut => KO,
        State::Idle => IDLE,
    }
}

/// Seconds to blend from one clip into another.
pub fn blend_time(from: Option<usize>, to: usize) -> f32 {
    let Some(from) = from else { return 0.1 };
    let fade = SCENE.clips[to].fade as f32;
    if one_shot(to) {
        match (to, one_shot(from)) {
            (KO, _) => 0.12,
            (_, true) => 0.09,
            _ => fade.max(0.06),
        }
    } else if one_shot(from) {
        fade.max(0.22)
    } else {
        fade.max(0.2)
    }
}

#[derive(Default)]
pub struct Driver {
    pub current: Option<usize>,
    pending: Option<usize>,
    pending_for: f32,
    time: f32,
    progress: f32,
    punch_frame: i32,
}

pub struct Drive {
    pub want: usize,
    pub progress: f32,
    pub punch_frame: i32,
    pub punching: bool,
    /// Of a walk or a shuffle; below 0 backwards.
    pub pace: Option<f32>,
}

impl Driver {
    /// One step: `dt` already slowed by a hit's freeze. `actions` has the mixer's number for each clip.
    pub fn update(&mut self, scene: &mut Scene, mixer: &mut Mixer, actions: &[Option<usize>], input: &Drive, dt: f32) {
        let want = input.want;
        let mut target = self.current;
        if Some(want) == self.current {
            (self.pending, self.pending_for) = (None, 0.0);
        } else if self.current.is_none_or(|now| one_shot(want) || one_shot(now)) {
            (target, self.pending, self.pending_for) = (Some(want), None, 0.0);
        } else {
            // One loop into another: not for a stray frame.
            if self.pending != Some(want) {
                (self.pending, self.pending_for) = (Some(want), 0.0);
            }
            self.pending_for += dt.max(0.0);
            if self.pending_for >= 0.07 {
                (target, self.pending, self.pending_for) = (Some(want), None, 0.0);
            }
        }
        let action = |clip: Option<usize>| clip.and_then(|clip| actions.get(clip).copied().flatten());
        if let (Some(clip), Some(next)) = (target, action(target)) {
            if Some(clip) != self.current {
                if one_shot(clip) {
                    mixer.restart(next);
                    let next = mixer.get_mut(next);
                    (next.loops, next.holds) = (false, true);
                    self.time = 0.0;
                }
                // A loop goes on from where it was.
                let kept = mixer.get(next).time;
                match action(self.current).filter(|prev| *prev != next) {
                    Some(prev) => mixer.cross(prev, next, blend_time(self.current, clip)),
                    None => {
                        mixer.restart(next).weight = 1.0;
                    }
                }
                if !one_shot(clip) {
                    mixer.get_mut(next).time = kept;
                }
                self.current = Some(clip);
                self.progress = 0.0;
                self.punch_frame = input.punch_frame;
            } else if one_shot(clip) {
                // The same punch again.
                let dropped = input.progress < self.progress - 0.3;
                let refired = input.punching && input.punch_frame < self.punch_frame - 1;
                if dropped || refired {
                    mixer.restart(next).weight = 1.0;
                    self.time = 0.0;
                }
            }
        }
        if let (Some(clip), Some(active)) = (self.current, action(self.current)) {
            let active = mixer.get_mut(active);
            active.speed = input.pace.filter(|p| *p != 0.0 && (clip == WALK || clip == STRAFE)).unwrap_or(1.0);
            if one_shot(clip) {
                let goal = input.progress.clamp(0.0, 1.0);
                if goal >= self.time {
                    if dt > 0.0 {
                        self.time += (goal - self.time) * (1.0 - (-40.0 * dt).exp());
                    }
                } else {
                    self.time = goal;
                }
                active.paused = true;
                active.time = self.time * active.clip().duration;
            } else {
                active.paused = false;
            }
        }
        self.progress = input.progress;
        self.punch_frame = input.punch_frame;
        mixer.update(scene, dt.max(0.0));
    }
}

pub fn damp(current: f32, target: f32, lambda: f32, dt: f32) -> f32 {
    if dt > 0.0 { current + (target - current) * (1.0 - (-lambda * dt).exp()) } else { current }
}

pub fn damp_angle(current: f32, target: f32, lambda: f32, dt: f32) -> f32 {
    let turn = std::f32::consts::TAU;
    let d = (target - current + turn / 2.0).rem_euclid(turn) - turn / 2.0;
    current + d * if dt > 0.0 { 1.0 - (-lambda * dt).exp() } else { 0.0 }
}

/// The clip and pace of a moving fighter: (clip, pace).
pub fn locomotion(forward: f32, left: f32, strafes: bool) -> (usize, f32) {
    let speed = forward.hypot(left);
    if speed.partial_cmp(&0.15) != Some(std::cmp::Ordering::Greater) {
        return (WALK, 1.0);
    }
    if strafes && left.abs() > forward.abs() * 1.1 {
        return (STRAFE, (speed / 1.9).clamp(0.6, 2.1) * if left >= 0.0 { 1.0 } else { -1.0 });
    }
    let backward = forward < 0.0 && forward.abs() >= left.abs() * 0.8;
    (WALK, (speed / 2.4).clamp(0.6, 2.1) * if backward { -1.0 } else { 1.0 })
}

/// Where a fighter stands and how it moves, smoothed (`useFighterMotion`).
#[derive(Default)]
struct Motion {
    at: (f32, f32),
    placed: bool,
    yaw: f32,
    velocity: (f32, f32),
    pitch: f32,
    roll: f32,
    bounce: f32,
    clock: f32,
    driver: Driver,
}

/// One fighter as it is to be drawn.
#[derive(Clone, Debug)]
pub struct Shown {
    pub now: Drawn,
    pub color: u32,
    pub accent: u32,
}

impl Shown {
    pub fn of(now: Drawn) -> Self {
        let def = fighter_def(now.class);
        Self { color: color(&def.color), accent: color(&def.accent), now }
    }
}

// ---- Files ----------------------------------------------------------------------------------------------------------

struct Loaded {
    prefab: gl::gltf::Prefab,
    hull: Option<(Vec3, Vec3)>,
    skinned: bool,
}

#[derive(Deserialize)]
struct Extras {
    #[serde(default)]
    scenes: Vec<SceneExtras>,
}
#[derive(Deserialize)]
struct SceneExtras {
    extras: Option<Notes>,
}
#[derive(Deserialize)]
struct Notes {
    source: Option<Hull>,
    skinned: Option<bool>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Hull {
    hull_min: Option<[f32; 3]>,
    hull_max: Option<[f32; 3]>,
}

/// The scene's own notes in a `.glb` (`userData`): the model's hull.
fn notes(bytes: &[u8]) -> (Option<(Vec3, Vec3)>, bool) {
    let read = || {
        let length = bytes.get(12..16).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)?;
        let text = std::str::from_utf8(bytes.get(20..20 + length)?).ok()?;
        kit::json::read::<Extras>(text.trim_end_matches(['\0', ' ']))?.scenes.into_iter().next()?.extras
    };
    let Some(notes) = read() else { return (None, true) };
    let hull = notes.source.and_then(|h| Some((Vec3::from(h.hull_min?), Vec3::from(h.hull_max?))));
    (hull, notes.skinned != Some(false))
}

/// The model files, each asked for once (and once more if it did not come) and shared by who is drawn with it.
#[derive(Default)]
pub struct Library {
    pub loader: Loader,
    asked: HashMap<String, u8>,
    failed: HashSet<String>,
    models: HashMap<String, Loaded>,
    clips: HashMap<String, Clip>,
    anims: Option<HashMap<String, Vec<String>>>,
    /// Addresses whose file is one clip, and what bone's drift over the floor it loses.
    as_clip: HashMap<String, String>,
}

impl Library {
    fn want(&mut self, url: &str) {
        if !self.asked.contains_key(url) {
            self.asked.insert(url.to_owned(), 0);
            self.loader.fetch(url);
        }
    }

    fn want_clip(&mut self, url: &str, hips: &str) {
        self.as_clip.insert(url.to_owned(), hips.to_owned());
        self.want(url);
    }

    pub fn has_failed(&self, url: &str) -> bool {
        self.failed.contains(url)
    }

    /// Takes in what came.
    pub fn take(&mut self, scene: &mut Scene) {
        for (url, bytes) in self.loader.arrived() {
            let ok = bytes.is_some_and(|bytes| self.read(scene, &url, &bytes));
            if ok {
                continue;
            }
            // Once more: a blip of the network must not cost the fighter for the whole match.
            match self.asked.get_mut(&url) {
                Some(tries) if *tries == 0 => {
                    *tries = 1;
                    self.loader.fetch(&url);
                }
                _ => {
                    self.failed.insert(url);
                }
            }
        }
    }

    fn read(&mut self, scene: &mut Scene, url: &str, bytes: &[u8]) -> bool {
        if url.starts_with(ANIMS) {
            #[derive(Deserialize)]
            struct Index {
                clips: HashMap<String, Vec<String>>,
            }
            let index = std::str::from_utf8(bytes).ok().and_then(kit::json::read::<Index>);
            self.anims = Some(index.map(|i| i.clips).unwrap_or_default());
            return true;
        }
        let path = url.split('?').next().unwrap_or(url);
        let beside = path.rfind('/').map_or("", |at| &path[..=at]);
        let Ok(mut file) = gl::gltf::read(bytes, beside) else { return false };
        if let Some(hips) = self.as_clip.get(url) {
            if file.clips.is_empty() {
                return false;
            }
            let mut clip = file.clips.swap_remove(0);
            // The rules own where a fighter stands: no drift over the floor.
            for track in &mut clip.tracks {
                if track.path == Path::At && (track.node.contains("Hips") || &track.node == hips) {
                    for value in &mut track.values {
                        (value.x, value.z) = (0.0, 0.0);
                    }
                }
            }
            self.clips.insert(url.to_owned(), clip);
            return true;
        }
        for texture in &mut file.textures {
            texture.anisotropy = 4.0;
        }
        let (hull, skinned) = notes(bytes);
        self.models.insert(url.to_owned(), Loaded { prefab: file.keep(scene), hull, skinned });
        true
    }
}

fn clip_url(clip: usize) -> String {
    ["/kowloon/fighter/", &SCENE.clips[clip].file].concat()
}

// ---- Bodies ---------------------------------------------------------------------------------------------------------

/// Posed bounds under `meshes` (`Box3.setFromObject`), or with `bind` as the file has the corners.
fn bounds(scene: &Scene, meshes: &[Id<Node>], bind: bool) -> (Vec3, Vec3) {
    let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for id in meshes {
        let node = &scene[*id];
        let gl::What::Mesh(geometry, _) = node.what else { continue };
        let geometry = &scene[geometry];
        let bones: Option<Vec<gl::Mat4>> = node.skin.filter(|_| !bind).map(|skin| {
            let skin = &scene[skin];
            skin.joints.iter().zip(&skin.inverse).map(|(joint, inverse)| scene[*joint].world * *inverse).collect()
        });
        for (i, corner) in geometry.positions.iter().enumerate() {
            let placed = match (&bones, geometry.joints.get(i), geometry.weights.get(i)) {
                (Some(bones), Some(joints), Some(weights)) => (0..4)
                    .filter_map(|k| Some(bones.get(usize::from(joints[k]))?.transform_point3(*corner) * weights[k]))
                    .sum(),
                _ => node.world.transform_point3(*corner),
            };
            (low, high) = (low.min(placed), high.max(placed));
        }
    }
    (low, high)
}

pub struct Skinned {
    actor: gl::gltf::Actor,
    mixer: Mixer,
    actions: Vec<Option<usize>>,
    /// Its own materials, for the flash, and their colour.
    materials: Vec<Id<Material>>,
    ybot: bool,
    /// The clips still on their way: (clip, address).
    waiting: Vec<(usize, String)>,
    hips: String,
}

pub struct Stick {
    torso: Id<Node>,
    arms: [Id<Node>; 2],
    legs: [Id<Node>; 2],
    skin: [Id<Material>; 2],
}

enum Body {
    /// Its files are on their way: a shadow and a nameplate alone.
    Waiting,
    Skinned(Box<Skinned>),
    Stick(Stick),
}

pub struct Fighter {
    pub seat: u8,
    pub model: &'static str,
    pub root: Id<Node>,
    /// Takes the squash and the lean.
    host: Id<Node>,
    shadow: Id<Node>,
    ring: Option<(Id<Node>, Id<Material>)>,
    body: Body,
    motion: Motion,
    color: u32,
    /// A dance the player asked for, seen on this device alone.
    pub dancing: bool,
}

/// Where a model of another game is: None while the site has not said what it holds, `Some(None)` when it has not.
pub type Sources<'a> = dyn Fn(&str) -> Option<Option<String>> + 'a;

fn solid_mesh(scene: &mut Scene, parent: Id<Node>, geometry: gl::Geometry, material: Id<Material>) -> Id<Node> {
    let geometry = scene.geometry(geometry);
    scene.add(parent, Node::mesh(geometry, material).solid())
}

impl Fighter {
    pub fn new(scene: &mut Scene, parent: Id<Node>, shown: &Shown) -> Self {
        let root = scene.add(parent, Node::group());
        let host = scene.add(root, Node::group());
        let flat = -std::f32::consts::FRAC_PI_2;
        let black = scene.material(Material::basic(Vec3::ZERO).clear(0.35));
        let circle = scene.geometry(shape::circle(0.42, 16));
        let shadow = scene.add(root, Node::mesh(circle, black).at(0.0, 0.01, 0.0).turned(flat, 0.0, 0.0));
        let at = &mut scene[root].at;
        (at.x, at.z) = (shown.now.x as f32, shown.now.z as f32);
        Self {
            seat: shown.now.seat,
            model: shown.now.model,
            root,
            host,
            shadow,
            ring: None,
            body: Body::Waiting,
            motion: Motion::default(),
            color: shown.color,
            dancing: false,
        }
    }

    pub fn ready(&self) -> bool {
        !matches!(self.body, Body::Waiting)
    }

    pub fn is_skinned(&self) -> bool {
        matches!(self.body, Body::Skinned(_))
    }

    pub fn remove(&self, scene: &mut Scene) {
        if let Body::Skinned(body) = &self.body {
            body.actor.remove(scene);
            for material in &body.materials {
                scene.drop_material(*material);
            }
        }
        scene.remove(self.root);
    }

    /// Makes the body once its files are here.
    fn make(
        &mut self,
        scene: &mut Scene,
        library: &mut Library,
        sources: &Sources,
        shown: &Shown,
        shade: Option<Id<gl::Shader>>,
    ) {
        let def = model(self.model);
        if def.id.0 != DEFAULT_MODEL {
            let Some(url) = sources(self.model) else { return };
            if let Some(url) = url.filter(|url| !library.has_failed(url)) {
                library.want(&url);
                if library.models.contains_key(&url) {
                    let family = def.family.and_then(|f| Family::of(&f));
                    if let Some(family) = family {
                        let tf2 = def.tf2.map(|body| body.0.trim_start_matches("class_").to_owned());
                        self.make_source(scene, library, &url, family, shown, shade);
                        if let Some(cls) = tf2 {
                            self.want_walk(library, &cls);
                        }
                        return;
                    }
                } else {
                    return;
                }
            }
        }
        if library.has_failed(RIG_FILE) {
            self.make_stick(scene, shown);
            return;
        }
        library.want(RIG_FILE);
        for clip in [IDLE, WALK] {
            library.want_clip(&clip_url(clip), "mixamorigHips");
        }
        if [IDLE, WALK].iter().any(|clip| library.has_failed(&clip_url(*clip))) {
            self.make_stick(scene, shown);
            return;
        }
        if library.models.contains_key(RIG_FILE)
            && [IDLE, WALK].iter().all(|c| library.clips.contains_key(&clip_url(*c)))
        {
            self.make_ybot(scene, library, shown, shade);
        }
    }

    /// Each mesh a material of its own, so that two seats flash apart.
    fn own_materials(scene: &mut Scene, meshes: &[Id<Node>], shade: Option<Id<gl::Shader>>) -> Vec<Id<Material>> {
        let mut own: Vec<(Id<Material>, Id<Material>)> = Vec::new();
        for id in meshes {
            let gl::What::Mesh(geometry, had) = scene[*id].what else { continue };
            let material = own.iter().find(|(of, _)| *of == had).map(|(_, new)| *new).unwrap_or_else(|| {
                let mut copy = scene[had].clone();
                copy.shader = shade.or(copy.shader);
                let new = scene.material(copy);
                own.push((had, new));
                new
            });
            let node = &mut scene[*id];
            node.what = gl::What::Mesh(geometry, material);
            node.culled = false;
        }
        own.into_iter().map(|(_, new)| new).collect()
    }

    fn make_ybot(&mut self, scene: &mut Scene, library: &mut Library, shown: &Shown, shade: Option<Id<gl::Shader>>) {
        let Some(loaded) = library.models.get(RIG_FILE) else { return };
        let actor = loaded.prefab.spawn(scene, self.host);
        scene.settle(self.host);
        let (low, high) = bounds(scene, &actor.meshes, false);
        let size = if high.y > low.y { HEIGHT / (high.y - low.y) } else { 1.0 };
        scene[actor.root].scale = Vec3::splat(size);
        let materials = Self::own_materials(scene, &actor.meshes, shade);
        for material in &materials {
            scene[*material].color = hex(shown.color);
        }
        // The band round the head and the belt.
        let trim = scene.material(Material::standard(hex(shown.accent)));
        for (bone, radius, tube) in [("mixamorigHead", 0.12, 0.03), ("mixamorigHips", 0.16, 0.04)] {
            if let Some(bone) = scene.find(actor.root, bone) {
                let node = solid_mesh(scene, bone, shape::torus(radius, tube, 6, 12), trim);
                scene[node].rot = gl::turn(std::f32::consts::FRAC_PI_2, 0.0, 0.0);
            }
        }
        let mut mixer = Mixer::new(actor.root);
        let mut actions = vec![None; SCENE.clips.len()];
        for clip in [IDLE, WALK] {
            if let Some(had) = library.clips.get(&clip_url(clip)) {
                actions[clip] = Some(mixer.add(scene, had.clone()));
            }
        }
        // The rest come behind it; a move whose clip is not here holds the pose.
        let waiting: Vec<(usize, String)> = (0..SCENE.clips.len())
            .filter(|clip| ![IDLE, WALK, STRAFE].contains(clip))
            .map(|clip| (clip, clip_url(clip)))
            .collect();
        for (_, url) in &waiting {
            library.want_clip(url, "mixamorigHips");
        }
        let hips = "mixamorigHips".to_owned();
        let body = Skinned { actor, mixer, actions, materials, ybot: true, waiting, hips };
        self.body = Body::Skinned(Box::new(body));
        self.motion = Motion::default();
    }

    fn make_source(
        &mut self,
        scene: &mut Scene,
        library: &mut Library,
        url: &str,
        family: Family,
        shown: &Shown,
        shade: Option<Id<gl::Shader>>,
    ) {
        let Some(loaded) = library.models.get(url) else { return };
        // Scale, then a turn that puts the skeleton's left on +X, then the file's own frame.
        let scaled = scene.add(self.host, Node::group());
        let turned = scene.add(scaled, Node::group());
        let framed = scene.add(turned, Node::group());
        let actor = loaded.prefab.spawn(scene, framed);
        scene.settle(actor.root);
        let frame = rig::model_frame(loaded.hull, loaded.skinned, bounds(scene, &actor.meshes, true));
        scene[framed].rot = frame;
        // The host leans and squashes: measure the model while it stands straight.
        let (rot, scale) = (scene[self.host].rot, scene[self.host].scale);
        (scene[self.host].rot, scene[self.host].scale) = (Quat::IDENTITY, Vec3::ONE);
        let yaw = scene[self.root].rot;
        scene[self.root].rot = Quat::IDENTITY;
        scene.settle(self.root);
        let probe = rig::resolve(scene, actor.root, family);
        let (l, r) = (probe[rig::UPPER_ARM_L].or(probe[rig::THIGH_L]), probe[rig::UPPER_ARM_R].or(probe[rig::THIGH_R]));
        if let (Some(l), Some(r)) = (l, r) {
            let yaw = rig::lateral_yaw(rig::world_at(scene, l), rig::world_at(scene, r));
            scene[turned].rot = gl::turn(0.0, yaw, 0.0);
            scene.settle(self.root);
        }
        let (low, high) = bounds(scene, &actor.meshes, false);
        let size = if high.y > low.y { HEIGHT / (high.y - low.y) } else { 1.0 };
        scene[scaled].scale = Vec3::splat(size);
        scene.settle(self.root);
        // Feet on the floor.
        let (low, _) = bounds(scene, &actor.meshes, false);
        scene[scaled].at.y -= low.y - rig::world_at(scene, self.root).y;
        scene.settle(self.root);

        let materials = Self::own_materials(scene, &actor.meshes, shade);
        let mut clips = rig::source_clips(scene, probe, HEIGHT, size);
        rig::apply_fists(scene, &mut clips, actor.root, family);
        let mut mixer = Mixer::new(actor.root);
        let actions = clips.into_iter().map(|clip| clip.map(|clip| mixer.add(scene, clip))).collect();
        (scene[self.host].rot, scene[self.host].scale, scene[self.root].rot) = (rot, scale, yaw);
        let hips = probe[rig::HIPS].map(|id| scene[id].name.clone()).unwrap_or_default();
        let body = Skinned {
            actor: gl::gltf::Actor { root: scaled, nodes: actor.nodes, meshes: actor.meshes },
            mixer,
            actions,
            materials,
            ybot: false,
            waiting: Vec::new(),
            hips,
        };
        self.body = Body::Skinned(Box::new(body));
        self.motion = Motion::default();

        // The skin keeps its own colours, so the seat's is a ring on the floor.
        let paint = scene.material(Material::basic(hex(shown.color)).clear(0.85));
        let ring = scene.geometry(shape::ring(0.5, 0.58, 32));
        let flat = -std::f32::consts::FRAC_PI_2;
        let node = scene.add(self.root, Node::mesh(ring, paint).at(0.0, 0.02, 0.0).turned(flat, 0.0, 0.0));
        self.ring = Some((node, paint));
    }

    /// The game's own run for a TF2 class, when the site holds it.
    fn want_walk(&mut self, library: &mut Library, cls: &str) {
        let index = [ANIMS, "?v=", &SCENE.builder.to_string()].concat();
        library.want(&index);
        let Body::Skinned(body) = &mut self.body else { return };
        body.waiting.push((WALK, ["walk:", cls].concat()));
    }

    /// `StickFighter`: +Z is where it punches, +Y up.
    fn make_stick(&mut self, scene: &mut Scene, shown: &Shown) {
        let paint =
            |scene: &mut Scene, color: u32| scene.material(Material::standard(hex(color)).rough(0.6).metal(0.2));
        let limb = paint(scene, shown.color);
        let trim = paint(scene, shown.accent);
        let torso_paint = paint(scene, shown.color);
        let head_paint = paint(scene, shown.accent);
        let legs = [-0.16, 0.16].map(|x| {
            let leg = scene.add(self.host, Node::group().at(x, 0.78, 0.0));
            let node = solid_mesh(scene, leg, shape::cylinder(0.07, 0.05, 0.78, 6), limb);
            scene[node].at.y = -0.39;
            leg
        });
        let torso = scene.add(self.host, Node::group().at(0.0, 0.9, 0.0));
        for (geometry, material, y) in [
            (shape::cylinder(0.13, 0.18, 0.62, 7), torso_paint, 0.28),
            (shape::cylinder(0.19, 0.19, 0.08, 8), trim, 0.0),
            (shape::sphere(0.2, 10, 8), head_paint, 0.78),
        ] {
            let node = solid_mesh(scene, torso, geometry, material);
            scene[node].at.y = y;
        }
        let tail = solid_mesh(scene, torso, shape::cuboid(0.06, 0.02, 0.22), limb);
        scene[tail].at = vec3(0.0, 0.82, -0.18);
        scene[tail].rot = gl::turn(0.4, 0.0, 0.0);
        let arms = [-0.26, 0.26].map(|x| {
            let arm = scene.add(torso, Node::group().at(x, 0.5, 0.0));
            let node = solid_mesh(scene, arm, shape::cylinder(0.055, 0.045, 0.52, 6), limb);
            scene[node].at.y = -0.26;
            let glove = solid_mesh(scene, arm, shape::sphere(0.1, 8, 6), trim);
            scene[glove].at.y = -0.54;
            arm
        });
        self.body = Body::Stick(Stick { torso, arms, legs, skin: [torso_paint, head_paint] });
    }

    /// Clips that came since.
    fn learn(&mut self, scene: &mut Scene, library: &mut Library) {
        let Body::Skinned(body) = &mut self.body else { return };
        let builder = SCENE.builder.to_string();
        let mut new = Vec::new();
        let playing = self.motion.driver.current;
        let hips = body.hips.clone();
        body.waiting.retain_mut(|(clip, url)| {
            if let Some(cls) = url.strip_prefix("walk:") {
                let Some(index) = &library.anims else { return true };
                let have = index.get(cls);
                let found = ["run_melee", "run_primary", "run_secondary"]
                    .into_iter()
                    .find(|name| have.is_some_and(|have| have.iter().any(|had| had == name)));
                let Some(name) = found else { return false };
                *url = ["/api/tf2-loadout/models/anim_", cls, "_", name, ".glb?v=", &builder].concat();
                library.want_clip(url, &hips);
                return true;
            }
            if library.has_failed(url) {
                return false;
            }
            // Not in the middle of a stride.
            let Some(had) = library.clips.get(url).filter(|_| !(url.contains("/anim_") && playing == Some(WALK)))
            else {
                return true;
            };
            new.push((*clip, had.clone()));
            false
        });
        for (clip, had) in new {
            body.actions[clip] = Some(body.mixer.add(scene, had));
        }
    }

    /// One frame. `dt` in seconds, `now` in milliseconds.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        scene: &mut Scene,
        library: &mut Library,
        sources: &Sources,
        shown: &Shown,
        bus: &Bus,
        dt: f32,
        now: f64,
        shade: Option<Id<gl::Shader>>,
    ) {
        self.color = shown.color;
        if matches!(self.body, Body::Waiting) {
            self.make(scene, library, sources, shown, shade);
        }
        self.learn(scene, library);
        let rf = &shown.now;
        let dt = dt.clamp(0.0, 0.05) * bus.time_scale(self.seat, now);
        let m = &mut self.motion;
        let face = (rf.yaw.cos()).atan2(rf.yaw.sin()) as f32;
        let (x, z) = (rf.x as f32, rf.z as f32);
        let before = m.at;
        if !m.placed || (x - m.at.0).hypot(z - m.at.1) > 4.0 {
            (m.at, m.placed, m.yaw, m.velocity) = ((x, z), true, face, (0.0, 0.0));
        } else {
            m.at = (damp(m.at.0, x, 22.0, dt), damp(m.at.1, z, 22.0, dt));
            m.yaw = damp_angle(m.yaw, face, 16.0, dt);
            if dt > 1e-4 {
                m.velocity.0 = damp(m.velocity.0, (m.at.0 - before.0) / dt, 12.0, dt);
                m.velocity.1 = damp(m.velocity.1, (m.at.1 - before.1) / dt, 12.0, dt);
            }
        }
        m.clock += dt;
        let (sin, cos) = m.yaw.sin_cos();
        let (vx, vz) = m.velocity;
        let (forward, left) = (vx * sin + vz * cos, vx * cos - vz * sin);
        let moving = rf.state == State::Walking;

        let mut want = clip_of(rf.state, rf.punch);
        let skeletal = matches!(&self.body, Body::Skinned(body) if body.ybot);
        if rf.local && self.dancing && skeletal && want == IDLE {
            want = DANCE;
        }
        let mut pace = None;
        if want == WALK {
            let strafes = matches!(&self.body, Body::Skinned(body) if !body.ybot);
            let (clip, at) = locomotion(forward, left, strafes);
            (want, pace) = (clip, Some(at));
        }

        // Into the movement, on its own legs alone.
        let lean =
            if moving { ((forward * 0.04).clamp(-0.1, 0.2), (-left * 0.03).clamp(-0.12, 0.12)) } else { (0.0, 0.0) };
        m.pitch = damp(m.pitch, lean.0, 10.0, dt);
        m.roll = damp(m.roll, lean.1, 10.0, dt);
        let mut turn = gl::turn(m.pitch, 0.0, m.roll);
        let mut host_at = Vec3::ZERO;
        // The Y-Bot's own idle has no bounce.
        let still_stance = if skeletal && rf.state == State::Idle && rf.alive {
            (1.0 - (vx.hypot(vz) - 0.15) / 0.6).clamp(0.0, 1.0)
        } else {
            0.0
        };
        m.bounce = damp(m.bounce, still_stance, 8.0, dt);
        if skeletal {
            let t = m.clock + f32::from(self.seat) * 0.37;
            let tau = std::f32::consts::TAU;
            host_at.y = m.bounce * 0.034 * (0.5 - 0.5 * (t * tau * 2.1).cos());
            host_at.x = m.bounce * 0.018 * (t * tau * 1.05).sin();
            turn *= gl::turn(0.0, 0.0, m.bounce * 0.03 * (t * tau * 1.05).sin());
        }

        // The blow's reaction rides on top.
        let r = bus.reaction(self.seat);
        let yaw = m.yaw;
        let at = m.at;
        let (kx, kz) = (r.dir_z, -r.dir_x);
        let (s, c) = yaw.sin_cos();
        let axis = vec3(kx * c - kz * s, 0.0, kx * s + kz * c);
        let lean_by =
            if axis.length_squared() > 1e-9 { Quat::from_axis_angle(axis.normalize(), r.lean) } else { Quat::IDENTITY };
        let root = &mut scene[self.root];
        (root.at.x, root.at.z) = (at.0 + r.offset.0, at.1 + r.offset.1);
        root.rot = gl::turn(0.0, yaw, 0.0);
        let host = &mut scene[self.host];
        host.at = host_at;
        host.scale = vec3(1.0 + r.squash * 0.5, 1.0 - r.squash, 1.0 + r.squash * 0.5);
        host.rot = lean_by * turn;

        let (flash, amount) = flash_style(r.flash, r.kind, rf.hit_flash);
        let glow = Vec3::from(flash) * amount;
        let dim = if rf.alive { 1.0 } else { 0.4 };
        let m = &mut self.motion;
        match &mut self.body {
            Body::Skinned(body) => {
                let drive = Drive {
                    want,
                    progress: rf.progress as f32,
                    punch_frame: rf.punch_frame,
                    punching: rf.state == State::Punching,
                    pace,
                };
                m.driver.update(scene, &mut body.mixer, &body.actions, &drive, dt);
                for id in &body.materials {
                    let material = &mut scene[*id];
                    material.emissive = glow;
                    if body.ybot {
                        material.color = hex(self.color) * dim;
                    }
                }
            }
            Body::Stick(stick) => {
                stick_pose(scene, stick, rf, m.clock, dt);
                for skin in stick.skin {
                    scene[skin].emissive = glow;
                }
                scene[stick.skin[0]].color = hex(self.color) * dim;
            }
            Body::Waiting => {}
        }
        let shadow = if rf.state == State::KnockedOut { 1.4 } else { 1.0 };
        scene[self.shadow].scale = Vec3::splat(shadow);
        if let Some((_, paint)) = self.ring {
            scene[paint].opacity = if rf.alive { 0.85 } else { 0.3 };
            scene[paint].blend = Blend::Alpha;
            scene[paint].side = Side::Front;
        }
    }
}

/// The emissive flash of a fighter now: the sim's own red (0 to 8 frames) or the blow's, the stronger.
fn flash_style(flash: f32, kind: Kind, hit_flash: i32) -> ([f32; 3], f32) {
    const RED: [f32; 3] = [1.0, 0.13, 0.27];
    let own = (hit_flash as f32 / 8.0).clamp(0.0, 1.0);
    let blow = flash.clamp(0.0, 1.0);
    if blow >= own && blow > 0.0 {
        if kind == Kind::Block {
            return ([0.62, 0.88, 1.0], blow * 0.42);
        }
        let hot = ((blow - 0.55) / 0.45).clamp(0.0, 1.0);
        let white = [1.0, 0.96, 0.9];
        return (std::array::from_fn(|i| RED[i] + (white[i] - RED[i]) * hot), blow * 0.6);
    }
    (RED, own * 0.75)
}

fn stick_pose(scene: &mut Scene, stick: &Stick, fighter: &Drawn, t: f32, dt: f32) {
    // A part of the way at 60 a second is the same part of the way at any rate.
    let ease = |part: f32| 1.0 - (1.0 - part).powf(dt * 60.0);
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
                Some(Punch::Uppercut) => (right.0, pitch) = (-1.15 - out * 1.2, -out * 0.15),
                Some(Punch::Hook) => (left, roll) = ((-1.4, 0.25 + out * 0.9), out * 0.25),
                Some(Punch::Jab) => left.0 = -1.15 - out * 1.3,
                _ => (right.0, pitch) = (-1.15 - out * 1.3, -out * 0.08),
            }
        }
        State::Blocking => (left, right, y) = ((-2.0, 0.5), (-2.0, -0.5), -0.05),
        State::Hit => (pitch, left.0, right.0) = (0.25, -0.7, -0.7),
        State::Stunned => (roll, left.0, right.0) = ((t * 22.0).sin() * 0.12, -0.6, -0.6),
        State::KnockedOut => {
            let k = (fighter.state_frame as f32 / 35.0).min(1.0);
            (pitch, y) = (k * std::f32::consts::FRAC_PI_2 * 0.92, -k * 0.45);
        }
        State::Idle => {
            y = (t * 2.0).sin() * 0.025;
            left.0 = -1.15 + (t * 2.0).sin() * 0.04;
            right.0 = -1.15 + (t * 2.0 + 1.0).sin() * 0.04;
        }
    }
    // Each joint goes a part of the way to where the pose has it.
    let toward = |node: &mut Node, x: f32, z: f32, part: f32| node.rot = node.rot.slerp(gl::turn(x, 0.0, z), part);
    scene[stick.torso].at.y = 0.9 + y;
    toward(&mut scene[stick.torso], pitch, roll, ease(0.4));
    toward(&mut scene[stick.arms[0]], left.0, left.1, ease(0.45));
    toward(&mut scene[stick.arms[1]], right.0, right.1, ease(0.45));
    toward(&mut scene[stick.legs[0]], step, 0.0, ease(0.4));
    toward(&mut scene[stick.legs[1]], -step, 0.0, ease(0.4));
}
