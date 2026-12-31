//! `lib/daily-puzzles/impostor.ts`: the day's five statements, the guess and the score.

mod data;
#[allow(dead_code)] // the whole shape of what the TypeScript has
mod tables;

use daily::seed::{Day, rng, shuffle};
use serde::{Deserialize, Serialize};

use data::POOL;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Puzzle {
    pub topic: String,
    pub topic_emoji: String,
    pub category: String,
    pub statements: Vec<Shown>,
    #[serde(rename = "_solution")]
    pub solution: Vec<Statement>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shown {
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Statement {
    pub text: String,
    pub is_fake: bool,
    pub explanation: String,
}

/// `generateImpostorPuzzle`.
pub fn generate(day: Day) -> Puzzle {
    let seed = i64::from(day.seed());
    let mut dice = rng(seed * 47 + 23);
    let size = POOL.len() as i64;
    // Each cycle of as many days as the pool has shuffles it anew.
    let shuffled = shuffle(&POOL, &mut rng(seed / size * 31 + 7));
    let template = &shuffled[(seed % size) as usize];
    let statements: Vec<Statement> = shuffle(&template.statements, &mut dice)
        .iter()
        .map(|s| Statement { text: s.text.0.to_owned(), is_fake: s.is_fake, explanation: s.explanation.0.to_owned() })
        .collect();
    Puzzle {
        topic: template.topic.0.to_owned(),
        topic_emoji: template.topic_emoji.0.to_owned(),
        category: template.category.0.to_owned(),
        statements: statements.iter().map(|s| Shown { text: s.text.clone() }).collect(),
        solution: statements,
    }
}

/// `computeImpostorScore`.
pub fn score(both_on: Option<u8>, found: usize) -> i64 {
    match both_on {
        Some(1) => 100,
        Some(2) => 50,
        _ if found == 1 => 20,
        _ => 0,
    }
}

/// The two guesses at the liars.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Guesses {
    /// The guess being made: 1 or 2.
    pub number: u8,
    /// The statements picked, in the order they were.
    pub selected: Vec<usize>,
    pub confirmed_real: Vec<usize>,
    pub found: Vec<String>,
    /// The score, once it is over.
    pub done: Option<i64>,
}

impl Default for Guesses {
    fn default() -> Self {
        Self { number: 1, selected: Vec::new(), confirmed_real: Vec::new(), found: Vec::new(), done: None }
    }
}

/// What a guess that does not end it found.
pub type Found = usize;

impl Guesses {
    pub fn left(&self) -> usize {
        2usize.saturating_sub(self.found.len())
    }

    /// Picks a statement, or lets it go.
    pub fn toggle(&mut self, puzzle: &Puzzle, i: usize) {
        let Some(statement) = puzzle.statements.get(i) else { return };
        if self.done.is_some() || self.confirmed_real.contains(&i) || self.found.contains(&statement.text) {
            return;
        }
        if let Some(at) = self.selected.iter().position(|&s| s == i) {
            self.selected.remove(at);
        } else if self.selected.len() < self.left() {
            self.selected.push(i);
        }
    }

    /// `handleLockIn`: None if nothing happened or it is over (`done`), else how many of this first guess were right.
    pub fn lock(&mut self, puzzle: &Puzzle) -> Option<Found> {
        if self.done.is_some() || self.selected.len() != self.left() {
            return None;
        }
        let fake = |text: &str| puzzle.solution.iter().any(|s| s.is_fake && s.text == text);
        let picked: Vec<(usize, &str)> =
            self.selected.iter().filter_map(|&i| Some((i, puzzle.statements.get(i)?.text.as_str()))).collect();
        let right: Vec<String> = picked.iter().filter(|(_, t)| fake(t)).map(|(_, t)| (*t).to_owned()).collect();
        let count = right.len();
        let wrong: Vec<usize> = picked.iter().filter(|(_, t)| !fake(t)).map(|(i, _)| *i).collect();
        self.found.extend(right);
        if self.number == 1 {
            if count == 2 {
                self.done = Some(score(Some(1), 2));
                return None;
            }
            for i in wrong {
                if !self.confirmed_real.contains(&i) {
                    self.confirmed_real.push(i);
                }
            }
            self.selected.clear();
            self.number = 2;
            return Some(count);
        }
        let total = self.found.len();
        self.done = Some(score((total == 2).then_some(2), total));
        None
    }
}
