//! `songs/scoring.ts`: the score of a run, which the server recomputes from the same per-note results.

use serde::{Deserialize, Serialize};

use super::score::{Song, notes_of};
use crate::engine::scoring::stars::{score_from_points, stars_for};
use crate::engine::scoring::timing::{EXTRA_TAP_COST, PERFECT_MS, ZERO_MS};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Wait,
    Play,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Wait => "wait",
            Self::Play => "play",
        }
    }
}

/// Taken off a mic note's time while the latency is the uncalibrated default.
pub const MIC_ONSET_MS: f64 = 60.0;
/// The most wrong notes counted against one note.
pub const MAX_WRONG: i32 = 99;

pub fn wait_points(wrong: i32) -> f64 {
    match wrong {
        0 => 100.0,
        1 => 50.0,
        _ => 0.0,
    }
}

pub fn timing_points(off_ms: f64) -> f64 {
    if !off_ms.is_finite() {
        return 0.0;
    }
    let d = off_ms.abs();
    if d <= PERFECT_MS {
        100.0
    } else if d >= ZERO_MS {
        0.0
    } else {
        (100.0 * (ZERO_MS - d)) / (ZERO_MS - PERFECT_MS)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Right,
    Wrong,
    Missed,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayNote {
    pub outcome: Outcome,
    /// How far from its beat (ms); null when missed.
    pub off_ms: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    pub score: f64,
    pub stars: u8,
    pub right: usize,
    pub total: usize,
    pub early: usize,
    pub late: usize,
    pub wrong: usize,
    pub missed: usize,
    pub extras: i32,
}

pub fn summarize_wait(wrong: &[i32]) -> Summary {
    let points: Vec<f64> = wrong.iter().map(|&w| wait_points(w)).collect();
    let score = score_from_points(&points);
    let right = wrong.iter().filter(|&&w| w == 0).count();
    Summary {
        score,
        stars: stars_for(score),
        right,
        total: wrong.len(),
        wrong: wrong.len() - right,
        ..Summary::default()
    }
}

pub fn summarize_play(notes: &[PlayNote], extras: i32) -> Summary {
    let mut out = Summary { total: notes.len(), extras: extras.max(0), ..Summary::default() };
    let mut points = 0.0;
    for n in notes {
        match (n.outcome, n.off_ms) {
            (Outcome::Right, Some(off)) => {
                out.right += 1;
                points += timing_points(off);
                if off < -PERFECT_MS {
                    out.early += 1;
                } else if off > PERFECT_MS {
                    out.late += 1;
                }
            }
            (Outcome::Wrong, _) => out.wrong += 1,
            _ => out.missed += 1,
        }
    }
    if !notes.is_empty() {
        let mean = (points - f64::from(out.extras) * EXTRA_TAP_COST * 100.0) / notes.len() as f64;
        out.score = f64::from(kit::js::round(mean)).clamp(0.0, 100.0);
    }
    out.stars = stars_for(out.score);
    out
}

/// A finished run as the game sends it to be kept. Only written in the page: `kit::json` cannot read a tagged enum
/// (it is read back by the tests alone, with `serde_json`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "lowercase")]
pub enum Record {
    Wait { wrong: Vec<i32> },
    Play { notes: Vec<PlayNote>, extras: i32 },
}

/// The server's check, here for the tests to hold the two to it: None when it is no possible run of the song.
pub fn check_run(song: &Song, run: &Record) -> Option<Summary> {
    let n = notes_of(song).len();
    match run {
        Record::Wait { wrong } => {
            (wrong.len() == n && wrong.iter().all(|w| (0..=MAX_WRONG).contains(w))).then(|| summarize_wait(wrong))
        }
        Record::Play { notes, extras } => {
            let possible = |r: &PlayNote| match (r.outcome, r.off_ms) {
                (Outcome::Missed, off) => off.is_none(),
                (_, off) => off.is_some_and(|o| o.is_finite() && o.abs() <= ZERO_MS),
            };
            (notes.len() == n && *extras >= 0 && *extras as usize <= 4 * n && notes.iter().all(possible))
                .then(|| summarize_play(notes, *extras))
        }
    }
}
