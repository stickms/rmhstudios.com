//! Sequence Sam (`lib/rmhbox/sequence-sam`): the pure rules and what the server and the page say.

use serde::{Deserialize, Serialize};

pub use super::rhyme_time::Ordered;
use crate::rng::Rng;

pub const PAD_COUNT: i64 = 4;
pub const START_LENGTH: i64 = 3;
pub const POINTS_PER_STEP: i64 = 100;
pub const MISS_POINTS_PER_STEP: i64 = 60;
pub const MAX_SPEED_BONUS: i64 = 50;
pub const MAX_MISSES: i64 = 2;
pub const DEFAULT_ROUNDS: i64 = 8;
pub const DEFAULT_RECALL_SECONDS: i64 = 20;
pub const DEFAULT_STEP_MS: i64 = 600;
pub const SHOW_LEAD_MS: u64 = 1500;
pub const RESULT_SECONDS: i64 = 6;
/// One low-to-high tone per pad (C4, E4, G4, C5).
pub const PAD_TONES_HZ: [f64; 4] = [262.0, 330.0, 392.0, 523.0];

fn js_round(value: f64) -> i64 {
    (value + 0.5).floor() as i64
}

pub fn length_for_round(round: i64) -> i64 {
    START_LENGTH + round.max(0)
}

pub fn lit_ms(step_ms: i64) -> i64 {
    js_round(step_ms as f64 * 0.7)
}

/// The same seed and length always give the same sequence; no pad three times in a row.
pub fn generate_sequence(seed: u32, length: i64) -> Vec<i64> {
    let mut rng = Rng(seed as i32);
    let mut steps: Vec<i64> = Vec::new();
    for i in 0..length.max(0) as usize {
        let mut pad = (rng.next_f64() * PAD_COUNT as f64).floor() as i64;
        if i >= 2 && steps[i - 1] == steps[i - 2] && pad == steps[i - 1] {
            let others: Vec<i64> = (0..PAD_COUNT).filter(|p| *p != pad).collect();
            pad = others[rng.index(others.len())];
        }
        steps.push(pad);
    }
    steps
}

pub struct Judgement {
    pub correct: bool,
    pub correct_steps: i64,
    pub complete: bool,
    pub finished: bool,
}

pub fn judge_tap(sequence: &[i64], so_far: i64, pad: i64) -> Judgement {
    let length = sequence.len() as i64;
    match sequence.get(so_far as usize) {
        None => Judgement { correct: false, correct_steps: so_far, complete: so_far >= length, finished: true },
        Some(expected) if *expected != pad => {
            Judgement { correct: false, correct_steps: so_far, complete: false, finished: true }
        }
        Some(_) => {
            let steps = so_far + 1;
            let complete = steps == length;
            Judgement { correct: true, correct_steps: steps, complete, finished: complete }
        }
    }
}

pub fn speed_bonus(elapsed_ms: i64, recall_seconds: i64) -> i64 {
    let total = recall_seconds * 1000;
    if total <= 0 {
        return 0;
    }
    let left = (1.0 - elapsed_ms.max(0) as f64 / total as f64).max(0.0);
    js_round(MAX_SPEED_BONUS as f64 * left)
}

/// Points and, inside them, the speed bonus.
pub fn score_round(length: i64, correct: i64, completed: bool, elapsed_ms: i64, recall_seconds: i64) -> (i64, i64) {
    if completed {
        let bonus = speed_bonus(elapsed_ms, recall_seconds);
        (POINTS_PER_STEP * length + bonus, bonus)
    } else {
        (MISS_POINTS_PER_STEP * correct.max(0), 0)
    }
}

pub fn is_out(misses: i64) -> bool {
    misses >= MAX_MISSES
}

pub fn match_is_over(rounds_played: i64, total_rounds: i64, players_in: i64) -> bool {
    rounds_played >= total_rounds || players_in <= 1
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Phase {
    /// Only the page's, before the first round.
    #[default]
    Waiting,
    Show,
    Recall,
    Result,
    /// Only the page's.
    GameOver,
}

/// One player's result for one round.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerResult {
    pub user_id: String,
    #[serde(default)]
    pub user_name: String,
    pub correct_steps: i64,
    pub completed: bool,
    pub points: i64,
    #[serde(default)]
    pub bonus: i64,
    #[serde(default)]
    pub elapsed_ms: Option<i64>,
    #[serde(default)]
    pub misses: i64,
    pub out: bool,
    pub new_total_score: i64,
}

/// A finished round: the only place its whole sequence leaves the server.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundResult {
    pub round_index: i64,
    pub length: i64,
    pub sequence: Vec<i64>,
    pub results: Vec<PlayerResult>,
}
