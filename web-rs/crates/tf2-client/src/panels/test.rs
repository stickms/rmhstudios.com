//! The game as the editor's own state of a match, so that a HUD is drawn in the game from the same numbers, and by the
//! same code, as the editor shows it with.

use source_sim::constants::TF_TEAM_BLUE;
use tf2_hud::gate;
use tf2_hud::js::{Named, show};
use tf2_hud::state::State as Test;
use tf2_hud::tables::{Class, Team};

use super::clocks::clock_text;
use crate::hud::State;
use crate::hud::state::{AmmoKind, Local, Mode, RoundState};

/// How long a hit keeps the panels of damage up.
const DAMAGE_SECONDS: f64 = 1.5;

pub fn class_of(class: i32) -> Option<Class> {
    Some(match class {
        1 => Class::Scout,
        2 => Class::Sniper,
        3 => Class::Soldier,
        4 => Class::Demoman,
        5 => Class::Medic,
        6 => Class::Heavy,
        7 => Class::Pyro,
        8 => Class::Spy,
        9 => Class::Engineer,
        _ => return None,
    })
}
fn team_of(team: i32) -> Team {
    if team == TF_TEAM_BLUE { Team::Blue } else { Team::Red }
}
fn percent(share: Option<f64>) -> f64 {
    (share.unwrap_or(0.0) * 100.0).clamp(0.0, 100.0)
}

/// The first unlock whose meter the editor has a weapon for.
fn item(local: &Local) -> Option<(&'static str, f64)> {
    const KNOWN: [&str; 13] = [
        "jarate",
        "bonk",
        "cleaver",
        "sodapopper",
        "buff-banner",
        "gas-passer",
        "phlog",
        "raygun",
        "pomson",
        "shield",
        "eyelander",
        "sandvich",
        "huntsman",
    ];
    local.meters.items.iter().find_map(|item| Some((*KNOWN.iter().find(|known| **known == item.kind)?, item.value)))
}

/// The editor's weapon, and how full its meter is. One without a meter has a name that the editor does not know, so
/// that there is none: the editor's own for a Sniper is the Heatmaker, whose meter a plain rifle has not.
fn weapon(local: &Local, class: Class) -> (String, f64) {
    let meters = &local.meters;
    let known = match class {
        Class::Medic if meters.medigun_type == Some(3.0) => Some("vaccinator"),
        Class::Medic => Some("medigun"),
        Class::Demoman if meters.sticky_count.is_some() => Some("stickies"),
        Class::Spy if meters.cloak.is_some() => Some("cloak"),
        _ => None,
    };
    let full = match class {
        Class::Spy => meters.cloak,
        Class::Demoman => meters.sticky_charge,
        Class::Sniper => meters.sniper_charge,
        Class::Heavy => meters.minigun_spin,
        _ => None,
    };
    if let Some((id, value)) = item(local) {
        return (id.to_owned(), percent(Some(value)));
    }
    (known.map_or_else(|| ["stock-", class.word()].concat(), str::to_owned), percent(full))
}

fn events(state: &State) -> Vec<String> {
    let has_player = state.local.is_some();
    let hit = state.damage_numbers.iter().any(|number| state.now - number.at <= DAMAGE_SECONDS);
    let flag = state.round.flags.iter().any(|flag| flag.carried_by_local);
    let on = [
        ("damage", has_player && hit),
        ("flag", has_player && flag),
        ("stalemate", state.round.round_state == RoundState::Stalemate),
    ];
    on.into_iter().filter(|(_, on)| *on).map(|(id, _)| id.to_owned()).collect()
}

/// The main clock, or in King of the Hill the one that runs.
fn round_seconds(state: &State) -> f64 {
    let round = &state.round;
    let left = match (&round.timer, &round.koth) {
        (Some(timer), _) => timer.remaining,
        (None, Some(koth)) if koth.active == TF_TEAM_BLUE => koth.blue,
        (None, Some(koth)) if koth.active != 0 => koth.red,
        (None, Some(koth)) => koth.red.max(koth.blue),
        _ => 0.0,
    };
    left.floor().max(0.0)
}

/// One who has no class yet is the editor's own player with the numbers of the match.
pub fn test_state(state: &State) -> Test {
    let round = &state.round;
    let ctf = round.mode == Mode::Ctf;
    let timer = round.timer.as_ref().filter(|timer| timer.length > 0.0);
    let local = state.local.as_ref();
    let common = Test {
        red_score: if ctf { round.red_flag_caps } else { round.red_score },
        blue_score: if ctf { round.blue_flag_caps } else { round.blue_score },
        round_seconds: round_seconds(state),
        progress: percent(timer.map(|timer| timer.remaining / timer.length)),
        events: events(state),
        ..Test::default()
    };
    let Some((local, class)) = local.and_then(|local| Some((local, class_of(local.cls)?))) else {
        return Test {
            player_name: local.map_or_else(|| common.player_name.clone(), |local| local.name.clone()),
            team: local.map_or(common.team, |local| team_of(local.team)),
            ..common
        };
    };
    let ammo = &local.ammo;
    let has = ammo.kind != AmmoKind::None;
    let engineer = local.engineer.as_ref();
    let sentry = engineer.map(|engineer| &engineer.sentry).filter(|sentry| sentry.exists);
    let (weapon, meter) = weapon(local, class);
    Test {
        player_class: class,
        team: team_of(local.team),
        health: if local.alive { local.health.max(0.0) } else { 0.0 },
        max_health: local.max_health,
        ammo_clip: match ammo.kind {
            AmmoKind::Clip => ammo.clip.max(0.0),
            AmmoKind::ReserveOnly => ammo.reserve,
            AmmoKind::None => 0.0,
        },
        ammo_reserve: if has { ammo.reserve } else { 0.0 },
        max_clip: Some(if ammo.kind == AmmoKind::Clip { ammo.max_clip } else { 0.0 }),
        max_reserve: Some(if has { ammo.max_reserve } else { 0.0 }),
        metal: engineer.map_or(0.0, |engineer| engineer.metal),
        charge: percent(local.meters.uber),
        player_name: local.name.clone(),
        currency: 0.0,
        weapon,
        pipes: local.meters.sticky_count.unwrap_or(0.0),
        meter,
        sentry_level: sentry.map_or(0.0, |sentry| sentry.level.max(1.0)),
        ..common
    }
}

/// What `%name%` stands for: the editor's, and what only the game knows.
pub fn vars(state: &State, test: &Test) -> Named<String> {
    let mut out = gate::vars(test);
    let local = state.local.as_ref();
    let round = &state.round;
    if let Some(left) = local.and_then(|local| local.respawn_in) {
        out.set("respawntime", show(left.trunc().max(0.0)));
    }
    if let Some(timer) = &round.timer {
        out.set("timer", clock_text(timer.remaining));
        out.set("timeleft", clock_text(timer.remaining));
    }
    if let Some(koth) = &round.koth {
        out.set("redtimer", clock_text(koth.red));
        out.set("bluetimer", clock_text(koth.blue));
    }
    if let Some(by) = &state.freezecam {
        out.set("killername", by.killer_name.clone());
        out.set("nemesisname", if by.dominated { by.killer_name.clone() } else { String::new() });
    }
    if let Some(watched) = local.and_then(|local| local.spectating.as_ref()) {
        for name in ["spectargetname", "playername", "targetname"] {
            out.set(name, watched.name.clone());
        }
        out.set("targetdata", String::new());
    }
    out.set("redteamname", "RED".to_owned());
    out.set("blueteamname", "BLU".to_owned());
    let alive = |team: i32| state.scoreboard.iter().filter(|row| row.team == team && !row.dead).count().to_string();
    out.set("red_alive", alive(2));
    out.set("blue_alive", alive(3));
    out
}
