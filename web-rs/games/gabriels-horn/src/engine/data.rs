//! The tables, compiled in.

pub use super::tables::{Art, BotLevel, Color, Effect, Effects, HouseRules, Rules};
use super::tables::{Bound, Bounds, PhaseMs};
use kit::data::{List, Map, Text};

pub static RULES: Rules = kit::table!("rules");
pub static ART: Art = kit::table!("art");
