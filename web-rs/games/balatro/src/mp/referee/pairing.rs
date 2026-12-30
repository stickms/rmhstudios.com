//! `referee/pairing.ts`: Nemesis duels for more than two.

use std::cmp::Ordering;

use kit::json;

use crate::mp::rng::Rng;
use crate::mp::types::{Id, Pairing};

/// Script's string order.
fn order_of(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// The used-pair key, whichever way round; `''` is the bye.
pub fn pair_key(a: &str, b: &str) -> String {
    let pair = if order_of(a, b) == Ordering::Less { [a, b] } else { [b, a] };
    json::write(&pair).unwrap_or_default()
}

/// None is the BYE.
pub type Slot = Option<Id>;
pub type Round = Vec<(Slot, Slot)>;

/// The circle method: n-1 disjoint perfect matchings over an even number.
pub fn circle_rounds(order: &[Slot]) -> Vec<Round> {
    let n = order.len();
    if n < 2 || !n.is_multiple_of(2) {
        return Vec::new();
    }
    let rest = &order[1..];
    (0..n - 1)
        .map(|r| {
            let at = |i: usize| if i == 0 { order[0].clone() } else { rest[(r + i - 1) % (n - 1)].clone() };
            (0..n / 2).map(|i| (at(i), at(n - 1 - i))).collect()
        })
        .collect()
}

fn slot_key(a: &Slot, b: &Slot) -> String {
    pair_key(a.as_deref().unwrap_or(""), b.as_deref().unwrap_or(""))
}

fn bye_of(round: &Round) -> Option<Id> {
    for (a, b) in round {
        if a.is_none() {
            return b.clone();
        }
        if b.is_none() {
            return a.clone();
        }
    }
    None
}

const SEARCH_BUDGET: u32 = 50_000;

fn search(rem: &[Slot], used: &[String], avoid_bye: Option<&Id>, budget: &mut u32) -> Option<Round> {
    let Some(first) = rem.first() else { return Some(Vec::new()) };
    *budget = budget.saturating_sub(1);
    if *budget == 0 {
        return None;
    }
    for (j, other) in rem.iter().enumerate().skip(1) {
        if used.contains(&slot_key(first, other)) {
            continue;
        }
        if let Some(bye) = avoid_bye
            && ((first.is_none() && other.as_ref() == Some(bye)) || (other.is_none() && first.as_ref() == Some(bye)))
        {
            continue;
        }
        let next: Vec<Slot> =
            rem.iter().enumerate().filter(|(i, _)| *i != 0 && *i != j).map(|(_, s)| s.clone()).collect();
        if let Some(mut sub) = search(&next, used, avoid_bye, budget) {
            sub.insert(0, (first.clone(), other.clone()));
            return Some(sub);
        }
        if *budget == 0 {
            return None;
        }
    }
    None
}

fn search_matching(slots: &[Slot], used: &[String], avoid_bye: Option<&Id>) -> Option<Round> {
    search(slots, used, avoid_bye, &mut { SEARCH_BUDGET })
}

#[derive(Clone, Debug)]
pub struct PairingInput<'a> {
    /// In roster order.
    pub alive: &'a [Id],
    pub used_pairs: &'a [String],
    pub last_bye: Option<&'a Id>,
    pub salt: i64,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairingResult {
    pub pairing: Pairing,
    pub used_pairs: Vec<String>,
    pub last_bye: Option<Id>,
}

/// The per-match stable order of a set of players.
pub fn stable_order(alive: &[Id], salt: i64) -> Vec<Id> {
    let mut sorted = alive.to_vec();
    for i in 1..sorted.len() {
        let mut j = i;
        while j > 0 && order_of(&sorted[j], &sorted[j - 1]) == Ordering::Less {
            sorted.swap(j, j - 1);
            j -= 1;
        }
    }
    Rng::from_seed(salt).shuffle(&sorted)
}

pub fn compute_pairing(input: &PairingInput, rng: &mut Rng) -> PairingResult {
    let PairingInput { alive, last_bye, salt, .. } = *input;
    let mut pairing = Pairing::new();
    if alive.len() <= 1 {
        let mut last_bye = last_bye.cloned();
        if let Some(only) = alive.first() {
            pairing.insert(only.clone(), String::new());
            last_bye = Some(only.clone());
        }
        return PairingResult { pairing, used_pairs: input.used_pairs.to_vec(), last_bye };
    }
    let mut order: Vec<Slot> = stable_order(alive, salt).into_iter().map(Some).collect();
    let odd = order.len() % 2 == 1;
    if odd {
        order.push(None);
    }
    let rounds = circle_rounds(&order);
    let mut used: Vec<String> = Vec::new();
    for key in input.used_pairs {
        if !used.contains(key) {
            used.push(key.clone());
        }
    }
    let clean = |r: &Round| r.iter().all(|(a, b)| !used.contains(&slot_key(a, b)));
    let bye_ok = |r: &Round| !odd || last_bye.is_none() || bye_of(r).as_ref() != last_bye;

    let mut candidates: Vec<&Round> = rounds.iter().filter(|r| clean(r) && bye_ok(r)).collect();
    if candidates.is_empty() {
        candidates = rounds.iter().filter(|r| clean(r)).collect();
    }
    let found;
    if candidates.is_empty() {
        let mut slots: Vec<Slot> = rng.shuffle(alive).into_iter().map(Some).collect();
        if odd {
            slots.push(None);
        }
        found = search_matching(&slots, &used, last_bye.filter(|_| odd))
            .or_else(|| search_matching(&slots, &used, None));
        candidates.extend(found.iter());
    }
    if candidates.is_empty() {
        used.clear();
        candidates = rounds.iter().filter(|r| bye_ok(r)).collect();
        if candidates.is_empty() {
            candidates = rounds.iter().collect();
        }
    }
    let chosen = candidates[rng.int(candidates.len())];
    for (a, b) in chosen {
        let key = slot_key(a, b);
        if !used.contains(&key) {
            used.push(key);
        }
    }
    for id in alive {
        let partner = chosen.iter().find_map(|(a, b)| {
            if a.as_ref() == Some(id) {
                Some(b.clone().unwrap_or_default())
            } else if b.as_ref() == Some(id) {
                Some(a.clone().unwrap_or_default())
            } else {
                None
            }
        });
        pairing.insert(id.clone(), partner.unwrap_or_default());
    }
    let last_bye = if odd { bye_of(chosen) } else { None };
    PairingResult { pairing, used_pairs: used, last_bye }
}
