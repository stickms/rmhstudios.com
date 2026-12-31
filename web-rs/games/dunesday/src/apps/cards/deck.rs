//! The cards themselves and the sums of the table (`os/apps/cards.tsx`): the deck, the shuffle, card sizes and fans.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Suit {
    S,
    H,
    D,
    C,
}

pub const ALL_SUITS: [Suit; 4] = [Suit::S, Suit::H, Suit::D, Suit::C];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    pub id: u32,
    pub suit: Suit,
    /// 1 is the ace, 13 the king.
    pub rank: u8,
    pub up: bool,
}

impl Card {
    pub fn red(self) -> bool {
        matches!(self.suit, Suit::H | Suit::D)
    }
    pub fn face_up(self) -> Self {
        Self { up: true, ..self }
    }
    pub fn face_down(self) -> Self {
        Self { up: false, ..self }
    }
}

/// `copies` of every suit and rank, face down, numbered from 0.
pub fn make_deck(suits: &[Suit], copies: usize) -> Vec<Card> {
    let mut out = Vec::new();
    for _ in 0..copies {
        for &suit in suits {
            for rank in 1..=13 {
                out.push(Card { id: out.len() as u32, suit, rank, up: false });
            }
        }
    }
    out
}

/// Fisher-Yates, as `lib/core/rng.ts` draws it.
pub fn shuffle<T>(items: &mut [T], rand: &mut dyn FnMut() -> f64) {
    for i in (1..items.len()).rev() {
        let j = (rand() * (i + 1) as f64).floor() as usize;
        items.swap(i, j);
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Metrics {
    pub gap: f64,
    pub cw: f64,
    pub ch: f64,
    pub left: f64,
}

impl Metrics {
    /// The left edge of column `i`.
    pub fn col(&self, i: usize) -> f64 {
        self.left + i as f64 * (self.cw + self.gap)
    }
}

fn round(value: f64) -> f64 {
    crate::engine::round(value)
}

/// `cols` columns and their gutters fit the width, and `tall` cards the height; a card is 5:7.
pub fn metrics(w: f64, h: f64, cols: usize, tall: f64) -> Metrics {
    let cols = cols as f64;
    let gap = round(w * 0.014).clamp(3.0, 14.0);
    let by_width = ((w - gap * (cols + 1.0)) / cols).floor();
    let by_height = ((h - gap * 3.0) / tall / 1.4).floor();
    let cw = by_width.min(by_height).min(116.0).max(16.0);
    let ch = round(cw * 1.4);
    let left = round((w - (cols * cw + (cols - 1.0) * gap)) / 2.0).max(gap);
    Metrics { gap, cw, ch, left }
}

/// How far down each card of a column sits; a column that would run past `avail` is pressed together.
pub fn fan_offsets(cards: &[Card], ch: f64, avail: f64, down: f64, up: f64) -> Vec<f64> {
    let mut raw = vec![0.0];
    let mut total = 0.0;
    for card in cards.iter().take(cards.len().saturating_sub(1)) {
        total += ch * if card.up { up } else { down };
        raw.push(total);
    }
    let k = if total > 0.0 && total + ch > avail { ((avail - ch) / total).max(0.04) } else { 1.0 };
    raw.iter().map(|y| round(y * k)).collect()
}
