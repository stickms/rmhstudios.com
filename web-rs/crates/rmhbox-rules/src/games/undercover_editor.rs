//! Undercover Editor: the words that pass between `server/rmhbox/minigames/undercover-editor` and its screen.
//! The server writes its own JSON; these are the shapes the page reads and the inputs it sends.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::constants;

pub const REVIEW_TIMEOUT_SECONDS: i64 = 120;
pub const READING_AUTO_ADVANCE_SECONDS: i64 = 6;
pub const MIN_SENTENCE: usize = constants::UE_MIN_SENTENCE_LENGTH as usize;
pub const MAX_SENTENCE: usize = constants::UE_MAX_SENTENCE_LENGTH as usize;
pub const MAX_WORD: usize = constants::UE_MAX_EDIT_WORD_LENGTH as usize;
pub const MAX_EDITS: usize = 2;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Sentence {
    pub author_name: String,
    pub text: String,
    pub round_number: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Story {
    pub story_id: String,
    pub owner_name: String,
    pub prompt: String,
    pub sentences: Vec<Sentence>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ReadingStory {
    pub story_id: String,
    pub owner_name: String,
    pub prompt: String,
    pub sentence_count: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Player {
    pub user_id: String,
    pub user_name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Word {
    pub word: String,
    pub index: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EditableSentence {
    pub author_name: String,
    pub sentence_index: usize,
    pub words: Vec<Word>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EditableStory {
    pub story_id: String,
    pub owner_name: String,
    pub prompt: String,
    pub editable_sentence: EditableSentence,
    pub sentences: Vec<Sentence>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WordEdit {
    pub sentence_index: usize,
    pub word_index: usize,
    pub original_word: String,
    pub new_word: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StoryReveal {
    pub story_id: String,
    pub owner_name: String,
    pub prompt: String,
    pub editor_user_id: String,
    pub editor_name: String,
    pub edits: Vec<WordEdit>,
    pub sentences: Vec<Sentence>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MatchResult {
    pub story_id: String,
    pub guessed_editor_id: String,
    pub actual_editor_id: String,
    pub correct: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Score {
    pub user_id: String,
    pub user_name: String,
    pub score: i64,
}

/// `getStateForPlayer` and `getStateForSpectator`, and every `UE_*` action: a field that is not said is left as it was.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Said {
    pub phase: Option<String>,
    pub current_write_round: Option<i64>,
    pub write_round: Option<i64>,
    pub current_step: Option<i64>,
    pub step: Option<i64>,
    pub total_steps: Option<i64>,
    pub num_players: Option<usize>,
    pub time_remaining: Option<i64>,
    pub write_duration_seconds: Option<i64>,
    pub edit_duration_seconds: Option<i64>,
    pub submitted_count: Option<usize>,
    pub total_players: Option<usize>,
    pub stories: Option<Vec<Story>>,
    pub players: Option<Vec<Player>>,
    pub assigned_story_id: Option<String>,
    pub story_id: Option<String>,
    pub story_owner_name: Option<String>,
    pub prompt: Option<String>,
    pub sentences: Option<Vec<Sentence>>,
    pub text: Option<String>,
    pub my_write_assignment: Option<String>,
    pub my_submission: Option<String>,
    pub editable_story: Option<EditableStory>,
    pub edit_done: Option<bool>,
    pub my_match_guesses: Option<BTreeMap<String, String>>,
    pub guesses: Option<BTreeMap<String, String>>,
    pub is_match_locked_in: Option<bool>,
    pub match_locked_in: Option<Vec<String>>,
    pub user_id: Option<String>,
    pub reading_story_index: Option<usize>,
    pub reading_sentence_index: Option<usize>,
    pub reading_stories: Option<Vec<ReadingStory>>,
    pub revealed_sentences: Option<Vec<Sentence>>,
    pub sentence: Option<Sentence>,
    pub sentence_index: Option<usize>,
    pub story_reveals: Option<Vec<StoryReveal>>,
    pub match_results: Option<BTreeMap<String, Vec<MatchResult>>>,
    pub scores: Option<Vec<Score>>,
    pub message: Option<String>,
    pub story: Option<EditableStory>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WriteSentence<'a> {
    pub story_id: &'a str,
    pub text: &'a str,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Unsubmit<'a> {
    pub story_id: &'a str,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewWord {
    pub word_index: usize,
    pub new_word: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditWords<'a> {
    pub story_id: &'a str,
    pub edits: &'a [NewWord],
}

#[derive(Clone, Debug, Serialize)]
pub struct Matching<'a> {
    pub guesses: &'a BTreeMap<String, String>,
}

/// The inputs that carry nothing: `{}`.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Nothing {}
