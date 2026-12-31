//! `sprint/saver.ts` and `sprint.contract.ts`: where a result goes. The bodies are exactly the ones React sends; the
//! server recomputes the score from the per-prompt times.

use serde::{Deserialize, Serialize};

use super::levels::LevelId;
use super::machine::Outcome;
use super::scoring::PromptResult;
use super::social::BoardMe;

pub const OVERVIEW: &str = "/api/rmhmusic/sprint";
pub const FREEPLAY: &str = "/api/rmhmusic/sprint/freeplay";
pub const DAILY: &str = "/api/rmhmusic/sprint/daily";
pub const DAILY_START: &str = "/api/rmhmusic/sprint/daily-start";

/// Body of `POST /api/rmhmusic/sprint/freeplay`.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FreeplayBody<'a> {
    pub level: LevelId,
    pub results: &'a [PromptResult],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<f64>,
}

/// Body of `POST /api/rmhmusic/sprint/daily`: `date` is the UTC date the run was dealt on.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyBody<'a> {
    pub date: &'a str,
    pub results: &'a [PromptResult],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct StartBody<'a> {
    pub date: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Best {
    pub level: LevelId,
    pub best_score: f64,
    #[serde(default)]
    pub best_avg_ms: Option<f64>,
}

/// Where the asked date's challenge stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DailyState {
    Open,
    Started,
    Scored,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Overview {
    pub bests: Vec<Best>,
    pub daily: DailyState,
    pub streak: u32,
}

#[derive(Clone, Debug, Deserialize)]
struct DailySaved {
    outcome: Outcome,
    #[serde(default)]
    board: Option<BoardMe>,
}

/// A failed call as a save outcome.
pub fn failure(status: u16) -> Outcome {
    match status {
        401 => Outcome::Unauthorized,
        400 => Outcome::Invalid,
        _ => Outcome::Failed,
    }
}

/// What a freeplay save's answer means.
pub fn freeplay_outcome(status: u16) -> Outcome {
    if (200..300).contains(&status) { Outcome::Saved } else { failure(status) }
}

/// What a daily save's answer means, and where the run stands on the board when the server says.
pub fn daily_outcome(status: u16, body: &str) -> (Outcome, Option<BoardMe>) {
    if !(200..300).contains(&status) {
        return (failure(status), None);
    }
    kit::json::read::<DailySaved>(body).map_or((Outcome::Failed, None), |saved| (saved.outcome, saved.board))
}
