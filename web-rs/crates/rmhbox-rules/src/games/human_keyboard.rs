//! Human Keyboard: `lib/rmhbox/human-keyboard` and `server/rmhbox/minigames/human-keyboard/types.ts`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::rng::Rng;

pub const ALPHABET: &str = "abcdefghijklmnopqrstuvwxyz";
pub const MIN_SENTENCE: usize = 20;
pub const MAX_SENTENCE: usize = 60;
pub const DEFAULT_ROUNDS: i64 = 2;
pub const DEFAULT_RESHUFFLE_SECONDS: i64 = 8;
pub const REVEAL_SECONDS: i64 = 3;
pub const TYPING_SECONDS: i64 = 90;
pub const RESULT_SECONDS: i64 = 5;
pub const RESHUFFLE_WARNING_SECONDS: i64 = 3;
pub const WRONG_KEY_LOCK_MS: u64 = 500;
pub const SPACE_DELAY_MS: u64 = 200;
pub const INPUT_RATE_LIMIT: usize = 5;
pub const RATE_WINDOW_MS: u64 = 1000;
pub const REDEAL_GRACE_MS: u64 = 5000;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Sentence {
    pub id: String,
    pub text: String,
    pub difficulty: String,
    pub category: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PlayerRoundResult {
    pub user_id: String,
    pub user_name: String,
    pub correct: i64,
    pub wrong: i64,
    pub points: i64,
    pub perfect: bool,
    pub mvp: bool,
    pub new_total_score: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RoundResult {
    pub round_index: i64,
    pub sentence_id: String,
    pub sentence: String,
    pub completed: bool,
    pub elapsed_ms: u64,
    pub seconds_left: u64,
    pub multiplier: f64,
    pub results: Vec<PlayerRoundResult>,
}

/// What the page reads of a state snapshot.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Snapshot {
    pub phase: Option<String>,
    pub current_round_index: Option<i64>,
    pub total_rounds: Option<i64>,
    pub sentence: Option<String>,
    pub cursor: Option<usize>,
    pub complete: Option<bool>,
    pub locked_until: Option<f64>,
    pub counts: Option<BTreeMap<String, u32>>,
    pub scores: Option<BTreeMap<String, i64>>,
    pub phase_started_at: Option<f64>,
    pub phase_ends_at: Option<f64>,
    pub next_reshuffle_at: Option<f64>,
    pub time_remaining: Option<f64>,
    pub paused: Option<bool>,
    pub result: Option<RoundResult>,
    pub my_letters: Option<Vec<String>>,
    pub im_in: Option<bool>,
    pub deal: Option<BTreeMap<String, Vec<String>>>,
}

/// What the page reads of an `HK_…` action. `HK_RESULT` is read as a [`RoundResult`].
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Action {
    pub round_index: Option<i64>,
    pub total_rounds: Option<i64>,
    pub sentence: Option<String>,
    pub duration: Option<f64>,
    pub phase_ends_at: Option<f64>,
    pub next_reshuffle_at: Option<f64>,
    pub reason: Option<String>,
    pub letters: Option<Vec<String>>,
    pub counts: Option<BTreeMap<String, u32>>,
    pub deal: Option<BTreeMap<String, Vec<String>>>,
    pub cursor: Option<usize>,
    pub presser_id: Option<String>,
    pub until: Option<f64>,
    pub key: Option<String>,
    pub scores: Option<BTreeMap<String, i64>>,
}

/// `isValidSentenceText`: lowercase words with single spaces, 20 to 60 characters.
pub fn valid_sentence(text: &str) -> bool {
    (MIN_SENTENCE..=MAX_SENTENCE).contains(&text.len())
        && text.split(' ').all(|word| !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase()))
}

/// Who holds which letters, in the players' order.
pub type Deal = Vec<(String, Vec<String>)>;

/// `dealLetters`.
pub fn deal_letters(players: &[String], rng: &mut Rng) -> Deal {
    let mut deal: Deal = players.iter().map(|id| (id.clone(), Vec::new())).collect();
    if players.is_empty() {
        return deal;
    }
    let mut letters: Vec<char> = ALPHABET.chars().collect();
    rng.shuffle(&mut letters);
    for (i, letter) in letters.into_iter().enumerate() {
        let at = i % deal.len();
        deal[at].1.push(letter.to_string());
    }
    for (_, held) in &mut deal {
        held.sort();
    }
    deal
}

/// `redistributeLetters`.
pub fn redistribute(deal: &Deal, leaving: &[String], staying: &[String], rng: &mut Rng) -> Deal {
    let mut next: Deal = deal
        .iter()
        .map(|(id, held)| (id.clone(), if leaving.contains(id) { Vec::new() } else { held.clone() }))
        .collect();
    if staying.is_empty() {
        return next;
    }
    let mut orphans: Vec<String> =
        leaving.iter().filter_map(|id| deal.iter().find(|(d, _)| d == id)).flat_map(|(_, held)| held.clone()).collect();
    rng.shuffle(&mut orphans);
    for (i, letter) in orphans.into_iter().enumerate() {
        let to = &staying[i % staying.len()];
        match next.iter_mut().find(|(id, _)| id == to) {
            Some((_, held)) => held.push(letter),
            None => next.push((to.clone(), vec![letter])),
        }
    }
    for (_, held) in &mut next {
        held.sort();
    }
    next
}

/// The first index at or after `from` that is a letter.
pub fn next_letter_index(text: &str, from: usize) -> usize {
    let bytes = text.as_bytes();
    let mut i = from;
    while i < bytes.len() && bytes[i] == b' ' {
        i += 1;
    }
    i
}

#[derive(Debug, PartialEq)]
pub enum Verdict {
    Done,
    Spacing,
    NotYours,
    Correct,
    Wrong,
}

/// `judgePress`.
pub fn judge_press(text: &str, cursor: usize, letter: &str, held: &[String]) -> Verdict {
    match text.get(cursor..cursor + 1) {
        None => Verdict::Done,
        Some(" ") => Verdict::Spacing,
        _ if !held.iter().any(|h| h == letter) => Verdict::NotYours,
        Some(next) if next == letter => Verdict::Correct,
        _ => Verdict::Wrong,
    }
}

/// `pickSentence`: an index into `sentences`.
pub fn pick_sentence(sentences: &[Sentence], players: usize, used: &[String], rng: &mut Rng) -> Option<usize> {
    let all = || 0..sentences.len();
    let gentle: Vec<usize> = all().filter(|&i| sentences[i].difficulty != "hard").collect();
    let pool: Vec<usize> = if players >= 5 || gentle.is_empty() { all().collect() } else { gentle };
    let fresh: Vec<usize> = pool.iter().copied().filter(|&i| !used.contains(&sentences[i].id)).collect();
    let from = if fresh.is_empty() { pool } else { fresh };
    if from.is_empty() {
        return None;
    }
    Some(from[rng.index(from.len())])
}

/// `teamMultiplier`.
pub fn team_multiplier(completed: bool, elapsed_ms: u64, limit_ms: u64) -> f64 {
    if !completed {
        0.5
    } else if elapsed_ms as f64 <= limit_ms as f64 * 0.5 {
        1.5
    } else {
        1.0
    }
}

pub struct RoundScore {
    pub points: i64,
    pub perfect: bool,
    pub mvp: bool,
}

/// `scoreRound`, for players given as (correct, wrong).
pub fn score_round(
    players: &[(i64, i64)],
    completed: bool,
    seconds_left: u64,
    elapsed_ms: u64,
    limit_ms: u64,
) -> (f64, Vec<RoundScore>) {
    let multiplier = team_multiplier(completed, elapsed_ms, limit_ms);
    let most = players.iter().map(|p| p.0).fold(0, i64::max);
    let scored = players
        .iter()
        .map(|&(correct, wrong)| {
            let perfect = correct > 0 && wrong == 0;
            let mvp = most > 0 && correct == most;
            let raw = correct * 20 - wrong * 5
                + if perfect { 200 } else { 0 }
                + if completed { 100 + 5 * seconds_left as i64 } else { 0 }
                + if mvp { 100 } else { 0 };
            // `Math.round` rounds a half up.
            let points = (raw as f64 * multiplier + 0.5).floor().max(0.0) as i64;
            RoundScore { points, perfect, mvp }
        })
        .collect();
    (multiplier, scored)
}

/// The word the cursor has just finished (`completedWord`).
pub fn completed_word(text: &str, cursor: usize) -> Option<&str> {
    let bytes = text.as_bytes();
    if cursor == 0
        || cursor > bytes.len()
        || bytes[cursor - 1] == b' '
        || (cursor < bytes.len() && bytes[cursor] != b' ')
    {
        return None;
    }
    let start = text.get(..cursor)?.rfind(' ').map_or(0, |i| i + 1);
    text.get(start..cursor)
}

/// Whether the page counts down once a second (`countdownTicks`).
pub fn countdown_ticks(phase: &str, paused: bool) -> bool {
    phase == "TYPING" && !paused
}
