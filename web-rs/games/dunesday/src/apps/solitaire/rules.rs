//! Klondike, function for function as `os/apps/SolitaireApp.tsx` has it. Piles: 0 stock, 1 waste, 2–5 foundations,
//! 6–12 tableau. `tests/games.rs` holds it to the TypeScript.

use serde::{Deserialize, Serialize};

use crate::apps::cards::deck::{ALL_SUITS, Card, make_deck, shuffle};

pub const STOCK: usize = 0;
pub const WASTE: usize = 1;
pub const F0: usize = 2;
pub const T0: usize = 6;
pub const PILES: usize = 13;

pub fn is_found(p: usize) -> bool {
    (F0..T0).contains(&p)
}

pub fn is_tab(p: usize) -> bool {
    p >= T0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    pub piles: Vec<Vec<Card>>,
    pub score: i64,
    pub moves: i64,
    /// 1 or 3.
    pub draw: u8,
    pub started_at: Option<f64>,
    pub ended_at: Option<f64>,
    pub won: bool,
}

/// `i` is -1 and `dst` -1 for "turn the stock" (in hints).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Move {
    pub src: usize,
    pub i: i32,
    pub dst: i32,
}

impl Move {
    pub fn new(src: usize, i: usize, dst: usize) -> Self {
        Self { src, i: i as i32, dst: dst as i32 }
    }
}

pub fn new_game(draw: u8, rand: &mut dyn FnMut() -> f64) -> Game {
    let mut deck = make_deck(&ALL_SUITS, 1);
    shuffle(&mut deck, rand);
    let mut piles = vec![Vec::new(); PILES];
    let mut k = 0;
    for c in 0..7 {
        for r in 0..=c {
            let card = deck[k];
            k += 1;
            piles[T0 + c].push(if r == c { card.face_up() } else { card });
        }
    }
    piles[STOCK] = deck.split_off(k);
    Game { piles, score: 0, moves: 0, draw, started_at: None, ended_at: None, won: false }
}

fn can_found(card: Card, pile: &[Card]) -> bool {
    match pile.last() {
        Some(top) => top.suit == card.suit && card.rank == top.rank + 1,
        None => card.rank == 1,
    }
}

fn can_tab(card: Card, pile: &[Card]) -> bool {
    match pile.last() {
        Some(top) => top.up && top.red() != card.red() && card.rank + 1 == top.rank,
        None => card.rank == 13,
    }
}

impl Game {
    /// May the card at `i` of pile `p` be picked up, with all above it?
    pub fn can_pick(&self, p: usize, i: i32) -> bool {
        let pile = &self.piles[p];
        let Ok(i) = usize::try_from(i) else { return false };
        if i >= pile.len() {
            return false;
        }
        if p == WASTE || is_found(p) {
            return i == pile.len() - 1;
        }
        is_tab(p) && pile[i].up
    }

    /// The deepest card a keyboard selection on `p` can carry, or -1.
    pub fn pick_index(&self, p: usize) -> i32 {
        let pile = &self.piles[p];
        if pile.is_empty() {
            return -1;
        }
        if p == WASTE || is_found(p) {
            return pile.len() as i32 - 1;
        }
        if is_tab(p) {
            return pile.iter().position(|c| c.up).map_or(-1, |i| i as i32);
        }
        -1
    }

    pub fn legal(&self, mv: Move) -> bool {
        let Ok(dst) = usize::try_from(mv.dst) else { return false };
        if mv.src == dst || !self.can_pick(mv.src, mv.i) {
            return false;
        }
        let card = self.piles[mv.src][mv.i as usize];
        if is_found(dst) {
            return self.piles[mv.src].len() - mv.i as usize == 1 && can_found(card, &self.piles[dst]);
        }
        is_tab(dst) && can_tab(card, &self.piles[dst])
    }

    fn finish(mut self, now: f64) -> Self {
        let n: usize = self.piles[F0..T0].iter().map(Vec::len).sum();
        self.won = n == 52;
        self.started_at.get_or_insert(now);
        self.ended_at = self.won.then_some(now);
        self
    }

    /// The move, which the caller has found legal.
    pub fn apply(&self, mv: Move, now: f64) -> Self {
        let mut next = self.clone();
        let (src, dst) = (mv.src, mv.dst as usize);
        let moving = next.piles[src].split_off(mv.i as usize);
        let mut score = next.score;
        if is_found(dst) && !is_found(src) {
            score += 10;
        }
        if src == WASTE && is_tab(dst) {
            score += 5;
        }
        if is_found(src) && is_tab(dst) {
            score -= 15;
        }
        if is_tab(src)
            && let Some(under) = next.piles[src].last_mut()
            && !under.up
        {
            under.up = true;
            score += 5;
        }
        next.piles[dst].extend(moving);
        next.score = score.max(0);
        next.moves += 1;
        next.finish(now)
    }

    /// Cards turned from the stock, or the waste turned back. None when both are empty.
    pub fn draw_stock(&self, now: f64) -> Option<Self> {
        let mut next = self.clone();
        if next.piles[STOCK].is_empty() {
            if next.piles[WASTE].is_empty() {
                return None;
            }
            let waste = std::mem::take(&mut next.piles[WASTE]);
            next.piles[STOCK] = waste.into_iter().rev().map(Card::face_down).collect();
        } else {
            let n = usize::from(next.draw).min(next.piles[STOCK].len());
            let at = next.piles[STOCK].len() - n;
            let turned = next.piles[STOCK].split_off(at);
            next.piles[WASTE].extend(turned.into_iter().rev().map(Card::face_up));
        }
        next.moves += 1;
        Some(next.finish(now))
    }

    /// Where a click sends the card at `i`: a foundation, then a built pile, then a space.
    pub fn best_dest(&self, src: usize, i: i32) -> Option<usize> {
        let fits = |dst: usize| self.legal(Move { src, i, dst: dst as i32 });
        if let Some(f) = (F0..T0).find(|&f| fits(f)) {
            return Some(f);
        }
        let mut space = None;
        for t in (T0..PILES).filter(|&t| fits(t)) {
            if !self.piles[t].is_empty() {
                return Some(t);
            }
            space = space.or(Some(t));
        }
        // A king already at the bottom of a column gains nothing from a space.
        space.filter(|_| !(is_tab(src) && i == 0))
    }

    /// The card of `src` that fits `dst`, or -1.
    pub fn fit_index(&self, src: usize, dst: usize) -> i32 {
        let from = self.pick_index(src);
        if from < 0 {
            return -1;
        }
        (from..self.piles[src].len() as i32).find(|&i| self.legal(Move { src, i, dst: dst as i32 })).unwrap_or(-1)
    }

    /// Legal, useful moves, best first.
    pub fn hints(&self) -> Vec<Move> {
        let mut ranked: Vec<(u8, Move)> = Vec::new();
        for src in std::iter::once(WASTE).chain(T0..PILES) {
            let Some(i) = self.piles[src].len().checked_sub(1) else { continue };
            if let Some(mv) = (F0..T0).map(|f| Move::new(src, i, f)).find(|&mv| self.legal(mv)) {
                ranked.push((0, mv));
            }
        }
        for src in T0..PILES {
            let i = self.pick_index(src);
            if i < 0 {
                continue;
            }
            let mut space_used = false;
            for t in T0..PILES {
                let mv = Move { src, i, dst: t as i32 };
                if !self.legal(mv) {
                    continue;
                }
                let empty = self.piles[t].is_empty();
                if empty && (i == 0 || space_used) {
                    continue;
                }
                space_used |= empty;
                ranked.push((if i > 0 { 1 } else { 3 }, mv));
            }
        }
        if let Some(w) = self.piles[WASTE].len().checked_sub(1) {
            ranked.extend((T0..PILES).map(|t| Move::new(WASTE, w, t)).filter(|&mv| self.legal(mv)).map(|mv| (2, mv)));
        }
        kit::js::sort_few(&mut ranked, |r| r.0);
        let mut out: Vec<Move> = ranked.into_iter().map(|r| r.1).collect();
        if out.is_empty() && !(self.piles[STOCK].is_empty() && self.piles[WASTE].is_empty()) {
            out.push(Move { src: STOCK, i: -1, dst: -1 });
        }
        out
    }

    pub fn can_auto(&self) -> bool {
        !self.won
            && self.piles[STOCK].is_empty()
            && self.piles[WASTE].is_empty()
            && self.piles[T0..].iter().all(|p| p.iter().all(|c| c.up))
    }

    /// One card to its foundation, the lowest first.
    pub fn auto_step(&self, now: f64) -> Option<Self> {
        let mut best = None;
        let mut rank = 99;
        for t in T0..PILES {
            let Some(i) = self.piles[t].len().checked_sub(1) else { continue };
            if self.piles[t][i].rank >= rank {
                continue;
            }
            if let Some(mv) = (F0..T0).map(|f| Move::new(t, i, f)).find(|&mv| self.legal(mv)) {
                (best, rank) = (Some(mv), self.piles[t][i].rank);
            }
        }
        best.map(|mv| self.apply(mv, now))
    }
}
