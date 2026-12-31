//! Spider, function for function as `os/apps/SpiderApp.tsx` has it. Piles: 0 stock, 1–8 finished runs, 9–18 tableau.
//! `tests/games.rs` holds it to the TypeScript.

use serde::{Deserialize, Serialize};

use crate::apps::cards::deck::{ALL_SUITS, Card, Suit, make_deck, shuffle};
pub use crate::apps::solitaire::rules::Move;

pub const STOCK: usize = 0;
pub const F0: usize = 1;
pub const T0: usize = 9;
pub const PILES: usize = 19;

pub fn is_tab(p: usize) -> bool {
    p >= T0
}

pub fn suit_set(suits: u8) -> &'static [Suit] {
    match suits {
        2 => &[Suit::S, Suit::H],
        4 => &ALL_SUITS,
        _ => &[Suit::S],
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    pub piles: Vec<Vec<Card>>,
    pub score: i64,
    pub moves: i64,
    /// 1, 2 or 4.
    pub suits: u8,
    pub done: usize,
    pub started_at: Option<f64>,
    pub ended_at: Option<f64>,
    pub won: bool,
}

pub fn new_game(suits: u8, rand: &mut dyn FnMut() -> f64) -> Game {
    let mut deck = make_deck(suit_set(suits), 8 / usize::from(suits));
    shuffle(&mut deck, rand);
    let mut piles = vec![Vec::new(); PILES];
    let mut k = 0;
    for c in 0..10 {
        let n = if c < 4 { 6 } else { 5 };
        for r in 0..n {
            let card = deck[k];
            k += 1;
            piles[T0 + c].push(if r == n - 1 { card.face_up() } else { card });
        }
    }
    piles[STOCK] = deck.split_off(k);
    Game { piles, score: 500, moves: 0, suits, done: 0, started_at: None, ended_at: None, won: false }
}

/// The bottom of the movable same-suit run on top of a column, or -1.
pub fn run_start(pile: &[Card]) -> i32 {
    let Some(mut i) = pile.len().checked_sub(1) else { return -1 };
    if !pile[i].up {
        return -1;
    }
    while i > 0 && pile[i - 1].up && pile[i - 1].suit == pile[i].suit && pile[i - 1].rank == pile[i].rank + 1 {
        i -= 1;
    }
    i as i32
}

/// Lifts a finished run off column `p` to the next foundation.
fn collect(piles: &mut [Vec<Card>], p: usize) -> usize {
    let Some(at) = piles[p].len().checked_sub(13) else { return 0 };
    let run = &piles[p][at..];
    let suit = run[0].suit;
    if run.iter().enumerate().any(|(k, c)| !c.up || c.suit != suit || usize::from(c.rank) != 13 - k) {
        return 0;
    }
    let Some(f) = (F0..T0).find(|&f| piles[f].is_empty()) else { return 0 };
    let mut run = piles[p].split_off(at);
    run.reverse();
    piles[f] = run;
    if let Some(under) = piles[p].last_mut() {
        under.up = true;
    }
    1
}

impl Game {
    pub fn can_pick(&self, p: usize, i: i32) -> bool {
        if !is_tab(p) {
            return false;
        }
        let start = run_start(&self.piles[p]);
        start >= 0 && i >= start && (i as usize) < self.piles[p].len()
    }

    pub fn legal(&self, mv: Move) -> bool {
        let Ok(dst) = usize::try_from(mv.dst) else { return false };
        if mv.src == dst || !is_tab(dst) || !self.can_pick(mv.src, mv.i) {
            return false;
        }
        self.piles[dst].last().is_none_or(|top| top.rank == self.piles[mv.src][mv.i as usize].rank + 1)
    }

    fn finish(mut self, gained: usize, now: f64) -> Self {
        self.done += gained;
        self.won = self.done == 8;
        self.score = (self.score - 1 + gained as i64 * 100).max(0);
        self.moves += 1;
        self.started_at.get_or_insert(now);
        self.ended_at = self.won.then_some(now);
        self
    }

    /// The move, which the caller has found legal.
    pub fn apply(&self, mv: Move, now: f64) -> Self {
        let mut next = self.clone();
        let dst = mv.dst as usize;
        let moving = next.piles[mv.src].split_off(mv.i as usize);
        if let Some(under) = next.piles[mv.src].last_mut() {
            under.up = true;
        }
        next.piles[dst].extend(moving);
        let gained = collect(&mut next.piles, dst);
        next.finish(gained, now)
    }

    /// One card onto every column. None when the stock is empty.
    pub fn deal_row(&self, now: f64) -> Option<Self> {
        if self.piles[STOCK].is_empty() {
            return None;
        }
        let mut next = self.clone();
        let at = next.piles[STOCK].len().saturating_sub(10);
        let dealt = next.piles[STOCK].split_off(at);
        for (c, card) in dealt.into_iter().rev().enumerate() {
            next.piles[T0 + c].push(card.face_up());
        }
        let gained = (0..10).map(|c| collect(&mut next.piles, T0 + c)).sum();
        Some(next.finish(gained, now))
    }

    pub fn has_empty_column(&self) -> bool {
        self.piles[T0..].iter().any(Vec::is_empty)
    }

    /// Where a click sends the card at `i`: a build of its suit, any build, then a space.
    pub fn best_dest(&self, src: usize, i: i32) -> Option<usize> {
        let card = self.piles[src][i as usize];
        let (mut any, mut space) = (None, None);
        for d in (T0..PILES).filter(|&d| self.legal(Move { src, i, dst: d as i32 })) {
            match self.piles[d].last() {
                Some(top) if top.suit == card.suit => return Some(d),
                Some(_) => any = any.or(Some(d)),
                None => space = space.or(Some(d)),
            }
        }
        any.or(space.filter(|_| i > 0))
    }

    pub fn fit_index(&self, src: usize, dst: usize) -> i32 {
        let start = run_start(&self.piles[src]);
        if start < 0 {
            return -1;
        }
        (start..self.piles[src].len() as i32).find(|&i| self.legal(Move { src, i, dst: dst as i32 })).unwrap_or(-1)
    }

    /// Useful moves, best first; `dst` -1 means deal.
    pub fn hints(&self) -> Vec<Move> {
        let mut ranked: Vec<(u8, Move)> = Vec::new();
        for src in T0..PILES {
            let pile = &self.piles[src];
            let i = run_start(pile);
            if i < 0 {
                continue;
            }
            let at = i as usize;
            let card = pile[at];
            let below = at.checked_sub(1).map(|b| pile[b]);
            let settled = below.is_some_and(|b| b.up && b.rank == card.rank + 1);
            let mut space_used = false;
            for dst in T0..PILES {
                let mv = Move { src, i, dst: dst as i32 };
                if !self.legal(mv) {
                    continue;
                }
                match self.piles[dst].last() {
                    None => {
                        if i == 0 || space_used || settled {
                            continue;
                        }
                        space_used = true;
                        ranked.push((3, mv));
                    }
                    Some(top) if top.suit == card.suit => ranked.push((0, mv)),
                    Some(_) if !settled => {
                        let r = if below.is_some_and(|b| !b.up) || i == 0 { 1 } else { 2 };
                        ranked.push((r, mv));
                    }
                    Some(_) => {}
                }
            }
        }
        kit::js::sort_few(&mut ranked, |r| r.0);
        let mut out: Vec<Move> = ranked.into_iter().map(|r| r.1).collect();
        if out.is_empty() && !self.piles[STOCK].is_empty() {
            out.push(Move { src: STOCK, i: -1, dst: -1 });
        }
        out
    }
}
