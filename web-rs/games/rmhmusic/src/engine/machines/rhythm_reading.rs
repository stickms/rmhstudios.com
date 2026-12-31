//! `machines/rhythm-reading.ts`: written one-bar patterns, each listened to once, then tapped after a count-in of one
//! bar, scored and shown again. The lesson's score is the mean of each pattern's first attempt.

use serde::{Deserialize, Serialize};

use crate::engine::scoring::onsets::{OnsetScore, OnsetWindow, onset_score};
use crate::engine::scoring::stars::stars_for;
use crate::engine::scoring::timing::{ZERO_MS, effective_latency_ms};
use crate::engine::theory::rhythm::{RhythmPattern, bar_ms, beat_ms, meter_beats, onset_times_ms};

use super::CompleteOutcome;
pub use super::tap_beat::tail_ms;

/// A pattern passes at this score.
pub const PASS_SCORE: f64 = 70.0;
pub use crate::engine::content::rhythm_patterns::RHYTHM_READ_BPM as BPM;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Notice {
    NoAudio,
    Lost,
}

/// One tapped attempt, scored.
#[derive(Clone, Debug, PartialEq)]
pub struct Attempt {
    pub scored: OnsetScore,
    /// Each extra tap as a beat of the bar (0 is the first).
    pub extra_beats: Vec<f64>,
    pub passed: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Progress {
    pub index: usize,
    /// Attempts at this pattern that missed.
    pub misses: u32,
    /// The first attempt's score of each pattern done so far.
    pub scores: Vec<f64>,
    pub heard: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Asking { notice: Option<Notice> },
    Listening,
    Preparing,
    CountingIn { beat: i32 },
    Tapping { beat: i32, taps: Vec<f64> },
    Feedback { attempt: Box<Attempt> },
    Saving { attempt: u32, score: f64 },
    Saved { score: f64, stars: u8 },
    Failed { attempt: u32, score: f64 },
    SignedOut { score: f64 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub token: u32,
    pub at: Progress,
    pub kind: Kind,
}

impl Default for State {
    fn default() -> Self {
        Self { token: 0, at: Progress::default(), kind: Kind::Asking { notice: None } }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Event {
    Listen,
    Played { token: u32, ok: bool },
    Begin,
    Prepared { token: u32, ok: bool },
    Beat { token: u32, beat: i32 },
    Tap { time: f64 },
    Finished { token: u32, bar_start: f64 },
    Lost { token: u32 },
    Next,
    Answered { attempt: u32, outcome: CompleteOutcome },
    Retry,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Effect {
    Play { token: u32, index: usize },
    Prepare { token: u32, index: usize },
    StopAudio,
    Complete { attempt: u32, score: f64, stars: u8 },
}

/// The click that is the last one of the run: the count-in's and the bar's.
pub fn run_clicks(pattern: &RhythmPattern) -> usize {
    2 * meter_beats(pattern.meter) as usize
}

/// What ends a run: `Finished` with the bar's first beat, or `Lost` when clicks are missing.
pub fn finish_event(token: u32, beats: &[f64], skipped: u32, pattern: &RhythmPattern) -> Event {
    let n = meter_beats(pattern.meter) as usize;
    match beats.get(n) {
        Some(&bar_start) if skipped == 0 && beats.len() == 2 * n && beats.iter().all(|b| b.is_finite()) => {
            Event::Finished { token, bar_start }
        }
        _ => Event::Lost { token },
    }
}

/// The mean of the first attempts, whole.
pub fn lesson_score(scores: &[f64], total: usize) -> f64 {
    if total == 0 {
        return 0.0;
    }
    let sum = scores.iter().fold(0.0, |a, &b| a + if b.is_finite() { b } else { 0.0 });
    (sum / total as f64 + 0.5).floor().clamp(0.0, 100.0)
}

impl State {
    /// Whether a run is under way and sound is wanted.
    pub fn is_live(&self) -> bool {
        matches!(self.kind, Kind::Listening | Kind::Preparing | Kind::CountingIn { .. } | Kind::Tapping { .. })
    }

    /// `latency_ms` is the profile's; `learning` brings a missed pattern back.
    pub fn step(&mut self, event: Event, patterns: &[RhythmPattern], latency_ms: f64, learning: bool) -> Vec<Effect> {
        let token = self.token;
        let index = self.at.index;
        match event {
            Event::Listen => {
                if matches!(self.kind, Kind::Asking { .. }) {
                    self.token += 1;
                    self.kind = Kind::Listening;
                    return vec![Effect::Play { token: self.token, index }];
                }
            }
            Event::Played { token: run, ok } => {
                if self.kind == Kind::Listening && run == token {
                    if ok {
                        self.at.heard = true;
                        self.kind = Kind::Asking { notice: None };
                    } else {
                        self.kind = Kind::Asking { notice: Some(Notice::NoAudio) };
                        return vec![Effect::StopAudio];
                    }
                }
            }
            Event::Begin => {
                if matches!(self.kind, Kind::Asking { .. }) && self.at.heard {
                    self.token += 1;
                    self.kind = Kind::Preparing;
                    return vec![Effect::Prepare { token: self.token, index }];
                }
            }
            Event::Prepared { token: run, ok } => {
                if self.kind == Kind::Preparing && run == token {
                    if ok {
                        self.kind = Kind::CountingIn { beat: -1 };
                    } else {
                        self.kind = Kind::Asking { notice: Some(Notice::NoAudio) };
                        return vec![Effect::StopAudio];
                    }
                }
            }
            Event::Beat { token: run, beat: heard } => {
                let Some(pattern) = patterns.get(index) else { return Vec::new() };
                let n = meter_beats(pattern.meter) as i32;
                if run != token {
                    return Vec::new();
                }
                match &mut self.kind {
                    Kind::CountingIn { beat } => {
                        if heard >= n - 1 {
                            self.kind = Kind::Tapping { beat: (heard - n).max(-1), taps: Vec::new() };
                        } else if heard > *beat {
                            *beat = heard;
                        }
                    }
                    Kind::Tapping { beat, .. } => *beat = (*beat).max((heard - n).min(n - 1)),
                    _ => {}
                }
            }
            Event::Tap { time } => {
                if let Kind::Tapping { taps, .. } = &mut self.kind
                    && time.is_finite()
                {
                    taps.push(time);
                }
            }
            Event::Finished { token: run, bar_start } => {
                let Kind::Tapping { taps, .. } = &self.kind else { return Vec::new() };
                if run != token {
                    return Vec::new();
                }
                let pattern = match patterns.get(index) {
                    Some(pattern) if bar_start.is_finite() => pattern,
                    _ => return self.step(Event::Lost { token: run }, patterns, latency_ms, learning),
                };
                let expected = onset_times_ms(pattern, BPM, bar_start);
                let window =
                    OnsetWindow { from_ms: bar_start - ZERO_MS, to_ms: bar_start + bar_ms(pattern, BPM) + ZERO_MS };
                let scored = onset_score(&expected, taps, effective_latency_ms(latency_ms), Some(window));
                let per = beat_ms(BPM);
                let extra_beats = scored.extras.iter().map(|t| (t - bar_start) / per).collect();
                // Only the first attempt at a pattern scores.
                if self.at.scores.len() <= index {
                    self.at.scores.push(scored.score);
                }
                let passed = scored.score >= PASS_SCORE;
                self.kind = Kind::Feedback { attempt: Box::new(Attempt { scored, extra_beats, passed }) };
                return vec![Effect::StopAudio];
            }
            Event::Lost { token: run } => {
                if self.is_live() && run == token {
                    self.kind = Kind::Asking { notice: Some(Notice::Lost) };
                    return vec![Effect::StopAudio];
                }
            }
            Event::Next => {
                let Kind::Feedback { attempt } = &self.kind else { return Vec::new() };
                if !attempt.passed && learning {
                    self.at.misses += 1;
                    // It has been heard; it is tapped again straight away.
                    self.at.heard = true;
                    self.kind = Kind::Asking { notice: None };
                } else if index + 1 < patterns.len() {
                    self.at.index += 1;
                    self.at.misses = 0;
                    self.at.heard = false;
                    self.kind = Kind::Asking { notice: None };
                } else {
                    let score = lesson_score(&self.at.scores, patterns.len());
                    self.kind = Kind::Saving { attempt: 1, score };
                    return vec![Effect::Complete { attempt: 1, score, stars: stars_for(score) }];
                }
            }
            Event::Answered { attempt, outcome } => {
                let Kind::Saving { attempt: mine, score } = self.kind else { return Vec::new() };
                if mine != attempt {
                    return Vec::new();
                }
                self.kind = match outcome {
                    CompleteOutcome::Saved => Kind::Saved { score, stars: stars_for(score) },
                    CompleteOutcome::Unauthorized => Kind::SignedOut { score },
                    CompleteOutcome::Failed | CompleteOutcome::Invalid => Kind::Failed { attempt, score },
                };
            }
            Event::Retry => {
                let Kind::Failed { attempt, score } = self.kind else { return Vec::new() };
                let attempt = attempt + 1;
                self.kind = Kind::Saving { attempt, score };
                return vec![Effect::Complete { attempt, score, stars: stars_for(score) }];
            }
        }
        Vec::new()
    }
}
