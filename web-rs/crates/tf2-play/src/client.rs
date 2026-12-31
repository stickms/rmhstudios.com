//! A running match against bots, as its page sees it (`client/tf2-client.ts`): the map is made, the match runs in this
//! page, and each frame takes the player's hands to it and what it says to the picture and the HUD.

use crate::game::Tf2Game;
use crate::map;
use crate::net::{Happened, Net, num};
use crate::rooms::{MODE, Rooms};
use source_play::client::{Client, ClientEvent, Connection, HudCommand, Stats};
use source_play::clock::{FixedStep, FrameInfo};
use source_play::files::{Fetch, Fetched};
use source_play::package::Package;
use source_play::runtime::Runtime;
use source_play::stage::{self, Picture, Stage, StageOptions};
use source_render::camera::SourceCamera;
use source_render::entities::common::{EntityState as Shown, Fields, NetValue as Field};
use source_server::host::MatchOptions;
use source_server::level::Level;
use source_sim::Vec3;
use source_sim::collision::map::MapCollision;
use source_sim::constants::{TEAM_SPECTATOR, TICK_INTERVAL};
use source_sim::events::{EffectEvent, SimEvent};
use source_sim::game::rules::LIFE_ALIVE;
use source_sim::game::world::Map;
use source_sim::net::lobby::{CLASS_CHOICES, ExtraCommand, TEAM_CHOICES};
use source_sim::net::snapshot::{EntityState, NetValue};
use std::cell::RefMut;
use std::rc::Rc;
#[cfg(target_arch = "wasm32")]
use tf2_client::Game;
use tf2_client::hud::State;
use tf2_client::input::{Input, Weapons};
use tf2_client::settings::{Settings, zoom_scale};
use tf2_net::control::Command;
use tf2_net::listen::{Failure, Listen, Out};
use tf2_net::load::{CAMERA_HALF, ClientError, Phase, Progress, Stage as Part, Trouble, camera_trace};
use tf2_net::session::SeatInfo;

#[path = "loadout.rs"]
pub mod loadout;

/// A match that this page runs.
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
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
const HUD_HZ: f64 = 20.0;

/// The level, once it is made.
struct World {
    package: Package,
    collision: Rc<MapCollision>,
    stage: Box<dyn Stage>,
    #[cfg(target_arch = "wasm32")]
    bodies: crate::bodies::Bodies,
}

pub struct Tf2Client {
    kit: loadout::Kit,
    pub(crate) room: Room,
    pub(crate) rooms: Rooms,
    pub(crate) runtime: Runtime,
    files: Box<dyn Fetch>,
    phase: Phase,
    pub(crate) progress: Progress,
    error: Option<ClientError>,
    world: Option<World>,
    pub(crate) listen: Listen<Tf2Game>,
    pub(crate) net: Net,
    ticks: FixedStep,
    eye: Vec3,
    paused: bool,
    pub(crate) connected: bool,
    hud_age: f64,
    camera: SourceCamera,
    effects: Vec<EffectEvent>,
    entities: Vec<Shown>,
    seed: u32,
    started: bool,
    state: State,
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

fn field(value: &NetValue) -> Field {
    match value {
        NetValue::Num(n) => Field::Number(*n),
        NetValue::Bool(on) => Field::Number(f64::from(u8::from(*on))),
        NetValue::Str(text) => Field::Text(text.to_string()),
    }
}

fn fields(entity: &EntityState, values: &[NetValue]) -> Fields {
    entity.schema.fields.iter().zip(values).map(|(f, value)| (f.name.to_owned(), field(value))).collect()
}

impl Tf2Client {
    #[cfg(target_arch = "wasm32")]
    pub fn new(room: Room, settings: Settings) -> Self {
        let device = source_play::browser::device();
        let runtime = Runtime::new(Game::Tf2, settings, &device);
        let net = Box::new(source_play::browser::Net::new(Game::Tf2));
        let seed = (js_sys::Math::random() * f64::from(i32::MAX)) as u32;
        let mut client = Self::over(room, runtime, net, seed);
        if !device.webgl2 {
            client.fail(Trouble::WebGl, "no WebGL 2");
        }
        client
    }

    /// With the files and the hands of a test.
    pub fn over(room: Room, runtime: Runtime, files: Box<dyn Fetch>, seed: u32) -> Self {
        Self {
            kit: loadout::Kit::default(),
            room,
            rooms: Rooms::default(),
            runtime,
            files,
            phase: Phase::Loading,
            progress: Progress::new(&[]),
            error: None,
            world: None,
            listen: Listen::default(),
            net: Net::default(),
            ticks: FixedStep::default(),
            eye: Vec3::ZERO,
            paused: false,
            connected: false,
            hud_age: f64::INFINITY,
            camera: SourceCamera::default(),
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
        self.phase = Phase::Error;
        self.error = Some(ClientError { code, detail: detail.to_owned(), retryable: false });
        self.go_offline();
        self.listen.stop();
        self.files.cancel();
    }

    fn load_map(&mut self) {
        let package = match map::package() {
            Ok(package) => package,
            Err(why) => return self.fail(Trouble::MapFailed, &why),
        };
        map::TITLE.clone_into(&mut self.progress.title);
        let collision = Rc::new(package.collision());
        let mut stage = stage::open(&package, StageOptions::new(self.runtime.plan));
        #[cfg(target_arch = "wasm32")]
        let bodies = crate::bodies::Bodies::new(stage.as_mut());
        #[cfg(not(target_arch = "wasm32"))]
        let _ = &mut stage;
        self.world = Some(World {
            package,
            collision,
            stage,
            #[cfg(target_arch = "wasm32")]
            bodies,
        });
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
        let level = Level {
            map: Map::Brushes(Box::new(package.collision())),
            entities: package.bsp.entities.clone(),
            pvs: None,
        };
        let options = MatchOptions {
            map: map::NAME.to_owned(),
            mode: MODE.to_owned(),
            max_players: self.room.players,
            bot_count: self.room.bots,
            name: self.rooms.name(),
            seed: self.seed,
            auto_team: true,
            ..MatchOptions::default()
        };
        let bsp = package.bsp.clone();
        let game = match self.rooms.take_match() {
            Some(written) => Tf2Game::restore(&written, level, bsp),
            None => Ok(Tf2Game::new(options, level, self.room.difficulty, bsp)),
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
                    self.equip();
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

    fn look_whether_ready(&mut self) {
        let Some(world) = &mut self.world else { return };
        for file in world.stage.wants() {
            self.files.fetch(&file);
        }
        if world.stage.waiting() == 0 && self.net.snap.latest().is_some() {
            for part in [Part::Sounds, Part::Textures, Part::Models] {
                self.progress.finish(part);
            }
            self.phase = Phase::Running;
            self.ticks.reset();
        }
    }

    fn pads() -> Vec<Option<tf2_client::input::Pad>> {
        #[cfg(target_arch = "wasm32")]
        return source_play::browser::pads();
        #[cfg(not(target_arch = "wasm32"))]
        return Vec::new();
    }

    fn play(&mut self, now: f64) {
        let Some((frame, asked)) = self.runtime.frame(now, &Self::pads()) else { return };
        drop(asked);
        let settings = self.runtime.seat.borrow().settings.clone();
        self.net.now += frame.dt;
        {
            let mut input = self.runtime.input();
            input.look_scale = zoom_scale(settings.fov, settings.fov, settings.zoom_ratio);
            input.look(&mut self.net.view_angles, &settings, true);
            input.mouse = Default::default();
            (input.look_yaw, input.look_pitch) = (0.0, 0.0);
        }
        self.net.server_time = if self.net.clock.is_synced() { self.net.clock.server_time(now) } else { 0.0 };
        let due = if self.paused { 0 } else { self.ticks.advance(frame.dt * self.net.timescale) };
        for at in 0..due {
            self.tick((self.net.server_time / TICK_INTERVAL).floor() + f64::from(at), &settings, now);
        }
        self.place();
        self.see();
        self.hear();
        self.paint(&frame, &settings);
        self.hud_age += frame.dt;
        if self.hud_age >= 1.0 / HUD_HZ {
            self.hud_age = 0.0;
            let fps = self.runtime.meter.fps;
            self.state = self.net.hud(map::NAME, self.connected, fps, self.net.view_angles.y, &self.kit);
        }
    }

    fn tick(&mut self, tick: f64, settings: &Settings, now: f64) {
        let mut slots: Vec<i32> = self.net.snap.local_weapons().iter().map(|(slot, _)| *slot as i32 + 1).collect();
        slots.sort_unstable();
        let me = self.net.me();
        let weapons =
            Weapons { slots: &slots, active: num(me, "activeSlot") as i32 + 1, last: num(me, "lastSlot") as i32 + 1 };
        let weapons = (!slots.is_empty()).then_some(weapons);
        let made = self.runtime.input().command(&mut self.net.view_angles, settings, weapons);
        if let Some(packet) = self.net.command(tick, made) {
            if let Some(member) = self.rooms.member() {
                let mut out = Vec::new();
                member.send_input(&packet, now, &mut out);
                return self.carry_member(out, now);
            }
            let mut out = Vec::new();
            self.listen.input(&packet, &mut out);
            self.carry(out, now);
        }
    }

    /// Where every entity is in this picture: the others a little behind, this player where it was last said to be.
    fn place(&mut self) {
        let render_time = self.net.server_time - self.net.clock.interp;
        let local = self.net.local();
        self.entities.clear();
        let mut values = Vec::new();
        for entity in self.net.snap.entities() {
            let id = entity.key as i32;
            let sampled = id != local && self.net.buffer.sample(entity.key, render_time, &mut values).is_some();
            let all = fields(entity, if sampled { &values } else { &entity.values });
            let kind = entity.schema.kind.to_owned();
            self.entities.push(Shown { id, kind, fields: all, ..Shown::default() });
        }
        self.net.buffer.prune(render_time);
    }

    /// The camera: in this player's eyes; dead, over where it lies.
    fn see(&mut self) {
        let me = self.net.me();
        let alive = self.net.alive();
        let mut eye = Vec3::new(num(me, "ox"), num(me, "oy"), num(me, "oz"));
        let spectator = me.is_none() || self.net.team() <= TEAM_SPECTATOR;
        if spectator || !alive {
            let up = Vec3::new(eye.x, eye.y, eye.z + 96.0);
            eye = match &self.world {
                Some(world) => camera_trace(world.collision.as_ref(), eye, up, CAMERA_HALF).0,
                None => up,
            };
        } else {
            eye.z += num(me, "mv_viewOffsetZ");
        }
        self.eye = eye;
        self.net.eye = eye;
    }

    fn hear(&mut self) {
        for Happened(event) in std::mem::take(&mut self.net.happened) {
            if let SimEvent::Effect(effect) = event {
                self.effects.push(effect);
            }
        }
    }

    fn paint(&mut self, frame: &FrameInfo, settings: &Settings) {
        self.camera.set(self.eye, self.net.view_angles, settings.fov);
        let Some(world) = &mut self.world else { return };
        for file in world.stage.wants() {
            self.files.fetch(&file);
        }
        let shown: Vec<Shown> = self.entities.iter().filter(|s| s.kind != "brush").cloned().collect();
        let local = self.net.snap.local_entity as i32;
        world.stage.update(&Picture {
            time: self.net.server_time - self.net.clock.interp,
            dt: frame.dt,
            local_player: local,
            local_team: num(self.net.snap.local_player(), "team") as i32,
            first_person: true,
            camera: self.camera,
            viewmodel_fov: settings.viewmodel_fov,
            entities: &shown,
            effects: &self.effects,
            world: Some(world.collision.as_ref()),
            ..Picture::default()
        });
        #[cfg(target_arch = "wasm32")]
        world.bodies.place(
            world.stage.as_mut(),
            shown.iter().filter(|s| {
                s.id != local
                    && (s.kind == "projectile" || (s.kind == "player" && s.num("lifeState") as i32 == LIFE_ALIVE))
            }),
        );
        #[cfg(not(target_arch = "wasm32"))]
        let _ = LIFE_ALIVE;
        self.effects.clear();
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
        self.load_map();
        self.open_session();
    }

    fn frame(&mut self, now: f64) {
        self.at = now;
        if matches!(self.phase, Phase::Error | Phase::Ended) {
            return;
        }
        for (path, got) in self.files.arrived() {
            let bytes = if let Fetched::Bytes(bytes) = got { Some(bytes) } else { None };
            if let Some(world) = &mut self.world {
                world.stage.arrived(&path, bytes.as_deref());
            }
        }
        self.talk(now);
        self.begin(now);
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
        self.runtime.events()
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
            HudCommand::Pause(on) => self.pause(on),
            HudCommand::Disconnect => self.runtime.tell(ClientEvent::Exit),
            _ => {}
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
    fn stop(&mut self) {
        self.go_offline();
        self.listen.stop();
        self.files.cancel();
        self.phase = Phase::Ended;
        #[cfg(target_arch = "wasm32")]
        {
            self.screen = None;
        }
    }
}
