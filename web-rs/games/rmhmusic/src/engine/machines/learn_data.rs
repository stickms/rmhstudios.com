//! The completions' half of `machines/learn-data.ts`: a lesson finished is shown at once, posted, and the server's rows
//! take its place; one that fails is taken back. The profile's half is `ui::learner`.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CompleteOutcome {
    Saved,
    Failed,
    Unauthorized,
    Invalid,
}

/// XP for finishing a lesson (`xp.ts`): 10 for each star gained.
pub fn xp_for_completion(before: i64, after: i64) -> i64 {
    10 * (after - before).max(0)
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub lesson_id: String,
    pub stars: i64,
    #[serde(default)]
    pub best_score: i64,
    #[serde(default)]
    pub completed_at: Option<String>,
}

/// The body of `POST /api/rmhmusic/learn/lesson-complete`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Body {
    pub lesson_id: String,
    pub stars: i64,
    pub score: i64,
    /// Left out when not known (`activity-clock.ts`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<i64>,
}

impl Body {
    /// As the machine clamps what a lesson reports.
    pub fn new(lesson_id: &str, stars: f64, score: f64) -> Self {
        let clamp = |v: f64, most: f64| (v + 0.5).floor().clamp(0.0, most) as i64;
        Self { lesson_id: lesson_id.into(), stars: clamp(stars, 3.0), score: clamp(score, 100.0), duration_ms: None }
    }
}

/// Folds one completion into the rows the way the server will: stars and best score only go up.
pub fn complete_row(rows: &[Row], done: &Body, at: &str) -> Vec<Row> {
    let before = rows.iter().find(|r| r.lesson_id == done.lesson_id);
    let stars = before.map_or(0, |b| b.stars).max(done.stars);
    let row = Row {
        lesson_id: done.lesson_id.clone(),
        stars,
        best_score: before.map_or(0, |b| b.best_score).max(done.score),
        completed_at: before.and_then(|b| b.completed_at.clone()).or_else(|| (stars >= 1).then(|| at.to_owned())),
    };
    let mut out: Vec<Row> = rows.iter().filter(|r| r.lesson_id != done.lesson_id).cloned().collect();
    out.push(row);
    out
}

/// The longest a lesson is said to have taken (`MAX_DURATION_MS`).
pub const MAX_DURATION_MS: f64 = 2.0 * 3_600_000.0;
