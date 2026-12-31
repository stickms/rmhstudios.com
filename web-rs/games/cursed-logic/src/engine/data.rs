//! The tables themselves (`data/*.json`, written from the TypeScript by `pnpm games:tables`), and what is looked up in
//! them.

use kit::data::{List, Map, Text};
use kit::table;

pub use super::tables::*;

pub static RULES: Rules = table!("rules");
pub static ART: Art = table!("art");
/// The English of the names and rules the engine's ids have.
pub static WORDS: Map<Text> = table!("words");

/// The number a list of pairs has for `id`.
fn of<K: PartialEq, V: Copy + Default>(pairs: List<(K, V)>, id: K) -> V {
    pairs.iter().find(|(had, _)| *had == id).map(|(_, value)| *value).unwrap_or_default()
}

pub fn protocol(id: ProtocolId) -> &'static Protocol {
    let found = RULES.protocols.iter().find(|protocol| protocol.id == id);
    found.unwrap_or(&RULES.protocols[0])
}
pub fn price(item: Item) -> i32 {
    of(RULES.shop_prices, item)
}
pub fn bonus(pact: Pact) -> f64 {
    of(RULES.pacts, pact)
}
pub fn action_cost(action: Action) -> i32 {
    of(RULES.action_cost, action)
}
/// Sectors are counted from 1. One outside the ladder is the nearest on it.
pub fn sector(index: i32) -> &'static Sector {
    let last = RULES.sectors.len() as i32;
    &RULES.sectors[(index.clamp(1, last) - 1) as usize]
}
pub fn total_duels() -> i32 {
    RULES.sectors.iter().map(|sector| sector.duels).sum()
}
