//! The 52 cards, and what one does (`constants.ts`, `deck.ts`).

use serde::{Deserialize, Serialize};

use super::data::{Color, Effect, RULES};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Card {
    pub id: String,
    pub color: Color,
    pub rank: i32,
}

/// A seven swaps, whatever its colour.
pub fn effect_of(card: &Card) -> Effect {
    if card.rank == RULES.swap_rank {
        return Effect::Swap;
    }
    let found = RULES.colors.iter().find(|(color, _)| *color == card.color);
    found.map_or(Effect::Swap, |(_, effect)| *effect)
}

pub fn needs_target(card: &Card) -> bool {
    matches!(effect_of(card), Effect::Accuse | Effect::Scry | Effect::Swap)
}

/// A fresh, ordered deck.
pub fn build_deck() -> Vec<Card> {
    let mut deck = Vec::new();
    for (color, _) in RULES.colors.iter() {
        for &rank in RULES.ranks.iter() {
            deck.push(Card { id: format!("c{}", deck.len()), color: *color, rank });
        }
    }
    deck
}
