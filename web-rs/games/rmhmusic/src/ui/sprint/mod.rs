//! `/rmhmusic/sprint`: `sprint/SprintGame.tsx`, the sight reading game. Freeplay (pick a level, twenty prompts) or the
//! Daily challenge (the same thirty for everyone on a UTC day; the first run is the scored one).

mod run;
pub(crate) mod sheet;
mod text;

use kit::{Answer, Cx, Html, Key, Start, act, html};
use serde::{Deserialize, Serialize};

use self::run::{Playing, Reader, Run};
use super::learner::{self, Change, Input, Load};
use super::lessons::{self, parts::mode_toggle};
use super::shell::{Icon, PRIMARY, Page, SECONDARY, icon, page, t, tabs};
use super::social::line;
use super::social::parts::TEXT_BUTTON;
use super::social::share;
use super::{Msg as App, Screen, Shared};
use crate::device::{Command, Event as Heard};
use crate::engine::content::practice::CardRow;
use crate::engine::learn::activity_clock::ActivityClock;
use crate::engine::learn::practice_mode::{DEFAULT_PRACTICE_MODE, PRACTICE_MODE_STORAGE_KEY, PracticeMode};
use crate::engine::learn::schemas::{Instrument, VoiceRange};
use crate::engine::sprint::generate::utc_date;
use crate::engine::sprint::levels::{LEVELS, LevelId, mic_allowed};
use crate::engine::sprint::machine::{Event, Outcome};
use crate::engine::sprint::saver::{self, DailyState, Overview};

/// One row of the picker and of its placeholder: three lines in 80px, so loading moves nothing.
const ROW: &str = "flex min-h-20 w-full flex-col items-start justify-center px-4 py-2 text-start";
const ROW_BUTTON: &str = "flex min-h-20 w-full flex-col items-start justify-center px-4 py-2 text-start rounded-app-sm transition-colors hover:bg-app-surface-hover";
const SKELETON: &str = "app-skeleton box-decoration-clone text-transparent";

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Tab {
    #[default]
    Freeplay,
    Daily,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Msg {
    Tab(Tab),
    Freeplay(LevelId),
    PlayDaily,
    #[serde(skip)]
    DailyChecked(String, Answer),
    #[serde(skip)]
    Overview(u32, Answer),
    #[serde(skip)]
    Cards(Answer),
    #[serde(skip)]
    Reviewed(Answer),
    #[serde(skip)]
    Saved(u32, u32, Answer),
    Timer(u32, u32),
    Start,
    Retry,
    Again,
    Choose,
    Board(line::Msg),
    Share(share::Msg),
}

fn app(msg: Msg) -> App {
    App::Sprint(msg)
}
fn board_wrap(msg: line::Msg) -> App {
    App::Sprint(Msg::Board(msg))
}
fn board_share(msg: share::Msg) -> App {
    App::Sprint(Msg::Share(msg))
}

#[derive(Default)]
pub struct Sprint {
    tab: Tab,
    practice: Option<PracticeMode>,
    /// The device's copy of the mode, which applies until the profile's has loaded.
    stored: Option<PracticeMode>,
    overview: Option<Overview>,
    reads: u32,
    cards: Vec<CardRow>,
    run: Option<Run>,
    runs: u32,
    clock: ActivityClock,
    daily_failed: bool,
    checking: bool,
    echo: bool,
    /// Today, for the board line.
    now: f64,
}

#[derive(Deserialize)]
struct Cards {
    cards: Vec<CardRow>,
}

impl Sprint {
    pub fn new(start: &Start) -> Self {
        let stored: Option<String> = start.read_json(PRACTICE_MODE_STORAGE_KEY);
        Self { stored: stored.as_deref().and_then(PracticeMode::parse), ..Self::default() }
    }

    fn mode(&self, s: &Shared) -> PracticeMode {
        let profile = s.learner.profile().and_then(|p| p.practice_mode);
        self.practice
            .or_else(|| profile.as_deref().and_then(PracticeMode::parse))
            .or(self.stored)
            .unwrap_or(DEFAULT_PRACTICE_MODE)
    }

    fn reader(s: &Shared) -> Reader {
        let profile = s.learner.profile().unwrap_or_default();
        let instrument = match profile.instrument {
            learner::Instrument::Piano => Instrument::Piano,
            learner::Instrument::Guitar => Instrument::Guitar,
            learner::Instrument::Voice => Instrument::Voice,
        };
        let range = profile.voice_range.flatten().as_deref().and_then(VoiceRange::parse);
        Reader { instrument, range, input: profile.input }
    }

    fn read_overview(&mut self, cx: &mut Cx<App>) {
        self.reads += 1;
        let n = self.reads;
        let url = [saver::OVERVIEW, "?date=", &utc_date(cx.clock)].concat();
        cx.get(&url, move |answer| app(Msg::Overview(n, answer)));
    }

    fn play(&mut self, playing: Playing, s: &Shared, cx: &mut Cx<App>) {
        self.runs += 1;
        self.run = Some(Run::new(self.runs, playing, Self::reader(s), &self.cards, cx));
    }

    fn picker(&self, s: &Shared, loading: bool) -> Html {
        let t = t();
        let reader = Self::reader(s);
        let guitar = reader.instrument == Instrument::Guitar;
        let singer = reader.instrument == Instrument::Voice;
        let mic = s.learner.profile().is_some_and(|p| p.input == Input::Mic);
        let mode = self.mode(s);
        let tab = if self.tab == Tab::Daily { "daily" } else { "freeplay" };
        html! {
            div class=(if loading { "space-y-4" } else { "space-y-4 arrive" }) data-key="picker" {
                (tabs(t.s("sprint-mode", "How to play"), "rmm-sprint", tab, &[
                    ("freeplay", t.s("sprint-freeplay", "Freeplay"), app(Msg::Tab(Tab::Freeplay))),
                    ("daily", t.s("sprint-daily", "Daily challenge"), app(Msg::Tab(Tab::Daily))),
                ]))
                @if self.tab == Tab::Freeplay {
                    div class="space-y-4" data-key="freeplay" {
                        div {
                            (mode_toggle(mode))
                            p class="text-sm leading-5 text-app-text-muted" {
                                @if mode == PracticeMode::Learning {
                                    (t.s("sprint-learning-says", "In Learning mode a wrong prompt comes back until you get it right. Your first tries are scored, but no best is kept."))
                                } @else {
                                    (t.s("sprint-test-says", "In Test mode a wrong prompt ends there and your best is kept."))
                                }
                            }
                        }
                        ul class="rmm-sheet divide-y divide-app-border" aria-busy=[loading.then_some("true")] {
                            // A singer is offered the single-note levels only.
                            @for level in LEVELS.iter().filter(|l| !singer || mic_allowed(l.kind)) {
                                li {
                                    @if loading {
                                        div aria-hidden="true" class=(ROW) {
                                            span class="text-base leading-6" { span class=(SKELETON) { (text::level_name(level.id)) } }
                                            span class="text-sm leading-5" { span class=(SKELETON) { (text::level_hint(level.id, guitar)) } }
                                            span class="flex h-5 items-center" { span class="app-skeleton h-3.5 w-32 max-w-full" {} }
                                        }
                                    } @else if mic && !mic_allowed(level.kind) {
                                        div class=(ROW) {
                                            span class="text-base leading-6 text-app-text-muted" { (text::level_name(level.id)) }
                                            span class="text-sm leading-5 text-app-text-muted" {
                                                (t.s("sprint-level-mic", "Not with the microphone: it hears one note at a time."))
                                            }
                                            span class="min-h-5 text-sm leading-5 text-app-text-muted" {
                                                (text::best_sentence(self.overview.as_ref(), level.id))
                                            }
                                        }
                                    } @else {
                                        button type="button" id={ "rmm-level-" (level.id as u8) } data-do=(act(&app(Msg::Freeplay(level.id)))) class=(ROW_BUTTON) {
                                            span class="text-base leading-6 text-app-text" { (text::level_name(level.id)) }
                                            span class="text-sm leading-5 text-app-text-muted" { (text::level_hint(level.id, guitar)) }
                                            span class="min-h-5 text-sm leading-5 text-app-text-muted" {
                                                (text::best_sentence(self.overview.as_ref(), level.id))
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                } @else {
                    div class="space-y-4" data-key="daily" {
                        p class="text-sm leading-5 text-app-text-muted" {
                            (t.s("sprint-daily-test", "The Daily challenge is always Test mode: one try at each prompt, whatever you chose for Freeplay."))
                        }
                        section class="rmm-sheet flex min-h-64 flex-col items-start justify-center gap-3 p-5" {
                            p class="text-base leading-6 text-app-text" {
                                (t.s("sprint-daily-about-start", "Six levels, five prompts each, the same for everyone today. Your first run is your score from the moment you press Start; later runs today are practice."))
                            }
                            p class="min-h-5 text-sm leading-5 text-app-text-muted" {
                                @if mic || singer {
                                    (t.s("sprint-daily-mic", "With the microphone the chord levels are skipped, and the score counts the rest."))
                                }
                            }
                            p class="min-h-5 text-sm leading-5 text-app-text-muted" {
                                @if let Some(overview) = &self.overview { (text::daily_state_sentence(overview)) }
                            }
                            button type="button" disabled[loading] data-do=(act(&app(Msg::PlayDaily))) class=(SECONDARY) {
                                (t.s("sprint-daily-start", "Play today's challenge"))
                            }
                            a href="/rmhmusic/daily" class=(TEXT_BUTTON) { (t.s("board-link-today", "Today's board")) }
                            p role="status" class="min-h-5 text-sm leading-5 text-app-danger" {
                                @if self.daily_failed {
                                    (t.s("sprint-daily-check-failed", "Couldn't check today's challenge. Try again."))
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

impl Screen for Sprint {
    fn enter(&mut self, _shared: &mut Shared, cx: &mut Cx<App>) {
        self.now = cx.clock;
        cx.get("/api/rmhmusic/learn/cards", |answer| app(Msg::Cards(answer)));
        self.read_overview(cx);
    }

    fn update(&mut self, msg: App, shared: &mut Shared, cx: &mut Cx<App>) {
        // The practice mode's toggle is the lessons'.
        if let App::Lessons(lessons::Msg::Mode(word)) = &msg {
            if let Some(mode) = PracticeMode::parse(word) {
                // On the device at once, then on the profile so it follows the learner.
                self.practice = Some(mode);
                cx.store_json(PRACTICE_MODE_STORAGE_KEY, word);
                shared.learner.change(Change::PracticeMode(word.clone()), cx, App::Learner);
            }
            return;
        }
        let App::Sprint(msg) = msg else { return };
        self.now = cx.clock;
        let ready = shared.learner.state() == Load::Ready;
        match msg {
            Msg::Tab(tab) => self.tab = tab,
            Msg::Freeplay(level) => {
                if ready && self.run.is_none() {
                    let learning = self.mode(shared) == PracticeMode::Learning;
                    self.play(Playing::Freeplay { level, learning }, shared, cx);
                }
            }
            Msg::PlayDaily => {
                if ready && self.run.is_none() && !self.checking {
                    self.checking = true;
                    // The day is decided once, here: a run started before midnight UTC stays that day's run.
                    let date = utc_date(cx.clock);
                    let url = [saver::OVERVIEW, "?date=", &date].concat();
                    cx.get(&url, move |answer| app(Msg::DailyChecked(date, answer)));
                }
            }
            Msg::DailyChecked(date, answer) => {
                self.checking = false;
                let Some(overview) = answer.found::<Overview>() else {
                    self.daily_failed = true;
                    return;
                };
                self.daily_failed = false;
                if ready && self.run.is_none() {
                    let scored = overview.daily == DailyState::Open;
                    self.play(Playing::Daily { date, scored }, shared, cx);
                }
            }
            Msg::Overview(n, answer) => {
                if n == self.reads {
                    self.overview = answer.found::<Overview>();
                }
            }
            Msg::Cards(answer) => self.cards = answer.found::<Cards>().map_or_else(Vec::new, |c| c.cards),
            Msg::Reviewed(answer) => {
                if answer.ok() {
                    self.clock.end_activity();
                    for row in answer.found::<Cards>().map_or_else(Vec::new, |c| c.cards) {
                        match self.cards.iter_mut().find(|c| c.card_id == row.card_id) {
                            Some(card) => *card = row,
                            None => self.cards.push(row),
                        }
                    }
                }
            }
            Msg::Saved(id, attempt, answer) => {
                let (outcome, board) = match &self.run {
                    Some(run) if run.id == id => match run.playing {
                        Playing::Freeplay { .. } => (saver::freeplay_outcome(answer.status), None),
                        Playing::Daily { .. } => saver::daily_outcome(answer.status, &answer.text),
                    },
                    // Left before the answer: the run is kept or not all the same.
                    _ => return,
                };
                if matches!(outcome, Outcome::Saved | Outcome::AlreadyScored) && answer.ok() {
                    self.clock.end_activity();
                }
                if let Some(run) = &mut self.run {
                    if let Some(board) = board {
                        run.board(board);
                    }
                    run.step(Event::Answered { attempt, outcome }, &self.clock, cx);
                }
            }
            Msg::Timer(id, serial) => {
                if let Some(run) = self.run.as_mut().filter(|r| r.id == id) {
                    run.timer(serial, &self.clock, cx);
                }
            }
            Msg::Start => {
                if let Some(run) = &mut self.run {
                    Command::Wake.send(cx);
                    run.start(&mut self.clock, cx);
                }
            }
            Msg::Retry => {
                if let Some(run) = &mut self.run {
                    run.step(Event::Retry, &self.clock, cx);
                }
            }
            Msg::Again => {
                if let Some(run) = &mut self.run {
                    run.again(Self::reader(shared), &self.cards, &self.clock, cx);
                }
            }
            Msg::Choose => {
                if self.run.as_ref().is_some_and(|r| !r.state.in_run()) {
                    self.run = None;
                    shared.keys.release_all(cx);
                    self.read_overview(cx);
                    cx.focus("#rmm-level-0");
                }
            }
            Msg::Board(msg) => {
                if let Some(board) = self.run.as_mut().and_then(|r| r.line.as_mut()) {
                    board.update(msg, cx, board_wrap, board_share);
                }
            }
            Msg::Share(msg) => {
                if let Some(board) = self.run.as_mut().and_then(|r| r.line.as_mut()) {
                    board.update(line::Msg::Share(msg), cx, board_wrap, board_share);
                }
            }
        }
    }

    fn settle(&mut self, shared: &Shared, cx: &mut Cx<App>) {
        let paused = shared.setup.open;
        let echo = self.run.is_some() && !paused;
        if echo != self.echo {
            self.echo = echo;
            Command::Echo { on: echo, instrument: None }.send(cx);
        }
        if let Some(run) = &mut self.run {
            run.settle(Self::reader(shared), paused, &self.clock, cx);
        }
    }

    fn heard(&mut self, event: &Heard, _shared: &mut Shared, cx: &mut Cx<App>) {
        if let (Heard::Note(note), Some(run)) = (event, &mut self.run) {
            run.note(*note, &self.clock, cx);
        }
    }

    fn key(&self, key: &Key) -> Option<App> {
        let dialog = self.run.as_ref().and_then(|r| r.line.as_ref()).is_some_and(|l| l.dialog_open());
        (key.dialog && key.key == "Escape" && dialog).then(|| board_share(share::Msg::Close))
    }

    fn view(&self, s: &Shared) -> Html {
        let t = t();
        let state = s.learner.state();
        let loading = state == Load::Loading;
        let locked = self.run.as_ref().is_some_and(|r| r.state.in_run());
        let body = match (state, &self.run) {
            (Load::Failed { unauthorized }, _) => html! {
                div role="alert" class="rmm-sheet space-y-3 p-4 arrive" data-key="failed" {
                    p class="text-app-text" {
                        @if unauthorized {
                            (t.s("error-signed-out", "Your session ended. Sign in again to continue."))
                        } @else {
                            (t.s("sprint-load-failed", "Couldn't load your settings."))
                        }
                    }
                    @if unauthorized {
                        a href="/login?callbackURL=%2Frmhmusic%2Fsprint" class=(PRIMARY) { (t.s("sign-in", "Sign in")) }
                    } @else {
                        button type="button" data-do=(act(&App::Learner(learner::Msg::Retry))) class=(PRIMARY) {
                            (t.s("retry", "Try again"))
                        }
                    }
                }
            },
            (Load::Ready, Some(run)) => run.view(s, Self::reader(s), self.now),
            _ => self.picker(s, loading),
        };
        let change = t.s("change-input", "Change input");
        let button = format!("{SECONDARY} min-w-11 max-[399px]:px-0");
        let action = html! {
            div class="flex flex-col items-end" {
                button type="button" disabled[locked || loading] aria-describedby=[locked.then_some("rmm-locked")]
                    data-do=(act(&App::Input(super::input::Msg::Open))) aria-label=(change) class=(button) {
                    (icon(Icon::Sliders, "h-4 w-4 shrink-0"))
                    span aria-hidden="true" class="max-[399px]:hidden" { (change) }
                }
                span id="rmm-locked" class="sr-only" {
                    @if locked { (t.s("sprint-input-locked", "The input stays the same until this run ends.")) }
                }
            }
        };
        let title = t.s("sprint-title", "Sight reading");
        page(s, Page { action: Some(action), busy: loading, ..Page::titled(title) }, body)
    }
}
