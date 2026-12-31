//! The client's copy of one order book, kept from a snapshot and its deltas (`engine/book.ts`).

use super::decimal::{PRICE_DECIMALS, number, to_units};
use super::types::{Level, Levels};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Applied {
    Applied,
    Stale,
    Gap,
}

#[derive(Clone, Debug, Default)]
pub struct Book {
    pub seq: f64,
    bids: Vec<Level>,
    asks: Vec<Level>,
}

fn set(side: &mut Vec<Level>, level: &Level) {
    let at = side.iter().position(|(px, _)| *px == level.0);
    match (at, number(&level.1) == 0.0) {
        (Some(at), true) => drop(side.remove(at)),
        (Some(at), false) => side[at].1.clone_from(&level.1),
        (None, true) => {}
        (None, false) => side.push(level.clone()),
    }
}

impl Book {
    pub fn new(seq: f64, snapshot: &Levels) -> Self {
        let mut book = Self { seq, ..Self::default() };
        for (side, levels) in [(&mut book.bids, &snapshot.bids), (&mut book.asks, &snapshot.asks)] {
            for level in levels {
                match side.iter_mut().find(|(px, _)| *px == level.0) {
                    Some(had) => had.1.clone_from(&level.1),
                    None => side.push(level.clone()),
                }
            }
        }
        book
    }

    pub fn apply(&mut self, seq: f64, delta: &Levels) -> Applied {
        if seq <= self.seq {
            return Applied::Stale;
        }
        if seq != self.seq + 1.0 {
            return Applied::Gap;
        }
        for level in &delta.bids {
            set(&mut self.bids, level);
        }
        for level in &delta.asks {
            set(&mut self.asks, level);
        }
        self.seq = seq;
        Applied::Applied
    }

    /// Best first: bids high to low, asks low to high.
    pub fn levels(&self, bids: bool, depth: usize) -> Vec<Level> {
        let side = if bids { &self.bids } else { &self.asks };
        let mut rows: Vec<(i64, Level)> =
            side.iter().map(|l| (to_units(&l.0, PRICE_DECIMALS).unwrap_or(0), l.clone())).collect();
        rows.sort_by(|a, b| if bids { b.0.cmp(&a.0) } else { a.0.cmp(&b.0) });
        rows.into_iter().take(depth).map(|(_, level)| level).collect()
    }
}
