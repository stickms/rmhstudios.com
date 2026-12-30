//! `sprint/deal.ts`: freeplay dealing that follows the learner's memory. Up to `BIAS_SHARE` of a run is what the
//! scheduler says is due, then what was never asked; with no stored Sprint item it is exactly `make_run`.

use super::generate::{Prompt, make_run};
use super::levels::LevelId;
use super::reviews::item_id;
use crate::engine::content::decks::shuffle;
use crate::engine::content::practice::{CardRow, state_from_row};
use crate::engine::learn::schemas::{Instrument, VoiceRange};
use crate::engine::srs::items::{ItemFamily, item_family};
use crate::engine::srs::schedule::{CardState, due_cards};

/// At most this share of a run is chosen for the learner's memory.
pub const BIAS_SHARE: f64 = 0.6;
/// How many more prompts than the run needs are dealt to choose from, per prompt in the run.
const POOL_FACTOR: usize = 4;

fn same_key(a: &Prompt, b: &Prompt) -> bool {
    a.clef == b.clef && a.notes == b.notes
}

#[allow(clippy::too_many_arguments)]
pub fn deal_run(
    level: LevelId,
    count: usize,
    rand: &mut impl FnMut() -> f64,
    instrument: Instrument,
    range: Option<VoiceRange>,
    rows: &[CardRow],
    now: f64,
) -> Vec<Prompt> {
    let sprint: Vec<&CardRow> =
        rows.iter().filter(|r| item_family(&r.card_id) == Some(ItemFamily::Sprint)).collect();
    if sprint.is_empty() || count == 0 {
        return make_run(level, count, rand, instrument, range);
    }
    let pool = make_run(level, count + count * POOL_FACTOR, rand, instrument, range);
    let base = &pool[..count];
    // A `Map`: the last row of an id wins.
    let state_of = |id: &str| -> Option<CardState> {
        sprint.iter().rev().find(|r| r.card_id == id && r.reps > 0.0).map(|r| state_from_row(r))
    };
    let mut seen: Vec<(Prompt, CardState)> = Vec::new();
    let mut fresh: Vec<Prompt> = Vec::new();
    let mut taken: Vec<String> = Vec::new();
    for p in &pool {
        let Some(id) = item_id(p) else { continue };
        if taken.contains(&id) {
            continue;
        }
        match state_of(&id) {
            Some(state) => seen.push((p.clone(), state)),
            None => fresh.push(p.clone()),
        }
        taken.push(id);
    }
    if seen.is_empty() && fresh.is_empty() {
        return base.to_vec();
    }
    let room = count.min((count as f64 * BIAS_SHARE).floor() as usize);
    let mut chosen: Vec<Prompt> =
        due_cards(seen, |e| &e.1, now, room).into_iter().map(|(prompt, _)| prompt).collect();
    for p in fresh {
        if chosen.len() >= room {
            break;
        }
        chosen.push(p);
    }
    if chosen.is_empty() {
        return base.to_vec();
    }
    // The rest is today's run, in its own order, skipping what was already picked; the pool tops it up.
    let mut picked: Vec<Prompt> = chosen.clone();
    for p in base.iter().chain(&pool) {
        if chosen.len() >= count {
            break;
        }
        if picked.iter().any(|q| same_key(q, p)) {
            continue;
        }
        chosen.push(p.clone());
        picked.push(p.clone());
    }
    for p in &pool {
        if chosen.len() >= count {
            break;
        }
        chosen.push(p.clone());
    }
    chosen.truncate(count);
    shuffle(&mut chosen, &mut *rand);
    spread_repeats(chosen)
}

/// True when the prompt at `i` differs from both its neighbours.
fn apart(a: &[Prompt], i: usize) -> bool {
    let p = &a[i];
    i.checked_sub(1).and_then(|j| a.get(j)).is_none_or(|b| !same_key(b, p))
        && a.get(i + 1).is_none_or(|b| !same_key(b, p))
}

/// Swap each prompt that follows itself with one elsewhere that fits.
fn spread_repeats(mut out: Vec<Prompt>) -> Vec<Prompt> {
    for i in 1..out.len() {
        if apart(&out, i) {
            continue;
        }
        for j in 0..out.len() {
            if j == i {
                continue;
            }
            out.swap(i, j);
            if apart(&out, i) && apart(&out, j) {
                break;
            }
            out.swap(i, j);
        }
    }
    out
}
