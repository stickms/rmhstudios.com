//! `ngplus.ts`: New Game+, its record and the remix of a room.

use serde::{Deserialize, Serialize};

use super::tables::Entity;
use kit::data::Text;

kit::names!(Slot { Main = "main", NgPlus = "ngplus" });
kit::names!(Rule { FastLasers = "fastLasers", HighStakes = "highStakes" });

pub const RULES: [Rule; 2] = [Rule::FastLasers, Rule::HighStakes];

/// Endings that count as a clear.
pub const CLEAR_ENDINGS: [&str; 2] = ["settled", "gamble_win"];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Meta {
    pub cleared: bool,
    pub slot: Slot,
    pub seed: f64,
    pub rule: Rule,
    pub cycles: f64,
}

impl Default for Meta {
    fn default() -> Self {
        Self { cleared: false, slot: Slot::Main, seed: 1.0, rule: Rule::FastLasers, cycles: 0.0 }
    }
}

fn integer(value: Option<kit::json::Loose>) -> Option<f64> {
    value.and_then(|value| value.number).filter(|number| number.fract() == 0.0)
}

impl Meta {
    /// `readMeta`: whatever is there, read as far as it goes.
    pub fn read(text: Option<&str>) -> Self {
        #[derive(Default, Deserialize)]
        #[serde(default)]
        struct Raw {
            cleared: Option<kit::json::Loose>,
            slot: Option<kit::json::Raw>,
            seed: Option<kit::json::Loose>,
            rule: Option<kit::json::Raw>,
            cycles: Option<kit::json::Loose>,
        }
        let Some(raw) = text.and_then(kit::json::read::<Raw>) else { return Self::default() };
        let cleared = raw.cleared.and_then(|value| value.flag) == Some(true);
        let word = |value: &Option<kit::json::Raw>| value.as_ref().and_then(|raw| kit::json::read::<String>(&raw.0));
        Self {
            cleared,
            slot: if word(&raw.slot).as_deref() == Some("ngplus") && cleared { Slot::NgPlus } else { Slot::Main },
            seed: integer(raw.seed).unwrap_or(1.0),
            rule: RULES
                .into_iter()
                .find(|rule| word(&raw.rule).as_deref() == Some(rule.word()))
                .unwrap_or(Rule::FastLasers),
            cycles: integer(raw.cycles).unwrap_or(0.0),
        }
    }

    /// The rule in force: only while playing the NG+ slot.
    pub fn active_rule(&self) -> Option<Rule> {
        (self.slot == Slot::NgPlus).then_some(self.rule)
    }

    /// The record of a new cycle (`startNewGamePlus`). `random` is `Math.random()`.
    pub fn next_cycle(self, random: f64) -> Self {
        // `(x + 1) | 0` wraps.
        let seed = ((random * 2_147_483_648.0).floor() as i64 + 1) as i32;
        let rule = RULES[(i64::from(seed).unsigned_abs() % 2) as usize];
        Self { cleared: true, slot: Slot::NgPlus, seed: f64::from(seed), rule, cycles: self.cycles + 1.0 }
    }
}

/// FNV-1a over the UTF-16 units; a room's id is ASCII.
fn hash(text: &str) -> u32 {
    text.bytes().fold(2_166_136_261, |h, b| (h ^ u32::from(b)).wrapping_mul(16_777_619))
}

/// An entity of a room as this run has it: which one of the table, and where.
#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub of: &'static Entity,
    pub col: f64,
    pub row: f64,
    pub phase: Option<f64>,
}

impl From<&'static Entity> for Placed {
    fn from(of: &'static Entity) -> Self {
        Self { of, col: of.col, row: of.row, phase: of.phase }
    }
}

/// Chips swap among the room's own chip positions, and laser timing is nudged.
pub fn remix(room: Text, entities: &'static [Entity], seed: f64) -> Vec<Placed> {
    let mut state = (seed as i64 as u32 ^ hash(&room)) as i32;
    let mut rng = move || kit::js::mulberry32(&mut state);
    let mut spots: Vec<(f64, f64)> =
        entities.iter().filter(|e| &*e.kind == "chip").map(|chip| (chip.col, chip.row)).collect();
    for i in (1..spots.len()).rev() {
        let j = (rng() * (i + 1) as f64).floor() as usize;
        spots.swap(i, j);
    }
    let mut next = spots.into_iter();
    entities
        .iter()
        .map(|entity| {
            let mut placed = Placed::from(entity);
            match &*entity.kind {
                "chip" => {
                    if let Some((col, row)) = next.next() {
                        (placed.col, placed.row) = (col, row);
                    }
                }
                "laser" => {
                    let nudged = (entity.phase.unwrap_or(0.0) + (rng() - 0.5) * 0.3) % 1.0;
                    placed.phase = Some((nudged + 1.0) % 1.0);
                }
                _ => {}
            }
            placed
        })
        .collect()
}
