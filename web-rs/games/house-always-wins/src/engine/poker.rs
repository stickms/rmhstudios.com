//! `poker.ts`, and the glue of the table (`PokerGame.tsx`): the chips and the tab are the run's own, no coins.

use serde::{Deserialize, Serialize};

use super::Events;
use super::data::WORDS;
use super::save::Run;

pub const STAKES: [f64; 3] = [10.0, 25.0, 50.0];
pub const SUITS: [&str; 4] = ["♠", "♥", "♦", "♣"];
pub const SUIT_RED: [bool; 4] = [false, true, true, false];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Card {
    /// 2 to 14.
    pub rank: u8,
    /// 0 to 3.
    pub suit: u8,
}

pub fn rank_label(rank: u8) -> String {
    match rank {
        11 => "J".to_owned(),
        12 => "Q".to_owned(),
        13 => "K".to_owned(),
        14 => "A".to_owned(),
        _ => rank.to_string(),
    }
}

pub fn deck(random: &mut dyn FnMut() -> f64) -> Vec<Card> {
    let mut deck: Vec<Card> = (0..4).flat_map(|suit| (2..=14).map(move |rank| Card { rank, suit })).collect();
    for i in (1..deck.len()).rev() {
        let j = (random() * (i + 1) as f64).floor() as usize;
        deck.swap(i, j);
    }
    deck
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Value {
    /// Into the names of the hands.
    pub rank: usize,
    pub tiebreak: Vec<u8>,
}

fn counts(hand: &[Card]) -> [usize; 15] {
    let mut counts = [0; 15];
    for card in hand {
        counts[usize::from(card.rank.min(14))] += 1;
    }
    counts
}

pub fn evaluate(hand: &[Card]) -> Value {
    let counts = counts(hand);
    // Ranks ordered by how many, then by rank, both downwards.
    let mut ordered = Vec::new();
    for count in (1..=5).rev() {
        ordered.extend((2..=14u8).rev().filter(|&r| counts[usize::from(r)] == count));
    }
    let distinct: Vec<u8> = (2..=14u8).filter(|&r| counts[usize::from(r)] > 0).collect();
    let straight_high = match distinct.as_slice() {
        [a, _, _, _, e] if e - a == 4 => *e,
        [2, 3, 4, 5, 14] => 5,
        _ => 0,
    };
    let flush = hand.iter().all(|card| Some(card.suit) == hand.first().map(|c| c.suit));
    let straight = straight_high > 0;
    let most = |at: usize| ordered.get(at).map_or(0, |&r| counts[usize::from(r)]);
    let ranks_down = || {
        let mut ranks: Vec<u8> = hand.iter().map(|card| card.rank).collect();
        kit::js::sort_few(&mut ranks, |&r| std::cmp::Reverse(r));
        ranks
    };
    let (rank, tiebreak) = if straight && flush {
        (8, vec![straight_high])
    } else if most(0) == 4 {
        (7, ordered)
    } else if most(0) == 3 && most(1) == 2 {
        (6, ordered)
    } else if flush {
        (5, ranks_down())
    } else if straight {
        (4, vec![straight_high])
    } else if most(0) == 3 {
        (3, ordered)
    } else if most(0) == 2 && most(1) == 2 {
        (2, ordered)
    } else if most(0) == 2 {
        (1, ordered)
    } else {
        (0, ranks_down())
    };
    Value { rank, tiebreak }
}

pub fn hand_name(rank: usize) -> &'static str {
    WORDS.hands.0.get(rank).map_or("", |name| name.0)
}

pub fn ai_hold(hand: &[Card]) -> Vec<bool> {
    let counts = counts(hand);
    let rank = evaluate(hand).rank;
    if rank >= 4 {
        return vec![true; hand.len()];
    }
    if rank >= 1 {
        return hand.iter().map(|c| counts[usize::from(c.rank.min(14))] >= 2).collect();
    }
    if let Some(suit) = (0..4).find(|&s| hand.iter().filter(|c| c.suit == s).count() == 4) {
        return hand.iter().map(|c| c.suit == suit).collect();
    }
    let high = hand.iter().map(|c| c.rank).max().unwrap_or(0);
    if hand.iter().any(|c| c.rank >= 11) {
        return hand.iter().map(|c| c.rank >= 11).collect();
    }
    hand.iter().map(|c| c.rank == high).collect()
}

fn replace(hand: &[Card], hold: &[bool], deck: &mut Vec<Card>) -> Vec<Card> {
    hand.iter()
        .enumerate()
        .map(|(i, &card)| if hold.get(i) == Some(&true) { card } else { deck.pop().unwrap_or(card) })
        .collect()
}

kit::names!(Phase { Stake = "stake", Draw = "draw", Showdown = "showdown" });
kit::names!(Outcome { Win = "win", Lose = "lose", Tie = "tie" });

/// What a hand does to the tab and the chips (`settleStake`).
pub fn settle(outcome: Outcome, stake: f64, run: &mut Run) -> String {
    let n = kit::js::short;
    match outcome {
        Outcome::Win => {
            let to_debt = stake.min(run.debt);
            let leftover = stake - to_debt;
            run.debt -= to_debt;
            run.chips += leftover;
            if to_debt > 0.0 {
                let more = if leftover != 0.0 { format!(", +{} chips", n(leftover)) } else { String::new() };
                format!("You take the pot. Tab cut by {}{more}.", n(to_debt))
            } else {
                format!("You take the pot. +{} chips.", n(stake))
            }
        }
        Outcome::Lose => {
            let from_chips = stake.min(run.chips);
            let rest = stake - from_chips;
            run.debt += rest;
            run.chips -= from_chips;
            if rest > 0.0 {
                let chips = if from_chips != 0.0 { format!("−{} chips, ", n(from_chips)) } else { String::new() };
                format!("The house rakes it in. {chips}tab up by {}.", n(rest))
            } else {
                format!("The house rakes it in. −{} chips.", n(stake))
            }
        }
        Outcome::Tie => "Split pot. Your stake comes back.".to_owned(),
    }
}

/// The table, from when it is sat at until it is left.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Table {
    pub phase: Phase,
    pub stake: f64,
    pub player: Vec<Card>,
    pub ai: Vec<Card>,
    pub hold: Vec<bool>,
    pub deck: Vec<Card>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<Outcome>,
    pub player_rank: usize,
    pub ai_rank: usize,
    pub message: String,
}

impl Default for Table {
    fn default() -> Self {
        Self {
            phase: Phase::Stake,
            stake: 10.0,
            player: Vec::new(),
            ai: Vec::new(),
            hold: vec![false; 5],
            deck: Vec::new(),
            outcome: None,
            player_rank: 0,
            ai_rank: 0,
            message: String::new(),
        }
    }
}

impl Table {
    /// Only from the stake: two quick presses deal one hand.
    pub fn deal(&mut self, stake: f64, random: &mut dyn FnMut() -> f64, events: &mut Events) -> bool {
        if self.phase != Phase::Stake || !STAKES.contains(&stake) {
            return false;
        }
        let mut deck = deck(random);
        let player: Vec<Card> = (0..5).filter_map(|_| deck.pop()).collect();
        let ai: Vec<Card> = (0..5).filter_map(|_| deck.pop()).collect();
        *self = Self { phase: Phase::Draw, stake, player, ai, deck, ..Self::default() };
        events.sfx("deal");
        true
    }

    pub fn toggle(&mut self, at: usize) -> bool {
        let can = self.phase == Phase::Draw && at < self.hold.len();
        if can {
            self.hold[at] = !self.hold[at];
        }
        can
    }

    /// Only once for a hand: the debt and the chips are kept.
    pub fn draw(&mut self, run: &mut Run, events: &mut Events) -> bool {
        if self.phase != Phase::Draw {
            return false;
        }
        self.phase = Phase::Showdown;
        self.player = replace(&self.player, &self.hold, &mut self.deck);
        let mask = ai_hold(&self.ai);
        self.ai = replace(&self.ai, &mask, &mut self.deck);
        let (player, ai) = (evaluate(&self.player), evaluate(&self.ai));
        let outcome = match player.cmp(&ai) {
            std::cmp::Ordering::Greater => Outcome::Win,
            std::cmp::Ordering::Less => Outcome::Lose,
            std::cmp::Ordering::Equal => Outcome::Tie,
        };
        (self.player_rank, self.ai_rank) = (player.rank, ai.rank);
        self.outcome = Some(outcome);
        events.sfx(match outcome {
            Outcome::Win => "win",
            Outcome::Lose => "lose",
            Outcome::Tie => "ui",
        });
        self.message = settle(outcome, self.stake, run);
        true
    }

    pub fn again(&mut self) -> bool {
        let can = self.phase == Phase::Showdown;
        if can {
            self.phase = Phase::Stake;
        }
        can
    }
}
