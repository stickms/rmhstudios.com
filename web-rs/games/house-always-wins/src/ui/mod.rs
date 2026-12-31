//! The screens and what happens between them: `components/house-always-wins/`. The rules are `engine`'s; this gives
//! them the keys and the time, keeps the run on the device and on the account (`sync`), and says what happened.

mod dom;
#[cfg(target_arch = "wasm32")]
mod draw;
mod particles;
mod sfx;
mod sync;
mod view;

use kit::{Answer, Cx, Game, Html, Key, Start};
use serde::{Deserialize, Serialize};

use crate::engine::cloud::{self, Device, Envelope, META_KEY, NGPLUS_KEY, STAMP_KEY, Save, Stamp, slot_key};
use crate::engine::data::MAX_DT;
use crate::engine::ng::{CLEAR_ENDINGS, Meta, Slot};
use crate::engine::poker::{Phase, STAKES};
use crate::engine::save::Run;
use crate::engine::sim::{Act, Sim};
use particles::Particles;
pub use sync::Status;
use sync::{Resolved, Sync};

const PAGE: &str = "/house-always-wins";
const SFX_VOLUME: &str = "haw-sfx-vol";
const SFX_MUTED: &str = "haw-sfx-muted";
const MUSIC_VOLUME: &str = "haw-music-vol";
const MUSIC_MUTED: &str = "haw-music-muted";
/// A slot that cannot be read is kept aside before the store writes over it.
const ASIDE: &str = "::unreadable";
const TOAST_MS: f64 = 2200.0;
const TICK_MS: f64 = 1100.0;
/// How long "New run" waits for the account before the page is read again.
const RESET_WAIT_MS: f64 = 3000.0;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    /// "Play" or "Continue".
    Play,
    /// The pause menu, open or shut.
    Pause(bool),
    MainMenu,
    Help(bool),
    NewRun,
    Abandon,
    /// The answer to the question a dialog asks.
    Sure(bool),
    Music,
    Sound,
    MusicVolume(String),
    SoundVolume(String),
    Choose(String),
    /// The "Continue" of a dialogue, for who has no E key.
    Continue,
    Deal(usize),
    Hold(usize),
    Draw,
    Again,
    Leave,
    SpinAgain,
    NewGamePlus,
    SwitchSlot,
    /// Which of the two saves stays: the account's, or this device's.
    Keep(bool),
    /// A key that went down, or a finger on the pad.
    Tap(String),
    Nav(i8),
    #[serde(skip)]
    Loaded(Answer),
    #[serde(skip)]
    Written(Answer),
    #[serde(skip)]
    ToastGone(u32),
    #[serde(skip)]
    Tick(u32),
    #[serde(skip)]
    Reload,
    #[serde(skip)]
    Away,
}

/// What stands before the table.
enum Gate {
    Loading,
    Conflict(Box<Save>, Box<Save>),
    Ready,
}

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Menu,
    Game,
}

#[derive(Clone, Copy, PartialEq)]
enum Question {
    NewRun,
    Abandon,
}

struct Toast {
    id: u32,
    text: String,
    color: String,
}

struct Volume {
    at: f64,
    muted: bool,
}

impl Volume {
    fn read(start: &Start, volume: &str, muted: &str, or: f64) -> Self {
        let at = start.read(volume).and_then(|text| kit::json::read::<f64>(&text)).unwrap_or(or);
        Self { at: at.clamp(0.0, 1.0), muted: start.read(muted).as_deref() == Some("1") }
    }

    fn heard(&self) -> f64 {
        if self.muted { 0.0 } else { self.at }
    }
}

pub struct Haw {
    name: Option<String>,
    sim: Sim,
    device: Device,
    /// The run as the slot holds it.
    written: Run,
    sync: Sync,
    gate: Gate,
    screen: Screen,
    started: bool,
    paused: bool,
    ending: Option<String>,
    question: Option<Question>,
    help: bool,
    /// The page is being read again: nothing more is done.
    leaving: bool,
    wait_to_reload: bool,

    area: String,
    toasts: Vec<Toast>,
    toast_ids: u32,
    /// The dialogue the chosen line belongs to, and the line.
    selected: (String, usize),

    taps: Vec<String>,
    /// Keys that were held when the game let go of them: they do nothing until they are lifted.
    ignored: Vec<String>,
    held: Vec<String>,
    last: Option<f64>,

    music: Volume,
    sound: Volume,
    /// The track the casino plays.
    pub track: String,

    particles: Particles,
    blink: f64,
    /// The debt marker's ticking, and which chain of ticks is the live one.
    accrued: f64,
    ticks: u32,
    coarse: bool,
    wide: bool,
    clock: f64,
}

fn put(cx: &mut Cx<Msg>, key: &str, value: &Option<String>) {
    match value {
        Some(value) => cx.store(key, value),
        None => cx.forget(key),
    }
}

fn stamp(device: &mut Device, owner: Option<String>, at: f64, resets: f64, cx: &mut Cx<Msg>) {
    device.stamp = kit::json::write(&Stamp { owner, at, resets });
    put(cx, STAMP_KEY, &device.stamp);
}

/// `writeLocal`: the whole copy to the three keys, stamped. A copy without a record does not inherit this device's.
fn write_local(device: &mut Device, save: &Save, owner: Option<String>, at: f64, cx: &mut Cx<Msg>) {
    let envelope = |part: &Option<Envelope>| part.as_ref().and_then(kit::json::write);
    device.main = envelope(&save.main);
    device.ngplus = envelope(&save.ngplus);
    device.meta = save.meta.as_ref().and_then(kit::json::write);
    put(cx, cloud::MAIN_KEY, &device.main);
    put(cx, NGPLUS_KEY, &device.ngplus);
    put(cx, META_KEY, &device.meta);
    stamp(device, owner, at, save.resets, cx);
}

fn clear(device: &mut Device, cx: &mut Cx<Msg>) {
    *device = Device::default();
    for key in [cloud::MAIN_KEY, NGPLUS_KEY, META_KEY, STAMP_KEY] {
        cx.forget(key);
    }
    for key in [cloud::MAIN_KEY, NGPLUS_KEY] {
        cx.forget(&[key, ASIDE].concat());
    }
}

impl Haw {
    /// The store as it is after a page load: from the keys.
    fn reload(&mut self) {
        let meta = Meta::read(self.device.meta.as_deref());
        let run = cloud::hydrate(self.device.slot(meta.slot));
        self.written = run.clone();
        self.sim = Sim::new(run, meta);
        self.started = false;
    }

    pub fn run(&self) -> &Run {
        &self.sim.save
    }

    pub fn sim(&self) -> &Sim {
        &self.sim
    }

    /// For a test: stands the game where it wants it.
    pub fn sim_mut(&mut self) -> &mut Sim {
        &mut self.sim
    }

    pub fn status(&self) -> Status {
        self.sync.status
    }

    fn ready(&self) -> bool {
        matches!(self.gate, Gate::Ready)
    }

    /// Whether the world goes on.
    fn running(&self) -> bool {
        self.ready()
            && self.screen == Screen::Game
            && !self.paused
            && !self.leaving
            && self.ending.is_none()
            && self.question.is_none()
            && self.sim.poker.is_none()
    }

    fn choosing(&self) -> bool {
        self.sim.world.line().is_some_and(|line| line.choices.is_some())
    }

    fn let_go(&mut self) {
        self.ignored.clone_from(&self.held);
    }

    fn fresh_hands(&mut self) {
        self.taps.clear();
        dom::forget_taps();
        self.last = None;
    }

    /// `persist`: the slot is written when the run changed.
    fn persist(&mut self, cx: &mut Cx<Msg>) {
        if self.sim.save == self.written {
            return;
        }
        let key = slot_key(self.sim.meta.slot);
        if let Some(had) = self.device.slot(self.sim.meta.slot)
            && cloud::parse_envelope(had).is_none()
        {
            cx.store(&[key, ASIDE].concat(), had);
        }
        let text = kit::json::write(&Envelope::of(&self.sim.save));
        put(cx, key, &text);
        if self.sim.meta.slot == Slot::NgPlus {
            self.device.ngplus = text;
        } else {
            self.device.main = text;
        }
        self.written = self.sim.save.clone();
    }

    fn toast(&mut self, text: String, color: String, cx: &mut Cx<Msg>) {
        self.toast_ids += 1;
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
        self.toasts.push(Toast { id: self.toast_ids, text, color });
        cx.later(TOAST_MS, Msg::ToastGone(self.toast_ids));
    }

    /// What the engine's last step did: first the run is kept, then what is heard and seen of it.
    fn happened(&mut self, cx: &mut Cx<Msg>) {
        self.persist(cx);
        let events = std::mem::take(&mut self.sim.events);
        for event in events.0 {
            let text = event.t.clone().unwrap_or_default();
            match event.k.as_str() {
                "save" => self.sync.happened(&text, &mut self.device, cx.clock, cx),
                "sfx" => cx.play(sfx::of(&text, self.sound.heard())),
                "music" => {
                    dom::music(&text);
                    self.track = text;
                }
                "area" => self.area = text,
                "toast" => {
                    let color = event.c.clone().unwrap_or_else(|| "#cabba0".to_owned());
                    self.toast(text, color, cx);
                }
                "ending" => self.finish(text, cx),
                "clear" => self.let_go(),
                _ => {
                    let mut random = || cx.random();
                    self.particles.event(&event, &mut random);
                }
            }
        }
        if self.sim.poker.is_some() {
            self.let_go();
        }
    }

    fn finish(&mut self, id: String, cx: &mut Cx<Msg>) {
        // `NgPlusOffer`: a clear is remembered.
        if CLEAR_ENDINGS.contains(&id.as_str()) && !self.sim.meta.cleared {
            self.sim.meta.cleared = true;
            self.write_meta(self.sim.meta, cx);
        }
        self.ending = Some(id);
        self.let_go();
    }

    fn write_meta(&mut self, meta: Meta, cx: &mut Cx<Msg>) {
        self.device.meta = kit::json::write(&meta);
        put(cx, META_KEY, &self.device.meta);
    }

    fn act(&mut self, act: &Act, cx: &mut Cx<Msg>) {
        if self.sim.apply(act) {
            self.happened(cx);
        }
    }

    fn go_again(&mut self, cx: &mut Cx<Msg>) {
        self.leaving = true;
        cx.go(PAGE);
    }

    /// `resetRun`: the empty run is kept and told.
    fn reset(&mut self, cx: &mut Cx<Msg>) {
        self.sim.save = Run::default();
        self.persist(cx);
        self.sync.happened("reset", &mut self.device, cx.clock, cx);
    }

    fn show_menu(&mut self, cx: &mut Cx<Msg>) {
        self.screen = Screen::Menu;
        self.paused = false;
        self.help = false;
        self.accrued = 0.0;
        self.ticks += 1;
        cx.later(TICK_MS, Msg::Tick(self.ticks));
        cx.focus("[data-haw-item=primary]");
        // Another device saved since: both copies are read again.
        if self.sync.stale && self.sync.identity.is_some() {
            self.go_again(cx);
        }
    }

    fn open_table(&mut self, cx: &mut Cx<Msg>) {
        self.gate = Gate::Ready;
        self.show_menu(cx);
    }

    fn volume(&mut self, music: bool, value: Option<&str>, cx: &mut Cx<Msg>) {
        let keys = if music { (MUSIC_VOLUME, MUSIC_MUTED) } else { (SFX_VOLUME, SFX_MUTED) };
        let volume = if music { &mut self.music } else { &mut self.sound };
        match value {
            Some(value) => {
                let Some(at) = kit::json::read::<f64>(value) else { return };
                volume.at = at.clamp(0.0, 1.0);
                cx.store(keys.0, &kit::js::short(volume.at));
                if volume.muted && at > 0.0 {
                    volume.muted = false;
                    cx.store(keys.1, "0");
                }
            }
            None => {
                volume.muted = !volume.muted;
                cx.store(keys.1, if volume.muted { "1" } else { "0" });
            }
        }
        if music {
            dom::music_volume(self.music.heard());
        } else if value.is_some() || !self.sound.muted {
            cx.play(sfx::of("ui", self.sound.heard()));
        }
    }

    /// The keys of a dialogue with a choice (`DialogBox.tsx`).
    fn choose_by_key(&mut self, taps: &[String], cx: &mut Cx<Msg>) {
        let Some(dialogue) = self.sim.world.active_dialogue.as_ref() else { return };
        let Some(choices) = self.sim.world.line().and_then(|line| line.choices.as_ref()) else { return };
        if self.selected.0 != dialogue.id {
            self.selected = (dialogue.id.clone(), 0);
        }
        let actions: Vec<String> = choices.iter().map(|c| c.action.clone()).collect();
        for tap in taps {
            match tap.as_str() {
                "ArrowUp" | "KeyW" => self.selected.1 = self.selected.1.saturating_sub(1),
                "ArrowDown" | "KeyS" => self.selected.1 = (self.selected.1 + 1).min(actions.len().saturating_sub(1)),
                "KeyE" | "Enter" | "NumpadEnter" => {
                    if let Some(action) = actions.get(self.selected.1) {
                        self.act(&Act::Choice(action.clone()), cx);
                    }
                    return;
                }
                _ => {}
            }
        }
    }

    fn step(&mut self, cx: &mut Cx<Msg>) {
        let dt = self.last.map_or(1.0 / 60.0, |last| (cx.now - last) / 1000.0).clamp(0.0, MAX_DT);
        self.last = Some(cx.now);
        let (tapped, pad) = dom::taken();
        let mut pressed = std::mem::take(&mut self.taps);
        pressed.extend(tapped);
        self.held = cx.hands.keys.iter().cloned().chain(pad).collect();
        let held = &self.held;
        self.ignored.retain(|key| held.contains(key) && !pressed.contains(key));
        let held: Vec<String> = held.iter().filter(|key| !self.ignored.contains(key)).cloned().collect();

        self.choose_by_key(&pressed, cx);
        if !self.running() {
            return;
        }
        self.particles.update(dt);
        self.blink -= dt;
        if self.blink < -0.1 {
            self.blink = 2.0 + cx.random() * 2.5;
        }
        self.act(&Act::Frame { held, pressed, dt }, cx);
    }
}

impl Game for Haw {
    const ID: &'static str = "house-always-wins";
    const NAME: &'static str = "House Always Wins";
    const CANVAS: bool = true;
    type Msg = Msg;

    fn cover() -> Html {
        view::cover()
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let device = Device {
            main: start.read(cloud::MAIN_KEY),
            ngplus: start.read(NGPLUS_KEY),
            meta: start.read(META_KEY),
            stamp: start.read(STAMP_KEY),
        };
        let identity = start.user.as_ref().map(|user| user.id.clone());
        let mut haw = Self {
            name: start.user.as_ref().and_then(|user| user.name.clone()),
            sim: Sim::default(),
            device,
            written: Run::default(),
            sync: Sync::new(identity),
            gate: Gate::Loading,
            screen: Screen::Menu,
            started: false,
            paused: false,
            ending: None,
            question: None,
            help: false,
            leaving: false,
            wait_to_reload: false,
            area: String::new(),
            toasts: Vec::new(),
            toast_ids: 0,
            selected: (String::new(), 0),
            taps: Vec::new(),
            ignored: Vec::new(),
            held: Vec::new(),
            last: None,
            music: Volume::read(start, MUSIC_VOLUME, MUSIC_MUTED, 0.35),
            sound: Volume::read(start, SFX_VOLUME, SFX_MUTED, 0.5),
            track: String::new(),
            particles: Particles::default(),
            blink: 2.0,
            accrued: 0.0,
            ticks: 0,
            coarse: dom::coarse(),
            wide: dom::wide(),
            clock: cx.clock,
        };
        haw.reload();
        dom::listen();
        dom::music_volume(haw.music.heard());
        // A visitor is in at once and asks nothing.
        if haw.sync.identity.is_some() {
            haw.sync.read(cx);
        } else {
            haw.open_table(cx);
        }
        haw
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        self.clock = cx.clock;
        match msg {
            Msg::Written(answer) => {
                self.sync.written(answer, cx.clock, cx);
                if self.wait_to_reload && !self.sync.in_flight {
                    self.wait_to_reload = false;
                    cx.go(PAGE);
                }
            }
            Msg::Reload => {
                if std::mem::take(&mut self.wait_to_reload) {
                    cx.go(PAGE);
                }
            }
            Msg::ToastGone(id) => self.toasts.retain(|toast| toast.id != id),
            _ if self.leaving => {}
            Msg::Loaded(answer) => {
                if !matches!(self.gate, Gate::Loading) {
                    return;
                }
                match self.sync.resolve(answer, &mut self.device, cx.clock, cx) {
                    Resolved::Ready { reload, send } => {
                        if reload {
                            self.reload();
                        }
                        // The account is behind: it is brought up.
                        if let Some(save) = send {
                            self.sync.write(&save, cx.clock, cx);
                        }
                        self.open_table(cx);
                    }
                    Resolved::Conflict { local, cloud } => self.gate = Gate::Conflict(local, cloud),
                }
            }
            Msg::Keep(account) => {
                if !matches!(self.gate, Gate::Conflict(..)) {
                    return;
                }
                let Gate::Conflict(local, theirs) = std::mem::replace(&mut self.gate, Gate::Ready) else { return };
                let save = self.sync.keep(if account { theirs } else { local });
                write_local(&mut self.device, &save, self.sync.identity.clone(), cx.clock, cx);
                self.reload();
                self.sync.write(&save, cx.clock, cx);
                self.open_table(cx);
            }
            _ if !self.ready() => {}
            Msg::Play => {
                if self.screen == Screen::Game {
                    return;
                }
                if !self.started {
                    self.started = true;
                    self.sim.start();
                    self.happened(cx);
                }
                self.screen = Screen::Game;
                self.paused = false;
                self.fresh_hands();
            }
            Msg::Pause(open) => {
                if self.screen != Screen::Game || self.ending.is_some() || self.sim.poker.is_some() {
                    return;
                }
                if open && self.sim.world.active_dialogue.is_some() {
                    return;
                }
                self.paused = open;
                self.question = None;
                self.let_go();
                self.fresh_hands();
            }
            Msg::MainMenu => self.show_menu(cx),
            Msg::Help(open) => {
                self.help = open;
                cx.focus(if open { ".haw-card button" } else { "[data-haw-item=help]" });
            }
            Msg::NewRun => self.question = Some(Question::NewRun),
            Msg::Abandon => self.question = Some(Question::Abandon),
            Msg::Sure(yes) => {
                let Some(question) = self.question.take() else { return };
                if !yes {
                    return;
                }
                self.reset(cx);
                self.leaving = true;
                // The menu's waits, a little, for the account to have the empty run.
                if question == Question::NewRun && self.sync.in_flight {
                    self.wait_to_reload = true;
                    cx.later(RESET_WAIT_MS, Msg::Reload);
                } else {
                    cx.go(PAGE);
                }
            }
            Msg::Music => self.volume(true, None, cx),
            Msg::Sound => self.volume(false, None, cx),
            Msg::MusicVolume(value) => self.volume(true, Some(&value), cx),
            Msg::SoundVolume(value) => self.volume(false, Some(&value), cx),
            Msg::Choose(action) => {
                if self.running() {
                    // The key that pressed the button is not a second press.
                    self.taps.clear();
                    dom::forget_taps();
                    self.act(&Act::Choice(action), cx);
                }
            }
            Msg::Continue => self.taps.push("KeyE".to_owned()),
            Msg::Tap(code) => self.taps.push(code),
            Msg::Deal(at) => {
                let Some(&stake) = STAKES.get(at) else { return };
                let seed = (cx.random() * 2_147_483_647.0) as i32;
                self.act(&Act::Deal { stake, seed }, cx);
            }
            Msg::Hold(at) => self.act(&Act::Hold(at), cx),
            Msg::Draw => self.act(&Act::Draw, cx),
            Msg::Again => self.act(&Act::Again, cx),
            Msg::Leave => {
                self.act(&Act::Leave, cx);
                self.fresh_hands();
            }
            Msg::SpinAgain => {
                if self.ending.is_some() {
                    self.reset(cx);
                    self.go_again(cx);
                }
            }
            Msg::NewGamePlus => {
                if self.ending.as_deref().is_some_and(|id| CLEAR_ENDINGS.contains(&id)) {
                    let next = self.sim.meta.next_cycle(cx.random());
                    self.device.ngplus = None;
                    cx.forget(NGPLUS_KEY);
                    self.write_meta(next, cx);
                    self.go_again(cx);
                }
            }
            Msg::SwitchSlot => {
                let mut meta = self.sim.meta;
                meta.slot = if meta.slot == Slot::NgPlus { Slot::Main } else { Slot::NgPlus };
                if meta.cleared {
                    self.write_meta(meta, cx);
                    self.go_again(cx);
                }
            }
            Msg::Nav(way) => dom::step_focus(way),
            Msg::Tick(chain) => {
                if chain == self.ticks && self.screen == Screen::Menu {
                    self.accrued += 3.0 + (cx.random() * 12.0).floor();
                    cx.later(TICK_MS, Msg::Tick(chain));
                }
            }
            Msg::Away => {
                if self.screen == Screen::Game
                    && self.ending.is_none()
                    && self.sim.poker.is_none()
                    && self.sim.world.active_dialogue.is_none()
                {
                    self.paused = true;
                    self.let_go();
                }
                if self.sync.identity.is_some()
                    && let Some(save) = self.sync.compose(&mut self.device, cx.clock, cx)
                {
                    self.sync.leaving(&save, cx.clock, cx);
                }
            }
        }
        dom::owns(self.running(), self.running() && self.choosing());
    }

    fn view(&self) -> Html {
        view::view(self)
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        let code = if key.code.is_empty() { key.key.as_str() } else { key.code.as_str() };
        if self.question.is_some() {
            return (code == "Escape").then_some(Msg::Sure(false));
        }
        if !self.ready() || self.leaving {
            return None;
        }
        if let Some(table) = &self.sim.poker {
            if code == "Escape" {
                return Some(Msg::Leave);
            }
            if key.repeat {
                return None;
            }
            let digit = code.strip_prefix("Digit").and_then(|d| d.parse::<usize>().ok()).filter(|&d| d > 0);
            let go = matches!(code, "Enter" | "NumpadEnter" | "Space");
            return match table.phase {
                Phase::Stake => digit.filter(|&d| d <= 3).map(|d| Msg::Deal(d - 1)),
                Phase::Draw => digit.filter(|&d| d <= 5).map(|d| Msg::Hold(d - 1)).or(go.then_some(Msg::Draw)),
                Phase::Showdown => go.then_some(Msg::Again),
            };
        }
        match self.screen {
            Screen::Game => {
                if self.ending.is_some() || self.sim.world.active_dialogue.is_some() {
                    return None;
                }
                match code {
                    "KeyM" => Some(Msg::Pause(!self.paused)),
                    "Escape" if self.paused => Some(Msg::Pause(false)),
                    _ => None,
                }
            }
            Screen::Menu if self.help => (code == "Escape").then_some(Msg::Help(false)),
            Screen::Menu => match code {
                "ArrowDown" | "ArrowRight" => Some(Msg::Nav(1)),
                "ArrowUp" | "ArrowLeft" => Some(Msg::Nav(-1)),
                "Home" => Some(Msg::Nav(i8::MIN)),
                "End" => Some(Msg::Nav(i8::MAX)),
                "Enter" | "NumpadEnter" if !dom::on_button() => Some(Msg::Play),
                _ => None,
            },
        }
    }

    fn moving(&self) -> bool {
        self.running()
    }

    fn frame(&mut self, cx: &mut Cx<Msg>) {
        if self.running() {
            self.clock = cx.clock;
            self.step(cx);
            dom::owns(self.running(), self.running() && self.choosing());
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        draw::draw(self, on);
    }

    fn away(&self) -> Option<Msg> {
        (self.ready() && !self.leaving).then_some(Msg::Away)
    }

    fn playing(&self) -> bool {
        self.running()
    }
}
