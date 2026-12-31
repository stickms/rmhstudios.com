//! A running match of Counter-Strike, as its page sees it (`client/tf2-client.ts` with `client/profile.ts`): the map
//! and the items are fetched, the match runs in this page with its bots, and each frame takes the player's hands to it
//! and what it says to the picture, the sound and the HUD.

use crate::GAME;
use crate::game::{CsGame, Rules, crew};
use crate::hud::{CsHud, num};
use crate::net::{Happened, Net};
use crate::predict::CsPredicted;
use crate::seam;
use serde_json::Value;
use source_client::audio::engine::AudioEmit;
use source_client::audio::loops::LateStartFilter;
use source_cs::constants::{CS_DUCK_VIEW_Z, CS_VIEW_Z, VIEW_RECOIL_TRACKING};
use source_cs::data::WeaponTable;
use source_play::client::{Client, ClientEvent, Connection, HudCommand, Stats};
use source_play::clock::{FixedStep, FrameInfo};
use source_play::files::{self, Fetch, Fetched};
use source_play::online::{self, BEATS, Online, Role, Wire};
use source_play::package::{Package, PackageLoad};
use source_play::runtime::Runtime;
use source_play::stage::{Brush, Picture, Sound, Stage};
use source_play::view::{FirstPerson, FovState, ViewController, ViewFrame, ViewResult, ViewTarget};
use source_render::camera::SourceCamera;
use source_render::entities::common::{EntityState as Shown, Fields, NetValue as Field};
use source_render::entities::viewmodel::ViewModelInput;
use source_server::level::Level;
use source_sim::Vec3;
use source_sim::collision::CollisionWorld;
use source_sim::collision::map::MapCollision;
use source_sim::constants::{FL_ONGROUND, IN_ATTACK, IN_ATTACK2, IN_JUMP, MASK_OPAQUE, TEAM_SPECTATOR, TICK_INTERVAL};
use source_sim::events::{EffectEvent, SimEvent};
use source_sim::game::rules::LIFE_ALIVE;
use source_sim::game::world::Map;
use source_sim::net::lobby::{ExtraCommand, TEAM_CHOICES};
use source_sim::net::pvs::PvsCuller;
use source_sim::net::snapshot::{EntityState, NetValue, Pvs};
use source_sim::types::TraceResult;
use std::cell::{RefCell, RefMut};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use tf2_client::Game;
use tf2_client::hud::State;
use tf2_client::input::{Input, Weapons};
use tf2_client::settings::{Settings, zoom_scale};
use tf2_net::control::{Command, Joined, PlayerInfo};
use tf2_net::host::{self, Host};
use tf2_net::join::{self, Ended, Joining};
use tf2_net::listen::{Failure, Hosting, LOCAL_PLAYER, Listen, Match, Out, Setup};
use tf2_net::load::{CAMERA_HALF, ClientError, Phase, Progress, Stage as Part, Trouble, camera_trace};
use tf2_net::signal::{self, Hosted};

/// A match that this page runs.
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    pub map: String,
    /// `de` or `dm`.
    pub mode: String,
    pub name: String,
    pub players: usize,
    pub bots: usize,
    /// 0 easy to 3 expert.
    pub difficulty: i32,
    /// Who plays it.
    pub player: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Session {
    /// Against bots.
    Offline(Room),
    /// Open to others, who come by the hub.
    Host(Room),
    /// Somebody else's.
    Join { code: String, player: String },
}

/// What the page draws over the picture.
#[derive(Default)]
pub struct Look {
    pub hud: Option<CsHud>,
    pub items: Option<Arc<WeaponTable>>,
    pub state: State,
}

/// `EF_NODRAW`.
const EF_NODRAW: u32 = 0x20;
/// The HUD is made anew so many times a second.
const HUD_HZ: f64 = 20.0;
/// All seats of a listen server: bots fill as many as the room has, the console may add others.
const SEATS: usize = 24;
/// By [`Room::difficulty`], as the hub has them.
const DIFFICULTIES: [&str; 4] = ["easy", "normal", "hard", "expert"];
const UI_INDEX: &str = "ui/index.json";

/// The files besides the map's.
#[derive(Default)]
struct Files {
    /// Where the items are, once the index has said.
    items: Option<String>,
    nav: Option<String>,
    nav_bytes: Option<Vec<u8>>,
    nav_is_here: bool,
}

/// The level, once it is here.
struct World {
    package: Package,
    collision: Rc<MapCollision>,
    stage: Box<dyn Stage>,
    /// Where each brush entity was last put.
    brushes: HashMap<usize, Brush>,
}

pub struct CsClient {
    session: Session,
    wire: Rc<RefCell<Wire>>,
    /// The room, for a host or a member.
    online: Option<Online>,
    /// The match that runs here: offline, or as a host.
    room: Option<Room>,
    /// What the host before wrote down, for this page to go on with.
    restore: Option<Vec<u8>>,
    /// The match of somebody else's that was joined.
    joined: Option<Joined>,
    connected: bool,
    look: Rc<RefCell<Look>>,
    runtime: Runtime,
    files: Box<dyn Fetch>,
    sound: Option<Box<dyn Sound>>,
    late: LateStartFilter,
    phase: Phase,
    progress: Progress,
    error: Option<ClientError>,
    package: Option<PackageLoad>,
    wanted: Files,
    items: Option<Arc<WeaponTable>>,
    world: Option<World>,
    listen: Listen<CsGame>,
    net: Net,
    ticks: FixedStep,
    view: ViewController,
    fov: FovState,
    shown: ViewResult,
    paused: bool,
    /// Seconds since the HUD was last made.
    hud_age: f64,
    last_buttons: u32,
    camera: SourceCamera,
    textures: usize,
    /// The effects of this frame, and the entities.
    effects: Vec<EffectEvent>,
    entities: Vec<Shown>,
    seed: u32,
    started: bool,
    state: State,
    /// The page's clock at the last frame, in milliseconds.
    at: f64,
    #[cfg(target_arch = "wasm32")]
    screen: Option<Screen>,
}

#[cfg(target_arch = "wasm32")]
struct Screen {
    renderer: gl::Renderer,
    devices: source_play::browser::Devices,
    frame: Option<gl::Frame>,
}

#[cfg(target_arch = "wasm32")]
fn random() -> f64 {
    js_sys::Math::random()
}
#[cfg(not(target_arch = "wasm32"))]
fn random() -> f64 {
    0.5
}

/// What the wall clock is ahead of the page's.
fn wall_ms() -> f64 {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Date::now() - kit::browser::now();
    #[cfg(not(target_arch = "wasm32"))]
    return 0.0;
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

/// Whether the way between two points is free.
fn is_clear(map: &MapCollision, from: Vec3, to: Vec3) -> bool {
    let mut out = TraceResult::default();
    map.trace_line(from, to, MASK_OPAQUE, None, &mut out);
    out.fraction >= 0.99
}

impl CsClient {
    #[cfg(target_arch = "wasm32")]
    pub fn new(session: Session, settings: Settings, look: Rc<RefCell<Look>>, wire: Rc<RefCell<Wire>>) -> Self {
        let device = source_play::browser::device();
        let runtime = Runtime::new(Game::Csgo, settings, &device);
        let net = Box::new(source_play::browser::Net::new(Game::Csgo));
        let mut client = Self::over(session, look, wire, runtime, net, source_play::browser::sound(Game::Csgo));
        if !device.webgl2 {
            client.fail(ClientError { code: Trouble::WebGl, detail: "no WebGL 2".to_owned(), retryable: false });
        }
        client
    }
    /// Without a browser there are no files, and the game says that its map is missing.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new(session: Session, settings: Settings, look: Rc<RefCell<Look>>, wire: Rc<RefCell<Wire>>) -> Self {
        let device = tf2_client::quality::Device { webgl2: true, pixel_ratio: 1.0, ..Default::default() };
        let runtime = Runtime::new(Game::Csgo, settings, &device);
        Self::over(session, look, wire, runtime, Box::new(files::Memory::default()), None)
    }

    /// With the files, the hands and the sound of a test.
    pub fn over(
        session: Session,
        look: Rc<RefCell<Look>>,
        wire: Rc<RefCell<Wire>>,
        runtime: Runtime,
        files: Box<dyn Fetch>,
        mut sound: Option<Box<dyn Sound>>,
    ) -> Self {
        if let Some(sound) = &mut sound {
            sound.set_volume(&runtime.seat.borrow().settings.volume);
        }
        let fov = FovState::new(runtime.seat.borrow().settings.fov);
        let mut view = ViewController::new(random);
        let camera = SourceCamera::default();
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
            session,
            wire,
            online: None,
            room: None,
            restore: None,
            joined: None,
            connected: false,
            look,
            runtime,
            files,
            sound,
            late: LateStartFilter::new(TICK_INTERVAL),
            phase: Phase::Loading,
            progress: Progress::new(&[]),
            error: None,
            package: None,
            wanted: Files::default(),
            items: None,
            world: None,
            listen: Listen::default(),
            net: Net::default(),
            ticks: FixedStep::default(),
            view,
            fov,
            shown,
            paused: false,
            hud_age: f64::INFINITY,
            last_buttons: 0,
            camera,
            textures: 1,
            effects: Vec::new(),
            entities: Vec::new(),
            seed: (random() * f64::from(i32::MAX)) as u32,
            started: false,
            state: State::default(),
            at: 0.0,
            #[cfg(target_arch = "wasm32")]
            screen: None,
        }
    }

    /// The match, for a test to look into.
    pub fn game(&mut self) -> Option<&mut CsGame> {
        self.listen.game()
    }
    pub fn net(&self) -> &Net {
        &self.net
    }
    pub fn online(&mut self) -> Option<&mut Online> {
        self.online.as_mut()
    }

    fn fail(&mut self, error: ClientError) {
        if self.phase == Phase::Error {
            return;
        }
        self.phase = Phase::Error;
        self.error = Some(error);
        self.go_offline();
        self.listen.stop();
        self.files.cancel();
        if let Some(sound) = &mut self.sound {
            sound.stop_all();
        }
    }
    fn failed(&mut self, code: Trouble, detail: impl Into<String>, retryable: bool) {
        self.fail(ClientError { code, detail: detail.into(), retryable });
    }

    // ── Loading ──────────────────────────────────────────────────────────

    fn arrived(&mut self, path: &str, got: Fetched) {
        if let Some(load) = &mut self.package
            && load.has_asked(path)
        {
            match load.arrived(path, got, &mut self.progress, self.files.as_mut()) {
                Some(Ok(package)) => self.has_map(package),
                Some(Err(error)) => self.fail(error),
                None => {}
            }
            return;
        }
        let bytes = if let Fetched::Bytes(bytes) = got { Some(bytes) } else { None };
        if path == UI_INDEX {
            let index = bytes.and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
            match index.as_ref().and_then(|index| index["weapons"].as_str()) {
                Some(file) => {
                    let file = ["ui/", file].concat();
                    self.files.fetch(&file);
                    self.wanted.items = Some(file);
                }
                None => self.failed(Trouble::MapFailed, "CS:GO's weapon data is not published", true),
            }
        } else if self.wanted.items.as_deref() == Some(path) {
            let text = bytes.and_then(|bytes| String::from_utf8(bytes).ok()).ok_or("not there".to_owned());
            match text.and_then(|text| WeaponTable::from_json(&text)) {
                Ok(items) => {
                    let items = Arc::new(items);
                    self.look.borrow_mut().items = Some(items.clone());
                    crate::render::set_items(items.clone());
                    self.items = Some(items);
                }
                Err(why) => self.failed(Trouble::MapFailed, format!("CS:GO's weapon data: {why}"), true),
            }
        } else if self.wanted.nav.as_deref() == Some(path) {
            // Without it the bots make their own as they play.
            (self.wanted.nav_bytes, self.wanted.nav_is_here) = (bytes, true);
        } else {
            if let Some(sound) = &mut self.sound {
                sound.arrived(path, bytes.as_deref());
            }
            if let Some(world) = &mut self.world {
                world.stage.arrived(path, bytes.as_deref());
            }
        }
    }

    fn load_map(&mut self, name: &str) {
        let Some(map) = files::find_map(Game::Csgo, name) else {
            return self.failed(Trouble::MapMissing, format!("unknown map {name}"), false);
        };
        map.title.clone_into(&mut self.progress.title);
        self.package = Some(PackageLoad::start(Game::Csgo, map.name, &mut self.progress, self.files.as_mut()));
    }

    fn has_map(&mut self, package: Package) {
        match package.manifest.nav.clone() {
            Some(nav) => {
                self.files.fetch(&nav);
                self.wanted.nav = Some(nav);
            }
            None => self.wanted.nav_is_here = true,
        }
        let collision = Rc::new(package.collision());
        if let Some(sound) = &mut self.sound {
            let map = collision.clone();
            sound.set_blocked(Box::new(move |from, to| !is_clear(&map, from, to)));
        }
        self.progress.begin(Part::Textures, 1.0);
        self.progress.begin(Part::Models, 1.0);
        let stage = seam::open(&package, self.runtime.plan);
        self.world = Some(World { package, collision, stage, brushes: HashMap::new() });
    }

    /// Begins the match when the listen server has asked for it and everything is here.
    fn begin(&mut self, now: f64) {
        let (Some(items), Some(world)) = (&self.items, &mut self.world) else { return };
        if self.listen.game().is_some() || !self.wanted.nav_is_here {
            return;
        }
        let Some(room) = &self.room else { return };
        self.progress.begin(Part::World, 1.0);
        seam::preload(world.stage.as_mut(), &self.runtime.plan);
        let package = &world.package;
        let level = Level {
            map: Map::Brushes(Box::new(package.collision())),
            entities: package.bsp.entities.clone(),
            pvs: PvsCuller::new(Rc::new((*package.bsp).clone())).map(|pvs| Box::new(pvs) as Box<dyn Pvs>),
        };
        let online = self.online.is_some();
        let rules = Rules {
            map: room.map.clone(),
            mode: room.mode.clone(),
            name: room.name.clone(),
            max_players: if online { room.players } else { SEATS.max(room.players) },
            bots: if online { room.bots.min(room.players.saturating_sub(1)) } else { room.bots },
            difficulty: room.difficulty,
            seed: self.seed,
            owner: self.listen.local_player(),
        };
        let crew = crew(self.wanted.nav_bytes.take().as_deref(), package.bsp.clone());
        let game = match self.restore.take() {
            Some(written) => CsGame::restore(&written, level, items, crew, rules.owner),
            None => Ok(CsGame::new(&rules, level, items, crew)),
        };
        let game = game.map(|mut game| {
            if online {
                // Each snapshot in one datagram.
                game.host.host.snapshot_max_bytes = tf2_net::wire::PEER_SNAPSHOT_MAX;
            }
            game
        });
        let mut out = Vec::new();
        self.listen.loaded(game, now, &mut out);
        self.progress.finish(Part::World);
        self.carry(out, now);
    }

    fn carry(&mut self, out: Vec<Out>, now: f64) {
        for one in out {
            match one {
                Out::Joined(_) => {
                    self.progress.finish(Part::Connect);
                    self.connected = true;
                    self.runtime.tell(ClientEvent::Connection(Connection::Connected));
                    // One that took a match over has its room already.
                    self.as_host(now, |host, out| host.start(out));
                }
                Out::Snapshot(bytes) => self.net.snapshot(&bytes, now),
                Out::Events(bytes) => self.net.reliable(&bytes, now),
                Out::Closed(why, detail) => {
                    let code = if why == Failure::Map { Trouble::MapFailed } else { Trouble::Room };
                    self.failed(code, detail, true);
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

    // ── A room ───────────────────────────────────────────────────────────

    /// Something for the room, when this page hosts one, and what comes of it.
    fn as_host(&mut self, now: f64, what: impl FnOnce(&mut Host, &mut Vec<host::Out>)) {
        let mut out = Vec::new();
        if let Some(host) = self.online.as_mut().and_then(Online::host) {
            what(host, &mut out);
        }
        self.carry_host(out, now);
    }

    fn carry_host(&mut self, out: Vec<host::Out>, now: f64) {
        for one in out {
            let Some(online) = &mut self.online else { return };
            match one {
                host::Out::Net(net) => online.carry(net),
                host::Out::Match(ask) => {
                    let mut out = Vec::new();
                    self.listen.peer(ask, &mut out);
                    self.carry(out, now);
                }
                host::Out::Checkpoint => {
                    let mut out = Vec::new();
                    self.listen.write_down(&mut out);
                    self.carry(out, now);
                }
                host::Out::Hosted(hosted) => {
                    online.account = Some(hosted.host_user_id);
                    self.runtime.tell(ClientEvent::Room(hosted.code));
                }
                host::Out::Refused(why) if why == "auth-required" => {
                    self.failed(Trouble::AuthRequired, signal::event::HOST, false);
                }
                // There is no chat to show, and nothing that hands a room over by hand.
                host::Out::Refused(_) | host::Out::Chat(_) | host::Out::Seats | host::Out::Transferred(_) => {}
            }
        }
    }

    fn write_down(&mut self, now: f64) {
        let local = self.listen.local_player();
        let seats = self.online.as_mut().map(|online| online.seats(local)).unwrap_or_default();
        let written = self.listen.game().and_then(|game| {
            let tick = Match::tick_count(game);
            Some((online::pack(&seats, &game.host.checkpoint().ok()?), tick))
        });
        let mut out = Vec::new();
        self.listen.written_down(written, &mut out);
        self.carry(out, now);
    }

    fn carry_member(&mut self, out: Vec<join::Out>, now: f64) {
        for one in out {
            let Some(online) = &mut self.online else { return };
            match one {
                join::Out::Net(net) => online.carry(net),
                join::Out::Admitted(room) => self.runtime.tell(ClientEvent::Room(room.code)),
                join::Out::Joined(joined) => self.has_joined(joined),
                join::Out::Snapshot(bytes) => self.net.snapshot(&bytes, now),
                join::Out::Events(bytes) => self.net.reliable(&bytes, now),
                join::Out::Reconnecting => self.is_away(),
                join::Out::Migrating(_) => {
                    // The match moves: what was known of the old host's goes.
                    self.net.restart();
                    self.joined = None;
                    self.is_away();
                }
                join::Out::Promoted { hosted, checkpoint, .. } => {
                    self.become_host(hosted, checkpoint, now);
                    return;
                }
                join::Out::Ended(why) => self.has_ended(why),
                join::Out::Connected(_) | join::Out::Chat(_) | join::Out::Peers(_) | join::Out::Clock(_) => {}
            }
        }
        self.start_prediction();
    }

    fn is_away(&mut self) {
        self.connected = false;
        self.runtime.tell(ClientEvent::Connection(Connection::Reconnecting));
    }

    fn has_joined(&mut self, joined: Joined) {
        self.progress.finish(Part::Connect);
        self.connected = true;
        self.runtime.tell(ClientEvent::Connection(Connection::Connected));
        let same = self.joined.as_ref().is_some_and(|had| had.code == joined.code && had.player_id == joined.player_id);
        if !same {
            self.net.restart();
        }
        let map = joined.map.clone();
        self.joined = Some(joined);
        if self.package.is_none() {
            self.load_map(&map);
        }
    }

    fn has_ended(&mut self, why: Ended) {
        let (code, detail, again) = match why {
            Ended::HostLeft => (Trouble::HostLeft, "the host left", false),
            Ended::Kicked => (Trouble::Kicked, "kicked by the host", false),
            Ended::AuthRequired => (Trouble::AuthRequired, signal::event::JOIN, false),
            Ended::ConnectionLost | Ended::RelayFull => (Trouble::PeerConnect, why.word(), true),
            Ended::WrongGame => (Trouble::WrongGame, why.word(), false),
            _ => (Trouble::Room, why.word(), why != Ended::Refused),
        };
        self.failed(code, detail, again);
    }

    /// The hub made this page the host: the match goes on here from what the host before wrote down, on our seat, and
    /// the others are let in on theirs. Without that it cannot go on.
    fn become_host(&mut self, hosted: Hosted, written: Option<Vec<u8>>, now: f64) {
        let written = written.as_deref().and_then(online::unpack).map(|(seats, game)| (seats, game.to_vec()));
        let (Some((seats, game)), Some(joined)) = (written, self.joined.take()) else {
            if let Some(online) = &mut self.online {
                online.emit(signal::close(false));
            }
            return self.failed(Trouble::HostLeft, "the host left (nothing to continue from)", false);
        };
        let room = Room {
            map: joined.map,
            mode: joined.mode,
            name: joined.name,
            players: joined.max_players.max(0) as usize,
            bots: 0,
            difficulty: 1,
            player: hosted.host_name.clone(),
        };
        self.net.restart();
        self.listen = Listen::default();
        self.restore = Some(game);
        self.runtime.tell(ClientEvent::Room(hosted.code.clone()));
        let account = hosted.host_user_id.clone();
        self.open(room, Some(joined.player_id), now);
        if let Some(online) = &mut self.online {
            online.account = Some(account);
        }
        self.as_host(now, |host, out| {
            host.start_promoted(hosted, now, out);
            host.seats_restored(seats, now, out);
        });
    }

    /// A match of this page's that others may come into. `seat` is the one it had as a member, when it takes over.
    fn open(&mut self, room: Room, seat: Option<i32>, now: f64) {
        let players = room.players.min(tf2_net::words::PEER_MAX_PLAYERS) as i32;
        let announced = signal::Room {
            game: Some(GAME),
            map: room.map.clone(),
            mode: Some(room.mode.clone()),
            max_players: players,
            bot_count: room.bots as i32,
            bot_difficulty: DIFFICULTIES[room.difficulty.clamp(0, 3) as usize].to_owned(),
            name: room.name.clone(),
            ..signal::Room::default()
        };
        let options = host::Options { local_player: seat.unwrap_or(LOCAL_PLAYER), servers: None, wall_ms: wall_ms() };
        let host = Host::new(announced, options);
        self.online = Some(Online::new(Role::Host(Box::new(host)), self.wire.clone()));
        let hosting = Hosting { peers: Some(BEATS), restored: seat.is_some(), local_player: seat };
        self.run(room, players, hosting, now);
    }

    /// The listen server, which asks for the match.
    fn run(&mut self, room: Room, players: i32, hosting: Hosting, now: f64) {
        let setup = Setup {
            match_id: "LOCAL".to_owned(),
            map: room.map.clone(),
            mode: room.mode.clone(),
            name: room.name.clone(),
            max_players: players,
        };
        let me = PlayerInfo { name: room.player.clone(), ..PlayerInfo::default() };
        self.room = Some(room);
        self.listen.start(setup, hosting, me, now, &mut Vec::new());
    }

    /// The hub and the other players, once for each frame.
    fn talk(&mut self, now: f64) {
        let Some(online) = &mut self.online else { return };
        match online.listen(now) {
            online::Out::Host(out) => self.carry_host(out, now),
            online::Out::Member(out) => self.carry_member(out, now),
        }
    }

    fn go_offline(&mut self) {
        if let Some(mut online) = self.online.take() {
            online.stop(self.at);
        }
    }

    fn start_prediction(&mut self) {
        let (Some(world), Some(items)) = (&self.world, &self.items) else { return };
        if !self.net.wants_prediction() {
            return;
        }
        let deathmatch = self.net.snap.hello.as_ref().is_some_and(|hello| hello.mode == "dm");
        let map = Map::Brushes(Box::new(world.package.collision()));
        let entities = world.package.bsp.entities.clone();
        let (seed, name) = (self.net.seed(), self.net.name());
        if let Some(player) = CsPredicted::new(map, entities, deathmatch, items.clone(), seed, &name) {
            self.net.predict(player);
        }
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

    // ── The frame ────────────────────────────────────────────────────────

    fn pads() -> Vec<Option<tf2_client::input::Pad>> {
        #[cfg(target_arch = "wasm32")]
        return source_play::browser::pads();
        #[cfg(not(target_arch = "wasm32"))]
        return Vec::new();
    }

    fn play(&mut self, now: f64) {
        let Some((frame, asked)) = self.runtime.frame(now, &Self::pads()) else { return };
        // The page heard of them as events; nothing here goes by them.
        drop(asked);
        let settings = self.runtime.seat.borrow().settings.clone();
        self.net.now += frame.dt;
        {
            let mut input = self.runtime.input();
            input.look_scale = zoom_scale(self.fov.current(self.net.now), settings.fov, settings.zoom_ratio);
            input.look(&mut self.net.view_angles, &settings, true);
            input.mouse = Default::default();
            (input.look_yaw, input.look_pitch) = (0.0, 0.0);
        }
        self.net.server_time = if self.net.clock.is_synced() { self.net.clock.server_time(now) } else { 0.0 };
        self.watch();
        // The wheel is used with the pointer: it is given back while it is up.
        if self.runtime.input().cursor && self.runtime.seat.borrow().locked {
            self.lock_pointer(false);
        }
        let due = if self.paused { 0 } else { self.ticks.advance(frame.dt * self.net.timescale) };
        for at in 0..due {
            self.tick((self.net.server_time / TICK_INTERVAL).floor() + f64::from(at), &settings, now);
        }
        self.place(now);
        let input = self.see(&frame, now);
        self.hear(frame.dt);
        self.paint(&frame, input.as_ref(), &settings);
        self.hud_age += frame.dt;
        if self.hud_age >= 1.0 / HUD_HZ {
            self.hud_age = 0.0;
            self.make_hud();
        }
    }

    /// Whom to watch, while dead or a spectator: attack is the next one, the second attack the one before.
    fn watch(&mut self) {
        let (held, busy) = {
            let input = self.runtime.input();
            (input.buttons(), input.menu_open || input.suspended)
        };
        let pressed = held & !self.last_buttons;
        self.last_buttons = held;
        if self.net.alive() || busy {
            return;
        }
        if pressed & (IN_ATTACK | IN_ATTACK2) != 0 {
            self.view.target = self.pick(self.view.target, pressed & IN_ATTACK == 0);
        }
        if self.is_spectator() && pressed & IN_JUMP != 0 {
            self.view.cycle_mode();
        }
    }

    fn is_spectator(&self) -> bool {
        self.net.me().is_none() || self.net.team() <= TEAM_SPECTATOR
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
            if let Some(member) = self.online.as_mut().and_then(Online::member) {
                let mut out = Vec::new();
                member.send_input(&packet, now, &mut out);
                return self.carry_member(out, now);
            }
            let mut out = Vec::new();
            self.listen.input(&packet, &mut out);
            self.carry(out, now);
        }
    }

    /// Where every entity is in this picture: the others a little behind, this player ahead.
    fn place(&mut self, now: f64) {
        let render_time = self.net.server_time - self.net.clock.interp;
        let local = self.net.local();
        let mut places = HashMap::new();
        self.entities.clear();
        let mut values = Vec::new();
        let mut brushes = Vec::new();
        for entity in self.net.snap.entities() {
            let sampled = self.net.buffer.sample(entity.key, render_time, &mut values).is_some();
            let mut all = fields(entity, if sampled { &values } else { &entity.values });
            let kind = entity.schema.kind;
            let id = entity.key as i32;
            let mine = id == local && kind == "cs_player";
            if mine {
                all = fields(entity, &entity.values);
                let mut set = |name: &str, n: f64| _ = all.insert(name.to_owned(), Field::Number(n));
                if let Some(ahead) = &self.net.prediction {
                    let at = ahead.shown_origin(now);
                    for (name, n) in [("ox", at.x), ("oy", at.y), ("oz", at.z)] {
                        set(name, n);
                    }
                    if let Some(p) = ahead.player.player() {
                        let v = p.mv.velocity;
                        for (name, n) in [("vx", v.x), ("vy", v.y), ("vz", v.z)] {
                            set(name, n);
                        }
                        set("ducked", f64::from(u8::from(p.mv.ducked)));
                    }
                }
                set("eyePitch", self.net.view_angles.x);
                set("eyeYaw", self.net.view_angles.y);
                set("yaw", self.net.view_angles.y);
            }
            let state = Shown { id, kind: kind.to_owned(), fields: all, ..Shown::default() };
            let mut at = state.origin();
            if kind == "brush" {
                brushes.push(state);
                continue;
            }
            if mine {
                at.z += 48.0;
            }
            places.insert(id, at);
            self.entities.push(state);
        }
        self.net.buffer.prune(render_time);
        if let Some(world) = &self.world {
            // Doors and lifts sound from their middle.
            for state in &brushes {
                let (mut at, model) = (state.origin(), state.num("bspModel") as usize);
                if let Some(m) = world.package.bsp.models.get(model) {
                    at += (m.mins + m.maxs) * 0.5;
                }
                places.insert(state.id, at);
            }
        }
        if let Some(sound) = &mut self.sound {
            sound.place(local, &places);
        }
        self.entities.append(&mut brushes);
    }

    fn target(&self, id: i32) -> Option<ViewTarget> {
        let state = self.entities.iter().find(|state| state.id == id && state.kind == "cs_player")?;
        let mut eye = state.origin();
        eye.z += if state.flag("ducked") { CS_DUCK_VIEW_Z } else { CS_VIEW_Z };
        let angles = Vec3::new(state.num("eyePitch"), state.num("eyeYaw"), 0.0);
        Some(ViewTarget { id, eye, angles, alive: state.num("lifeState") as i32 == LIFE_ALIVE })
    }

    /// The next one alive: of one's own side, or anybody for a spectator.
    fn pick(&self, after: i32, back: bool) -> i32 {
        let team = self.net.team();
        let mut ids: Vec<i32> = self
            .entities
            .iter()
            .filter(|s| s.kind == "cs_player" && s.id != self.net.local())
            .filter(|s| s.num("lifeState") as i32 == LIFE_ALIVE)
            .filter(|s| team <= TEAM_SPECTATOR || s.num("team") as i32 == team)
            .map(|s| s.id)
            .collect();
        ids.sort_unstable();
        if back {
            ids.iter().rev().find(|id| **id < after).or(ids.last()).copied().unwrap_or(-1)
        } else {
            ids.iter().find(|id| **id > after).or(ids.first()).copied().unwrap_or(-1)
        }
    }

    /// The camera, and the weapon before it.
    fn see(&mut self, frame: &FrameInfo, now: f64) -> Option<ViewModelInput> {
        let alive = self.net.alive();
        let me = self.net.me();
        let ahead = self.net.prediction.as_ref();
        let player = ahead.and_then(|ahead| ahead.player.player());
        let origin = match ahead {
            Some(ahead) => ahead.shown_origin(now),
            None => Vec3::new(num(me, "ox"), num(me, "oy"), num(me, "oz")),
        };
        let eye_height = if crate::hud::flag(me, "ducked") { CS_DUCK_VIEW_Z } else { CS_VIEW_Z };
        let weapon = player.and_then(|p| p.active_weapon());
        // The scope. The rate is what the page's TypeScript has, where it is taken for seconds.
        let (mut zoom, mut rate) = (0.0, 360.0);
        if let Some(gun) = weapon.filter(|gun| alive && gun.is_gun() && gun.zoom_level > 0) {
            let level = gun.zoom_level.min(2) as usize;
            zoom = gun.info.zoom_fov[level - 1];
            let time = gun.info.zoom_time.get(level).copied().unwrap_or(0.1).max(0.05);
            rate = ((90.0 - zoom).abs() / time).max(30.0);
        }
        let scoped = zoom > 0.0;
        self.fov.set(zoom, if alive { rate } else { 0.1 }, self.net.now);
        let first = FirstPerson {
            origin,
            view_offset_z: player.map_or(eye_height, |p| p.mv.view_offset_z),
            angles: self.net.view_angles,
            velocity: player.map_or(Vec3::ZERO, |p| p.mv.velocity),
            punch: player.map_or(Vec3::ZERO, |p| {
                // The view follows a share of the aim's kick; bullets follow all of it.
                let kick = Vec3::new(p.aim_punch.x, p.aim_punch.y, 0.0) * VIEW_RECOIL_TRACKING;
                p.mv.punch_angle + if alive { kick } else { Vec3::ZERO }
            }),
            on_static_ground: player.is_some_and(|p| p.mv.flags & FL_ONGROUND != 0),
            dt: frame.dt,
        };
        let map = self.world.as_ref().map(|world| world.collision.clone());
        let trace = |from: Vec3, to: Vec3| match &map {
            Some(map) => camera_trace(map.as_ref(), from, to, CAMERA_HALF),
            None => (to, 1.0),
        };
        let fov = self.fov.current(self.net.now);
        let mut view = std::mem::replace(&mut self.view, ViewController::new(random));
        self.shown = view.update(&ViewFrame {
            now: self.net.now,
            dt: frame.dt,
            alive,
            spectator: self.is_spectator(),
            first,
            view_angles: self.net.view_angles,
            roam_origin: origin,
            player: &|id| self.target(id),
            pick_target: &|after, back| self.pick(after, back),
            fov,
            third_person: false,
            trace: &trace,
        });
        self.view = view;
        self.net.eye = self.shown.origin;
        let weapon = self.net.prediction.as_ref()?.player.player()?.active_weapon()?;
        (alive && self.shown.draw_view_model).then(|| ViewModelInput {
            team: self.net.team(),
            defindex: weapon.defindex(),
            vm_activity: weapon.vm_activity,
            vm_activity_seq: weapon.vm_activity_seq,
            eye_origin: self.shown.origin,
            eye_angles: self.shown.angles,
            velocity: first.velocity,
            visible: !scoped,
            ..ViewModelInput::default()
        })
    }

    /// What was said since the last frame, and the ear.
    fn hear(&mut self, _dt: f64) {
        let local = self.net.local();
        for happened in std::mem::take(&mut self.net.happened) {
            let (event, tick) = match happened {
                Happened::Event(event, tick) => (event, Some(tick as i64)),
                Happened::Own(event) => (event, None),
            };
            match event {
                SimEvent::Sound(sound) => {
                    // A loop's stop goes ahead of the snapshot that its start is in.
                    if let Some(tick) = tick {
                        if sound.stop {
                            self.late.stopped(sound.entity, &sound.name, tick);
                        } else if !self.late.admits(sound.entity, &sound.name, tick) {
                            continue;
                        }
                    }
                    if let Some(speakers) = &mut self.sound {
                        speakers.emit(AudioEmit::from(&sound));
                    }
                }
                SimEvent::Effect(effect) => self.effects.push(effect),
                SimEvent::Death(death) => {
                    if let Some(world) = &mut self.world {
                        seam::died(world.stage.as_mut(), &death);
                    }
                    if death.victim != local {
                        continue;
                    }
                    let killer = if death.attacker > 0 && death.attacker != local { death.attacker } else { -1 };
                    let corpse = self.entities.iter().find(|s| s.id == local).map_or(self.net.eye, Shown::origin);
                    self.view.died(self.net.now, killer, corpse, self.net.view_angles);
                }
                _ => {}
            }
        }
        if let Some(sound) = &mut self.sound {
            sound.update(self.shown.origin, self.shown.angles);
        }
    }

    fn paint(&mut self, frame: &FrameInfo, in_hand: Option<&ViewModelInput>, settings: &Settings) {
        self.camera.set(self.shown.origin, self.shown.angles, self.shown.fov);
        let Some(world) = &mut self.world else { return };
        for file in world.stage.wants() {
            self.files.fetch(&file);
        }
        let mut moved = Vec::new();
        self.entities.retain(|state| {
            if state.kind != "brush" {
                return true;
            }
            let model = state.num("bspModel") as usize;
            if model > 0 {
                let hidden = state.num("effects") as u32 & EF_NODRAW != 0;
                let mut now = Brush { model, origin: state.origin(), angles: state.angles(), visible: Some(!hidden) };
                let had = world.brushes.insert(model, now);
                if had != Some(now) {
                    // One that was never hidden is left as the map has it.
                    now.visible = now.visible.filter(|visible| had.is_some_and(|had| had.visible != Some(*visible)));
                    moved.push(now);
                }
            }
            false
        });
        world.stage.update(&Picture {
            time: self.net.server_time - self.net.clock.interp,
            dt: frame.dt,
            local_player: self.net.snap.local_entity as i32,
            local_team: num(self.net.snap.local_player(), "team") as i32,
            first_person: !self.shown.draw_local_body,
            camera: self.camera,
            viewmodel_fov: settings.viewmodel_fov,
            entities: &self.entities,
            brushes: &moved,
            viewmodel: seam::in_hand(in_hand),
            effects: &self.effects,
            world: Some(world.collision.as_ref()),
        });
        self.effects.clear();
    }

    fn make_hud(&mut self) {
        let Some(items) = &self.items else { return };
        let map = self.world.as_ref().map_or("", |world| world.package.name.as_str());
        let fps = self.runtime.meter.fps;
        let (state, hud) = self.net.hud(items, map, self.connected, fps, self.shown.angles.y);
        let mut look = self.look.borrow_mut();
        look.state.clone_from(&state);
        look.hud = hud;
        self.state = state;
    }

    /// Alone the match stands still under the menu, and goes on from there: the picture's clock is held with it.
    fn pause(&mut self, on: bool) {
        if !matches!(self.session, Session::Offline(_)) || self.paused == on {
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

    /// None where nobody knows it. A host is where the match is.
    fn ping(&self) -> Option<f64> {
        match self.online.as_ref().map(|online| &online.role) {
            Some(Role::Member(member)) => member.ping_ms(),
            _ => Some(0.0),
        }
    }

    /// Something for the match, and what comes back.
    fn ask(&mut self, command: Command, now: f64) {
        if let Some(member) = self.online.as_mut().and_then(Online::member) {
            let mut out = Vec::new();
            member.command(command, now, &mut out);
            return self.carry_member(out, now);
        }
        let mut out = Vec::new();
        self.listen.command(command, &mut out);
        self.carry(out, now);
    }
}

impl Client for CsClient {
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
        self.files.fetch(UI_INDEX);
        self.wire.borrow_mut().heard.clear();
        match self.session.clone() {
            Session::Offline(room) => {
                self.load_map(&room.map);
                let seats = SEATS.max(room.players) as i32;
                self.run(room, seats, Hosting::default(), self.at);
            }
            Session::Host(room) => {
                self.load_map(&room.map);
                self.open(room, None, self.at);
            }
            Session::Join { code, .. } => {
                let options = join::Options { game: Some(GAME), can_host: true, ..join::Options::default() };
                let mut member = Joining::new(&code, options);
                let mut out = Vec::new();
                member.start(self.at, &mut out);
                self.online = Some(Online::new(Role::Member(Box::new(member)), self.wire.clone()));
                self.carry_member(out, self.at);
            }
        }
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
        if let Some(game) = self.listen.game() {
            let scale = game.host.timescale();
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
            self.screen = Some(Screen { renderer: gl::Renderer::new(self.runtime.quality()), devices, frame: None });
        }
        if self.phase != Phase::Running {
            return;
        }
        let time = self.net.server_time - self.net.clock.interp;
        let quality = self.runtime.quality();
        let (Some(world), Some(screen)) = (&mut self.world, &mut self.screen) else { return };
        screen.renderer.quality = quality;
        let mut camera = self.camera;
        camera.aspect = on.width / on.height.max(1.0);
        screen.frame = Some(world.stage.frame(&camera, camera.origin, time));
        if let Some(frame) = &screen.frame
            && !screen.renderer.draw(on, world.stage.scene(), frame)
        {
            self.failed(Trouble::ContextLost, "WebGL context lost", true);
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
            HudCommand::Extra { command, args } => self.ask(Command::Extra(ExtraCommand { command, args }), now),
            HudCommand::Pause(on) => self.pause(on),
            HudCommand::Disconnect => self.runtime.tell(ClientEvent::Exit),
            // Nobody else is here to read it, and the rest is TF2's.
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
        self.fov.set_default(settings.fov);
        if let Some(sound) = &mut self.sound {
            sound.set_volume(&settings.volume);
        }
        self.runtime.seat.borrow_mut().settings = settings;
    }
    fn stats(&self) -> Stats {
        Stats { entities: self.entities.len(), ping_ms: self.ping(), ..self.runtime.stats() }
    }
    fn seats(&self) -> Option<Vec<tf2_net::session::SeatInfo>> {
        match &self.online.as_ref()?.role {
            Role::Host(host) => Some(host.seats()),
            Role::Member(_) => None,
        }
    }
    fn kick(&mut self, player: i32) {
        let now = self.at;
        self.as_host(now, |host, out| host.kick(player, now, out));
    }
    fn is_authority(&self) -> bool {
        !matches!(&self.online, Some(Online { role: Role::Member(_), .. }))
    }
    fn position(&self) -> Option<[Vec3; 3]> {
        let velocity = self.net.prediction.as_ref()?.player.player()?.mv.velocity;
        Some([self.shown.origin, self.net.view_angles, velocity])
    }
    fn look(&mut self, angles: Vec3) {
        self.net.view_angles = angles;
    }
    fn stop(&mut self) {
        self.go_offline();
        self.listen.stop();
        self.files.cancel();
        if let Some(sound) = &mut self.sound {
            sound.stop_all();
        }
        self.phase = Phase::Ended;
        #[cfg(target_arch = "wasm32")]
        {
            self.screen = None;
        }
    }
}
