//! The screens (`components/temple-of-joy/`). The rules are `engine`'s and the alley is `lane`'s; this reads and writes
//! the save, runs the temple, and says what a press does.
//!
//! `panels` draws the rooms; everything around them is here.

mod dialogs;
mod gate;
mod globes;
mod menu;
pub mod panels;
mod parts;
mod room;
mod settings;
mod sounds;
mod tilt;
pub mod web;

use std::collections::BTreeSet;

use kit::json::Raw;
use kit::{Answer, Cx, Game, Html, Key, Start, act, html, use_t};
use serde::{Deserialize, Serialize};

use crate::engine::minigames::{BOWL_BOOST_SECONDS, bowl_ball_radius};
use crate::engine::numbers::{fmt, format_duration};
use crate::engine::save::{self, AUTOSAVE_INTERVAL_MS, ENDPOINT, IDLE_SAVE_MS, LOCAL_KEY, META_KEY, MIN_SERVER_GAP_MS};
use crate::engine::val::Val;
use crate::engine::{Action, State};
use crate::lane::{self, Lane};
use globes::Field;
pub use menu::Way;
use room::Burst;
pub use settings::Told;
use tilt::Tilt;
use web::{Given, Media};

const NS: &str = "c-temple-of-joy";
/// Bursts on screen at once, and how long the oldest stays once nothing new comes.
const MAX_BURSTS: usize = 14;
const BURST_MS: f64 = 950.0;
/// How often the room's list is drawn anew while nothing is pressed.
const BODY_MS: f64 = 250.0;

/// Which of two saves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Local,
    Cloud,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    /// A press in a room.
    Panel(panels::Msg),
    Lane(lane::Msg),
    /// Something done to the temple from the room, a dialog or the settings.
    Do(Action),
    /// A dialog is shut by Escape or a press outside it.
    Close,
    /// A tab of the rail or the bar, or a door of the sheet.
    Tab(String),
    /// The sheet of the rooms that did not fit.
    Rooms(bool),
    Nothing,
    Choose(Side),
    Aim(Option<Way>),
    Enter,
    Quit,
    GlobeDown,
    GlobeUp,
    /// Enter or Space on the hub.
    GlobeKey,
    Tilt,
    Music(String),
    Sfx(String),
    Tick,
    Reset,
    MainMenu,
    SignIn,
    SaveNow,
    Copy,
    Download,
    PickFile,
    FileChosen(String),
    Paste,
    Pasted(String),
    ImportPasted,
    #[serde(skip)]
    Cloud(Answer),
    #[serde(skip)]
    CloudLate,
    #[serde(skip)]
    Torn,
    /// A heartbeat's write to the account was heard of.
    #[serde(skip)]
    Written(bool),
    /// "Save now" was heard of.
    #[serde(skip)]
    SavedNow(bool),
    #[serde(skip)]
    Away,
    #[serde(skip)]
    Buzz(u32),
    #[serde(skip)]
    TabKey(String),
    #[serde(skip)]
    Nudge(String),
    #[serde(skip)]
    Point(Way),
    /// The window's shape, for a test: a browser is asked.
    #[serde(skip)]
    Screen(Media),
}

enum Screen {
    Loading,
    Conflict { local: Val, cloud: Val },
    Menu(menu::Menu),
    Game,
}

/// What lasts as long as the temple is open: React's refs and local state.
#[derive(Default)]
pub struct Tail {
    field: Field,
    bursts: Vec<Burst>,
    burst_id: u32,
    burst_since: f64,
    tilt: Tilt,
    lane: Option<Lane>,
    rooms: bool,
    local: panels::Local,
    tools: settings::Tools,
    /// The room's markup, and when it was made.
    body: String,
    body_at: f64,
    /// The bar is folded, and where the page was scrolled to.
    compact: bool,
    scrolled: f64,
    tab: String,
    halos: usize,
    seen: BTreeSet<u64>,
    /// The music as it was last told.
    music: Option<(bool, f64, bool)>,
    theme: String,
    // `useAutoSave`.
    server_at: f64,
    next_save: f64,
    active_at: f64,
    idle_saved: bool,
}

pub struct Temple {
    identity: Option<String>,
    screen: Screen,
    state: State,
    /// The save the temple opens with: what the gate found, or as it was left.
    save: Option<Val>,
    /// This device's copy while the account's is waited for.
    found: Option<Val>,
    found_at: f64,
    consent: Option<String>,
    media: Media,
    now: f64,
    /// Something was pressed in the temple: a browser lets it sound.
    heard: bool,
    /// Cues begun in the last tenth of a second.
    tones: (f64, u32),
    tail: Tail,
}

#[derive(Serialize)]
struct Meta<'a> {
    owner: Option<&'a str>,
    at: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Body {
    save_data: Raw,
}

impl Temple {
    /// The temple, while it is open.
    pub fn state(&self) -> Option<&State> {
        matches!(self.screen, Screen::Game).then_some(&self.state)
    }

    /// Changes the temple from a test.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn state_mut(&mut self) -> &mut State {
        &mut self.state
    }

    // ── The save ──

    /// The device's copy, and whose it is.
    fn keep(&self, text: &str, at: f64, cx: &mut Cx<Msg>) {
        cx.store(LOCAL_KEY, text);
        cx.store_json(META_KEY, &Meta { owner: self.identity.as_deref(), at });
    }

    fn post(&self, text: String, then: fn(bool) -> Msg, cx: &mut Cx<Msg>) {
        let body = Body { save_data: Raw(text) };
        cx.send("POST", ENDPOINT, Some(&body), move |answer: Answer| then(answer.ok()));
    }

    /// `saveNow`: both, at once.
    fn save_now(&mut self, then: fn(bool) -> Msg, cx: &mut Cx<Msg>) {
        let now = cx.clock;
        let text = self.state.save_text(now);
        self.keep(&text, now, cx);
        self.state.apply(&Action::Saved, now, &mut || cx.random());
        if self.identity.is_some() {
            self.post(text, then, cx);
        }
    }

    /// The autosave's write. `leaving`: the page may be gone in a moment, so the account is written whatever the gap.
    fn flush(&mut self, leaving: bool, cx: &mut Cx<Msg>) {
        if !matches!(self.screen, Screen::Game) || !self.state.initialized {
            return;
        }
        let now = cx.clock;
        let text = self.state.save_text(now);
        self.keep(&text, now, cx);
        if leaving || now - self.tail.server_at >= MIN_SERVER_GAP_MS {
            self.tail.server_at = now;
            if self.identity.is_some() {
                let body = Body { save_data: Raw(text) };
                if leaving {
                    cx.tell("POST", ENDPOINT, Some(&body));
                } else {
                    cx.send("POST", ENDPOINT, Some(&body), |answer: Answer| Msg::Written(answer.ok()));
                }
            }
        }
        self.state.apply(&Action::Saved, now, &mut || cx.random());
    }

    /// The gate's decision between the two copies.
    fn resolve(&mut self, cloud: Option<Val>, cx: &mut Cx<Msg>) {
        let local = self.found.take();
        match save::choose(local.as_ref(), cloud.as_ref(), self.found_at) {
            save::Choice::None => self.menu(None, cx),
            save::Choice::Local => {
                // The account is behind: caught up at once.
                if let (Some(text), true) = (local.as_ref().and_then(kit::json::write), self.identity.is_some()) {
                    self.post(text, |_| Msg::Nothing, cx);
                }
                self.menu(local, cx);
            }
            save::Choice::Cloud => self.menu(cloud, cx),
            save::Choice::Conflict => {
                if let (Some(local), Some(cloud)) = (local, cloud) {
                    self.screen = Screen::Conflict { local, cloud };
                }
            }
        }
    }

    // ── The screens ──

    fn menu(&mut self, save: Option<Val>, cx: &mut Cx<Msg>) {
        self.save = save;
        self.screen = Screen::Menu(menu::Menu { since: cx.clock, ..menu::Menu::default() });
        web::theme_color(None);
        cx.focus(".toj-menu-btn-enter");
    }

    /// The shell's first effects: the save, the vigil, the trophies, the sound.
    fn enter(&mut self, cx: &mut Cx<Msg>) {
        let now = cx.clock;
        let text = self.save.as_ref().and_then(kit::json::write);
        self.state.open(text.as_deref(), now, &mut || cx.random());
        let (capable, gate) = web::orientation();
        let tilt = Tilt::new(capable, gate, self.consent.as_deref(), now);
        if tilt.listening() {
            web::listen_orientation();
        }
        self.tail = Tail {
            tilt,
            tab: self.state.tab.clone(),
            next_save: now + f64::from(AUTOSAVE_INTERVAL_MS),
            active_at: now,
            ..Tail::default()
        };
        self.screen = Screen::Game;
    }

    // ── Sound ──

    /// `templeAudio.play`.
    fn tone(&mut self, name: &str, cx: &mut Cx<Msg>) {
        let volume = self.state.sfx_volume;
        if !self.state.sound_enabled || volume <= 0.0 || !self.heard {
            return;
        }
        if cx.clock - self.tones.0 > 100.0 {
            self.tones = (cx.clock, 0);
        }
        if self.tones.1 < 4 {
            self.tones.1 += 1;
            cx.play(sounds::cue(name, volume.min(1.0)));
        }
    }

    fn sample(&self, path: &'static str, cx: &mut Cx<Msg>) {
        if self.state.sound_enabled && self.state.sfx_volume > 0.0 {
            cx.sample(path, self.state.sfx_volume);
        }
    }

    /// `templeAudio.buzz`: on, off, on…
    fn buzz(&self, pattern: &[u32], cx: &mut Cx<Msg>) {
        if !self.state.sound_enabled {
            return;
        }
        let Some((&first, rest)) = pattern.split_first() else { return };
        cx.vibrate(first);
        let mut at = first;
        for &[off, on] in rest.as_chunks::<2>().0 {
            at += off;
            cx.later(f64::from(at), Msg::Buzz(on));
            at += on;
        }
    }

    // ── What is done ──

    fn apply(&mut self, action: &Action, cx: &mut Cx<Msg>) -> bool {
        let now = cx.clock;
        self.state.apply(action, now, &mut || cx.random())
    }

    /// A press on something of the room, a dialog or the settings: its cue, then what it does.
    fn act(&mut self, action: Action, cx: &mut Cx<Msg>) {
        use Action as A;
        let (tone, buzz): (&str, &[u32]) = match &action {
            A::CatchHalo(_) => ("halo", &[12]),
            A::StrikeSinner(_) => ("strike", &[18]),
            A::StrikeAll => ("strike", &[12, 30, 12]),
            A::Ascend => ("ascend", &[20, 60, 20, 60, 40]),
            A::Level(_) => ("level", &[]),
            A::OpenBowl => ("tab", &[]),
            // The manna chip is a plain button.
            A::SetTab(_) | A::DismissNotice(_) | A::ShowMannaDialog(true) => ("", &[]),
            _ => ("tick", &[]),
        };
        self.tone(tone, cx);
        self.buzz(buzz, cx);
        self.apply(&action, cx);
    }

    /// An offering by hand, at a point of the stage.
    fn offer(&mut self, at: (f64, f64), cx: &mut Cx<Msg>) {
        let gain = self.state.touch_value();
        // Refused while the globes are at the lane.
        if !self.apply(&Action::Touch, cx) {
            return;
        }
        self.sample(sounds::CLICK, cx);
        let shift = match (web::rect(".toj-globes"), web::rect(".toj-sanctum")) {
            (Some(stage), Some(room)) => (stage.0 - room.0, stage.1 - room.1),
            _ => (0.0, 0.0),
        };
        let tail = &mut self.tail;
        tail.burst_id += 1;
        tail.bursts.push(Burst {
            id: tail.burst_id,
            x: shift.0 + at.0,
            y: shift.1 + at.1,
            amount: ["+", &fmt(gain, &self.state.number_format)].concat(),
        });
        if tail.bursts.len() > MAX_BURSTS {
            tail.bursts.remove(0);
        }
        tail.burst_since = cx.clock;
    }

    fn lane(&mut self, events: Vec<lane::Event>, cx: &mut Cx<Msg>) {
        for event in events {
            match event {
                lane::Event::Sound(name) => self.tone(name, cx),
                lane::Event::Buzz(pattern) => self.buzz(pattern, cx),
                lane::Event::Bank { down, first_ball } => {
                    self.apply(&Action::FinishFrame(f64::from(down), f64::from(first_ball)), cx);
                }
                lane::Event::Leave => {
                    self.apply(&Action::CloseBowl, cx);
                }
            }
        }
    }

    fn import(&mut self, code: &str, cx: &mut Cx<Msg>) -> bool {
        let ok = self.apply(&Action::Import(code.to_owned()), cx);
        self.tail.tools.status = Some(if ok { Told::Loaded } else { Told::NotASave });
        ok
    }

    /// What follows from whatever changed: the alley, the cues of what appeared, the music, the board and the list.
    fn after(&mut self, draw_body: bool, cx: &mut Cx<Msg>) {
        if !matches!(self.screen, Screen::Game) {
            return;
        }
        let now = cx.clock;
        match (self.state.show_bowl, self.tail.lane.is_some()) {
            (true, false) => {
                let radius = bowl_ball_radius(self.state.globes);
                self.tail.lane = Some(Lane::new(radius, lane::swingable(), false));
            }
            (false, true) => self.tail.lane = None,
            _ => {}
        }
        if self.state.tab != self.tail.tab {
            self.tail.tab.clone_from(&self.state.tab);
            self.tail.tools = settings::Tools::default();
            if self.media.stacked {
                web::scroll_top();
                self.tail.compact = false;
            }
        }
        // A halo that comes is heard, and one that goes uncaught.
        let halos = self.state.halos.len();
        if halos > self.tail.halos {
            self.tone("haloAppear", cx);
        } else if halos < self.tail.halos && self.state.halo_streak == 0.0 {
            self.tone("haloMiss", cx);
        }
        self.tail.halos = halos;
        let shown = self.state.notices.len().saturating_sub(4);
        let new: Vec<(u64, bool)> = self.state.notices[shown..]
            .iter()
            .map(|n| (n.id as u64, n.kind == "trophy"))
            .filter(|(id, _)| !self.tail.seen.contains(id))
            .collect();
        for (id, trophy) in new {
            self.tail.seen.insert(id);
            if trophy {
                self.sample(sounds::TROPHY, cx);
            }
        }
        while self.tail.seen.len() > 50 {
            self.tail.seen.pop_first();
        }
        let volume = self.state.music_volume;
        let music = (self.state.sound_enabled && volume > 0.0, volume, self.heard);
        if self.tail.music != Some(music) {
            self.tail.music = Some(music);
            let tracks: Vec<String> = sounds::TRACKS.iter().map(|&track| track.to_owned()).collect();
            cx.tracks(&tracks, if music.0 { volume } else { 0.0 });
        }
        panels::ask(&mut self.tail.local, &self.state, self.identity.is_some(), cx, Msg::Panel);
        if draw_body {
            let t = use_t(NS);
            let body = if self.state.tab == "settings" {
                let signed_in = self.identity.is_some();
                panels::frame(&self.state, &t, settings::view(&self.state, &self.tail.tools, &t, signed_in, now))
            } else {
                panels::view(&self.state, &self.tail.local, &t, now)
            };
            self.tail.body = body.into_string();
            self.tail.body_at = now;
        }
    }

    fn game(&self) -> Html {
        let (state, tail, media) = (&self.state, &self.tail, self.media);
        let t = use_t(NS);
        let dialog = dialogs::open(state);
        let inert = dialog.is_some() || state.show_bowl || tail.rooms;
        html! {
            div class="toj" data-theme=(state.theme) data-flourish=[state.reduced_flourish.then_some("off")]
                data-nav=[(media.stacked && tail.compact).then_some("compact")] data-no-twemoji data-key="game" {
                div class="toj-frame" data-key="frame" inert[inert] {
                    @if !media.stacked { (room::hud(state, &t, media)) }
                    div class="toj-body" data-key="body" {
                        div class="toj-stage" {
                            @if media.stacked { (room::hud(state, &t, media)) }
                            // The alley has the only canvas while it is open.
                            @if tail.lane.is_none() { (room::sanctum(state, &t, &tail.field, tail)) }
                        }
                        div class="toj-dock" {
                            @if !media.bar { (room::tabs(state, &t, false, false)) }
                            (Html::from_already_escaped(tail.body.clone()))
                        }
                    }
                    @if media.bar { (room::tabs(state, &t, true, tail.rooms)) }
                }
                @if media.bar && tail.rooms { (room::sheet(state, &t)) }
                (dialogs::view(state, &t))
                @if let Some(lane) = &tail.lane {
                    (lane.overlay(Msg::Lane, &format_duration(BOWL_BOOST_SECONDS), (BOWL_BOOST_SECONDS / 60.0) as i64))
                }
            }
        }
    }
}

fn tab_selector(id: &str) -> &'static str {
    match id {
        "sources" => "[data-tab=sources]",
        "blessings" => "[data-tab=blessings]",
        "garden" => "[data-tab=garden]",
        "choir" => "[data-tab=choir]",
        "exchange" => "[data-tab=exchange]",
        "hours" => "[data-tab=hours]",
        "legacy" => "[data-tab=legacy]",
        "trophies" => "[data-tab=trophies]",
        "settings" => "[data-tab=settings]",
        _ => "[data-tab=temple]",
    }
}

impl Game for Temple {
    const ID: &'static str = "temple-of-joy";
    const NAME: &'static str = "Temple of Joy";
    const CANVAS: bool = true;
    type Msg = Msg;

    fn cover() -> Html {
        gate::loading(None)
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let identity = start.user.as_ref().map(|user| user.id.clone());
        let now = cx.clock;
        let (found, found_at) = gate::local(start, identity.as_deref(), now);
        let mut temple = Self {
            identity,
            screen: Screen::Loading,
            state: State::new(now),
            save: None,
            found,
            found_at,
            consent: start.read(tilt::CONSENT_KEY),
            media: web::media(),
            now,
            heard: false,
            tones: (0.0, 0),
            tail: Tail::default(),
        };
        if temple.identity.is_some() {
            cx.get(ENDPOINT, Msg::Cloud);
            cx.later(gate::CLOUD_DEADLINE_MS, Msg::CloudLate);
        } else {
            temple.resolve(None, cx);
        }
        temple
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        self.now = cx.clock;
        // What the player did, and not what came by itself.
        let pressed = !matches!(
            msg,
            Msg::Cloud(_)
                | Msg::CloudLate
                | Msg::Torn
                | Msg::Written(_)
                | Msg::SavedNow(_)
                | Msg::Away
                | Msg::Buzz(_)
                | Msg::Screen(_)
                | Msg::Panel(panels::Msg::Board(_) | panels::Msg::Mine(_) | panels::Msg::Ranked(_))
        );
        if pressed && matches!(self.screen, Screen::Game) {
            self.heard = true;
            (self.tail.active_at, self.tail.idle_saved) = (cx.clock, false);
        }
        match msg {
            Msg::Cloud(answer) => {
                if matches!(self.screen, Screen::Loading) {
                    let cloud = gate::cloud(answer, cx.clock);
                    self.resolve(cloud, cx);
                }
            }
            Msg::CloudLate => {
                if matches!(self.screen, Screen::Loading) {
                    self.resolve(None, cx);
                }
            }
            Msg::Choose(side) => {
                if let Screen::Conflict { local, cloud } = &self.screen {
                    let kept = if side == Side::Local { local } else { cloud }.clone();
                    // Both at once: the other was just said to be replaced.
                    if let Some(text) = kit::json::write(&kept) {
                        self.keep(&text, cx.clock, cx);
                        self.post(text, |_| Msg::Nothing, cx);
                    }
                    self.menu(Some(kept), cx);
                }
            }
            Msg::Aim(way) => {
                if let Screen::Menu(menu) = &mut self.screen {
                    menu.aim = way;
                }
            }
            Msg::Point(way) => {
                if let Screen::Menu(menu) = &mut self.screen {
                    menu.aim = Some(way);
                    cx.focus(if way == Way::Enter { ".toj-menu-btn-enter" } else { ".toj-menu-btn-quit" });
                }
            }
            Msg::Enter => {
                if let Screen::Menu(menu) = &mut self.screen
                    && !menu.tearing
                {
                    menu.tearing = true;
                    cx.later(menu::TEAR_MS, Msg::Torn);
                }
            }
            Msg::Torn => {
                if matches!(&self.screen, Screen::Menu(menu) if menu.tearing) {
                    self.enter(cx);
                }
            }
            Msg::Quit => cx.go("/games"),
            _ if !matches!(self.screen, Screen::Game) => {}
            Msg::Panel(msg) => {
                // Read twice: once to do it, once to name its cue.
                let again: Option<panels::Msg> = kit::json::read(&act(&msg));
                let before = self.state.clone();
                if let Some(action) = panels::update(&mut self.tail.local, msg) {
                    if matches!(action, Action::Ascend) {
                        self.buzz(&[20, 60, 20, 60, 40], cx);
                        self.tone("ascend", cx);
                    }
                    self.apply(&action, cx);
                }
                if let Some(cue) = again.and_then(|msg| panels::cue(&msg, &before, &self.state)) {
                    self.tone(cue, cx);
                }
            }
            Msg::Lane(msg) => {
                let events = self.tail.lane.as_mut().map(|lane| lane.update(msg)).unwrap_or_default();
                self.lane(events, cx);
            }
            Msg::Do(action) => self.act(action, cx),
            Msg::Close => {
                if let Some(close) = dialogs::open(&self.state) {
                    self.apply(&close, cx);
                }
            }
            Msg::Tab(id) => {
                self.tone("tab", cx);
                self.tail.rooms = false;
                self.apply(&Action::SetTab(id), cx);
            }
            Msg::TabKey(key) => {
                let (slots, _) = room::split(&self.state, self.media.bar);
                let at = slots.iter().position(|(id, _)| *id == self.state.tab).unwrap_or(0);
                let rtl = matches!(kit::words::language().split('-').next(), Some("ar" | "he" | "fa" | "ur"));
                let forward = (key == "ArrowRight") != rtl;
                let next = match key.as_str() {
                    "Home" => 0,
                    "End" => slots.len() - 1,
                    _ if forward => (at + 1) % slots.len(),
                    _ => (at + slots.len() - 1) % slots.len(),
                };
                if let Some(&(id, _)) = slots.get(next) {
                    self.tone("tab", cx);
                    self.apply(&Action::SetTab(id.into()), cx);
                    cx.focus(tab_selector(id));
                }
            }
            Msg::Rooms(open) => {
                if open {
                    self.tone("tab", cx);
                }
                self.tail.rooms = open;
            }
            Msg::GlobeDown => {
                if !self.tail.field.dragging() && self.state.bowl.remaining <= 0.0 {
                    self.tail.field.press();
                }
            }
            Msg::GlobeUp => {
                let at = cx.hands.at;
                if self.tail.field.release(&self.state, at)
                    && let Some(at) = at
                {
                    self.offer(at, cx);
                }
            }
            Msg::GlobeKey => {
                let size = self.tail.field.size;
                self.tail.field.strike(0, 0.0, -0.35, self.state.reduced_flourish);
                self.offer((size / 2.0, size * 0.42), cx);
            }
            Msg::Nudge(key) => {
                if self.state.bowl.remaining <= 0.0 {
                    self.tail.field.nudge(&key);
                }
            }
            Msg::Tilt => {
                self.tone("tick", cx);
                if self.tail.tilt.enabled {
                    self.tail.tilt.set(false, cx.clock);
                    self.consent = Some("0".into());
                    cx.store(tilt::CONSENT_KEY, "0");
                } else {
                    web::ask_orientation();
                }
            }
            Msg::Music(value) => {
                if let Ok(value) = value.parse::<f64>() {
                    self.apply(&Action::SetMusicVolume(value / 100.0), cx);
                }
            }
            Msg::Sfx(value) => {
                if let Ok(value) = value.parse::<f64>() {
                    self.apply(&Action::SetSfxVolume(value / 100.0), cx);
                }
            }
            Msg::Tick => self.tone("tick", cx),
            Msg::Reset => {
                self.tone("tick", cx);
                self.apply(&Action::Reset, cx);
                cx.forget(LOCAL_KEY);
                cx.forget(META_KEY);
                if self.identity.is_some() {
                    cx.tell("DELETE", ENDPOINT, None::<&()>);
                }
            }
            Msg::MainMenu => {
                self.tone("tick", cx);
                self.save_now(|_| Msg::Nothing, cx);
                let text = self.state.save_text(cx.clock);
                let left = crate::engine::val::parse(&text);
                self.tail = Tail::default();
                self.menu(left, cx);
            }
            Msg::SignIn => {
                self.tone("tick", cx);
                self.save_now(|_| Msg::Nothing, cx);
                cx.go("/login?callbackURL=/temple-of-joy");
            }
            Msg::SaveNow => {
                self.tone("tick", cx);
                self.save_now(Msg::SavedNow, cx);
                // A guest's account is nowhere to fail.
                if self.identity.is_none() {
                    self.tail.tools.status = Some(Told::Saved);
                }
            }
            Msg::SavedNow(ok) => self.tail.tools.status = Some(if ok { Told::Saved } else { Told::SaveFailed }),
            // The next heartbeat tries again at once.
            Msg::Written(false) => self.tail.server_at = 0.0,
            Msg::Copy => {
                self.tone("tick", cx);
                web::copy(&self.state.export_code(cx.clock));
            }
            Msg::Download => {
                self.tone("tick", cx);
                let ok = web::download("temple-of-joy-save.txt", &self.state.export_code(cx.clock));
                self.tail.tools.status = Some(if ok { Told::Downloaded } else { Told::DownloadFailed });
            }
            Msg::PickFile => {
                self.tone("tick", cx);
                web::click(".toj-save-file");
            }
            Msg::FileChosen(_) => web::read_file(".toj-save-file"),
            Msg::Paste => {
                self.tone("tick", cx);
                self.tail.tools.pasting = !self.tail.tools.pasting;
            }
            Msg::Pasted(text) => self.tail.tools.pasted = text,
            Msg::ImportPasted => {
                self.tone("tick", cx);
                let text = self.tail.tools.pasted.clone();
                if !text.trim().is_empty() && self.import(&text, cx) {
                    self.tail.tools.pasted.clear();
                    self.tail.tools.pasting = false;
                }
            }
            Msg::Away => self.flush(true, cx),
            Msg::Buzz(ms) => cx.vibrate(ms),
            Msg::Screen(media) => self.media = media,
            Msg::Written(true) | Msg::Nothing => {}
        }
        self.after(true, cx);
    }

    fn view(&self) -> Html {
        match &self.screen {
            Screen::Loading => gate::loading(Some(use_t(NS).s("entering-the-temple", "Opening the doors…"))),
            Screen::Conflict { local, cloud } => gate::conflict(local, cloud, self.now),
            Screen::Menu(menu) => menu.view(self.save.as_ref(), self.now),
            Screen::Game => self.game(),
        }
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        let name = key.key.as_str();
        match &self.screen {
            Screen::Menu(_) => {
                let at = match key.at.as_str() {
                    "menu-enter" => Some(Way::Enter),
                    "menu-quit" => Some(Way::Quit),
                    _ => None,
                };
                match name {
                    // Quit is a link, which Space does not press by itself.
                    " " if at == Some(Way::Quit) => Some(Msg::Quit),
                    "ArrowDown" | "ArrowRight" => Some(Msg::Point(if at.is_none() { Way::Enter } else { Way::Quit })),
                    "ArrowUp" | "ArrowLeft" | "Home" => Some(Msg::Point(Way::Enter)),
                    "End" | "Escape" => Some(Msg::Point(Way::Quit)),
                    _ => None,
                }
            }
            Screen::Game => {
                if let Some(lane) = &self.tail.lane {
                    return lane.key(key).map(Msg::Lane);
                }
                if key.dialog {
                    return (name == "Escape").then_some(if self.tail.rooms { Msg::Rooms(false) } else { Msg::Close });
                }
                match key.at.as_str() {
                    "tab" => {
                        matches!(name, "ArrowLeft" | "ArrowRight" | "Home" | "End").then(|| Msg::TabKey(name.into()))
                    }
                    "globe" => matches!(name, "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown")
                        .then(|| Msg::Nudge(name.into())),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn moving(&self) -> bool {
        match &self.screen {
            Screen::Menu(menu) => menu.counting(self.now),
            Screen::Game => true,
            _ => false,
        }
    }

    fn frame(&mut self, cx: &mut Cx<Msg>) {
        let now = cx.clock;
        self.now = now;
        if !matches!(self.screen, Screen::Game) {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.media = web::media();
        }
        // A tab that was hidden had no frames: the vigil carries it over before the tick, which counts a minute at most.
        self.apply(&Action::Wake, cx);
        self.apply(&Action::Tick, cx);
        if let Some(lane) = &mut self.tail.lane {
            let events = lane.frame(cx.now, &cx.hands);
            self.lane(events, cx);
        }
        let lean = self.tail.tilt.step(now);
        if self.tail.lane.is_none() {
            let held = cx.hands.at.filter(|_| cx.hands.down);
            self.tail.field.step(&self.state, now, held, lean);
        }
        if cx.hands.down || !cx.hands.keys.is_empty() {
            self.heard = true;
            (self.tail.active_at, self.tail.idle_saved) = (now, false);
        }
        if now >= self.tail.next_save {
            self.tail.next_save = now + f64::from(AUTOSAVE_INTERVAL_MS);
            self.flush(false, cx);
        }
        if !self.tail.idle_saved && now - self.tail.active_at >= f64::from(IDLE_SAVE_MS) {
            self.tail.idle_saved = true;
            self.flush(false, cx);
        }
        if !self.tail.bursts.is_empty() && now - self.tail.burst_since >= BURST_MS {
            self.tail.bursts.remove(0);
            self.tail.burst_since = now;
        }
        if let Some([alpha, beta, gamma, screen]) = web::turned() {
            self.tail.tilt.sample(alpha, beta, gamma, screen);
        }
        if web::granted() == Some(true) {
            self.consent = Some("1".into());
            cx.store(tilt::CONSENT_KEY, "1");
            self.tail.tilt.set(true, now);
            web::listen_orientation();
        }
        let mut redraw = now - self.tail.body_at >= BODY_MS;
        if let Some(ok) = web::copied() {
            self.tail.tools.status = Some(if ok { Told::Copied } else { Told::CopyRefused });
            redraw = true;
        }
        if let Some(given) = web::given() {
            match given {
                Given::Text(text) => {
                    self.import(&text, cx);
                }
                Given::TooBig => self.tail.tools.status = Some(Told::TooBig),
                Given::Unread => self.tail.tools.status = Some(Told::NotASave),
            }
            redraw = true;
        }
        // The bar folds while a list is read down (`useNavCompaction`).
        if self.media.stacked {
            let top = web::scroll_y();
            let moved = top - self.tail.scrolled;
            self.tail.scrolled = top;
            if top < 56.0 {
                self.tail.compact = false;
            } else if moved > 0.0 {
                self.tail.compact = true;
            } else if moved < -24.0 {
                self.tail.compact = false;
            }
        }
        self.after(redraw, cx);
        if self.tail.theme != self.state.theme {
            // Once the page stands.
            if web::rect(".toj-frame").is_some() {
                self.tail.theme.clone_from(&self.state.theme);
                web::theme_color(Some(&self.state.theme));
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        if !matches!(self.screen, Screen::Game) {
            return;
        }
        match &mut self.tail.lane {
            Some(lane) => lane.draw(on),
            None => self.tail.field.draw(&self.state, on),
        }
    }

    fn away(&self) -> Option<Msg> {
        matches!(self.screen, Screen::Game).then_some(Msg::Away)
    }
}
