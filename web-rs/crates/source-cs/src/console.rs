//! `console.ts`: what Counter-Strike's own cvars and commands do to a match. Who may run which, how often, and the
//! checks of their arguments are [`server_console`](crate::server_console)'s, and so are the commands that need the
//! match host. The names, limits and help are in [`TABLES`](crate::tables::TABLES).

use crate::constants::*;
use crate::data::Category;
use crate::player::{self, CsPlayer, cs_player, cs_player_mut};
use crate::rules::apply_settings;
use crate::world::{CsMode, cs, cs_mut};
use source_formats::keyvalues::js_number;
use source_sim::Vec3;
use source_sim::constants::{FL_GODMODE, MAX_PLAYERS};
use source_sim::events::{ConsoleEvent, Recipients, SimEvent};
use source_sim::game::rules::GameRules;
use source_sim::game::world::World;

pub(crate) const INFO: i32 = 0;
pub(crate) const WARN: i32 = 1;
pub(crate) const ERROR: i32 = 2;
pub(crate) const SUCCESS: i32 = 3;

/// Sets one of the match's cvars, already checked against its limits; false when it is not one of them.
pub fn set_cvar(w: &mut World, name: &str, value: &str) -> bool {
    let n = js_number(value);
    let on = n != 0.0;
    w.with_rules(|w, rules| {
        let state = cs_mut(w);
        let s = &mut state.settings;
        match name {
            "mp_roundtime" => s.round_time = n,
            "mp_freezetime" => s.freeze_time = n,
            "mp_buytime" => s.buy_time = n,
            "mp_maxrounds" => s.max_rounds = n,
            "mp_startmoney" => s.start_money = n,
            "mp_maxmoney" => s.max_money = n,
            "mp_c4timer" => s.c4_timer = n,
            "mp_round_restart_delay" => s.round_restart_delay = n,
            "mp_buy_anywhere" => s.buy_anywhere = on,
            "mp_teammates_are_enemies" => s.teammates_are_enemies = on,
            "mp_respawn_immunitytime" => s.respawn_immunity = n,
            // Deathmatch's length; bomb defusal plays rounds, not a clock.
            "mp_timelimit" => {
                s.dm_time_limit = n;
                if state.mode == CsMode::Dm && n > 0.0 {
                    state.match_ends_at = rules.round_start_time + n * 60.0;
                }
            }
            _ => return false,
        }
        apply_settings(cs(w), rules);
        true
    })
}

/// A cvar's value as the match has it; `None` when it is not one of the match's.
pub fn cvar(w: &World, name: &str) -> Option<String> {
    let state = cs(w);
    let s = &state.settings;
    let flag = |b: bool| f64::from(u8::from(b));
    let n = match name {
        "mp_roundtime" => s.round_time,
        "mp_freezetime" => s.freeze_time,
        "mp_buytime" => s.buy_time,
        "mp_maxrounds" => s.max_rounds,
        "mp_startmoney" => s.start_money,
        "mp_maxmoney" => s.max_money,
        "mp_c4timer" => s.c4_timer,
        "mp_round_restart_delay" => s.round_restart_delay,
        "mp_buy_anywhere" => flag(s.buy_anywhere),
        "mp_teammates_are_enemies" => flag(s.teammates_are_enemies),
        "mp_respawn_immunitytime" => s.respawn_immunity,
        "mp_timelimit" => {
            if state.mode == CsMode::Dm {
                s.dm_time_limit
            } else {
                0.0
            }
        }
        _ => return None,
    };
    Some(n.to_string())
}

fn print(w: &mut World, to: i32, text: &str, level: i32) {
    say(w, Some(to), text, level, None);
}

/// A line in a player's console, or in everyone's; `setang` turns the client's view.
pub(crate) fn say(w: &mut World, to: Option<i32>, text: &str, level: i32, setang: Option<Vec3>) {
    let text = text.chars().take(500).collect();
    let recipients = Recipients { to, ..Default::default() };
    w.events.push(SimEvent::Console(ConsoleEvent { recipients, text, level, setang }));
}

/// Runs a command for a player; false when it is not one of these.
pub fn run(w: &mut World, id: i32, name: &str, args: &[&str]) -> bool {
    let arg = args.first().copied();
    w.with_rules(|w, rules| match name {
        "buy" => {
            let item = arg.unwrap_or("undefined");
            if let Err(why) = player::buy(w, rules, id, item) {
                print(w, id, &format!("buy {item}: {why}"), WARN);
            }
            true
        }
        "drop" => {
            if !w.is_alive(id) || !player::drop_active(w, rules, id) {
                print(w, id, "drop: nothing to drop", WARN);
            }
            true
        }
        "bot_kill" => {
            let who = arg.unwrap_or("all").to_lowercase();
            let targets: Vec<i32> = (1..=MAX_PLAYERS as i32).filter(|&i| is_target(w, i, &who)).collect();
            for &b in &targets {
                player::commit_suicide(w, rules, b);
            }
            let s = if targets.len() == 1 { "" } else { "s" };
            print(w, id, &format!("Killed {} bot{s}", targets.len()), SUCCESS);
            true
        }
        "god" => {
            let Some(e) = w.entity_mut(id) else { return true };
            e.flags ^= FL_GODMODE;
            let text = if e.flags & FL_GODMODE != 0 { "godmode ON" } else { "godmode OFF" };
            print(w, id, text, INFO);
            true
        }
        "impulse" => {
            if arg.map(js_number) == Some(101.0) && w.is_alive(id) {
                give_all(w, id);
                print(w, id, "impulse 101: money, armor and ammo", SUCCESS);
            }
            true
        }
        "give" => {
            if w.is_alive(id) {
                give(w, rules, id, arg.unwrap_or("undefined"));
            }
            true
        }
        _ => false,
    })
}

pub(crate) fn is_target(w: &World, id: i32, who: &str) -> bool {
    let (Some(e), Some(p)) = (w.entity(id), cs_player(w, id)) else { return false };
    let team = match e.team {
        CS_TEAM_T => "t",
        CS_TEAM_CT => "ct",
        _ => "",
    };
    p.is_bot && (who == "all" || p.name.to_lowercase() == who || (!team.is_empty() && who == team))
}

/// CS's "give all": the money, the armour, a kit for a Counter-Terrorist, and every weapon full.
fn give_all(w: &mut World, id: i32) {
    let money = cs(w).settings.max_money;
    let kit = w.entity(id).is_some_and(|e| e.team == CS_TEAM_CT);
    let Some(p) = cs_player_mut(w, id) else { return };
    p.money = money;
    p.armor = CS_MAX_ARMOR;
    p.helmet = true;
    p.defuser |= kit;
    for x in p.weapons.iter_mut().flatten().filter(|x| !x.is_pouch()) {
        x.fill();
    }
}

fn give(w: &mut World, rules: &mut GameRules, id: i32, item: &str) {
    let Some(info) = cs(w).weapons.get(item).cloned() else {
        print(w, id, &format!("give: \"{item}\" is not a CS:GO weapon"), WARN);
        return;
    };
    let carries = |p: &CsPlayer| p.weapons[info.slot as usize].is_some();
    if info.category != Category::Grenade && cs_player(w, id).is_some_and(carries) {
        player::drop_weapon(w, rules, id, info.slot as usize);
    }
    match player::give_named_weapon(w, id, &info.name) {
        Some(slot) => {
            player::switch_to_slot(w, id, slot as i32);
            print(w, id, &format!("give: {}", info.name), SUCCESS);
        }
        None => print(w, id, &format!("give: cannot carry {}", info.name), WARN),
    }
}
