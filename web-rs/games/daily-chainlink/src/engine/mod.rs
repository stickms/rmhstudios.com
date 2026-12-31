//! `lib/daily-puzzles/chainlink.ts`: the day's two words, which words go together, and the score.

mod data;
#[allow(dead_code)] // the whole shape of what the TypeScript has
mod tables;

use daily::seed::{Day, rng};
use serde::{Deserialize, Serialize};

use data::{POOL, WORDS};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Puzzle {
    pub start_word: String,
    pub end_word: String,
    pub par_links: i64,
    pub difficulty: String,
    #[serde(rename = "_exampleChain")]
    pub example_chain: Vec<String>,
    #[serde(rename = "_connectionExplanations")]
    pub explanations: Vec<String>,
}

/// `generateChainlinkPuzzle`.
pub fn generate(day: Day) -> Puzzle {
    let seed = i64::from(day.seed());
    let mut dice = rng(seed * 43 + 19);
    let size = POOL.len() as i64;
    let offset = (dice() * size as f64).floor() as i64;
    let t = &POOL[((seed % size + offset) % size) as usize];
    Puzzle {
        start_word: t.start_word.0.to_owned(),
        end_word: t.end_word.0.to_owned(),
        par_links: t.par_links,
        difficulty: t.difficulty.0.to_owned(),
        example_chain: t.example_chain.iter().map(|w| w.0.to_owned()).collect(),
        explanations: t.connection_explanations.iter().map(|w| w.0.to_owned()).collect(),
    }
}

/// `isValidAssociation`.
pub fn associated(a: &str, b: &str) -> bool {
    let tidy = |w: &str| w.to_lowercase().trim().to_owned();
    let (a, b) = (tidy(a), tidy(b));
    let has = |from: &str, to: &str| WORDS.get(from).is_some_and(|all| all.iter().any(|w| w.0 == to));
    has(&a, &b) || has(&b, &a)
}

/// `computeChainlinkScore`.
pub fn score(length: usize) -> i64 {
    match length {
        0..=3 => 150,
        4 => 120,
        5 => 90,
        6 => 60,
        7 => 30,
        8 => 10,
        _ => 0,
    }
}

/// What is wrong with a link: a word is missing, or two neighbours do not go together.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Wrong {
    Empty,
    NoLink(String, String),
}

/// `handleSubmit`'s checks: for each middle word, what is wrong with it. All None is a chain.
pub fn check(start: &str, chain: &[String], end: &str) -> Vec<Option<Wrong>> {
    let mut errors: Vec<Option<Wrong>> = chain.iter().map(|w| w.trim().is_empty().then_some(Wrong::Empty)).collect();
    if errors.iter().any(Option::is_some) {
        return errors;
    }
    let full: Vec<&str> = [start].into_iter().chain(chain.iter().map(|w| w.trim())).chain([end]).collect();
    for i in 0..full.len() - 1 {
        if !associated(full[i], full[i + 1]) {
            let at = if i == 0 {
                0
            } else if i == full.len() - 2 {
                chain.len() - 1
            } else {
                i
            };
            if let Some(slot) = errors.get_mut(at) {
                *slot = Some(Wrong::NoLink(full[i].to_owned(), full[i + 1].to_owned()));
            }
        }
    }
    errors
}
