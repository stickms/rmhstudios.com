//! The screens, and what happens between them. The rules are `engine`'s; this keeps the run and saves it on the device,
//! plays a clash step by step, minds the training duel and sends a finished run.

mod art;
mod between;
mod duel;
mod manual;
mod menu;
mod minigame;
mod names;
mod sfx;

use kit::{Answer, Cx, Game, Html, Key, Start, act, html};
use serde::{Deserialize, Serialize};

use crate::engine::data::{Action, Pact};
use crate::engine::rng::Rng;
use crate::engine::run::{Act, Mode, Outcome, Play, Run, Stage};
use crate::engine::score;
use crate::engine::tutorial::{self, Did, Tutorial};
use minigame::Playing;
use names::t;

const NS: &str = "c-cursed-logic";
const SAVE: &str = "rmh:cursed-logic:run";
const SAVE_VERSION: i32 = 1;
const SETTINGS: &str = "rmh:cursed-logic:settings";
const TAUGHT: &str = "rmh:cursed-logic:tutorial-done";
/// What the shop before the ladder kept.
const OLD_SHOP: &str = "cursed-logic-shop";
const BOARD: &str = "/api/cursed-logic/leaderboard";

/// The Protocol's action turns over, then the player's, then what came of it stands for a moment.
const TURN_MS: f64 = 520.0;
const RESULT_MS: f64 = 1000.0;
const RESULT_END_MS: f64 = 1500.0;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Do(Act),
    Commit(Action),
    Reinforce(bool),
    Hand(Hand),
    Pact(Pact),
    Start,
    Resume,
    Again,
    Abandon,
    ToMenu,
    Training,
    /// "Continue" in the training duel.
    Lesson,
    /// Out of the training duel, done or not.
    Trained,
    Manual(bool),
    Minigames(bool),
    /// The next step of the clash with this number.
    #[serde(skip)]
    Step(u32),
    #[serde(skip)]
    Settled(bool),
    #[serde(skip)]
    Board(Answer),
    #[serde(skip)]
    Scored(Answer),
}

/// What the player does in a small game.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Hand {
    Press,
    Grip,
    Let,
    Brace,
    Choose(usize),
}

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Menu,
    Run,
    Tutorial,
}

/// Where a clash is.
#[derive(Clone, Copy, PartialEq)]
enum Phase {
    /// The player's turn to choose.
    Idle,
    Reveal,
    Minigame,
    Result,
}

/// A run as this device keeps it.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    v: i32,
    run: Run,
    rng: Rng,
    started_at: f64,
}

#[derive(Serialize, Deserialize)]
struct Settings {
    minigames: bool,
}

#[derive(Deserialize)]
pub struct Row {
    rank: i32,
    username: String,
    score: f64,
    sector: i32,
    victory: bool,
    pacts: i32,
}

#[derive(Deserialize)]
struct Rows {
    entries: Vec<Row>,
}

#[derive(Deserialize)]
struct Moment {
    kind: String,
    rank: Option<f64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Scored {
    moment: Option<Moment>,
    unlocked: Vec<String>,
}

/// How the sending of a run goes.
enum Sent {
    Not,
    Sending,
    Done(Scored),
    Failed,
    SignedOut,
}

pub struct Terminal {
    signed_in: bool,
    screen: Screen,
    play: Option<Play>,
    phase: Phase,
    /// The player's action has turned over too.
    turned: bool,
    /// Counts the steps of clashes: one that comes for an older step is late.
    step: u32,
    /// Counts the clashes: an effect belongs to one.
    clashes: u32,
    /// Chaos had its way in the last clash.
    chaos: bool,
    minigame: Option<Playing>,
    reinforce: bool,
    started_at: f64,
    /// The run that waits on the menu.
    saved: Option<Saved>,
    pacts: Vec<Pact>,
    minigames: bool,
    trained: bool,
    lesson: Tutorial,
    manual: bool,
    sent: Sent,
    /// None while it is being read, Some(None) when it cannot be.
    board: Option<Option<Vec<Row>>>,
}

impl Game for Terminal {
    const ID: &'static str = "cursed-logic";
    const NAME: &'static str = "Cursed Logic";
    type Msg = Msg;

    fn cover() -> Html {
        html! {
            main class="cl-theme fixed inset-0 flex flex-col overflow-hidden" {
                header class=(HEADER) {}
                div class="grow relative overflow-y-auto cl-scroll pt-3" data-jelly-zone="playfield" {
                    div class="relative min-h-full" { (art::backdrop(1)) }
                }
            }
        }
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        cx.forget(OLD_SHOP);
        cx.get(BOARD, Msg::Board);
        let saved = start.read_json::<Saved>(SAVE).filter(|saved| {
            let run = &saved.run;
            saved.v == SAVE_VERSION
                && run.mode == Mode::Run
                && run.stage != Stage::Over
                && (run.stage != Stage::Duel || run.duel.is_some())
        });
        Self {
            signed_in: start.user.is_some(),
            screen: Screen::Menu,
            play: None,
            phase: Phase::Idle,
            turned: false,
            step: 0,
            clashes: 0,
            chaos: false,
            minigame: None,
            reinforce: false,
            started_at: 0.0,
            saved,
            pacts: Vec::new(),
            minigames: start.read_json::<Settings>(SETTINGS).is_none_or(|settings| settings.minigames),
            trained: start.read(TAUGHT).as_deref() == Some("1"),
            lesson: Tutorial::default(),
            manual: false,
            sent: Sent::Not,
            board: None,
        }
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Do(act) => self.act(act, cx),
            Msg::Commit(action) => self.commit(action, cx),
            Msg::Reinforce(on) => self.reinforce = on,
            Msg::Hand(hand) => {
                if let Some(minigame) = &mut self.minigame {
                    minigame.hand(hand, cx);
                }
            }
            Msg::Pact(pact) => match self.pacts.iter().position(|had| *had == pact) {
                Some(at) => drop(self.pacts.remove(at)),
                None => self.pacts.push(pact),
            },
            Msg::Start => {
                let pacts = std::mem::take(&mut self.pacts);
                self.start(pacts, cx);
            }
            Msg::Again => {
                let pacts = self.play.as_ref().map(|play| play.run.pacts.clone()).unwrap_or_default();
                self.start(pacts, cx);
            }
            Msg::Resume => {
                if let Some(saved) = self.saved.take() {
                    let play = Play { run: saved.run, rng: Rng::new(saved.rng.0), pending: None };
                    self.enter(Screen::Run, play, saved.started_at);
                    self.save(cx);
                }
            }
            Msg::Abandon | Msg::ToMenu => {
                cx.forget(SAVE);
                self.back_to_menu(cx);
            }
            Msg::Training => {
                self.manual = false;
                self.lesson = Tutorial::default();
                // A run that is on is on the device, and waits.
                if self.screen == Screen::Run {
                    self.saved = self.unfinished();
                }
                self.enter(Screen::Tutorial, tutorial::play(), 0.0);
                cx.focus(".cl-coach button");
            }
            Msg::Lesson if self.lesson.allows(Did::Continue) && self.screen == Screen::Tutorial => {
                self.lesson = self.lesson.after(Did::Continue);
                if self.lesson.step().is_none() {
                    self.trained(cx);
                }
            }
            Msg::Trained if self.screen == Screen::Tutorial => self.trained(cx),
            Msg::Lesson | Msg::Trained => {}
            Msg::Manual(open) => self.manual = open,
            Msg::Minigames(on) => {
                self.minigames = on;
                cx.store_json(SETTINGS, &Settings { minigames: on });
            }
            Msg::Step(step) if step == self.step => self.go_on(cx),
            Msg::Step(_) => {}
            Msg::Settled(won) => {
                if self.minigame.take().is_some() {
                    self.finish(Some(won), cx);
                }
            }
            Msg::Board(answer) => self.board = Some(answer.found::<Rows>().map(|rows| rows.entries)),
            Msg::Scored(answer) => {
                let signed_out = answer.status == 401;
                self.sent = match answer.found::<Scored>() {
                    Some(scored) => Sent::Done(scored),
                    None if signed_out => Sent::SignedOut,
                    None => Sent::Failed,
                };
                // The board now has this run.
                cx.get(BOARD, Msg::Board);
            }
        }
    }

    fn view(&self) -> Html {
        let t = t();
        let title = t.s("title", "Cursed Logic");
        let help = t.s("how-to-play", "How to play");
        let small = "cl-cmd cl-cmd-ghost !px-3 !text-[0.75rem]";
        html! {
            main class="cl-theme fixed inset-0 flex flex-col overflow-hidden" {
                header class=(HEADER) {
                    a href="/games" class=(small) aria-label=(t.s("back-to-games", "Back to games")) {
                        (art::icon(art::BACK))
                        span class="hidden sm:inline" { (t.s("games", "Games")) }
                    }
                    @if self.screen == Screen::Menu { h1 class="sr-only" { (title) } }
                    @else { (art::wordmark("h-7 w-auto", title)) }
                    button type="button" class={ (small) " ms-auto" } aria-label=(help) data-do=(act(&Msg::Manual(true))) {
                        (art::icon(art::HELP))
                        span class="hidden sm:inline" { (t.s("manual", "Manual")) }
                    }
                }
                div class="grow relative overflow-y-auto cl-scroll pt-3" data-jelly-zone="playfield" {
                    div class="relative min-h-full" {
                        (art::backdrop(self.play.as_ref().map_or(1, |play| play.run.sector)))
                        div class="relative" { (self.body()) }
                        @if let Some(minigame) = &self.minigame { (minigame.view()) }
                    }
                }
                @if self.manual { (manual::manual()) }
            }
        }
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        if key.dialog {
            return (key.key == "Escape").then_some(Msg::Manual(false));
        }
        if let Some(minigame) = &self.minigame {
            return minigame.space().filter(|_| key.key == " " && !key.repeat).map(Msg::Hand);
        }
        let duel = self.play.as_ref()?.run.duel.as_ref()?;
        if self.phase != Phase::Idle || duel.result.is_some() || key.repeat {
            return None;
        }
        if duel.stance.is_none() {
            let at = key.key.parse::<usize>().ok()?.checked_sub(1)?;
            return duel.stance_offer.get(at).map(|stance| Msg::Do(Act::Stance(*stance)));
        }
        if key.key.eq_ignore_ascii_case("r") && self.screen == Screen::Run {
            return Some(Msg::Reinforce(!self.reinforce));
        }
        duel::command(&key.key).map(Msg::Commit)
    }

    fn moving(&self) -> bool {
        self.minigame.as_ref().is_some_and(Playing::moving)
    }

    fn frame(&mut self, cx: &mut Cx<Msg>) {
        if let Some(minigame) = &mut self.minigame {
            minigame.frame(cx);
        }
    }

    fn playing(&self) -> bool {
        self.play.as_ref().is_some_and(|play| play.run.stage != Stage::Over)
    }
}

const HEADER: &str = "relative z-20 shrink-0 flex items-center gap-2 px-[calc(0.75rem+var(--safe-left,0px))] pt-[calc(0.5rem+var(--safe-top,0px))] pb-2 border-b border-[#3b2a5c] bg-[#06040a]";

impl Terminal {
    fn body(&self) -> Html {
        let Some(play) = &self.play else { return self.menu() };
        let run = &play.run;
        // The duel stays through its last result.
        let duel = run
            .duel
            .as_ref()
            .filter(|_| self.screen == Screen::Tutorial || run.stage == Stage::Duel || self.phase == Phase::Result);
        match duel {
            Some(duel) => html! {
                div data-key="duel" {
                    @if self.screen == Screen::Tutorial { (self.coach()) }
                    (self.duel(run, duel, play.pending.as_ref()))
                    @if self.screen == Screen::Run {
                        div class="w-full max-w-[760px] mx-auto px-4 pb-6" {
                            button type="button" class="cl-link text-[0.72rem]" data-do=(act(&Msg::Abandon)) {
                                (t().s("abandon", "Abandon run"))
                            }
                        }
                    }
                }
            },
            None if run.stage == Stage::Over => self.summary(run),
            None => between::view(run),
        }
    }

    fn enter(&mut self, screen: Screen, play: Play, started_at: f64) {
        self.screen = screen;
        self.play = Some(play);
        self.phase = Phase::Idle;
        // What an older clash still waits for is not this one's.
        self.step += 1;
        self.minigame = None;
        self.reinforce = false;
        self.started_at = started_at;
        self.sent = Sent::Not;
    }

    fn start(&mut self, pacts: Vec<Pact>, cx: &mut Cx<Msg>) {
        if self.signed_in {
            self.saved = None;
            let seed = (cx.random() * f64::from(u32::MAX)) as u32;
            self.enter(Screen::Run, Play::new(seed, &pacts), cx.clock);
            self.save(cx);
        }
    }

    fn back_to_menu(&mut self, cx: &mut Cx<Msg>) {
        self.screen = Screen::Menu;
        self.play = None;
        self.phase = Phase::Idle;
        self.step += 1;
        self.minigame = None;
        self.pacts.clear();
        cx.get(BOARD, Msg::Board);
    }

    fn trained(&mut self, cx: &mut Cx<Msg>) {
        self.trained = true;
        cx.store(TAUGHT, "1");
        self.back_to_menu(cx);
    }

    fn unfinished(&self) -> Option<Saved> {
        let play = self.play.as_ref().filter(|play| play.run.stage != Stage::Over)?;
        Some(Saved { v: SAVE_VERSION, run: play.run.clone(), rng: play.rng, started_at: self.started_at })
    }

    /// Writes the run down, or strikes it out when it is over. The training duel is no run.
    fn save(&self, cx: &mut Cx<Msg>) {
        if self.screen == Screen::Run {
            match self.unfinished() {
                Some(saved) => cx.store_json(SAVE, &saved),
                None => cx.forget(SAVE),
            }
        }
    }

    /// In the training duel, whether this is what it waits for. It says so if not.
    fn allows(&mut self, did: Did) -> bool {
        let fine = self.screen != Screen::Tutorial || self.lesson.allows(did);
        self.lesson.nudge = !fine;
        fine
    }

    fn act(&mut self, act: Act, cx: &mut Cx<Msg>) {
        let stance = match act {
            // These two are a clash's, and come by `commit` and `finish`.
            Act::Commit { .. } | Act::Finish(_) => return,
            Act::Stance(stance) => Some(Did::Stance(stance)),
            _ => None,
        };
        let Some(play) = &self.play else { return };
        if self.phase != Phase::Idle {
            return;
        }
        let Some(next) = play.after(&act) else { return };
        if let Some(did) = stance {
            if !self.allows(did) {
                return;
            }
            self.lesson = self.lesson.after(did);
        }
        self.play = Some(next);
        self.save(cx);
    }

    fn commit(&mut self, action: Action, cx: &mut Cx<Msg>) {
        let Some(play) = self.play.as_ref().filter(|_| self.phase == Phase::Idle) else { return };
        let reinforce = self.reinforce && self.screen == Screen::Run;
        let Some(next) = play.after(&Act::Commit { action, reinforce }) else { return };
        if !self.allows(Did::Action(action)) {
            return;
        }
        self.lesson = self.lesson.after(Did::Action(action));
        self.play = Some(next);
        self.phase = Phase::Reveal;
        self.turned = false;
        cx.play(sfx::tick(false));
        self.wait(TURN_MS, cx);
    }

    fn wait(&mut self, ms: f64, cx: &mut Cx<Msg>) {
        self.step += 1;
        cx.later(ms, Msg::Step(self.step));
    }

    fn go_on(&mut self, cx: &mut Cx<Msg>) {
        match self.phase {
            Phase::Reveal if !self.turned => {
                self.turned = true;
                cx.play(sfx::tick(true));
                self.wait(TURN_MS, cx);
            }
            Phase::Reveal => {
                let game = self.play.as_ref().and_then(|play| play.pending.as_ref()?.minigame);
                match game.filter(|_| self.minigames && self.screen == Screen::Run) {
                    Some(game) => {
                        self.phase = Phase::Minigame;
                        self.minigame = Some(Playing::new(game, cx));
                    }
                    None => self.finish(None, cx),
                }
            }
            Phase::Result => {
                self.phase = Phase::Idle;
                if self.screen == Screen::Tutorial && self.lesson.allows(Did::Continue) {
                    cx.focus(".cl-coach button");
                }
            }
            Phase::Idle | Phase::Minigame => {}
        }
    }

    /// The clash takes effect.
    fn finish(&mut self, won: Option<bool>, cx: &mut Cx<Msg>) {
        let Some(play) = &self.play else { return };
        self.chaos = play.pending.as_ref().is_some_and(|pending| pending.chaos_hit.is_some());
        let Some(next) = play.after(&Act::Finish(won)) else { return };
        self.phase = Phase::Result;
        self.clashes += 1;
        self.reinforce = false;
        let result = next.run.duel.as_ref().and_then(|duel| {
            if let Some(clash) = duel.log.first() {
                cx.play(sfx::clash(clash, duel.result));
            }
            duel.result
        });
        let run = &next.run;
        if self.screen == Screen::Run && run.stage == Stage::Over {
            if run.victory && result == Some(Outcome::Win) {
                cx.play(sfx::victory());
            }
            self.board = None;
            self.sent = Sent::Sending;
            let claim = score::claim(run, cx.clock - self.started_at);
            cx.send("POST", "/api/cursed-logic/score", Some(&claim), Msg::Scored);
        }
        self.play = Some(next);
        self.save(cx);
        self.wait(if result.is_some() { RESULT_END_MS } else { RESULT_MS }, cx);
    }
}
