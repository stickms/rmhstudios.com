//! Emoji Cinema's wire (`server/rmhbox/minigames/emoji-cinema`). The guess matcher is the server's alone
//! (`lib/rmhbox/emoji-cinema/guess-matcher.ts` never runs in a player's browser), so it is in the server crate.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A film as it is shown. The audience's reveal has no difficulty.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Movie {
    pub title: String,
    pub year: i64,
    pub genre: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub difficulty: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Guess {
    pub text: String,
    /// `correct`, `close` or `wrong`.
    pub result: String,
    pub timestamp: u64,
}

/// A line of the public guess log. A right guess's text is left out.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LogEntry {
    pub user_id: String,
    pub user_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guess_text: Option<String>,
    pub is_correct: bool,
    pub timestamp: u64,
}

/// One who has got it. What they typed and when is kept from the audience.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Guesser {
    pub user_id: String,
    pub user_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guess_text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<u64>,
    pub rank: u32,
}

/// `GAME_STATE_SNAPSHOT`, whoever it is for: what a viewer may not see is absent.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Snapshot {
    pub phase: String,
    pub current_round: i64,
    pub total_rounds: i64,
    pub producer_user_id: String,
    pub producer_user_name: String,
    pub emoji_sequence: Vec<String>,
    pub scores: BTreeMap<String, i64>,
    pub phase_started_at: f64,
    pub phase_ends_at: f64,
    pub max_emojis: Option<i64>,
    pub max_guesses: Option<i64>,
    /// `producer` or `audience`; a spectator's has none.
    pub role: Option<String>,
    pub movie: Option<Movie>,
    pub movie_choices: Option<Vec<Movie>>,
    pub correct_guessers: Option<Vec<Guesser>>,
    pub close_guess_count: Option<i64>,
    pub total_guesses: Option<i64>,
    pub guess_log: Option<Vec<LogEntry>>,
    pub my_guesses: Option<Vec<Guess>>,
    pub movie_titles: Option<Vec<String>>,
    pub all_guesses: Option<BTreeMap<String, Vec<Guess>>>,
}

/// The fields of every `EC_*` action; each carries its own.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Action {
    pub round: Option<i64>,
    pub total_rounds: Option<i64>,
    pub next_round: Option<i64>,
    pub producer_user_id: Option<String>,
    pub producer_user_name: Option<String>,
    pub duration: Option<i64>,
    pub movies: Option<Vec<Movie>>,
    pub movie: Option<Movie>,
    pub max_emojis: Option<i64>,
    pub max_guesses: Option<i64>,
    pub movie_titles: Option<Vec<String>>,
    pub emoji_sequence: Option<Vec<String>>,
    pub reason: Option<String>,
    pub no_emojis: Option<bool>,
    pub correct_guessers: Option<Vec<Guesser>>,
    pub close_guess_count: Option<i64>,
    pub round_scores: Option<BTreeMap<String, i64>>,
    pub scores: Option<BTreeMap<String, i64>>,
    pub guess: Option<String>,
    pub result: Option<String>,
    pub guess_count: Option<i64>,
    pub user_id: Option<String>,
    pub user_name: Option<String>,
    pub guess_text: Option<String>,
    pub is_correct: Option<bool>,
    pub timestamp: Option<u64>,
    pub rank: Option<u32>,
    pub total_guesses: Option<i64>,
    pub correct_guesses: Option<i64>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectMovie {
    pub movie_title: String,
}

#[derive(Serialize, Deserialize)]
pub struct AddEmoji {
    pub emoji: String,
    pub position: i64,
}

#[derive(Serialize, Deserialize)]
pub struct RemoveEmoji {
    pub position: i64,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReorderEmoji {
    pub from_index: i64,
    pub to_index: i64,
}

#[derive(Serialize, Deserialize)]
pub struct SubmitGuess {
    pub guess: String,
}
