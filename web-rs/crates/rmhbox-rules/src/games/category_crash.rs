//! Category Crash: `server/rmhbox/minigames/category-crash/types.ts` and `lib/rmhbox/category-crash`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::rng::Rng;

/// `CC_LETTER_WEIGHTS`, in its order.
pub const LETTER_WEIGHTS: [(char, u32); 26] = [
    ('A', 10),
    ('B', 5),
    ('C', 5),
    ('D', 5),
    ('E', 8),
    ('F', 4),
    ('G', 4),
    ('H', 4),
    ('I', 5),
    ('J', 2),
    ('K', 2),
    ('L', 5),
    ('M', 5),
    ('N', 5),
    ('O', 5),
    ('P', 5),
    ('Q', 1),
    ('R', 5),
    ('S', 8),
    ('T', 8),
    ('U', 3),
    ('V', 2),
    ('W', 3),
    ('X', 1),
    ('Y', 2),
    ('Z', 1),
];
/// `CC_MAX_CATEGORIES_PER_ROUND`.
pub const MAX_CATEGORIES: usize = 7;
/// Similarity at or above which two answers count as one (`CC_ANSWER_MATCH_RATIO`).
pub const MATCH_RATIO: f64 = 0.85;
const MIN_FUZZY_LENGTH: usize = 5;
/// Saves are still taken this long after the input clock ran out.
pub const INPUT_GRACE_MS: u64 = 1500;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    pub name: String,
    pub difficulty: String,
    #[serde(default)]
    pub examples: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnswerSet {
    pub anonymous_label: String,
    pub answers: Vec<Option<String>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tally {
    pub crash: u32,
    pub safe: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PlayerResult {
    pub user_id: String,
    pub user_name: String,
    pub answers: Vec<Option<String>>,
    pub points_per_category: Vec<i64>,
    pub round_score: i64,
    pub crashed_indices: Vec<usize>,
    pub duplicate_indices: Vec<usize>,
    pub invalid_indices: Vec<usize>,
    pub unique_indices: Vec<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RoundResults {
    pub round_number: i64,
    pub letter: String,
    pub categories: Vec<Category>,
    pub player_results: BTreeMap<String, PlayerResult>,
}

/// A player's own vote, or crash, as their state has it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OwnVote {
    pub target_user_id: String,
    pub category_index: usize,
    pub vote: Option<String>,
}

/// What the page reads of a state snapshot: each phase sends some of it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Snapshot {
    pub phase: Option<String>,
    pub current_round: Option<i64>,
    pub total_rounds: Option<i64>,
    pub letter: Option<String>,
    pub categories: Option<Vec<Category>>,
    pub scores: Option<BTreeMap<String, i64>>,
    pub time_remaining: Option<f64>,
    pub my_answers: Option<Vec<Option<String>>>,
    pub is_locked: Option<bool>,
    pub locked_count: Option<u32>,
    pub total_players: Option<u32>,
    pub anonymized_answers: Option<Vec<AnswerSet>>,
    pub my_anonymous_label: Option<String>,
    pub current_voting_category_index: Option<usize>,
    pub my_votes: Option<Vec<OwnVote>>,
    pub my_crashes: Option<Vec<OwnVote>>,
    pub vote_tallies: Option<BTreeMap<String, Tally>>,
    pub round_results: Option<RoundResults>,
    pub anonymization_map: Option<BTreeMap<String, String>>,
}

/// What the page reads of a `CC_…` action.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Action {
    pub round: Option<i64>,
    pub total_rounds: Option<i64>,
    pub letter: Option<String>,
    pub categories: Option<Vec<Category>>,
    pub duration: Option<f64>,
    pub time_remaining: Option<f64>,
    pub answers: Option<Vec<Option<String>>>,
    pub locked_count: Option<u32>,
    pub total_players: Option<u32>,
    pub anonymized_answers: Option<Vec<AnswerSet>>,
    pub my_anonymous_label: Option<String>,
    pub current_voting_category_index: Option<usize>,
    pub target_user_id: Option<String>,
    pub category_index: Option<usize>,
    pub vote: Option<String>,
    pub tallies: Option<BTreeMap<String, Tally>>,
    pub results: Option<RoundResults>,
    pub scores: Option<BTreeMap<String, i64>>,
    pub anonymization_map: Option<BTreeMap<String, String>>,
    pub reason: Option<String>,
}

/// `selectRoundLetter`. None when every letter has been used.
pub fn select_letter(used: &[String], rng: &mut Rng) -> Option<String> {
    let entries: Vec<(char, u32)> = LETTER_WEIGHTS
        .iter()
        .copied()
        .filter(|(l, _)| !used.iter().any(|u| u.eq_ignore_ascii_case(&l.to_string())))
        .collect();
    let total: u32 = entries.iter().map(|(_, w)| w).sum();
    let last = entries.last()?.0;
    let mut random = rng.next_f64() * f64::from(total);
    for (letter, weight) in entries {
        random -= f64::from(weight);
        if random <= 0.0 {
            return Some(letter.to_string());
        }
    }
    Some(last.to_string())
}

/// Easy, medium and hard for `count` categories (`distributionFor`).
fn distribution(count: usize) -> [usize; 3] {
    if count == crate::constants::CC_CATEGORIES_PER_ROUND as usize {
        return [2, 2, 1];
    }
    let hard = (((count as f64 / 5.0) + 0.5).floor() as usize).max(1);
    let easy = count.saturating_sub(hard).div_ceil(2);
    [easy, count.saturating_sub(hard + easy), hard]
}

/// `selectRoundCategories`.
pub fn select_categories(all: &[Category], used: &[String], count: usize, rng: &mut Rng) -> Vec<Category> {
    let available: Vec<&Category> = all.iter().filter(|c| !used.contains(&c.id)).collect();
    let mut pools =
        ["easy", "medium", "hard"].map(|d| available.iter().copied().filter(|c| c.difficulty == d).collect::<Vec<_>>());
    for pool in &mut pools {
        rng.shuffle(pool);
    }
    let mut selected: Vec<Category> = Vec::new();
    for (pool, n) in pools.iter().zip(distribution(count)) {
        selected.extend(pool.iter().take(n).map(|c| (*c).clone()));
    }
    while selected.len() < count {
        let Some(next) = available.iter().find(|c| !selected.iter().any(|s| s.id == c.id)) else { break };
        selected.push((*next).clone());
    }
    selected
}

/// `String.prototype.trim`.
pub fn js_trim(text: &str) -> &str {
    text.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}

/// What `normalize('NFKD')` and `\p{M}` are on the side that asks: the browser has its own, the server a crate.
#[derive(Clone, Copy)]
pub struct Unicode {
    pub decompose: fn(&str) -> String,
    pub is_mark: fn(char) -> bool,
}

/// `normalizeAnswer`: lowercase, no accents or punctuation, single spaces.
pub fn normalize_answer(text: &str, unicode: Unicode) -> String {
    let lower = (unicode.decompose)(text).chars().filter(|c| !(unicode.is_mark)(*c)).collect::<String>().to_lowercase();
    let mut out = String::new();
    let mut gap = false;
    for c in lower.chars() {
        if matches!(c, '\'' | '’' | '‘' | '`' | '.') {
            continue;
        }
        if c.is_alphanumeric() {
            if gap && !out.is_empty() {
                out.push(' ');
            }
            gap = false;
            out.push(c);
        } else {
            gap = true;
        }
    }
    out
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn singular(s: &str) -> String {
    let n = s.encode_utf16().count();
    if n > 4
        && let Some(stem) = s.strip_suffix("ies")
    {
        return [stem, "y"].concat();
    }
    if n > 4
        && let Some(stem) = s.strip_suffix("es")
        && ["s", "x", "z", "ch", "sh"].iter().any(|end| stem.ends_with(end))
    {
        return stem.to_owned();
    }
    if n > 3
        && !s.ends_with("ss")
        && let Some(stem) = s.strip_suffix('s')
    {
        return stem.to_owned();
    }
    s.to_owned()
}

fn levenshtein(a: &[u16], b: &[u16]) -> usize {
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut curr = vec![0; b.len() + 1];
    for (i, x) in a.iter().enumerate() {
        curr[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + usize::from(x != y));
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b.len()]
}

/// `normalizedAnswersMatch`.
pub fn normalized_match(a: &str, b: &str) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a == b {
        return true;
    }
    let ca = a.replace(' ', "");
    let cb = b.replace(' ', "");
    if ca == cb || singular(&ca) == singular(&cb) {
        return true;
    }
    let (ua, ub) = (units(&ca), units(&cb));
    if ua.len().min(ub.len()) < MIN_FUZZY_LENGTH {
        return false;
    }
    1.0 - levenshtein(&ua, &ub) as f64 / ua.len().max(ub.len()) as f64 >= MATCH_RATIO
}

/// `answersMatch`.
pub fn answers_match(a: Option<&str>, b: Option<&str>, unicode: Unicode) -> bool {
    normalized_match(&normalize_answer(a.unwrap_or(""), unicode), &normalize_answer(b.unwrap_or(""), unicode))
}

/// `groupMatchingAnswers`: the groups of matching answers, as indices into `answers`, in input order.
pub fn group_matching(answers: &[&str], unicode: Unicode) -> Vec<Vec<usize>> {
    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let norm: Vec<String> = answers.iter().map(|a| normalize_answer(a, unicode)).collect();
    let mut parent: Vec<usize> = (0..answers.len()).collect();
    for i in 0..answers.len() {
        if norm[i].is_empty() {
            continue;
        }
        for j in i + 1..answers.len() {
            if !norm[j].is_empty() && normalized_match(&norm[i], &norm[j]) {
                let (a, b) = (find(&mut parent, j), find(&mut parent, i));
                parent[a] = b;
            }
        }
    }
    let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
    for (i, n) in norm.iter().enumerate() {
        if n.is_empty() {
            continue;
        }
        let root = find(&mut parent, i);
        match groups.iter_mut().find(|(r, _)| *r == root) {
            Some((_, g)) => g.push(i),
            None => groups.push((root, vec![i])),
        }
    }
    groups.into_iter().map(|(_, g)| g).collect()
}
