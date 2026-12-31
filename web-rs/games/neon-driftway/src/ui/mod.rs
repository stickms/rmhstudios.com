//! The game as a page: `NeonDriftwayGame.tsx` and what it holds. The rules are the engine's; what a race is, the hub's.

pub mod device;
mod hud;
mod livery_editor;
mod lobby;
mod moment;
mod net;
mod photo;
mod view;

use kit::{Answer, Cx, Game, Html, Key, Live, Pointer, Pointing, Start, html, use_t};
use serde::{Deserialize, Serialize};

use crate::engine::assist::{self, Flags};
use crate::engine::constants::{LEVEL_COMPLETE_DISTANCE, MPS_PER_UNIT, STEER_MAX_LATERAL};
use crate::engine::game::{Engine, Input, Phase, Remote, RunStats, round};
use crate::engine::ghost::{self, Friends, Mode, Recorder};
use crate::engine::livery::{self, Livery};
use crate::engine::look::{self, Look};
use crate::engine::unlocks::{self, Unlocks};
use device::{Device, Gyro};
pub use lobby::Msg as Lobby;
pub use moment::Msg as Moment;
pub use photo::{Camera as PhotoCamera, Msg as Photo};

const VIEW_KEY: &str = "neon-driftway.vr";
const LEADERBOARD: &str = "/api/neon-driftway/leaderboard";
const LIVERY_PATH: &str = "/api/neon-driftway/livery";
const SCORE_PATH: &str = "/api/neon-driftway/score";
const GHOST_PATH: &str = "/api/replays/ghost";
const ASSISTS_PATH: &str = "/api/settings/game-assists";
const ASSIST_RUN_PATH: &str = "/api/games/neon-driftway/assist-run";

/// `UIState`, the lobby's two screens apart in [`lobby::Lobby`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Screen {
    #[default]
    Menu,
    LevelSelect,
    Playing,
    GameOver,
    LevelComplete,
    Multiplayer,
    Racing,
    RaceOver,
}

kit::names! {
    /// One eye or two, and whether the sensor drives the camera.
    #[derive(Default)]
    View {
        #[default]
        Fixed = "fixed",
        Gyro = "gyro",
        Vr = "vr",
    }
}

/// What can be held: a button of the pad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pad {
    Left,
    Right,
    Boost,
    Up,
    Down,
}

/// Where a pad is on the canvas, in CSS pixels: measured where it is drawn.
#[derive(Clone, Copy, Debug)]
pub struct Zone {
    pub pad: Pad,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    ToMenu,
    ToLevels,
    SignIn,
    StartLevel(u8),
    Restart,
    Continue,
    SelectView(View),
    CycleGhost,
    PickFriend(u8),
    ChooseFriend(usize),
    ClosePicker,
    RetryFriends,
    Recenter,
    PauseKey,
    TouchPause,
    Ability,
    Away,
    /// A finger or the mouse on the road.
    Finger {
        id: i32,
        x: f64,
        y: f64,
        down: bool,
    },
    Board {
        status: u16,
        text: String,
    },
    Scored {
        status: u16,
        text: String,
    },
    Cloud {
        status: u16,
        text: String,
    },
    AssistRead {
        level: u8,
        status: u16,
        text: String,
    },
    AssistNotice {
        status: u16,
        text: String,
    },
    OnlineAssists {
        run: u32,
        status: u16,
        text: String,
    },
    Ghost {
        run: u32,
        mode: Mode,
        level: u8,
        status: u16,
        text: String,
    },
    FriendList {
        level: u8,
        status: u16,
        text: String,
    },
    NoticeOver(u32),
    Livery(livery_editor::Msg),
    Lobby(lobby::Msg),
    #[serde(skip)]
    Heard(Live),
    MultiplayerMenu,
    Photo(photo::Msg),
    Moment(moment::Msg),
    /// After the graphics were reset and did not come back.
    Reload,
}

impl Msg {
    /// Whether the reader did it: iOS grants motion only from inside a press.
    fn pressed(&self) -> bool {
        matches!(
            self,
            Self::StartLevel(_)
                | Self::Restart
                | Self::ToLevels
                | Self::MultiplayerMenu
                | Self::Finger { down: true, .. }
        )
    }
}

/// The friend picker: its level, and the list once it came.
pub struct Picker {
    pub level: u8,
    pub list: Option<Result<Vec<net::Friend>, ()>>,
}

pub struct Driftway {
    pub engine: Engine,
    pub screen: Screen,
    pub user: Option<kit::cx::User>,
    pub has_hub: bool,
    pub device: Device,
    pub unlocked: Unlocks,
    meta: Option<unlocks::Meta>,
    stored_save: Option<String>,
    pub stats: Option<RunStats>,
    pub level: u8,
    pub view_mode: View,
    /// No stored choice: the default waits to hear whether this is a headset.
    choosing: bool,
    pub headset: bool,
    pub gyro: Gyro,
    asked_motion: bool,
    pub look: Look,
    pub assist: Flags,
    pub assists_on: bool,
    starting: bool,
    pub ghost_mode: Mode,
    friends: Friends,
    pub picker: Option<Picker>,
    recorder: Recorder,
    ghost: Option<ghost::Player>,
    /// Counts the runs, so that what was asked for an earlier one is dropped.
    run: u32,
    held: Vec<(i32, Pad)>,
    fingers_boost: Vec<i32>,
    pub zones: Vec<Zone>,
    pub board: Vec<net::Row>,
    pub submitted: bool,
    /// The server's word on the run: false when it was assisted and so kept off the board.
    pub ranked: Option<bool>,
    pub moment: Option<net::Moment>,
    pub notice: Option<(String, u32)>,
    notices: u32,
    pub livery: livery_editor::Editor,
    pub lobby: lobby::Lobby,
    last: f64,
    pub photo: Option<photo::Photo>,
    pub sheet: Option<moment::Sheet>,
    pub confetti: bool,
    bursts: u32,
    /// The window had the reader at the last frame.
    focused: bool,
    /// The browser took the graphics card away.
    pub lost: bool,
    /// The 3D road, made at the first frame.
    #[cfg(feature = "scene")]
    pub road: Option<Box<crate::scene::Road>>,
}

/// `encodeURIComponent`.
fn encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

impl Driftway {
    pub fn signed_in(&self) -> bool {
        self.user.is_some()
    }

    pub fn stereo(&self) -> bool {
        self.view_mode == View::Vr
    }

    /// A run is on the screen.
    pub fn driving(&self) -> bool {
        matches!(self.screen, Screen::Playing | Screen::Racing)
    }

    /// Nothing on the screen needs every frame: a menu or a paused solo run, seen with no head to follow.
    #[cfg(all(target_arch = "wasm32", feature = "scene"))]
    pub fn backdrop(&self) -> bool {
        let paused = self.engine.state == Phase::Paused && !self.engine.is_multiplayer;
        (!self.driving() || paused) && !self.stereo() && device::gyro_sample().is_none()
    }

    /// Whether the pad is on the screen.
    pub fn pad_shown(&self) -> bool {
        self.driving() && (self.device.touch || self.stereo())
    }

    pub fn holds(&self, pad: Pad) -> bool {
        self.held.iter().any(|(_, held)| *held == pad)
    }

    fn notify(&mut self, text: impl Into<String>, cx: &mut Cx<Msg>) {
        self.notices += 1;
        self.notice = Some((text.into(), self.notices));
        cx.later(4000.0, Msg::NoticeOver(self.notices));
    }

    fn fetch_board(&self, cx: &mut Cx<Msg>) {
        cx.get(LEADERBOARD, |a: Answer| Msg::Board { status: a.status, text: a.text });
    }

    fn set_view(&mut self, view: View, cx: &mut Cx<Msg>) {
        self.view_mode = view;
        cx.store(VIEW_KEY, view.word());
    }

    fn start_sensor(&mut self) {
        if self.view_mode == View::Fixed {
            device::gyro_stop();
        } else {
            device::gyro_start();
        }
        self.gyro = device::gyro_status();
    }

    fn select_view(&mut self, next: View, cx: &mut Cx<Msg>) {
        let was_stereo = self.stereo();
        if next == View::Fixed {
            device::gyro_stop();
        } else if device::gyro_status() != Gyro::Active {
            device::gyro_request();
        }
        if next == View::Vr && !was_stereo {
            device::viewer(true);
        } else if next != View::Vr && was_stereo {
            device::viewer(false);
        }
        self.choosing = false;
        self.set_view(next, cx);
        self.gyro = device::gyro_status();
        self.look.recenter();
    }

    /// Keeps the sensor's state, and leaves a view that cannot be steered.
    fn mind_device(&mut self, cx: &mut Cx<Msg>) {
        if self.choosing
            && let Some(headset) = device::headset()
        {
            self.choosing = false;
            self.headset = headset;
            self.view_mode = if headset {
                View::Vr
            } else if self.device.motion {
                View::Gyro
            } else {
                View::Fixed
            };
            self.start_sensor();
        }
        self.gyro = device::gyro_status();
        if self.view_mode != View::Fixed && matches!(self.gyro, Gyro::Unavailable | Gyro::Denied) {
            if self.gyro == Gyro::Denied {
                self.set_view(View::Fixed, cx);
            } else {
                self.view_mode = View::Fixed;
            }
        }
    }

    fn start_level(&mut self, level: u8, cx: &mut Cx<Msg>) {
        if self.starting || !self.signed_in() || !self.unlocked.has(level) {
            return;
        }
        // The server hands out the assist profile, and records the claim that keeps an assisted run off the board,
        // before the run begins. A second press while it is on its way is ignored.
        self.starting = true;
        cx.send("POST", ASSIST_RUN_PATH, None::<&()>, move |a| Msg::AssistRead {
            level,
            status: a.status,
            text: a.text,
        });
    }

    fn begin(&mut self, level: u8, flags: Flags, cx: &mut Cx<Msg>) {
        self.engine.is_multiplayer = false;
        self.engine.remote.clear();
        self.engine.set_assist(flags);
        self.new_road(level, cx);
        self.recorder.reset();
        self.load_ghost(level, cx);
        self.assist = flags;
        self.screen = Screen::Playing;
        self.submitted = false;
        self.ranked = None;
        self.moment = None;
    }

    fn new_road(&mut self, level: u8, cx: &mut Cx<Msg>) {
        let seed = (cx.clock as u64 as u32) ^ (cx.random() * 4_294_967_295.0) as u32;
        self.engine.start_level(level, seed);
        self.engine.noise = seed.rotate_left(16) as i32;
        self.look.reset();
        self.level = level;
        self.stats = None;
        self.run += 1;
        self.held.clear();
        self.fingers_boost.clear();
        self.close_photo();
        (self.sheet, self.confetti) = (None, false);
    }

    fn load_ghost(&mut self, level: u8, cx: &mut Cx<Msg>) {
        self.ghost = None;
        let mode = self.ghost_mode;
        let mut path = format!("{GHOST_PATH}?game=neon-driftway&level={level}&vs={}", mode.word());
        match mode {
            Mode::Off => return,
            Mode::Friend => match self.friends.get(level) {
                Some(friend) => path.push_str(&format!("&friend={}", encode(&friend.user_id))),
                None => return,
            },
            Mode::Pb | Mode::Top => {}
        }
        let run = self.run;
        cx.get(&path, move |a| Msg::Ghost { run, mode, level, status: a.status, text: a.text });
    }

    fn ghost_came(&mut self, mode: Mode, level: u8, status: u16, text: &str, cx: &mut Cx<Msg>) {
        let friend = (mode == Mode::Friend).then(|| self.friends.get(level).cloned()).flatten();
        if status == 404
            && let Some(friend) = &friend
        {
            let t = use_t("friend-ghosts");
            let said = if friend.name.is_empty() {
                t.s("missing-anon", "No ghost from that friend on this level").to_owned()
            } else {
                t.with("missing", "No ghost from {{name}} on this level", &[("name", &friend.name)]).into_owned()
            };
            self.notify(said, cx);
            return;
        }
        let answer = Answer { status, text: text.to_owned() };
        let Some(ghost) = answer.found::<net::GhostAnswer>().and_then(|a| a.ghost) else { return };
        if self.engine.is_multiplayer || ghost.data.level != level {
            return;
        }
        let t = use_t("c-neon-driftway");
        let name = if mode == Mode::Pb {
            t.s("ghost-pb-label", "Your best").to_owned()
        } else {
            let owner = ghost.owner.name.or(ghost.owner.handle).filter(|name| !name.is_empty());
            owner.unwrap_or_else(|| match friend {
                Some(friend) if !friend.name.is_empty() => friend.name,
                Some(_) => use_t("friend-ghosts").s("ghost-label", "Friend").to_owned(),
                None => t.s("ghost-top-label", "World #1").to_owned(),
            })
        };
        self.ghost = Some(ghost::Player::new(ghost.data, name));
    }

    fn open_picker(&mut self, level: u8, cx: &mut Cx<Msg>) {
        self.picker = Some(Picker { level, list: None });
        self.ask_friends(cx);
    }

    fn ask_friends(&mut self, cx: &mut Cx<Msg>) {
        let Some(picker) = &mut self.picker else { return };
        picker.list = None;
        let level = picker.level;
        if self.user.is_none() {
            return;
        }
        let path = format!("{GHOST_PATH}/friends?game=neon-driftway&level={level}");
        cx.get(&path, move |a| Msg::FriendList { level, status: a.status, text: a.text });
    }

    /// The level's end, or the car's.
    fn finish(&mut self, cx: &mut Cx<Msg>) {
        let stats = self.engine.run_stats();
        self.stats = Some(stats);
        self.held.clear();
        self.fingers_boost.clear();
        if self.engine.is_multiplayer {
            self.lobby.finished(stats.score, cx);
            // The hub's `ndw:gameOver` may land first: then the screen is already there.
            if self.screen == Screen::Racing {
                self.screen = Screen::RaceOver;
            }
            return;
        }
        let complete = self.engine.state == Phase::LevelComplete;
        self.screen = if complete { Screen::LevelComplete } else { Screen::GameOver };
        let far = complete || stats.distance >= LEVEL_COMPLETE_DISTANCE;
        if far && stats.level < 3 && self.unlocked.open(stats.level + 1) {
            self.persist_unlocks(cx);
        }
        self.submit(stats, cx);
        self.fetch_board(cx);
    }

    fn submit(&mut self, stats: RunStats, cx: &mut Cx<Msg>) {
        let Some(user) = &self.user else { return };
        if self.submitted {
            return;
        }
        let username = [&user.name, &user.handle].into_iter().flatten().find(|name| !name.is_empty());
        let body = net::Submit {
            username: username.map_or("Driver", String::as_str),
            score: stats.score,
            distance: stats.distance,
            time_ms: stats.time_survived_ms,
            level: stats.level,
        };
        cx.send("POST", SCORE_PATH, Some(&body), |a| Msg::Scored { status: a.status, text: a.text });
        self.submitted = true;
    }

    fn scored(&mut self, answer: Answer, cx: &mut Cx<Msg>) {
        let body = answer.found::<net::Scored>().unwrap_or_default();
        self.ranked = body.ranked.and_then(|ranked| ranked.flag);
        let moment = body.moment.and_then(|raw| kit::json::read::<net::Moment>(&raw.0));
        self.moment = moment.filter(|m| matches!(m.kind.as_str(), "pb" | "first-score") && m.score.number.is_some());
        if self.moment.is_some() {
            self.celebrate(cx);
        }
        // A new best becomes this level's ghost. An assisted run is no record, and its ghost is never saved.
        if self.moment.is_some()
            && self.ranked != Some(false)
            && let Some(stats) = self.stats
            && let Some(trace) = self.recorder.trace(self.level)
        {
            let body = net::SaveGhost {
                game: "neon-driftway",
                level: trace.level,
                data: &trace,
                score: round(stats.score),
                duration_ms: round(stats.time_survived_ms),
            };
            cx.tell("POST", GHOST_PATH, Some(&body));
        }
        self.fetch_board(cx);
    }

    fn persist_unlocks(&mut self, cx: &mut Cx<Msg>) {
        let meta = unlocks::Meta { owner: self.user.as_ref().map(|u| u.id.clone()), at: cx.clock };
        cx.store_json(unlocks::KEY, &self.unlocked);
        cx.store_json(unlocks::META_KEY, &meta);
        self.stored_save = kit::json::write(&self.unlocked);
        self.meta = Some(meta);
        self.write_cloud(cx);
    }

    fn write_cloud(&self, cx: &mut Cx<Msg>) {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Body<'a> {
            save_data: &'a Unlocks,
        }
        if self.signed_in() {
            cx.tell("POST", unlocks::PATH, Some(&Body { save_data: &self.unlocked }));
        }
    }

    fn cloud_came(&mut self, answer: Answer, cx: &mut Cx<Msg>) {
        let identity = self.user.as_ref().map(|u| u.id.as_str());
        let local = unlocks::local(self.stored_save.as_deref(), self.meta.as_ref(), identity);
        let cloud = answer
            .found::<net::Saved>()
            .and_then(|saved| saved.save_data)
            .filter(|raw| raw.0 != "null")
            .map(|raw| Unlocks::parse(&raw.0));
        let (resolved, behind) = unlocks::choose(local, cloud);
        let mut unlocked = resolved.unwrap_or_default();
        // A track opened while the account was being read stays open.
        for level in &self.unlocked.0 {
            if *level > 1 && self.run > 0 {
                unlocked.open(*level);
            }
        }
        self.unlocked = unlocked;
        if behind {
            self.write_cloud(cx);
        }
    }

    /// Releases all that is held: the reader looked away.
    fn release(&mut self) {
        self.held.clear();
        self.fingers_boost.clear();
    }

    fn finger(&mut self, id: i32, x: f64, y: f64, down: bool) {
        if down {
            if self.stereo() && self.driving() {
                self.fingers_boost.push(id);
            } else if self.pad_shown() {
                let inside = |z: &&Zone| x >= z.x && x <= z.x + z.w && y >= z.y && y <= z.y + z.h;
                if let Some(zone) = self.zones.iter().find(inside) {
                    self.held.push((id, zone.pad));
                }
            }
            return;
        }
        let was_held = self.held.iter().any(|h| h.0 == id);
        if self.photo.is_some() {
            return;
        }
        self.held.retain(|held| held.0 != id);
        self.fingers_boost.retain(|finger| *finger != id);
        // A tap on the road resumes.
        if !was_held && self.screen == Screen::Playing {
            self.engine.resume();
        }
    }

    /// This frame's input: keys, the pad, and in a viewer the held throttle and the head.
    fn input(&self, cx: &Cx<Msg>) -> Input {
        let key = |a: &str, b: &str| cx.hands.holds(a) || cx.hands.holds(b);
        let mut input = Input {
            up: key("KeyW", "ArrowUp") || self.holds(Pad::Up),
            down: key("KeyS", "ArrowDown") || self.holds(Pad::Down),
            left: key("KeyA", "ArrowLeft") || self.holds(Pad::Left),
            right: key("KeyD", "ArrowRight") || self.holds(Pad::Right),
            boost: key("ShiftLeft", "ShiftRight") || self.holds(Pad::Boost) || !self.fingers_boost.is_empty(),
            ..Input::default()
        };
        // In a viewer no throttle can be reached, so it is held open, and the head steers.
        if self.stereo() && self.engine.state == Phase::Playing {
            input.up = true;
            input.steer = look::head_steer(self.look.head_yaw());
        }
        input
    }

    /// One frame of the loop.
    fn step(&mut self, cx: &mut Cx<Msg>) {
        let dt = if self.last > 0.0 { ((cx.now - self.last) / 1000.0).min(0.1) } else { 0.0 };
        self.last = cx.now;
        self.mind_device(cx);
        // Another window has the reader, or the card is away: a run alone waits for them.
        let focused = device::focused();
        if (self.focused && !focused) || self.lost {
            self.release();
            self.engine.pause();
        }
        self.focused = focused;
        self.collect_shot();
        let sample = device::gyro_sample();
        let state = self.engine.state;
        if matches!(state, Phase::Playing | Phase::Paused | Phase::Countdown) {
            let input = self.input(cx);
            let charges = self.engine.car.ability_charges;
            self.engine.update(dt, &input);
            if self.engine.is_multiplayer && self.engine.car.ability_charges > charges {
                self.lobby.pickup(cx);
            }
            if !self.engine.is_multiplayer {
                if self.engine.state == Phase::Playing {
                    self.recorder.sample(self.engine.elapsed_ms, self.engine.car.x, self.engine.distance);
                }
                if let Some(ghost) = &mut self.ghost {
                    ghost.apply(self.engine.elapsed_ms, cx.clock, &mut self.engine.remote);
                }
            }
            if self.engine.is_multiplayer && state == Phase::Playing {
                self.lobby.report(&self.engine, dt, cx);
            }
            if matches!(self.engine.state, Phase::GameOver | Phase::LevelComplete) {
                self.finish(cx);
            }
        } else {
            // Behind the menus the road runs on, empty.
            for obstacle in &mut self.engine.obstacles {
                obstacle.active = false;
            }
            self.engine.car.speed = 240.0;
            self.engine.world_z += self.engine.car.speed * MPS_PER_UNIT * dt;
        }
        let steer = (self.engine.car.vx / STEER_MAX_LATERAL).clamp(-1.0, 1.0);
        self.look.update(dt, sample.as_ref(), steer);
    }

    /// The other car as the hub last said it was.
    fn heard_car(&mut self, update: &net::Update, clock: f64) {
        if let Some(car) = self.engine.remote.iter_mut().find(|car| car.id == update.id) {
            car.prev_x = car.target_x;
            car.target_x = update.x;
            car.prev_distance = car.target_distance;
            car.target_distance = update.distance;
            car.speed = update.speed;
            car.distance = update.distance;
            car.score = update.score;
            car.lane = update.lane as i32;
            car.last_update = clock;
        } else {
            self.engine.remote.push(Remote {
                id: update.id.clone(),
                name: update.name.clone(),
                x: update.x,
                speed: update.speed,
                distance: update.distance,
                score: update.score,
                lane: update.lane as i32,
                prev_x: update.x,
                target_x: update.x,
                prev_distance: update.distance,
                target_distance: update.distance,
                last_update: clock,
            });
        }
    }
}

impl Game for Driftway {
    const ID: &'static str = "neon-driftway";
    const NAME: &'static str = "Neon Driftway";
    const CANVAS: bool = true;
    type Msg = Msg;

    fn cover() -> Html {
        html! {
            div class="relative flex h-dvh w-full flex-col overflow-hidden bg-black" {
                canvas data-canvas data-pointer="canvas" data-key="road" class="absolute inset-0 block h-full w-full touch-none" {}
            }
        }
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let device = device::probe();
        let stored = start.read(VIEW_KEY).and_then(|word| match word.as_str() {
            "fixed" => Some(View::Fixed),
            "gyro" => Some(View::Gyro),
            "vr" => Some(View::Vr),
            _ => None,
        });
        let identity = start.user.as_ref().map(|u| u.id.as_str());
        let meta = unlocks::Meta::read(start.read(unlocks::META_KEY).as_deref());
        let stored_save = start.read(unlocks::KEY);
        let unlocked = unlocks::local(stored_save.as_deref(), meta.as_ref(), identity).unwrap_or_default();
        let mut engine = Engine::default();
        // The menu has a car and a road behind it.
        engine.start_level(1, (cx.random() * 4_294_967_295.0) as u32);
        engine.state = Phase::Menu;
        let lobby_code = start.query("lobby").map(str::to_owned);
        let mut game = Self {
            engine,
            screen: Screen::Menu,
            user: start.user.clone(),
            has_hub: start.has_hub(),
            device,
            unlocked,
            meta,
            stored_save,
            stats: None,
            level: 1,
            view_mode: stored.unwrap_or_default(),
            choosing: stored.is_none(),
            headset: false,
            gyro: Gyro::Unavailable,
            asked_motion: false,
            look: Look::default(),
            assist: assist::NONE,
            assists_on: false,
            starting: false,
            ghost_mode: Mode::parse(start.read(ghost::MODE_KEY).as_deref()),
            friends: Friends::read(start.read(ghost::FRIEND_KEY).as_deref()),
            picker: None,
            recorder: Recorder::default(),
            ghost: None,
            run: 0,
            held: Vec::new(),
            fingers_boost: Vec::new(),
            zones: Vec::new(),
            board: Vec::new(),
            submitted: false,
            ranked: None,
            moment: None,
            notice: None,
            notices: 0,
            livery: livery_editor::Editor::new(Livery::read(start.read(livery::KEY).as_deref())),
            lobby: lobby::Lobby::default(),
            last: 0.0,
            photo: None,
            sheet: None,
            confetti: false,
            bursts: 0,
            focused: false,
            lost: false,
            #[cfg(feature = "scene")]
            road: None,
        };
        if stored.is_some() {
            game.start_sensor();
        } else {
            device::headset_ask();
        }
        game.fetch_board(cx);
        if game.signed_in() {
            cx.get(unlocks::PATH, |a| Msg::Cloud { status: a.status, text: a.text });
            cx.get(ASSISTS_PATH, |a| Msg::AssistNotice { status: a.status, text: a.text });
            game.livery.load(cx);
        }
        // An invite link goes past the title screen: the lobby it opens is joined by itself.
        if let Some(code) = lobby_code
            && game.has_hub
        {
            game.screen = Screen::Multiplayer;
            game.lobby.invite(&code, game.user.as_ref(), cx);
        }
        game
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        if !self.asked_motion && self.view_mode != View::Fixed && self.gyro == Gyro::NeedsPermission && msg.pressed() {
            self.asked_motion = true;
            device::gyro_request();
        }
        match msg {
            Msg::ToMenu => {
                self.screen = Screen::Menu;
                self.fetch_board(cx);
            }
            Msg::ToLevels => self.screen = Screen::LevelSelect,
            Msg::SignIn => cx.go("/login"),
            Msg::StartLevel(level) => {
                if self.ghost_mode == Mode::Friend && self.screen == Screen::LevelSelect && self.unlocked.has(level) {
                    self.open_picker(level, cx);
                } else {
                    self.start_level(level, cx);
                }
            }
            Msg::Restart => self.start_level(self.level, cx),
            Msg::Continue => {
                if self.screen == Screen::LevelComplete && self.engine.continue_endless() {
                    self.screen = Screen::Playing;
                    self.submitted = false;
                    self.ranked = None;
                    self.moment = None;
                }
            }
            Msg::SelectView(view) => self.select_view(view, cx),
            Msg::CycleGhost => {
                self.ghost_mode = self.ghost_mode.next();
                cx.store(ghost::MODE_KEY, self.ghost_mode.word());
            }
            Msg::PickFriend(level) => self.open_picker(level, cx),
            Msg::ChooseFriend(at) => {
                let Some(picker) = self.picker.take() else { return };
                let Some(Ok(list)) = picker.list else { return };
                let Some(friend) = list.get(at) else { return };
                let name = [&friend.name, &friend.handle].into_iter().flatten().find(|n| !n.is_empty()).cloned();
                let friend = ghost::Friend { user_id: friend.user_id.clone(), name: name.unwrap_or_default() };
                self.friends.set(picker.level, Some(friend));
                cx.store_json(ghost::FRIEND_KEY, &self.friends);
                self.start_level(picker.level, cx);
            }
            Msg::ClosePicker => self.picker = None,
            Msg::RetryFriends => self.ask_friends(cx),
            Msg::Recenter => self.look.recenter(),
            Msg::PauseKey => {
                if self.screen == Screen::Playing && !self.engine.pause() {
                    self.engine.resume();
                }
            }
            Msg::TouchPause => {
                if !self.engine.is_multiplayer && !self.engine.pause() {
                    self.engine.resume();
                }
            }
            Msg::Ability => {
                if self.engine.is_multiplayer && self.engine.car.ability_charges > 0 && self.lobby.ability(cx) {
                    self.engine.car.ability_charges -= 1;
                }
            }
            Msg::Away => {
                self.release();
                self.engine.pause();
            }
            Msg::Finger { id, x, y, down } => self.finger(id, x, y, down),
            Msg::Board { status, text } => {
                if let Some(board) = (Answer { status, text }).found() {
                    self.board = board;
                }
            }
            Msg::Scored { status, text } => self.scored(Answer { status, text }, cx),
            Msg::Cloud { status, text } => self.cloud_came(Answer { status, text }, cx),
            Msg::AssistRead { level, status, text } => {
                self.starting = false;
                let profile = (Answer { status, text }).found::<net::Assisted>().and_then(|a| a.profile);
                self.begin(level, assist::flags(profile.as_ref(), false), cx);
            }
            Msg::AssistNotice { status, text } => {
                let settings = (Answer { status, text }).found::<net::Assists>().and_then(|a| a.assists);
                self.assists_on = settings.is_some_and(|s| {
                    s.hold_to_press
                        || s.calm_visuals
                        || s.color_safe
                        || s.no_timed_input
                        || s.speed_floor.number.is_some_and(|floor| floor < 1.0)
                });
            }
            Msg::OnlineAssists { run, status, text } => {
                if run == self.run && self.engine.is_multiplayer {
                    let settings = (Answer { status, text }).found::<net::Assists>().and_then(|a| a.assists);
                    let profile = settings.map(|s| assist::Profile {
                        calm_visuals: s.calm_visuals,
                        color_safe: s.color_safe,
                        ..assist::Profile::default()
                    });
                    let flags = assist::online_flags(profile.as_ref());
                    self.engine.set_assist(flags);
                    self.assist = flags;
                }
            }
            Msg::Ghost { run, mode, level, status, text } => {
                if run == self.run {
                    self.ghost_came(mode, level, status, &text, cx);
                }
            }
            Msg::FriendList { level, status, text } => {
                if let Some(picker) = self.picker.as_mut().filter(|p| p.level == level) {
                    let list = (Answer { status, text }).found::<net::Friends>();
                    picker.list = Some(list.map(|l| l.friends).ok_or(()));
                }
            }
            Msg::NoticeOver(n) => {
                if self.notice.as_ref().is_some_and(|notice| notice.1 == n) {
                    self.notice = None;
                }
            }
            Msg::Livery(msg) => {
                if let Some(said) = self.livery.update(msg, cx) {
                    self.notify(said, cx);
                }
            }
            Msg::Lobby(msg) => self.lobby_msg(msg, cx),
            Msg::Photo(msg) => self.photo_msg(msg, cx),
            Msg::Moment(msg) => self.moment_msg(msg, cx),
            Msg::Reload => cx.go("/neon-driftway"),
            Msg::Heard(live) => self.heard(live, cx),
            Msg::MultiplayerMenu => {
                if self.signed_in() && self.has_hub {
                    self.screen = Screen::Multiplayer;
                    self.lobby.open(cx);
                }
            }
        }
    }

    fn view(&self) -> Html {
        view::page(self)
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        if key.dialog {
            return (key.key == "Escape").then(|| {
                if self.sheet.is_some() {
                    Msg::Moment(moment::Msg::Close)
                } else if self.picker.is_some() {
                    Msg::ClosePicker
                } else {
                    Msg::Livery(livery_editor::Msg::Close)
                }
            });
        }
        // In photo mode Escape closes the panel; it must not also unpause.
        if self.photo.is_some() && (key.code == "Escape" || key.code == "KeyP") {
            return (!key.repeat).then_some(Msg::Photo(photo::Msg::Close));
        }
        match key.code.as_str() {
            "Escape" if !key.repeat && self.driving() => Some(Msg::PauseKey),
            "KeyC" => Some(Msg::Recenter),
            "KeyP" if !key.repeat && self.can_photograph() => Some(Msg::Photo(photo::Msg::Open)),
            "KeyE" if self.driving() => Some(Msg::Ability),
            _ => None,
        }
    }

    fn pointer(&self, pointer: &Pointer) -> Option<Msg> {
        let down = match pointer.what {
            Pointing::Down => true,
            Pointing::Up | Pointing::Cancel => false,
            Pointing::Leave if self.held.iter().any(|h| h.0 == pointer.id) => false,
            _ => return None,
        };
        Some(Msg::Finger { id: pointer.id, x: pointer.x, y: pointer.y, down })
    }

    fn moving(&self) -> bool {
        self.device.webgl
    }

    fn frame(&mut self, cx: &mut Cx<Msg>) {
        self.step(cx);
    }

    fn away(&self) -> Option<Msg> {
        Some(Msg::Away)
    }

    fn playing(&self) -> bool {
        self.driving()
    }

    fn sharpness(&self) -> f64 {
        #[cfg(all(target_arch = "wasm32", feature = "scene"))]
        if let Some(road) = &self.road {
            return road.renderer.quality.scale;
        }
        2.0
    }

    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        self.zones = hud::zones(&on.element);
        #[cfg(feature = "scene")]
        crate::scene::draw(self, on);
    }
}
