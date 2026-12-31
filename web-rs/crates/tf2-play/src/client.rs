//! A running match, as its page sees it (`client/tf2-client.ts`): the map is fetched, the match runs in this page with
//! its bots or in a room's, and [`crate::frame`] takes the player's hands to it and what it says to the picture, the
//! sound and the HUD.

use crate::data::Tables;
use crate::game::Tf2Game;
use crate::loadout::Kit;
use crate::map;
use crate::net::Net;
use crate::predict::Tf2Predicted;
use crate::rooms::{Rooms, Session};
use source_client::audio::loops::LateStartFilter;
use source_play::client::{Client, ClientEvent, Connection, HudCommand, Stats};
use source_play::clock::FixedStep;
use source_play::files::{self, Fetch, Fetched};
use source_play::package::{Package, PackageLoad};
use source_play::runtime::Runtime;
use source_play::stage::{self, Brush, Sound, Stage, StageOptions};
use source_play::view::{FirstPerson, FovState, ViewController, ViewFrame, ViewResult};
use source_render::camera::SourceCamera;
use source_render::entities::common::EntityState as Shown;
use source_server::host::MatchOptions;
use source_server::level::Level;
use source_sim::Vec3;
use source_sim::collision::CollisionWorld;
use source_sim::collision::map::MapCollision;
use source_sim::constants::{MASK_OPAQUE, TICK_INTERVAL};
use source_sim::events::EffectEvent;
use source_sim::game::data::find_tf2_local_map;
use source_sim::game::world::Map;
use source_sim::net::lobby::{Arg, CLASS_CHOICES, ExtraCommand, TEAM_CHOICES};
use source_sim::net::pvs::PvsCuller;
use source_sim::net::snapshot::Pvs;
use source_sim::types::TraceResult;
use std::cell::RefMut;
use std::collections::HashMap;
use std::rc::Rc;
use tf2_client::Game;
use tf2_client::hud::State;
use tf2_client::hud::state::ChatLine;
use tf2_client::input::Input;
use tf2_client::settings::Settings;
use tf2_net::control::Command;
use tf2_net::listen::{Failure, Listen, Out};
use tf2_net::load::{ClientError, Phase, Progress, Stage as Part, Trouble};
use tf2_net::session::SeatInfo;

/// A match that this page runs.
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    /// One of `source_play::files::maps`, or the test map, which is made here.
    pub map: String,
    pub players: usize,
    pub bots: usize,
    /// 0 easy to 3 expert.
    pub difficulty: i32,
    /// One of `lobby::CLASS_CHOICES`.
    pub class: String,
    /// Who plays it.
    pub player: String,
}

/// The HUD is made anew so many times a second.
pub(crate) const HUD_HZ: f64 = 20.0;
/// All seats of a match that nobody else comes into: the bots fill as many as the room has, the console may add others.
const SEATS: usize = 24;

/// The level, once it is here.
pub(crate) struct World {
    pub package: Package,
    pub collision: Rc<MapCollision>,
    pub stage: Box<dyn Stage>,
    /// Where each brush entity was last put.
    pub brushes: HashMap<usize, Brush>,
}

pub struct Tf2Client {
    pub(crate) kit: Kit,
    pub(crate) room: Room,
    pub(crate) rooms: Rooms,
    pub(crate) runtime: Runtime,
    pub(crate) files: Box<dyn Fetch>,
    phase: Phase,
    pub(crate) progress: Progress,
    error: Option<ClientError>,
    pub(crate) sound: Option<Box<dyn Sound>>,
    pub(crate) late: LateStartFilter,
    package: Option<PackageLoad>,
    /// The map that this page's match moves to, on its way and here.
    next: Option<PackageLoad>,
    moved: Option<Package>,
    pub(crate) world: Option<World>,
    pub(crate) listen: Listen<Tf2Game>,
    pub(crate) net: Net,
    pub(crate) ticks: FixedStep,
    pub(crate) view: ViewController,
    pub(crate) fov: FovState,
    pub(crate) shown: ViewResult,
    /// How far this player's own arms are cloaked.
    pub(crate) invis: f64,
    pub(crate) last_buttons: u32,
    /// `thirdperson` of the console.
    pub(crate) from_outside: bool,
    pub(crate) paused: bool,
    pub(crate) connected: bool,
    pub(crate) hud_age: f64,
    pub(crate) camera: SourceCamera,
    textures: usize,
    pub(crate) effects: Vec<EffectEvent>,
    pub(crate) entities: Vec<Shown>,
    seed: u32,
    started: bool,
    pub(crate) state: State,
    /// The page's clock at the last frame, in milliseconds.
    pub(crate) at: f64,
    #[cfg(target_arch = "wasm32")]
    screen: Option<Screen>,
}

#[cfg(target_arch = "wasm32")]
struct Screen {
    renderer: gl::Renderer,
    devices: source_play::browser::Devices,
}

/// What is played on a map.
pub(crate) fn mode_of(map: &str) -> String {
    let known = find_tf2_local_map(map).map(|map| map.mode.clone());
    known.unwrap_or_else(|| if map == map::NAME { "koth" } else { "ctf" }.to_owned())
}

impl Room {
    pub fn mode(&self) -> String {
        mode_of(&self.map)
    }
}

/// A map as the match takes it.
fn level_of(package: &Package) -> Level {
    Level {
        map: Map::Brushes(Box::new(package.collision())),
        entities: package.bsp.entities.clone(),
        pvs: PvsCuller::new(Rc::new((*package.bsp).clone())).map(|pvs| Box::new(pvs) as Box<dyn Pvs>),
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn random() -> f64 {
    js_sys::Math::random()
}
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn random() -> f64 {
    0.5
}

/// Whether the way between two points is free.
pub(crate) fn is_clear(map: &MapCollision, from: Vec3, to: Vec3) -> bool {
    let mut out = TraceResult::default();
    map.trace_line(from, to, MASK_OPAQUE, None, &mut out);
    out.fraction >= 0.99
}

impl Tf2Client {
    #[cfg(target_arch = "wasm32")]
    pub fn new(room: Room, settings: Settings) -> Self {
        let device = source_play::browser::device();
        let runtime = Runtime::new(Game::Tf2, settings, &device);
        let net = Box::new(source_play::browser::Net::new(Game::Tf2));
        let seed = (js_sys::Math::random() * f64::from(i32::MAX)) as u32;
        let mut client = Self::over(room, runtime, net, source_play::browser::sound(Game::Tf2), seed);
        if !device.webgl2 {
            client.fail(Trouble::WebGl, "no WebGL 2");
        }
        client
    }

    /// With the files and the hands of a test.
    pub fn over(
        room: Room,
        runtime: Runtime,
        files: Box<dyn Fetch>,
        mut sound: Option<Box<dyn Sound>>,
        seed: u32,
    ) -> Self {
        if let Some(sound) = &mut sound {
            sound.set_volume(&runtime.seat.borrow().settings.volume);
        }
        let fov = FovState::new(runtime.seat.borrow().settings.fov);
        let mut view = ViewController::new(random);
        let shown = view.update(&ViewFrame {
            now: 0.0,
            dt: 0.0,
            alive: true,
            spectator: false,
            first: FirstPerson::default(),
            view_angles: Vec3::ZERO,
            roam_origin: Vec3::ZERO,
            player: &|_| None,
            pick_target: &|_, _| -1,
            fov: 90.0,
            third_person: false,
            trace: &|_, to| (to, 1.0),
        });
        Self {
            kit: Kit::default(),
            room,
            rooms: Rooms::default(),
            runtime,
            files,
            phase: Phase::Loading,
            progress: Progress::new(&[]),
            error: None,
            sound,
            late: LateStartFilter::new(TICK_INTERVAL),
            package: None,
            next: None,
            moved: None,
            world: None,
            listen: Listen::default(),
            net: Net::default(),
            ticks: FixedStep::default(),
            view,
            fov,
            shown,
            invis: 0.0,
            last_buttons: 0,
            from_outside: false,
            paused: false,
            connected: false,
            hud_age: f64::INFINITY,
            camera: SourceCamera::default(),
            textures: 1,
            effects: Vec::new(),
            entities: Vec::new(),
            seed,
            started: false,
            state: State::default(),
            at: 0.0,
            #[cfg(target_arch = "wasm32")]
            screen: None,
        }
    }

    pub(crate) fn fail(&mut self, code: Trouble, detail: &str) {
        if self.phase == Phase::Error {
            return;
        }
        self.fail_with(ClientError { code, detail: detail.to_owned(), retryable: false });
    }
    fn fail_with(&mut self, error: ClientError) {
        self.phase = Phase::Error;
        self.error = Some(error);
        self.go_offline();
        self.quiet();
    }
    /// Nothing runs, comes or sounds any more.
    fn quiet(&mut self) {
        self.listen.stop();
        self.files.cancel();
        if let Some(sound) = &mut self.sound {
            sound.stop_all();
        }
    }

    /// The map of the room: one of the published, or the test map of [`map`].
    pub(crate) fn load_map(&mut self) {
        if self.room.map == map::NAME {
            map::TITLE.clone_into(&mut self.progress.title);
            return match map::package() {
                Ok(package) => self.has_map(package),
                Err(why) => self.fail(Trouble::MapFailed, &why),
            };
        }
        let Some(map) = files::find_map(Game::Tf2, &self.room.map) else {
            let why = format!("unknown map {}", self.room.map);
            return self.fail(Trouble::MapMissing, &why);
        };
        map.title.clone_into(&mut self.progress.title);
        self.package = Some(PackageLoad::start(Game::Tf2, map.name, &mut self.progress, self.files.as_mut()));
    }
    pub(crate) fn has_asked_for_map(&self) -> bool {
        self.package.is_some() || self.world.is_some()
    }

    fn has_map(&mut self, package: Package) {
        let collision = Rc::new(package.collision());
        if let Some(sound) = &mut self.sound {
            let map = collision.clone();
            sound.set_blocked(Box::new(move |from, to| !is_clear(&map, from, to)));
        }
        self.progress.begin(Part::Textures, 1.0);
        self.progress.begin(Part::Models, 1.0);
        let mut options = StageOptions::new(self.runtime.plan);
        options.data = Box::new(Tables { goods: self.kit.goods.clone() });
        let mut stage = stage::open(&package, options);
        if let Some(entities) = stage.entities() {
            for model in crate::data::models() {
                entities.models.peek(model);
            }
        }
        self.world = Some(World { package, collision, stage, brushes: HashMap::new() });
    }

    fn arrived(&mut self, path: &str, got: Fetched) {
        if let Some(load) = &mut self.package
            && load.has_asked(path)
        {
            match load.arrived(path, got, &mut self.progress, self.files.as_mut()) {
                Some(Ok(package)) => self.has_map(package),
                Some(Err(error)) => self.fail_with(error),
                None => {}
            }
            return;
        }
        if let Some(load) = &mut self.next
            && load.has_asked(path)
        {
            // The match goes on meanwhile, and stays where it is when the map is not to be had.
            match load.arrived(path, got, &mut Progress::new(&[]), self.files.as_mut()) {
                Some(Ok(package)) => {
                    self.next = None;
                    self.move_match(package);
                }
                Some(Err(_)) => self.next = None,
                None => {}
            }
            return;
        }
        let bytes = if let Fetched::Bytes(bytes) = got { Some(bytes) } else { None };
        if let Some(sound) = &mut self.sound {
            sound.arrived(path, bytes.as_deref());
        }
        if let Some(world) = &mut self.world {
            world.stage.arrived(path, bytes.as_deref());
        }
    }

    /// `changelevel` in this page's own match: the map is fetched first. False when there is no such map, or one is on
    /// its way already.
    fn move_to(&mut self, name: &str) -> bool {
        let known = files::find_map(Game::Tf2, name);
        let (Some(map), None, true) = (known, &self.next, self.listen.game().is_some()) else { return false };
        self.next = Some(PackageLoad::start(Game::Tf2, map.name, &mut Progress::new(&[]), self.files.as_mut()));
        true
    }

    /// In a room it goes to whoever has the room, who tells everybody; alone it is shown here.
    fn chat(&mut self, text: String, team_only: bool, now: f64) {
        if self.rooms.is_member() {
            return self.ask(Command::Chat { text, team_only }, now);
        }
        if self.rooms.online.is_some() {
            return self.as_host(now, |host, out| _ = host.chat(&text, team_only, now, out));
        }
        let line = ChatLine {
            name: self.net.name(),
            team: self.net.team(),
            text,
            team_only,
            dead: !self.net.alive(),
            ..ChatLine::default()
        };
        self.net.log.say(line, self.net.now);
    }

    fn move_match(&mut self, package: Package) {
        let Some(game) = self.listen.game() else { return };
        game.next = Some((level_of(&package), package.bsp.clone()));
        let name = package.name.clone();
        self.moved = Some(package);
        let mut out = Vec::new();
        self.listen.change_level(&name, &mut out);
        self.listen.level_changed();
        self.carry(out, self.at);
    }

    /// The match said that it is on another map: that is loaded, and the page waits for it as at the start.
    fn follow_match(&mut self) {
        let told = self.net.snap.hello.as_ref().map(|hello| &hello.map);
        let Some(map) = told.filter(|map| **map != self.room.map && self.has_asked_for_map()).cloned() else { return };
        self.room.map = map;
        self.net.prediction = None;
        (self.world, self.package) = (None, None);
        // The renderer goes by the numbers of one scene's things.
        #[cfg(target_arch = "wasm32")]
        if let Some(screen) = &mut self.screen {
            screen.renderer = gl::Renderer::new(self.runtime.quality());
        }
        self.phase = Phase::Loading;
        self.textures = 1;
        if let Some(sound) = &mut self.sound {
            sound.stop_all();
        }
        match self.moved.take().filter(|package| package.name == self.room.map) {
            Some(package) => self.has_map(package),
            None => self.load_map(),
        }
    }

    pub(crate) fn start_prediction(&mut self) {
        let Some(world) = &self.world else { return };
        if !self.net.wants_prediction() {
            return;
        }
        let map = Map::Brushes(Box::new(world.package.collision()));
        let entities = world.package.bsp.entities.clone();
        if let Some(player) = Tf2Predicted::new(map, entities, self.kit.items(), self.net.seed(), &self.net.name()) {
            self.net.predict(player);
        }
    }

    /// Begins the match once the level is made.
    fn begin(&mut self, now: f64) {
        let Some(world) = &self.world else { return };
        // In somebody else's match there is none of our own.
        if self.listen.game().is_some() || self.rooms.is_member() {
            return;
        }
        self.progress.begin(Part::World, 1.0);
        let package = &world.package;
        let level = level_of(package);
        let options = MatchOptions {
            map: self.room.map.clone(),
            mode: self.room.mode(),
            max_players: if self.rooms.online.is_some() { self.room.players } else { SEATS.max(self.room.players) },
            bot_count: self.room.bots,
            name: self.rooms.name(),
            seed: self.seed,
            auto_team: true,
            ..MatchOptions::default()
        };
        let bsp = package.bsp.clone();
        let goods = self.kit.goods.clone();
        let owner = self.listen.local_player();
        let game = match self.rooms.take_match() {
            Some(written) => Tf2Game::restore(&written, level, bsp, goods, owner),
            None => Ok(Tf2Game::new(options, level, self.room.difficulty, bsp, goods, owner)),
        };
        let online = self.rooms.online.is_some();
        let game = game.map(|mut game| {
            if online {
                // Each snapshot in one datagram.
                game.host.snapshot_max_bytes = tf2_net::wire::PEER_SNAPSHOT_MAX;
            }
            game
        });
        let mut out = Vec::new();
        self.listen.loaded(game, now, &mut out);
        self.progress.finish(Part::World);
        self.carry(out, now);
    }

    pub(crate) fn carry(&mut self, out: Vec<Out>, now: f64) {
        for one in out {
            match one {
                Out::Joined(_) => {
                    self.progress.finish(Part::Connect);
                    self.connected = true;
                    self.runtime.tell(ClientEvent::Connection(Connection::Connected));
                    self.send_loadouts(now);
                    self.choose_class(now);
                    // One that took a match over has its room already.
                    self.as_host(now, |host, out| host.start(out));
                }
                Out::Snapshot(bytes) => self.net.snapshot(&bytes, now),
                Out::Events(bytes) => self.net.reliable(&bytes, now),
                Out::Closed(why, detail) => {
                    let code = if why == Failure::Map { Trouble::MapFailed } else { Trouble::Room };
                    self.fail(code, &detail);
                }
                Out::Load(_) => {}
                Out::WriteDown => self.write_down(now),
                Out::Summary(summary) => self.as_host(now, |host, out| host.on_summary(summary, now, out)),
                Out::Peers { tick, packets } => {
                    self.as_host(now, |host, out| host.deliver(tick, &packets, now, out));
                }
                Out::Upkeep => self.as_host(now, |host, out| host.upkeep(now, out)),
                Out::Checkpoint { data, .. } => self.as_host(now, |host, out| host.on_checkpoint(&data, now, out)),
            }
        }
        self.start_prediction();
    }

    /// Something for the match, and what comes back.
    pub(crate) fn ask(&mut self, command: Command, now: f64) {
        if let Some(member) = self.rooms.member() {
            let mut out = Vec::new();
            member.command(command, now, &mut out);
            return self.carry_member(out, now);
        }
        let mut out = Vec::new();
        self.listen.command(command, &mut out);
        self.carry(out, now);
    }

    /// A console verb of the game.
    fn verb(&mut self, verb: &str, args: Vec<Arg>, now: f64) {
        self.ask(Command::Extra(ExtraCommand { command: verb.to_owned(), args }), now);
    }

    /// Everything that is needed for the first picture is here.
    fn look_whether_ready(&mut self) {
        let sounds = self.sound.as_ref().is_none_or(|sound| sound.ready());
        if sounds {
            self.progress.finish(Part::Sounds);
        }
        let Some(world) = &mut self.world else { return };
        for file in world.stage.wants() {
            self.files.fetch(&file);
        }
        let waiting = world.stage.waiting();
        self.textures = self.textures.max(waiting);
        let done = (self.textures - waiting) as f64;
        self.progress.step(Part::Textures, done, Some(self.textures as f64));
        self.progress.step(Part::Models, done, Some(self.textures as f64));
        if waiting == 0 && sounds && self.net.snap.latest().is_some() {
            self.progress.finish(Part::Textures);
            self.progress.finish(Part::Models);
            self.phase = Phase::Running;
            self.ticks.reset();
        }
    }

    pub(crate) fn pads() -> Vec<Option<tf2_client::input::Pad>> {
        #[cfg(target_arch = "wasm32")]
        return source_play::browser::pads();
        #[cfg(not(target_arch = "wasm32"))]
        return Vec::new();
    }

    /// The match stands still under the menu, and goes on from there.
    fn pause(&mut self, on: bool) {
        // Others play on.
        if self.rooms.online.is_some() || self.paused == on {
            return;
        }
        self.paused = on;
        self.listen.pause(on, self.at);
        if on {
            self.net.clock.hold(self.at);
        } else {
            self.net.clock.release(self.at);
            self.ticks.reset();
        }
    }
}

impl Client for Tf2Client {
    fn start(&mut self) {
        if std::mem::replace(&mut self.started, true) || self.phase == Phase::Error {
            return;
        }
        self.progress.begin(Part::Sounds, 1.0);
        self.progress.begin(Part::Connect, 1.0);
        self.runtime.tell(ClientEvent::Connection(Connection::Connecting));
        for file in self.sound.iter_mut().flat_map(|sound| sound.wants()) {
            self.files.fetch(&file);
        }
        if !matches!(self.rooms.session, Session::Join(_)) {
            self.load_map();
        }
        self.open_session();
    }

    fn frame(&mut self, now: f64) {
        self.at = now;
        if matches!(self.phase, Phase::Error | Phase::Ended) {
            return;
        }
        if self.phase == Phase::Loading {
            for (path, bytes, total) in self.files.arriving() {
                if let Some(load) = &self.package {
                    load.arriving(&path, bytes, total, &mut self.progress);
                }
            }
        }
        for (path, got) in self.files.arrived() {
            self.arrived(&path, got);
            if self.phase == Phase::Error {
                return;
            }
        }
        self.talk(now);
        self.begin(now);
        self.follow_match();
        if let Some(scale) = self.listen.game().map(|game| game.console.timescale()) {
            self.listen.set_timescale(scale);
        }
        if self.listen.wake_at().is_some_and(|at| at <= now) {
            let mut out = Vec::new();
            self.listen.wake(now, &mut out);
            self.carry(out, now);
        }
        match self.phase {
            Phase::Loading => self.look_whether_ready(),
            Phase::Running => self.play(now),
            _ => {}
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        self.camera.aspect = on.width / on.height.max(1.0);
        let seat = self.runtime.seat.clone();
        if self.screen.as_ref().is_none_or(|screen| !screen.devices.is_on(&on.element)) {
            let devices = source_play::browser::Devices::listen(&on.element, &seat);
            self.screen = Some(Screen { renderer: gl::Renderer::new(self.runtime.quality()), devices });
        }
        if self.phase != Phase::Running {
            return;
        }
        let time = self.net.server_time - self.net.clock.interp;
        let quality = self.runtime.quality();
        let (Some(world), Some(screen)) = (&mut self.world, &mut self.screen) else { return };
        screen.renderer.quality = quality;
        let frame = world.stage.frame(&self.camera, self.camera.origin, time);
        if !screen.renderer.draw(on, world.stage.scene(), &frame) {
            self.fail(Trouble::ContextLost, "WebGL context lost");
        }
    }

    fn sharpness(&self) -> f64 {
        self.runtime.sharpness()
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
    fn hud(&self) -> &State {
        &self.state
    }
    fn events(&mut self) -> Vec<ClientEvent> {
        let mut all = self.runtime.events();
        all.append(&mut self.net.said);
        all
    }

    fn command(&mut self, command: HudCommand) {
        let now = self.at;
        match command {
            HudCommand::Team(team) => {
                let team = if team == "spectate" { "spectator" } else { team.as_str() };
                if let Some(team) = TEAM_CHOICES.iter().find(|choice| **choice == team) {
                    self.ask(Command::Team(team), now);
                }
            }
            HudCommand::Class(class) => {
                if let Some(class) = CLASS_CHOICES.iter().find(|choice| **choice == class) {
                    self.ask(Command::Class(class), now);
                }
            }
            HudCommand::Extra { command, args } => self.ask(Command::Extra(ExtraCommand { command, args }), now),
            HudCommand::Chat { text, team_only } => self.chat(text, team_only, now),
            HudCommand::Voice { menu, item } => self.ask(Command::Voice { menu, item }, now),
            HudCommand::Build { destroy, kind, mode } => {
                let verb = if destroy { "destroy" } else { "build" };
                self.verb(verb, vec![Arg::Num(kind.into()), Arg::Num(mode.into())], now);
            }
            HudCommand::Disguise { class, team } => {
                self.verb("disguise", vec![Arg::Num(class.into()), Arg::Num(team.into())], now);
            }
            HudCommand::LastDisguise => self.verb("lastdisguise", Vec::new(), now),
            HudCommand::Pause(on) => self.pause(on),
            HudCommand::Disconnect => self.runtime.tell(ClientEvent::Exit),
        }
    }

    fn input(&self) -> RefMut<'_, Input> {
        self.runtime.input()
    }
    fn lock_pointer(&mut self, _lock: bool) {
        #[cfg(target_arch = "wasm32")]
        if let Some(screen) = &self.screen {
            screen.devices.lock(_lock);
        }
    }
    fn settings_changed(&mut self, settings: Settings) {
        self.fov.set_default(settings.fov);
        if let Some(sound) = &mut self.sound {
            sound.set_volume(&settings.volume);
        }
        self.runtime.seat.borrow_mut().settings = settings;
    }
    fn stats(&self) -> Stats {
        Stats { entities: self.entities.len(), ping_ms: self.rooms.ping(), ..self.runtime.stats() }
    }
    fn seats(&self) -> Option<Vec<SeatInfo>> {
        self.rooms.seats()
    }
    fn kick(&mut self, player: i32) {
        let now = self.at;
        self.as_host(now, |host, out| host.kick(player, now, out));
    }
    fn is_authority(&self) -> bool {
        !self.rooms.is_member()
    }
    fn position(&self) -> Option<[Vec3; 3]> {
        let velocity = self.net.prediction.as_ref()?.player.player()?.mv.velocity;
        Some([self.shown.origin, self.net.view_angles, velocity])
    }
    fn look(&mut self, angles: Vec3) {
        self.net.view_angles = angles;
    }
    fn third_person(&mut self, on: bool) {
        self.from_outside = on;
    }
    fn change_level(&mut self, map: &str) -> bool {
        self.move_to(map)
    }
    fn stop(&mut self) {
        self.go_offline();
        self.quiet();
        self.phase = Phase::Ended;
        #[cfg(target_arch = "wasm32")]
        {
            self.screen = None;
        }
    }
}
