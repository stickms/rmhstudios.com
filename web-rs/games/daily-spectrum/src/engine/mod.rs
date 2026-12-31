//! `lib/daily-puzzles/spectrum.ts`: the day's five things, and the score of an order.

mod data;
#[allow(dead_code)] // the whole shape of what the TypeScript has
mod tables;

use daily::persist::shapes;
use daily::seed::{Day, rng, shuffle};
use serde::{Deserialize, Serialize};

use data::POOL;

/// The puzzle as the page has it, the server's or the built-in one.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Puzzle {
    pub label: String,
    pub items: Vec<Shown>,
    pub category: String,
    #[serde(rename = "_solution")]
    pub solution: Vec<Item>,
    #[serde(rename = "_funFact")]
    pub fun_fact: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shown {
    pub name: String,
    pub emoji: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Item {
    pub name: String,
    pub emoji: String,
    pub true_rank: f64,
    pub value: f64,
    pub display_value: String,
}

/// `generateSpectrumPuzzle`.
pub fn generate(day: Day) -> Puzzle {
    let seed = i64::from(day.seed());
    let mut dice = rng(seed * 37 + 13);
    let size = POOL.len() as i64;
    let index = (seed - 20_260_401 + size) % size;
    let index = if (0..size).contains(&index) { index as usize } else { (dice() * size as f64).floor() as usize };
    let set = &POOL[index];
    let shown = shuffle(&set.items, &mut dice);
    Puzzle {
        label: set.label.0.to_owned(),
        items: shown.iter().map(|i| Shown { name: i.name.0.to_owned(), emoji: i.emoji.0.to_owned() }).collect(),
        category: set.category.0.to_owned(),
        solution: set
            .items
            .iter()
            .map(|i| Item {
                name: i.name.0.to_owned(),
                emoji: i.emoji.0.to_owned(),
                true_rank: i.true_rank as f64,
                value: i.value,
                display_value: i.display_value.0.to_owned(),
            })
            .collect(),
        fun_fact: set.fun_fact.0.to_owned(),
    }
}

/// `computeSpectrumScore`.
pub fn score(order: &[String], solution: &[Item]) -> shapes::Spectrum {
    let item_scores: Vec<shapes::SpectrumItem> = solution
        .iter()
        .map(|item| {
            let player = order.iter().position(|name| *name == item.name).map_or(0, |at| at + 1) as f64;
            let diff = (player - item.true_rank).abs();
            let score = if diff == 0.0 {
                2.0
            } else if diff == 1.0 {
                1.0
            } else {
                0.0
            };
            shapes::SpectrumItem { name: item.name.clone(), player_rank: player, true_rank: item.true_rank, score }
        })
        .collect();
    let accuracy = item_scores.iter().fold(0.0, |sum, s| sum + s.score);
    let points = match accuracy as i64 {
        10 => 150.0,
        8.. => 100.0,
        6.. => 60.0,
        4.. => 30.0,
        _ => 10.0,
    };
    shapes::Spectrum { accuracy, points, item_scores }
}
