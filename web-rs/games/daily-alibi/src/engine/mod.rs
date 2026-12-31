//! `lib/daily-puzzles/alibi.ts`: the day's case from the pool, the accusation and the score.

use daily::seed::{Day, rng, shuffle};
use kit::data::Text;
use serde::{Deserialize, Serialize};

mod data;
#[allow(dead_code)] // the whole shape of what the TypeScript has
mod tables;

use data::POOL;

/// The case as the page has it, the server's or the built-in one.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Puzzle {
    pub scenario: String,
    pub suspects: Vec<Suspect>,
    pub difficulty: String,
    #[serde(rename = "_solution")]
    pub solution: Solution,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Suspect {
    pub name: String,
    pub emoji: String,
    pub alibi: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Solution {
    pub guilty_name: String,
    pub contradiction: Contradiction,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Contradiction {
    pub explanation: String,
    pub highlights: Vec<Highlight>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Highlight {
    pub text: String,
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suspect_name: Option<String>,
}

fn owned(t: Text) -> String {
    t.0.to_owned()
}

/// `generateAlibiPuzzle`.
pub fn generate(day: Day) -> Puzzle {
    let seed = i64::from(day.seed());
    let mut dice = rng(seed * 31 + 7);
    let len = POOL.len() as i64;
    let day_index = seed % len;
    let tags = |back: i64| POOL[usize::try_from((seed - back) % len).unwrap_or(0)].tags;
    let (yesterday, before) = (tags(1), tags(2));
    // The half that shares fewest tags with the two days before.
    let mut scored: Vec<(u32, usize)> = POOL
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let overlap = t.tags.iter().fold(0, |sum, tag| {
                sum + if yesterday.contains(tag) { 2 } else { 0 } + u32::from(before.contains(tag))
            });
            (overlap, i)
        })
        .collect();
    scored.sort_unstable();
    scored.truncate(POOL.len().div_ceil(2).max(1));
    let template = &POOL[scored[day_index as usize % scored.len()].1];
    let suspects: Vec<tables::Suspect> = shuffle(&template.suspects, &mut dice);
    let tables::Contradiction { explanation, highlights } = template.contradiction;
    Puzzle {
        scenario: owned(template.scenario),
        suspects: suspects
            .iter()
            .map(|s| Suspect { name: owned(s.name), emoji: owned(s.emoji), alibi: owned(s.alibi) })
            .collect(),
        difficulty: owned(template.difficulty),
        solution: Solution {
            guilty_name: template.suspects.iter().find(|s| s.is_guilty).map(|s| owned(s.name)).unwrap_or_default(),
            contradiction: Contradiction {
                explanation: owned(explanation),
                highlights: highlights
                    .iter()
                    .map(|&tables::Highlight { text, source, suspect_name }| Highlight {
                        text: owned(text),
                        source: owned(source),
                        suspect_name: suspect_name.map(owned),
                    })
                    .collect(),
            },
        },
    }
}

/// `computeAlibiScore`.
pub fn score(solved: bool, guess: usize, seconds: i64) -> i64 {
    if !solved {
        return 0;
    }
    let (base, cap) = if guess == 1 { (100, 50) } else { (50, 25) };
    base + (cap - seconds / 3).max(0)
}

/// The guesses made and how it stands.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Case {
    pub guesses: Vec<String>,
    pub solved: bool,
    pub failed: bool,
}

impl Case {
    /// Accuses a suspect. The score when that closes the case; None for a guess that leaves it open, or is refused.
    pub fn accuse(&mut self, puzzle: &Puzzle, name: &str, seconds: i64) -> Option<i64> {
        if self.solved || self.failed || self.guesses.iter().any(|g| g == name) {
            return None;
        }
        self.guesses.push(name.to_owned());
        self.solved = puzzle.solution.guilty_name == name;
        self.failed = !self.solved && self.guesses.len() >= 2;
        (self.solved || self.failed).then(|| score(self.solved, self.guesses.len(), seconds))
    }
}
