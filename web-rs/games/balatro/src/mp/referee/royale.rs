//! `referee/royale.ts`: who loses a life in Battle Royale, and whom each player sees meanwhile.

use crate::mp::types::Id;
use crate::mp::value::Record;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Scored {
    pub id: Id,
    pub score: f64,
}

/// Ascending; equal scores keep their (roster) order.
pub fn rank_ascending(entries: &[Scored]) -> Vec<&Scored> {
    let mut ranked: Vec<&Scored> = entries.iter().collect();
    for i in 1..ranked.len() {
        let mut j = i;
        while j > 0 && ranked[j].score < ranked[j - 1].score {
            ranked.swap(j, j - 1);
            j -= 1;
        }
    }
    ranked
}

pub fn royale_losers(entries: &[Scored]) -> Vec<Id> {
    let n = entries.len();
    if n < 2 {
        return Vec::new();
    }
    let ranked = rank_ascending(entries);
    let top = ranked[n - 1].score;
    let mut cut_score = ranked[(n / 2).max(1) - 1].score;
    if cut_score == top {
        let Some(below) = ranked.iter().rev().find(|e| e.score < top) else { return Vec::new() };
        cut_score = below.score;
    }
    let losers: Vec<Id> = entries.iter().filter(|e| e.score <= cut_score).map(|e| e.id.clone()).collect();
    if losers.len() == n { Vec::new() } else { losers }
}

/// A safe player sees the next one down, an unsafe one the next one up (`''` at either end).
pub fn royale_targets(entries: &[Scored]) -> Record<Id> {
    let ranked = rank_ascending(entries);
    let losers = royale_losers(entries);
    let mut out = Record::new();
    for e in entries {
        // The last of a repeated id, as in a `Map`.
        let i = ranked.iter().rposition(|r| r.id == e.id).unwrap_or(0);
        let neighbour = if losers.contains(&e.id) {
            ranked.get(i + 1)
        } else {
            i.checked_sub(1).and_then(|i| ranked.get(i))
        };
        out.insert(e.id.clone(), neighbour.map_or_else(String::new, |n| n.id.clone()));
    }
    out
}
