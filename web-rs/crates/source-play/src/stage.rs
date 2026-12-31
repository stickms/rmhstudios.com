//! What draws a level and what plays its sound, as a client sees them. Both say which files they want, take them one
//! by one as they come, and are asked each frame. [`open`] and [`Mixer`] give those there are now.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gl::{Id, Node, Scene};
use source_client::audio::AudioBackend;
use source_client::audio::captions::CaptionEvent;
use source_client::audio::engine::{AudioEmit, AudioEngine};
use source_client::audio::{VolumeGroup, index};
use source_formats::math::{QAngle, Vec3};
use source_render::camera::SourceCamera;
use source_render::entities::common::EntityState;
use source_render::entities::sp_viewmodel::SpViewModelInput;
use source_render::entities::viewmodel::ViewModelInput;
use source_render::scene::BrushDraw;
use source_render::world::{WorldOptions, WorldRenderer};
use source_sim::collision::CollisionWorld;
use source_sim::events::EffectEvent;
use tf2_client::settings::Volume;

use crate::package::Package;

/// What is held before the eyes.
#[derive(Clone, Copy, Default)]
pub enum ViewModel<'a> {
    #[default]
    None,
    /// The arms and weapon of a player of a match.
    Player(&'a ViewModelInput),
    /// One model of a game for one player, and what it begins to play: the first of these activities that it has.
    One { model: &'a str, input: SpViewModelInput, play: &'a [&'a str] },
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
    /// The brush entities that moved, or that came or went.
    pub brushes: &'a [BrushDraw],
    pub viewmodel: ViewModel<'a>,
    /// Effects that begin now.
    pub effects: &'a [EffectEvent],
    /// What bodies fall on, and what hides a light.
    pub world: Option<&'a dyn CollisionWorld>,
}

/// How well it is drawn, from the plan of the device.
#[derive(Clone, Copy)]
pub struct StageOptions<'a> {
    pub max_texture_size: f64,
    pub anisotropy: f64,
    pub particles: f64,
    /// Units; 0 draws all props.
    pub prop_distance: f64,
    /// Whether the sun reaches a point.
    pub sun_visible: Option<&'a dyn Fn(Vec3) -> bool>,
}

/// A level that is drawn. What it makes stands in the scene of the client, beside what the client adds.
pub trait Stage {
    /// The files it wants now, each named once. Pictures it may leave to the renderer.
    fn wants(&mut self) -> Vec<String>;
    /// One of those; None when it is not to be had.
    fn arrived(&mut self, scene: &mut Scene, path: &str, bytes: Option<&[u8]>);
    /// Files that it has asked for and not got.
    fn waiting(&self) -> usize;
    /// What the client adds to the world goes under this: a portal's oval.
    fn root(&self) -> Id<Node>;
    /// Puts everything where it is now.
    fn update(&mut self, scene: &mut Scene, picture: &Picture);
    /// What to draw from a camera, sky and all, with what can be seen from `seen_from`: for a portal's view that is
    /// not where the camera is. The last view but the hand's is the world.
    fn frame(&mut self, scene: &mut Scene, camera: &SourceCamera, seen_from: Vec3, time: f64) -> gl::Frame;
    /// Entities that are drawn.
    fn count(&self) -> usize;
    /// Takes all of it out of the scene.
    fn close(self: Box<Self>, scene: &mut Scene);
}

/// The stage of a map.
pub fn open(scene: &mut Scene, package: &Package, options: &StageOptions) -> Box<dyn Stage> {
    let world = WorldRenderer::new(
        scene,
        package.bsp.clone(),
        Some(package.manifest.clone()),
        None,
        &crate::files::base(package.game),
        &WorldOptions { sun_visible: options.sun_visible, ..WorldOptions::default() },
    );
    Box::new(WorldStage { world, viewmodel_fov: 54.0 })
}

/// The map and its brush entities alone, until the stage with models and particles is there.
struct WorldStage {
    world: WorldRenderer,
    viewmodel_fov: f64,
}

impl Stage for WorldStage {
    fn wants(&mut self) -> Vec<String> {
        Vec::new()
    }
    fn arrived(&mut self, _scene: &mut Scene, _path: &str, _bytes: Option<&[u8]>) {}
    fn waiting(&self) -> usize {
        0
    }
    fn root(&self) -> Id<Node> {
        self.world.root
    }
    fn update(&mut self, scene: &mut Scene, picture: &Picture) {
        self.viewmodel_fov = picture.viewmodel_fov;
        for brush in picture.brushes {
            self.world.set_entity_transform(scene, brush.model, brush.origin, brush.angles);
            self.world.set_visible(scene, brush.model, brush.visible);
        }
    }
    fn frame(&mut self, scene: &mut Scene, camera: &SourceCamera, seen_from: Vec3, time: f64) -> gl::Frame {
        // Fog and the leaf are those of the place it is seen from.
        self.world.update(scene, &SourceCamera { origin: seen_from, ..*camera }, time);
        self.world.frame(scene, camera, self.viewmodel_fov)
    }
    fn count(&self) -> usize {
        0
    }
    fn close(self: Box<Self>, scene: &mut Scene) {
        self.world.dispose(scene);
    }
}

/// Whether the way between two points is blocked, for a sound that comes round a corner.
pub type Blocked = Box<dyn FnMut(Vec3, Vec3) -> bool>;

pub trait Sound {
    /// The lists it wants to begin with. The sounds themselves it gets by itself.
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
        Self { engine, places, left: lists.len(), lists }
    }
}

impl<B: AudioBackend> Sound for Mixer<B> {
    fn wants(&mut self) -> Vec<String> {
        std::mem::take(&mut self.lists).into_iter().map(str::to_owned).collect()
    }
    fn arrived(&mut self, path: &str, bytes: Option<&[u8]>) {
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
