//! `referee/manhunt.ts`.

use super::royale::Scored;
use crate::mp::types::{Id, RosterEntry, Team};
use crate::mp::value::Record;

/// The first who claims RUNNER, else the first player, runs.
pub fn assign_manhunt_roles(roster: &[RosterEntry]) -> Record<Team> {
    let runner = roster.iter().find(|r| r.team == Some(Team::Runner)).or_else(|| roster.first());
    let mut out = Record::new();
    for r in roster {
        let role = if runner.is_some_and(|x| x.id == r.id) { Team::Runner } else { Team::Hunter };
        out.insert(r.id.clone(), role);
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct ManhuntRound {
    pub hunter_losers: Vec<Id>,
    pub runner_caught: bool,
}

pub fn manhunt_round(runner: &Scored, hunters: &[Scored]) -> ManhuntRound {
    let hunter_losers = hunters
        .iter()
        .filter(|h| h.score < runner.score || (h.score == runner.score && runner.score > 0.0))
        .map(|h| h.id.clone())
        .collect();
    let best = hunters.iter().fold(f64::NEG_INFINITY, |m, h| if h.score > m { h.score } else { m });
    ManhuntRound { hunter_losers, runner_caught: !hunters.is_empty() && best > runner.score }
}

/// The top Hunter, the first on a tie; `''` when there is none.
pub fn manhunt_target(hunters: &[Scored]) -> Id {
    let mut best: Option<&Scored> = None;
    for h in hunters {
        if best.is_none_or(|b| h.score > b.score) {
            best = Some(h);
        }
    }
    best.map_or_else(String::new, |b| b.id.clone())
}
