//! What draws a level and what plays its sound, as a client sees them. Both say which files they want, take them one
//! by one as they come, and are asked each frame. [`open`] and [`Mixer`] give those there are now.

use std::any::Any;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gl::{Id, Node, Scene};
use source_client::audio::AudioBackend;
use source_client::audio::captions::CaptionEvent;
use source_client::audio::engine::{AudioEmit, AudioEngine};
use source_client::audio::loops::EntityLoopSounds;
use source_client::audio::{VolumeGroup, index};
use source_formats::bsp::BspWorldLight;
use source_formats::math::{QAngle, Vec3, vec3};
use source_render::Detail;
use source_render::camera::SourceCamera;
use source_render::entities::common::{EntityState, TraceResult as Hit, World};
use source_render::entities::context::Context;
use source_render::entities::draw::DrawList;
use source_render::entities::game::{GameData, WeaponLook};
use source_render::entities::math::Mat4;
use source_render::entities::renderer::{self, EntityRenderer, Factory, FrameInfo};
use source_render::entities::sp_viewmodel::{SpViewModelInput, SpViewModelRenderer};
use source_render::entities::viewmodel::ViewModelInput;
use source_render::entity_view::EntityView;
use source_render::lighting::{AmbientCube, SunLight};
use source_render::map_view::MapView;
use source_render::particle_library::ParticleLibrary;
use source_render::world::{WorldOptions, WorldRenderer};
use source_sim::collision::CollisionWorld;
use source_sim::constants::{MASK_OPAQUE, SURF_SKY};
use source_sim::events::EffectEvent;
use source_sim::types::TraceResult;
use tf2_client::Game;
use tf2_client::quality::Plan;
use tf2_client::settings::Volume;
use tf2_net::load::body_trace;

use crate::package::Package;

/// What is held before the eyes.
#[derive(Clone, Copy, Default)]
pub enum ViewModel<'a> {
    #[default]
    None,
    /// The arms and weapon of a player of a match. A game's own view model ([`StageOptions::own_view`]) is told this
    /// and, through [`Stage::entities`], whatever else it wants.
    Player(&'a ViewModelInput),
    /// One model of a game for one player, and what it begins to play: the first of these activities that it has.
    One { model: &'a str, input: SpViewModelInput, play: &'a [&'a str] },
}

/// A brush entity where it is now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Brush {
    pub model: usize,
    pub origin: Vec3,
    pub angles: QAngle,
    /// None leaves it as it is: a trigger is not drawn, though its entity is visible.
    pub visible: Option<bool>,
}

/// One frame of the world, in Source units.
#[derive(Clone, Copy, Default)]
pub struct Picture<'a> {
    /// Seconds of the game, and since the last frame.
    pub time: f64,
    pub dt: f64,
    /// -1 for none.
    pub local_player: i32,
    pub local_team: i32,
    pub first_person: bool,
    pub camera: SourceCamera,
    /// Of the models drawn over the world.
    pub viewmodel_fov: f64,
    pub entities: &'a [EntityState],
    /// Those that moved, came or went.
    pub brushes: &'a [Brush],
    pub viewmodel: ViewModel<'a>,
    /// Effects that begin now.
    pub effects: &'a [EffectEvent],
    /// What bodies fall on, and what hides a light.
    pub world: Option<&'a dyn CollisionWorld>,
}

/// A level that is drawn, with a scene of its own: a renderer that drew another level's is not its renderer.
pub trait Stage {
    /// The files it wants now, each named once.
    fn wants(&mut self) -> Vec<String>;
    /// One of those; None when it is not to be had.
    fn arrived(&mut self, path: &str, bytes: Option<&[u8]>);
    /// Files that it has asked for and not got.
    fn waiting(&self) -> usize;
    fn scene(&mut self) -> &mut Scene;
    /// What the client adds to the world goes under this: a portal's oval.
    fn root(&self) -> Id<Node>;
    /// Puts everything where it is now.
    fn update(&mut self, picture: &Picture);
    /// What to draw from a camera, sky and all, with what can be seen from `seen_from`: for a portal's view that is
    /// not where the camera is.
    fn frame(&mut self, camera: &SourceCamera, seen_from: Vec3, time: f64) -> gl::Frame;
    /// The drawing of entities, for what a match has beside its frames: a death, footsteps, a game's own view model.
    fn entities(&mut self) -> Option<&mut EntityRenderer<ParticleLibrary>> {
        None
    }
    /// Entities that are drawn.
    fn count(&self) -> usize;
}

/// How a level is drawn.
pub struct StageOptions {
    /// As much as the device can.
    pub plan: Plan,
    /// Makes what a game draws in its own way; None leaves the entity to the stage.
    pub factory: Option<Factory>,
    /// A game's own arms and weapon, in place of TF2's.
    pub own_view: Option<Box<dyn renderer::ViewModel>>,
    /// The tables that tell the look of players and weapons.
    pub data: Box<dyn GameData>,
}

impl StageOptions {
    pub fn new(plan: Plan) -> Self {
        Self { plan, factory: None, own_view: None, data: Box::new(NoData) }
    }
}

/// A game without players to see.
struct NoData;

impl GameData for NoData {
    fn class_model(&self, _cls: i32) -> Option<String> {
        None
    }
    fn hands_model(&self, _cls: i32) -> Option<String> {
        None
    }
    fn weapon_look(&self, _defindex: i32, _cls: i32) -> Option<WeaponLook> {
        None
    }
    fn class_weapon(&self, _cls: i32, _slot: usize) -> Option<i32> {
        None
    }
    fn vm_activity_name(&self, _id: i32) -> Option<String> {
        None
    }
}

/// The stage of a map.
pub fn open(package: &Package, options: StageOptions) -> Box<dyn Stage> {
    // No static prop has any sun: the TypeScript asks for it before it has a map to say where that is.
    let lit = WorldOptions { sun_visible: Some(&|_| false), ..WorldOptions::default() };
    let mut map = MapView::with(package.bsp.clone(), Some(package.manifest.clone()), &lit);
    let mut entities = EntityView::new(&mut map);
    let detail = Detail {
        max_texture_size: options.plan.max_texture_size as _,
        anisotropy: options.plan.anisotropy as _,
        particles: options.plan.particles as _,
        prop_distance: options.plan.prop_distance as _,
    };
    map.set_detail(&detail);
    entities.set_detail(&mut map, &detail);
    entities.renderer.factory = options.factory;
    entities.renderer.own_view = options.own_view;
    let alone = matches!(package.game, Game::Hl2 | Game::Portal);
    if alone {
        // `sv_gravity` of Half-Life 2, for what falls dead.
        entities.renderer.gravity = Some(600.0);
    }
    Box::new(MapStage { map, entities, data: options.data, shaded: !alone, asked: HashSet::new() })
}

struct MapStage {
    map: MapView,
    entities: EntityView,
    data: Box<dyn GameData>,
    shaded: bool,
    /// Files on their way to either.
    asked: HashSet<String>,
}

/// The map's light. As in the TypeScript only the sun of a match is kept off by walls, and no lamp ever is.
struct Lit<'a> {
    map: &'a WorldRenderer,
    solid: Option<&'a dyn CollisionWorld>,
    shaded: bool,
}

/// So far off is the sun.
const FAR: f64 = 16384.0;

fn sun_reaches(solid: &dyn CollisionWorld, sun: &SunLight, pos: Vec3) -> bool {
    let to = vec3(pos.x + sun.dir[0] * FAR, pos.y + sun.dir[1] * FAR, pos.z + sun.dir[2] * FAR);
    let mut hit = TraceResult::default();
    solid.trace_line(pos, to, MASK_OPAQUE, None, &mut hit);
    hit.fraction >= 1.0 || hit.surface_flags as i32 & SURF_SKY as i32 != 0
}

impl World for Lit<'_> {
    fn sample_ambient(&self, pos: Vec3) -> AmbientCube {
        self.map.sample_ambient(pos)
    }
    fn sun(&self) -> Option<SunLight> {
        World::sun(self.map)
    }
    fn world_lights(&self) -> (&[BspWorldLight], f64) {
        World::world_lights(self.map)
    }
    fn cluster_visible(&self, from: Vec3, cluster: i32) -> bool {
        World::cluster_visible(self.map, from, cluster)
    }
    fn sun_visible(&self, pos: Vec3) -> bool {
        let Some(sun) = World::sun(self.map) else { return false };
        let Some(solid) = self.solid.filter(|_| self.shaded) else { return true };
        sun_reaches(solid, &sun, pos)
    }
    fn trace_box(&self, from: Vec3, to: Vec3, radius: f64) -> Option<Hit> {
        let hit = body_trace(self.solid?, from, to, radius);
        Some(Hit {
            fraction: hit.fraction,
            end_pos: hit.end_pos,
            normal: hit.plane.normal,
            start_solid: hit.start_solid || hit.all_solid,
        })
    }
}

/// The one model of a game for one player, on the stage's terms.
struct One {
    model: SpViewModelRenderer,
    input: SpViewModelInput,
}

impl renderer::ViewModel for One {
    fn update(&mut self, _: Option<&ViewModelInput>, ctx: &mut Context) {
        self.model.update(&self.input, ctx);
    }
    fn draw(&self, list: &mut dyn DrawList) {
        self.model.draw(list);
    }
    fn attachment(&self, _name: &str) -> Option<Mat4> {
        None
    }
}

impl Stage for MapStage {
    fn wants(&mut self) -> Vec<String> {
        // Both may want one file: a list of models, a picture. It is fetched once.
        let mut all = self.map.wanted();
        all.extend(self.entities.wanted());
        all.retain(|path| self.asked.insert(path.clone()));
        all
    }
    fn arrived(&mut self, path: &str, bytes: Option<&[u8]>) {
        self.asked.remove(path);
        self.map.give(path, bytes);
        self.entities.give(&mut self.map, path, bytes);
    }
    fn waiting(&self) -> usize {
        self.map.waiting() + self.entities.waiting()
    }
    fn scene(&mut self) -> &mut Scene {
        &mut self.map.scene
    }
    fn root(&self) -> Id<Node> {
        self.map.world.root
    }
    fn entities(&mut self) -> Option<&mut EntityRenderer<ParticleLibrary>> {
        Some(&mut self.entities.renderer)
    }
    fn update(&mut self, picture: &Picture) {
        let MapStage { map, entities, data, shaded, .. } = self;
        map.viewmodel_fov = picture.viewmodel_fov;
        map.camera = picture.camera;
        for brush in picture.brushes {
            map.world.set_entity_transform(&mut map.scene, brush.model, brush.origin, brush.angles);
            if let Some(visible) = brush.visible {
                map.world.set_visible(&mut map.scene, brush.model, visible);
            }
        }
        let mut hands = None;
        match picture.viewmodel {
            ViewModel::None => {}
            ViewModel::Player(input) => hands = Some(input),
            ViewModel::One { model, input, play } => {
                let own = entities
                    .renderer
                    .own_view
                    .get_or_insert_with(|| Box::new(One { model: SpViewModelRenderer::new(model), input }));
                let own: &mut dyn Any = &mut **own;
                if let Some(one) = own.downcast_mut::<One>() {
                    one.input = input;
                    if !play.is_empty() {
                        one.model.play(play);
                    }
                }
            }
        }
        for effect in picture.effects {
            entities.renderer.effect(effect);
        }
        let info = FrameInfo {
            time: picture.time,
            dt: picture.dt,
            local_player: picture.local_player,
            local_team: picture.local_team,
            first_person: picture.first_person,
            camera: picture.camera.position(),
            visible: None,
        };
        let world = Lit { map: &map.world, solid: picture.world, shaded: *shaded };
        entities.renderer.frame(info, picture.entities.iter().cloned(), hands, &**data, Some(&world));
        entities.draw(map);
    }
    fn frame(&mut self, camera: &SourceCamera, seen_from: Vec3, time: f64) -> gl::Frame {
        let MapView { scene, world, viewmodel_fov, .. } = &mut self.map;
        world.update(scene, &SourceCamera { origin: seen_from, ..*camera }, time);
        world.frame(scene, camera, *viewmodel_fov)
    }
    fn count(&self) -> usize {
        self.entities.renderer.count()
    }
}

/// Whether the way between two points is blocked, for a sound that comes round a corner.
pub type Blocked = Box<dyn FnMut(Vec3, Vec3) -> bool>;

pub trait Sound {
    /// The files it wants now: its lists to begin with, then sounds, unless its backend gets those by itself.
    fn wants(&mut self) -> Vec<String>;
    fn arrived(&mut self, path: &str, bytes: Option<&[u8]>);
    /// The lists are here, or are not to be had.
    fn ready(&self) -> bool;
    fn emit(&mut self, sound: AudioEmit);
    fn stop_all(&mut self);
    fn set_volume(&mut self, volume: &Volume);
    fn set_blocked(&mut self, blocked: Blocked);
    /// Where every entity is now; `local` is the player's own, which is heard as near.
    fn place(&mut self, local: i32, entities: &HashMap<i32, Vec3>);
    /// The sound that goes on at each of these entities (empty for none), at `now` in seconds: whoever is not named is
    /// silent from here on.
    fn loops(&mut self, _wanted: &[(i32, String)], _now: f64) {}
    /// Empty is none.
    fn soundscape(&mut self, name: &str);
    /// Once a frame, with the ear.
    fn update(&mut self, ear: Vec3, angles: QAngle);
    /// What was said since the last call.
    fn captions(&mut self) -> Vec<CaptionEvent>;
}

/// The mixer of `source_client` on any backend.
pub struct Mixer<B: AudioBackend> {
    engine: AudioEngine<B>,
    places: Rc<RefCell<HashMap<i32, Vec3>>>,
    lists: Vec<&'static str>,
    left: usize,
    loops: EntityLoopSounds,
}

const INDEX: &str = "snd/index.json";
const SOUNDSCAPES: &str = "snd/soundscapes.json";
const SCENES: &str = "snd/scenes.json";
const CAPTIONS: &str = "snd/captions.json";

impl<B: AudioBackend> Mixer<B> {
    pub fn new(mut engine: AudioEngine<B>) -> Self {
        let places: Rc<RefCell<HashMap<i32, Vec3>>> = Rc::default();
        let at = places.clone();
        engine.set_entity_position(move |id| at.borrow().get(&id).copied());
        let lists = if engine.game() == "tf2" { vec![INDEX] } else { vec![INDEX, SOUNDSCAPES, SCENES, CAPTIONS] };
        if lists.len() > 1 {
            engine.want_captions(true);
        }
        Self { engine, places, left: lists.len(), lists, loops: EntityLoopSounds::default() }
    }
}

impl<B: AudioBackend> Sound for Mixer<B> {
    fn wants(&mut self) -> Vec<String> {
        let lists = std::mem::take(&mut self.lists).into_iter().map(str::to_owned);
        lists.chain(self.engine.backend.wanted()).collect()
    }
    fn arrived(&mut self, path: &str, bytes: Option<&[u8]>) {
        if self.engine.backend.give(path, bytes) {
            return;
        }
        self.left = self.left.saturating_sub(1);
        // A list that cannot be read is a list that is not there: the game goes on without those sounds.
        let Some(text) = bytes.and_then(|bytes| std::str::from_utf8(bytes).ok()) else { return };
        let engine = &mut self.engine;
        match path {
            INDEX => _ = index::parse_index(text).map(|it| engine.set_index(it)),
            SOUNDSCAPES => _ = index::parse_soundscapes_json(text).map(|it| engine.set_soundscapes(it)),
            SCENES => _ = index::parse_scenes_json(text).map(|it| engine.set_scenes(it)),
            CAPTIONS => _ = index::parse_captions_json(text).map(|it| engine.set_captions(it)),
            _ => {}
        }
    }
    fn ready(&self) -> bool {
        self.left == 0
    }
    fn emit(&mut self, sound: AudioEmit) {
        self.engine.emit(sound);
    }
    fn stop_all(&mut self) {
        self.loops.stop_all(&mut self.engine);
        self.engine.stop_all();
    }
    fn set_volume(&mut self, volume: &Volume) {
        self.engine.set_volume(VolumeGroup::Master, volume.master);
        self.engine.set_volume(VolumeGroup::Sfx, volume.sfx);
        self.engine.set_volume(VolumeGroup::Voice, volume.voice);
        self.engine.set_volume(VolumeGroup::Music, volume.music);
    }
    fn set_blocked(&mut self, blocked: Blocked) {
        self.engine.set_occlusion(blocked);
    }
    fn place(&mut self, local: i32, entities: &HashMap<i32, Vec3>) {
        self.engine.set_local_entity(Some(local));
        self.places.borrow_mut().clone_from(entities);
    }
    fn loops(&mut self, wanted: &[(i32, String)], now: f64) {
        self.loops.update(&mut self.engine, wanted.iter().map(|(id, name)| (*id, name.as_str())), now);
    }
    fn soundscape(&mut self, name: &str) {
        if !name.is_empty() && self.engine.current_soundscape() != Some(name) {
            self.engine.set_soundscape(Some(name), &[]);
        }
    }
    fn update(&mut self, ear: Vec3, angles: QAngle) {
        self.engine.set_listener(ear, angles);
        self.engine.update();
    }
    fn captions(&mut self) -> Vec<CaptionEvent> {
        self.engine.drain_captions()
    }
}
