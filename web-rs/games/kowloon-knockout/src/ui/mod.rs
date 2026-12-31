//! The screens and what happens between them: the store, the router of the hub's messages and the match's clock
//! (`lib/kowloon-knockout/store.ts`, `useMultiplayerSync.ts`, `KowloonKnockout.tsx`, `GameView.tsx`).

pub mod fight;
pub mod lobby;
pub mod menu;
mod picture;
pub mod save;

use std::collections::BTreeMap;

use kit::cx::Live;
use kit::{Answer, Cx, Game, Html, Key, Pointer, Pointing, Start, html};
use serde::{Deserialize, Serialize};

use crate::engine::input::{Controls, punch_key};
use crate::engine::world::{Config, Mode, Outside, Seat, SeatKind, default_seat_name};
use crate::engine::{Class, DEFAULT_MODEL, Punch, TABLES, classes, model};
use crate::net::client::{Client, Config as RoomConfig, Listing, Lobby, Start as MatchStart, Told};
use crate::net::session::{HudFighter, SeatInfo, Session};
use save::Graphics;

pub const NS: &str = "c-kowloon-knockout";
pub const PAGE: &str = "/kowloon-knockout";
const DUMMY: &str = "DUMMY";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Screen {
    #[default]
    Menu,
    Select,
    Lobby,
    Fight,
    Result,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Panel {
    Controls,
    Combos,
    Graphics,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Fight,
    Versus,
    Training,
    Panel(Panel),
    ClosePanel,
    Quality(usize),
    MenuFighters(usize),
    // Choosing.
    Class(Class),
    Step(i32),
    Models,
    Model(String),
    Count(u8),
    Teams(bool),
    Difficulty(f64),
    Back,
    Next,
    // The lobby.
    Create,
    ShowCode,
    Code(String),
    JoinCode,
    Join(String),
    Public(bool),
    Arena(u8),
    RoomMode(Mode),
    RoomPublic(bool),
    Start,
    Leave,
    CopyCode,
    CopyLink,
    // The fight.
    Punch(Punch),
    Block(bool),
    Swap,
    Record,
    Stop,
    Play,
    Clear,
    Spacing,
    Hitbox,
    Exit,
    Dance,
    Reload,
    // The result.
    Again,
    MainMenu,
    #[serde(skip)]
    Finger(Pointer),
    #[serde(skip)]
    Resized(f64),
    #[serde(skip)]
    Net(Live),
    /// The lobby list is asked for again.
    #[serde(skip)]
    Poll(u32),
    #[serde(skip)]
    Expire(u32),
    #[serde(skip)]
    Copied(u32),
    /// The clock while the tab is hidden, when no frame is painted.
    #[serde(skip)]
    Tick(u32),
    #[serde(skip)]
    Result(u32),
    /// Which models the site holds: TF2's, then each game's `mdl/index.json`.
    #[serde(skip)]
    Index(usize, Answer),
}

/// What the site holds of the other games' models. Every failure is "not there".
#[derive(Default)]
pub struct Roster {
    answered: [bool; 4],
    tf2: Vec<String>,
    /// For each game, its MDL paths and where each one's GLB is.
    mdl: BTreeMap<&'static str, BTreeMap<String, Option<String>>>,
}

const GAMES: [(&str, &str); 3] = [
    ("hl2", "/api/hl2-game/assets/mdl/index.json"),
    ("portal", "/api/portal-game/assets/mdl/index.json"),
    ("csgo", "/api/csgo-game/assets/mdl/index.json"),
];

impl Roster {
    fn known(&self) -> bool {
        self.answered.iter().all(|answered| *answered)
    }

    pub fn has(&self, id: &str) -> bool {
        let def = model(id);
        if def.id.0 == DEFAULT_MODEL {
            return true;
        }
        if !self.known() {
            return false;
        }
        match def.tf2 {
            Some(body) => self.tf2.iter().any(|had| had == body.0),
            None => def.sources.iter().any(|source| {
                let paths = self.mdl.get(source[0].0);
                paths.is_some_and(|paths| paths.contains_key(source[1].0))
            }),
        }
    }

    /// The models the site holds, the Y-Bot first; none while it has not said.
    pub fn ids(&self) -> Vec<&'static str> {
        if !self.known() {
            return Vec::new();
        }
        TABLES.models.0.iter().map(|def| def.id.0).filter(|id| self.has(id)).collect()
    }

    /// Where another game's model is to be had. None while the site has not said, `Some(None)` when it has not got it.
    pub fn url(&self, id: &str) -> Option<Option<String>> {
        if !self.known() {
            return None;
        }
        let def = model(id);
        Some(match def.tf2 {
            Some(body) => self.tf2.iter().any(|had| had == body.0).then(|| {
                let version = crate::scene::SCENE.builder.to_string();
                ["/api/tf2-loadout/models/", body.0, ".glb?v=", &version].concat()
            }),
            // The first game whose index names a file for it.
            None => def.sources.iter().find_map(|source| {
                let glb = self.mdl.get(source[0].0)?.get(source[1].0)?.as_deref()?;
                let folder = if glb.starts_with("mdl/") { "" } else { "mdl/" };
                Some(["/api/", &source[0], "-game/assets/", folder, glb].concat())
            }),
        })
    }

    fn hear(&mut self, index: usize, answer: Answer) {
        self.answered[index] = true;
        if index == 0 {
            #[derive(Deserialize)]
            struct Body {
                ids: Vec<String>,
            }
            self.tf2 = answer.found::<Body>().map(|body| body.ids).unwrap_or_default();
        } else {
            #[derive(Deserialize)]
            struct Entry {
                glb: Option<String>,
            }
            let body = answer.found::<BTreeMap<String, Entry>>().unwrap_or_default();
            let paths = body.into_iter().map(|(path, entry)| (path.to_lowercase(), entry.glb));
            self.mdl.insert(GAMES[index - 1].0, paths.collect());
        }
    }
}

pub struct MatchResult {
    pub winner: Option<u8>,
    pub mode: Mode,
    pub fighters: Vec<HudFighter>,
}

/// The floating stick under a thumb.
#[derive(Clone, Copy)]
pub struct Stick {
    pub finger: i32,
    pub origin: (f64, f64),
    pub knob: (f64, f64),
    pub radius: f64,
}

#[derive(Default)]
pub struct App {
    pub screen: Screen,
    pub panel: Option<Panel>,
    pub class: Option<Class>,
    pub model: &'static str,
    pub models_open: bool,
    pub roster: Roster,
    pub mode: Mode,
    pub count: u8,
    pub difficulty: f64,
    pub graphics: Graphics,
    // The room.
    pub multiplayer: bool,
    pub client: Client,
    pub lobby: Option<Lobby>,
    pub lobbies: Vec<Listing>,
    pub joining: bool,
    pub code: String,
    pub create_public: bool,
    pub copied: Option<(bool, u32)>,
    pub error: Option<String>,
    pub invite: Option<String>,
    pending: Option<Msg>,
    polls: u32,
    // The fight.
    pub session: Option<Session>,
    matches: u32,
    pub controls: Controls,
    pub reconnecting: bool,
    pub offline: Vec<u8>,
    pub result: Option<MatchResult>,
    dice: i32,
    pub width: f64,
    pub show: picture::Show,
    pub lefty: bool,
    pub stick: Option<Stick>,
}

/// `sanitizeLobbyCode`.
fn lobby_code(raw: &str) -> Option<String> {
    let code = raw.trim();
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let first = code.chars().next()?.is_ascii_alphanumeric();
    (first && (3..=32).contains(&code.len()) && code.chars().all(word)).then(|| code.to_owned())
}

impl App {
    pub fn class(&self) -> Class {
        self.class.unwrap_or(Class::JadeDragon)
    }

    pub fn touch(&self) -> bool {
        self.width > 0.0 && self.width < 768.0
    }

    fn set_class(&mut self, class: Class, cx: &mut Cx<Msg>) {
        self.class = Some(class);
        self.tell_fighter(cx);
    }

    /// In a room, what this seat plays is the hub's to know.
    fn tell_fighter(&mut self, cx: &mut Cx<Msg>) {
        if let Some(lobby) = &self.lobby {
            let team = lobby.seats.iter().find(|s| s.seat == lobby.you).map_or(lobby.you, |s| s.team);
            self.client.set_fighter(self.class(), team, self.model, cx);
        }
    }

    fn set_model(&mut self, id: &str, cx: &mut Cx<Msg>) {
        self.model = &model(id).id;
        cx.store(save::MODEL, self.model);
    }

    /// Ask the hub now if it is joined, else when it is.
    fn when_connected(&mut self, ask: Msg, cx: &mut Cx<Msg>) {
        self.error = None;
        if self.client.connected {
            self.update(ask, cx);
        } else {
            self.pending = Some(ask);
            self.client.connect(cx, Msg::Net);
        }
    }

    fn open_lobby(&mut self, cx: &mut Cx<Msg>) {
        self.screen = Screen::Lobby;
        self.joining = false;
        self.code.clear();
        self.client.connect(cx, Msg::Net);
        self.polls += 1;
        if self.client.connected {
            self.client.list_lobbies(cx);
        }
        cx.later(3000.0, Msg::Poll(self.polls));
    }

    fn leave_room(&mut self, cx: &mut Cx<Msg>) {
        self.client.disconnect(cx);
        self.reset_room();
    }

    fn reset_room(&mut self) {
        self.multiplayer = false;
        self.lobby = None;
        self.lobbies.clear();
        self.error = None;
        self.pending = None;
    }

    fn end_match(&mut self) {
        self.session = None;
        self.controls.release();
        self.stick = None;
        self.reconnecting = false;
        self.offline.clear();
    }

    fn begin(&mut self, session: Session, cx: &mut Cx<Msg>) {
        self.end_match();
        self.matches += 1;
        self.session = Some(session);
        self.screen = Screen::Fight;
        self.result = None;
        self.show.new_match();
        cx.later(250.0, Msg::Tick(self.matches));
    }

    /// Seat 0 is you, the rest the computer's.
    fn local_config(&mut self, cx: &mut Cx<Msg>) -> Config {
        let own = self.class();
        let pool: Vec<Class> = classes().filter(|class| *class != own).collect();
        let pick = |cx: &mut Cx<Msg>, of: usize| ((cx.random() * of as f64) as usize).min(of - 1);
        let rest: Vec<Class> = (1..self.count).map(|_| pool[pick(cx, pool.len())]).collect();
        let seats = (0..self.count).map(|i| {
            let class = if i == 0 { own } else { rest[usize::from(i) - 1] };
            let model_id = if i == 0 {
                self.model.to_owned()
            } else {
                TABLES.ai_models[pick(cx, TABLES.ai_models.len())].0.to_owned()
            };
            Seat {
                seat: i,
                class_name: class,
                model_id: Some(model_id),
                team: if self.mode == Mode::Teams { i % 2 } else { i },
                kind: if i == 0 { SeatKind::HumanLocal } else { SeatKind::Ai },
                display_name: if i == 0 { "YOU".to_owned() } else { default_seat_name(i, class, SeatKind::Ai) },
            }
        });
        Config { mode: self.mode, max_rounds: 3, ai_difficulty: self.difficulty, seats: seats.collect() }
    }

    fn training_config(&self) -> Config {
        let own = self.class();
        let seat = |seat: u8, class, kind, name: &str| Seat {
            seat,
            class_name: class,
            model_id: Some(self.model.to_owned()),
            team: seat,
            kind,
            display_name: name.to_owned(),
        };
        let dummy = if own == Class::IronBull { Class::StoneTiger } else { Class::IronBull };
        let seats = vec![seat(0, own, SeatKind::HumanLocal, "YOU"), seat(1, dummy, SeatKind::Remote, DUMMY)];
        Config { mode: Mode::Ffa, max_rounds: 1, ai_difficulty: 0.0, seats }
    }

    /// `match_start`: seat 0 hosts, everyone else watches the host.
    fn start_match(&mut self, start: MatchStart, cx: &mut Cx<Msg>) {
        self.multiplayer = true;
        let session = if start.you == 0 {
            let seats = start.seats.iter().map(|s| Seat {
                seat: s.seat,
                class_name: s.class(),
                model_id: Some(s.model().to_owned()),
                team: s.team,
                kind: match (s.seat == start.you, s.kind.as_str()) {
                    (true, _) => SeatKind::HumanLocal,
                    (false, "ai") => SeatKind::Ai,
                    _ => SeatKind::Remote,
                },
                display_name: s.name.clone(),
            });
            let config = Config {
                mode: start.mode,
                max_rounds: start.max_rounds,
                ai_difficulty: start.ai_difficulty,
                seats: seats.collect(),
            };
            Session::sim(&config, true, false, cx.now)
        } else {
            let seats = start.seats.iter();
            let seats = seats.map(|s| SeatInfo::new(s.seat, s.class(), s.team, &s.name, s.model()));
            Session::guest(seats.collect(), start.you, start.mode, cx.now)
        };
        self.begin(session, cx);
    }

    /// A thumb on the canvas, on the stick's side of the screen.
    fn finger(&mut self, pointer: &Pointer) {
        let at = (pointer.x, pointer.y);
        match (pointer.what, self.stick) {
            (Pointing::Down, None) => {
                let side = if self.lefty { self.width - at.0 } else { at.0 };
                if side <= self.width * 0.46 {
                    // Half the ring: clamp(104px, 28vmin, 150px).
                    let radius = (self.width * 0.28).clamp(104.0, 150.0) / 2.0;
                    let origin = (at.0.max(radius), at.1.max(radius));
                    let (knob, stick) = fight::stick_vector(at.0 - origin.0, at.1 - origin.1, radius);
                    self.controls.stick = stick;
                    self.stick = Some(Stick { finger: pointer.id, origin, knob, radius });
                }
            }
            (Pointing::Move, Some(mut held)) if held.finger == pointer.id => {
                let (dx, dy) = (at.0 - held.origin.0, at.1 - held.origin.1);
                let (knob, stick) = fight::stick_vector(dx, dy, held.radius);
                held.knob = knob;
                self.controls.stick = stick;
                self.stick = Some(held);
            }
            (Pointing::Up | Pointing::Cancel, Some(held)) if held.finger == pointer.id => {
                self.stick = None;
                self.controls.stick = (0.0, 0.0);
            }
            _ => {}
        }
    }

    /// The match's clock, from a frame or from the timer.
    fn run(&mut self, cx: &mut Cx<Msg>) {
        let Some(session) = &mut self.session else { return };
        let (now, clock) = (cx.now, cx.clock);
        let dice = &mut self.dice;
        let mut rand = || kit::js::mulberry32(dice);
        let held = cx.hands.keys.clone();
        let out = session.advance(now, &mut self.controls, &held, &mut Outside { now: clock, rand: &mut rand });
        for snapshot in &out.snapshots {
            self.client.send_snapshot(snapshot, cx);
        }
        if let Some(input) = out.input {
            self.client.send_input(input, cx);
        }
        if session.finished().is_some() {
            // The knockout's moment before the result.
            cx.later(1800.0, Msg::Result(self.matches));
        }
    }

    /// What the client heard (`useMultiplayerSync`).
    fn told(&mut self, told: Vec<Told>, cx: &mut Cx<Msg>) {
        for told in told {
            match told {
                Told::Ready => {
                    if self.lobby.is_none() {
                        self.client.list_lobbies(cx);
                    }
                    if let Some(code) = self.invite.take() {
                        self.client.join_room(&code.to_uppercase(), self.class(), self.model, cx);
                        cx.push(PAGE, "Kowloon Knockout");
                    }
                    if let Some(ask) = self.pending.take() {
                        self.update(ask, cx);
                    }
                }
                Told::Created(code) => {
                    if let Some(lobby) = &mut self.lobby {
                        lobby.code = code;
                    }
                }
                Told::Lobby(lobby) => {
                    self.mode = lobby.mode;
                    self.count = lobby.arena_size;
                    self.multiplayer = true;
                    self.error = None;
                    self.lobby = Some(lobby);
                    // A room that returned to its lobby pulls everyone back.
                    if matches!(self.screen, Screen::Fight | Screen::Result) {
                        self.end_match();
                        self.result = None;
                        self.screen = Screen::Lobby;
                    }
                }
                Told::Lobbies(lobbies) => self.lobbies = lobbies,
                Told::Start(start) => self.start_match(start, cx),
                Told::Input(seat, input) => {
                    if let Some(session) = &mut self.session {
                        session.input(seat, &input);
                    }
                }
                Told::Snapshot(snapshot) => {
                    if let Some(session) = &mut self.session {
                        session.snapshot(&snapshot, cx.now);
                        if session.finished().is_some() {
                            cx.later(1800.0, Msg::Result(self.matches));
                        }
                    }
                }
                Told::PeerStatus(seat, online) => {
                    self.offline.retain(|had| *had != seat);
                    if !online {
                        self.offline.push(seat);
                    }
                }
                Told::Reconnecting(tried) => {
                    self.reconnecting = true;
                    cx.later(crate::net::client::RESUME_WINDOW_MS, Msg::Expire(tried));
                }
                Told::Live => self.reconnecting = false,
                Told::Error(message) => {
                    self.reconnecting = false;
                    self.offline.clear();
                    let fatal = matches!(message.as_str(), "Host left the room" | "Disconnected" | "Room closed");
                    self.error = Some(message);
                    self.pending = None;
                    // The room is gone: back to the browser of rooms.
                    if fatal {
                        self.lobby = None;
                        if self.screen != Screen::Menu {
                            self.end_match();
                            self.screen = Screen::Lobby;
                            self.polls += 1;
                            cx.later(3000.0, Msg::Poll(self.polls));
                        }
                    }
                }
            }
        }
    }
}

impl Game for App {
    const ID: &'static str = "kowloon-knockout";
    const NAME: &'static str = "Kowloon Knockout";
    const CANVAS: bool = true;
    type Msg = Msg;

    /// The street's gradient, which the menu keeps.
    fn cover() -> Html {
        html! {
            div.kowloon-knockout {
                div.app-container {
                    div.menu-container.kk-menu data-key="menu" { (menu::street(None)) }
                }
            }
        }
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let invite = start.query("lobby").and_then(lobby_code);
        let mut app = App {
            model: save::read_model(start),
            count: 2,
            difficulty: 0.55,
            graphics: save::read_graphics(start),
            lefty: save::read_left(start),
            create_public: true,
            width: start.width,
            dice: (cx.random() * f64::from(i32::MAX)) as i32,
            invite,
            ..App::default()
        };
        cx.get("/api/tf2-loadout/models", |answer| Msg::Index(0, answer));
        for (i, (_, path)) in GAMES.iter().enumerate() {
            cx.get(path, move |answer| Msg::Index(i + 1, answer));
        }
        if app.invite.is_some() {
            app.multiplayer = true;
            app.open_lobby(cx);
        }
        app
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Fight | Msg::Versus => {
                self.multiplayer = matches!(msg, Msg::Versus);
                self.screen = Screen::Select;
                self.panel = None;
            }
            Msg::Training => {
                let session = Session::sim(&self.training_config(), false, true, cx.now);
                self.multiplayer = false;
                self.begin(session, cx);
            }
            Msg::Panel(panel) => self.panel = (self.panel != Some(panel)).then_some(panel),
            Msg::ClosePanel => self.panel = None,
            Msg::Quality(i) => {
                if let Some((value, ..)) = save::PRESETS.get(i) {
                    self.graphics.preference = (*value).to_owned();
                    save::write_graphics(&self.graphics, cx);
                }
            }
            Msg::MenuFighters(i) => {
                if let Some((value, ..)) = save::MENU_FIGHTERS.get(i) {
                    self.graphics.menu_fighters = (*value).to_owned();
                    save::write_graphics(&self.graphics, cx);
                }
            }
            Msg::Class(class) => self.set_class(class, cx),
            Msg::Step(by) => {
                let all: Vec<Class> = classes().collect();
                let at = self.class() as i32 + by;
                self.set_class(all[at.rem_euclid(all.len() as i32) as usize], cx);
            }
            Msg::Models => self.models_open = !self.models_open,
            Msg::Model(id) => {
                self.set_model(&id, cx);
                self.models_open = false;
                self.tell_fighter(cx);
            }
            Msg::Count(count) => {
                self.count = count.clamp(2, 4);
                // Teams need an even number.
                if !self.count.is_multiple_of(2) {
                    self.mode = Mode::Ffa;
                }
            }
            Msg::Teams(teams) => {
                self.mode = if teams && self.count.is_multiple_of(2) { Mode::Teams } else { Mode::Ffa };
            }
            Msg::Difficulty(difficulty) => self.difficulty = difficulty,
            Msg::Back => {
                if self.screen == Screen::Lobby {
                    self.leave_room(cx);
                    self.screen = Screen::Select;
                } else {
                    self.reset_room();
                    self.screen = Screen::Menu;
                }
            }
            Msg::Next => {
                if self.multiplayer {
                    self.open_lobby(cx);
                } else {
                    let session = Session::sim(&self.local_config(cx), false, false, cx.now);
                    self.begin(session, cx);
                }
            }
            Msg::Create => {
                if self.client.connected {
                    self.client.create_room(self.mode, self.class(), self.model, self.create_public, cx);
                } else {
                    self.when_connected(Msg::Create, cx);
                }
            }
            Msg::ShowCode => {
                self.joining = true;
                cx.focus(".lobby-input");
            }
            Msg::Code(code) => self.code = code.to_uppercase().chars().take(6).collect(),
            Msg::JoinCode => {
                if self.code.len() != 6 {
                    let t = kit::use_t(NS);
                    self.error = Some(t.s("enter-room-code", "Enter a 6-character room code").to_owned());
                } else {
                    let code = self.code.clone();
                    self.update(Msg::Join(code), cx);
                }
            }
            Msg::Join(code) => {
                if self.client.connected {
                    self.error = None;
                    self.client.join_room(&code, self.class(), self.model, cx);
                } else {
                    self.when_connected(Msg::Join(code), cx);
                }
            }
            Msg::Public(public) => self.create_public = public,
            Msg::Arena(size) => {
                let config = RoomConfig { mode: None, arena_size: Some(size), is_public: None };
                self.client.set_config(&config, cx);
            }
            Msg::RoomMode(mode) => {
                let config = RoomConfig { mode: Some(mode), arena_size: None, is_public: None };
                self.client.set_config(&config, cx);
            }
            Msg::RoomPublic(public) => {
                let config = RoomConfig { mode: None, arena_size: None, is_public: Some(public) };
                self.client.set_config(&config, cx);
            }
            Msg::Start => self.client.start(cx),
            Msg::Leave => {
                self.leave_room(cx);
                self.screen = Screen::Select;
            }
            Msg::CopyCode | Msg::CopyLink => {
                let link = matches!(msg, Msg::CopyLink);
                let Some(lobby) = &self.lobby else { return };
                let text = if link { invite_link(&lobby.code) } else { lobby.code.clone() };
                let n = self.copied.map_or(0, |(_, n)| n) + 1;
                self.copied = Some((link, n));
                cx.later(1500.0, Msg::Copied(n));
                // One that did not take it is no longer said to have.
                cx.copy(&text, move |done| Msg::Copied(if done { 0 } else { n }));
            }
            Msg::Copied(n) => {
                if self.copied.is_some_and(|(_, now)| now == n) {
                    self.copied = None;
                }
            }
            Msg::Punch(punch) => {
                self.controls.punch = Some(punch);
                if self.touch() {
                    cx.vibrate(12);
                }
            }
            Msg::Block(on) => {
                self.controls.block = on;
                if on {
                    cx.vibrate(8);
                }
            }
            Msg::Swap => {
                self.lefty = !self.lefty;
                cx.store(save::HAND, if self.lefty { "left" } else { "right" });
                self.controls.stick = (0.0, 0.0);
                self.controls.block = false;
                self.stick = None;
            }
            Msg::Record | Msg::Stop | Msg::Play | Msg::Clear | Msg::Spacing | Msg::Hitbox => {
                let Some(room) = self.session.as_mut().and_then(Session::training) else { return };
                match msg {
                    Msg::Record => room.record(),
                    Msg::Stop => room.stop(),
                    Msg::Play => room.play(),
                    Msg::Clear => room.clear(),
                    Msg::Spacing => room.request_reset(),
                    _ => room.show_hitbox = !room.show_hitbox,
                }
            }
            Msg::Dance => self.show.dance(),
            Msg::Reload => cx.go(PAGE),
            Msg::Exit => {
                self.end_match();
                self.screen = Screen::Menu;
            }
            Msg::Again => {
                if self.multiplayer && self.client.connected {
                    // The whole room goes back: the hub's lobby_update pulls everyone.
                    self.client.return_to_lobby(cx);
                } else {
                    if self.multiplayer {
                        self.leave_room(cx);
                    }
                    self.result = None;
                    self.screen = Screen::Select;
                }
            }
            Msg::MainMenu => {
                if self.multiplayer {
                    self.leave_room(cx);
                }
                self.end_match();
                self.result = None;
                self.screen = Screen::Menu;
            }
            Msg::Finger(pointer) => self.finger(&pointer),
            Msg::Resized(width) => self.width = width,
            Msg::Net(live) => {
                let told = self.client.hear(live, cx);
                self.told(told, cx);
            }
            Msg::Poll(n) => {
                if n == self.polls && self.screen == Screen::Lobby {
                    if self.lobby.is_none() && self.client.connected {
                        self.client.list_lobbies(cx);
                    }
                    cx.later(3000.0, Msg::Poll(n));
                }
            }
            Msg::Expire(tried) => {
                let told = self.client.expire(tried, cx);
                self.told(told, cx);
            }
            Msg::Tick(n) => {
                if n == self.matches && self.screen == Screen::Fight {
                    self.run(cx);
                    cx.later(250.0, Msg::Tick(n));
                }
            }
            Msg::Result(n) => {
                if n == self.matches
                    && self.screen == Screen::Fight
                    && let Some(session) = &self.session
                {
                    let hud = session.hud();
                    let result = MatchResult { winner: hud.winner, mode: hud.mode, fighters: hud.fighters };
                    self.end_match();
                    self.result = Some(result);
                    self.screen = Screen::Result;
                }
            }
            Msg::Index(i, answer) => {
                self.roster.hear(i, answer);
                // A choice the site no longer holds goes back to the default.
                if self.roster.known() && !self.roster.has(self.model) {
                    self.set_model(DEFAULT_MODEL, cx);
                }
            }
        }
    }

    fn view(&self) -> Html {
        html! {
            div.kowloon-knockout {
                @if let Some(notice) = fight::net_notice(self) {
                    div.kk-net-notice role="status" aria-live="polite" { (notice) }
                }
                div.app-container {
                    @match self.screen {
                        Screen::Menu => (menu::main(self)),
                        Screen::Select => (menu::select(self)),
                        Screen::Lobby => (lobby::lobby(self)),
                        Screen::Fight => (fight::arena(self)),
                        Screen::Result => (lobby::result(self)),
                    }
                }
            }
        }
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        match self.screen {
            Screen::Select => match key.key.as_str() {
                "ArrowLeft" => Some(Msg::Step(-1)),
                "ArrowRight" => Some(Msg::Step(1)),
                _ => None,
            },
            Screen::Fight if !key.repeat && key.code == "KeyG" => Some(Msg::Dance),
            Screen::Fight if !key.repeat => punch_key(&key.code).map(Msg::Punch),
            _ => None,
        }
    }

    fn window(&self, width: f64) -> Option<Msg> {
        Some(Msg::Resized(width))
    }

    /// The floating stick, on touch: it appears under the thumb, on its side of the screen.
    fn pointer(&self, pointer: &Pointer) -> Option<Msg> {
        (self.screen == Screen::Fight && pointer.touch).then_some(Msg::Finger(pointer.clone()))
    }

    fn moving(&self) -> bool {
        self.animates()
    }

    fn frame(&mut self, cx: &mut Cx<Msg>) {
        self.picture(cx);
    }

    fn sharpness(&self) -> f64 {
        self.sharp()
    }

    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        self.paint(on);
    }

    fn playing(&self) -> bool {
        self.screen == Screen::Fight
    }
}

#[cfg(target_arch = "wasm32")]
fn invite_link(code: &str) -> String {
    let origin = web_sys::window().and_then(|window| window.location().origin().ok()).unwrap_or_default();
    [&origin, PAGE, "?lobby=", code].concat()
}

#[cfg(not(target_arch = "wasm32"))]
fn invite_link(code: &str) -> String {
    [PAGE, "?lobby=", code].concat()
}
