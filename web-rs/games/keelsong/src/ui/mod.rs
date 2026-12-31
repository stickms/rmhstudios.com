//! Keelsong's screens. The page is drawn ten times a second at most while an expedition is on; the canvas under it by
//! `scene`.

pub mod scene;
pub mod sound;
mod words;

use gl::{Governor, Quality};
use kit::cx::{Cx, Key, Live, Start};
use kit::{Game, Html, T, act, html, use_t};
use serde::{Deserialize, Serialize};

use crate::engine::config::{POSE_HZ, TICK_HZ, Upgrade, buoy, diver};
use crate::engine::motion::{Body, Controls, Wings, fly, walk};
use crate::engine::sum::hypot;
use crate::engine::view::{Danger, MarkKind, Prompt, View};
use crate::engine::world::{Action, Diver, Event, Pose, Snapshot, Stands, What, World};
use scene::{Between, Exhibit, Mine, SAILS, Stage};
use sound::{Cue, Sound};

/// The picture runs so far behind the newest snapshot, so that jitter never shows.
const DELAY: f64 = 0.14;
/// Rows of the sea floor worked out in one frame while the page loads.
const ROWS: usize = 32;
const JOIN_MS: f64 = 9000.0;
const TOAST_MS: f64 = 5200.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Loading,
    Title,
    Guide,
    Play,
    Pause,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pad {
    Run,
    Sink,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Alone,
    Crew {
        hidden: bool,
    },
    ByCode,
    Name(String),
    Code(String),
    Show(Option<Exhibit>),
    Sound,
    Do(Action),
    Menu,
    Resume,
    Quit,
    Fold,
    Flip(Pad),
    #[serde(skip)]
    Said(u32),
    #[serde(skip)]
    Late(u32),
    #[serde(skip)]
    Heard(Live),
}

#[derive(Clone, Serialize)]
struct Join {
    code: String,
    name: String,
    hidden: bool,
}

#[derive(Deserialize)]
#[serde(default)]
#[derive(Default)]
struct Joined {
    ok: bool,
    id: String,
    code: String,
    snap: Option<Snapshot>,
    why: Option<String>,
}

/// Who holds the world.
enum Driver {
    /// This page. The title is drawn over a quiet one of its own.
    Own { world: Box<World>, debt: f64, title: bool },
    /// The hub. `id` is empty until it has seated this diver.
    Hub { id: String, code: String, ask: Join },
}

struct Toast {
    id: u32,
    text: String,
    tone: &'static str,
}

const ALONE: &str = "solo";

pub struct Keelsong {
    pub screen: Screen,
    /// No WebGL 2 here.
    failed: bool,
    bake: Option<scene::Bake>,
    pub stage: Option<Stage>,
    driver: Driver,
    buffer: Vec<Snapshot>,
    clock: f64,
    warp: f64,
    since_pose: f64,
    pub body: Body,
    controls: Controls,
    run: bool,
    sink: bool,
    view: Option<View>,
    view_at: f64,
    last: Option<f64>,
    toasts: Vec<Toast>,
    count: u32,
    exhibit: Exhibit,
    muted: bool,
    note: String,
    busy: bool,
    name: String,
    code: String,
    touch: bool,
    folded: bool,
    has_hub: bool,
    still: bool,
    governor: Governor,
    /// `?picture=high`: all of it, however slow. For comparing pictures on a machine without a card.
    fixed: bool,
    sound: Sound,
    #[cfg(target_arch = "wasm32")]
    renderer: gl::Renderer,
}

/// Of the page: whether it is used by finger, and whether the reader stopped its motion.
#[cfg(target_arch = "wasm32")]
fn page() -> (bool, bool) {
    let Some(window) = web_sys::window() else { return (false, false) };
    let coarse = window.match_media("(pointer: coarse)").ok().flatten().is_some_and(|query| query.matches());
    let root = window.document().and_then(|document| document.document_element());
    (coarse, root.and_then(|root| root.get_attribute("data-jelly-motion")).as_deref() == Some("still"))
}
#[cfg(not(target_arch = "wasm32"))]
fn page() -> (bool, bool) {
    (false, false)
}

impl Keelsong {
    fn t() -> T {
        use_t("c-keelsong")
    }

    /// Where the camera looks, as a heading.
    pub fn looks(&self) -> f64 {
        self.controls.yaw
    }

    fn alone(&self) -> bool {
        matches!(self.driver, Driver::Own { .. })
    }

    fn id(&self) -> &str {
        match &self.driver {
            Driver::Own { .. } => ALONE,
            Driver::Hub { id, .. } => id,
        }
    }

    fn me(&self) -> Option<&Diver> {
        self.buffer.last()?.divers.iter().find(|d| d.id == self.id())
    }

    /// A clean stage for another world.
    fn reset(&mut self) {
        self.buffer.clear();
        self.warp = -1.0;
        self.view = None;
        if let Some(stage) = &mut self.stage {
            stage.reset();
        }
    }

    fn title(&mut self) {
        self.reset();
        let mut world = Box::new(World::new(7));
        let quiet = world.snapshot();
        self.driver = Driver::Own { world, debt: 0.0, title: true };
        self.receive(quiet);
        self.body = Body::default();
    }

    fn enter(&mut self, cx: &mut Cx<Msg>) {
        self.screen = Screen::Play;
        self.busy = false;
        self.view = None;
        self.folded = self.touch;
        (self.run, self.sink) = (false, false);
        cx.focus("canvas");
    }

    fn say(&mut self, text: impl Into<String>, tone: &'static str, cx: &mut Cx<Msg>) {
        self.count += 1;
        self.toasts.push(Toast { id: self.count, text: text.into(), tone });
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
        cx.later(TOAST_MS, Msg::Said(self.count));
    }

    /// Sends the join, the first time and after each time the hub was away.
    fn ask(&mut self, cx: &mut Cx<Msg>) {
        if let Driver::Hub { code, ask, .. } = &self.driver {
            let code = if code.is_empty() { ask.code.clone() } else { code.clone() };
            cx.call("ks:join", &Join { code, ..ask.clone() });
        }
    }

    fn crew(&mut self, code: String, hidden: bool, cx: &mut Cx<Msg>) {
        if self.busy || !self.has_hub {
            return;
        }
        self.sound.start();
        self.busy = true;
        self.note.clear();
        self.reset();
        let ask = Join { code, name: self.name.trim().to_owned(), hidden };
        self.driver = Driver::Hub { id: String::new(), code: String::new(), ask };
        self.count += 1;
        cx.join("/socket/", Msg::Heard);
        cx.later(JOIN_MS, Msg::Late(self.count));
    }

    fn quit(&mut self) {
        self.toasts.clear();
        self.title();
        (self.screen, self.last) = (Screen::Title, None);
    }

    fn refuse(&mut self, why: &str, cx: &mut Cx<Msg>) {
        let t = Self::t();
        cx.leave();
        self.busy = false;
        self.title();
        self.note = match why {
            "missing" => t.s("err-missing", "No crew has that code. Check it and try again"),
            "full" => t.s("err-full", "That crew is full. Start another or join any open crew"),
            "gone" => t.s("err-gone", "That crew's world has closed. Start another or join any open crew"),
            "old" => t.s("link-old", "A new version is out. Reload to keep playing"),
            _ => t.s("err-offline", "The crew server did not answer. Try again, or play alone"),
        }
        .into();
    }

    fn hear(&mut self, what: Live, cx: &mut Cx<Msg>) {
        let Driver::Hub { id, code, .. } = &mut self.driver else { return };
        let seated = !id.is_empty();
        match what {
            Live::Connected { .. } => self.ask(cx),
            Live::Lost if seated => {
                self.say(Self::t().s("link-lost", "Connection lost. Reconnecting"), "bad", cx);
            }
            Live::Lost => {}
            Live::Event(name, data) => match name.as_str() {
                "ks:join" => {
                    let answer: Joined = kit::json::read(&data).unwrap_or_default();
                    let Some(snap) = answer.snap.filter(|_| answer.ok) else {
                        let why = answer.why.as_deref().unwrap_or("bad");
                        if !seated {
                            self.refuse(why, cx);
                        } else if why == "missing" {
                            // The hub began anew and the crew's world is not in it: nothing to wait for.
                            self.quit();
                            self.refuse("gone", cx);
                        } else {
                            self.say(Self::t().s("link-lost", "Connection lost. Reconnecting"), "bad", cx);
                        }
                        return;
                    };
                    (*id, *code) = (answer.id, answer.code);
                    self.hear_snapshot(snap, cx);
                    if !seated {
                        self.enter(cx);
                    }
                }
                "ks:snap" if seated => {
                    if let Some(snap) = kit::json::read(&data) {
                        self.hear_snapshot(snap, cx);
                    }
                }
                "protocol:outdated" => {
                    if seated {
                        self.say(Self::t().s("link-old", "A new version is out. Reload to keep playing"), "bad", cx);
                    } else {
                        self.refuse("old", cx);
                    }
                }
                _ => {}
            },
        }
    }

    fn hear_snapshot(&mut self, mut snap: Snapshot, cx: &mut Cx<Msg>) {
        let events = std::mem::take(&mut snap.events);
        let near = hypot(&[snap.keel.x - self.body.x, snap.keel.z - self.body.z]) / 120.0;
        self.receive(snap);
        for event in events {
            self.happened(&event, 1.0 / (1.0 + near * near), cx);
        }
    }

    fn receive(&mut self, snap: Snapshot) {
        let t = snap.t - DELAY;
        self.buffer.push(snap);
        if self.buffer.len() > 12 {
            self.buffer.remove(0);
        }
        if self.buffer.len() == 1 || (self.clock - t).abs() > 1.0 {
            self.clock = t;
        }
    }

    fn happened(&mut self, e: &Event, loud: f64, cx: &mut Cx<Msg>) {
        match e.e {
            What::Warn => self.sound.play(Cue::Warn(loud)),
            What::Breach => self.sound.play(Cue::Breach(loud)),
            What::Bank | What::Built | What::Dew => self.sound.play(Cue::Chime),
            What::Lantern => self.sound.play(Cue::Lantern),
            _ => {}
        }
        let mine = e.who.as_deref() == Some(self.id());
        if let Some((text, tone)) = words::event(Self::t(), e, mine, self.alone()) {
            self.say(text, tone, cx);
        }
    }

    fn read_hands(&mut self, cx: &Cx<Msg>, dt: f64) {
        let on = self.screen == Screen::Play;
        let hands = &cx.hands;
        let k = |code: &str| f64::from(u8::from(on && hands.holds(code)));
        let pad = |name: &str| on && hands.finger(name).is_some();
        let c = &mut self.controls;
        let turned = &hands.turned;
        if on {
            let (x, y) = match (turned.locked, turned.finger) {
                (true, _) => (0.0023, 0.0021),
                (_, true) => (0.0062, 0.0062),
                _ => (0.0045, 0.0045),
            };
            c.yaw -= turned.x * x;
            c.pitch -= turned.y * y;
        }
        // The camera turns from the keyboard too, so the whole game plays without a mouse.
        c.yaw -= (k("ArrowRight") - k("ArrowLeft")) * dt * 2.0;
        c.pitch = (c.pitch + (k("PageUp") - k("PageDown")) * dt * 1.2).clamp(-1.2, 0.95);
        let (x, y) = self.stick(cx);
        let c = &mut self.controls;
        c.fwd = (k("KeyW") + k("ArrowUp") - k("KeyS") - k("ArrowDown") - y).clamp(-1.0, 1.0);
        c.side = (k("KeyD") - k("KeyA") + x).clamp(-1.0, 1.0);
        c.run = k("ShiftLeft") + k("ShiftRight") > 0.0 || (on && self.run);
        c.sneak = k("KeyC") > 0.0 || pad("down") || (on && self.sink);
        c.up = k("Space") > 0.0 || pad("up");
        c.cut = k("KeyF") > 0.0 || pad("cut") || (on && turned.locked && turned.down);
    }

    /// The on-screen stick, right and down, 1 at most.
    fn stick(&self, cx: &Cx<Msg>) -> (f64, f64) {
        let Some(finger) = cx.hands.finger("stick").filter(|_| self.screen == Screen::Play) else { return (0.0, 0.0) };
        let (x, y) = (finger.at.0 / 46.0, finger.at.1 / 46.0);
        let n = hypot(&[x, y]).max(1.0);
        (x / n, y / n)
    }

    /// Moves this diver or moth, and tells the world where it is.
    fn control(&mut self, dt: f64, cx: &mut Cx<Msg>) {
        let Some(snap) = self.buffer.last() else { return };
        let Some(me) = snap.divers.iter().find(|d| d.id == self.id()) else { return };
        let body = &mut self.body;
        if me.warp != self.warp {
            let first = self.warp < 0.0;
            self.warp = me.warp;
            *body = Body { x: me.x, y: me.y, z: me.z, yaw: me.yaw, pitch: me.pitch, roll: me.roll, ..Body::default() };
            if first || me.st == Stands::Pilot {
                self.controls.yaw = me.yaw;
            }
        }
        let foot = me.st == Stands::Foot;
        match me.st {
            Stands::Foot => {
                let at = |b: (f64, f64)| hypot(&[b.0 - body.x, b.1 - body.z]) < diver::REACH;
                self.controls.cut &= me.salt < diver::SATCHEL && snap.blooms.iter().any(|b| at(b.at()));
                walk(body, &self.controls, dt);
            }
            Stands::Pilot => {
                let Some(m) = snap.moths.get(me.moth as usize) else { return };
                let storm_proof = snap.built.contains(&Upgrade::Wings);
                let inside = self.stage.as_ref().map_or(0.0, |stage| f64::from(stage.inside));
                let storm = if storm_proof { 0.0 } else { inside };
                fly(body, &self.controls, dt, &Wings { charge: m.charge, storm_proof, storm, loaded: m.hook });
            }
            Stands::Rider => {
                body.speed = 0.0;
                if let Some(m) = snap.moths.get(me.moth as usize) {
                    (body.x, body.y, body.z) = (m.x, m.y, m.z);
                }
                return;
            }
            Stands::Down => {
                body.speed = 0.0;
                return;
            }
        }
        self.since_pose += dt;
        if self.since_pose < 1.0 / POSE_HZ {
            return;
        }
        self.since_pose %= 1.0 / POSE_HZ;
        let Body { x, y, z, yaw, pitch, roll, .. } = *body;
        let pose = Pose { x, y, z, yaw, pitch, roll, cut: self.controls.cut && foot };
        match &mut self.driver {
            Driver::Own { world, .. } => {
                world.pose(ALONE, &pose);
            }
            Driver::Hub { .. } => cx.emit("ks:pose", &pose),
        }
    }

    fn step(&mut self, dt: f64, cx: &mut Cx<Msg>) {
        let mut news = None;
        if let Driver::Own { world, debt, title } = &mut self.driver {
            *debt = (*debt + dt).min(0.5);
            let tick = 1.0 / TICK_HZ;
            let mut stepped = false;
            while *debt >= tick {
                *debt -= tick;
                world.step(tick);
                stepped = true;
            }
            if stepped {
                let mut snap = world.snapshot();
                if *title {
                    snap.events.clear();
                }
                news = Some(snap);
            }
        }
        if let Some(snap) = news {
            self.hear_snapshot(snap, cx);
        }
        let Some(newest) = self.buffer.last().map(|s| s.t) else { return };
        // Eases toward the newest snapshot.
        self.clock += dt;
        self.clock += (newest - DELAY - self.clock) * (dt * 1.5).min(1.0);
        self.read_hands(cx, dt);
        self.control(dt, cx);
        let clock = self.clock;
        let i = (1..self.buffer.len()).rev().find(|i| self.buffer[i - 1].t < clock).unwrap_or(0);
        let (a, b) = (&self.buffer[i.saturating_sub(1)], &self.buffer[i]);
        let k = if b.t > a.t { ((clock - a.t) / (b.t - a.t)).clamp(0.0, 1.25) } else { 1.0 };
        let me = self.me().cloned();
        if let Some(stage) = &mut self.stage {
            let mine = Mine { body: self.body, controls: &self.controls };
            stage.draw(&Between { a, b, k }, me.as_ref(), &mine, dt as f32);
            self.sound.mix(&stage.mix, dt);
            for bell in &stage.bells {
                self.sound.play(Cue::Bell(*bell));
            }
        }
        if self.screen == Screen::Play && (self.view.is_none() || cx.now - self.view_at > 100.0) {
            self.view_at = cx.now;
            self.view = me.zip(self.buffer.last().cloned()).map(|(me, snap)| {
                let noise = View::loudness(&snap, &me, &self.body);
                View { snap, me, body: self.body, yaw: self.controls.yaw, noise }
            });
        }
    }

    /// The device is too slow for this picture: fewer pixels, and then less in it.
    fn watch(&mut self, now: f64) {
        if !self.fixed && self.governor.tick(now) {
            #[cfg(target_arch = "wasm32")]
            {
                self.renderer.quality = self.quality();
            }
            if let Some(stage) = &mut self.stage {
                stage.give_way();
            }
        }
    }

    /// Two pictures, as the React page has them: all of it, or no bloom and smaller shadows. Shadows stay in both.
    fn quality(&self) -> Quality {
        let now = self.governor.quality();
        Quality { shadows: true, shadow_size: if now.post { 2048 } else { 1024 }, samples: 4, ..now }
    }
}

impl Game for Keelsong {
    const ID: &'static str = "keelsong";
    const NAME: &'static str = "Keelsong";
    const CANVAS: bool = true;
    type Msg = Msg;

    fn cover() -> Html {
        html! {
            main {
                div class="ks" {
                    canvas data-canvas="" data-jelly-zone="playfield" tabindex="-1" {}
                    div class="ks-title" { h1 { "Keelsong" } }
                }
            }
        }
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let (touch, still) = page();
        let fixed = start.query("picture") == Some("high");
        #[cfg(target_arch = "wasm32")]
        let governor = if fixed { Governor::new(Quality::HIGH) } else { Governor::for_device() };
        #[cfg(not(target_arch = "wasm32"))]
        let governor = Governor::new(Quality::HIGH);
        let mut this = Self {
            screen: Screen::Loading,
            failed: false,
            bake: Some(scene::Bake::new()),
            stage: None,
            driver: Driver::Own { world: Box::new(World::new(7)), debt: 0.0, title: true },
            buffer: Vec::new(),
            clock: 0.0,
            warp: -1.0,
            since_pose: 0.0,
            body: Body::default(),
            controls: Controls { yaw: 0.9, pitch: -0.1, ..Controls::default() },
            run: false,
            sink: false,
            view: None,
            view_at: 0.0,
            last: None,
            toasts: Vec::new(),
            count: (cx.random() * 1e6) as u32,
            exhibit: Exhibit::Keelback,
            muted: false,
            note: String::new(),
            busy: false,
            name: String::new(),
            code: String::new(),
            touch,
            folded: touch,
            has_hub: start.has_hub(),
            still,
            governor,
            fixed,
            #[allow(clippy::default_constructed_unit_structs, reason = "it has fields in a browser")]
            sound: Sound::default(),
            #[cfg(target_arch = "wasm32")]
            renderer: gl::Renderer::new(Quality::HIGH),
        };
        #[cfg(target_arch = "wasm32")]
        {
            this.renderer.quality = this.quality();
        }
        this.title();
        this
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Alone if self.screen == Screen::Title && !self.busy => {
                self.sound.start();
                self.reset();
                let name = self.name.trim();
                let name = if name.is_empty() { Self::t().s("diver", "Diver") } else { name };
                let mut world = Box::new(World::new((cx.random() * 1e9) as u32));
                world.join(ALONE, name);
                let first = world.snapshot();
                self.driver = Driver::Own { world, debt: 0.0, title: false };
                self.hear_snapshot(first, cx);
                self.enter(cx);
            }
            Msg::Crew { hidden } if self.screen == Screen::Title => self.crew(String::new(), hidden, cx),
            Msg::ByCode if self.screen == Screen::Title => {
                let code = self.code.trim().to_owned();
                if !code.is_empty() {
                    self.crew(code, false, cx);
                }
            }
            Msg::Name(name) => self.name = name,
            Msg::Code(code) => self.code = code.to_ascii_uppercase(),
            Msg::Show(which) if matches!(self.screen, Screen::Title | Screen::Guide) => {
                self.screen = if which.is_some() { Screen::Guide } else { Screen::Title };
                self.exhibit = which.unwrap_or(self.exhibit);
                if let Some(stage) = &mut self.stage {
                    stage.exhibit = which;
                }
            }
            Msg::Sound => {
                self.sound.start();
                self.muted = !self.muted;
                self.sound.mute(self.muted);
            }
            Msg::Do(action) if self.screen == Screen::Play => match &mut self.driver {
                Driver::Own { world, .. } => world.act(ALONE, action),
                Driver::Hub { .. } => cx.emit("ks:act", &action.wire()),
            },
            Msg::Menu if self.screen == Screen::Play => {
                self.screen = Screen::Pause;
                (self.run, self.sink) = (false, false);
            }
            Msg::Resume if self.screen == Screen::Pause => {
                self.screen = Screen::Play;
                self.last = None;
                self.governor.rest();
                cx.focus("canvas");
            }
            Msg::Quit if self.screen == Screen::Pause => {
                if !self.alone() {
                    cx.emit("ks:leave", &());
                    cx.leave();
                }
                self.quit();
            }
            Msg::Fold => self.folded = !self.folded,
            Msg::Flip(Pad::Run) => self.run = !self.run,
            Msg::Flip(Pad::Sink) => self.sink = !self.sink,
            Msg::Said(id) => self.toasts.retain(|toast| toast.id != id),
            Msg::Late(id) => {
                if self.busy && self.count == id {
                    self.refuse("offline", cx);
                }
            }
            Msg::Heard(what) => self.hear(what, cx),
            _ => {}
        }
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        if self.screen != Screen::Play || key.repeat || key.dialog {
            return None;
        }
        Some(match key.code.as_str() {
            "KeyE" => Msg::Do(Action::Use),
            "KeyG" => Msg::Do(Action::Hook),
            "KeyB" => Msg::Do(Action::Buoy),
            "Digit1" => Msg::Do(Action::Buy(Upgrade::Cutter)),
            "Digit2" => Msg::Do(Action::Buy(Upgrade::Flask)),
            "Digit3" => Msg::Do(Action::Buy(Upgrade::Wings)),
            "Digit4" => Msg::Do(Action::BuyBuoy),
            "Escape" => Msg::Menu,
            _ => return None,
        })
    }

    fn moving(&self) -> bool {
        !self.failed && !(self.screen == Screen::Pause && self.alone())
    }

    fn frame(&mut self, cx: &mut Cx<Msg>) {
        let quality = self.quality();
        if let Some(bake) = &mut self.bake {
            for _ in 0..ROWS {
                if bake.done() < 1.0 {
                    bake.row();
                }
            }
            if bake.done() >= 1.0 {
                self.stage = Some(Stage::new(bake, quality, self.still, (cx.random() * 2e9) as i32));
                self.bake = None;
                self.screen = Screen::Title;
            }
            return;
        }
        let dt = self.last.map_or(0.016, |last| ((cx.now - last) / 1000.0).clamp(0.0, 0.1));
        self.last = Some(cx.now);
        self.watch(cx.now);
        match &mut self.stage {
            Some(stage) if stage.exhibit.is_some() => {
                if let Some(id) = stage.exhibit {
                    stage.show(dt as f32, id);
                }
            }
            _ => self.step(dt, cx),
        }
    }

    fn away(&self) -> Option<Msg> {
        // A crew's world runs on without this player, so only one who is alone stops when the page is hidden.
        (self.screen == Screen::Play && self.alone()).then_some(Msg::Menu)
    }

    fn playing(&self) -> bool {
        self.screen == Screen::Play
    }

    fn sharpness(&self) -> f64 {
        let now = self.governor.quality();
        // Without bloom the edges are the canvas's own, and one pixel for one is what the React page has.
        if now.post { now.scale.min(1.5) } else { now.scale.min(1.0) }
    }

    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        let Some(stage) = &mut self.stage else { return };
        stage.aspect = (on.width / on.height) as f32;
        stage.pixels = on.element.height() as f32;
        self.renderer.draw(on, &mut stage.scene, &stage.frame);
        self.failed = self.renderer.missing();
    }

    fn view(&self) -> Html {
        let t = Self::t();
        let playing = self.screen == Screen::Play && !self.failed;
        html! {
            main {
                div class="ks" data-touch[self.touch] {
                    canvas data-canvas="" data-look=[playing.then_some("")] data-jelly-zone="playfield" tabindex="-1"
                        aria-label=(t.s("canvas", "The dry sea floor")) {}
                    @if self.failed {
                        div class="ks-title" role="alert" {
                            h1 { "Keelsong" }
                            p { (t.s("no-gl", "This browser could not start 3D graphics. Turn on hardware acceleration, or open the page in another browser.")) }
                        }
                    } @else {
                        @match self.screen {
                            Screen::Loading => {
                                div class="ks-title" role="status" {
                                    h1 { "Keelsong" }
                                    @let percent = self.bake.as_ref().map_or(100, |bake| kit::js::round(bake.done() * 100.0));
                                    p class="ks-num" { (t.with("raising", "Raising the dunes, {{percent}}%", &[("percent", &percent)])) }
                                }
                            }
                            Screen::Title => (self.title_view(t)),
                            Screen::Guide => (self.guide_view(t)),
                            Screen::Play => {
                                @if let Some(view) = &self.view { (self.hud(t, view)) }
                                div class="ks-toasts" role="status" aria-live="polite" {
                                    @for toast in &self.toasts {
                                        div class="ks-panel" data-key=(toast.id) data-tone=(toast.tone) { (toast.text) }
                                    }
                                }
                            }
                            Screen::Pause => (self.pause_view(t)),
                        }
                    }
                }
            }
        }
    }
}

impl Keelsong {
    fn sound_button(&self, t: T) -> Html {
        html! {
            button type="button" class="ks-btn" aria-pressed=(!self.muted) data-do=(act(&Msg::Sound)) {
                (if self.muted { t.s("sound-off", "Sound off") } else { t.s("sound-on", "Sound on") })
            }
        }
    }

    fn title_view(&self, t: T) -> Html {
        let (name, code) = (t.s("name", "Your name"), t.s("code", "Crew code"));
        html! {
            div class="ks-title" {
                h1 { "Keelsong" }
                p { (t.s("pitch", "The sea dried up and left its salt singing. Cut it, haul it home, and be off the sand before the keelback hears you.")) }
                div class="ks-row" {
                    button type="button" class="ks-btn" data-main="" data-do=(act(&Msg::Alone)) { (t.s("play-alone", "Play alone")) }
                    @if self.has_hub {
                        button type="button" class="ks-btn" disabled[self.busy] data-do=(act(&Msg::Crew { hidden: false })) {
                            (if self.busy { t.s("joining", "Joining") } else { t.s("join-open", "Join open crew") })
                        }
                        button type="button" class="ks-btn" disabled[self.busy] data-do=(act(&Msg::Crew { hidden: true })) {
                            (t.s("start-private", "Start private crew"))
                        }
                    }
                    button type="button" class="ks-btn" data-do=(act(&Msg::Show(Some(Exhibit::Keelback)))) { (t.s("guide", "Field guide")) }
                    (self.sound_button(t))
                    a class="ks-btn" href="/games" { (use_t("shared").s("back-to-games", "Back to games")) }
                }
                @if self.has_hub {
                    form class="ks-row" data-submit=(act(&Msg::ByCode)) {
                        input id="ks-name" class="ks-field" value=(self.name) maxlength="24" autocomplete="off"
                            data-input=(act(&Msg::Name("$value".into()))) aria-label=(name) placeholder=(name);
                        input id="ks-code" class="ks-field" value=(self.code) maxlength="8" autocapitalize="characters" autocomplete="off"
                            data-input=(act(&Msg::Code("$value".into()))) aria-label=(code) placeholder=(code);
                        button type="submit" class="ks-btn" disabled[self.busy || self.code.trim().is_empty()] {
                            (t.s("join-code", "Join by code"))
                        }
                    }
                }
                div class="ks-note" role="status" { (self.note) }
            }
        }
    }

    fn guide_view(&self, t: T) -> Html {
        let (name, text) = words::exhibit(t, self.exhibit);
        html! {
            div class="ks-guide" {
                h2 { (name) }
                p { (text) }
                div class="ks-row" {
                    @for one in Exhibit::ALL {
                        button type="button" class="ks-btn" aria-pressed=(one == self.exhibit) data-do=(act(&Msg::Show(Some(one)))) {
                            (words::exhibit(t, one).0)
                        }
                    }
                    button type="button" class="ks-btn" data-main="" data-do=(act(&Msg::Show(None))) { (t.s("back", "Back")) }
                }
            }
        }
    }

    fn pause_view(&self, t: T) -> Html {
        let paused = t.s("paused", "Paused");
        html! {
            div class="ks-pause" role="dialog" aria-modal="true" aria-label=(paused) {
                h2 { (paused) }
                dl {
                    @for (key, what) in words::keys(t) {
                        div style="display:contents" { dt { kbd { (key) } } dd { (what) } }
                    }
                }
                div class="ks-row" {
                    button type="button" class="ks-btn" data-main="" data-do=(act(&Msg::Resume)) { (t.s("resume", "Resume")) }
                    (self.sound_button(t))
                    button type="button" class="ks-btn" data-do=(act(&Msg::Quit)) { (t.s("leave", "Leave expedition")) }
                }
            }
        }
    }

    fn hud(&self, t: T, view: &View) -> Html {
        let (snap, me) = (&view.snap, &view.me);
        let (mood, prompt) = (view.danger(), view.prompt());
        let flying = me.st == Stands::Pilot;
        let water = if snap.built.contains(&Upgrade::Flask) { diver::WATER * 1.6 } else { diver::WATER };
        // The song line: one drawn wave whose height is how loud this diver is.
        let amp = 1.0 + view.noise * 11.0;
        let mut wave = String::from("M0 13");
        for x in (2..=192).step_by(2) {
            let x = f64::from(x);
            let y = (x * 0.27 + snap.t * 9.0).sin() * (x * 0.0164 * std::f64::consts::PI * 0.32 * 3.14).sin() * amp;
            wave += &["L", &kit::js::short(x), " ", &kit::js::short(((13.0 + y) * 10.0).round() / 10.0)].concat();
        }
        let mates: Vec<_> = snap.divers.iter().filter(|d| d.id != me.id).collect();
        let whole = |n: f64| n.ceil().max(0.0) as i64;
        let charge = snap.moths.get(me.moth as usize).map_or(0.0, |m| m.charge);
        let code = if let Driver::Hub { code, .. } = &self.driver { code } else { "" };
        html! {
            div class="ks-hud" {
                div class="ks-compass ks-panel" {
                    @for mark in view.compass() {
                        @let ink = mark.c.map_or_else(|| mark_color(mark.kind).to_owned(), sail);
                        div class="ks-mark ks-num" data-key=(mark.key) style={ "left:" (kit::js::short(50.0 + mark.at * 45.0)) "%" } {
                            svg viewBox="0 0 24 24" fill=(ink) fill-rule="evenodd" role="img" aria-label=(words::mark(t, mark.kind)) {
                                path d=(mark_shape(mark.kind)) {}
                            }
                            (mark.metres)
                        }
                    }
                }
                div class="ks-corner" {
                    button type="button" class="ks-btn" data-do=(act(&Msg::Menu)) { (t.s("menu", "Menu")) }
                }
                @if me.st != Stands::Down && !flying { div class="ks-aim" {} }
                div class="ks-vitals ks-panel" {
                    (bar(t.s("health", "Health"), &whole(me.hp).to_string(), me.hp / diver::HEALTH, "var(--ks-coral)"))
                    (bar(t.s("water", "Water"), &whole(me.water).to_string(), me.water / water, "var(--ks-water)"))
                    @if flying {
                        (bar(t.s("charge", "Wing charge"), &whole(charge).to_string(), charge / 100.0, "var(--ks-gold)"))
                    } @else {
                        @let salt = format!("{} / {}", me.salt.floor() as i64, diver::SATCHEL as i64);
                        (bar(t.s("salt", "Salt"), &salt, me.salt / diver::SATCHEL, "var(--ks-salt)"))
                    }
                    @if !self.touch {
                        span style="font-size:14px" { (t.count("buoys", "Bell buoys: {{count}}", "Bell buoys: {{count}}", me.buoys as i64)) }
                    }
                }
                div class="ks-crew ks-panel" {
                    (t.s("lantern", "Lantern fuel"))
                    strong class="ks-num" { (snap.total as i64) " / 400" }
                    span class="ks-num" { (t.count("spend", "{{count}} salt to spend", "{{count}} salt to spend", snap.bank as i64)) }
                    @if !code.is_empty() {
                        div style="margin-top:6px" { (t.s("crew-code", "Crew code")) " " b { (code) } }
                    }
                    @if !mates.is_empty() {
                        ul {
                            @for mate in mates {
                                li data-key=(mate.id) {
                                    i style={ "background:" (sail(mate.c)) } {}
                                    (mate.name)
                                    span {
                                        (match mate.st {
                                            Stands::Down => t.s("s-down", "Down"),
                                            Stands::Foot => t.s("s-foot", "On foot"),
                                            _ => t.s("s-fly", "Flying"),
                                        })
                                    }
                                }
                            }
                        }
                    }
                }
                div class="ks-song ks-panel" data-danger=(mood.word()) {
                    svg viewBox="0 0 192 26" preserveAspectRatio="none" aria-hidden="true" {
                        path d=(wave) fill="none" stroke=(if mood == Danger::Calm { "var(--ks-salt)" } else { "var(--ks-coral)" }) stroke-width="2" {}
                    }
                    (words::danger(t, mood))
                }
                @if me.st == Stands::Down {
                    div class="ks-under" {
                        (t.s("down", "Lost to the sand"))
                        small class="ks-num" {
                            (t.count("respawn", "Back at the outpost in {{count}}", "Back at the outpost in {{count}}", whole(me.wait).max(1)))
                        }
                    }
                } @else if mood == Danger::Under {
                    div class="ks-under" {
                        (if flying { t.s("climb", "Climb") } else { t.s("run", "Run") })
                        small { (t.s("under-text", "The ground is opening")) }
                    }
                }
                @if let Some(prompt) = prompt.filter(|_| mood != Danger::Under) {
                    (prompt_view(t, prompt))
                }
                @if view.can_shop() { (self.shop(t, view)) }
                @if self.touch { (self.pads(t, flying)) }
            }
        }
    }

    /// On a phone the list would cover the view, so it opens from its heading.
    fn shop(&self, t: T, view: &View) -> Html {
        let open = !self.touch || !self.folded;
        let title = t.s("workshop", "Workshop");
        let snap = &view.snap;
        html! {
            div class="ks-shop ks-panel" data-open=[open.then_some("true")] {
                @if self.touch {
                    button type="button" class="ks-fold" aria-expanded=(open) data-do=(act(&Msg::Fold)) { (title) }
                } @else {
                    h3 { (title) }
                }
                @if open {
                    @for (i, id) in Upgrade::ALL.into_iter().enumerate() {
                        @let done = snap.built.contains(&id);
                        @let (name, about) = words::upgrade(t, id);
                        button type="button" disabled[done || snap.bank < id.cost()] data-do=(act(&Msg::Do(Action::Buy(id)))) {
                            kbd { (i + 1) }
                            span { b { (name) } small { (about) } }
                            span class="ks-num" {
                                @if done { (t.s("built-label", "Built")) } @else { (id.cost() as i64) }
                            }
                        }
                    }
                    button type="button" disabled[view.buoy_full() || snap.bank < buoy::COST] data-do=(act(&Msg::Do(Action::BuyBuoy))) {
                        kbd { "4" }
                        span { b { (t.s("u-buoy", "Bell buoy")) } small { (t.s("u-buoy-text", "Draws the keelback away")) } }
                        span class="ks-num" { (buoy::COST as i64) }
                    }
                }
            }
        }
    }

    fn pads(&self, t: T, flying: bool) -> Html {
        html! {
            div class="ks-stick" data-touch="stick" { i {} }
            div class="ks-pads" {
                button type="button" data-do=(act(&Msg::Do(Action::Buoy))) { (t.s("t-buoy", "Buoy")) }
                button type="button" disabled[!flying] data-do=(act(&Msg::Do(Action::Hook))) { (t.s("t-hook", "Hook")) }
                button type="button" data-do=(act(&Msg::Do(Action::Use))) { (t.s("t-use", "Use")) }
                button type="button" data-on=(self.run) aria-pressed=(self.run) data-do=(act(&Msg::Flip(Pad::Run))) {
                    (if flying { t.s("t-fast", "Fast") } else { t.s("t-run", "Run") })
                }
                @if flying {
                    button type="button" data-key="down" data-touch="down" { (t.s("t-sink", "Sink")) }
                } @else {
                    button type="button" data-key="cut" data-touch="cut" { (t.s("t-cut", "Cut")) }
                }
                button type="button" data-touch="up" { (if flying { t.s("t-climb", "Climb") } else { t.s("t-jump", "Jump") }) }
            }
        }
    }
}

fn sail(c: f64) -> String {
    format!("#{:06x}", SAILS[c as usize % SAILS.len()])
}

fn bar(label: &str, value: &str, k: f64, color: &str) -> Html {
    html! {
        div class="ks-bar" {
            span { (label) }
            span class="ks-num" { (value) }
            i { b style={ "width:" (kit::js::short(k.clamp(0.0, 1.0) * 100.0)) "%;background:" (color) } {} }
        }
    }
}

fn prompt_view(t: T, prompt: Prompt) -> Html {
    let (key, text) = words::prompt(t, prompt);
    html! {
        div class="ks-prompt ks-panel" {
            @if !key.is_empty() { kbd { (key) } }
            (text)
        }
    }
}

fn mark_shape(kind: MarkKind) -> &'static str {
    match kind {
        MarkKind::Home => "M12 2 20 9v13H4V9Z M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6Z",
        MarkKind::Bloom => "M12 1 16 9v13H8V9Z",
        MarkKind::Keel => "M2 20C7 18 8 9 6 3c8 3 13 9 16 17Z",
        MarkKind::Rake => "M2 7h20v6H2Z M4 15h2v7H4Z M11 15h2v7h-2Z M18 15h2v7h-2Z",
        MarkKind::Moth => "M12 9C9 2 2 3 1 8c0 6 6 7 9 6l2 8 2-8c3 1 9 0 9-6-1-5-8-6-11 1Z",
        MarkKind::Mate => "M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20Z",
    }
}

fn mark_color(kind: MarkKind) -> &'static str {
    match kind {
        MarkKind::Home => "var(--ks-gold)",
        MarkKind::Bloom => "var(--ks-salt)",
        MarkKind::Keel => "var(--ks-coral)",
        _ => "var(--ks-ink)",
    }
}
