//! `lib/rmhtube/bingo.ts`: the card is a function of the pool, the room's seed and the member.

use std::collections::HashSet;

use crate::js;

const SIZE: usize = 5;
const CELLS: usize = SIZE * SIZE;
const FREE: usize = CELLS / 2;

fn hash32(text: &str) -> u32 {
    text.encode_utf16().fold(2_166_136_261u32, |hash, unit| (hash ^ u32::from(unit)).wrapping_mul(16_777_619))
}

fn rng(seed: u32) -> impl FnMut() -> f64 {
    let mut a = seed;
    move || {
        a = a.wrapping_add(0x6d2b_79f5);
        let mut t = a;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

/// Distinct, trimmed, non-empty entries, in order.
pub fn normalize(pool: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    pool.iter().map(|entry| js::trim(entry)).filter(|e| !e.is_empty() && seen.insert(*e)).map(str::to_owned).collect()
}

pub fn card(pool: &[String], seed: &str, user: &str) -> Option<Vec<Option<String>>> {
    let mut items = normalize(pool);
    if items.len() < CELLS - 1 {
        return None;
    }
    let mut rand = rng(hash32(&format!("{seed}:{user}")));
    for i in (1..items.len()).rev() {
        let j = (rand() * (i + 1) as f64) as usize;
        items.swap(i, j);
    }
    let mut cells: Vec<Option<String>> = items.into_iter().take(CELLS - 1).map(Some).collect();
    cells.insert(FREE, None);
    Some(cells)
}

fn lines() -> impl Iterator<Item = [usize; SIZE]> {
    let rows = (0..SIZE).map(|r| std::array::from_fn(|c| r * SIZE + c));
    let columns = (0..SIZE).map(|c| std::array::from_fn(|r| r * SIZE + c));
    let diagonals = [std::array::from_fn(|i| i * SIZE + i), std::array::from_fn(|i| i * SIZE + (SIZE - 1 - i))];
    rows.chain(columns).chain(diagonals)
}

/// The server's own check of a claim.
pub fn verify(pool: &[String], seed: &str, user: &str, called: &HashSet<&str>) -> bool {
    card(pool, seed, user).is_some_and(|cells| {
        lines().any(|line| line.iter().all(|i| cells[*i].as_deref().is_none_or(|square| called.contains(square))))
    })
}
