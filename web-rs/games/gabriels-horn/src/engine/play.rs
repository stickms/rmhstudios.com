//! The engine's one door for the traces (`trace.ts`): a table's rules and its seats' counts, and what is done to them.

use kit::json::Raw;
use serde::{Deserialize, Serialize};

use super::data::{Effect, HouseRules, RULES};
use super::deck::{self, Card};
use super::rules::{self, Change};
use super::table_read::{self, Acc, Summary};

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Play {
    pub rules: HouseRules,
    pub changes: Vec<Change>,
    pub rows: Vec<Acc>,
    pub summaries: Vec<Summary>,
    pub average: Summary,
    pub cards: Vec<Seen>,
}

/// A card that was looked at.
#[derive(Clone, Serialize, Deserialize)]
pub struct Seen {
    pub card: Card,
    pub effect: Effect,
    pub target: bool,
}

#[derive(Debug, Deserialize)]
pub enum Act {
    /// `clampHouseRules` over the rules in force, of whatever this JSON is.
    Rules(String),
    /// And over the shipped ones, with nothing to say.
    Reset,
    Claim(usize, bool, f64),
    Call(usize, bool),
    /// The card at this place of a fresh deck.
    Draw(usize),
}

/// To six places: the check reads a longer fraction back a last digit off.
fn six(s: Summary) -> Summary {
    let six = |v: Option<f64>| v.map(|v| (v * 1e6 + 0.5).floor() / 1e6);
    Summary { bluff_rate: six(s.bluff_rate), call_accuracy: six(s.call_accuracy), tell_seconds: six(s.tell_seconds) }
}

impl Play {
    pub fn after(&self, act: &Act) -> Option<Self> {
        let mut next = self.clone();
        match act {
            Act::Rules(text) => next.rules = rules::clamp(Some(&Raw(text.clone())), &self.rules),
            Act::Reset => next.rules = rules::of(None),
            Act::Claim(seat, lie, ms) => next.rows.get_mut(*seat)?.record_claim(*lie, *ms),
            Act::Call(seat, correct) => next.rows.get_mut(*seat)?.record_call(*correct),
            Act::Draw(at) => {
                let card = deck::build_deck().into_iter().nth(*at)?;
                let (effect, target) = (deck::effect_of(&card), deck::needs_target(&card));
                next.cards.push(Seen { card, effect, target });
            }
        }
        next.changes = rules::diff(&RULES.defaults, &next.rules);
        next.summaries = next.rows.iter().map(|row| six(row.summary())).collect();
        next.average = six(table_read::average(&next.rows));
        Some(next)
    }
}
