//! The rules, with no page in them: `lib/globeset/{cards,solver,game}.ts`.

pub mod globe;
pub mod play;
pub mod save;
pub mod share;

use kit::js::mulberry32;
use serde::{Deserialize, Serialize, Serializer};

pub const COLOR_COUNT: u32 = 6;
pub const DECK_SIZE: u8 = 63;
pub const BOARD_SIZE: usize = 7;

pub type Card = u8;

pub fn xor_all(cards: &[Card]) -> u8 {
    cards.iter().fold(0, |acc, card| acc ^ card)
}

pub fn is_card(card: Card) -> bool {
    (1..=DECK_SIZE).contains(&card)
}

/// Non-empty, all cards distinct, and XOR zero.
pub fn is_globe_set(cards: &[Card]) -> bool {
    !cards.is_empty()
        && cards.iter().enumerate().all(|(i, &card)| is_card(card) && !cards[..i].contains(&card))
        && xor_all(cards) == 0
}

/// Row reduction over GF(2): the pivot rows as (vector, provenance) by highest bit, and the null space's basis.
type Eliminated = ([Option<(u8, u32)>; 6], Vec<u32>);

fn eliminate(cards: &[Card]) -> Eliminated {
    let mut pivots = [None; 6];
    let mut null_space = Vec::new();
    for (i, &card) in cards.iter().take(31).enumerate() {
        let (mut vector, mut provenance) = (card, 1u32 << i);
        let mut placed = false;
        for bit in (0..COLOR_COUNT as usize).rev() {
            if (vector >> bit) & 1 == 0 {
                continue;
            }
            match pivots[bit] {
                None => {
                    pivots[bit] = Some((vector, provenance));
                    placed = true;
                    break;
                }
                Some((v, p)) => {
                    vector ^= v;
                    provenance ^= p;
                }
            }
        }
        if !placed {
            null_space.push(provenance);
        }
    }
    (pivots, null_space)
}

fn indices_of(mask: u32) -> Vec<usize> {
    (0..32).filter(|i| (mask >> i) & 1 == 1).collect()
}

/// The first of the smallest GlobeSets, by size and then by index: what the hint points at and the solver plays.
pub fn find_smallest(cards: &[Card]) -> Option<Vec<usize>> {
    let (_, null_space) = eliminate(cards);
    let dimension = null_space.len().min(20);
    let mut best: Option<Vec<usize>> = None;
    // The TypeScript enumerates at most 4096 before it sorts.
    for combo in 1..(1u32 << dimension).min(4097) {
        let mask = (0..dimension).filter(|b| (combo >> b) & 1 == 1).fold(0, |m, b| m ^ null_space[b]);
        let found = indices_of(mask);
        if best.as_ref().is_none_or(|best| (found.len(), &found) < (best.len(), best)) {
            best = Some(found);
        }
    }
    best
}

/// Can this partial selection still become a GlobeSet with cards of this board?
pub fn viable(board: &[Card], selected: &[usize]) -> bool {
    let mut target = selected.iter().fold(0, |acc, &i| acc ^ board[i]);
    if target == 0 {
        return !selected.is_empty();
    }
    let rest: Vec<Card> = (0..board.len()).filter(|i| !selected.contains(i)).map(|i| board[i]).collect();
    let (pivots, _) = eliminate(&rest);
    for bit in (0..6).rev() {
        if let Some((vector, _)) = pivots[bit]
            && (target >> bit) & 1 == 1
        {
            target ^= vector;
        }
    }
    target == 0
}

/// `YYYY-MM-DD` to the seed of that day's deck.
pub fn seed_from_date(date_key: &str) -> u32 {
    let mut parts = date_key.split('-').map(|part| part.parse::<u32>().unwrap_or(0));
    let [y, m, d] = [(); 3].map(|()| parts.next().unwrap_or(0));
    (y.wrapping_mul(10000).wrapping_add(m * 100).wrapping_add(d)) ^ 0x5052_5354
}

/// The full deck, shuffled by a seeded Fisher-Yates.
pub fn deal_from_seed(seed: u32) -> Vec<Card> {
    let mut state = seed as i32;
    let mut deck: Vec<Card> = (1..=DECK_SIZE).collect();
    for i in (1..deck.len()).rev() {
        let j = (mulberry32(&mut state) * (i + 1) as f64).floor() as usize;
        deck.swap(i, j);
    }
    deck
}

pub fn deal_for_date(date_key: &str) -> Vec<Card> {
    deal_from_seed(seed_from_date(date_key))
}

/// A whole number is written with no `.0`, as script writes it.
pub(crate) fn whole<S: Serializer>(value: &f64, to: S) -> Result<S::Ok, S::Error> {
    if value.fract() == 0.0 && value.abs() < 9e15 { to.serialize_i64(*value as i64) } else { to.serialize_f64(*value) }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub cards: Vec<Card>,
    #[serde(serialize_with = "whole")]
    pub at_ms: f64,
    pub by_solver: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Playing,
    Complete,
}

/// `RunState`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub deck: Vec<Card>,
    pub board: Vec<Card>,
    pub draw_index: usize,
    pub board_size: usize,
    pub found: Vec<Found>,
    pub misses: u32,
    pub hints: u32,
    pub solver_used: bool,
    pub status: Status,
}

impl Run {
    pub fn new(deck: Vec<Card>) -> Self {
        let mut run = Self {
            deck,
            board: Vec::new(),
            draw_index: 0,
            board_size: BOARD_SIZE,
            found: Vec::new(),
            misses: 0,
            hints: 0,
            solver_used: false,
            status: Status::Playing,
        };
        run.refill();
        run
    }

    fn refill(&mut self) {
        while self.board.len() < self.board_size && self.draw_index < self.deck.len() {
            self.board.push(self.deck[self.draw_index]);
            self.draw_index += 1;
        }
        if self.board.is_empty() && self.draw_index >= self.deck.len() {
            self.status = Status::Complete;
        }
    }

    pub fn complete(&self) -> bool {
        self.status == Status::Complete
    }

    pub fn cards_left(&self) -> usize {
        self.deck.len() - self.draw_index + self.board.len()
    }

    /// How far through the deck, 0 to 1.
    pub fn progress(&self) -> f64 {
        if self.deck.is_empty() {
            return 1.0;
        }
        (self.deck.len() - self.cards_left()) as f64 / self.deck.len() as f64
    }

    /// Takes the cards at these places of the board if they are a GlobeSet. A wrong one is a miss. False unless taken.
    pub fn submit(&mut self, indices: &[usize], at_ms: f64) -> bool {
        if self.complete() || indices.is_empty() {
            return false;
        }
        let mut unique = indices.to_vec();
        unique.sort_unstable();
        unique.dedup();
        let in_range = unique.iter().all(|&i| i < self.board.len()) && unique.len() == indices.len();
        let cards: Vec<Card> = if in_range { unique.iter().map(|&i| self.board[i]).collect() } else { Vec::new() };
        if !is_globe_set(&cards) {
            self.misses += 1;
            return false;
        }
        self.board.retain(|card| !cards.contains(card));
        self.found.push(Found { cards, at_ms, by_solver: false });
        self.refill();
        true
    }

    /// One step of the auto-solver. False when there is nothing to take.
    pub fn solve_step(&mut self, indices: &[usize], at_ms: f64) -> bool {
        let misses = self.misses;
        if !self.submit(indices, at_ms) {
            self.misses = misses;
            return false;
        }
        if let Some(last) = self.found.last_mut() {
            last.by_solver = true;
        }
        self.solver_used = true;
        true
    }

    /// A press on a card: the selection after it. It claims a GlobeSet the instant the colours pair up, and counts a
    /// dead end once, as the selection first stops being able to reach one (`GlobeSetGame.toggle`).
    pub fn toggle(&mut self, selected: &[Card], card: Card, at_ms: f64) -> Vec<Card> {
        let current: Vec<Card> = selected.iter().copied().filter(|c| self.board.contains(c)).collect();
        if !self.board.contains(&card) {
            return selected.to_vec();
        }
        let next = toggled(&current, card);
        let places = |run: &Self, cards: &[Card]| {
            cards.iter().filter_map(|c| run.board.iter().position(|b| b == c)).collect::<Vec<_>>()
        };
        if !next.is_empty() && xor_all(&next) == 0 {
            let indices = places(self, &next);
            if self.submit(&indices, at_ms) {
                return Vec::new();
            }
        }
        let was = current.is_empty() || viable(&self.board, &places(self, &current));
        let is = next.is_empty() || viable(&self.board, &places(self, &next));
        if was && !is {
            self.misses += 1;
        }
        next
    }

    /// The cards the next hint shows, given how many the last one did.
    pub fn hint(&mut self, shown: usize) -> Option<Vec<Card>> {
        let indices = find_smallest(&self.board)?;
        let reveal = indices.len().min(shown + 1);
        self.hints += 1;
        Some(indices.iter().take(reveal).map(|&i| self.board[i]).collect())
    }

    pub fn summary(&self, date_key: &str, puzzle_number: i64, time_seconds: f64) -> Summary {
        Summary {
            date_key: date_key.to_owned(),
            puzzle_number,
            time_seconds: (time_seconds + 0.5).floor().max(0.0),
            sizes: self.found.iter().map(|f| f.cards.len()).collect(),
            misses: self.misses,
            hints: self.hints,
            solver_used: self.solver_used,
        }
    }
}

/// `card` taken out of the selection, or put at its end.
pub fn toggled(selected: &[Card], card: Card) -> Vec<Card> {
    if selected.contains(&card) {
        selected.iter().copied().filter(|&c| c != card).collect()
    } else {
        let mut next = selected.to_vec();
        next.push(card);
        next
    }
}

/// `RunSummary`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub date_key: String,
    pub puzzle_number: i64,
    #[serde(serialize_with = "whole")]
    pub time_seconds: f64,
    pub sizes: Vec<usize>,
    pub misses: u32,
    pub hints: u32,
    pub solver_used: bool,
}

impl Summary {
    /// Points, 0 to 999. A solved-out run scores nothing.
    pub fn points(&self) -> u32 {
        if self.solver_used {
            return 0;
        }
        let ratio = (self.time_seconds / 600.0).min(1.0);
        let speed = (400.0 * (1.0 - ratio) + 0.5).floor() as i64;
        let penalty = i64::from(self.misses) * 15 + i64::from(self.hints) * 40;
        (500 + speed - penalty).clamp(10, 999) as u32
    }

    /// Found over attempted, a whole percentage.
    pub fn accuracy(&self) -> u32 {
        let attempts = self.sizes.len() + self.misses as usize;
        if attempts == 0 { 0 } else { (self.sizes.len() as f64 / attempts as f64 * 100.0 + 0.5).floor() as u32 }
    }
}
