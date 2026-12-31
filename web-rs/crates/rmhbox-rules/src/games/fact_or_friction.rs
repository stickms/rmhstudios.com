//! Fact or Friction: what `server/rmhbox/minigames/fact-or-friction` and its screen say to each other.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::constants::{FF_EASY_MULTIPLIER, FF_HARD_MULTIPLIER, FF_MEDIUM_MULTIPLIER};

/// The pot's scale for a difficulty.
pub fn multiplier(difficulty: &str) -> f64 {
    match difficulty {
        "easy" => FF_EASY_MULTIPLIER,
        "hard" => FF_HARD_MULTIPLIER,
        _ => FF_MEDIUM_MULTIPLIER as f64,
    }
}

/// `Math.floor(value * multiplier)`.
pub fn scaled(value: i64, difficulty: &str) -> i64 {
    (value as f64 * multiplier(difficulty)).floor() as i64
}

/// A question as it is shown; the right answer is there only once it may be.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Question {
    pub question: String,
    pub options: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub correct_index: Option<i64>,
    pub category: String,
    pub difficulty: String,
    pub source: String,
}

/// One member's line in a reveal.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PlayerResult {
    pub user_id: String,
    pub user_name: String,
    pub selected_index: Option<i64>,
    pub selected_answer: Option<String>,
    pub is_correct: bool,
    pub pot_value_at_submission: i64,
    pub score_change: i64,
    pub speed_bonus: i64,
    pub new_total_score: i64,
    pub is_first: bool,
    pub passed: bool,
    pub timed_out: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Reveal {
    pub correct_index: i64,
    pub player_results: Vec<PlayerResult>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MyAnswer {
    pub selected_index: Option<i64>,
    pub pot_value_at_submission: i64,
    pub timed_out: bool,
}

/// `getStateForPlayer`, and for a spectator with no `myAnswer`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Snapshot {
    /// `QUESTION_REVEAL`, `ANSWER`, `ANSWER_REVEAL` or `PAUSE`.
    pub phase: String,
    pub current_question_index: i64,
    pub total_questions: i64,
    pub pot_value: i64,
    pub pot_start_value: i64,
    pub scores: BTreeMap<String, i64>,
    pub phase_started_at: f64,
    pub phase_ends_at: f64,
    pub answered_player_ids: Vec<String>,
    pub time_remaining: i64,
    pub paused: bool,
    pub reveal: Option<Reveal>,
    pub my_answer: Option<MyAnswer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub question: Option<Question>,
}

/// `FF_QUESTION`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct QuestionShown {
    #[serde(rename = "type")]
    pub kind: String,
    pub question_index: i64,
    pub total_questions: i64,
    pub question: Question,
    pub pot_value: i64,
    pub duration: i64,
}

/// `FF_ANSWER_PHASE`, and `FF_POT_TICK` which has no duration.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Pot {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: Option<i64>,
    pub pot_value: i64,
}

/// `FF_ANSWER_LOCKED`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Locked {
    #[serde(rename = "type")]
    pub kind: String,
    pub selected_index: Option<i64>,
    pub pot_value_at_submission: i64,
}

/// `FF_ANSWER_REVEAL`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Revealed {
    #[serde(rename = "type")]
    pub kind: String,
    pub question_index: i64,
    pub correct_index: i64,
    pub player_results: Vec<PlayerResult>,
    pub duration: i64,
}

/// `FF_PLAYER_ANSWERED`, `FF_SCORE_UPDATE`, `FF_ANSWER_REJECTED`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Note {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scores: Option<BTreeMap<String, i64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}
