//! Courses: three to five charts on one gauge (`course.ts`).

use serde::{Deserialize, Serialize};

use super::constants::HEALTH_MAX;
use super::modifiers::DEFAULT_MODIFIERS;
use super::types::Modifiers;

pub const MIN_COURSE_SONGS: usize = 3;
pub const MAX_COURSE_SONGS: usize = 5;
pub const COURSE_RECOVERY: f64 = 25.0;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CourseState {
    pub song_ids: Vec<String>,
    /// The song being played; the count of songs when finished.
    pub index: usize,
    pub health: f64,
    pub cumulative_score: f64,
    pub scores: Vec<f64>,
    pub max_combo: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct CourseRunResult {
    pub score: f64,
    pub health: f64,
    pub max_combo: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CourseOutcome {
    Continue(CourseState),
    Complete(CourseState),
    Failed { cleared_songs: usize, cumulative_score: f64 },
}

pub fn is_valid_course(song_ids: &[String]) -> bool {
    (MIN_COURSE_SONGS..=MAX_COURSE_SONGS).contains(&song_ids.len())
}

pub fn start_course(song_ids: Vec<String>) -> CourseState {
    CourseState { song_ids, health: HEALTH_MAX, ..CourseState::default() }
}

/// The first five of a setlist; None when there are too few.
pub fn course_from_songs(song_ids: &[String]) -> Option<CourseState> {
    let trimmed = song_ids[..song_ids.len().min(MAX_COURSE_SONGS)].to_vec();
    is_valid_course(&trimmed).then(|| start_course(trimmed))
}

/// The player's settings (the defaults for none), with the gauge on.
pub fn course_modifiers(base: Option<Modifiers>) -> Modifiers {
    Modifiers { health_gauge: true, ..base.unwrap_or(DEFAULT_MODIFIERS) }
}

/// The gauge is checked before the recovery.
pub fn advance(state: &CourseState, run: CourseRunResult) -> CourseOutcome {
    if run.health <= 0.0 {
        return CourseOutcome::Failed { cleared_songs: state.index, cumulative_score: state.cumulative_score };
    }
    let mut next = state.clone();
    next.index += 1;
    next.health = HEALTH_MAX.min(run.health + COURSE_RECOVERY);
    next.cumulative_score += run.score;
    next.scores.push(run.score);
    next.max_combo = next.max_combo.max(run.max_combo);
    if next.index >= next.song_ids.len() { CourseOutcome::Complete(next) } else { CourseOutcome::Continue(next) }
}

pub fn current_song_id(state: &CourseState) -> Option<&str> {
    state.song_ids.get(state.index).map(String::as_str)
}

pub fn course_position(state: &CourseState) -> String {
    format!("{} / {}", (state.index + 1).min(state.song_ids.len()), state.song_ids.len())
}
