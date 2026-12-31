//! `sim/rules.ts`: CTeamplayRoundBasedRules — the round state machine, respawn waves and team scores.
//! What it needs of the game world is [`RulesWorld`]; win conditions live in the map's entities and the
//! [`GameMode`], which call [`GameRules::set_winning_team`].

use crate::constants::*;
use crate::game::damage_info::DamageInfo;
use crate::game::v::{js, remap_clamped};
use crate::net::snapshot::NetValue;
use std::sync::Arc;

pub const GR_STATE_INIT: i32 = 0;
pub const GR_STATE_PREGAME: i32 = 1;
pub const GR_STATE_STARTGAME: i32 = 2;
pub const GR_STATE_PREROUND: i32 = 3;
pub const GR_STATE_RND_RUNNING: i32 = 4;
pub const GR_STATE_TEAM_WIN: i32 = 5;
pub const GR_STATE_RESTART: i32 = 6;
pub const GR_STATE_STALEMATE: i32 = 7;
pub const GR_STATE_GAME_OVER: i32 = 8;
pub const GR_STATE_BONUS: i32 = 9;
pub const GR_STATE_BETWEEN_RNDS: i32 = 10;

pub const WINREASON_NONE: i32 = 0;
pub const WINREASON_ALL_POINTS_CAPTURED: i32 = 1;
pub const WINREASON_OPPONENTS_DEAD: i32 = 2;
pub const WINREASON_FLAG_CAPTURE_LIMIT: i32 = 3;
pub const WINREASON_DEFEND_UNTIL_TIME_LIMIT: i32 = 4;
pub const WINREASON_STALEMATE: i32 = 5;
pub const WINREASON_TIMELIMIT: i32 = 6;
pub const WINREASON_WINLIMIT: i32 = 7;
pub const WINREASON_WINDIFFLIMIT: i32 = 8;

pub const TEAMPLAY_ROUND_WIN_SCORE: f64 = 1.0;
/// The freeze cam in TF and the 2 s death animation.
pub const DEATH_ANIM_AND_FREEZECAM: f64 = 2.0 + 0.4 + 4.0;
pub const INSTANT_RESPAWN_DELAY: f64 = 1.0;

pub const LIFE_ALIVE: i32 = 0;
pub const LIFE_DYING: i32 = 1;
pub const LIFE_DEAD: i32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RulesOptions {
    pub respawn_wave_time: f64,
    pub bonus_round_time: f64,
    pub preround_time: f64,
    pub waiting_for_players_time: f64,
    /// Minutes, 0 for none.
    pub time_limit: f64,
    pub win_limit: f64,
    pub max_rounds: f64,
    pub stalemate_enable: bool,
    pub disable_respawn_times: bool,
    /// The dead are back a second after dying.
    pub instant_respawn: bool,
    /// After game over, restart instead of ending.
    pub loop_forever: bool,
}

impl Default for RulesOptions {
    fn default() -> Self {
        Self {
            respawn_wave_time: 10.0,
            bonus_round_time: 15.0,
            preround_time: 5.0,
            waiting_for_players_time: 0.0,
            time_limit: 0.0,
            win_limit: 0.0,
            max_rounds: 0.0,
            stalemate_enable: false,
            disable_respawn_times: false,
            instant_respawn: false,
            loop_forever: true,
        }
    }
}

/// What the rules read of a player.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RulesPlayer {
    pub id: i32,
    pub team: i32,
    pub player_class: i32,
    pub desired_class: i32,
    pub life_state: i32,
    pub death_time: f64,
    /// −1 for none.
    pub respawn_time_override: f64,
}

/// The `round` event the rules emit.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum RoundEvent {
    State { state: i32 },
    Start { state: i32, full_round: bool },
    Active { state: i32 },
    GameOver { state: i32 },
    Win { state: i32, team: i32, reason: i32, full_round: bool },
    Stalemate { state: i32, reason: i32 },
    SetupFinished { state: i32 },
    Overtime { state: i32 },
}

pub trait RulesWorld {
    /// The game world, for a mode that reads its entities; `None` for a stand-in.
    fn game_world(&mut self) -> Option<&mut super::world::World> {
        None
    }

    fn curtime(&self) -> f64;
    /// The players in the game, ascending by entity id.
    fn players(&self) -> Vec<RulesPlayer>;
    fn player(&self, id: i32) -> Option<RulesPlayer>;
    fn set_life_state(&mut self, id: i32, life_state: i32);
    /// CTFPlayer::Spawn; false when it could not.
    fn spawn_player(&mut self, rules: &mut GameRules, id: i32) -> bool;
    fn clean_up_map(&mut self, rules: &mut GameRules);
    /// An input to every entity ("RoundSpawn", "RoundActivate"). These three run game code, which
    /// may read and change the rules: the world is handed them.
    fn input_all(&mut self, rules: &mut GameRules, name: &str);
    fn round_event(&mut self, event: RoundEvent);
}

/// The plug-in of a game mode (CTF, CP, KOTH, payload, arena). Every hook is optional. The methods take
/// `&self`, because a hook may end the round, which calls the mode again.
pub trait GameMode: Send + Sync {
    fn name(&self) -> &str;
    fn on_player_killed(
        &self,
        _rules: &mut GameRules,
        _world: &mut dyn RulesWorld,
        _victim: i32,
        _info: &DamageInfo,
        _scorer: Option<i32>,
        _assister: Option<i32>,
    ) {
    }
    fn on_player_spawned(&self, _rules: &mut GameRules, _world: &mut dyn RulesWorld, _player: i32) {}
    /// What the mode keeps from one tick to the next, for a checkpoint.
    fn kept(&self) -> bool {
        false
    }
    fn on_round_start(&self, _rules: &mut GameRules, _world: &mut dyn RulesWorld) {}
    fn on_round_active(&self, _rules: &mut GameRules, _world: &mut dyn RulesWorld) {}
    fn think(&self, _rules: &mut GameRules, _world: &mut dyn RulesWorld) {}
    fn on_round_win(&self, _rules: &mut GameRules, _world: &mut dyn RulesWorld, _team: i32, _reason: i32) {}
    fn allows_respawn(&self, _rules: &GameRules, _player: &RulesPlayer) -> bool {
        true
    }
    fn respawn_wave_time(&self, _rules: &GameRules, _team: i32) -> Option<f64> {
        None
    }
    fn force_map_reset_next_round(&self, _rules: &GameRules) -> Option<bool> {
        None
    }
    /// Whether a new round spawns the living again too (Counter-Strike's does).
    fn respawns_the_living(&self) -> bool {
        false
    }
}

fn team_index(team: i32) -> Option<usize> {
    usize::try_from(team).ok().filter(|&t| t < 4)
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct GameRules {
    pub options: RulesOptions,
    /// A checkpoint names it; restoring plugs it in again.
    #[serde(skip)]
    pub mode: Option<Arc<dyn GameMode>>,
    pub state: i32,
    pub state_entered_at: f64,
    pub state_transition_time: f64,
    pub winning_team: i32,
    pub win_reason: i32,
    pub rounds_played: f64,
    pub round_start_time: f64,
    pub team_scores: [f64; 4],
    pub flag_captures: [f64; 4],
    pub next_respawn_wave: [f64; 4],
    /// −1 = the options' wave time.
    pub team_respawn_wave_times: [f64; 4],
    pub force_map_reset: bool,
    pub score_added: bool,
    pub rounds_remaining: f64,
    pub map_start_time: f64,
    pub in_setup: bool,
    pub in_overtime: bool,
    pub game_over: bool,
}

impl GameRules {
    pub fn new(options: RulesOptions) -> Self {
        Self { options, team_respawn_wave_times: [-1.0; 4], force_map_reset: true, ..Self::default() }
    }

    pub fn state_name(&self) -> &'static str {
        const NAMES: [&str; 11] = [
            "init",
            "pregame",
            "startgame",
            "preround",
            "running",
            "team_win",
            "restart",
            "stalemate",
            "game_over",
            "bonus",
            "between_rounds",
        ];
        usize::try_from(self.state).ok().and_then(|i| NAMES.get(i)).copied().unwrap_or("unknown")
    }

    pub fn transition(&mut self, world: &mut dyn RulesWorld, state: i32) {
        self.state = state;
        self.state_entered_at = world.curtime();
        self.enter_state(world, state);
        world.round_event(RoundEvent::State { state });
    }

    fn enter_state(&mut self, world: &mut dyn RulesWorld, state: i32) {
        let t = world.curtime();
        match state {
            GR_STATE_INIT => self.map_start_time = t,
            GR_STATE_STARTGAME => self.state_transition_time = t + self.options.waiting_for_players_time,
            GR_STATE_PREROUND => {
                self.state_transition_time = t + self.options.preround_time;
                self.round_respawn(world);
                world.round_event(RoundEvent::Start { state, full_round: self.force_map_reset });
            }
            GR_STATE_RND_RUNNING => {
                self.round_start_time = t;
                if let Some(mode) = self.mode.clone() {
                    mode.on_round_active(self, world);
                }
                world.round_event(RoundEvent::Active { state });
            }
            GR_STATE_TEAM_WIN => {
                if self.force_map_reset {
                    self.rounds_played += 1.0;
                }
                let over = self.is_game_over(world);
                self.state_transition_time = t + self.options.bonus_round_time;
                if over {
                    self.game_over = true;
                }
            }
            GR_STATE_GAME_OVER => world.round_event(RoundEvent::GameOver { state }),
            _ => {}
        }
    }

    /// Once a tick.
    pub fn think(&mut self, world: &mut dyn RulesWorld) {
        let t = world.curtime();
        match self.state {
            GR_STATE_INIT => self.transition(world, GR_STATE_PREGAME),
            GR_STATE_PREGAME => {
                self.check_respawn_waves(world);
                if Self::have_active_players(world) {
                    self.transition(world, GR_STATE_STARTGAME);
                }
            }
            GR_STATE_STARTGAME => {
                if t >= self.state_transition_time {
                    self.transition(world, GR_STATE_PREROUND);
                }
            }
            GR_STATE_PREROUND => {
                if t > self.state_transition_time {
                    self.transition(world, GR_STATE_RND_RUNNING);
                } else {
                    self.check_respawn_waves(world);
                }
            }
            GR_STATE_RND_RUNNING => {
                if Self::have_active_players(world) {
                    self.check_respawn_waves(world);
                    self.check_time_limit(world);
                } else {
                    self.transition(world, GR_STATE_PREGAME);
                }
            }
            GR_STATE_STALEMATE => self.check_respawn_waves(world),
            GR_STATE_TEAM_WIN if t > self.state_transition_time => {
                if self.game_over && !self.options.loop_forever {
                    self.transition(world, GR_STATE_GAME_OVER);
                } else {
                    if self.game_over {
                        self.reset_game(world);
                    }
                    self.transition(world, GR_STATE_PREROUND);
                }
            }
            _ => {}
        }
        if let Some(mode) = self.mode.clone() {
            mode.think(self, world);
        }
    }

    fn check_time_limit(&mut self, world: &mut dyn RulesWorld) {
        if self.options.time_limit <= 0.0 || world.curtime() - self.map_start_time < self.options.time_limit * 60.0 {
            return;
        }
        let r = self.team_scores[TF_TEAM_RED as usize];
        let b = self.team_scores[TF_TEAM_BLUE as usize];
        if r == b {
            self.set_stalemate(world, WINREASON_TIMELIMIT, true);
        } else {
            let team = if r > b { TF_TEAM_RED } else { TF_TEAM_BLUE };
            self.set_winning_team(world, team, WINREASON_TIMELIMIT, true, true);
        }
    }

    pub fn is_game_over(&self, world: &dyn RulesWorld) -> bool {
        let o = &self.options;
        let won = |team: i32| self.team_scores[team as usize] >= o.win_limit;
        (o.win_limit > 0.0 && (won(TF_TEAM_RED) || won(TF_TEAM_BLUE)))
            || (o.max_rounds > 0.0 && self.rounds_played >= o.max_rounds)
            || (o.time_limit > 0.0 && world.curtime() - self.map_start_time >= o.time_limit * 60.0)
    }

    /// A fresh game (scores, map time), when looping instead of changing level.
    pub fn reset_game(&mut self, world: &dyn RulesWorld) {
        self.game_over = false;
        self.team_scores = [0.0; 4];
        self.flag_captures = [0.0; 4];
        self.rounds_played = 0.0;
        self.map_start_time = world.curtime();
        self.force_map_reset = true;
    }

    /// Someone is on a team with a class.
    pub fn have_active_players(world: &dyn RulesWorld) -> bool {
        world
            .players()
            .iter()
            .any(|p| (p.team == TF_TEAM_RED || p.team == TF_TEAM_BLUE) && (p.player_class > 0 || p.desired_class > 0))
    }

    fn round_respawn(&mut self, world: &mut dyn RulesWorld) {
        self.round_start_time = world.curtime();
        if self.force_map_reset {
            world.clean_up_map(self);
        }
        self.next_respawn_wave = [0.0; 4];
        self.in_setup = false;
        self.in_overtime = false;
        self.winning_team = TEAM_UNASSIGNED;
        self.win_reason = WINREASON_NONE;
        world.input_all(self, "RoundSpawn");
        world.input_all(self, "RoundActivate");
        if let Some(mode) = self.mode.clone() {
            mode.on_round_start(self, world);
        }
        self.respawn_players(world, true, 0);
        self.force_map_reset = true;
    }

    /// SetWinningTeam: the round ends, the bonus round follows, then the next round.
    pub fn set_winning_team(
        &mut self,
        world: &mut dyn RulesWorld,
        team: i32,
        reason: i32,
        force_map_reset: bool,
        dont_add_score: bool,
    ) {
        if self.state == GR_STATE_TEAM_WIN {
            return;
        }
        self.force_map_reset = force_map_reset;
        if let Some(o) = self.mode.as_ref().and_then(|m| m.force_map_reset_next_round(self)) {
            self.force_map_reset = o;
        }
        self.winning_team = team;
        self.win_reason = reason;
        self.rounds_remaining = 0.0;
        self.score_added = !dont_add_score && force_map_reset && team != TEAM_UNASSIGNED;
        if self.score_added {
            self.add_team_score(team, TEAMPLAY_ROUND_WIN_SCORE);
        }
        self.transition(world, GR_STATE_TEAM_WIN);
        world.round_event(RoundEvent::Win { state: self.state, team, reason, full_round: force_map_reset });
        if let Some(mode) = self.mode.clone() {
            mode.on_round_win(self, world, team, reason);
        }
    }

    /// SetStalemate: with mp_stalemate_enable off it is a draw.
    pub fn set_stalemate(&mut self, world: &mut dyn RulesWorld, reason: i32, force_map_reset: bool) {
        if !self.options.stalemate_enable {
            self.set_winning_team(world, TEAM_UNASSIGNED, WINREASON_STALEMATE, force_map_reset, false);
            return;
        }
        if self.state == GR_STATE_STALEMATE {
            return;
        }
        self.force_map_reset = force_map_reset;
        self.winning_team = TEAM_UNASSIGNED;
        self.transition(world, GR_STATE_STALEMATE);
        world.round_event(RoundEvent::Stalemate { state: self.state, reason });
    }

    pub fn in_stalemate(&self) -> bool {
        self.state == GR_STATE_STALEMATE
    }

    pub fn points_may_be_captured(&self) -> bool {
        self.state == GR_STATE_RND_RUNNING || self.state == GR_STATE_STALEMATE
    }

    pub fn set_setup(&mut self, world: &mut dyn RulesWorld, in_setup: bool) {
        if self.in_setup == in_setup {
            return;
        }
        self.in_setup = in_setup;
        if !in_setup {
            world.round_event(RoundEvent::SetupFinished { state: self.state });
        }
    }

    pub fn set_overtime(&mut self, world: &mut dyn RulesWorld, overtime: bool) {
        if self.in_overtime == overtime {
            return;
        }
        self.in_overtime = overtime;
        if overtime {
            world.round_event(RoundEvent::Overtime { state: self.state });
        }
    }

    /// Frozen during the preround.
    pub fn on_player_killed(
        &mut self,
        world: &mut dyn RulesWorld,
        victim: i32,
        info: &DamageInfo,
        scorer: Option<i32>,
        assister: Option<i32>,
    ) {
        if let Some(mode) = self.mode.clone() {
            mode.on_player_killed(self, world, victim, info, scorer, assister);
        }
    }

    pub fn on_player_spawned(&mut self, world: &mut dyn RulesWorld, player: i32) {
        if let Some(mode) = self.mode.clone() {
            mode.on_player_spawned(self, world, player);
        }
    }

    pub fn can_player_move(&self) -> bool {
        self.state != GR_STATE_PREROUND
    }

    /// The losing team (everyone on a stalemate) in the bonus round.
    pub fn is_humiliated(&self, team: i32) -> bool {
        self.state == GR_STATE_TEAM_WIN && team != self.winning_team
    }

    /// Fewer players, shorter waves.
    pub fn respawn_time_scalar(&self, world: &dyn RulesWorld, team: i32) -> f64 {
        let n = world.players().iter().filter(|p| p.team == team).count();
        remap_clamped(n as f64, 1.0, 8.0, 0.25, 1.0)
    }

    pub fn respawn_wave_max_length(&self, world: &dyn RulesWorld, team: i32, scale_with_players: bool) -> f64 {
        if self.state != GR_STATE_RND_RUNNING || self.options.disable_respawn_times || self.options.instant_respawn {
            return 0.0;
        }
        let mode_time = self.mode.as_ref().and_then(|m| m.respawn_wave_time(self, team));
        let mut time = mode_time.unwrap_or_else(|| self.respawn_wave_base(team));
        if scale_with_players && time > 5.0 {
            time = js::max(5.0, time * self.respawn_time_scalar(world, team));
        }
        time
    }

    pub fn min_time_when_player_may_spawn(&self, world: &dyn RulesWorld, p: &RulesPlayer) -> f64 {
        if self.options.instant_respawn {
            return p.death_time + INSTANT_RESPAWN_DELAY;
        }
        p.death_time + DEATH_ANIM_AND_FREEZECAM + self.respawn_wave_max_length(world, p.team, false)
    }

    pub fn next_respawn_time(&self, world: &dyn RulesWorld, p: &RulesPlayer) -> f64 {
        if self.state == GR_STATE_STALEMATE {
            return 0.0;
        }
        let min = self.min_time_when_player_may_spawn(world, p);
        let mut next = team_index(p.team).map_or(0.0, |t| self.next_respawn_wave[t]);
        let len = self.respawn_wave_max_length(world, p.team, true);
        if len <= 0.0 {
            return js::max(next, min);
        }
        while next < min {
            next += len;
        }
        next
    }

    pub fn check_respawn_waves(&mut self, world: &mut dyn RulesWorld) {
        let t = world.curtime();
        for team in [TF_TEAM_RED, TF_TEAM_BLUE] {
            let i = team as usize;
            if self.next_respawn_wave[i] != 0.0 && self.next_respawn_wave[i] > t {
                continue;
            }
            self.respawn_players(world, false, team);
            let len = self.respawn_wave_max_length(world, team, true);
            self.next_respawn_wave[i] = if len != 0.0 { t + len } else { 0.0 };
        }
    }

    /// `team` 0 is both.
    pub fn respawn_players(&mut self, world: &mut dyn RulesWorld, force: bool, team: i32) {
        let ids: Vec<i32> = world.players().iter().map(|p| p.id).collect();
        let living = force && self.mode.as_ref().is_some_and(|m| m.respawns_the_living());
        for id in ids {
            let Some(p) = world.player(id) else { continue };
            if (team != 0 && p.team != team)
                || (p.team != TF_TEAM_RED && p.team != TF_TEAM_BLUE)
                || (p.player_class <= 0 && p.desired_class <= 0)
            {
                continue;
            }
            if !force {
                if p.life_state == LIFE_ALIVE {
                    continue;
                }
                if self.state != GR_STATE_PREROUND {
                    if team != 0 && world.curtime() <= self.min_time_when_player_may_spawn(world, &p) {
                        continue;
                    }
                    if !self.is_ready_to_spawn(world, &p) {
                        continue;
                    }
                }
            }
            if self.mode.as_ref().is_some_and(|m| !m.allows_respawn(self, &p)) {
                continue;
            }
            self.respawn_now(world, id, living);
        }
    }

    /// Respawn time overrides and the death animation.
    pub fn is_ready_to_spawn(&self, world: &dyn RulesWorld, p: &RulesPlayer) -> bool {
        let dying = if self.options.instant_respawn { INSTANT_RESPAWN_DELAY } else { 2.0 };
        if p.life_state == LIFE_DYING && world.curtime() < p.death_time + dying {
            return false;
        }
        !(p.respawn_time_override != -1.0 && world.curtime() < p.death_time + p.respawn_time_override)
    }

    /// May this dead player spawn as soon as they pick a class?
    pub fn can_spawn_instantly(&self, p: &RulesPlayer) -> bool {
        p.player_class == 0 || matches!(self.state, GR_STATE_PREGAME | GR_STATE_STARTGAME | GR_STATE_PREROUND)
    }

    /// ForceRespawn. A living player is only respawned with `force`.
    pub fn respawn_now(&mut self, world: &mut dyn RulesWorld, id: i32, force: bool) -> bool {
        let Some(p) = world.player(id) else { return false };
        let was_alive = p.life_state == LIFE_ALIVE;
        if was_alive && !force {
            return false;
        }
        if was_alive {
            world.set_life_state(id, LIFE_DEAD);
        }
        let ok = world.spawn_player(self, id);
        if !ok && was_alive {
            world.set_life_state(id, LIFE_ALIVE);
        }
        ok
    }

    pub fn respawn_wave_base(&self, team: i32) -> f64 {
        let t = team_index(team).map_or(-1.0, |i| self.team_respawn_wave_times[i]);
        if t >= 0.0 { t } else { self.options.respawn_wave_time }
    }

    pub fn set_team_respawn_wave_time(&mut self, team: i32, seconds: f64) {
        if let Some(i) = team_index(team) {
            self.team_respawn_wave_times[i] = seconds;
        }
    }

    pub fn add_team_score(&mut self, team: i32, amount: f64) {
        if let Some(i) = team_index(team) {
            self.team_scores[i] += amount;
        }
    }

    /// The rules' networked record, one field of the `rules` schema (writeNet).
    pub fn net_field(&self, name: &str) -> NetValue {
        let n = NetValue::Num;
        let int = |v: i32| NetValue::Num(f64::from(v));
        let team = |a: &[f64; 4], t: i32| NetValue::Num(a[t as usize]);
        match name {
            "state" => int(self.state),
            "stateEnteredAt" => n(self.state_entered_at),
            "stateEndsAt" => n(self.state_transition_time),
            "winningTeam" => int(self.winning_team),
            "winReason" => int(self.win_reason),
            "redScore" | "redRoundsWon" => team(&self.team_scores, TF_TEAM_RED),
            "blueScore" | "blueRoundsWon" => team(&self.team_scores, TF_TEAM_BLUE),
            "nextRespawnRed" => team(&self.next_respawn_wave, TF_TEAM_RED),
            "nextRespawnBlue" => team(&self.next_respawn_wave, TF_TEAM_BLUE),
            "roundStartedAt" => n(self.round_start_time),
            "inSetup" => NetValue::Bool(self.in_setup),
            "inOvertime" => NetValue::Bool(self.in_overtime),
            "mode" => NetValue::Str(self.mode.as_ref().map_or("", |m| m.name()).into()),
            "winLimit" => n(self.options.win_limit),
            "roundComplete" => NetValue::Bool(self.force_map_reset || self.game_over),
            "roundsRemaining" => n(self.rounds_remaining),
            "scoreAdded" => NetValue::Bool(self.score_added),
            _ => n(0.0),
        }
    }

    pub fn alive_count(world: &dyn RulesWorld, team: i32) -> usize {
        world.players().iter().filter(|p| p.team == team && p.life_state == LIFE_ALIVE).count()
    }
}
