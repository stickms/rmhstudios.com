//! `lib/daily-puzzles/outcast.ts`: the day's five rounds, and the score.

mod data;
#[allow(dead_code)] // the whole shape of what the TypeScript has
mod tables;

use daily::seed::{Day, rng, shuffle};
use serde::{Deserialize, Serialize};

use data::POOL;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Puzzle {
    pub rounds: Vec<Round>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Round {
    pub round_number: u32,
    pub items: Vec<Item>,
    pub difficulty: String,
    #[serde(rename = "_solution")]
    pub solution: Solution,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub name: String,
    pub emoji: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Solution {
    pub outcast_name: String,
    #[serde(rename = "trait")]
    pub shared: String,
    pub red_herring: String,
}

pub const MAX_SCORE: i64 = 175;

const DIFFICULTIES: [&str; 5] = ["easy", "medium", "hard", "expert", "nightmare"];

/// `generateOutcastPuzzle`.
pub fn generate(day: Day) -> Puzzle {
    let seed = i64::from(day.seed());
    let mut dice = rng(seed * 41 + 17);
    let rounds = (0..5)
        .map(|i| {
            let pool = POOL[i];
            let day_offset = seed / 100 + seed % 100;
            let roll = (dice() * pool.len() as f64).floor() as i64;
            let template = &pool[((day_offset + roll) % pool.len() as i64) as usize];
            let outcast = template.items.iter().find(|it| it.is_outcast).map_or("", |it| it.name.0);
            Round {
                round_number: i as u32 + 1,
                items: shuffle(&template.items, &mut dice)
                    .iter()
                    .map(|it| Item { name: it.name.0.to_owned(), emoji: it.emoji.0.to_owned() })
                    .collect(),
                difficulty: DIFFICULTIES[i].to_owned(),
                solution: Solution {
                    outcast_name: outcast.to_owned(),
                    shared: template.trait_.0.to_owned(),
                    red_herring: template.red_herring.0.to_owned(),
                },
            }
        })
        .collect();
    Puzzle { rounds }
}

/// `computeOutcastScore`.
pub fn score(correct: &[bool]) -> i64 {
    let mut total: i64 =
        [10, 20, 30, 40, 50].iter().enumerate().filter(|(i, _)| correct.get(*i) == Some(&true)).map(|(_, p)| p).sum();
    if correct.iter().all(|&c| c) {
        total += 25;
    }
    total
}
