//! `sprint/SprintRun.tsx`: one run on screen, driven by the engine's machine. This carries out its timing and effects:
//! the count's beats, `shown` once the prompt is painted, the chord window's close, the pause before the next prompt,
//! the save, and what a freeplay run taught the scheduler.

use kit::{Cx, Html, act, html};

use super::sheet::{self, CardState, Sheet, sheet_note_name};
use super::text;
use super::{Msg, app, board_share, board_wrap};
use crate::device::NoteEvent;
use crate::engine::content::practice::CardRow;
use crate::engine::learn::activity_clock::ActivityClock;
use crate::engine::learn::schemas::{Instrument, ReviewInput, VoiceRange};
use crate::engine::sprint::deal::deal_run;
use crate::engine::sprint::generate::{Prompt, daily_run, utc_date};
use crate::engine::sprint::levels::{FREEPLAY_PROMPTS, Kind, LevelId};
use crate::engine::sprint::machine::{CHORD_WINDOW_MS, Effect, Event, Mode, Options, Stage, State};
use crate::engine::sprint::miss::miss;
use crate::engine::sprint::reviews::reviews_of_run;
use crate::engine::sprint::saver::{self, DailyBody, FreeplayBody, StartBody};
use crate::engine::sprint::social::daily_payload;
use crate::engine::voice::{DEFAULT_VOICE_RANGE, StaffCardRange, staff_card_range};
use crate::ui::learner::Input;
use crate::ui::shell::{PRIMARY, SECONDARY, t};
use crate::ui::social::intl;
use crate::ui::social::line::BoardLine;
use crate::ui::{Msg as App, Shared, input, keyboard};

const BEAT_MS: f64 = 600.0;
const FEEDBACK_MS: f64 = 700.0;
const MISS_FEEDBACK_MS: f64 = 2600.0;
/// A prompt is timed from about the frame after it was drawn.
const PAINT_MS: f64 = 16.0;
const CARDS: &str = "/api/rmhmusic/learn/cards";

/// What is being played.
#[derive(Clone, Debug)]
pub enum Playing {
    Freeplay { level: LevelId, learning: bool },
    Daily { date: String, scored: bool },
}

/// The learner, as a run is dealt for them.
#[derive(Clone, Copy)]
pub struct Reader {
    pub instrument: Instrument,
    pub range: Option<VoiceRange>,
    pub input: Input,
}

impl Playing {
    pub fn prompts(&self, reader: Reader, cards: &[CardRow], cx: &mut Cx<App>) -> Vec<Prompt> {
        match self {
            Playing::Freeplay { level, .. } => {
                // A fresh seed: freeplay runs differ, only the daily run is fixed.
                let mut seed = (cx.random() * 2_147_483_647.0).floor() as i32;
                let mut rand = move || kit::js::mulberry32(&mut seed);
                deal_run(*level, FREEPLAY_PROMPTS, &mut rand, reader.instrument, reader.range, cards, cx.clock)
            }
            Playing::Daily { date, .. } => daily_run(date, reader.instrument, reader.range),
        }
    }
}

/// The timer the run's state asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Timer {
    None,
    Beat(u8),
    Shown(usize),
    Window(f64),
    Feedback(usize, Option<u32>, bool),
}

#[derive(Clone, Copy, PartialEq)]
enum Focus {
    Start,
    Sheet,
    End,
    Wait,
}

fn focus_of(stage: &Stage) -> Focus {
    match stage {
        Stage::Ready => Focus::Start,
        Stage::Countdown { .. } | Stage::Asking(_) | Stage::Feedback(_) => Focus::Sheet,
        Stage::Saving { .. } => Focus::Wait,
        _ => Focus::End,
    }
}

pub struct Run {
    pub playing: Playing,
    pub state: State,
    /// Which run of the screen this is: a message of another is late.
    pub id: u32,
    timer: Timer,
    serial: u32,
    paused: bool,
    focus: Option<Focus>,
    reviewed: bool,
    pub line: Option<BoardLine>,
}

impl Run {
    pub fn new(id: u32, playing: Playing, reader: Reader, cards: &[CardRow], cx: &mut Cx<App>) -> Self {
        let prompts = playing.prompts(reader, cards, cx);
        let (mode, scored, learning) = match &playing {
            // A Learning run is never scored (its retries make it incomparable), so it keeps no best.
            Playing::Freeplay { learning, .. } => (Mode::Freeplay, !learning, *learning),
            Playing::Daily { scored, .. } => (Mode::Daily, *scored, false),
        };
        // A singer's run skips the chord prompts whatever the input.
        let mic = reader.input == Input::Mic || reader.instrument == Instrument::Voice;
        let state = State::new(Options { prompts, mode, scored, mic, instrument: reader.instrument, learning });
        Self {
            playing,
            state,
            id,
            timer: Timer::None,
            serial: 0,
            paused: false,
            focus: None,
            reviewed: false,
            line: None,
        }
    }

    /// Keeps timers, focus and the input in step with the state.
    pub fn settle(&mut self, reader: Reader, paused: bool, clock: &ActivityClock, cx: &mut Cx<App>) {
        let mic = reader.input == Input::Mic || reader.instrument == Instrument::Voice;
        self.step(Event::Input { mic }, clock, cx);
        // A dialog paused the run: once it closes, the prompt is drawn and timed afresh.
        if self.paused && !paused {
            self.step(Event::Resume, clock, cx);
        }
        self.paused = paused;
        let timer = match &self.state.stage {
            Stage::Countdown { beat } if !paused => Timer::Beat(*beat),
            Stage::Asking(a) => match (a.shown_at, a.window_at) {
                (None, _) if !paused => Timer::Shown(a.index),
                (Some(_), Some(at)) => Timer::Window(at),
                _ => Timer::None,
            },
            Stage::Feedback(f) if !paused => Timer::Feedback(f.index, f.misses, f.right == Some(false)),
            _ => Timer::None,
        };
        if timer != self.timer {
            self.timer = timer;
            self.serial += 1;
            let (id, serial) = (self.id, self.serial);
            match timer {
                Timer::None => {}
                Timer::Beat(_) => cx.later(BEAT_MS, app(Msg::Timer(id, serial))),
                Timer::Shown(_) => cx.later(PAINT_MS, app(Msg::Timer(id, serial))),
                Timer::Window(at) => cx.later((at + CHORD_WINDOW_MS - cx.now).max(0.0), app(Msg::Timer(id, serial))),
                Timer::Feedback(_, _, miss) => {
                    let wait = if miss { MISS_FEEDBACK_MS } else { FEEDBACK_MS };
                    cx.later(wait, app(Msg::Timer(id, serial)));
                }
            }
        }
        let focus = focus_of(&self.state.stage);
        if self.focus != Some(focus) {
            self.focus = Some(focus);
            match focus {
                Focus::Start => cx.focus("#rmm-sprint-start"),
                Focus::Sheet => cx.focus("#rmm-sprint-sheet"),
                Focus::End => cx.focus("#rmm-sprint-end"),
                Focus::Wait => {}
            }
        }
    }

    pub fn timer(&mut self, serial: u32, clock: &ActivityClock, cx: &mut Cx<App>) {
        if serial != self.serial {
            return;
        }
        let event = match self.timer {
            Timer::None => return,
            Timer::Beat(_) => Event::Tick,
            Timer::Shown(_) => Event::Shown { at: cx.now },
            Timer::Window(at) => Event::Close { at: at + CHORD_WINDOW_MS },
            Timer::Feedback(..) => Event::Next,
        };
        self.step(event, clock, cx);
    }

    pub fn note(&mut self, note: NoteEvent, clock: &ActivityClock, cx: &mut Cx<App>) {
        if !self.paused {
            self.step(Event::Note { note }, clock, cx);
        }
    }

    /// Start was pressed.
    pub fn start(&mut self, clock: &mut ActivityClock, cx: &mut Cx<App>) {
        if self.state.stage != Stage::Ready {
            return;
        }
        if self.state.run.scored
            && let Playing::Daily { date, .. } = &self.playing
        {
            // The scored daily run is recorded as it starts, so leaving it does not deal it again.
            cx.tell("POST", saver::DAILY_START, Some(&StartBody { date }));
        }
        // The run's length, for the practice log, counts from Start.
        clock.begin_activity(cx.now);
        cx.later(0.0, App::Keys(keyboard::Msg::Measure));
        self.step(Event::Start, clock, cx);
    }

    pub fn again(&mut self, reader: Reader, cards: &[CardRow], clock: &ActivityClock, cx: &mut Cx<App>) {
        if !self.state.finished() {
            return;
        }
        let prompts = self.playing.prompts(reader, cards, cx);
        self.reviewed = false;
        self.step(Event::Again { prompts }, clock, cx);
    }

    /// One event to the machine, and what it asks for.
    pub fn step(&mut self, event: Event, clock: &ActivityClock, cx: &mut Cx<App>) {
        for effect in self.state.step(event) {
            let Effect::Save { attempt, results, .. } = effect else { continue };
            let id = self.id;
            let duration_ms = clock.activity_duration_ms(cx.now);
            let then = move |answer| app(Msg::Saved(id, attempt, answer));
            match &self.playing {
                Playing::Freeplay { level, .. } => cx.send(
                    "POST",
                    saver::FREEPLAY,
                    Some(&FreeplayBody { level: *level, results: &results, duration_ms }),
                    then,
                ),
                Playing::Daily { date, .. } => {
                    cx.send("POST", saver::DAILY, Some(&DailyBody { date, results: &results, duration_ms }), then)
                }
            }
        }
        self.review(clock, cx);
    }

    /// A finished freeplay run posts what it taught the scheduler, once, apart from its own save.
    fn review(&mut self, clock: &ActivityClock, cx: &mut Cx<App>) {
        let over = !self.state.in_run() && self.state.stage != Stage::Ready;
        if self.reviewed || !over || self.state.run.mode != Mode::Freeplay {
            return;
        }
        self.reviewed = true;
        let reviews: Vec<ReviewInput> = reviews_of_run(&self.state.run.prompts, &self.state.run.results);
        if reviews.is_empty() {
            return;
        }
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Batch {
            reviews: Vec<ReviewInput>,
            #[serde(skip_serializing_if = "Option::is_none")]
            duration_ms: Option<f64>,
        }
        let body = Batch { reviews, duration_ms: clock.activity_duration_ms(cx.now) };
        cx.send("POST", CARDS, Some(&body), |answer| app(Msg::Reviewed(answer)));
    }

    /// The daily save's answer may carry where the run stands on the board.
    pub fn board(&mut self, board: crate::engine::sprint::social::BoardMe) {
        let Playing::Daily { date, scored: true } = &self.playing else { return };
        let Stage::Saving { summary, .. } = self.state.stage else { return };
        let preview = daily_payload(
            date,
            summary.score,
            summary.avg_ms.map(|ms| ms as f64),
            summary.played,
            summary.skipped,
            &self.state.run.results,
        );
        self.line = Some(BoardLine::new(date.clone(), board, Some(preview)));
    }

    fn count(&self, index: usize) -> String {
        t().with(
            "sprint-count",
            "Prompt {{n}} of {{total}}",
            &[("n", &(index + 1)), ("total", &self.state.run.prompts.len())],
        )
        .into_owned()
    }

    pub fn view(&self, s: &Shared, reader: Reader, clock_ms: f64) -> Html {
        let t = t();
        let guitar = reader.instrument == Instrument::Guitar;
        let range = reader.range.unwrap_or(DEFAULT_VOICE_RANGE);
        let low_card =
            guitar || (reader.instrument == Instrument::Voice && staff_card_range(range) == StaffCardRange::Low);
        let ready_box = if low_card {
            "flex aspect-[200/117] w-full flex-col items-center justify-center gap-3"
        } else {
            "flex aspect-[200/102] w-full flex-col items-center justify-center gap-3"
        };
        let result_box = if low_card {
            "flex aspect-[200/117] w-full items-center justify-center p-4 text-center"
        } else {
            "flex aspect-[200/102] w-full items-center justify-center p-4 text-center"
        };
        let run = &self.state.run;
        let mut line: Vec<String> = Vec::new();
        let mut said = String::new();
        let mut shown_count = String::new();
        let mut line_key = String::new();
        let sheet = match &self.state.stage {
            Stage::Ready | Stage::Countdown { .. } => {
                let beat = match self.state.stage {
                    Stage::Countdown { beat } => Some(beat),
                    _ => None,
                };
                if beat.is_some() {
                    said = t.s("sprint-ready-line", "The first prompt is coming.").to_owned();
                    line.push(said.clone());
                }
                html! {
                    div data-key="ready" {
                        div class=(ready_box) {
                            p class="rmm-display text-[2.5rem] leading-[3rem] text-app-text" { (t.s("sprint-ready", "Ready")) }
                            p aria-hidden="true" class="flex gap-3" {
                                @for b in 0..3u8 {
                                    span class=(if beat.is_some_and(|at| b <= at) { "h-2 w-2 rounded-full bg-app-text" } else { "h-2 w-2 rounded-full bg-app-border" }) {}
                                }
                            }
                        }
                        div aria-hidden="true" class="h-9" {}
                    }
                }
            }
            Stage::Asking(_) | Stage::Feedback(_) => {
                let (index, asking, feedback) = match &self.state.stage {
                    Stage::Asking(a) => (a.index, Some(a), None),
                    Stage::Feedback(f) => (f.index, None, Some(f)),
                    _ => (0, None, None),
                };
                shown_count = self.count(index);
                match run.prompts.get(index) {
                    None => html! {},
                    Some(prompt) => {
                        let right = feedback.is_some_and(|f| f.right.unwrap_or(f.result.correct));
                        let targets = run.targets.get(index).map_or(&[][..], Vec::as_slice);
                        // The wrong note against the written one: what to draw, and what to say.
                        let wrong = feedback.filter(|_| !right).and_then(|f| {
                            miss(prompt, targets, &f.played, reader.instrument, reader.input == Input::Midi)
                        });
                        let names: Vec<String> = prompt.notes.iter().map(sheet_note_name).collect();
                        let names = intl::note_list(&names);
                        if let Some(a) = asking {
                            line.push(text::ask_hint(prompt, reader.input == Input::Midi, a.too_few).to_owned());
                            if a.shown_at.is_some() && a.got.is_empty() {
                                said = shown_count.clone();
                            }
                        } else if let Some(f) = feedback {
                            // The note the learner missed, named with its octave.
                            let missed = (prompt.notes.len().saturating_sub(1)).min(f.played.len().saturating_sub(1));
                            let exact = match (prompt.notes.get(missed), targets.get(missed)) {
                                (Some(n), Some(&target)) => {
                                    format!("{}{}", sheet_note_name(n), target.div_euclid(12) - 1)
                                }
                                _ => String::new(),
                            };
                            line = text::feedback_parts(f, &names, &exact, wrong.as_ref().map(|m| &m.facts));
                            said = line.join(" ");
                            line_key = format!("fb:{index}:{}", f.misses.unwrap_or(0));
                        }
                        let label = text::prompt_label(prompt, feedback.is_some(), &names);
                        sheet::view(&Sheet {
                            clef: prompt.clef,
                            notes: &prompt.notes,
                            bar: prompt.kind == Kind::Bar,
                            now: asking.filter(|_| prompt.kind == Kind::Bar).map(|a| a.got.len()),
                            state: match (asking, right) {
                                (Some(_), _) => CardState::Ask,
                                (None, true) => CardState::Right,
                                (None, false) => CardState::Wrong,
                            },
                            label: &label,
                            low: low_card,
                            octave_clef: guitar || prompt.octave_clef,
                            played: wrong.as_ref().map(|m| (m.heads.as_slice(), m.dx)),
                        })
                    }
                }
            }
            Stage::Complete { summary, .. }
            | Stage::Saving { summary, .. }
            | Stage::Saved { summary }
            | Stage::Failed { summary, .. }
            | Stage::SignedOut { summary } => {
                let result = text::result_sentence(summary);
                let kept = text::save_sentence(&self.state.stage);
                said = format!("{result} {kept}");
                line.push(kept.to_owned());
                html! {
                    div data-key="result" {
                        div class=(result_box) { p class="text-base leading-6 text-app-text" { (result) } }
                        div aria-hidden="true" class="h-9" {}
                    }
                }
            }
        };
        let answers = if self.state.finished() || matches!(self.state.stage, Stage::Saving { .. }) {
            html! {
                div class="rmm-sheet flex h-full flex-col items-center justify-center gap-3 p-4" data-key="end" {
                    @if matches!(self.state.stage, Stage::Failed { .. }) {
                        button type="button" id="rmm-sprint-end" data-do=(act(&app(Msg::Retry))) class=(PRIMARY) {
                            (t.s("retry", "Try again"))
                        }
                    } @else {
                        button type="button" id="rmm-sprint-end" data-do=(act(&app(Msg::Again)))
                            disabled[matches!(self.state.stage, Stage::Saving { .. })] class=(PRIMARY) {
                            (t.s("sprint-again", "Play again"))
                        }
                    }
                    @if matches!(self.state.stage, Stage::SignedOut { .. }) {
                        a href="/login?callbackURL=%2Frmhmusic%2Fsprint" class=(SECONDARY) { (t.s("sign-in", "Sign in")) }
                    }
                    button type="button" data-do=(act(&app(Msg::Choose))) class=(SECONDARY) {
                        (t.s("sprint-choose", "Choose another"))
                    }
                }
            }
        } else if self.state.stage == Stage::Ready {
            html! {
                div class="rmm-sheet flex h-full items-center justify-center p-4" data-key="start" {
                    button type="button" id="rmm-sprint-start" data-do=(act(&app(Msg::Start))) class=(PRIMARY) {
                        (t.s("sprint-start", "Start"))
                    }
                }
            }
        } else if matches!(reader.input, Input::Mic | Input::Midi) {
            html! { div class="h-full" data-key="device" { (input::device_region(s, reader.input)) } }
        } else if reader.input == Input::Keys {
            html! {
                div class="rmm-sheet flex h-full items-center justify-center p-4 text-center" data-key="computer" {
                    p class="text-sm leading-6 text-app-text-muted" {
                        (t.s("flash-keys-region", "Your computer keys are a piano: A, S, D, F, G, H, J and K play C, D, E, F, G, A, B and C."))
                    }
                }
            }
        } else {
            s.keys.view(s, "-mx-2 max-[332px]:-mx-3.5 sm:mx-0")
        };
        let chords_skipped = run.mic && run.prompts.iter().any(|p| p.kind == Kind::Chord);
        html! {
            div class="space-y-4" data-key="run" {
                section id="rmm-sprint-sheet" tabindex="-1" aria-label=(t.s("sprint-sheet", "The prompt"))
                    class="rmm-sheet space-y-2 p-5 text-center sm:p-6" {
                    // Keyed by their text: a new line is a new node, so nothing is reported as a layout shift.
                    p data-key={ "count:" (shown_count) } class="h-6 text-sm leading-6 text-app-text-muted" { (shown_count) }
                    div class="mx-auto w-full max-w-72 sm:max-w-80" { (sheet) }
                    p data-key={ "line:" (if line_key.is_empty() { line.join(" ") } else { line_key }) }
                        class="min-h-12 text-sm leading-6 text-app-text-muted" {
                        @if matches!(self.state.stage, Stage::Feedback(_)) {
                            @for part in &line { span class="block" { (part) } }
                        } @else {
                            (line.join(" "))
                        }
                    }
                    p role="status" class="sr-only" { (said) }
                }
                div class="rmm-input-region" { (answers) }
                p class="min-h-6 text-sm leading-6 text-app-text-muted" {
                    @if chords_skipped {
                        (t.s("sprint-mic-chords-skipped", "Chords are skipped: the microphone hears one note at a time."))
                    }
                }
                @if matches!(self.state.stage, Stage::Saved { .. }) && let Some(board) = &self.line {
                    (board.view(&utc_date(clock_ms), board_wrap, board_share))
                }
            }
        }
    }
}
