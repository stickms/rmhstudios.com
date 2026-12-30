//! `sprint/machine.ts`: one run of the sight reading game. The state has the TypeScript's names, so that the two can be
//! compared; an event that does not apply changes nothing.

use serde::{Deserialize, Serialize};

use super::generate::{Prompt, prompt_midis};
use super::levels::{Kind, LevelId, mic_allowed};
use super::scoring::{PromptResult, Summary, prompt_points, summarize};
use crate::engine::input::events::{NoteEvent, Source};
use crate::engine::theory::chords::{is_chord_attempt, pitch_classes};
use crate::engine::learn::schemas::Instrument;

/// `input/chord-window.ts`: from the first note, the time the others have to arrive.
pub const CHORD_WINDOW_MS: f64 = 600.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    Freeplay,
    Daily,
}

/// How a save ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    Saved,
    Unauthorized,
    Failed,
    Invalid,
    Unsaved,
    AlreadyScored,
}

/// Why a finished run was not kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    Practice,
    Learning,
    Empty,
    Unsaved,
    AlreadyScored,
}

/// What every state carries: the run and what has been answered so far.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Run {
    pub mode: Mode,
    pub prompts: Vec<Prompt>,
    /// Each prompt's sounding pitches on the learner's instrument.
    pub targets: Vec<Vec<i32>>,
    pub instrument: Instrument,
    /// Whether this run's result is saved (false: a daily replay).
    pub scored: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub learning: bool,
    /// The input is the microphone (chords are skipped). Fixed while a run is under way.
    pub mic: bool,
    pub results: Vec<PromptResult>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Asking {
    pub index: usize,
    /// When the prompt was drawn; `null` until then (nothing answers).
    pub shown_at: Option<f64>,
    /// Chord: the notes in the open window. Bar: the notes played right so far.
    pub got: Vec<i32>,
    /// Bar: when each note in `got` was played. Chord: when the last note went in.
    pub times: Vec<f64>,
    /// Chord: when the open window opened.
    pub window_at: Option<f64>,
    /// Chord: windows closed with too few notes on this prompt.
    pub too_few: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub misses: Option<u32>,
}

impl Asking {
    fn fresh(index: usize) -> Self {
        Self { index, shown_at: None, got: Vec::new(), times: Vec::new(), window_at: None, too_few: 0, misses: None }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Feedback {
    pub index: usize,
    /// The prompt's first attempt's result.
    pub result: PromptResult,
    pub played: Vec<i32>,
    /// Wrong only by the octave.
    pub octave_off: bool,
    /// Learning mode: THIS attempt was right.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub right: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub misses: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Stage {
    Ready,
    Countdown { beat: u8 },
    Asking(Asking),
    Feedback(Feedback),
    Complete { summary: Summary, why: Why },
    Saving { summary: Summary, attempt: u32 },
    Saved { summary: Summary },
    Failed { summary: Summary, attempt: u32 },
    SignedOut { summary: Summary },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct State {
    #[serde(flatten)]
    pub run: Run,
    #[serde(flatten)]
    pub stage: Stage,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Event {
    Start,
    Tick,
    Shown { at: f64 },
    Resume,
    Note { note: NoteEvent },
    Close { at: f64 },
    Input { mic: bool },
    Next,
    Answered { attempt: u32, outcome: Outcome },
    Retry,
    Again { prompts: Vec<Prompt> },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Effect {
    Complete { mode: Mode, scored: bool, summary: Summary },
    Save { mode: Mode, attempt: u32, summary: Summary, results: Vec<PromptResult> },
}

pub struct Options {
    pub prompts: Vec<Prompt>,
    pub mode: Mode,
    pub scored: bool,
    pub mic: bool,
    pub instrument: Instrument,
    /// Honoured only for an unscored freeplay run.
    pub learning: bool,
}

fn targets(prompts: &[Prompt], instrument: Instrument) -> Vec<Vec<i32>> {
    prompts.iter().map(|p| prompt_midis(p, instrument)).collect()
}

fn pc(m: i32) -> i32 {
    m.rem_euclid(12)
}

/// Whether a struck note is the wanted one: the exact pitch on MIDI, any octave otherwise.
pub fn same_note(source: Source, played: i32, wanted: i32) -> bool {
    if source == Source::Midi { played == wanted } else { pc(played) == pc(wanted) }
}

impl State {
    pub fn new(opts: Options) -> Self {
        let learning = opts.learning && opts.mode == Mode::Freeplay && !opts.scored;
        Self {
            run: Run {
                mode: opts.mode,
                targets: targets(&opts.prompts, opts.instrument),
                prompts: opts.prompts,
                instrument: opts.instrument,
                scored: opts.scored,
                learning,
                mic: opts.mic,
                results: Vec::new(),
            },
            stage: Stage::Ready,
        }
    }

    pub fn finished(&self) -> bool {
        matches!(
            self.stage,
            Stage::Complete { .. } | Stage::Saved { .. } | Stage::Failed { .. } | Stage::SignedOut { .. }
        )
    }

    /// From the count until the run ends.
    pub fn in_run(&self) -> bool {
        matches!(self.stage, Stage::Countdown { .. } | Stage::Asking(_) | Stage::Feedback(_))
    }

    pub fn step(&mut self, event: Event) -> Vec<Effect> {
        match event {
            Event::Start => {
                if self.stage == Stage::Ready {
                    self.stage = Stage::Countdown { beat: 0 };
                }
            }
            Event::Tick => {
                if let Stage::Countdown { beat } = self.stage {
                    if beat < 2 {
                        self.stage = Stage::Countdown { beat: beat + 1 };
                    } else {
                        return self.ask_from(0);
                    }
                }
            }
            Event::Shown { at } => {
                if let Stage::Asking(a) = &mut self.stage
                    && a.shown_at.is_none()
                    && at.is_finite()
                {
                    a.shown_at = Some(at);
                }
            }
            Event::Resume => {
                if let Stage::Asking(a) = &mut self.stage
                    && a.shown_at.is_some()
                {
                    // `{ ...s, ...freshPrompt }` keeps the misses.
                    *a = Asking { too_few: a.too_few, misses: a.misses, ..Asking::fresh(a.index) };
                }
            }
            Event::Note { note } => self.note(note),
            Event::Close { at } => {
                if let Stage::Asking(a) = &self.stage
                    && let Some(window) = a.window_at
                    && at.is_finite()
                    && at - window >= CHORD_WINDOW_MS
                {
                    self.close_window(window + CHORD_WINDOW_MS);
                }
            }
            Event::Input { mic } => {
                if self.run.mic != mic && (self.stage == Stage::Ready || self.finished()) {
                    self.run.mic = mic;
                }
            }
            Event::Next => {
                let Stage::Feedback(f) = &self.stage else { return Vec::new() };
                let (index, right, misses) = (f.index, f.right, f.misses);
                if self.run.learning && right == Some(false) {
                    let misses = Some(misses.unwrap_or(1));
                    self.stage = Stage::Asking(Asking { misses, ..Asking::fresh(index) });
                } else {
                    return self.ask_from(index + 1);
                }
            }
            Event::Answered { attempt, outcome } => {
                let Stage::Saving { summary, attempt: mine } = self.stage else { return Vec::new() };
                if mine != attempt {
                    return Vec::new();
                }
                self.stage = match outcome {
                    Outcome::Saved => Stage::Saved { summary },
                    Outcome::Unsaved => Stage::Complete { summary, why: Why::Unsaved },
                    Outcome::AlreadyScored => Stage::Complete { summary, why: Why::AlreadyScored },
                    Outcome::Unauthorized => Stage::SignedOut { summary },
                    Outcome::Failed | Outcome::Invalid => Stage::Failed { summary, attempt: mine },
                };
            }
            Event::Retry => {
                let Stage::Failed { summary, attempt } = self.stage else { return Vec::new() };
                let attempt = attempt + 1;
                self.stage = Stage::Saving { summary, attempt };
                return vec![Effect::Save { mode: self.run.mode, attempt, summary, results: self.run.results.clone() }];
            }
            Event::Again { prompts } => {
                if !self.finished() {
                    return Vec::new();
                }
                self.run.targets = targets(&prompts, self.run.instrument);
                self.run.prompts = prompts;
                if self.run.mode == Mode::Daily {
                    self.run.scored = false;
                }
                self.run.results = Vec::new();
                self.stage = Stage::Countdown { beat: 0 };
            }
        }
        Vec::new()
    }

    fn finish(&mut self) -> Vec<Effect> {
        let summary = summarize(&self.run.results);
        let (mode, scored) = (self.run.mode, self.run.scored);
        let complete = Effect::Complete { mode, scored, summary };
        if !scored || summary.played == 0 {
            let why = if summary.played == 0 {
                Why::Empty
            } else if self.run.learning {
                Why::Learning
            } else {
                Why::Practice
            };
            self.stage = Stage::Complete { summary, why };
            return vec![complete];
        }
        self.stage = Stage::Saving { summary, attempt: 1 };
        vec![complete, Effect::Save { mode, attempt: 1, summary, results: self.run.results.clone() }]
    }

    /// Ask prompt `index`, or, while the input is the microphone, skip the chords from there on, or end the run.
    fn ask_from(&mut self, index: usize) -> Vec<Effect> {
        let mut i = index;
        while let Some(p) = self.run.prompts.get(i) {
            if !self.run.mic || mic_allowed(p.kind) {
                self.stage = Stage::Asking(Asking::fresh(i));
                return Vec::new();
            }
            let skipped = PromptResult {
                level: p.level,
                kind: p.kind,
                correct: false,
                ms: None,
                note_ms: Vec::new(),
                points: 0.0,
                skipped: true,
            };
            self.run.results.push(skipped);
            i += 1;
        }
        self.finish()
    }

    fn answer(&mut self, correct: bool, at: f64, note_ms: Vec<f64>, played: Vec<i32>, octave_off: bool) {
        let Stage::Asking(a) = &self.stage else { return };
        let Some(p) = self.run.prompts.get(a.index) else { return };
        let Some(shown_at) = a.shown_at else { return };
        let index = a.index;
        let misses = a.misses.unwrap_or(0);
        if self.run.learning && misses > 0 {
            // A retry: the prompt's result stays its first attempt's.
            let Some(result) = self.run.results.last().cloned() else { return };
            let misses = Some(misses + u32::from(!correct));
            self.stage =
                Stage::Feedback(Feedback { index, result, played, octave_off, right: Some(correct), misses });
            return;
        }
        let ms = (at - shown_at).max(0.0);
        let result = PromptResult {
            level: p.level,
            kind: p.kind,
            correct,
            ms: Some(ms),
            note_ms,
            points: prompt_points(p.kind, ms, correct, p.notes.len()),
            skipped: false,
        };
        self.run.results.push(result.clone());
        let learning = self.run.learning;
        self.stage = Stage::Feedback(Feedback {
            index,
            result,
            played,
            octave_off,
            right: learning.then_some(correct),
            misses: learning.then_some(u32::from(!correct)),
        });
    }

    /// Right when the notes are exactly the chord (on the inverted level, its bass the lowest); another attempt is
    /// wrong; too few is not graded.
    fn close_window(&mut self, at: f64) {
        let Stage::Asking(a) = &mut self.stage else { return };
        let Some(p) = self.run.prompts.get(a.index) else { return };
        let Some(target) = self.run.targets.get(a.index) else { return };
        let bass_right = p.level != LevelId::Inversion
            || target.first().zip(a.got.iter().min()).is_some_and(|(&bass, &low)| pc(low) == pc(bass));
        let got = a.got.clone();
        if pitch_classes(target) == pitch_classes(&got) && bass_right {
            let at = a.times.last().copied().unwrap_or(at);
            self.answer(true, at, Vec::new(), got, false);
        } else if is_chord_attempt(&got) {
            self.answer(false, at, Vec::new(), got, false);
        } else {
            a.got.clear();
            a.times.clear();
            a.window_at = None;
            a.too_few += 1;
        }
    }

    fn note(&mut self, e: NoteEvent) {
        let Stage::Asking(a) = &mut self.stage else { return };
        let Some(p) = self.run.prompts.get(a.index) else { return };
        let Some(target) = self.run.targets.get(a.index) else { return };
        if !e.on || !e.time.is_finite() {
            return;
        }
        let Some(shown_at) = a.shown_at else { return };
        if e.time < shown_at || (e.source == Source::Mic && !mic_allowed(p.kind)) {
            return;
        }
        let at = e.time;
        match p.kind {
            Kind::Note | Kind::Accidental => {
                let want = target.first().copied();
                let right = want.is_some_and(|w| same_note(e.source, e.midi, w));
                let octave_off = !right && want.is_some_and(|w| pc(e.midi) == pc(w));
                self.answer(right, at, vec![at - shown_at], vec![e.midi], octave_off);
            }
            Kind::Bar => {
                if a.got.last() == Some(&e.midi) {
                    return;
                }
                let mut times = a.times.clone();
                times.push(at);
                let mut note_ms: Vec<f64> =
                    times.iter().enumerate().map(|(i, t)| t - if i == 0 { shown_at } else { times[i - 1] }).collect();
                let want = target.get(a.got.len()).copied();
                let mut got = a.got.clone();
                got.push(e.midi);
                if !want.is_some_and(|w| same_note(e.source, e.midi, w)) {
                    note_ms.pop();
                    let octave_off = want.is_some_and(|w| pc(e.midi) == pc(w));
                    self.answer(false, at, note_ms, got, octave_off);
                } else if got.len() < target.len() {
                    a.got = got;
                    a.times = times;
                } else {
                    self.answer(true, at, note_ms, got, false);
                }
            }
            Kind::Chord => {
                if let Some(window) = a.window_at
                    && at - window >= CHORD_WINDOW_MS
                {
                    self.close_window(window + CHORD_WINDOW_MS);
                }
                let Stage::Asking(a) = &mut self.stage else { return };
                if a.got.contains(&e.midi) {
                    return;
                }
                a.got.push(e.midi);
                a.times = vec![at];
                a.window_at = a.window_at.or(Some(at));
            }
        }
    }
}
