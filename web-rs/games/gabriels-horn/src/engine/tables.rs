//! The shapes of the tables (`tables.ts` writes them, `build.rs` reads them). A field that is not named here stops the
//! build.

use kit::data::{List, Map, Text};
use serde::{Deserialize, Serialize};

kit::names! {
    /// A card's colour, which is what it does.
    Color { Azure = "azure", Crimson = "crimson", Verdant = "verdant", Amber = "amber" }
}

kit::names! {
    /// What playing a card does.
    Effect { Glimpse = "glimpse", Accuse = "accuse", Ward = "ward", Scry = "scry", Swap = "swap" }
}

kit::names! {
    /// How well a computer player plays.
    BotLevel { Easy = "easy", Steady = "steady", Sharp = "sharp" }
}

/// Which colours still do anything.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Effects {
    pub azure: bool,
    pub crimson: bool,
    pub verdant: bool,
    pub amber: bool,
}

/// The parts of the rulebook a table can change.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HouseRules {
    pub penalty_draw: i32,
    pub play_draw: i32,
    pub starting_hand: i32,
    pub dice_count: i32,
    pub action_ms: i32,
    pub claim_ms: i32,
    pub call_ms: i32,
    pub min_turns_before_end: i32,
    pub horn_must_be_strictly_lowest: bool,
    pub swap_enabled: bool,
    pub effects: Effects,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bound {
    pub min: i32,
    pub max: i32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Bounds {
    pub penalty_draw: Bound,
    pub play_draw: Bound,
    pub starting_hand: Bound,
    pub dice_count: Bound,
    pub action_ms: Bound,
    pub claim_ms: Bound,
    pub call_ms: Bound,
    pub min_turns_before_end: Bound,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhaseMs {
    pub action: i32,
    pub claim: i32,
    pub call: i32,
    pub reveal: i32,
    #[serde(rename = "final")]
    pub last: i32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rules {
    pub min_players: i32,
    pub max_players: i32,
    pub mirror_name: Text,
    pub dice_count: i32,
    pub die_faces: i32,
    pub starting_hand: i32,
    pub penalty_draw: i32,
    pub play_draw: i32,
    pub swap_rank: i32,
    /// In the deck's order, each with its effect.
    pub colors: List<(Color, Effect)>,
    pub ranks: List<i32>,
    pub phase_ms: PhaseMs,
    pub reconnect_grace_ms: i32,
    pub chat_max_length: i32,
    pub chat_history: i32,
    pub bot_levels: List<BotLevel>,
    pub max_claim_ms: f64,
    pub defaults: HouseRules,
    pub bounds: Bounds,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Art {
    pub still_life: Text,
    pub backdrop: Text,
    pub icons: Map<Text>,
}
