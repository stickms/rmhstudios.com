//! `rules.ts`: Counter-Strike on the shared round machine. Its preround is the freeze time, its running state the live
//! round, its bonus time the delay before the next one, and every round resets the map. Nobody is humiliated: the
//! losers keep fighting. The two modes are [`Defuse`] and [`Deathmatch`]; their state is [`CsState`].

use crate::constants::*;
use crate::economy::{kill_reward, loss_reward, win_reward};
use crate::events::CsEvent;
use crate::player::{cs_player, cs_player_mut, give_named_weapon, strip_for_new_match};
use crate::weapons::c4;
use crate::world::{self, CsMode, CsState, cs, cs_mut, teammates_are_enemies};
use source_sim::constants::{MAX_PLAYERS, TEAM_UNASSIGNED};
use source_sim::game::damage_info::{DamageInfo, is_headshot};
use source_sim::game::player::PlayerStats;
use source_sim::game::rules::*;
use source_sim::game::v::js;
use source_sim::game::world::World;
use std::sync::Arc;

/// The match settings (the console's `mp_*`).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CsSettings {
    /// Minutes.
    pub round_time: f64,
    pub freeze_time: f64,
    pub buy_time: f64,
    pub max_rounds: f64,
    pub start_money: f64,
    pub max_money: f64,
    pub c4_timer: f64,
    pub round_restart_delay: f64,
    pub buy_anywhere: bool,
    /// Deathmatch: everyone against everyone.
    pub teammates_are_enemies: bool,
    pub respawn_immunity: f64,
    /// Deathmatch: minutes.
    pub dm_time_limit: f64,
}

impl CsSettings {
    pub fn new(mode: CsMode) -> Self {
        Self {
            round_time: MP_ROUNDTIME,
            freeze_time: if mode == CsMode::Dm { 0.0 } else { MP_FREEZETIME },
            buy_time: MP_BUYTIME,
            max_rounds: MP_MAXROUNDS,
            start_money: MP_STARTMONEY,
            max_money: MP_MAXMONEY,
            c4_timer: MP_C4TIMER,
            round_restart_delay: MP_ROUND_RESTART_DELAY,
            buy_anywhere: false,
            teammates_are_enemies: mode == CsMode::Dm,
            respawn_immunity: DM_RESPAWN_IMMUNITY,
            dm_time_limit: DM_TIMELIMIT_MINUTES,
        }
    }
}

pub fn game_mode(mode: CsMode) -> Arc<dyn GameMode> {
    match mode {
        CsMode::De => Arc::new(Defuse),
        CsMode::Dm => Arc::new(Deathmatch),
    }
}

/// Puts the settings into the shared round machine.
pub fn apply_settings(state: &CsState, rules: &mut GameRules) {
    let s = &state.settings;
    let defuse = state.mode == CsMode::De;
    let o = &mut rules.options;
    o.preround_time = if defuse { s.freeze_time } else { 0.0 };
    o.bonus_round_time = s.round_restart_delay;
    o.time_limit = 0.0;
    o.max_rounds = if defuse { s.max_rounds } else { 0.0 };
    // First to more than half wins; with all rounds played and even, it is a draw.
    o.win_limit = if defuse && s.max_rounds > 0.0 { (s.max_rounds / 2.0).floor() + 1.0 } else { 0.0 };
    o.loop_forever = true;
    o.stalemate_enable = false;
}

fn player_ids(w: &World) -> impl Iterator<Item = i32> + use<> {
    let ids: Vec<i32> = (1..=MAX_PLAYERS as i32).filter(|&i| w.is_player(i)).collect();
    ids.into_iter()
}

fn team_of(w: &World, id: i32) -> i32 {
    w.entity(id).map_or(0, |e| e.team)
}

fn plays(team: i32) -> bool {
    team == CS_TEAM_T || team == CS_TEAM_CT
}

pub fn other_team(team: i32) -> i32 {
    match team {
        CS_TEAM_T => CS_TEAM_CT,
        CS_TEAM_CT => CS_TEAM_T,
        _ => team,
    }
}

/// Someone who joins spawns at once only in warmup, the freeze time or deathmatch.
pub fn can_spawn_instantly(w: &World, rules: &GameRules) -> bool {
    cs(w).mode == CsMode::Dm || matches!(rules.state, GR_STATE_PREGAME | GR_STATE_STARTGAME | GR_STATE_PREROUND)
}

// ── Money ────────────────────────────────────────────────────────────────

pub fn add_money(w: &mut World, id: i32, amount: f64, reason: &str) {
    let max = cs(w).settings.max_money;
    let Some(p) = cs_player_mut(w, id) else { return };
    let before = p.money;
    p.money = js::max(0.0, js::min(max, p.money + amount));
    let total = p.money;
    if total != before {
        CsEvent::money(id, total - before, total, reason).emit(w);
    }
}

/// Always, in deathmatch.
pub fn in_buy_time(w: &World, rules: &GameRules) -> bool {
    can_spawn_instantly(w, rules) || (rules.state == GR_STATE_RND_RUNNING && w.curtime < cs(w).buy_ends_at)
}

// ── The bomb ─────────────────────────────────────────────────────────────

pub fn may_plant(w: &World, rules: &GameRules) -> bool {
    let state = cs(w);
    state.mode == CsMode::De && rules.state == GR_STATE_RND_RUNNING && state.planted.is_none()
}

/// The match's state already has the bomb.
pub fn on_bomb_planted(w: &mut World, planter: i32) {
    let state = cs_mut(w);
    let Some((entity, explodes_at)) = state.planted.as_ref().map(|b| (b.entity.id, b.explodes_at)) else { return };
    state.bomb_planted_this_round = true;
    state.round_ends_at = explodes_at;
    if let Some(p) = cs_player_mut(w, planter) {
        p.stats.captures += 1.0;
    }
    add_money(w, planter, CASH_PLANT, "plant");
    let site = w.entity(entity).map_or("", |e| world::bomb_site_at(w, e.origin));
    CsEvent::bomb("planted", planter).with("entity", entity).with("site", site).emit(w);
}

pub fn on_bomb_defused(w: &mut World, rules: &mut GameRules, entity: i32, defuser: i32) {
    let defuser = cs_player_mut(w, defuser).map(|p| {
        p.stats.defenses += 1.0;
        defuser
    });
    if let Some(d) = defuser {
        add_money(w, d, CASH_DEFUSE, "defuse");
    }
    CsEvent::bomb("defused", defuser.unwrap_or(0)).with("entity", entity).emit(w);
    if rules.state == GR_STATE_RND_RUNNING {
        end_round(w, rules, CS_TEAM_CT, CS_WIN_BOMB_DEFUSED);
    }
}

pub fn on_bomb_exploded(w: &mut World, rules: &mut GameRules) {
    if rules.state == GR_STATE_RND_RUNNING {
        end_round(w, rules, CS_TEAM_T, CS_WIN_TARGET_BOMBED);
    }
}

pub fn end_round(w: &mut World, rules: &mut GameRules, team: i32, reason: i32) {
    if rules.state == GR_STATE_TEAM_WIN {
        return;
    }
    let state = cs_mut(w);
    state.round_winner = team;
    state.round_win_reason = reason;
    rules.set_winning_team(w, team, reason, true, false);
}

/// What the rules record says beside the shared one.
pub fn record(w: &World, rules: &GameRules) -> crate::entities::RulesRecord {
    let s = cs(w);
    crate::entities::RulesRecord {
        mode: s.mode.name(),
        round_number: js::min(255.0, rules.rounds_played + 1.0),
        freeze_ends_at: s.freeze_ends_at,
        buy_ends_at: s.buy_ends_at,
        round_ends_at: s.round_ends_at,
        bomb_planted: c4::live_bomb(w).is_some(),
        bomb_explodes_at: s.planted.as_ref().map_or(0.0, |b| b.explodes_at),
        round_winner: s.round_winner,
        round_win_reason: s.round_win_reason,
        loss_streak_t: s.loss_streak[CS_TEAM_T as usize],
        loss_streak_ct: s.loss_streak[CS_TEAM_CT as usize],
        halftime_done: s.halftime_done,
        match_ends_at: s.match_ends_at,
        teammates_are_enemies: teammates_are_enemies(w),
        game_over: rules.game_over,
    }
}

// ── Matches and halves ───────────────────────────────────────────────────

/// The first round, or the one after a finished match: money, weapons, streaks and scores start again.
fn start_match(w: &mut World) {
    let state = cs_mut(w);
    state.loss_streak = [0.0; 4];
    state.halftime_pending = false;
    state.halftime_done = false;
    let money = state.settings.start_money;
    for id in player_ids(w) {
        let Some(p) = cs_player_mut(w, id) else { continue };
        p.money = money;
        strip_for_new_match(p);
        p.stats = PlayerStats {
            kills: 0.0,
            deaths: 0.0,
            assists: 0.0,
            headshots: 0.0,
            captures: 0.0,
            defenses: 0.0,
            bonus_points: 0.0,
            ..p.stats
        };
    }
    CsEvent::round("match_start", 1.0).emit(w);
}

/// Halftime: everyone changes sides with the start money and nothing in hand, and the scores go with them.
fn switch_sides(w: &mut World, rules: &mut GameRules) {
    let state = cs_mut(w);
    state.halftime_pending = false;
    state.halftime_done = true;
    state.loss_streak = [0.0; 4];
    let money = state.settings.start_money;
    rules.team_scores.swap(CS_TEAM_T as usize, CS_TEAM_CT as usize);
    for id in player_ids(w) {
        let team = team_of(w, id);
        if !plays(team) {
            continue;
        }
        let team = other_team(team);
        if let Some(e) = w.entity_mut(id) {
            e.team = team;
        }
        if let Some(p) = cs_player_mut(w, id) {
            p.mv.team = team;
            p.money = money;
            strip_for_new_match(p);
        }
    }
    CsEvent::round("halftime", rules.rounds_played + 1.0).emit(w);
}

/// Money for a kill, in bomb defusal: the weapon's award, or the price of a teammate.
fn pay_for_kill(w: &mut World, victim: i32, info: &DamageInfo, scorer: Option<i32>) {
    let Some(scorer) = scorer.filter(|&s| s != victim && cs(w).mode == CsMode::De) else { return };
    if team_of(w, scorer) != team_of(w, victim) || teammates_are_enemies(w) {
        let award = kill_reward(&cs(w).weapons, info.weapon_def_index);
        add_money(w, scorer, award, "kill");
    } else {
        add_money(w, scorer, CASH_TEAMKILL_PENALTY, "teamkill");
    }
}

fn allows_respawn(rules: &GameRules) -> bool {
    rules.state != GR_STATE_RND_RUNNING && rules.state != GR_STATE_TEAM_WIN
}

// ── Bomb defusal ─────────────────────────────────────────────────────────

#[derive(Debug)]
pub struct Defuse;

impl Defuse {
    fn check_elimination(w: &mut World, rules: &mut GameRules) {
        let mut all = [0; 4];
        let mut alive = [0; 4];
        for id in player_ids(w) {
            if let Some(i) = usize::try_from(team_of(w, id)).ok().filter(|&i| i < 4) {
                all[i] += 1;
                alive[i] += i32::from(w.is_alive(id));
            }
        }
        let (t, ct) = (CS_TEAM_T as usize, CS_TEAM_CT as usize);
        if all[t] == 0 || all[ct] == 0 {
            return;
        }
        if alive[ct] == 0 {
            end_round(w, rules, CS_TEAM_T, CS_WIN_TERRORISTS_WIN);
        } else if alive[t] == 0 && cs(w).planted.is_none() {
            // With the bomb down it must still be defused.
            end_round(w, rules, CS_TEAM_CT, CS_WIN_CTS_WIN);
        }
    }

    /// To a random Terrorist, from the match's seeded stream.
    fn give_bomb(w: &mut World) {
        let ts: Vec<i32> = player_ids(w).filter(|&i| team_of(w, i) == CS_TEAM_T && w.is_alive(i)).collect();
        if ts.is_empty() || ts.iter().any(|&i| cs_player(w, i).is_some_and(|p| p.has_c4())) {
            return;
        }
        let pick = ts[w.random.random_int(0, ts.len() as i32 - 1) as usize];
        give_named_weapon(w, pick, "weapon_c4");
        CsEvent::bomb("pickup", pick).with("team", CS_TEAM_T).emit(w);
    }
}

impl GameMode for Defuse {
    fn name(&self) -> &str {
        "de"
    }

    fn respawns_the_living(&self) -> bool {
        true
    }

    fn on_round_start(&self, rules: &mut GameRules, world: &mut dyn RulesWorld) {
        let Some(w) = world.game_world() else { return };
        let state = cs_mut(w);
        state.round_serial += 1;
        apply_settings(state, rules);
        state.planted = None;
        state.bomb_planted_this_round = false;
        state.round_winner = TEAM_UNASSIGNED;
        state.round_win_reason = 0;
        let halftime = state.halftime_pending;
        if rules.rounds_played == 0.0 {
            start_match(w);
        } else if halftime {
            switch_sides(w, rules);
        }
        let state = cs_mut(w);
        state.freeze_ends_at = rules.state_transition_time;
        state.buy_ends_at = state.freeze_ends_at + state.settings.buy_time;
        state.round_ends_at = state.freeze_ends_at + state.settings.round_time * 60.0;
        state.c4_pending = true;
        CsEvent::round("freeze", rules.rounds_played + 1.0).emit(w);
    }

    fn on_round_active(&self, rules: &mut GameRules, world: &mut dyn RulesWorld) {
        let Some(w) = world.game_world() else { return };
        let t = w.curtime;
        let state = cs_mut(w);
        state.freeze_ends_at = t;
        state.buy_ends_at = t + state.settings.buy_time;
        state.round_ends_at = t + state.settings.round_time * 60.0;
        CsEvent::round("live", rules.rounds_played + 1.0).emit(w);
    }

    fn think(&self, rules: &mut GameRules, world: &mut dyn RulesWorld) {
        let Some(w) = world.game_world() else { return };
        if cs(w).c4_pending && matches!(rules.state, GR_STATE_PREROUND | GR_STATE_RND_RUNNING) {
            cs_mut(w).c4_pending = false;
            Self::give_bomb(w);
        }
        if rules.state != GR_STATE_RND_RUNNING {
            return;
        }
        Self::check_elimination(w, rules);
        if rules.state != GR_STATE_RND_RUNNING {
            return;
        }
        // Out of time: the targets are saved.
        if cs(w).planted.is_none() && w.curtime >= cs(w).round_ends_at {
            end_round(w, rules, CS_TEAM_CT, CS_WIN_TARGET_SAVED);
        }
    }

    fn on_player_killed(
        &self,
        rules: &mut GameRules,
        world: &mut dyn RulesWorld,
        victim: i32,
        info: &DamageInfo,
        scorer: Option<i32>,
        _assister: Option<i32>,
    ) {
        let Some(w) = world.game_world() else { return };
        pay_for_kill(w, victim, info, scorer);
        if rules.state == GR_STATE_RND_RUNNING {
            Self::check_elimination(w, rules);
        }
    }

    fn allows_respawn(&self, rules: &GameRules, _: &RulesPlayer) -> bool {
        allows_respawn(rules)
    }

    fn respawn_wave_time(&self, _: &GameRules, _: i32) -> Option<f64> {
        Some(0.0)
    }

    fn on_round_win(&self, rules: &mut GameRules, world: &mut dyn RulesWorld, team: i32, reason: i32) {
        let Some(w) = world.game_world() else { return };
        let state = cs_mut(w);
        state.round_winner = team;
        state.round_win_reason = reason;
        if plays(team) {
            let loser = other_team(team);
            let (won, lost) = (team as usize, loser as usize);
            state.loss_streak[lost] = js::min(LOSS_STREAK_MAX, state.loss_streak[lost] + 1.0);
            // A win takes one step off the winners' own ladder.
            state.loss_streak[won] = js::max(0.0, state.loss_streak[won] - 1.0);
            let (streak, planted) = (state.loss_streak[lost], state.bomb_planted_this_round);
            for id in player_ids(w) {
                let theirs = team_of(w, id);
                if theirs == team {
                    add_money(w, id, win_reward(reason), "round_win");
                } else if theirs == loser {
                    let amount = loss_reward(loser, streak, reason, w.is_alive(id), planted);
                    add_money(w, id, amount, "round_loss");
                }
            }
        }
        let state = cs_mut(w);
        let half = (state.settings.max_rounds / 2.0).floor();
        if !rules.game_over && half > 0.0 && rules.rounds_played == half && !state.halftime_done {
            state.halftime_pending = true;
        }
        CsEvent::round("end", rules.rounds_played)
            .with("winner", team)
            .with("reason", if reason == 0 { CS_WIN_ROUND_DRAW } else { reason })
            .with("gameOver", rules.game_over)
            .with("tScore", rules.team_scores[CS_TEAM_T as usize])
            .with("ctScore", rules.team_scores[CS_TEAM_CT as usize])
            .emit(w);
    }
}

// ── Deathmatch ───────────────────────────────────────────────────────────

#[derive(Debug)]
pub struct Deathmatch;

impl GameMode for Deathmatch {
    fn name(&self) -> &str {
        "dm"
    }

    fn respawns_the_living(&self) -> bool {
        true
    }

    fn on_round_start(&self, rules: &mut GameRules, world: &mut dyn RulesWorld) {
        let Some(w) = world.game_world() else { return };
        apply_settings(cs(w), rules);
        if rules.rounds_played == 0.0 {
            start_match(w);
        }
        let t = w.curtime;
        let state = cs_mut(w);
        state.match_ends_at = t + state.settings.dm_time_limit * 60.0;
    }

    fn on_round_active(&self, _: &mut GameRules, world: &mut dyn RulesWorld) {
        let Some(w) = world.game_world() else { return };
        let t = w.curtime;
        let state = cs_mut(w);
        state.match_ends_at = t + state.settings.dm_time_limit * 60.0;
        CsEvent::round("live", 1.0).emit(w);
    }

    fn think(&self, rules: &mut GameRules, world: &mut dyn RulesWorld) {
        let Some(w) = world.game_world() else { return };
        if rules.state != GR_STATE_RND_RUNNING {
            return;
        }
        let t = w.curtime;
        for id in player_ids(w) {
            let Some(p) = cs_player(w, id) else { continue };
            if w.is_alive(id) || !plays(team_of(w, id)) || p.player_class <= 0 {
                continue;
            }
            if t >= p.death_time + DM_RESPAWN_DELAY {
                rules.respawn_now(w, id, false);
            }
        }
        if t >= cs(w).match_ends_at {
            let (ts, cts) = (rules.team_scores[CS_TEAM_T as usize], rules.team_scores[CS_TEAM_CT as usize]);
            let winner = if ts == cts {
                TEAM_UNASSIGNED
            } else if ts > cts {
                CS_TEAM_T
            } else {
                CS_TEAM_CT
            };
            rules.game_over = true;
            end_round(w, rules, winner, CS_WIN_ROUND_DRAW);
        }
    }

    fn allows_respawn(&self, rules: &GameRules, _: &RulesPlayer) -> bool {
        allows_respawn(rules)
    }

    fn respawn_wave_time(&self, _: &GameRules, _: i32) -> Option<f64> {
        Some(0.0)
    }

    fn on_player_spawned(&self, _: &mut GameRules, world: &mut dyn RulesWorld, player: i32) {
        let Some(w) = world.game_world() else { return };
        let until = w.curtime + cs(w).settings.respawn_immunity;
        if let Some(p) = cs_player_mut(w, player) {
            p.immune_until = until;
        }
    }

    fn on_player_killed(
        &self,
        rules: &mut GameRules,
        world: &mut dyn RulesWorld,
        victim: i32,
        info: &DamageInfo,
        scorer: Option<i32>,
        _assister: Option<i32>,
    ) {
        let Some(w) = world.game_world() else { return };
        let Some(scorer) = scorer.filter(|&s| s != victim) else { return };
        let team = team_of(w, scorer);
        if team == team_of(w, victim) && !teammates_are_enemies(w) {
            return;
        }
        if let Some(p) = cs_player_mut(w, scorer) {
            p.stats.bonus_points +=
                DM_KILL_POINTS + if is_headshot(info.custom_kill) { DM_HEADSHOT_POINTS } else { 0.0 };
        }
        rules.add_team_score(team, 1.0);
    }

    fn on_round_win(&self, rules: &mut GameRules, world: &mut dyn RulesWorld, team: i32, _reason: i32) {
        rules.game_over = true;
        let Some(w) = world.game_world() else { return };
        CsEvent::round("end", 1.0)
            .with("winner", team)
            .with("reason", CS_WIN_ROUND_DRAW)
            .with("gameOver", true)
            .emit(w);
    }
}
