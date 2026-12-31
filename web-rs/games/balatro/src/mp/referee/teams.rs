//! `referee/teams.ts`.

use crate::mp::types::{Id, Pairing, RosterEntry, Team, TeamAB};
use crate::mp::value::Record;

pub fn other_team(t: TeamAB) -> TeamAB {
    if t == TeamAB::A { TeamAB::B } else { TeamAB::A }
}

impl TeamAB {
    pub fn team(self) -> Team {
        match self {
            Self::A => Team::A,
            Self::B => Team::B,
        }
    }
}

impl Team {
    /// None for a Manhunt role.
    pub fn ab(self) -> Option<TeamAB> {
        match self {
            Self::A => Some(TeamAB::A),
            Self::B => Some(TeamAB::B),
            _ => None,
        }
    }
}

/// Planned picks stay; the rest go to the smaller team (A on a tie).
pub fn assign_teams(roster: &[RosterEntry]) -> Record<TeamAB> {
    let count = |t| roster.iter().filter(|r| r.team == Some(t)).count();
    let (mut a, mut b) = (count(Team::A), count(Team::B));
    let mut out = Record::new();
    for r in roster {
        let team = match r.team.and_then(Team::ab) {
            Some(t) => t,
            None if a <= b => {
                a += 1;
                TeamAB::A
            }
            None => {
                b += 1;
                TeamAB::B
            }
        };
        out.insert(r.id.clone(), team);
    }
    out
}

/// Each alive member targets an alive member of the other team, rotating with the ante. None where TypeScript throws:
/// an alive player with a Manhunt role.
pub fn team_card_targets(
    order: &[Id],
    team_of: impl Fn(&str) -> Option<Team>,
    alive: impl Fn(&str) -> bool,
    ante: u64,
) -> Option<Pairing> {
    let mut members: [Vec<&Id>; 2] = Default::default();
    for id in order {
        if let Some(t) = team_of(id)
            && alive(id)
        {
            members[t.ab()? as usize].push(id);
        }
    }
    let mut out: Pairing = Record::new();
    for t in [TeamAB::A, TeamAB::B] {
        let opp = &members[other_team(t) as usize];
        for (i, id) in members[t as usize].iter().enumerate() {
            let target = match opp.len() as i64 {
                0 => String::new(),
                n => opp[(i as i64 + ante as i64 - 1).rem_euclid(n) as usize].clone(),
            };
            out.insert((*id).clone(), target);
        }
    }
    // Roster order, for a stable message.
    Some(order.iter().filter_map(|id| out.get(id).map(|t| (id.clone(), t.clone()))).collect())
}
