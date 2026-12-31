//! Wiki-Race: what `server/rmhbox/minigames/wiki-race` and its screen say to each other.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// An article as a round names it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArticleRef {
    pub title: String,
    pub description: String,
}

/// One member's round, once the paths may be seen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PlayerResult {
    pub user_name: String,
    pub path: Vec<String>,
    pub click_count: i64,
    pub has_finished: bool,
    pub finish_rank: i64,
    pub score: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MyState {
    pub current_article_title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_article_html: Option<String>,
    pub is_loading: bool,
    pub path: Vec<String>,
    pub click_count: i64,
    pub has_finished: bool,
    pub finish_rank: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<i64>,
}

/// Another racer as a racer sees them: no title, no path. A spectator's also has both.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Racer {
    pub user_id: String,
    pub user_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_article_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<Vec<String>>,
    pub click_count: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path_length: Option<i64>,
    pub has_finished: bool,
    pub finish_rank: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<i64>,
}

/// `getStateForPlayer` (with `myState` and `otherPlayers`) and `getStateForSpectator` (with `players`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Snapshot {
    /// `ARTICLE_REVEAL`, `NAVIGATION` or `RESULTS`.
    pub phase: String,
    pub start_article: ArticleRef,
    pub target_article: ArticleRef,
    pub difficulty: String,
    pub time_remaining: i64,
    pub round: i64,
    pub total_rounds: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub my_state: Option<Option<MyState>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub other_players: Option<BTreeMap<String, Racer>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub players: Option<BTreeMap<String, Racer>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player_results: Option<BTreeMap<String, PlayerResult>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skipped: Option<bool>,
}

/// Every action the server sends, its `type` in `kind`; each has the fields it needs.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Action {
    #[serde(rename = "type")]
    pub kind: String,
    pub start_article: Option<ArticleRef>,
    pub target_article: Option<ArticleRef>,
    pub difficulty: Option<String>,
    pub duration: Option<i64>,
    pub time_remaining: Option<i64>,
    pub round: Option<i64>,
    pub total_rounds: Option<i64>,
    pub title: Option<String>,
    pub html: Option<String>,
    pub link_count: Option<i64>,
    pub user_id: Option<String>,
    pub click_count: Option<i64>,
    pub path_length: Option<i64>,
    pub rank: Option<i64>,
    pub reason: Option<String>,
    pub current_title: Option<String>,
    pub path: Option<Vec<String>>,
    pub player_results: Option<BTreeMap<String, PlayerResult>>,
    pub has_more_rounds: Option<bool>,
    pub skipped: Option<bool>,
}
