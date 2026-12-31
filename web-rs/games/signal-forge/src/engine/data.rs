//! The tables themselves (`data/*.json`, written from the TypeScript by `pnpm games:tables`), and what is looked up in
//! them.

use kit::data::{List, Map, Ref, Text};
use kit::table;

pub use super::tables::*;

pub static CARDS: Cards = table!("cards");
pub static RELICS: List<Relic> = table!("relics");
pub static ENEMIES: Enemies = table!("enemies");
pub static EVENTS: List<Event> = table!("events");
pub static TEXTS: Texts = table!("texts");
pub static ART: Art = table!("art");

/// A save is only opened when it names nothing the tables lack (`save.rs`), so these are always there.
fn known<T>(found: Option<&'static T>, what: &str, id: &str) -> &'static T {
    found.unwrap_or_else(|| panic!("unknown {what}: {id}"))
}

pub fn has_card(id: &str) -> bool {
    CARDS.cards.iter().any(|card| card.id.0 == id)
}
pub fn card(id: &str) -> &'static Card {
    known(CARDS.cards.iter().find(|card| card.id.0 == id), "card", id)
}
/// Cards that can be won or sold.
pub fn pool(rarity: Rarity) -> Vec<&'static Card> {
    CARDS.cards.iter().filter(|card| card.rarity == Some(rarity)).collect()
}
pub fn has_relic(id: &str) -> bool {
    RELICS.iter().any(|relic| relic.id.0 == id)
}
pub fn relic(id: &str) -> &'static Relic {
    known(RELICS.iter().find(|relic| relic.id.0 == id), "relic", id)
}
pub fn enemy(id: &str) -> &'static Enemy {
    known(ENEMIES.enemies.iter().find(|enemy| enemy.id.0 == id), "enemy", id)
}
pub fn has_enemy(id: &str) -> bool {
    ENEMIES.enemies.iter().any(|enemy| enemy.id.0 == id)
}
pub fn encounters(act: u8) -> &'static Encounters {
    known(ENEMIES.encounters.get(&act.to_string()), "act", "")
}
pub fn event(id: &str) -> &'static Event {
    known(EVENTS.iter().find(|event| event.id.0 == id), "event", id)
}
pub fn has_event(id: &str) -> bool {
    EVENTS.iter().any(|event| event.id.0 == id)
}
pub fn label(key: &str) -> &'static str {
    TEXTS.labels.get(key).map_or("", |label| label.0)
}
