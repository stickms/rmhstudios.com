//! `client/sp-client.ts`.

use std::cell::{RefCell, RefMut};
use std::collections::HashMap;
use std::rc::Rc;

use kit::js::mulberry32;
use source_client::audio::attenuation::soundlevel_for_radius;
use source_client::audio::captions::CaptionEvent;
use source_client::audio::engine::AudioEmit;
use source_formats::math::{QAngle, Vec3, js};
use source_play::client::{Client, ClientEvent, HudCommand, PrintLevel, Stats};
use source_play::clock::{FixedStep, FrameInfo};
use source_play::files::{self, Desk, Fetch, bytes, find_map};
use source_play::package::{Package, PackageLoad};
use source_play::runtime::{Runtime, Seat};
use source_play::stage::{self, Brush, Picture, Sound, Stage, StageOptions, ViewModel};
use source_play::view::{FirstPerson, FovState, StairSmoother, angle_between, first_person};
use source_play::{Action, ClientError, Game, HudState, Input, LoadStage, Phase, Progress, Settings, Trouble};
use source_render::camera::SourceCamera;
use source_render::entities::common::{EntityState, Fields, NetValue};
use source_render::entities::sp_viewmodel::SpViewModelInput;
use source_sim::constants::{IN_ATTACK, IN_ATTACK2, MASK_OPAQUE};
use source_sim::net::lobby::Arg;
use source_sp::console::{self, RawArg, SpConsoleHooks, SpServerConsole};
use source_sp::constants::SpGame;
use source_sp::entities::base::Extra;
use source_sp::level::transition::TransitionData;
use source_sp::player::SpUserCmd;
use source_sp::save::{SaveStorage, SpSave};
use source_sp::world::events::{CreditsMode, SpEvent};
use source_sp::world::snapshot::SpSnapshot;
use source_sp::world::{SpWorld, SpWorldInit};
use tf2_client::hud::state::{Caption, Fade, Hl2, Message, MessageKind, Portal};
use tf2_client::hud::{Log, caption_style};
use tf2_client::quality::Device;
use tf2_client::settings::zoom_scale;

use crate::files::FilesLoad;
use crate::portal_view::PortalView;

const HUD_HZ: f64 = 20.0;
const IMPULSE_FLASHLIGHT: i32 = 100;
const PORTALGUN_VIEWMODEL: &str = "models/weapons/v_portalgun.mdl";
const VIEWMODEL_FOV: f64 = 54.0;
/// The player's own id among the entities, for its sounds.
const PLAYER: i32 = 1;
/// A move of so many units in a tick was a portal's or a landmark's, and is not glided over.
const TELEPORT: f64 = 64.0;
/// Milliseconds that the graphics card may be away before the game gives up.
#[cfg(target_arch = "wasm32")]
const LOST_MS: f64 = 8000.0;

/// The same game among all four.
pub fn game_of(game: SpGame) -> Game {
    match game {
        SpGame::Hl2 => Game::Hl2,
        SpGame::Portal => Game::Portal,
    }
}

fn map_names(game: SpGame) -> Vec<&'static str> {
    files::maps(game_of(game)).iter().map(|map| map.name).collect()
}

/// The map to continue in, as this browser has it.
pub fn saved(game: SpGame) -> Option<SpSave> {
    let storage = storage();
    SpSave::load(game, &map_names(game), storage.as_deref())
}

#[cfg(target_arch = "wasm32")]
fn storage() -> Option<Box<dyn SaveStorage>> {
    struct Kept;
    impl Kept {
        fn storage() -> Option<kit::browser::web_sys::Storage> {
            kit::browser::window().local_storage().ok()?
        }
    }
    impl SaveStorage for Kept {
        fn get_item(&self, key: &str) -> Option<String> {
            Self::storage()?.get_item(key).ok()?
        }
        fn set_item(&mut self, key: &str, value: &str) -> bool {
            Self::storage().is_some_and(|storage| storage.set_item(key, value).is_ok())
        }
        fn remove_item(&mut self, key: &str) {
            let _ = Self::storage().map(|storage| storage.remove_item(key));
        }
    }
    Some(Box::new(Kept))
}
#[cfg(not(target_arch = "wasm32"))]
fn storage() -> Option<Box<dyn SaveStorage>> {
    None
}

/// Milliseconds since 1970.
fn today() -> f64 {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Date::now();
    #[cfg(not(target_arch = "wasm32"))]
    0.0
}

/// For what is measured.
fn clock() -> f64 {
    #[cfg(target_arch = "wasm32")]
    return kit::browser::now();
    #[cfg(not(target_arch = "wasm32"))]
    0.0
}

pub struct Options {
    pub game: SpGame,
    pub map: String,
    /// How the map is entered; None begins it anew.
    pub transition: Option<TransitionData>,
    pub settings: Settings,
    // What the browser gives. A test gives its own.
    pub fetch: Box<dyn Fetch>,
    pub device: Device,
    pub sound: Option<Box<dyn Sound>>,
    pub storage: Option<Box<dyn SaveStorage>>,
}

impl Options {
    pub fn new(game: SpGame, map: &str, settings: Settings) -> Self {
        #[cfg(target_arch = "wasm32")]
        let (fetch, device, sound) = {
            use source_play::browser;
            let game = game_of(game);
            (Box::new(browser::Net::new(game)), browser::device(), browser::sound(game))
        };
        #[cfg(not(target_arch = "wasm32"))]
        let (fetch, device, sound) =
            (Box::new(files::Memory::default()), Device { webgl2: true, ..Device::default() }, None);
        Self { game, map: map.to_owned(), transition: None, settings, fetch, device, sound, storage: storage() }
    }

    /// Goes on where a save has it.
    #[must_use]
    pub fn from_save(mut self, save: &SpSave) -> Self {
        self.map.clone_from(&save.map);
        self.transition = save.transition_data();
        self
    }
}

/// Who asked for a file.
#[derive(Clone, Copy, PartialEq)]
enum Who {
    Sound,
    Package,
    Files,
    Stage,
}

/// How far a level is.
enum Step {
    Idle,
    Package(PackageLoad),
    Files(Package, FilesLoad),
    /// The world is made in the frame after the one that says so.
    World(Package, FilesLoad),
    /// Its pictures and models are on their way.
    Stage,
    Running,
}

struct Shake {
    amplitude: f64,
    frequency: f64,
    duration: f64,
    at: f64,
}

struct Fading {
    color: [f64; 4],
    start: f64,
    duration: f64,
    hold: f64,
    fade_in: bool,
    stay_out: bool,
}

pub struct SpClient {
    game: SpGame,
    run: Runtime,
    webgl2: bool,
    desk: Desk<Who>,
    sound: Option<Box<dyn Sound>>,
    storage: Option<Box<dyn SaveStorage>>,
    step: Step,
    phase: Phase,
    progress: Progress,
    error: Option<ClientError>,
    hud: HudState,

    map: String,
    transition: Option<TransitionData>,
    /// Also the sound's, which asks what is in its way.
    sim: Rc<RefCell<Option<SpWorld>>>,
    stage: Option<Box<dyn Stage>>,
    portals: Option<PortalView>,
    snap: Option<SpSnapshot>,
    brushes: HashMap<i32, (Vec3, Vec3, bool)>,
    camera: SourceCamera,

    before: Vec3,
    now_at: Vec3,
    ticks: FixedStep,
    fov: FovState,
    stairs: StairSmoother,
    view_angles: QAngle,
    time: f64,
    hud_in: f64,
    paused: bool,
    impulse: i32,
    last_buttons: u32,
    last_fired: Option<&'static str>,
    log: Log,
    fade: Option<Fading>,
    shakes: Vec<Shake>,
    hint: String,
    checkpoints: u32,
    /// The level to load when this frame is over, and how it is entered.
    next: Option<(String, Option<TransitionData>)>,
    console: SpServerConsole,
    /// `r_drawviewmodel`.
    pub draw_viewmodel: bool,
    dice: i32,

    draws: u32,
    triangles: u32,
    #[cfg(target_arch = "wasm32")]
    screen: Screen,
}

#[cfg(target_arch = "wasm32")]
#[derive(Default)]
struct Screen {
    renderer: Option<gl::Renderer>,
    devices: Option<source_play::browser::Devices>,
    /// A frame that has not been drawn.
    fresh: bool,
    /// Pictures that the renderer waits for; None before the first picture.
    waiting: Option<u32>,
    /// Since when nothing could be drawn.
    lost: Option<f64>,
}

/// What the console's half here does to the client.
struct Hooks {
    game: SpGame,
    events: Vec<ClientEvent>,
    level: Option<String>,
    angles: Option<Vec3>,
}

impl SpConsoleHooks for Hooks {
    fn print(&mut self, text: &str, level: console::PrintLevel) {
        let level = match level {
            console::PrintLevel::Info => PrintLevel::Info,
            console::PrintLevel::Warn => PrintLevel::Warn,
            console::PrintLevel::Error => PrintLevel::Error,
            console::PrintLevel::Success => PrintLevel::Success,
        };
        self.events.push(ClientEvent::Print(text.to_owned(), level));
    }
    fn cvar(&mut self, name: &str, value: &str) {
        self.events.push(ClientEvent::Cvar(name.to_owned(), value.to_owned()));
    }
    fn change_level(&mut self, map: &str) -> bool {
        let known = find_map(game_of(self.game), map).is_some();
        if known {
            self.level = Some(map.to_owned());
        }
        known
    }
    fn maps(&self) -> Vec<String> {
        map_names(self.game).into_iter().map(str::to_owned).collect()
    }
    fn set_view_angles(&mut self, angles: Vec3) {
        self.angles = Some(angles);
    }
}

/// Without the tags of a caption's file: `<clr:…>`, `<sfx>`.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('<') {
        let Some((_, after)) = after.split_once('>').filter(|(tag, _)| !tag.is_empty()) else { break };
        out.push_str(before);
        rest = after;
    }
    out + rest
}

fn number(value: f64) -> NetValue {
    NetValue::Number(value)
}

fn is_raw(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    [".wav", ".mp3", ".ogg"].iter().any(|end| name.ends_with(end))
}

/// What a body's fall begins with, of an actor that died.
fn add_ragdoll(fields: &mut Fields, extra: Option<&Extra>) {
    let Some(of) = extra.and_then(|extra| extra.get("ragdoll")).filter(|of| of["force"].is_object()) else { return };
    fields.insert("ragdoll".into(), number(1.0));
    for (from, to) in [("force", "ragdollF"), ("at", "ragdollA")] {
        for axis in ["x", "y", "z"] {
            fields.insert([to, axis].concat(), number(of[from][axis].as_f64().unwrap_or(0.0)));
        }
    }
}

impl SpClient {
    pub fn new(options: Options) -> Self {
        let Options { game, map, transition, settings, fetch, device, mut sound, storage } = options;
        let sim: Rc<RefCell<Option<SpWorld>>> = Rc::default();
        if let Some(sound) = &mut sound {
            let world = sim.clone();
            sound.set_blocked(Box::new(move |from, to| {
                let world = world.borrow();
                world.as_ref().is_some_and(|world| world.trace_map(from, to, MASK_OPAQUE).fraction < 0.99)
            }));
            sound.set_volume(&settings.volume);
        }
        Self {
            game,
            webgl2: device.webgl2,
            desk: Desk::new(fetch),
            sound,
            storage,
            step: Step::Idle,
            phase: Phase::Loading,
            progress: Progress::new(&[LoadStage::Connect]),
            error: None,
            hud: HudState { game: game_of(game), ..HudState::default() },
            map,
            transition,
            sim,
            stage: None,
            portals: None,
            snap: None,
            brushes: HashMap::new(),
            camera: SourceCamera::default(),
            before: Vec3::ZERO,
            now_at: Vec3::ZERO,
            ticks: FixedStep::default(),
            fov: FovState::new(settings.fov),
            stairs: StairSmoother::default(),
            view_angles: Vec3::ZERO,
            time: 0.0,
            hud_in: 0.0,
            paused: false,
            impulse: 0,
            last_buttons: 0,
            last_fired: None,
            log: Log::default(),
            fade: None,
            shakes: Vec::new(),
            hint: String::new(),
            checkpoints: 0,
            next: None,
            console: SpServerConsole::new(game),
            draw_viewmodel: true,
            dice: today() as i64 as i32,
            draws: 0,
            triangles: 0,
            #[cfg(target_arch = "wasm32")]
            screen: Screen::default(),
            run: Runtime::new(game_of(game), settings, &device),
        }
    }

    pub fn map(&self) -> &str {
        &self.map
    }

    /// `fps_max`; 0 is every frame of the screen.
    pub fn set_max_fps(&mut self, fps: f64) {
        self.run.clock.max_fps = fps;
    }

    /// `cl_showpos` and `getpos`: where the player stands, where it looks and how it moves.
    pub fn position(&self) -> Option<(Vec3, QAngle, Vec3)> {
        self.snap.as_ref().map(|snap| (snap.player.origin, self.view_angles, snap.player.velocity))
    }

    /// Names and classes of what is in the world, for the console to complete `ent_fire` with.
    pub fn entity_names(&self) -> Vec<(String, String)> {
        let sim = self.sim.borrow();
        let Some(sim) = sim.as_ref() else { return Vec::new() };
        sim.entities().into_iter().map(|e| (sim[e].targetname().to_owned(), sim[e].classname.clone())).collect()
    }

    /// Ticks the world has run.
    pub fn tick(&self) -> u32 {
        self.snap.as_ref().map_or(0, |snap| snap.tick)
    }

    /// Runs ticks with no hand on anything and nothing drawn, to measure them.
    pub fn run_ticks(&mut self, n: u32) {
        for _ in 0..n {
            self.tick_once();
        }
    }

    /// Class, name, model and place of what is in the world.
    pub fn entities(&self) -> Vec<(String, String, String, Vec3)> {
        let sim = self.sim.borrow();
        let Some(sim) = sim.as_ref() else { return Vec::new() };
        let one = |e| {
            let ent = &sim[e];
            (ent.classname.clone(), ent.targetname().to_owned(), ent.model.clone(), ent.origin)
        };
        sim.entities().into_iter().map(one).collect()
    }

    /// The camera of the last frame.
    pub fn camera(&self) -> &SourceCamera {
        &self.camera
    }

    fn fail(&mut self, error: ClientError) {
        self.step = Step::Idle;
        self.phase = Phase::Error;
        self.error = Some(error);
    }

    // ── Levels ──────────────────────────────────────────────────────────────────────────────────────────────────────

    fn write(&mut self, save: &SpSave) {
        // A full or forbidden storage: the game goes on without it.
        if let Some(storage) = &mut self.storage {
            save.write(Some(&mut **storage));
        }
    }

    fn save(&mut self) {
        let checkpoints = f64::from(self.checkpoints);
        let save = SpSave::new(self.game, &self.map, self.transition.as_ref(), checkpoints, today());
        self.write(&save);
    }

    fn close_level(&mut self) {
        self.desk.keep(&[Who::Sound]);
        self.stage = None;
        self.portals = None;
        self.snap = None;
        self.sim.replace(None);
        self.brushes.clear();
        #[cfg(target_arch = "wasm32")]
        {
            // It is made for one scene.
            (self.screen.renderer, self.screen.waiting) = (None, None);
        }
        if let Some(sound) = &mut self.sound {
            sound.stop_all();
        }
    }

    fn load_level(&mut self, map: String, transition: Option<TransitionData>) {
        self.close_level();
        self.phase = Phase::Loading;
        self.run.clock.pause();
        let known = find_map(game_of(self.game), &map);
        self.progress.title = known.map_or_else(|| map.clone(), |map| map.title.to_owned());
        self.run.tell(ClientEvent::Map(map.clone()));
        let asker = &mut self.desk.of(Who::Package);
        let load = PackageLoad::start(game_of(self.game), &map, &mut self.progress, asker);
        (self.map, self.transition) = (map, transition);
        self.step = Step::Package(load);
    }

    /// The files that came go to whoever asked, and those that are wanted now are asked for.
    fn receive(&mut self) {
        for (path, got, total) in self.desk.fetch.arriving() {
            if let Step::Package(load) = &self.step {
                load.arriving(&path, got, total, &mut self.progress);
            }
        }
        for (path, who, got) in self.desk.arrived() {
            for one in who {
                match (one, &mut self.step) {
                    (Who::Sound, _) => {
                        if let Some(sound) = &mut self.sound {
                            sound.arrived(&path, bytes(&got));
                            if sound.ready() {
                                self.progress.finish(LoadStage::Sounds);
                            }
                        }
                    }
                    (Who::Stage, _) => {
                        if let Some(stage) = &mut self.stage {
                            stage.arrived(&path, bytes(&got));
                        }
                    }
                    (Who::Files, Step::Files(_, load)) => {
                        load.arrived(&path, bytes(&got), &mut self.desk.of(Who::Files));
                        let (done, total) = load.models();
                        self.progress.step(LoadStage::Models, done as f64, Some(total as f64));
                    }
                    (Who::Package, Step::Package(load)) => {
                        let asker = &mut self.desk.of(Who::Package);
                        match load.arrived(&path, got.clone(), &mut self.progress, asker) {
                            Some(Ok(package)) => {
                                self.progress.begin(LoadStage::Models, 1.0);
                                let load = FilesLoad::start(self.game, &package, &mut self.desk.of(Who::Files));
                                self.step = Step::Files(package, load);
                            }
                            Some(Err(error)) => return self.fail(error),
                            None => {}
                        }
                    }
                    _ => {}
                }
            }
        }
        for path in self.stage.iter_mut().flat_map(|stage| stage.wants()) {
            self.desk.ask(&path, Who::Stage);
        }
        for path in self.sound.iter_mut().flat_map(|sound| sound.wants()) {
            self.desk.ask(&path, Who::Sound);
        }
    }

    fn load(&mut self) {
        match std::mem::replace(&mut self.step, Step::Idle) {
            Step::Files(package, load) if load.is_done() => {
                self.progress.begin(LoadStage::World, 1.0);
                self.step = Step::World(package, load);
            }
            Step::World(package, load) => self.open_level(&package, load),
            Step::Stage => {
                self.step = Step::Stage;
                #[cfg(target_arch = "wasm32")]
                let pictures = self.screen.waiting.unwrap_or(1);
                #[cfg(not(target_arch = "wasm32"))]
                let pictures = 0;
                let left = self.stage.as_ref().map_or(0, |stage| stage.waiting()) as f64 + f64::from(pictures);
                let most = self.progress.stage(LoadStage::Textures).total.max(left);
                self.progress.step(LoadStage::Textures, most - left, Some(most));
                if left == 0.0 {
                    self.begin_level();
                }
            }
            other => self.step = other,
        }
    }

    fn open_level(&mut self, package: &Package, load: FilesLoad) {
        let mut init = SpWorldInit::new(self.game, &self.map, package.bsp.clone(), Rc::new(load.finish()));
        init.transition.clone_from(&self.transition);
        let mut sim = SpWorld::new(init);
        self.console.bind(&mut sim);
        self.view_angles = sim.p().eye_angles;
        let snap = sim.snapshot();
        self.stage = Some(stage::open(package, StageOptions::new(self.run.plan)));
        self.sim.replace(Some(sim));
        self.progress.finish(LoadStage::World);
        self.progress.finish(LoadStage::Models);
        self.progress.begin(LoadStage::Textures, 1.0);
        self.portals = (self.game == SpGame::Portal).then(|| PortalView::new(self.run.plan.portals));
        #[cfg(target_arch = "wasm32")]
        {
            self.screen.renderer = Some(gl::Renderer::new(self.run.quality()));
        }
        (self.before, self.now_at) = (snap.player.origin, snap.player.origin);
        self.stairs.reset();
        self.show(&snap, 0.0, false);
        self.snap = Some(snap);
        self.step = Step::Stage;
    }

    fn begin_level(&mut self) {
        self.progress.finish(LoadStage::Textures);
        self.checkpoints = 0;
        self.save();
        self.run.clock.pause();
        self.ticks.reset();
        self.step = Step::Running;
        self.phase = Phase::Running;
    }

    fn change_level(&mut self, map: &str, transition: TransitionData) {
        if self.next.is_some() {
            return;
        }
        if find_map(game_of(self.game), map).is_none() {
            // The rest of the game is not published.
            self.step = Step::Idle;
            self.phase = Phase::Ended;
            return;
        }
        let save = SpSave::new(self.game, map, Some(&transition), 0.0, today());
        self.write(&save);
        self.next = Some((map.to_owned(), Some(transition)));
    }

    // ── The frame ───────────────────────────────────────────────────────────────────────────────────────────────────

    /// What the hands did, then as many ticks as are due.
    fn play(&mut self, frame: &FrameInfo, asked: &[Action]) {
        if asked.contains(&Action::Flashlight) {
            self.impulse = IMPULSE_FLASHLIGHT;
        }
        let mut seat = self.run.seat.borrow_mut();
        let Seat { input, settings, .. } = &mut *seat;
        if !self.paused {
            // Any zoom slows the look by the field of view in use (`CHud::Think`).
            input.look_scale = zoom_scale(self.fov.current(self.time), settings.fov, settings.zoom_ratio);
            input.look(&mut self.view_angles, settings, true);
        }
        input.mouse = Default::default();
        (input.look_yaw, input.look_pitch) = (0.0, 0.0);
        let buttons = input.buttons();
        drop(seat);
        let pressed = buttons & !self.last_buttons;
        self.last_buttons = buttons;
        let mut fired = false;
        if let Some(gun) = self.snap.as_ref().and_then(|snap| snap.player.portalgun).filter(|_| !self.paused) {
            if pressed & IN_ATTACK != 0 && gun.can_fire1 {
                (self.last_fired, fired) = (Some("blue"), true);
            } else if pressed & IN_ATTACK2 != 0 && gun.can_fire2 {
                (self.last_fired, fired) = (Some("orange"), true);
            }
        }

        let due = if self.paused { 0 } else { self.ticks.advance(frame.dt * self.console.timescale()) };
        let began = clock();
        for _ in 0..due {
            for event in self.tick_once() {
                self.on_event(event);
            }
            if self.next.is_some() || self.phase != Phase::Running {
                return;
            }
        }
        if due > 0 {
            let sim = self.sim.borrow();
            let Some(sim) = sim.as_ref() else { return };
            self.snap = Some(sim.snapshot());
            // The world has turned the player: a portal, a level's start.
            let to = sim.p().eye_angles;
            if angle_between(self.view_angles.y, to.y).abs() > 0.5 || (to.x - self.view_angles.x).abs() > 0.5 {
                (self.view_angles.x, self.view_angles.y) = (to.x, to.y);
            }
        }
        self.run.meter.phase("sim", clock() - began);
        if self.now_at.distance(self.before) > TELEPORT {
            self.before = self.now_at;
        }
        let Some(snap) = self.snap.take() else { return };
        self.show(&snap, frame.dt, fired);
        self.hear(&snap);
        self.hud_in += frame.dt;
        if self.hud_in >= 1.0 / HUD_HZ {
            self.hud_in = 0.0;
            self.publish(&snap);
        }
        self.snap = Some(snap);
    }

    fn tick_once(&mut self) -> Vec<SpEvent> {
        let mut sim = self.sim.borrow_mut();
        let Some(sim) = sim.as_mut() else { return Vec::new() };
        let mut seat = self.run.seat.borrow_mut();
        let Seat { input, settings, .. } = &mut *seat;
        let mut cmd = input.command(&mut self.view_angles, settings, None);
        cmd.tick_count = sim.tick_count as i32 + 1;
        self.before = self.now_at;
        sim.step(Some(SpUserCmd { cmd, impulse: std::mem::take(&mut self.impulse) }));
        self.now_at = sim[sim.player].origin;
        sim.drain_events()
    }

    /// The camera, and everything where it is now.
    fn show(&mut self, snap: &SpSnapshot, dt: f64, fired: bool) {
        let began = clock();
        let p = &snap.player;
        let origin = self.before.lerp(self.now_at, self.ticks.alpha());
        let (mut eye, mut angles) = match &snap.view {
            Some(view) => (view.origin, view.angles),
            None => first_person(
                &FirstPerson {
                    origin,
                    view_offset_z: p.view_offset_z,
                    angles: self.view_angles,
                    velocity: p.velocity,
                    punch: p.punch_angle,
                    on_static_ground: p.on_ground,
                    dt,
                },
                &mut self.stairs,
            ),
        };
        self.shake(&mut eye, &mut angles);
        let fov = self.fov.current(self.time);
        self.camera.set(eye, angles, fov);

        let mut places = HashMap::from([(PLAYER, Vec3 { z: origin.z + p.view_offset_z, ..origin })]);
        let mut entities = Vec::new();
        let mut brushes = Vec::new();
        for e in &snap.entities {
            places.insert(e.id, e.origin);
            if e.bsp_model > 0 {
                let is = (e.origin, e.angles, e.visible);
                let had = self.brushes.insert(e.bsp_model, is);
                if had != Some(is) {
                    // As it begins, the map itself knows what of it is drawn.
                    let visible = had.filter(|had| had.2 != e.visible).map(|_| e.visible);
                    let model = e.bsp_model as usize;
                    brushes.push(Brush { model, origin: e.origin, angles: e.angles, visible });
                }
                continue;
            }
            if e.model.is_empty() {
                continue;
            }
            let sequence = e.anim.as_ref().map_or(String::new(), |anim| anim.sequence.clone());
            let mut fields: Fields = HashMap::from([
                ("model".to_owned(), NetValue::Text(e.model.clone())),
                ("skin".to_owned(), number(e.skin)),
                ("body".to_owned(), number(e.body)),
                ("effects".to_owned(), number(f64::from(e.effects))),
                ("renderMode".to_owned(), number(f64::from(e.render_mode))),
                ("renderAlpha".to_owned(), number(e.render_alpha)),
                ("visible".to_owned(), number(f64::from(u8::from(e.visible)))),
                ("sequence".to_owned(), NetValue::Text(sequence)),
            ]);
            if let Some(anim) = &e.anim {
                fields.insert("animStart".into(), number(anim.start_time));
                fields.insert("playbackRate".into(), number(anim.rate));
            }
            add_ragdoll(&mut fields, e.extra.as_ref());
            let (origin, angles) = (Some(e.origin), Some(e.angles));
            entities.push(EntityState { id: e.id, kind: "prop".into(), fields, origin, angles });
        }
        // weapon_portalgun has one activity for both portals; one for the second is taken where a model has it.
        let play: &[&str] = match (fired, self.last_fired) {
            (false, _) => &[],
            (true, Some("orange")) => &["ACT_VM_SECONDARYATTACK", "ACT_VM_PRIMARYATTACK"],
            (true, _) => &["ACT_VM_PRIMARYATTACK"],
        };
        let visible = p.portalgun.is_some() && !p.dead && snap.view.is_none() && self.draw_viewmodel;
        let input = SpViewModelInput { eye_origin: eye, eye_angles: angles, velocity: p.velocity, visible };
        let viewmodel = if self.game == SpGame::Portal {
            ViewModel::One { model: PORTALGUN_VIEWMODEL, input, play }
        } else {
            ViewModel::None
        };
        let sim = self.sim.borrow();
        if let Some(stage) = &mut self.stage {
            stage.update(&Picture {
                time: snap.curtime,
                dt,
                local_player: -1,
                local_team: 0,
                first_person: true,
                camera: self.camera,
                viewmodel_fov: VIEWMODEL_FOV,
                entities: &entities,
                brushes: &brushes,
                viewmodel,
                effects: &[],
                world: sim.as_ref().map(|sim| &sim.map as _),
            });
            if let Some(portals) = &mut self.portals {
                portals.sync(&mut **stage, &snap.portals, self.time);
            }
        }
        if let Some(sound) = &mut self.sound {
            sound.place(PLAYER, &places);
        }
        self.run.meter.phase("entities", clock() - began);
        #[cfg(target_arch = "wasm32")]
        {
            self.screen.fresh = true;
        }
    }

    fn shake(&mut self, eye: &mut Vec3, angles: &mut QAngle) {
        let now = self.time;
        self.shakes.retain(|shake| now - shake.at < shake.duration);
        let calm = if self.run.seat.borrow().settings.reduced_flashing { 0.35 } else { 1.0 };
        let dice = &mut self.dice;
        for shake in &self.shakes {
            // CViewEffects::CalcShake: by chance, and less as its time runs out.
            let left = 1.0 - (now - shake.at) / shake.duration;
            let amplitude = shake.amplitude * left * left * calm;
            let mut push = || (mulberry32(dice) * 2.0 - 1.0) * amplitude * 0.5;
            *eye = Vec3 { x: eye.x + push(), y: eye.y + push(), z: eye.z + push() };
            angles.z += js::sin((now - shake.at) * shake.frequency) * amplitude * 0.25;
        }
    }

    fn hear(&mut self, snap: &SpSnapshot) {
        let Some(sound) = &mut self.sound else { return };
        sound.soundscape(&snap.soundscape);
        sound.update(self.camera.origin, self.camera.angles);
        let said = sound.captions();
        if !self.run.seat.borrow().settings.captions {
            return;
        }
        for CaptionEvent { text, color, sfx, duration, delay, .. } in said {
            let style = caption_style(&text);
            let (color, sfx) = (color.or(style.0), sfx || style.1);
            let caption = Caption { text: plain(&text), color, sfx, duration, ..Caption::default() };
            self.log.caption(caption, self.time + delay);
        }
    }

    fn on_event(&mut self, event: SpEvent) {
        match event {
            SpEvent::Sound(ev) => {
                // A new volume for a sound that plays does nothing, as in the TypeScript.
                let Some(sound) = self.sound.as_mut().filter(|_| ev.set_volume.is_none()) else { return };
                // The radius of an ambient_generic is the level of a raw wave; a script's entry has its own.
                let level = ev.radius.filter(|_| is_raw(&ev.name)).map(|radius| soundlevel_for_radius(radius, false));
                sound.emit(AudioEmit {
                    entity: ev.entity.unwrap_or(0),
                    pos: ev.pos,
                    volume: ev.volume,
                    pitch: ev.pitch,
                    stop: ev.stop.unwrap_or(false),
                    looping: ev.looped,
                    soundlevel: level,
                    ..AudioEmit::new(&ev.name)
                });
            }
            SpEvent::Caption { text, duration, .. } => {
                if self.run.seat.borrow().settings.captions {
                    let (color, sfx) = caption_style(&text);
                    let caption = Caption { text: plain(&text), color, sfx, duration, ..Caption::default() };
                    self.log.caption(caption, self.time);
                }
            }
            SpEvent::Fade { color, duration, hold, fade_in, stay_out, .. } => {
                self.fade = Some(Fading { color, start: self.time, duration, hold, fade_in, stay_out });
            }
            SpEvent::Shake { stop: true, .. } => self.shakes.clear(),
            SpEvent::Shake { amplitude, frequency, duration, .. } => {
                self.shakes.push(Shake { amplitude, frequency, duration: duration.max(0.05), at: self.time });
            }
            SpEvent::Message { message, .. } => self.log.message(message, MessageKind::Text, 4.0, self.time),
            SpEvent::GameText(text) => self.log.message(text.text, MessageKind::Text, 4.0, self.time),
            SpEvent::HudHint { message, show } => self.hint = if show { message } else { String::new() },
            SpEvent::Zoom { fov, rate } => self.fov.set(fov, rate, self.time),
            SpEvent::Autosave { .. } => {
                self.checkpoints += 1;
                self.save();
            }
            SpEvent::ChangeLevel { map, transition, .. } => self.change_level(&map, *transition),
            SpEvent::Credits { mode: CreditsMode::Outro } => self.phase = Phase::Ended,
            _ => {}
        }
    }

    // ── The HUD ─────────────────────────────────────────────────────────────────────────────────────────────────────

    fn faded(&mut self) -> Option<Fade> {
        let f = self.fade.as_ref()?;
        let t = self.time - f.start;
        let [r, g, b, a] = f.color;
        let most = a / 255.0;
        let alpha = if f.fade_in {
            // From the colour to clear.
            if t < f.hold { most } else { most * (1.0 - (t - f.hold) / f.duration.max(0.01)).max(0.0) }
        } else if t < f.duration {
            most * t / f.duration.max(0.01)
        } else if f.stay_out || t < f.duration + f.hold {
            most
        } else {
            0.0
        };
        if alpha <= 0.001 && t > f.duration + f.hold {
            self.fade = None;
            return None;
        }
        let calm = if self.run.seat.borrow().settings.reduced_flashing { 0.6 } else { 1.0 };
        Some(Fade { color: format!("rgb({r} {g} {b})"), alpha: alpha * calm })
    }

    fn publish(&mut self, snap: &SpSnapshot) {
        let p = &snap.player;
        let mut state = HudState {
            game: game_of(self.game),
            now: self.time,
            connected: true,
            fps: self.run.meter.fps,
            fade: self.faded(),
            ..HudState::default()
        };
        if self.game == SpGame::Hl2 {
            let suit = Hl2 {
                has_suit: p.has_suit,
                health: p.health,
                armor: p.armor,
                aux: p.suit_power,
                aux_sprint: p.sprinting,
                aux_flashlight: p.flashlight,
                flashlight_on: p.flashlight,
                clip: -1.0,
                alt_ammo: -1.0,
                ..Hl2::default()
            };
            state.hl2 = Some(suit.shown());
        } else {
            let level = p.portalgun.map_or(0, |gun| if gun.can_fire2 { 2 } else { u8::from(gun.can_fire1) });
            let placed = |which: usize| snap.portals.iter().any(|x| x.which == which && x.open && x.from_gun);
            let rest = Portal {
                blue_placed: placed(0),
                orange_placed: placed(1),
                last_fired: self.last_fired.map(str::to_owned),
                health: p.health,
                ..Portal::default()
            };
            state.portal = Some(Portal::of_gun(level, rest));
        }
        self.log.apply(&mut state, self.time);
        if !self.hint.is_empty() {
            let (text, kind) = (self.hint.clone(), MessageKind::Training);
            state.center.insert(0, Message { id: -1, at: self.time, duration: 1.0, text, kind });
        }
        self.hud = state;
    }
}

impl Client for SpClient {
    fn start(&mut self) {
        if !matches!(self.step, Step::Idle) || self.phase != Phase::Loading {
            return;
        }
        if !self.webgl2 {
            let detail = "WebGL 2 is not available".to_owned();
            return self.fail(ClientError { code: Trouble::WebGl, detail, retryable: false });
        }
        let mut hooks = Hooks { game: self.game, events: Vec::new(), level: None, angles: None };
        self.console.replicate_all(&mut hooks);
        hooks.events.into_iter().for_each(|event| self.run.tell(event));
        self.progress.begin(LoadStage::Sounds, 1.0);
        if self.sound.is_none() {
            self.progress.finish(LoadStage::Sounds);
        }
        let (map, transition) = (self.map.clone(), self.transition.take());
        self.load_level(map, transition);
    }

    fn frame(&mut self, now: f64) {
        if matches!(self.phase, Phase::Error | Phase::Ended) {
            return;
        }
        self.receive();
        if !matches!(self.step, Step::Running) {
            return self.load();
        }
        #[cfg(target_arch = "wasm32")]
        let pads = source_play::browser::pads();
        #[cfg(not(target_arch = "wasm32"))]
        let pads = Vec::new();
        let Some((frame, asked)) = self.run.frame(now, &pads) else { return };
        self.time += frame.dt;
        self.play(&frame, &asked);
        if let Some((map, transition)) = self.next.take() {
            self.load_level(map, transition);
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        if matches!(self.phase, Phase::Error | Phase::Ended) {
            return;
        }
        if !self.screen.devices.as_ref().is_some_and(|devices| devices.is_on(&on.element)) {
            // The old one's listeners go first: they give the mouse back.
            self.screen.devices = None;
            self.screen.devices = Some(source_play::browser::Devices::listen(&on.element, &self.run.seat));
        }
        let fresh = std::mem::take(&mut self.screen.fresh) || matches!(self.step, Step::Stage) || on.fresh;
        let (Some(stage), Some(renderer), true) = (&mut self.stage, &mut self.screen.renderer, fresh) else { return };
        let began = clock();
        self.camera.aspect = on.width / on.height.max(1.0);
        let (mut draws, mut triangles) = (0, 0);
        let mut one = |renderer: &mut gl::Renderer, scene: &mut gl::Scene, frame: &gl::Frame| {
            let drawn = renderer.draw(on, scene, frame);
            draws += renderer.stats().draws;
            triangles += renderer.stats().triangles;
            drawn
        };
        if let Some(portals) = &mut self.portals {
            let size = (on.element.width(), on.element.height());
            portals.draw_views(&mut **stage, &self.camera, size, self.time, &mut |scene, frame| {
                one(renderer, scene, frame);
            });
        }
        let frame = stage.frame(&self.camera, self.camera.origin, self.time);
        let drawn = one(renderer, stage.scene(), &frame);
        self.screen.waiting = Some(renderer.stats().waiting);
        let missing = renderer.missing();
        (self.draws, self.triangles) = (draws, triangles);
        self.run.meter.phase("render", clock() - began);
        if drawn {
            self.screen.lost = None;
        } else if missing {
            let detail = "WebGL 2 is not available".to_owned();
            self.fail(ClientError { code: Trouble::WebGl, detail, retryable: false });
        } else if clock() - *self.screen.lost.get_or_insert_with(clock) > LOST_MS {
            // The browser gives it back by itself, as a rule at once, and the renderer makes everything anew.
            let detail = "WebGL context lost".to_owned();
            self.fail(ClientError { code: Trouble::ContextLost, detail, retryable: true });
        }
    }

    fn sharpness(&self) -> f64 {
        self.run.sharpness()
    }
    fn phase(&self) -> Phase {
        self.phase
    }
    fn progress(&self) -> &Progress {
        &self.progress
    }
    fn error(&self) -> Option<&ClientError> {
        self.error.as_ref()
    }
    fn hud(&self) -> &HudState {
        &self.hud
    }
    fn events(&mut self) -> Vec<ClientEvent> {
        self.run.events()
    }

    fn command(&mut self, command: HudCommand) {
        match command {
            HudCommand::Pause(paused) => {
                self.paused = paused;
                if paused {
                    self.lock_pointer(false);
                }
            }
            HudCommand::Disconnect => self.run.tell(ClientEvent::Exit),
            HudCommand::Extra { command, args } => {
                let raw = |arg| match arg {
                    Arg::Num(n) => RawArg::Number(n),
                    Arg::Str(text) => RawArg::Text(text),
                    Arg::Bool(on) => RawArg::Bool(on),
                };
                let args: Vec<RawArg> = args.into_iter().map(raw).collect();
                let mut hooks = Hooks { game: self.game, events: Vec::new(), level: None, angles: None };
                let known = self.console.execute(self.sim.borrow_mut().as_mut(), &mut hooks, &command, &args);
                if !known {
                    hooks.print(&format!("Unknown command \"{command}\""), console::PrintLevel::Warn);
                }
                hooks.events.into_iter().for_each(|event| self.run.tell(event));
                if let Some(to) = hooks.angles {
                    (self.view_angles.x, self.view_angles.y) = (to.x, to.y);
                }
                // A map of the console's begins from its start.
                if let Some(map) = hooks.level {
                    self.load_level(map, None);
                }
            }
            // The rest is a match's.
            _ => {}
        }
    }

    fn input(&self) -> RefMut<'_, Input> {
        self.run.input()
    }

    fn lock_pointer(&mut self, lock: bool) {
        #[cfg(target_arch = "wasm32")]
        if let Some(devices) = &self.screen.devices {
            devices.lock(lock);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = lock;
    }

    fn settings_changed(&mut self, settings: Settings) {
        self.fov.set_default(settings.fov);
        if let Some(sound) = &mut self.sound {
            sound.set_volume(&settings.volume);
        }
        self.run.seat.borrow_mut().settings = settings;
    }

    fn stats(&self) -> Stats {
        let entities = self.stage.as_ref().map_or(0, |stage| stage.count());
        Stats { draws: self.draws, triangles: self.triangles, entities, ..self.run.stats() }
    }

    fn stop(&mut self) {
        self.desk.fetch.cancel();
        self.close_level();
        self.step = Step::Idle;
        self.phase = Phase::Ended;
        self.sound = None;
        #[cfg(target_arch = "wasm32")]
        {
            self.screen = Screen::default();
        }
    }
}
