//! What a run is worth, and what is said of it to the site, which checks the parts against each other.

use kit::js::floor;
use serde::Serialize;

use super::data::{Pact, RULES, bonus};
use super::run::Run;

/// The points of a duel won, before the pacts.
pub fn duel(sector: i32, integrity: i32, rounds: i32, flawless: bool) -> i32 {
    let s = &RULES.score;
    s.duel_per_sector * sector
        + s.per_integrity * integrity.max(0)
        + if flawless { s.flawless_per_sector * sector } else { 0 }
        + (s.par_rounds - rounds).max(0) * s.per_round_under_par
}

/// What the pacts multiply a score by.
pub fn multiplier(pacts: &[Pact]) -> f64 {
    1.0 + pacts.iter().fold(0.0, |sum, pact| sum + bonus(*pact))
}

pub fn total(points: i32, victory: bool, pacts: &[Pact]) -> i32 {
    floor(f64::from(points + if victory { RULES.score.run_victory } else { 0 }) * multiplier(pacts))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Claim<'a> {
    score: i32,
    duels_won: i32,
    sector: i32,
    victory: bool,
    pacts: &'a [Pact],
    flawless_duels: usize,
    /// The fewest rounds a duel was won in, or 0.
    fastest_duel: i32,
    never_below_half: bool,
    duration_ms: f64,
}

pub fn claim(run: &Run, duration_ms: f64) -> Claim<'_> {
    let won = || run.records.iter().filter(|record| record.won);
    Claim {
        score: run.score,
        duels_won: run.duels_won,
        sector: run.sector,
        victory: run.victory,
        pacts: &run.pacts,
        flawless_duels: won().filter(|record| record.flawless).count(),
        fastest_duel: won().map(|record| record.rounds).min().unwrap_or(0),
        never_below_half: run.never_below_half,
        duration_ms: duration_ms.round().max(0.0),
    }
}
