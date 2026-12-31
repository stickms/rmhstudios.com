//! The screens (`NightrailGame.tsx`, `NightrailUI.tsx`, `NightrailHud.tsx`, the touch pad, photo mode): the state, what
//! happens to it, and the loop that rides a run.

mod hud;
pub mod pads;
mod photo;
pub mod scene;
mod screens;
pub mod sfx;
#[cfg(target_arch = "wasm32")]
mod web;

use std::cell::RefCell;
use std::rc::Rc;

use kit::cx::User;
use kit::json;
use kit::{Answer, Cx, Game, Html, Key, Start, T, html, use_t};
use serde::{Deserialize, Serialize};

use crate::engine::assist::{self, Flags, Profile};
use crate::engine::game::{Input, Phase, Run, Stats, create};
use crate::engine::save::{self, Row, Unlocks};
use crate::engine::tables::Direction;
use crate::engine::{FIXED_STEP, MAX_STEPS_PER_FRAME, level};

pub use pads::{Hold, Pads};
pub use photo::{Camera, Photo};

const BOARD: &str = "/api/games/nightrail/leaderboard?limit=10";
const SCORE: &str = "/api/games/nightrail/score";
const ASSIST_RUN: &str = "/api/games/nightrail/assist-run";
const ASSISTS: &str = "/api/settings/game-assists";
const TRICKS_URL: &str = "/api/nightrail/tricks";
const MOMENTS: &str = "/api/moments";

/// The keys that throw a trick: the straight four on the arrows, the diagonals on 1 to 4.
const TRICK_KEYS: [(&str, Direction); 8] = [
    ("ArrowUp", Direction::Up),
    ("ArrowDown", Direction::Down),
    ("ArrowLeft", Direction::Left),
    ("ArrowRight", Direction::Right),
    ("Digit1", Direction::UpLeft),
    ("Digit2", Direction::UpRight),
    ("Digit3", Direction::DownLeft),
    ("Digit4", Direction::DownRight),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Screen {
    Menu,
    LevelSelect,
    Tricktionary,
    Playing,
    Crashed,
    RunComplete,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Show(Screen),
    Start(u8),
    Restart,
    /// A tap on the scene.
    Resume,
    /// Escape, which goes both ways.
    Pause,
    Login,
    Reload,
    PhotoOpen,
    PhotoClose,
    PhotoReset,
    PhotoCam(u8, String),
    PhotoLook(u8),
    PhotoTake,
    PhotoAgain,
    PhotoShare,
    EnterTrick,
    DismissMoment,
    ShareOpen,
    ShareClose,
    ShareCopy,
    ShareFeed,
    ShareNative,
    /// The tab was left.
    #[serde(skip)]
    Away,
    #[serde(skip)]
    Profile(u32, u8, Answer),
    #[serde(skip)]
    Assists(Answer),
    #[serde(skip)]
    Board(Answer),
    #[serde(skip)]
    Scored(u32, Answer),
    #[serde(skip)]
    Entered(u32, Answer),
    /// The account's copy, and whether a line just opened waits to be written over it.
    #[serde(skip)]
    CloudRead(bool, Answer),
    #[serde(skip)]
    CloudWritten(bool, Answer),
    #[serde(skip)]
    Created(Answer),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub rank: f64,
    pub username: String,
    pub score: f64,
}

#[derive(Deserialize)]
struct Board {
    #[serde(default)]
    entries: Vec<Entry>,
}

/// What a score set: a first score or a personal best.
#[derive(Clone, Deserialize)]
pub struct Moment {
    pub kind: String,
    pub score: f64,
    #[serde(default)]
    pub previous: Option<f64>,
    #[serde(default)]
    pub rank: Option<f64>,
}

#[derive(Default)]
pub struct Verdict {
    pub submitted: bool,
    pub ranked: Option<bool>,
    pub moment: Option<Moment>,
    /// The moment's card was closed.
    pub dismissed: bool,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Trick {
    #[default]
    Idle,
    Busy,
    Done,
}

/// The sheet that shares a personal best.
#[derive(Default)]
pub struct Share {
    pub id: String,
    pub url: Option<String>,
    pub failed: Option<&'static str>,
    pub copied: bool,
}

/// What waits for the browser's side of the page (`web.rs`), which is called right after a press.
#[derive(Default)]
pub struct Wants {
    /// The press that starts a run lets the sound run.
    pub sound: bool,
    pub copy: Option<String>,
    pub share: Option<String>,
    pub photo: bool,
    pub share_photo: bool,
}

pub struct Nightrail {
    pub user: Option<User>,
    pub run: Run,
    pub screen: Screen,
    pub stats: Option<Stats>,
    pub unlocked: Unlocks,
    /// The account's row, as far as it is known.
    pub row: Row,
    /// Another device wrote since: nothing is sent until it is read again.
    stale: bool,
    /// A write is under way; another waits for its answer.
    writing: bool,
    queued: Option<bool>,
    /// This device holds a copy of its own for this reader.
    kept: bool,
    pub pads: Rc<RefCell<Pads>>,
    pub wants: Wants,
    pub flags: Flags,
    starting: bool,
    pub assists_on: bool,
    /// Which run: an answer about an earlier one is dropped.
    number: u32,
    board: Vec<Entry>,
    pub verdict: Verdict,
    pub trick: Trick,
    note: Option<&'static str>,
    pub share: Option<Share>,
    pub photo: Option<Photo>,
    pub no_gl: bool,
    lost: bool,
    /// `?picture=high`: the whole picture whatever the device keeps up with, to look at it and compare.
    pub fixed: bool,
    /// The last frame's clock, and the time the rules have not been given yet.
    last: Option<f64>,
    pub pending: f64,
    flick: Option<Direction>,
    held_key: Option<(&'static str, Direction)>,
    pad_stick: Option<Direction>,
    keys: Vec<String>,
    sfx: sfx::Last,
    #[cfg(target_arch = "wasm32")]
    web: web::Web,
}

impl Nightrail {
    fn words() -> T {
        use_t("c-nightrail")
    }

    fn signed_in(&self) -> bool {
        self.user.is_some()
    }

    fn identity(&self) -> Option<&str> {
        self.user.as_ref().map(|user| user.id.as_str()).filter(|id| !id.is_empty())
    }

    // ── The save ────────────────────────────────────────────────────────────────────────────────────────────────

    fn keep(&mut self, cx: &mut Cx<Msg>) {
        self.kept = true;
        cx.store(save::KEY, &self.unlocked.written());
        cx.store(save::META_KEY, &save::meta(self.identity(), cx.clock));
    }

    fn read_account(&mut self, merge_after: bool, cx: &mut Cx<Msg>) {
        if self.identity().is_some() {
            cx.get(save::ENDPOINT, move |answer| Msg::CloudRead(merge_after, answer));
        }
    }

    /// Writes the lines to the account, if it is still the row this device saw. `again`: when it is not, the account is
    /// read, folded in and written once more.
    fn write_account(&mut self, again: bool, cx: &mut Cx<Msg>) {
        if self.identity().is_none() {
            return;
        }
        if self.writing {
            self.queued = Some(again || self.queued == Some(true));
            return;
        }
        if self.stale {
            if again {
                self.read_account(true, cx);
            }
            return;
        }
        let Some(body) = save::write_body(self.unlocked, &self.row) else { return };
        self.writing = true;
        cx.send("POST", save::ENDPOINT, Some(&body), move |answer| Msg::CloudWritten(again, answer));
    }

    /// Both copies, folded into one (`resolve`): lines are never closed, so there is nothing to ask.
    fn cloud_read(&mut self, merge_after: bool, answer: &Answer, cx: &mut Cx<Msg>) {
        // Nobody answered: what was known of the row stands. A refusal leaves it unknown, and nothing is written.
        if answer.status == 0 {
            return;
        }
        let (row, cloud) = save::read_cloud(answer.ok(), &answer.text);
        self.row = row;
        if !answer.ok() {
            return;
        }
        self.stale = false;
        if cloud.is_none() && !self.kept && !merge_after {
            return;
        }
        // Anything opened while the account was read stays opened.
        let merged = cloud.map_or(self.unlocked, |cloud| cloud.union(self.unlocked));
        if merged != self.unlocked || !self.kept {
            self.unlocked = merged;
            self.keep(cx);
        }
        // The account is caught up when this device holds more.
        if cloud != Some(merged) {
            self.write_account(false, cx);
        }
    }

    fn cloud_written(&mut self, again: bool, answer: &Answer, cx: &mut Cx<Msg>) {
        self.writing = false;
        if answer.status == 409 {
            self.stale = true;
            self.queued = None;
            if again {
                self.read_account(true, cx);
            }
            return;
        }
        if answer.ok() {
            self.row = save::written_row(&answer.text);
        }
        if let Some(again) = self.queued.take() {
            self.write_account(again, cx);
        }
    }

    // ── A run ───────────────────────────────────────────────────────────────────────────────────────────────────

    fn start(&mut self, id: u8, cx: &mut Cx<Msg>) {
        let from_menu = matches!(self.screen, Screen::LevelSelect | Screen::Crashed | Screen::RunComplete);
        if !from_menu || !self.signed_in() || !self.unlocked.has(id) || self.starting {
            return;
        }
        // Said within the press, so that sound is allowed.
        cx.play(vec![sfx::silence()]);
        self.wants.sound = true;
        self.starting = true;
        self.number += 1;
        let number = self.number;
        cx.send("POST", ASSIST_RUN, None::<&()>, move |answer| Msg::Profile(number, id, answer));
    }

    fn begin(&mut self, id: u8, flags: Flags, cx: &mut Cx<Msg>) {
        let Some(level) = level(id) else { return };
        self.run = create(level, 1);
        self.run.assist = flags;
        self.flags = flags;
        self.screen = Screen::Playing;
        self.stats = None;
        self.verdict = Verdict::default();
        self.trick = Trick::Idle;
        self.note = None;
        self.share = None;
        self.photo = None;
        self.pads.borrow_mut().clear();
        (self.flick, self.held_key, self.pad_stick) = (None, None, None);
        self.keys.clone_from(&cx.hands.keys);
        (self.last, self.pending) = (Some(cx.now), 0.0);
    }

    fn open_photo(&mut self) {
        let riding = matches!(self.run.phase, Phase::Playing | Phase::Paused);
        if self.screen != Screen::Playing || !riding || self.photo.is_some() {
            return;
        }
        self.run.pause();
        self.pads.borrow_mut().clear();
        self.photo = Some(Photo::default());
    }

    fn finish(&mut self, cx: &mut Cx<Msg>) {
        let stats = self.run.stats.clone();
        let complete = self.run.phase == Phase::RunComplete;
        self.screen = if complete { Screen::RunComplete } else { Screen::Crashed };
        self.photo = None;
        self.pads.borrow_mut().clear();
        // Getting the cargo there opens the next line. A wreck does not.
        let next = stats.level + 1;
        if complete && level(next).is_some() && !self.unlocked.has(next) {
            self.unlocked.open(next);
            self.keep(cx);
            self.write_account(true, cx);
        }
        cx.get(BOARD, Msg::Board);
        // A wrecked run is a score too.
        if let Some(user) = &self.user {
            let name = [&user.handle, &user.name].into_iter().flatten().find(|name| !name.is_empty());
            let body = Score {
                score: stats.score,
                progress: stats.distance,
                duration_ms: stats.time_ms,
                username: name.map_or("Courier", String::as_str),
                meta: ScoreMeta { level: stats.level },
            };
            self.verdict.submitted = true;
            let number = self.number;
            cx.send("POST", SCORE, Some(&body), move |answer| Msg::Scored(number, answer));
        }
        self.stats = Some(stats);
    }

    fn enter_trick(&mut self, cx: &mut Cx<Msg>) {
        let Some(stats) = &self.stats else { return };
        let Some(chain) = stats.best_combo_chain.as_ref().filter(|chain| !chain.is_empty()) else { return };
        if self.trick != Trick::Idle || stats.best_combo <= 0.0 || !self.verdict.submitted {
            return;
        }
        let body = Entered {
            level: stats.level,
            score: stats.best_combo,
            multiplier: (stats.best_combo_multiplier.unwrap_or(1.0) * 10.0 + 0.5).floor() / 10.0,
            chain: chain.iter().map(|name| name.0).collect(),
        };
        self.trick = Trick::Busy;
        self.note = None;
        let number = self.number;
        cx.send("POST", TRICKS_URL, Some(&body), move |answer| Msg::Entered(number, answer));
    }

    /// A frame of the loop: what the hands hold, the rules, the sounds, the end.
    fn ride(&mut self, cx: &mut Cx<Msg>) {
        let dt = self.last.map_or(0.0, |last| ((cx.now - last) / 1000.0).clamp(0.0, 0.1));
        self.last = Some(cx.now);
        #[cfg(target_arch = "wasm32")]
        let gamepad = web::gamepad();
        #[cfg(not(target_arch = "wasm32"))]
        let gamepad = pads::Gamepad::default();

        let (blurred, lost, flick, touch) = {
            let mut pads = self.pads.borrow_mut();
            let touch = [Hold::Left, Hold::Right, Hold::Drift, Hold::Jump, Hold::Boost].map(|h| pads.holds(h));
            (std::mem::take(&mut pads.blurred), pads.lost, pads.trick.take(), touch)
        };
        self.lost = lost;
        if blurred || lost {
            self.run.pause();
            (self.flick, self.held_key) = (None, None);
        }
        // A key that went down since the last frame.
        for (code, direction) in TRICK_KEYS {
            if cx.hands.holds(code) && !self.keys.iter().any(|had| had == code) {
                self.flick = Some(direction);
                self.held_key = Some((code, direction));
            }
        }
        if self.held_key.is_some_and(|(code, _)| !cx.hands.holds(code)) {
            self.held_key = None;
        }
        self.keys.clone_from(&cx.hands.keys);
        if flick.is_some() {
            self.flick = flick;
        }
        if gamepad.stick.is_some() && gamepad.stick != self.pad_stick {
            self.flick = gamepad.stick;
        }
        self.pad_stick = gamepad.stick;

        if self.screen != Screen::Playing {
            self.flick = None;
            return;
        }
        let keys = &cx.hands;
        let [left, right, drift, jump, boost] = touch;
        let input = Input {
            left: left || gamepad.left || keys.holds("KeyA"),
            right: right || gamepad.right || keys.holds("KeyD"),
            drift: drift || gamepad.drift || ["ShiftLeft", "ShiftRight", "KeyS"].iter().any(|k| keys.holds(k)),
            jump: jump || gamepad.jump || keys.holds("Space"),
            boost: boost || gamepad.boost || keys.holds("KeyW"),
            trick: assist::trick_input(self.flick, self.held_key.map(|held| held.1).or(self.pad_stick), &self.flags),
            pause: keys.holds("Escape"),
            restart: keys.holds("KeyR"),
        };
        // The rules are given one step at a time, and the time not yet a step's worth is kept here. Given a whole frame
        // they would see one press in each of its steps (two rails for one press at 60 frames a second), and given less
        // than a step they would take the press for already seen (a lost one at 240).
        self.pending = (self.pending + dt).min(0.25);
        let mut events = Vec::new();
        if self.run.phase == Phase::Paused {
            self.run.step(&input, self.pending);
            (self.pending, self.flick) = (0.0, None);
        } else {
            let mut input = input;
            for _ in 0..MAX_STEPS_PER_FRAME {
                if self.pending < FIXED_STEP || self.run.over() {
                    break;
                }
                self.pending -= FIXED_STEP;
                self.run.step(&input, FIXED_STEP);
                events.extend_from_slice(&self.run.events);
                (input.trick, self.flick) = (None, None);
            }
        }
        let sounds = sfx::play(&events, cx.now / 1000.0, &mut self.sfx);
        if !sounds.is_empty() {
            cx.play(sounds);
        }
        if self.run.over() {
            self.finish(cx);
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Score<'a> {
    score: f64,
    progress: f64,
    duration_ms: f64,
    username: &'a str,
    meta: ScoreMeta,
}

#[derive(Serialize)]
struct ScoreMeta {
    level: u8,
}

#[derive(Serialize)]
struct Entered {
    level: u8,
    score: f64,
    multiplier: f64,
    chain: Vec<&'static str>,
}

#[derive(Serialize)]
struct Made<'a> {
    kind: &'static str,
    payload: Payload<'a>,
}

#[derive(Serialize)]
struct Payload<'a> {
    title: &'static str,
    value: &'a str,
    subtitle: &'a str,
}

impl Game for Nightrail {
    const ID: &'static str = "nightrail";
    const NAME: &'static str = "Nightrail";
    const CANVAS: bool = true;
    type Msg = Msg;

    fn cover() -> Html {
        html! {
            main class="nr-page" {
                div class="relative flex h-full w-full flex-col overflow-hidden bg-black" data-key="stage" {}
            }
        }
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let user = start.user.clone();
        let identity = user.as_ref().map(|user| user.id.clone()).filter(|id| !id.is_empty());
        let local = save::read_local(
            start.read(save::KEY).as_deref(),
            start.read(save::META_KEY).as_deref(),
            identity.as_deref(),
        );
        let mut game = Self {
            user,
            run: create(crate::engine::first_level(), 1),
            screen: Screen::Menu,
            stats: None,
            unlocked: local.unwrap_or_default(),
            kept: local.is_some(),
            row: Row::Unknown,
            stale: false,
            writing: false,
            queued: None,
            pads: Rc::default(),
            wants: Wants::default(),
            flags: assist::NONE,
            starting: false,
            assists_on: false,
            number: 0,
            board: Vec::new(),
            verdict: Verdict::default(),
            trick: Trick::Idle,
            note: None,
            share: None,
            photo: None,
            no_gl: false,
            lost: false,
            fixed: start.query("picture") == Some("high"),
            last: None,
            pending: 0.0,
            flick: None,
            held_key: None,
            pad_stick: None,
            keys: Vec::new(),
            sfx: sfx::Last::default(),
            #[cfg(target_arch = "wasm32")]
            web: web::Web::default(),
        };
        cx.get(BOARD, Msg::Board);
        // A guest makes no request of their own.
        if game.signed_in() {
            game.read_account(false, cx);
            cx.get(ASSISTS, Msg::Assists);
        }
        game
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Show(screen) => {
                let allowed = self.screen != Screen::Playing
                    && match screen {
                        Screen::Menu | Screen::Tricktionary => true,
                        Screen::LevelSelect => self.signed_in(),
                        _ => false,
                    };
                if allowed && screen != self.screen {
                    self.screen = screen;
                    self.share = None;
                    if screen == Screen::Menu {
                        cx.get(BOARD, Msg::Board);
                    }
                }
            }
            Msg::Start(id) => self.start(id, cx),
            Msg::Restart => self.start(self.run.level.id, cx),
            Msg::Profile(number, id, answer) => {
                if number != self.number || !std::mem::take(&mut self.starting) {
                    return;
                }
                #[derive(Deserialize)]
                struct Given {
                    profile: Profile,
                }
                // Any failure is the ranked profile: the server still unranks on submit.
                let flags = assist::flags(answer.found::<Given>().map(|given| given.profile));
                self.begin(id, flags, cx);
            }
            Msg::Resume => {
                if self.screen == Screen::Playing && self.photo.is_none() && self.run.resume() {
                    cx.play(vec![sfx::silence()]);
                    self.wants.sound = true;
                }
            }
            Msg::Pause => {
                if self.screen == Screen::Playing && self.photo.is_none() && !self.run.pause() {
                    self.run.resume();
                }
            }
            Msg::Away => {
                self.pads.borrow_mut().clear();
                self.run.pause();
            }
            Msg::Login => cx.go("/login"),
            Msg::Reload => cx.go("/nightrail"),
            Msg::PhotoOpen => self.open_photo(),
            Msg::PhotoClose => self.photo = None,
            Msg::PhotoReset | Msg::PhotoCam(..) | Msg::PhotoLook(_) | Msg::PhotoTake | Msg::PhotoAgain => {
                if let Some(photo) = &mut self.photo {
                    self.wants.photo |= photo.update(&msg);
                }
            }
            Msg::PhotoShare => self.wants.share_photo = true,
            Msg::Assists(answer) => {
                #[derive(Deserialize)]
                #[serde(rename_all = "camelCase", default)]
                #[derive(Default)]
                struct Assists {
                    hold_to_press: bool,
                    speed_floor: Option<f64>,
                    calm_visuals: bool,
                    color_safe: bool,
                    no_timed_input: bool,
                }
                #[derive(Deserialize)]
                struct View {
                    assists: Assists,
                }
                self.assists_on = answer.found::<View>().is_some_and(|View { assists: a }| {
                    a.hold_to_press
                        || a.calm_visuals
                        || a.color_safe
                        || a.no_timed_input
                        || a.speed_floor.is_some_and(|floor| floor < 1.0)
                });
            }
            Msg::Board(answer) => {
                if let Some(board) = answer.found::<Board>() {
                    self.board = board.entries;
                }
            }
            Msg::Scored(number, answer) => {
                if number != self.number {
                    return;
                }
                #[derive(Deserialize)]
                struct Scored {
                    #[serde(default)]
                    ranked: Option<bool>,
                    #[serde(default)]
                    moment: Option<json::Raw>,
                }
                if let Some(scored) = answer.found::<Scored>() {
                    self.verdict.ranked = scored.ranked;
                    self.verdict.moment = scored
                        .moment
                        .and_then(|raw| json::read::<Moment>(&raw.0))
                        .filter(|moment| matches!(moment.kind.as_str(), "pb" | "first-score"));
                }
                cx.get(BOARD, Msg::Board);
            }
            Msg::EnterTrick => self.enter_trick(cx),
            Msg::Entered(number, answer) => {
                if number != self.number {
                    return;
                }
                let t = use_t("f-async-games");
                if answer.ok() {
                    #[derive(Deserialize)]
                    struct Kept {
                        #[serde(default)]
                        kept: Option<bool>,
                    }
                    self.trick = Trick::Done;
                    self.note = Some(if json::read::<Kept>(&answer.text).and_then(|k| k.kept) == Some(true) {
                        t.s("trick-kept", "You already entered a bigger trick this week.")
                    } else {
                        t.s("trick-entered", "Entered in this week’s trick vote.")
                    });
                } else {
                    self.trick = Trick::Idle;
                    self.note = Some(if answer.status == 422 {
                        t.s("trick-not-recorded", "Your score has not been recorded yet. Try again in a moment.")
                    } else {
                        t.s("trick-error", "Could not enter the trick.")
                    });
                }
            }
            Msg::CloudRead(merge_after, answer) => self.cloud_read(merge_after, &answer, cx),
            Msg::CloudWritten(again, answer) => self.cloud_written(again, &answer, cx),
            Msg::DismissMoment => self.verdict.dismissed = true,
            Msg::ShareOpen => {
                if let Some(moment) = &self.verdict.moment
                    && self.share.is_none()
                {
                    let (value, subtitle) = screens::shared(moment);
                    let body = Made {
                        kind: "arcade",
                        payload: Payload { title: "Nightrail", value: &value, subtitle: &subtitle },
                    };
                    self.share = Some(Share::default());
                    cx.send("POST", MOMENTS, Some(&body), Msg::Created);
                }
            }
            Msg::Created(answer) => {
                #[derive(Deserialize)]
                struct Created {
                    id: String,
                    url: String,
                }
                if let Some(share) = &mut self.share {
                    let status = answer.status;
                    if let Some(made) =
                        answer.found::<Created>().filter(|made| !made.id.is_empty() && !made.url.is_empty())
                    {
                        (share.id, share.url) = (made.id, Some(made.url));
                    }
                    let t = use_t("site");
                    share.failed = share.url.is_none().then(|| {
                        if status == 401 {
                            t.s("share-moment-sign-in", "Please sign in to share.")
                        } else {
                            t.s("share-moment-error", "Could not create share link")
                        }
                    });
                }
            }
            Msg::ShareClose => self.share = None,
            Msg::ShareCopy => {
                if let Some(share) = &mut self.share
                    && let Some(url) = &share.url
                {
                    self.wants.copy = Some(url.clone());
                    share.copied = true;
                }
            }
            Msg::ShareNative => self.wants.share = self.share.as_ref().and_then(|share| share.url.clone()),
            Msg::ShareFeed => {
                if let Some(url) = self.share.as_ref().and_then(|share| share.url.as_ref())
                    && let Some(moment) = &self.verdict.moment
                {
                    let (value, _) = screens::shared(moment);
                    cx.go(&["/share?title=&text=", &screens::encoded(&value), "&url=", &screens::encoded(url)].concat());
                }
            }
        }
    }

    fn view(&self) -> Html {
        let t = Self::words();
        if self.no_gl {
            return html! { main class="nr-page" { (screens::no_gl(t)) } };
        }
        let playing = self.screen == Screen::Playing;
        let riding = playing && self.photo.is_none();
        html! {
            main class="nr-page" {
                div class="relative flex h-full w-full flex-col overflow-hidden bg-black" data-key="stage" {
                    canvas data-key="canvas" data-canvas data-jelly-zone="playfield"
                        class="absolute inset-0 block h-full w-full" style="touch-action:none"
                        data-do=(kit::act(&Msg::Resume)) {}
                    @if self.lost {
                        (screens::context_lost(t))
                    }
                    @if riding {
                        (hud::hud(t, &self.run))
                        (hud::touch(t))
                        (hud::photo_button(t))
                    }
                    @if let Some(photo) = &self.photo {
                        (photo.panel())
                    }
                    @if playing && self.flags.active {
                        (screens::assist_line())
                    }
                    (screens::screen(self, t))
                }
            }
        }
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        match key.code.as_str() {
            "KeyP" if !key.repeat => Some(if self.photo.is_some() { Msg::PhotoClose } else { Msg::PhotoOpen }),
            "Escape" if self.photo.is_some() => Some(Msg::PhotoClose),
            "Escape" if self.share.is_some() => Some(Msg::ShareClose),
            // Heard as a key, and not looked for in a frame: a short press between two slow frames is not lost.
            "Escape" if !key.repeat && self.screen == Screen::Playing => Some(Msg::Pause),
            _ => None,
        }
    }

    /// The menus stand before a slow cruise, so there is always a picture to draw.
    fn moving(&self) -> bool {
        !self.no_gl
    }

    fn frame(&mut self, cx: &mut Cx<Msg>) {
        #[cfg(target_arch = "wasm32")]
        self.web.frame(&mut self.photo, &mut self.no_gl);
        self.ride(cx);
    }

    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        web::draw(self, on);
    }

    #[cfg(target_arch = "wasm32")]
    fn sharpness(&self) -> f64 {
        self.web.sharpness()
    }

    fn away(&self) -> Option<Msg> {
        Some(Msg::Away)
    }

    fn playing(&self) -> bool {
        self.screen == Screen::Playing && matches!(self.run.phase, Phase::Countdown | Phase::Playing)
    }
}
