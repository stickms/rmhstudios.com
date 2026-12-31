//! What is said of a finished run beside its score (`engine/score-schema.ts`): the site decides achievements from it.

use serde::Serialize;

use super::state::{Mode, Phase, Run};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Facts {
    won: bool,
    act: u8,
    ascension: i32,
    mode: Mode,
    bursts: i32,
    perfects: i32,
    max_hit: i32,
    elites_won: i32,
    bosses_won: i32,
    deck_size: usize,
    hp_left: i32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Score {
    score: i32,
    floor_reached: i32,
    duration_ms: i64,
    facts: Facts,
}

pub fn score(run: &Run) -> Score {
    Score {
        score: run.final_score(),
        floor_reached: run.floor().max(1),
        duration_ms: run.play_ms.round() as i64,
        facts: Facts {
            won: run.phase == Phase::Victory,
            act: run.act,
            ascension: run.ascension,
            mode: run.mode,
            bursts: run.stats.bursts,
            perfects: run.stats.perfects,
            max_hit: run.stats.max_hit,
            elites_won: run.stats.elites_won,
            bosses_won: run.stats.bosses_won,
            deck_size: run.deck.len(),
            hp_left: run.hp,
        },
    }
}
