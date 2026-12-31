//! What the server answers (`features/doctrine/engine/doctrine.contract.ts`), as much of it as is shown.

use serde::Deserialize;

use crate::engine::Reactions;

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Reputation {
    pub total_xp: i64,
    pub current_streak: i64,
    pub longest_streak: i64,
    pub coalition_score: f64,
    pub sahur_count: i64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Person {
    pub name: Option<String>,
    pub handle: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Level {
    pub name: String,
    pub badge: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Standing {
    pub rank: i64,
    pub user: Option<Person>,
    pub total_xp: i64,
    pub current_streak: i64,
    pub level: Option<Level>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Score {
    pub rank: i64,
    pub user: Option<Person>,
    pub score: i64,
    pub time_ms: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Suspect {
    pub name: String,
    pub claim: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Pair {
    pub word: String,
    pub definition: String,
}

/// A puzzle with its solution stripped: each mode has its own of these.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Content {
    pub suspects: Vec<Suspect>,
    pub evidence: Option<String>,
    pub words: Vec<String>,
    pub pairs: Vec<Pair>,
    pub low: String,
    pub high: String,
    pub items: Vec<String>,
    pub start: String,
    pub end: String,
    pub scrambled: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Puzzle {
    pub id: String,
    pub mode: String,
    pub difficulty: usize,
    pub resets_at: String,
    pub is_sahur: bool,
    pub data: Content,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Named {
    pub reaction: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Counted {
    pub reports: i64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Incident {
    pub id: String,
    pub codename: String,
    pub severity: String,
    pub title: String,
    pub narrative: String,
    pub status: String,
    pub created_at: String,
    pub reactions: Vec<Named>,
    #[serde(rename = "_count")]
    pub count: Counted,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub title: String,
    pub body: String,
    pub min_tier: String,
    pub published_at: Option<String>,
    pub reactions: Reactions,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Feed {
    pub items: Vec<Item>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Disclosure {
    pub id: String,
    pub codename: String,
    pub public_title: String,
    pub narrative: Option<String>,
    pub status: String,
    pub reactions: Reactions,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Sahur {
    pub active: bool,
    pub minutes_remaining: i64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct SahurAnswer {
    pub status: Sahur,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Row {
    pub id: String,
    pub action: String,
    pub xp_delta: i64,
    pub at: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ByAction {
    pub action: String,
    pub xp: i64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Summary {
    pub gained: i64,
    pub lost: i64,
    pub by_action: Vec<ByAction>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LedgerPage {
    pub rows: Vec<Row>,
    pub next_cursor: Option<String>,
    pub summary: Option<Summary>,
}

/// The days with XP. The answer is `{ "days": { "2026-12-30": 2 } }`.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Activity {
    pub days: std::collections::BTreeMap<String, i64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Submission {
    pub correct: bool,
    pub score: i64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Submitted {
    pub submission: Submission,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Refused {
    pub error: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Recruited {
    pub code: String,
}
