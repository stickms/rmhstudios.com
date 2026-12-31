//! Seeded runs (`lib/arcade/`): the daily mutator and shared seeds, for a run played alone.

use kit::{Start, json};
use serde::Deserialize;

use crate::engine::data::{CharId, Difficulty};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Free,
    Seed,
    Daily,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub kind: Kind,
    pub seed: u32,
    pub variant: String,
    /// What the run is made to be played with.
    pub forced: Option<(Difficulty, CharId)>,
    /// Daily only: false once today's attempt is used.
    pub counted: bool,
}

/// What the address asked for, for every run of this visit.
#[derive(Clone, Debug, PartialEq)]
pub enum Pending {
    Daily,
    Seed { seed: u32, variant: String },
}

pub fn pending(start: &Start) -> Option<Pending> {
    if start.query("daily") == Some("1") {
        return Some(Pending::Daily);
    }
    let seed: u32 = start.query("seed")?.parse().ok().filter(|&s| s > 0)?;
    let variant = start.query("v").filter(|v| !v.is_empty())?.to_owned();
    Some(Pending::Seed { seed, variant })
}

fn named<T: serde::de::DeserializeOwned>(word: &str) -> Option<T> {
    json::read(&json::write(word)?)
}

/// `difficulty-character`.
pub fn variant(word: &str) -> Option<(Difficulty, CharId)> {
    let (difficulty, character) = word.split_once('-')?;
    Some((named(difficulty)?, named(character)?))
}

pub fn variant_of(difficulty: Difficulty, character: CharId) -> String {
    [difficulty.word(), "-", character.word()].concat()
}

#[derive(Deserialize)]
struct Options {
    difficulty: Difficulty,
    character: CharId,
}

#[derive(Deserialize)]
struct Modifier {
    id: String,
    options: json::Raw,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Mutator {
    game_id: String,
    seed: f64,
    modifier: Modifier,
}

#[derive(Deserialize)]
struct Daily {
    counted: bool,
    mutator: Mutator,
}

/// The plan `POST /api/arcade/daily/start` gives, when today's mutator is this game's.
pub fn daily(answer: &str) -> Option<Plan> {
    let daily: Daily = json::read(answer)?;
    let options: Option<Options> = json::read(&daily.mutator.modifier.options.0);
    (daily.mutator.game_id == "dream-rift").then(|| Plan {
        kind: Kind::Daily,
        seed: daily.mutator.seed as u32,
        forced: options.map(|o| (o.difficulty, o.character)),
        variant: daily.mutator.modifier.id,
        counted: daily.counted,
    })
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Named {
    pub name: Option<String>,
    pub handle: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Row {
    pub rank: u32,
    pub score: f64,
    pub is_me: bool,
    pub user: Named,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Board {
    pub board: Vec<Row>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Filed {
    pub counted: bool,
}
