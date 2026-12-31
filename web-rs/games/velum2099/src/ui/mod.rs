//! The screens (`game/main.ts` and what it opens): the terminal, the campaign's menu, the lobby and the drive. The city
//! itself is the renderer's (`src/scene.rs`), on the canvas behind them.

#[cfg(target_arch = "wasm32")]
mod capture;
mod dock;
#[cfg(target_arch = "wasm32")]
mod live;
mod map;
mod view;

use kit::{Cx, Game, Html, Key, Live, Pointer, Pointing, Start, html, use_t};
use serde::{Deserialize, Serialize};

use crate::engine::data::Collector;
use crate::engine::online::{self, Ghosts, Lobby};
use crate::engine::save::{BEST_KEY, SAVE_KEY, Save};
use crate::engine::settings::{self, Settings};
use crate::engine::sim::{Input, Sim};
use crate::engine::vehicle::{Keys, Touch};
use crate::engine::{Event, SCREENS, STORY, ToastKind};
use crate::sound::{Engine, Radio, chime};

const TOAST_SECS: f64 = 3.4;
const CARD_SECS: f64 = 4.2;
const STICK: f64 = 60.0;
const DEADZONE: f64 = 0.12;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Page {
    #[default]
    Main,
    NewGame,
    Chapters,
    Briefing(String),
    Archive,
    Evidence(String),
    Reset,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Screen {
    Boot,
    Menu,
    /// The settings console; over a drive when `over`.
    Console {
        over: bool,
    },
    Story(Page),
    Lobby,
    Drive,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    /// A line of the menu, by its place.
    Pick(usize),
    Move(i32),
    Activate,
    Go(Page),
    Back,
    StartNew,
    Play(String),
    ResetSave,
    Typed(String),
    Run,
    Name(String),
    Code(String),
    Say(String),
    Create,
    Join,
    Ready,
    StartCruise,
    Leave,
    LeaveLobbyScreen,
    CopyCode,
    CopyLink,
    /// What the clipboard took, or nothing.
    Copied(String),
    Said,
    #[serde(skip)]
    Heard(Option<Live>),
    /// Escape, or the finger's EXIT.
    Exit,
    Capture,
    /// T: capture by hand, or every few frames.
    DataMode,
    /// L: the stylized live stream, from a server on the player's own machine.
    Live,
    NextPalette,
    Console,
    Radio,
    Choose(String),
    Proceed(bool),
    Board(bool),
    Boarded(u16, String),
    Take(String),
    Post,
    Posted(f64, u16, String),
    #[serde(skip)]
    Stick(Pointer),
    Quit,
    Width(f64),
}

struct Toast {
    id: u32,
    text: String,
    kind: ToastKind,
    life: f64,
    /// A run that can be posted from it.
    post: bool,
}

struct Card {
    id: u32,
    name: String,
    text: String,
    torn: bool,
    life: f64,
}

#[derive(Default)]
struct Room {
    name: String,
    code: String,
    draft: String,
    lobby: Option<Lobby>,
    chat: Vec<(String, i32, String)>,
    status: String,
    /// This socket's id, once a state says which player is new.
    me: String,
    joined: bool,
    /// The room to come back to, and the invite that opened the page.
    seat: Option<String>,
    started: bool,
    slot: i32,
    copied: String,
}

#[derive(Default)]
struct Board {
    open: bool,
    list: Option<Vec<dock::Posted>>,
    failed: bool,
    active: Option<String>,
    run: Option<dock::Run>,
}

/// The stick's finger, where it began, and the knob's way from there.
struct Stick {
    id: i32,
    from: (f64, f64),
    knob: (f64, f64),
}

/// A line of Chinese on its way across.
struct Phrase {
    id: u32,
    which: usize,
    y: f64,
    size: f64,
    opacity: f64,
    hue: i32,
    speed: f64,
    x: f64,
}

/// The fingers on the canvas.
#[derive(Default)]
struct Fingers {
    stick: Option<Stick>,
    gas: Option<i32>,
    drift: Option<i32>,
    fire: Option<i32>,
    used: bool,
}

pub struct Velum {
    screen: Screen,
    boot: f64,
    selected: usize,
    settings: Settings,
    console: Vec<(String, &'static str)>,
    typed: String,
    save: Save,
    best: i64,
    sim: Option<Sim>,
    room: Room,
    ghosts: Ghosts,
    cruising: bool,
    send_in: f64,
    last: f64,
    clock: f64,
    width: f64,
    height: f64,
    toasts: Vec<Toast>,
    cards: Vec<Card>,
    named: u32,
    engine: Engine,
    radio: Radio,
    hex: f64,
    pulse_at: f64,
    path: Vec<crate::engine::At>,
    path_in: f64,
    phrases: Vec<Phrase>,
    phrase_in: f64,
    palette: usize,
    palette_t: f64,
    board: Board,
    fingers: Fingers,
    frames: (u32, f64, f64),
    signed_in: bool,
    data: Collector,
    /// What the menu has to say: nothing to export.
    notice: &'static str,
    /// What goes before a path of `public/`.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    assets: String,
    #[cfg(target_arch = "wasm32")]
    painter: Option<crate::scene::Painter>,
    #[cfg(target_arch = "wasm32")]
    live: live::Stream,
}

fn pool(mode: &str) -> Vec<usize> {
    (0..SCREENS.palettes.len())
        .filter(|&i| match mode {
            "dark" => SCREENS.palettes[i].dark,
            "light" => !SCREENS.palettes[i].dark,
            _ => true,
        })
        .collect()
}

impl Velum {
    pub fn screen(&self) -> &Screen {
        &self.screen
    }
    pub fn sim(&self) -> Option<&Sim> {
        self.sim.as_ref()
    }
    pub fn sim_mut(&mut self) -> Option<&mut Sim> {
        self.sim.as_mut()
    }
    pub fn settings(&self) -> &Settings {
        &self.settings
    }
    pub fn data(&self) -> &Collector {
        &self.data
    }

    fn toast(&mut self, text: impl Into<String>, kind: ToastKind, life: f64, post: bool) {
        self.named += 1;
        self.toasts.push(Toast { id: self.named, text: text.into(), kind, life, post });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    /// What a step of the drive said, to the screen and the board.
    fn hear_events(&mut self, events: Vec<Event>, cx: &mut Cx<Msg>) {
        let t = use_t("f-async-games");
        for event in events {
            match event {
                Event::Toast(text, kind) => self.toast(text, kind, TOAST_SECS, false),
                Event::Dialogue(id, text, torn) => {
                    self.named += 1;
                    self.cards.push(Card { id: self.named, name: id, text, torn, life: CARD_SECS });
                    if self.cards.len() > 3 {
                        self.cards.remove(0);
                    }
                }
                Event::ContractFailed => {
                    self.board.active = None;
                    let said = t.s("contract-failed", "Contract failed — the clock ran out.");
                    self.toast(said, ToastKind::Bad, TOAST_SECS, false);
                }
                Event::Delivered { pickup_x, pickup_z, drop_x, drop_z, seconds, contract } => {
                    self.board.active = None;
                    let seconds = (seconds * 100.0).round() / 100.0;
                    let run = dock::Run { pickup_x, pickup_z, drop_x, drop_z, seconds };
                    self.board.run = Some(run);
                    if contract {
                        self.post(cx);
                    } else {
                        let time = dock::time(seconds);
                        let said = t.with("contract-delivered", "Delivered in {{time}}.", &[("time", &time)]);
                        self.toast(said, ToastKind::Good, 12.0, true);
                    }
                }
            }
        }
    }

    fn post(&mut self, cx: &mut Cx<Msg>) {
        if let Some(run) = self.board.run.take() {
            self.toasts.retain(|t| !t.post);
            cx.send("POST", dock::PATH, Some(&run), move |a| Msg::Posted(run.seconds, a.status, a.text));
        }
    }

    /// Writes what the engine changed.
    fn keep(&mut self, cx: &mut Cx<Msg>) {
        if let Some(sim) = &mut self.sim {
            if std::mem::take(&mut sim.save.dirty) {
                sim.save.data.updated_at = cx.clock.floor();
                cx.store_json(SAVE_KEY, &sim.save.data);
                self.save = sim.save.clone();
            }
            if sim.mission.best > self.best {
                self.best = sim.mission.best;
                cx.store(BEST_KEY, &self.best.to_string());
            }
        }
    }

    fn apply_settings(&mut self) {
        let s = &self.settings;
        let chosen = usize::try_from(s.palette).unwrap_or(0);
        let pool = pool(&s.palette_mode);
        self.palette = if pool.contains(&chosen) { chosen } else { pool.first().copied().unwrap_or(0) };
        self.palette_t = 0.0;
        self.data.continuous = s.data_mode == "continuous";
        self.data.interval = u32::try_from(s.data_capture_interval).unwrap_or(5).max(1);
        if let Some(sim) = &mut self.sim {
            sim.car.max_speed = f64::from(s.max_speed);
            sim.car.drift_kick = s.drift_kick;
        }
    }

    fn next_palette(&mut self) {
        let pool = pool(&self.settings.palette_mode);
        let at = pool.iter().position(|&p| p == self.palette);
        self.palette = pool[at.map_or(0, |i| (i + 1) % pool.len())];
        self.palette_t = 0.0;
    }

    fn drive(&mut self, mission: Option<&str>, cx: &mut Cx<Msg>) {
        if self.sim.is_none() {
            self.sim = Some(Sim::new(self.best, self.save.clone()));
        }
        let mut out = Vec::new();
        if let Some(sim) = &mut self.sim {
            sim.save = self.save.clone();
            sim.start(mission, &mut || cx.random(), &mut out);
        }
        self.apply_settings();
        self.data.start(cx.now);
        self.notice = "";
        self.screen = Screen::Drive;
        self.last = cx.now;
        self.toasts.clear();
        self.cards.clear();
        self.engine = Engine::default();
        self.path_in = 0.0;
        self.phrases.clear();
        self.phrase_in = 3.0 + cx.random() * 5.0;
        self.hear_events(out, cx);
        if !self.fingers.used {
            self.toast("WASD 驾驶 · SPACE 漂移 · F 开火 · ESC 返回菜单", ToastKind::Info, TOAST_SECS, false);
        }
        cx.play(chime());
        self.keep(cx);
    }

    /// `_teardownSimulation`.
    fn stop(&mut self, cx: &mut Cx<Msg>) {
        self.keep(cx);
        if let Some(sim) = &mut self.sim {
            sim.stop();
        }
        self.data.stop();
        #[cfg(target_arch = "wasm32")]
        self.live.shut();
        self.radio = Radio::default();
        self.board.open = false;
        self.board.active = None;
        if self.cruising {
            self.cruising = false;
            self.leave_room(cx);
            cx.leave();
            self.room.joined = false;
            self.ghosts = Ghosts::default();
        }
    }

    fn leave_room(&mut self, cx: &mut Cx<Msg>) {
        if let Some(room) = self.room.seat.take() {
            cx.emit("velum:leaveLobby", &online::InRoom { room_id: &room });
        }
        self.room.lobby = None;
        self.room.chat.clear();
        self.room.started = false;
    }

    fn open_lobby(&mut self, cx: &mut Cx<Msg>) {
        self.screen = Screen::Lobby;
        self.room.status.clear();
        self.room.started = false;
        if !self.room.joined {
            cx.join("/socket/", |live| Msg::Heard(Some(live)));
        }
    }

    fn heard(&mut self, live: Live, cx: &mut Cx<Msg>) {
        let name = self.room.name.clone();
        match live {
            Live::Connected { .. } => {
                self.room.joined = true;
                // The seat is by socket id, which is new.
                if let Some(room) = &self.room.seat {
                    cx.emit("velum:joinLobby", &online::Join { room_id: room, player_name: &name });
                }
            }
            Live::Lost => self.room.joined = false,
            Live::Event(event, data) => self.event(&event, &data, cx),
        }
    }

    fn event(&mut self, event: &str, data: &str, cx: &mut Cx<Msg>) {
        match event {
            "velum:joined" | "velum:lobbyState" => {
                let Some(lobby) = kit::json::read::<Lobby>(data) else { return };
                self.room.seat = Some(lobby.room_id.clone());
                // A joiner is the last of the list it is first sent.
                if event == "velum:joined" {
                    self.room.me = lobby.players.last().map(|p| p.id.clone()).unwrap_or_default();
                    self.room.status.clear();
                }
                if let Some(me) = lobby.players.iter().find(|p| p.id == self.room.me) {
                    self.room.slot = me.color_index;
                }
                let playing = lobby.status == "PLAYING";
                self.room.lobby = Some(lobby);
                if playing {
                    self.cruise(cx);
                }
            }
            "velum:gameStarted" => self.cruise(cx),
            "velum:playerState" => {
                if let Some(state) = kit::json::read::<online::State>(data)
                    && state.id != self.room.me
                {
                    self.ghosts.hear(state);
                }
            }
            "velum:playerLeft" => {
                if let Some(gone) = kit::json::read::<online::Room>(data) {
                    self.ghosts.left(&gone.id);
                }
            }
            "velum:chat" => {
                let Some(chat) = kit::json::read::<online::Chat>(data) else { return };
                if self.cruising && chat.id != self.room.me {
                    let said = format!("💬 {}: {}", chat.name, chat.text);
                    self.toast(said, ToastKind::Info, TOAST_SECS, false);
                }
                self.room.chat.push((chat.name, chat.color_index, chat.text));
                if self.room.chat.len() > 80 {
                    self.room.chat.remove(0);
                }
            }
            "velum:error" => {
                let trouble = kit::json::read::<online::Trouble>(data).unwrap_or_default();
                if trouble.code == "NOT_FOUND" {
                    self.room.seat = None;
                }
                self.room.status =
                    if trouble.message.is_empty() { "Connection error".to_owned() } else { trouble.message };
            }
            _ => {}
        }
    }

    fn cruise(&mut self, cx: &mut Cx<Msg>) {
        if self.room.started || self.screen != Screen::Lobby {
            return;
        }
        self.room.started = true;
        self.cruising = true;
        self.send_in = 0.0;
        self.drive(None, cx);
        if let Some(sim) = &mut self.sim {
            sim.line_up(self.room.slot);
        }
        self.toast("多人巡航已连接 · MULTIPLAYER LIVE", ToastKind::Good, TOAST_SECS, false);
    }

    fn activate(&mut self, cx: &mut Cx<Msg>) {
        let Some(item) = SCREENS.menu.0.get(self.selected) else { return };
        match &*item.action {
            "start" => self.drive(None, cx),
            "story" => self.screen = Screen::Story(Page::Main),
            "multiplayer" => self.open_lobby(cx),
            "settings" => self.open_console(false),
            "quit" => cx.go("/games"),
            "export" => self.export(),
            _ => {}
        }
    }

    /// The frames of the last drive, as a ZIP the browser saves.
    fn export(&mut self) {
        if self.data.frames.is_empty() {
            self.notice = "没有数据可以导出。请先在模拟中采集数据（按 C 键采集）。";
            return;
        }
        self.notice = "";
        #[cfg(target_arch = "wasm32")]
        capture::save(&self.data);
    }

    fn open_console(&mut self, over: bool) {
        self.screen = Screen::Console { over };
        self.console.clear();
        self.typed.clear();
    }

    fn close_console(&mut self, cx: &mut Cx<Msg>) {
        if let Screen::Console { over } = self.screen {
            if over {
                self.screen = Screen::Drive;
                self.last = cx.now;
                self.apply_settings();
            } else {
                self.screen = Screen::Menu;
            }
        }
    }

    fn print(&mut self, text: impl Into<String>, look: &'static str) {
        self.console.push((text.into(), look));
    }

    /// A line typed into the console.
    fn command(&mut self, cx: &mut Cx<Msg>) {
        let raw = std::mem::take(&mut self.typed);
        let raw = raw.trim().to_owned();
        if raw.is_empty() {
            return;
        }
        self.print(format!("> {raw}"), "");
        let Some(rest) = raw.strip_prefix('/') else {
            self.print("  错误: 未知输入 — 命令以 / 开头，输入 /help 查看帮助", "red");
            return;
        };
        let mut words = rest.split_whitespace();
        let command = words.next().unwrap_or("").to_lowercase();
        let (a, b) = (words.next(), words.next());
        let one = |command: &str| match command {
            "palette" => Some("palette"),
            "palettelock" => Some("paletteLock"),
            "mode" => Some("paletteMode"),
            "fov" => Some("fov"),
            "scanlines" => Some("scanlines"),
            "rain" => Some("rainIntensity"),
            "speed" => Some("maxSpeed"),
            "drift" => Some("driftKick"),
            "glow" => Some("neonUnderglow"),
            "edges" => Some("buildingEdges"),
            "emissive" => Some("vehicleEmissive"),
            "volume" => Some("radioVolume"),
            _ => None,
        };
        let mut pairs: Vec<(&str, &str)> = Vec::new();
        let shown: Vec<&str>;
        match command.as_str() {
            "help" => {
                for line in view::HELP {
                    self.print(*line, "dim");
                }
                return;
            }
            "reset" => {
                self.settings = Settings::default();
                cx.store_json(settings::KEY, &self.settings);
                self.console.clear();
                self.print("  ✓ 所有设置已恢复默认值", "cyan");
                return;
            }
            "clear" => return self.console.clear(),
            "start" | "resume" => {
                let over = matches!(self.screen, Screen::Console { over: true });
                self.close_console(cx);
                if !over {
                    self.drive(None, cx);
                }
                return;
            }
            "export" => {
                let json = kit::json::write(&self.settings).unwrap_or_default();
                self.print(format!("  {json}"), "dim");
                return;
            }
            "cam" => {
                shown = vec!["cameraDistance", "cameraHeight"];
                pairs.extend(a.map(|a| ("cameraDistance", a)));
                pairs.extend(b.map(|b| ("cameraHeight", b)));
            }
            "bloom" => {
                shown = vec!["bloomStrength", "bloomThreshold"];
                pairs.extend(a.map(|a| ("bloomStrength", a)));
                pairs.extend(b.map(|b| ("bloomThreshold", b)));
            }
            "data" => {
                shown = vec!["dataMode", "dataCaptureInterval"];
                match a {
                    Some(mode @ ("manual" | "continuous")) => {
                        pairs.push(("dataMode", mode));
                        pairs.extend(b.map(|b| ("dataCaptureInterval", b)));
                    }
                    Some(n) => pairs.push(("dataCaptureInterval", n)),
                    None => {}
                }
            }
            other => match one(other) {
                Some(key) => {
                    shown = vec![key];
                    pairs.extend(a.map(|a| (key, a)));
                }
                None => {
                    self.print(format!("  错误: 未知命令 /{command} — 输入 /help 查看帮助"), "red");
                    return;
                }
            },
        }
        let changed = !pairs.is_empty();
        for (key, value) in pairs {
            if let Err(error) = self.settings.set(key, value) {
                self.print(format!("  ✗ {error}"), "red");
                return;
            }
        }
        // Choosing a palette keeps it.
        if command == "palette" && changed {
            let _ = self.settings.set("paletteLock", "true");
        }
        let said: Vec<String> = shown.iter().map(|k| format!("{k} = {}", self.settings.show(k))).collect();
        let lead = if changed { "✓" } else { "当前:" };
        self.print(format!("  {lead} {}", said.join("  ")), "cyan");
        if changed {
            cx.store_json(settings::KEY, &self.settings);
        }
    }

    fn input(&self, cx: &Cx<Msg>) -> Input {
        let h = &cx.hands;
        let held = |a: &str, b: &str| h.holds(a) || h.holds(b);
        let f = &self.fingers;
        let (mut steer, mut throttle, mut brake) = (0.0, 0.0, 0.0);
        if let Some(Stick { knob: (dx, dy), .. }) = f.stick {
            let (nx, ny) = (dx / STICK, dy / STICK);
            if nx.abs() > DEADZONE {
                steer = -nx;
            }
            if -ny > DEADZONE {
                throttle = (-ny).min(1.0);
            } else if ny > DEADZONE {
                brake = ny.min(1.0);
            }
        }
        if f.gas.is_some() && brake == 0.0 {
            throttle = 1.0;
        }
        Input {
            keys: Keys {
                forward: held("KeyW", "ArrowUp"),
                backward: held("KeyS", "ArrowDown"),
                left: held("KeyA", "ArrowLeft"),
                right: held("KeyD", "ArrowRight"),
                handbrake: h.holds("Space"),
            },
            touch: Touch {
                active: f.used,
                steer,
                throttle,
                brake,
                handbrake: f.drift.is_some(),
                fire: f.fire.is_some(),
            },
            fire: h.holds("KeyF"),
            capture: false,
        }
    }

    /// A finger on the canvas: the stick on the left, the buttons where they are drawn on the right.
    fn finger(&mut self, p: Pointer) {
        let f = &mut self.fingers;
        match p.what {
            Pointing::Down => {
                if !p.touch {
                    return;
                }
                f.used = true;
                // Centres from the right and bottom edges, and radii: `.nd-mc` in the React sheet.
                let near = |right: f64, bottom: f64, size: f64| {
                    let (cx, cy) = (self.width - right - size / 2.0, self.height - bottom - size / 2.0);
                    (p.x - cx).powi(2) + (p.y - cy).powi(2) <= (size / 2.0).powi(2)
                };
                if near(24.0, 32.0, 104.0) {
                    f.drift = Some(p.id);
                } else if near(150.0, 40.0, 78.0) {
                    f.gas = Some(p.id);
                } else if near(44.0, 150.0, 84.0) {
                    f.fire = Some(p.id);
                } else if f.stick.is_none() && p.x <= self.width * 0.55 && p.y >= self.height * 0.35 {
                    f.stick = Some(Stick { id: p.id, from: (p.x, p.y), knob: (0.0, 0.0) });
                }
            }
            Pointing::Move => {
                if let Some(Stick { id, from, knob }) = &mut f.stick
                    && *id == p.id
                {
                    let (mut dx, mut dy) = (p.x - from.0, p.y - from.1);
                    let len = crate::engine::hypot(dx, dy);
                    if len > STICK {
                        dx = dx / len * STICK;
                        dy = dy / len * STICK;
                    }
                    *knob = (dx, dy);
                }
            }
            Pointing::Up | Pointing::Cancel => {
                for held in [&mut f.gas, &mut f.drift, &mut f.fire] {
                    if *held == Some(p.id) {
                        *held = None;
                    }
                }
                if f.stick.as_ref().is_some_and(|s| s.id == p.id) {
                    f.stick = None;
                }
            }
            Pointing::Leave | Pointing::Wheel => {}
        }
    }

    fn drive_frame(&mut self, dt: f64, cx: &mut Cx<Msg>) {
        let input = self.input(cx);
        let mut out = Vec::new();
        let Some(sim) = &mut self.sim else { return };
        sim.step(input, dt, &mut || cx.random(), &mut out);
        self.data.tick();
        let car = sim.car.clone();
        let (x, z) = (car.pos[0], car.pos[2]);
        let mut near = f64::INFINITY;
        for s in sim.world.collidables(x, z, 30.0) {
            let (dx, dz) = ((s.min[0] + s.max[0]) * 0.5 - x, (s.min[2] + s.max[2]) * 0.5 - z);
            near = near.min((dx * dx + dz * dz).sqrt());
        }
        self.path_in -= dt;
        if self.path_in <= 0.0 {
            self.path_in = map::ROUTE_EVERY;
            self.path = sim.mission.target.map_or_else(Vec::new, |t| map::route(x, z, t));
        }
        let exit = sim.story.as_ref().is_some_and(|s| s.exit);
        self.hex += ((1.0 - near / 15.0).max(0.0) - self.hex) * (1.0 - (-6.0 * dt).exp());
        self.pulse_at = cx.clock;
        self.hear_events(out, cx);
        if !self.settings.palette_lock {
            self.palette_t += dt;
            if self.palette_t >= 10.0 {
                self.next_palette();
            }
        }
        for t in &mut self.toasts {
            t.life -= dt;
        }
        self.toasts.retain(|t| t.life > -0.4);
        for c in &mut self.cards {
            c.life -= dt;
        }
        self.cards.retain(|c| c.life > -0.5);
        self.scroll(dt, cx);
        let mut sounds = Vec::new();
        self.engine.update(dt, car.velocity, car.throttle, &mut sounds);
        self.radio.update(dt, self.settings.radio_volume / 0.15, &mut || cx.random(), &mut sounds);
        if !sounds.is_empty() {
            cx.play(sounds);
        }
        if self.cruising {
            self.send_in += dt;
            if self.send_in >= online::SEND_EVERY
                && let Some(room) = &self.room.seat
            {
                self.send_in = 0.0;
                cx.emit(
                    "velum:playerState",
                    &online::Sent {
                        room_id: room,
                        x,
                        y: car.pos[1],
                        z,
                        ry: car.ry,
                        speed: car.velocity,
                        drifting: car.drifting,
                    },
                );
            }
            self.ghosts.update(dt);
        }
        self.frames.0 += 1;
        self.frames.1 += dt;
        if self.frames.1 >= 0.5 {
            self.frames = (0, 0.0, f64::from(self.frames.0) / self.frames.1);
        }
        self.keep(cx);
        if exit {
            self.stop(cx);
            self.screen = Screen::Story(Page::Main);
        }
    }

    /// The lines of Chinese that drift across.
    fn scroll(&mut self, dt: f64, cx: &mut Cx<Msg>) {
        self.phrase_in -= dt;
        if self.phrase_in <= 0.0 {
            self.phrase_in = 4.0 + cx.random() * 8.0;
            self.named += 1;
            let phrase = (cx.random() * SCREENS.phrases.len() as f64) as usize % SCREENS.phrases.len();
            let y = 30.0 + cx.random() * (self.height - 80.0).max(0.0);
            let size = 14.0 + (cx.random() * 10.0).floor();
            let opacity = 0.25 + cx.random() * 0.35;
            let hue = [0, 180, 270, 60, 120][(cx.random() * 5.0) as usize % 5];
            let speed = 60.0 + cx.random() * 120.0;
            let width = SCREENS.phrases[phrase].chars().count() as f64 * size;
            self.phrases.push(Phrase { id: self.named, which: phrase, y, size, opacity, hue, speed, x: -width - 20.0 });
        }
        for p in &mut self.phrases {
            p.x += p.speed * dt;
        }
        let far = self.width + 100.0;
        self.phrases.retain(|p| p.x <= far);
    }

    fn with_story(&mut self, cx: &mut Cx<Msg>, act: impl FnOnce(&mut Sim, &mut dyn FnMut() -> f64, &mut Vec<Event>)) {
        let mut out = Vec::new();
        if let Some(sim) = &mut self.sim {
            act(sim, &mut || cx.random(), &mut out);
        }
        self.hear_events(out, cx);
        self.keep(cx);
        if self.sim.as_ref().is_some_and(|s| s.story.as_ref().is_some_and(|s| s.exit)) {
            self.stop(cx);
            self.screen = Screen::Story(Page::Main);
        }
    }
}

impl Game for Velum {
    const ID: &'static str = "velum2099";
    const NAME: &'static str = "VELUM 2099";
    const CANVAS: bool = true;
    type Msg = Msg;

    fn cover() -> Html {
        view::cover()
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let settings = Settings::load(start.read(settings::KEY).as_deref());
        let save = Save::load(start.read(SAVE_KEY).as_deref());
        let best = start.read(BEST_KEY).and_then(|s| settings::number_at_the_start(&s, true)).map_or(0, |n| n as i64);
        let mut room = Room { name: "Driver".to_owned(), ..Room::default() };
        if let Some(name) = start.read(online::NAME_KEY).filter(|n| !n.is_empty()) {
            room.name = name;
        }
        // An invite link: the lobby is opened on its room.
        room.seat = start.query("lobby").map(online::code).filter(|c| c.len() >= 4);
        let invited = room.seat.is_some();
        let mut game = Self {
            screen: Screen::Boot,
            boot: 0.0,
            selected: 0,
            settings,
            console: Vec::new(),
            typed: String::new(),
            save,
            best,
            sim: None,
            room,
            ghosts: Ghosts::default(),
            cruising: false,
            send_in: 0.0,
            last: cx.now,
            clock: cx.clock,
            width: if start.width > 0.0 { start.width } else { 1280.0 },
            height: 720.0,
            toasts: Vec::new(),
            cards: Vec::new(),
            named: 0,
            engine: Engine::default(),
            radio: Radio::default(),
            hex: 0.0,
            pulse_at: 0.0,
            path: Vec::new(),
            path_in: 0.0,
            phrases: Vec::new(),
            phrase_in: 0.0,
            palette: 0,
            palette_t: 0.0,
            board: Board::default(),
            fingers: Fingers::default(),
            frames: (0, 0.0, 0.0),
            signed_in: start.user.is_some(),
            data: Collector::default(),
            notice: "",
            assets: start.asset(crate::scene::TEXTURES),
            #[cfg(target_arch = "wasm32")]
            painter: None,
            #[cfg(target_arch = "wasm32")]
            live: live::Stream::default(),
        };
        game.apply_settings();
        // A finger's device has its buttons from the start (`MobileControls.isTouch`).
        #[cfg(target_arch = "wasm32")]
        {
            game.fingers.used = js_sys::Reflect::has(&kit::browser::window(), &"ontouchstart".into()).unwrap_or(false);
        }
        if invited {
            game.open_lobby(cx);
        }
        game
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Pick(i) => {
                self.selected = i.min(SCREENS.menu.len() - 1);
                self.activate(cx);
            }
            Msg::Move(by) => {
                let last = SCREENS.menu.len() as i32 - 1;
                self.selected = (self.selected as i32 + by).clamp(0, last) as usize;
            }
            Msg::Activate => self.activate(cx),
            Msg::Go(page) => self.screen = Screen::Story(page),
            Msg::Back => match self.screen {
                Screen::Console { .. } => self.close_console(cx),
                _ => self.screen = Screen::Menu,
            },
            Msg::StartNew => {
                let first = &STORY.missions[0].id;
                self.save.start_new(first);
                self.save.data.started_at = cx.clock.floor();
                self.save.data.updated_at = cx.clock.floor();
                self.save.dirty = false;
                cx.store_json(SAVE_KEY, &self.save.data);
                self.screen = Screen::Story(Page::Briefing(first.to_string()));
            }
            Msg::ResetSave => {
                self.save = Save::default();
                cx.forget(SAVE_KEY);
                self.screen = Screen::Story(Page::Main);
            }
            Msg::Play(id) => {
                if let Some(m) = crate::engine::mission_by(&id) {
                    self.save.set_current(&id, m.act);
                    if std::mem::take(&mut self.save.dirty) {
                        self.save.data.updated_at = cx.clock.floor();
                        cx.store_json(SAVE_KEY, &self.save.data);
                    }
                    self.drive(Some(&id), cx);
                }
            }
            Msg::Typed(text) => self.typed = text,
            Msg::Run => self.command(cx),
            Msg::Name(name) => {
                let name: String = name.chars().take(16).collect();
                cx.store(online::NAME_KEY, if name.trim().is_empty() { "Driver" } else { name.trim() });
                self.room.name = name;
            }
            Msg::Code(code) => self.room.code = code,
            Msg::Say(text) => self.room.draft = text,
            Msg::Create => {
                let name = self.room.name.clone();
                cx.emit("velum:createLobby", &online::Named { player_name: &name });
            }
            Msg::Join => {
                let code = online::code(&self.room.code);
                if code.len() >= 4 {
                    let name = self.room.name.clone();
                    cx.emit("velum:joinLobby", &online::Join { room_id: &code, player_name: &name });
                }
            }
            Msg::Ready => {
                if let Some(room) = &self.room.seat {
                    cx.emit("velum:toggleReady", &online::InRoom { room_id: room });
                }
            }
            Msg::StartCruise => {
                if let Some(room) = &self.room.seat {
                    cx.emit("velum:startGame", &online::InRoom { room_id: room });
                }
            }
            Msg::Leave => self.leave_room(cx),
            Msg::LeaveLobbyScreen => {
                cx.leave();
                self.room.joined = false;
                self.room.seat = None;
                self.room.lobby = None;
                self.screen = Screen::Menu;
            }
            Msg::CopyCode => {
                if let Some(room) = &self.room.seat {
                    cx.copy(room, |done| Msg::Copied(if done { "code" } else { "" }.into()));
                }
            }
            Msg::Copied(what) => self.room.copied = what,
            Msg::CopyLink => {
                if let Some(room) = &self.room.seat {
                    cx.copy(&[&view::origin(), "/velum2099?lobby=", room].concat(), |done| {
                        Msg::Copied(if done { "link" } else { "" }.into())
                    });
                }
            }
            Msg::Said => {
                let text = std::mem::take(&mut self.room.draft);
                if let (Some(room), false) = (&self.room.seat, text.trim().is_empty()) {
                    cx.emit("velum:chat", &online::Say { room_id: room, text: text.trim() });
                }
            }
            Msg::Heard(live) => {
                if let Some(live) = live {
                    self.heard(live, cx);
                }
            }
            Msg::Exit => match self.screen {
                Screen::Drive => {
                    let story = self.sim.as_ref().is_some_and(|s| s.story.is_some());
                    self.stop(cx);
                    self.screen = if story { Screen::Story(Page::Main) } else { Screen::Menu };
                }
                Screen::Console { .. } => self.close_console(cx),
                _ => self.screen = Screen::Menu,
            },
            Msg::Capture => {
                self.data.ask();
                if let Some(story) = self.sim.as_mut().and_then(|s| s.story.as_mut()) {
                    story.capture_pressed = true;
                }
            }
            Msg::DataMode => self.data.continuous = !self.data.continuous,
            Msg::Live => {
                #[cfg(target_arch = "wasm32")]
                self.live.toggle();
            }
            Msg::NextPalette => self.next_palette(),
            Msg::Console => self.open_console(true),
            Msg::Radio => {
                let mut sounds = Vec::new();
                self.radio.toggle(&mut || cx.random(), &mut sounds);
                cx.play(sounds);
            }
            Msg::Choose(id) => self.with_story(cx, |sim, dice, out| sim.choose(&id, dice, out)),
            Msg::Proceed(again) => self.with_story(cx, |sim, dice, out| sim.proceed(again, dice, out)),
            Msg::Board(open) => {
                self.board.open = open;
                if open {
                    self.board.failed = false;
                    cx.get(dock::PATH, |a| Msg::Boarded(a.status, a.text));
                }
            }
            Msg::Boarded(status, text) => match kit::json::read::<dock::Board>(&text).filter(|_| status == 200) {
                Some(board) => self.board.list = Some(board.contracts),
                None => self.board.failed = true,
            },
            Msg::Take(id) => {
                let found = self.board.list.iter().flatten().find(|c| c.id == id).map(dock::Posted::contract);
                if let (Some(contract), Some(sim)) = (found, &mut self.sim) {
                    let mut out = Vec::new();
                    sim.take_contract(contract, &mut out);
                    self.board.active = Some(id);
                    self.board.open = false;
                    self.hear_events(out, cx);
                }
            }
            Msg::Post => self.post(cx),
            Msg::Posted(seconds, status, text) => {
                let t = use_t("f-async-games");
                let time = dock::time(seconds);
                let answer = kit::json::read::<dock::Result>(&text).filter(|_| status < 300);
                let (said, kind) = match answer {
                    Some(a) if a.result == "posted" => {
                        (t.with("contract-posted", "Contract posted at {{time}}.", &[("time", &time)]), ToastKind::Good)
                    }
                    Some(a) if a.result == "record" => (
                        t.with("contract-record", "New record: {{time}}. The route is yours.", &[("time", &time)]),
                        ToastKind::Good,
                    ),
                    Some(a) => {
                        let best = dock::time(a.previous_seconds.unwrap_or(0.0));
                        let said = t.with(
                            "contract-slower",
                            "{{time}} — the record is {{best}}.",
                            &[("time", &time), ("best", &best)],
                        );
                        (said, ToastKind::Info)
                    }
                    None if status == 401 => {
                        (t.s("contract-sign-in", "Sign in to post contract times.").into(), ToastKind::Info)
                    }
                    None => (t.s("contract-error", "Could not reach the contract board.").into(), ToastKind::Bad),
                };
                self.toast(said, kind, TOAST_SECS, false);
                self.board.list = None;
            }
            Msg::Stick(p) => self.finger(p),
            Msg::Quit => cx.go("/games"),
            Msg::Width(width) => self.width = width,
        }
    }

    fn view(&self) -> Html {
        html! {
            div class="velum2099-root" {
                (self.draw_view())
            }
        }
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        let k = key.key.as_str();
        match self.screen {
            Screen::Menu => match k {
                "ArrowUp" | "w" | "W" => Some(Msg::Move(-1)),
                "ArrowDown" | "s" | "S" => Some(Msg::Move(1)),
                "Enter" => Some(Msg::Activate),
                _ => k.parse::<usize>().ok().filter(|n| (1..=SCREENS.menu.len()).contains(n)).map(|n| Msg::Pick(n - 1)),
            },
            Screen::Console { .. } => (k == "Escape").then_some(Msg::Back),
            Screen::Drive if !key.repeat => match key.key.to_lowercase().as_str() {
                "escape" => Some(if self.board.open { Msg::Board(false) } else { Msg::Exit }),
                "c" => Some(Msg::Capture),
                "t" => Some(Msg::DataMode),
                "l" => Some(Msg::Live),
                "e" => Some(Msg::NextPalette),
                "r" => Some(Msg::Radio),
                "/" => Some(Msg::Console),
                _ => None,
            },
            _ => None,
        }
    }

    fn window(&self, width: f64) -> Option<Msg> {
        Some(Msg::Width(width))
    }

    /// The canvas is the city's: its size is what a finger is measured against.
    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        (self.width, self.height) = (on.width, on.height);
        let Some(sim) = &self.sim else { return };
        let painter = self.painter.get_or_insert_with(|| crate::scene::Painter::new(&self.assets));
        let live = self.live.picture();
        painter.draw(on, sim, self.palette, &self.settings, &self.ghosts, self.clock, live);
        // Both read the canvas before the browser takes it back.
        self.live.send(&on.element, self.clock);
        if self.data.take_due() {
            capture::keep(&mut self.data, &on.element, &sim.car);
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn sharpness(&self) -> f64 {
        self.painter.as_ref().map_or(2.0, crate::scene::Painter::sharpness)
    }

    fn pointer(&self, p: &Pointer) -> Option<Msg> {
        (self.screen == Screen::Drive && p.touch).then_some(Msg::Stick(p.clone()))
    }

    fn moving(&self) -> bool {
        matches!(self.screen, Screen::Boot | Screen::Drive)
    }

    fn frame(&mut self, cx: &mut Cx<Msg>) {
        let elapsed = cx.now - self.last;
        let dt = (elapsed / 1000.0).clamp(0.0, 0.05);
        self.last = cx.now;
        self.clock = cx.clock;
        match self.screen {
            Screen::Boot => {
                // Typed by the clock, however slowly the frames come.
                self.boot += elapsed.clamp(0.0, 500.0);
                if self.boot >= view::boot_ms() {
                    self.screen = Screen::Menu;
                }
            }
            Screen::Drive => self.drive_frame(dt, cx),
            _ => {}
        }
    }

    fn away(&self) -> Option<Msg> {
        None
    }

    fn playing(&self) -> bool {
        self.screen == Screen::Drive
    }
}
