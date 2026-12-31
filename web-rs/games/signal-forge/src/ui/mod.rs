//! The screens, and what happens between them. The rules are `engine`'s; this keeps the run, the player's progress, the
//! save on their account, the tutorial and the sending of a finished run, and picks what is shown.

mod art;
mod card;
mod combat;
mod map;
mod menu;
mod modals;
mod screens;
mod sfx;

use kit::json::Raw;
use kit::{Answer, Cx, Game, Html, Key, Start, T, html, use_t};
use serde::{Deserialize, Serialize};

use crate::engine::combat::effective;
use crate::engine::run::{Action, seed_from};
use crate::engine::save::{self, Meta, Saved};
use crate::engine::state::{Mode, Phase, Run, Timing};
use crate::engine::tutorial::{self, Did, Expects, Tutorial};
use crate::engine::{balance, data, facts};
use combat::Arena;

/// The words of the game.
const NS: &str = "c-signal-forge";
const MODE: &str = "rmh:signal-forge:mode";
const META: &str = "rmh:signal-forge:meta";
const MUTED: &str = "rmh:signal-forge:muted";
const TAUGHT: &str = "rmh:signal-forge:tutorial-done";
/// The account takes 20 saves a minute.
const SAVE_GAP_MS: f64 = 3_500.0;
/// A longer pause between two acts is not play.
const IDLE_MS: f64 = 60_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Tab {
    Cards,
    Relics,
    Enemies,
    Ascension,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    /// An act outside a fight.
    Do(Action),
    Play(usize),
    Vent,
    End,
    Target(i32),
    Continue,
    NewRun(i32),
    Again,
    Tutorial,
    Teach(Did),
    Rhythm(Mode),
    Ascension(i32),
    Dismiss,
    Sound,
    Open(Overlay),
    Close,
    /// The run's own way out.
    Flag,
    ToMenu,
    Abandon,
    #[serde(skip)]
    Loaded(Answer),
    #[serde(skip)]
    Saved(bool),
    #[serde(skip)]
    SaveNow,
    #[serde(skip)]
    Board(Answer),
    #[serde(skip)]
    Scored(Answer),
    /// An effect has run out.
    #[serde(skip)]
    Fade(u32),
    #[serde(skip)]
    Beat(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Overlay {
    Help,
    Deck,
    Codex(Tab),
    Pause,
}

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Menu,
    Run,
    Tutorial,
}

/// How the sending of a score goes.
#[derive(Clone, Copy, PartialEq)]
enum Sent {
    Not,
    Sending,
    Done,
    Unranked,
    Failed,
    SignedOut,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Saving {
    #[default]
    No,
    /// On its way, or too soon after the last.
    Busy,
    /// Busy, and there is something newer.
    Behind,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    username: String,
    high_score: f64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Scored {
    ranked: bool,
    achievements: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Loaded {
    run_state: Option<Raw>,
}

pub struct Forge {
    signed_in: bool,
    screen: Screen,
    run: Option<Run>,
    /// The run that waits on the menu.
    saved: Option<Run>,
    /// How far a run came that this game cannot go on with.
    retired: Option<(i32, i32)>,
    meta: Meta,
    loading: bool,
    mode: Mode,
    /// The Ascension chosen on the menu. None is the highest there is.
    ascension: Option<i32>,
    overlay: Option<Overlay>,
    lesson: Tutorial,
    muted: bool,
    sent: Sent,
    granted: Vec<String>,
    unlocked: Option<i32>,
    acted: f64,
    /// What of the run is worth a save, as last saved.
    kept: String,
    saving: Saving,
    /// None while it is being read.
    board: Option<Vec<Row>>,
    arena: Arena,
}

/// A label the tables have.
fn label(t: T, key: &str) -> &'static str {
    t.of(key, data::label(key))
}

impl Game for Forge {
    const ID: &'static str = "signal-forge";
    const NAME: &'static str = "Signal Forge";
    type Msg = Msg;

    fn cover() -> Html {
        html! { div class="sf-page" { div class="sf-root" { (art::backdrop("menu")) } } }
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let mut meta = start.read(META).map(|raw| Meta::read(&raw)).unwrap_or_default();
        meta.tutorial_done |= start.read(TAUGHT).as_deref() == Some("1");
        let signed_in = start.user.is_some();
        if signed_in {
            cx.get("/api/signal-forge/load", Msg::Loaded);
        }
        cx.get("/api/signal-forge/leaderboard", Msg::Board);
        Self {
            signed_in,
            screen: Screen::Menu,
            run: None,
            saved: None,
            retired: None,
            meta,
            loading: signed_in,
            mode: if start.read(MODE).as_deref() == Some("timed") { Mode::Timed } else { Mode::Steady },
            ascension: None,
            overlay: None,
            lesson: Tutorial::default(),
            muted: start.read(MUTED).as_deref() == Some("1"),
            sent: Sent::Not,
            granted: Vec::new(),
            unlocked: None,
            acted: 0.0,
            kept: String::new(),
            saving: Saving::No,
            board: None,
            arena: Arena::default(),
        }
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Do(action) => drop(self.act(&action, cx)),
            Msg::Play(i) => self.play(i, cx),
            Msg::Vent => {
                if self.allows(Did::Vent) && self.act(&Action::Vent, cx) {
                    self.sound(cx, sfx::vent());
                    self.teach(Did::Vent, cx);
                }
            }
            Msg::End => {
                if self.allows(Did::End) && self.act(&Action::End, cx) {
                    self.teach(Did::End, cx);
                }
            }
            Msg::Target(uid) => self.arena.target = Some(uid),
            Msg::Continue => {
                if let Some(run) = self.saved.take() {
                    self.begin(run, cx);
                }
            }
            Msg::NewRun(ascension) => self.new_run(ascension, cx),
            Msg::Again => {
                let ascension = self.run.as_ref().map_or(0, |run| run.ascension);
                self.new_run(ascension.min(self.meta.ascension_unlocked), cx);
            }
            Msg::Tutorial => {
                self.overlay = None;
                self.lesson = Tutorial::default();
                self.screen = Screen::Tutorial;
                self.set_run(tutorial::run(), cx);
                cx.focus(".sf-coach button");
            }
            Msg::Teach(did) => self.teach(did, cx),
            Msg::Rhythm(mode) => {
                self.mode = mode;
                cx.store(MODE, if mode == Mode::Timed { "timed" } else { "steady" });
            }
            Msg::Ascension(level) => self.ascension = Some(level),
            Msg::Dismiss => {
                self.retired = None;
                self.save(cx);
            }
            Msg::Sound => {
                self.muted = !self.muted;
                cx.store(MUTED, if self.muted { "1" } else { "0" });
            }
            Msg::Open(overlay) => self.overlay = Some(overlay),
            Msg::Close => self.overlay = None,
            Msg::Flag if self.screen == Screen::Tutorial => self.finish_tutorial(cx),
            Msg::Flag => self.overlay = Some(Overlay::Pause),
            Msg::ToMenu => {
                self.saved = self.run.take().filter(|run| !run.tutorial && !run.over());
                self.back_to_menu(cx);
            }
            Msg::Abandon => {
                self.run = None;
                self.saved = None;
                self.back_to_menu(cx);
                self.save(cx);
            }
            Msg::Loaded(answer) => self.loaded(answer, cx),
            Msg::Saved(true) => cx.later(SAVE_GAP_MS, Msg::SaveNow),
            // Lost: it is tried again, with whatever is newest then.
            Msg::Saved(false) => {
                self.saving = Saving::Behind;
                cx.later(SAVE_GAP_MS * 3.0, Msg::SaveNow);
            }
            Msg::SaveNow => {
                if std::mem::take(&mut self.saving) == Saving::Behind {
                    self.save(cx);
                }
            }
            Msg::Board(answer) => self.board = Some(answer.found().unwrap_or_default()),
            Msg::Scored(answer) => {
                let ok = answer.ok();
                let scored = answer.found::<Scored>().unwrap_or_default();
                self.sent = match ok {
                    true if scored.ranked => Sent::Done,
                    true => Sent::Unranked,
                    false => Sent::Failed,
                };
                self.granted = scored.achievements;
                // The board now has this run.
                cx.get("/api/signal-forge/leaderboard", Msg::Board);
            }
            Msg::Fade(id) => self.arena.effects.retain(|effect| effect.id != id),
            Msg::Beat(count) => self.beat(count, cx),
        }
    }

    fn view(&self) -> Html {
        let t = use_t(NS);
        let scene = self.run.as_ref().map_or_else(|| "menu".into(), |run| run.act.to_string());
        html! {
            div class="sf-page" {
                div class="sf-root" {
                    (art::backdrop(&scene))
                    @match &self.run {
                        Some(run) => (self.in_run(run)),
                        None => (self.menu()),
                    }
                }
                a class="sf-back" href="/games" aria-label=(t.s("back-to-games", "Back to games")) {
                    svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true" {
                        path d="M15 5 8 12l7 7" fill="none" stroke="currentColor" stroke-width="2.4"
                            stroke-linecap="round" stroke-linejoin="round" {}
                    }
                    span { (t.s("games", "Games")) }
                }
                @if let Some(overlay) = self.overlay { (self.modal(overlay)) }
            }
        }
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        if key.dialog {
            return (key.key == "Escape").then_some(Msg::Close);
        }
        let run = self.run.as_ref().filter(|run| run.phase == Phase::Combat)?;
        match key.key.as_str() {
            "v" | "V" => Some(Msg::Vent),
            // Held down, it would end every turn to come.
            "e" | "E" if !key.repeat => Some(Msg::End),
            "q" | "Q" => self.arena.next_target(run).map(Msg::Target),
            number => number.parse().ok().filter(|n| (1..=9).contains(n)).map(|n: usize| Msg::Play(n - 1)),
        }
    }

    fn away(&self) -> Option<Msg> {
        self.playing().then_some(Msg::Flag)
    }

    fn playing(&self) -> bool {
        self.screen == Screen::Run && self.overlay.is_none() && self.run.as_ref().is_some_and(|run| !run.over())
    }
}

impl Forge {
    fn sound(&self, cx: &mut Cx<Msg>, sounds: Vec<kit::sound::Sound>) {
        if !self.muted {
            cx.play(sounds);
        }
    }

    /// Does an act of the run. False if it cannot be done.
    fn act(&mut self, action: &Action, cx: &mut Cx<Msg>) -> bool {
        let Some(before) = &self.run else { return false };
        let Some(mut run) = before.after(action) else { return false };
        run.play_ms += if self.acted > 0.0 { (cx.now - self.acted).clamp(0.0, IDLE_MS) } else { 0.0 };
        self.acted = cx.now;
        let burst = self.arena.changed(before, &run, cx);
        for sounds in burst {
            self.sound(cx, sounds);
        }
        self.set_run(run, cx);
        true
    }

    /// The run is now this: a fight begins, a save is due, or it is over.
    fn set_run(&mut self, run: Run, cx: &mut Cx<Msg>) {
        self.arena.enter(&run, cx);
        let ended = run.over() && !run.tutorial;
        let due = format!(
            "{}:{}:{:?}:{}:{}:{}:{}",
            run.act,
            run.row,
            run.phase,
            run.combat.as_ref().map_or(0, |c| c.turn),
            run.deck.len(),
            run.relics.len(),
            run.gold,
        );
        let tutorial = run.tutorial;
        self.run = Some(run);
        if ended {
            self.finish(cx);
        } else if !tutorial && self.kept != due {
            self.kept = due;
            self.save(cx);
        }
    }

    fn begin(&mut self, run: Run, cx: &mut Cx<Msg>) {
        self.acted = cx.now;
        self.sent = Sent::Not;
        self.granted.clear();
        self.unlocked = None;
        self.screen = Screen::Run;
        self.overlay = None;
        self.kept.clear();
        self.set_run(run, cx);
    }

    fn new_run(&mut self, ascension: i32, cx: &mut Cx<Msg>) {
        if self.signed_in {
            self.saved = None;
            self.begin(Run::new(seed_from(cx.clock), ascension, self.mode), cx);
        }
    }

    fn back_to_menu(&mut self, cx: &mut Cx<Msg>) {
        self.run = None;
        self.overlay = None;
        self.screen = Screen::Menu;
        self.ascension = None;
        cx.get("/api/signal-forge/leaderboard", Msg::Board);
    }

    fn keep_meta(&mut self, meta: Meta, cx: &mut Cx<Msg>) {
        self.meta = meta;
        cx.store_json(META, &meta);
        if meta.tutorial_done {
            cx.store(TAUGHT, "1");
        }
    }

    /// Writes the run and the progress to the account: one at a time, and never the older over the newer.
    fn save(&mut self, cx: &mut Cx<Msg>) {
        // Before it has been read, the account knows more than this page.
        if !self.signed_in || self.loading {
            return;
        }
        if self.saving != Saving::No {
            self.saving = Saving::Behind;
            return;
        }
        self.saving = Saving::Busy;
        let run = self.run.as_ref().filter(|run| !run.tutorial).or(self.saved.as_ref()).filter(|run| !run.over());
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Body<'a> {
            run_state: save::Blob<'a>,
        }
        let body = Body { run_state: save::write(run, self.meta) };
        cx.send("POST", "/api/signal-forge/save", Some(&body), |answer| Msg::Saved(answer.ok()));
    }

    fn loaded(&mut self, answer: Answer, cx: &mut Cx<Msg>) {
        self.loading = false;
        let Some(loaded) = answer.found::<Loaded>() else { return };
        let (saved, meta) = save::read(loaded.run_state.as_ref().map_or("null", |raw| raw.0.as_str()));
        self.keep_meta(self.meta.and(meta), cx);
        match saved {
            Saved::Run(run) => self.saved = Some(*run),
            Saved::Retired { floor, score } => self.retired = Some((floor, score)),
            Saved::Nothing => {}
        }
    }

    /// A finished run: the progress grows, the save goes and the score is sent.
    fn finish(&mut self, cx: &mut Cx<Msg>) {
        let Some(run) = &self.run else { return };
        let score = facts::score(run);
        let meta = self.meta.after(run);
        self.unlocked = (meta.ascension_unlocked > self.meta.ascension_unlocked).then_some(meta.ascension_unlocked);
        self.saved = None;
        self.keep_meta(meta, cx);
        self.board = None;
        if !self.signed_in {
            self.sent = Sent::SignedOut;
            cx.get("/api/signal-forge/leaderboard", Msg::Board);
            return;
        }
        self.sent = Sent::Sending;
        self.save(cx);
        cx.send("POST", "/api/signal-forge/score", Some(&score), Msg::Scored);
    }

    // ── The fight ───────────────────────────────────────────────────────────────────────────────────────────────

    fn allows(&self, did: Did) -> bool {
        self.screen != Screen::Tutorial || self.lesson.allows(did)
    }

    fn play(&mut self, i: usize, cx: &mut Cx<Msg>) {
        let Some(run) = &self.run else { return };
        let Some(card) = run.combat.as_ref().and_then(|c| c.hand.get(i)).map(effective) else { return };
        let on_phrase = run.on_phrase(&card);
        let did = Did::Play { on_phrase };
        if !self.allows(did) {
            return;
        }
        let timing = self.arena.judge(run, cx.now);
        let target = self.arena.target(run);
        if self.act(&Action::Play { i, timing: Some(timing), target }, cx) {
            self.sound(cx, sfx::play(card.wave(), on_phrase.then_some(timing)));
            self.arena.judged(on_phrase.then_some(timing), cx);
            self.teach(did, cx);
        }
    }

    fn beat(&mut self, count: u32, cx: &mut Cx<Msg>) {
        if let Some(run) = self.run.as_ref().filter(|run| run.phase == Phase::Combat && run.mode == Mode::Timed)
            && let Some(accent) = self.arena.beat(run, count, cx)
            && self.overlay.is_none()
        {
            self.sound(cx, sfx::tick(accent));
        }
    }

    fn teach(&mut self, did: Did, cx: &mut Cx<Msg>) {
        if self.screen != Screen::Tutorial {
            return;
        }
        self.lesson = self.lesson.after(did);
        if self.lesson.done() {
            self.finish_tutorial(cx);
        } else if self.lesson.step().is_some_and(|step| step.expects == Expects::Next) {
            cx.focus(".sf-coach button");
        }
    }

    fn finish_tutorial(&mut self, cx: &mut Cx<Msg>) {
        self.keep_meta(Meta { tutorial_done: true, ..self.meta }, cx);
        self.back_to_menu(cx);
        self.save(cx);
    }

    // ── What is shown ───────────────────────────────────────────────────────────────────────────────────────────

    fn in_run(&self, run: &Run) -> Html {
        html! {
            div class="sf-run" {
                (screens::hud(run, self.muted))
                main class="sf-stage" data-key=(format!("{}-{}-{:?}", run.act, run.row, run.phase))
                    data-jelly-zone="playfield" {
                    @match run.phase {
                        Phase::Victory | Phase::Defeat => (self.end(run)),
                        Phase::Combat => (self.arena.view(run, self.coached())),
                        Phase::Map => (map::view(run)),
                        Phase::Reward | Phase::BossReward => (screens::reward(run)),
                        Phase::Shop => (screens::shop(run)),
                        Phase::Rest => (screens::rest(run)),
                        Phase::Event => (screens::event(run)),
                        Phase::Pick => (screens::pick(run)),
                        Phase::Treasure => (screens::treasure()),
                    }
                }
                @if self.screen == Screen::Tutorial { (screens::coach(self.lesson)) }
            }
        }
    }

    /// The part of the fight the tutorial points at.
    fn coached(&self) -> &'static str {
        let step = self.lesson.step().filter(|_| self.screen == Screen::Tutorial);
        step.map_or("", |step| step.anchor.0)
    }

    /// The Ascension the menu stands on.
    fn level(&self) -> i32 {
        self.ascension.unwrap_or(self.meta.ascension_unlocked).min(self.meta.ascension_unlocked)
    }
}

/// What a card played now would be worth against the beat, for the arena.
fn off_beat(since: f64, period: f64) -> f64 {
    let phase = since.rem_euclid(period);
    phase.min(period - phase)
}

fn judged(off: f64, window: f64) -> Timing {
    if off <= balance::PERFECT_MS * window {
        Timing::Perfect
    } else if off <= balance::GOOD_MS * window {
        Timing::Good
    } else {
        Timing::Late
    }
}
