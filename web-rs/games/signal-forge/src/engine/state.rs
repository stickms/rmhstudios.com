//! A run. It is written as JSON to the player's account, in the shape the TypeScript game wrote it, and read back.

use std::collections::BTreeMap;

use kit::data::Text;
use kit::js;
use serde::{Deserialize, Serialize};

pub use super::data::{Picking, Wave};

fn no(value: &bool) -> bool {
    !value
}
fn zero(value: &i32) -> bool {
    *value == 0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Timing {
    Perfect,
    Good,
    Late,
    Steady,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Timed,
    #[default]
    Steady,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fight {
    Combat,
    Elite,
    Boss,
}

/// A card in a deck or a pile. `up` marks a tempered one.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Inst {
    pub uid: i32,
    pub id: Text,
    #[serde(default, skip_serializing_if = "no")]
    pub up: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Statuses {
    #[serde(skip_serializing_if = "zero")]
    pub weak: i32,
    #[serde(skip_serializing_if = "zero")]
    pub vuln: i32,
    #[serde(skip_serializing_if = "zero")]
    pub bleed: i32,
    #[serde(skip_serializing_if = "zero")]
    pub strength: i32,
    #[serde(skip_serializing_if = "zero")]
    pub frail: i32,
    #[serde(skip_serializing_if = "zero")]
    pub jam: i32,
}

impl Statuses {
    /// Those there are, by name.
    pub fn list(&self) -> impl Iterator<Item = (&'static str, i32)> {
        [
            ("strength", self.strength),
            ("weak", self.weak),
            ("vuln", self.vuln),
            ("frail", self.frail),
            ("bleed", self.bleed),
            ("jam", self.jam),
        ]
        .into_iter()
        .filter(|(_, n)| *n != 0)
    }

    /// A turn has passed.
    pub fn tick(&mut self) {
        for one in [&mut self.weak, &mut self.vuln, &mut self.frail] {
            *one = (*one - 1).max(0);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Foe {
    pub uid: i32,
    pub id: Text,
    pub hp: i32,
    pub max_hp: i32,
    pub block: i32,
    pub statuses: Statuses,
    /// Where it is in its pattern.
    pub step: usize,
    pub phase: u8,
    #[serde(default, skip_serializing_if = "no")]
    pub enraged: bool,
    /// Which of its moves comes next.
    pub intent: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Combat,
    Elite,
    Event,
    Shop,
    Rest,
    Boss,
    Treasure,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub row: usize,
    pub lane: usize,
    pub kind: Kind,
    /// The lanes of the next row it leads to.
    pub next: Vec<usize>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CombatStats {
    pub perfects: i32,
    pub bursts: i32,
    pub dmg_dealt: i32,
    pub max_hit: i32,
}

/// What happened, as a key of the game's words.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Log {
    pub k: Text,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub s: Option<Text>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Combat {
    pub enemies: Vec<Foe>,
    pub hand: Vec<Inst>,
    /// The next card is the last.
    pub draw: Vec<Inst>,
    pub discard: Vec<Inst>,
    pub exhausted: Vec<Inst>,
    pub energy: i32,
    pub block: i32,
    pub statuses: Statuses,
    pub heat: i32,
    #[serde(rename = "static")]
    pub noise: i32,
    pub phrase: Vec<Wave>,
    /// How many slots of the phrase are filled.
    pub phrase_at: usize,
    pub turn: i32,
    pub played_this_turn: i32,
    pub hurt_last_turn: i32,
    pub burst_bonus: i32,
    pub vented_this_turn: bool,
    pub scramble_next: bool,
    pub counters: BTreeMap<Text, i32>,
    pub kind: Fight,
    #[serde(default)]
    pub stats: CombatStats,
    #[serde(default)]
    pub log: Vec<Log>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    Map,
    Combat,
    Reward,
    Shop,
    Rest,
    Event,
    Pick,
    Treasure,
    BossReward,
    Victory,
    Defeat,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reward {
    pub gold: i32,
    pub cards: Vec<Text>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relic: Option<Text>,
    /// After a boss: one of these.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relics: Option<Vec<Text>>,
    #[serde(default, skip_serializing_if = "no")]
    pub card_taken: bool,
    #[serde(default, skip_serializing_if = "no")]
    pub gold_taken: bool,
    #[serde(default, skip_serializing_if = "no")]
    pub relic_taken: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ware {
    pub id: Text,
    pub price: i32,
    #[serde(default, skip_serializing_if = "no")]
    pub sold: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Shop {
    pub cards: Vec<Ware>,
    pub relics: Vec<Ware>,
    pub remove_price: i32,
    #[serde(default, skip_serializing_if = "no")]
    pub removed: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Stats {
    pub perfects: i32,
    pub bursts: i32,
    pub combats_won: i32,
    pub elites_won: i32,
    pub bosses_won: i32,
    pub max_hit: i32,
    pub dmg_dealt: i32,
    pub cards_played: i32,
    pub vents: i32,
    pub steady_plays: i32,
    pub timed_plays: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Met {
    pub id: Text,
    /// The choice made, with `:alt` when it went wrong.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pick {
    pub kind: Picking,
    pub then: Phase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cancel: Option<Phase>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    /// The format of the save.
    pub v: u8,
    pub seed: i64,
    /// The generator's state.
    pub rng: i32,
    pub ascension: i32,
    pub mode: Mode,
    pub act: u8,
    /// -1 before the act's first node.
    pub row: i32,
    pub lane: usize,
    /// The lane taken on each row of this act.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trail: Option<Vec<usize>>,
    pub map: Vec<Vec<Node>>,
    pub hp: i32,
    pub max_hp: i32,
    pub gold: i32,
    pub deck: Vec<Inst>,
    pub relics: Vec<Text>,
    pub next_uid: i32,
    pub phase: Phase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub combat: Option<Combat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reward: Option<Reward>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shop: Option<Shop>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<Met>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pick: Option<Pick>,
    #[serde(default)]
    pub score: i32,
    pub stats: Stats,
    /// Milliseconds played.
    #[serde(default)]
    pub play_ms: f64,
    #[serde(default, skip_serializing_if = "no")]
    pub tutorial: bool,
    #[serde(default)]
    pub relic_state: BTreeMap<Text, i32>,
}

impl Run {
    pub fn uid(&mut self) -> i32 {
        self.next_uid += 1;
        self.next_uid - 1
    }

    pub fn gain(&mut self, id: Text) {
        let uid = self.uid();
        self.deck.push(Inst { uid, id, up: false });
    }

    /// Whether it has ended.
    pub fn over(&self) -> bool {
        matches!(self.phase, Phase::Victory | Phase::Defeat)
    }

    // Every draw goes through the run's generator, in the order the TypeScript engine draws.

    pub fn draw(&mut self) -> f64 {
        js::mulberry32(&mut self.rng)
    }

    /// A whole number from `low` to `high`, both included.
    pub fn int(&mut self, low: i32, high: i32) -> i32 {
        low + js::floor(self.draw() * f64::from(high - low + 1))
    }

    pub fn pick_of<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[(self.draw() * items.len() as f64) as usize]
    }

    pub fn weighted<T: Copy>(&mut self, items: &[T], weights: &[f64]) -> T {
        let mut roll = self.draw() * weights.iter().sum::<f64>();
        for (item, weight) in items.iter().zip(weights) {
            roll -= weight;
            if roll < 0.0 {
                return *item;
            }
        }
        items[items.len() - 1]
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = (self.draw() * (i + 1) as f64) as usize;
            items.swap(i, j);
        }
    }
}
