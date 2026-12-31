//! The part of `server/cs-match-host.ts` that needs no host: the scoreboard's points, the HUD's clock, and joining a
//! side. The rest is hooks of the shared match host, which Rust does not have yet.

use crate::constants::*;
use crate::player::cs_player;
use crate::world::{CsMode, CsWorld, cs, smaller_team};
use source_sim::constants::TEAM_SPECTATOR;
use source_sim::game::rules::{GR_STATE_PREROUND, GR_STATE_RND_RUNNING};
use source_sim::game::v::js;
use source_sim::game::world::World;

/// Two for a kill, one for an assist, two for a plant or a defuse; in deathmatch its own points.
pub fn score(w: &World, id: i32) -> f64 {
    let Some(s) = cs_player(w, id).map(|p| p.stats) else { return 0.0 };
    if cs(w).mode == CsMode::Dm {
        return s.bonus_points;
    }
    2.0 * s.kills + s.assists + 2.0 * (s.captures + s.defenses)
}

/// Whole seconds of the freeze time, the round (or the bomb) or the match; `None` between rounds.
pub fn round_time_left(w: &World, state: i32) -> Option<f64> {
    let s = cs(w);
    let until = match (s.mode, state) {
        (CsMode::Dm, _) => s.match_ends_at,
        (_, GR_STATE_PREROUND) => s.freeze_ends_at,
        (_, GR_STATE_RND_RUNNING) => s.round_ends_at,
        _ => return None,
    };
    Some(js::max(0.0, js::round(until - w.curtime)))
}

/// The team a player asks for, by the names the shared team menu sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TeamChoice {
    /// The Terrorists.
    Red,
    /// The Counter-Terrorists.
    Blue,
    Spectator,
    /// Where they are, or the smaller side.
    Auto,
}

/// There is no class menu: who joins a side can play.
pub fn join_team(w: &mut CsWorld, id: i32, choice: TeamChoice) {
    let Some(now) = w.entity(id).map(|e| e.team) else { return };
    let plays = |team: i32| team == CS_TEAM_T || team == CS_TEAM_CT;
    let team = match choice {
        TeamChoice::Red => CS_TEAM_T,
        TeamChoice::Blue => CS_TEAM_CT,
        TeamChoice::Spectator => TEAM_SPECTATOR,
        TeamChoice::Auto if plays(now) => now,
        TeamChoice::Auto => smaller_team(w),
    };
    if team != now {
        w.request_team(id, team);
    }
    if plays(team) && cs_player(w, id).is_some_and(|p| p.player_class == 0) {
        w.request_class(id);
    }
}
