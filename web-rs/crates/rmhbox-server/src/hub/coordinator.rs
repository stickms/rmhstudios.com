//! `game-coordinator.ts`: from a pick to the results, with the running game in the middle.

use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};

use rmhbox_rules::types::{
    LobbyState, Ranking, SelectedGame, Setting, SettingValues, SpectatorMode, TimerSnapshot, Value as Setted,
};
use rmhbox_rules::{minigame, s2c};
use serde_json::{Value, json};

use super::lobby::{Entry, Match};
use super::sync::number;
use super::{
    Game, GameRef, Handled, Hub, Job, MatchRecord, Timer, TimerKey, lobby_room, member_room, players_room,
    spectators_room,
};
use crate::game::{Cx, Env, Host, Member, Minigame, Out, Request, Results, Tag, To};
use crate::log;
use crate::schema::{self, object, string};

const COUNTDOWN_SECONDS: i64 = 3;
const DEFAULT_INSTRUCTION_SECONDS: i64 = 15;
const GAME_DISCONNECT_GRACE_MS: u64 = 15_000;
const SETTINGS_TIMEOUT_SECONDS: i64 = 30;
const PRELOAD_TIMEOUT_MS: u64 = 30_000;

/// What a countdown outside the game ends in.
#[derive(Clone, Debug)]
enum Then {
    Settings(String),
    Instructions,
    Countdown,
}

/// A `TimerHandle` of `state-sync.ts`.
struct Countdown {
    total: i64,
    remaining: i64,
    paused: bool,
    /// Finished or cancelled: it says nothing more.
    done: bool,
    key: Option<TimerKey>,
    then: Option<Then>,
}

/// What the coordinator keeps of a lobby between a pick and the return to waiting.
#[derive(Default)]
pub(crate) struct Life {
    preload: Option<TimerKey>,
    countdown: Option<Countdown>,
    ready: HashSet<String>,
    settings_mode: Option<&'static str>,
    instructions: Option<Value>,
    results: Option<Value>,
}

impl Life {
    pub(crate) fn timer_snapshot(&self) -> Option<TimerSnapshot> {
        let t = self.countdown.as_ref().filter(|t| !t.done)?;
        let infinite = t.total == -1;
        Some(TimerSnapshot {
            total: t.total,
            remaining: if infinite { -1 } else { t.remaining.max(0) },
            paused: t.paused,
            infinite,
            show_skip: infinite,
        })
    }
}

/// What a thrown error in a handler does.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Fault {
    Log,
    End,
}

pub fn default_settings(schema: &[Setting]) -> SettingValues {
    schema.iter().map(|def| (def.key.to_owned(), def.default.clone())).collect()
}

/// `validateSingleSetting`.
pub fn valid_setting(def: &Setting, value: Option<&Setted>) -> Setted {
    let fallback = || def.default.clone();
    let clamp = |n: f64| n.min(def.max.unwrap_or(f64::INFINITY)).max(def.min.unwrap_or(f64::NEG_INFINITY));
    let snap = |n: f64| match (def.step.filter(|s| *s != 0.0), def.min) {
        (Some(step), Some(min)) => Some(min + ((n - min) / step + 0.5).floor() * step),
        _ => None,
    };
    let Some(value) = value else { return fallback() };
    match def.kind {
        "boolean" => value.as_bool().map_or_else(fallback, Setted::Bool),
        "integer" => match value.as_num().filter(|n| n.fract() == 0.0 && n.is_finite()) {
            Some(n) => {
                let n = clamp(n);
                Setted::Num(snap(n).unwrap_or(n))
            }
            None => fallback(),
        },
        "float" => match value.as_num().filter(|n| n.is_finite()) {
            Some(n) => {
                let n = clamp(n);
                Setted::Num((snap(n).unwrap_or(n) * 1000.0 + 0.5).floor() / 1000.0)
            }
            None => fallback(),
        },
        "select" => match value.as_str() {
            Some(s) if def.options.is_empty() || def.options.contains(&s) => Setted::Str(s.to_owned()),
            _ => fallback(),
        },
        "text" => match value.as_str() {
            Some(s) => Setted::Str(
                s.chars()
                    .filter(char::is_ascii_alphanumeric)
                    .map(|c| c.to_ascii_uppercase())
                    .take(def.max_length.map_or(16, |n| n as usize))
                    .collect(),
            ),
            None => fallback(),
        },
        _ => fallback(),
    }
}

fn valid_settings(schema: &[Setting], values: &SettingValues) -> SettingValues {
    schema.iter().map(|def| (def.key.to_owned(), valid_setting(def, values.get(def.key)))).collect()
}

impl Hub {
    // ─── Calling the game ────────────────────────────────────────

    fn env(&self, id: &str) -> Option<Env> {
        let lobby = self.lobbies.get(id)?;
        let game = lobby.game.as_ref()?;
        let players = game
            .roster
            .iter()
            .map(|(member, seat)| {
                let now = lobby.players.get(&member.user_id).filter(|p| p.seat == *seat);
                Member { is_connected: now.is_some_and(|p| p.is_connected), ..member.clone() }
            })
            .collect();
        Some(Env {
            lobby_id: lobby.id.clone(),
            players,
            host_id: lobby.host_user_id.clone(),
            game_settings: game.settings.clone(),
            lobby_settings: game.lobby_settings.clone(),
            prior_games: game.prior_games,
        })
    }

    /// Calls into the running game and hands back what it said, unsent.
    fn call_raw<T>(&mut self, id: &str, f: impl FnOnce(&mut dyn Minigame, &mut Cx) -> T) -> Option<(T, u64, Vec<Out>)> {
        let env = self.env(id)?;
        let now = self.now;
        let game = self.lobbies.get_mut(id)?.game.as_mut()?;
        let serial = game.serial;
        let host = game.host.as_mut()?;
        host.now = now;
        match catch_unwind(AssertUnwindSafe(|| host.with(&env, f))) {
            Ok((value, out)) => Some((value, serial, out)),
            Err(_) => {
                log::error("game_handler_panicked", json!({ "lobbyId": id }));
                None
            }
        }
    }

    pub(crate) fn call<T>(&mut self, id: &str, f: impl FnOnce(&mut dyn Minigame, &mut Cx) -> T) -> Option<T> {
        let (value, serial, out) = self.call_raw(id, f)?;
        self.apply(id, serial, out);
        Some(value)
    }

    pub(crate) fn drive(&mut self, id: &str, fault: Fault, f: impl FnOnce(&mut dyn Minigame, &mut Cx)) {
        let running = self.lobbies.get(id).and_then(|l| l.game.as_ref()).is_some_and(|g| g.host.is_some());
        if running && self.call(id, f).is_none() && fault == Fault::End {
            self.game_error(id);
        }
    }

    pub(crate) fn step_game(&mut self, id: &str) {
        let Some(env) = self.env(id) else { return };
        let now = self.now;
        let Some(game) = self.lobbies.get_mut(id).and_then(|l| l.game.as_mut()) else { return };
        let serial = game.serial;
        let Some(host) = game.host.as_mut() else { return };
        let mut out = Vec::new();
        let ran = catch_unwind(AssertUnwindSafe(|| host.step(&env, now, &mut out)));
        self.apply(id, serial, out);
        if ran.is_err() {
            log::error("game_timer_panicked", json!({ "lobbyId": id }));
            self.game_error(id);
        }
    }

    fn current(&self, id: &str, serial: u64) -> bool {
        self.lobbies.get(id).and_then(|l| l.game.as_ref()).is_some_and(|g| g.serial == serial)
    }

    fn apply(&mut self, id: &str, serial: u64, out: Vec<Out>) {
        for out in out {
            // Torn down by something said before.
            if !self.current(id, serial) {
                return;
            }
            match out {
                Out::Send { to, event, data } => match to {
                    To::Lobby => self.emit_room(&lobby_room(id), &event, data),
                    To::Players => self.emit_room(&players_room(id), &event, data),
                    To::Spectators => self.emit_room(&spectators_room(id), &event, data),
                    To::Player(user) => self.emit_room(&member_room(id, &user), &event, data),
                    To::Followers(target) => {
                        let followers: Vec<String> = self
                            .spectator_targets
                            .get(id)
                            .map(|t| t.iter().filter(|(_, f)| **f == target).map(|(s, _)| s.clone()).collect())
                            .unwrap_or_default();
                        for spectator in followers {
                            self.emit_room(&member_room(id, &spectator), &event, data.clone());
                        }
                    }
                },
                Out::Action { kind, payload } => self.action(id, kind, payload),
                Out::Request { tag, request } => {
                    let game = GameRef { lobby_id: id.to_owned(), serial };
                    self.job(match request {
                        Request::Pack { code, game: pack, checked } => Job::Pack { game, tag, code, pack, checked },
                        Request::Restricted { user_id } => Job::Restricted { game, tag, user_id },
                        Request::Fetch { url } => Job::Fetch { game, tag, url },
                    });
                }
                Out::Finish => self.complete_game(id, serial),
            }
        }
    }

    /// The answer to a game's request. A game that is over hears nothing.
    pub fn answered(&mut self, game: &GameRef, tag: Tag, answer: Value, now: u64) {
        self.advance(now);
        if self.current(&game.lobby_id, game.serial) {
            self.drive(&game.lobby_id, Fault::End, |g, cx| g.answered(tag, answer, cx));
        }
    }

    // ─── Teardown and roster ─────────────────────────────────────

    /// Everything that runs for a lobby stops: at a session's end and at disbanding.
    pub(crate) fn teardown(&mut self, id: &str) {
        self.call_raw(id, |_, cx| cx.cleanup());
        if let Some(lobby) = self.lobbies.get_mut(id) {
            lobby.game = None;
        }
        self.drop_lifecycle(id);
        self.cancel_disconnect_grace(id);
        self.spectator_targets.remove(id);
        self.cancel_vote(id);
    }

    /// `onPlayerRemoved`.
    pub(crate) fn player_removed(&mut self, id: &str, user: &str) {
        let Some(lobby) = self.lobbies.get(id) else { return };
        match lobby.state {
            LobbyState::GameSettings | LobbyState::Instructions | LobbyState::Preloading | LobbyState::Countdown => {
                self.pre_game_roster_change(id);
            }
            LobbyState::Playing if lobby.game.as_ref().is_some_and(|g| g.host.is_some()) => {
                self.drive(id, Fault::Log, |g, cx| g.player_disconnect(user, cx));
                self.check_player_floor(id);
            }
            _ => {}
        }
    }

    fn game_id(&self, id: &str) -> Option<String> {
        Some(self.lobbies.get(id)?.game.as_ref()?.minigame.clone())
    }

    fn pre_game_roster_change(&mut self, id: &str) {
        let Some(def) = self.game_id(id).and_then(|g| minigame(&g)) else { return };
        let Some(lobby) = self.lobbies.get(id) else { return };
        if lobby.players.len() < def.min_players {
            self.cancel_for_player_count(id, def.display_name, def.min_players);
        } else if lobby.state == LobbyState::Preloading {
            self.maybe_advance_preload(id);
        }
    }

    fn cancel_for_player_count(&mut self, id: &str, name: &str, min: usize) {
        self.clear_lifecycle_timers(id);
        if let Some(lobby) = self.lobbies.get_mut(id) {
            lobby.pending = None;
        }
        self.system_chat(id, &format!("{name} needs at least {min} players — the game was cancelled."));
        self.return_to_waiting(id);
    }

    fn connected_players(&self, id: &str) -> usize {
        self.lobbies.get(id).map_or(0, |l| l.players.values().filter(|p| p.is_connected).count())
    }

    /// Fewer connected than the game needs: it ends after a grace.
    fn check_player_floor(&mut self, id: &str) {
        let Some(def) = self.game_id(id).and_then(|g| minigame(&g)) else { return };
        if self.connected_players(id) < def.min_players && !self.disconnect_grace.contains_key(id) {
            let key = self.arm(GAME_DISCONNECT_GRACE_MS, Timer::DisconnectGrace(id.to_owned()));
            self.disconnect_grace.insert(id.to_owned(), key);
        }
    }

    pub(crate) fn disconnect_grace_expired(&mut self, id: &str) {
        self.disconnect_grace.remove(id);
        if self.lobbies.get(id).is_none_or(|l| l.state != LobbyState::Playing) {
            return;
        }
        let Some(def) = self.game_id(id).and_then(|g| minigame(&g)) else { return };
        if self.connected_players(id) < def.min_players {
            log::info("force_end_insufficient_players", json!({ "lobbyId": id }));
            self.drive(id, Fault::End, |g, cx| g.force_end("insufficient_players", cx));
        }
    }

    fn cancel_disconnect_grace(&mut self, id: &str) {
        let key = self.disconnect_grace.remove(id);
        self.disarm(key);
    }

    /// The coordinator's part of a disconnect; the lobby's ran first.
    pub(crate) fn game_disconnect(&mut self, user: &str) {
        let Some(id) = self.user_lobby.get(user).cloned() else { return };
        let Some(lobby) = self.lobbies.get(&id) else { return };
        let player = lobby.players.get(user);
        if lobby.state == LobbyState::Preloading && player.is_some_and(|p| !p.is_connected) {
            self.maybe_advance_preload(&id);
            return;
        }
        // Still connected means this was a stale socket: ignore it.
        if lobby.state != LobbyState::Playing || lobby.game.is_none() || player.is_none_or(|p| p.is_connected) {
            return;
        }
        self.drive(&id, Fault::Log, |g, cx| g.player_disconnect(user, cx));
        self.check_player_floor(&id);
    }

    pub(crate) fn handle_reconnect(&mut self, sid: &str) {
        let Some(user) = self.conns.get(sid).map(|c| c.user_id.clone()) else { return };
        let Some(id) = self.user_lobby.get(&user).cloned() else { return };
        if self.lobbies.get(&id).is_none_or(|l| l.state != LobbyState::Playing) {
            return;
        }
        let Some(def) = self.game_id(&id).and_then(|g| minigame(&g)) else { return };
        if self.connected_players(&id) >= def.min_players {
            self.cancel_disconnect_grace(&id);
        }
    }

    // ─── Spectators ──────────────────────────────────────────────

    pub(crate) fn spectator_target(&self, id: &str, spectator: &str) -> Option<String> {
        self.spectator_targets.get(id)?.get(spectator).cloned()
    }

    fn follow(&mut self, id: &str, spectator: &str, target: &str) {
        self.spectator_targets.entry(id.to_owned()).or_default().insert(spectator.to_owned(), target.to_owned());
    }

    /// The host, or the first seated.
    fn default_target(&self, id: &str) -> Option<String> {
        let lobby = self.lobbies.get(id)?;
        if lobby.players.contains_key(&lobby.host_user_id) {
            return Some(lobby.host_user_id.clone());
        }
        lobby.players.keys().next().cloned()
    }

    fn target_state(&mut self, id: &str, target: Option<&str>) -> Value {
        let name = target.and_then(|t| self.lobbies.get(id)?.players.get(t)).map(|p| p.user_name.clone());
        let viewable = self.call(id, |g, cx| g.viewable_players(cx)).unwrap_or_default();
        let available: Vec<Value> =
            viewable.into_iter().map(|(user, name)| json!({ "userId": user, "userName": name })).collect();
        json!({ "targetPlayerId": target, "targetPlayerName": name, "availablePlayers": available })
    }

    pub(crate) fn send_target(&mut self, sid: &str, id: &str, target: Option<&str>) {
        let state = self.target_state(id, target);
        self.emit_sid(sid, s2c::SPECTATOR_TARGET_STATE, state);
    }

    fn spectator_snapshot(&mut self, id: &str, target: Option<&str>) -> Option<Value> {
        self.call(id, |g, cx| match target {
            Some(target) if g.spectator_mode() == SpectatorMode::CompetitiveIndividual => {
                g.state_for_spectator_viewing(target, cx)
            }
            _ => g.state_for_spectator(cx),
        })
    }

    pub(crate) fn spectator_joined_mid_game(&mut self, id: &str, user: &str, sid: &str) {
        if self.lobbies.get(id).is_none_or(|l| l.state != LobbyState::Playing) {
            return;
        }
        let Some(mode) = self.call(id, |g, _| g.spectator_mode()) else { return };
        let mut target = None;
        if mode == SpectatorMode::CompetitiveIndividual {
            target = self.default_target(id);
            if let Some(target) = &target {
                self.follow(id, user, target);
            }
            self.send_target(sid, id, target.as_deref());
        }
        if let Some(state) = self.spectator_snapshot(id, target.as_deref()) {
            self.emit_sid(sid, s2c::GAME_STATE_SNAPSHOT, state);
        }
    }

    pub(crate) fn on_select_player(&mut self, sid: &str, user: &str, data: &Value) -> Handled {
        let of = object(data, "payload")?;
        let (named, target) = (string(of, "lobbyId")?, string(of, "targetPlayerId")?);
        let Some(id) = self.user_lobby.get(user).filter(|id| *id == named).cloned() else { return Ok(()) };
        let Some(lobby) = self.lobbies.get(&id) else { return Ok(()) };
        if !lobby.spectators.contains_key(user) {
            self.fail(sid, "NOT_SPECTATOR", "Only spectators can select a player to follow.");
            return Ok(());
        }
        if !lobby.players.contains_key(target) {
            self.fail(sid, "INVALID_TARGET", "Target player not found.");
            return Ok(());
        }
        let playing = lobby.state == LobbyState::Playing;
        self.follow(&id, user, target);
        if !playing || self.call(&id, |g, _| g.spectator_mode()) != Some(SpectatorMode::CompetitiveIndividual) {
            return Ok(());
        }
        let room = member_room(&id, user);
        if let Some(state) = self.spectator_snapshot(&id, Some(target)) {
            self.emit_room(&room, s2c::GAME_STATE_SNAPSHOT, state);
            let mut told = self.target_state(&id, Some(target));
            if told["targetPlayerName"].is_null() {
                told["targetPlayerName"] = json!("Unknown");
            }
            self.emit_room(&room, s2c::SPECTATOR_TARGET_STATE, told);
            if let Some(timer) = self.call(&id, |_, cx| cx.timer_snapshot()).flatten() {
                let action = json!({
                    "type": "TIMER_START",
                    "payload": { "totalDuration": timer.total, "timeRemaining": timer.remaining,
                        "showSkip": timer.show_skip },
                    "seq": 0,
                    "timestamp": self.now,
                });
                self.emit_room(&room, s2c::GAME_ACTION, action);
            }
        }
        Ok(())
    }

    // ─── Screens built from events ───────────────────────────────

    /// A member who reloads or reconnects gets the present phase's payload again.
    pub(crate) fn resync(&mut self, id: &str, user: &str, sid: &str) {
        let Some(lobby) = self.lobbies.get(id) else { return };
        if lobby.state == LobbyState::SessionResults
            && let Some(results) = self.session_results.get(id).cloned()
        {
            self.emit_sid(sid, s2c::GAME_SESSION_RESULTS, results);
        }
        self.resend_phase(id, user, sid);
        self.resend_vote(id, user, sid);
    }

    fn resend_phase(&mut self, id: &str, user: &str, sid: &str) {
        let Some(lobby) = self.lobbies.get(id) else { return };
        let life = self.lifecycles.get(id);
        match lobby.state {
            LobbyState::GameSettings => {
                let Some(def) = lobby.game.as_ref().and_then(|g| minigame(&g.minigame)) else { return };
                if def.settings.is_empty() {
                    return;
                }
                let payload = json!({
                    "minigameId": def.id,
                    "displayName": def.display_name,
                    "schema": def.settings,
                    "currentValues": lobby.pending.clone().unwrap_or_else(|| default_settings(def.settings)),
                    "mode": life.and_then(|l| l.settings_mode).unwrap_or("post-vote"),
                });
                self.emit_sid(sid, s2c::GAME_SETTINGS_OPENED, payload);
            }
            LobbyState::Instructions => {
                if let Some(payload) = life.and_then(|l| l.instructions.clone()) {
                    self.emit_sid(sid, s2c::GAME_INSTRUCTIONS, payload);
                }
            }
            LobbyState::Preloading => {
                if life.is_some() {
                    let progress = self.preload_progress(id).0;
                    self.emit_sid(sid, s2c::GAME_PRELOAD_PROGRESS, progress);
                }
            }
            LobbyState::Playing => {
                let spectator = !lobby.players.contains_key(user);
                let target = spectator.then(|| self.spectator_target(id, user)).flatten();
                if let Some(state) =
                    self.call(id, |g, cx| g.reconnection_snapshot(user, spectator, target.as_deref(), cx))
                {
                    self.emit_sid(sid, s2c::GAME_STATE_SNAPSHOT, state);
                }
            }
            LobbyState::RoundResults => {
                if let Some(payload) = life.and_then(|l| l.results.clone()) {
                    self.emit_sid(sid, s2c::GAME_ROUND_RESULTS, payload);
                }
            }
            _ => {}
        }
    }

    pub(crate) fn on_sync_request(&mut self, sid: &str, user: &str, data: &Value) -> Handled {
        let named = string(object(data, "payload")?, "lobbyId")?;
        let Some(id) = self.user_lobby.get(user).filter(|id| *id == named).cloned() else { return Ok(()) };
        if self.lobbies.get(&id).is_some_and(|l| l.state == LobbyState::Playing) {
            self.resend_phase(&id, user, sid);
        }
        Ok(())
    }

    // ─── Countdowns ──────────────────────────────────────────────

    fn start_countdown_timer(&mut self, id: &str, seconds: i64, then: Then) {
        self.action(id, "TIMER_START", json!({ "totalDuration": seconds, "timeRemaining": seconds }));
        let key = self.arm(1000, Timer::Tick(id.to_owned()));
        let countdown = Countdown {
            total: seconds,
            remaining: seconds,
            paused: false,
            done: false,
            key: Some(key),
            then: Some(then),
        };
        let old = self.lifecycles.entry(id.to_owned()).or_default().countdown.replace(countdown);
        self.disarm(old.and_then(|o| o.key));
    }

    pub(crate) fn phase_tick(&mut self, id: &str, key: TimerKey) {
        let Some(t) = self.lifecycles.get_mut(id).and_then(|l| l.countdown.as_mut()) else { return };
        if t.key != Some(key) || t.done {
            return;
        }
        let (paused, mut remaining) = (t.paused, t.remaining);
        if !paused {
            remaining -= 1;
            t.remaining = remaining;
            self.action(id, "TIMER_TICK", json!({ "timeRemaining": remaining.max(0) }));
        }
        if paused || remaining > 0 {
            let next = self.arm(1000, Timer::Tick(id.to_owned()));
            if let Some(t) = self.lifecycles.get_mut(id).and_then(|l| l.countdown.as_mut()) {
                t.key = Some(next);
            }
            return;
        }
        let Some(t) = self.lifecycles.get_mut(id).and_then(|l| l.countdown.as_mut()) else { return };
        t.done = true;
        t.key = None;
        let state = self.lobbies.get(id).map(|l| l.state);
        match t.then.take() {
            Some(Then::Settings(minigame_id)) if state == Some(LobbyState::GameSettings) => {
                self.resolve_and_start(id, &minigame_id);
            }
            Some(Then::Instructions) if state == Some(LobbyState::Instructions) => self.start_preloading(id),
            Some(Then::Countdown) if state == Some(LobbyState::Countdown) => self.start_playing(id),
            _ => {}
        }
    }

    fn clear_lifecycle_timers(&mut self, id: &str) {
        let Some(life) = self.lifecycles.get_mut(id) else { return };
        let preload = life.preload.take();
        let countdown = life.countdown.take().and_then(|c| c.key);
        self.disarm(preload);
        self.disarm(countdown);
    }

    fn drop_lifecycle(&mut self, id: &str) {
        self.clear_lifecycle_timers(id);
        self.lifecycles.remove(id);
    }

    // ─── From a pick to playing ──────────────────────────────────

    /// The named lobby, if the sender hosts it.
    fn hosted_own(
        &mut self,
        sid: &str,
        user: &str,
        data: &Value,
        not_host: &str,
    ) -> Result<Option<String>, schema::Invalid> {
        let of = object(data, "payload")?;
        let named = string(of, "lobbyId")?;
        let Some(id) = self.user_lobby.get(user).filter(|id| *id == named && self.lobbies.contains_key(*id)).cloned()
        else {
            self.fail(sid, "NOT_IN_LOBBY", "You are not in this lobby.");
            return Ok(None);
        };
        if self.lobbies.get(&id).is_none_or(|l| l.host_user_id != user) {
            self.fail(sid, "NOT_HOST", not_host);
            return Ok(None);
        }
        Ok(Some(id))
    }

    /// Whether this server has the game at all.
    fn playable(&self, minigame_id: &str) -> bool {
        minigame(minigame_id).is_some() && (self.factory)(minigame_id, &self.data_dir).is_some()
    }

    pub(crate) fn on_select(&mut self, sid: &str, user: &str, data: &Value) -> Handled {
        let picked = string(object(data, "payload")?, "minigameId")?;
        let Some(id) = self.hosted_own(sid, user, data, "Only the host can start the game.")? else { return Ok(()) };
        let Some(lobby) = self.lobbies.get(&id) else { return Ok(()) };
        if lobby.state != LobbyState::Waiting {
            self.fail(sid, "INVALID_STATE", "Lobby must be in WAITING state.");
            return Ok(());
        }
        let count = lobby.players.len();
        let Some(def) = minigame(picked).filter(|_| self.playable(picked)) else {
            self.fail(sid, "INVALID_GAME", "Unknown minigame.");
            return Ok(());
        };
        if !(def.min_players..=def.max_players).contains(&count) {
            let message =
                format!("This game requires {}–{} players (current: {count}).", def.min_players, def.max_players);
            self.fail(sid, "INSUFFICIENT_PLAYERS", &message);
            return Ok(());
        }
        self.enter_settings(&id, picked, "direct");
        Ok(())
    }

    fn new_game(&mut self, id: &str, minigame_id: &str) {
        let (serial, now) = (self.serial(), self.now);
        let Some(lobby) = self.lobbies.get_mut(id) else { return };
        lobby.game = Some(Game {
            minigame: minigame_id.to_owned(),
            host: None,
            started_at: now,
            serial,
            roster: Vec::new(),
            settings: SettingValues::new(),
            lobby_settings: lobby.settings.clone(),
            prior_games: 0,
        });
    }

    pub(crate) fn enter_settings(&mut self, id: &str, minigame_id: &str, mode: &'static str) {
        let schema = minigame(minigame_id).map_or(&[][..], |d| d.settings);
        self.new_game(id, minigame_id);
        let now = self.now;
        let Some(lobby) = self.lobbies.get_mut(id) else { return };
        // A direct pick goes on with what was set before launch, or the defaults.
        if mode == "direct" {
            lobby.resolved = Some(match (&lobby.pending, schema.is_empty()) {
                (Some(pending), false) => valid_settings(schema, pending),
                _ => default_settings(schema),
            });
            lobby.pending = None;
            self.start_flow(id, minigame_id);
            return;
        }
        if schema.is_empty() {
            lobby.resolved = Some(SettingValues::new());
            self.start_flow(id, minigame_id);
            return;
        }
        let pending = default_settings(schema);
        lobby.pending = Some(pending.clone());
        lobby.state = LobbyState::GameSettings;
        lobby.last_activity = now;
        self.state_changed(id, "GAME_SETTINGS");
        let opened = json!({
            "minigameId": minigame_id,
            "displayName": super::sync::display_name(minigame_id),
            "schema": schema,
            "currentValues": pending,
            "mode": mode,
        });
        self.emit_lobby(id, s2c::GAME_SETTINGS_OPENED, opened);
        self.full_sync(id);
        self.start_countdown_timer(id, SETTINGS_TIMEOUT_SECONDS, Then::Settings(minigame_id.to_owned()));
        self.lifecycles.entry(id.to_owned()).or_default().settings_mode = Some(mode);
    }

    /// The game being set up in this lobby's present state.
    fn editable(&self, id: &str) -> Option<&'static rmhbox_rules::types::Minigame> {
        let lobby = self.lobbies.get(id)?;
        let game = if lobby.state == LobbyState::Waiting {
            lobby.selected.as_ref().map(|s| s.minigame_id.as_str())
        } else {
            lobby.game.as_ref().map(|g| g.minigame.as_str())
        };
        minigame(game?).filter(|d| !d.settings.is_empty())
    }

    fn settable(&mut self, sid: &str, id: &str, message: &str) -> bool {
        let state = self.lobbies.get(id).map(|l| l.state);
        if matches!(state, Some(LobbyState::GameSettings | LobbyState::Waiting)) {
            return true;
        }
        self.fail(sid, "INVALID_PAYLOAD", message);
        false
    }

    fn settings_updated(&mut self, id: &str, values: SettingValues) {
        let told = json!({ "currentValues": values });
        if let Some(lobby) = self.lobbies.get_mut(id) {
            lobby.pending = Some(values);
        }
        self.emit_lobby(id, s2c::GAME_SETTINGS_UPDATED, told);
    }

    pub(crate) fn on_update_game_settings(&mut self, sid: &str, user: &str, data: &Value) -> Handled {
        let of = object(data, "payload")?;
        let sent = object(of.get("settings").ok_or(schema::Invalid("settings"))?, "settings")?;
        let mut updates = SettingValues::new();
        for (key, value) in sent {
            if !(value.is_boolean() || value.is_number() || value.is_string()) {
                return Err(schema::Invalid("settings"));
            }
            let value = serde_json::from_value(value.clone()).map_err(|_| schema::Invalid("settings"))?;
            updates.insert(key.clone(), value);
        }
        let Some(id) = self.hosted_own(sid, user, data, "Only the host can update game settings.")? else {
            return Ok(());
        };
        if !self.settable(sid, &id, "Settings can only be changed in WAITING or GAME_SETTINGS state.") {
            return Ok(());
        }
        let Some(def) = self.editable(&id) else { return Ok(()) };
        let mut merged =
            self.lobbies.get(&id).and_then(|l| l.pending.clone()).unwrap_or_else(|| default_settings(def.settings));
        for setting in def.settings {
            if let Some(value) = updates.get(setting.key) {
                merged.insert(setting.key.to_owned(), valid_setting(setting, Some(value)));
            }
        }
        self.settings_updated(&id, merged);
        Ok(())
    }

    pub(crate) fn on_confirm_settings(&mut self, sid: &str, user: &str, data: &Value) -> Handled {
        let Some(id) = self.hosted_own(sid, user, data, "Only the host can confirm game settings.")? else {
            return Ok(());
        };
        if self.lobbies.get(&id).is_none_or(|l| l.state != LobbyState::GameSettings) {
            self.fail(sid, "INVALID_PAYLOAD", "Not in GAME_SETTINGS state.");
            return Ok(());
        }
        let Some(picked) = self.game_id(&id) else { return Ok(()) };
        self.clear_lifecycle_timers(&id);
        self.resolve_and_start(&id, &picked);
        Ok(())
    }

    pub(crate) fn on_reset_settings(&mut self, sid: &str, user: &str, data: &Value) -> Handled {
        let Some(id) = self.hosted_own(sid, user, data, "Only the host can reset game settings.")? else {
            return Ok(());
        };
        if !self.settable(sid, &id, "Settings can only be reset in WAITING or GAME_SETTINGS state.") {
            return Ok(());
        }
        if let Some(def) = self.editable(&id) {
            self.settings_updated(&id, default_settings(def.settings));
        }
        Ok(())
    }

    fn resolve_and_start(&mut self, id: &str, minigame_id: &str) {
        let schema = minigame(minigame_id).map_or(&[][..], |d| d.settings);
        let Some(lobby) = self.lobbies.get_mut(id) else { return };
        lobby.resolved = Some(match lobby.pending.take() {
            Some(pending) => valid_settings(schema, &pending),
            None => SettingValues::new(),
        });
        self.start_flow(id, minigame_id);
    }

    fn abort_flow(&mut self, id: &str) {
        if let Some(lobby) = self.lobbies.get_mut(id) {
            lobby.game = None;
            lobby.state = LobbyState::Waiting;
        }
        self.drop_lifecycle(id);
    }

    fn start_flow(&mut self, id: &str, minigame_id: &str) {
        let Some(count) = self.lobbies.get(id).map(|l| l.players.len()) else { return };
        let Some(def) = minigame(minigame_id).filter(|_| self.playable(minigame_id)) else {
            let payload =
                json!({ "state": "WAITING", "reason": "INVALID_GAME", "message": "Unknown minigame selected." });
            self.action(id, "STATE_CHANGED", payload);
            self.system_chat(id, "That game is not available — pick another one.");
            self.abort_flow(id);
            return;
        };
        if !(def.min_players..=def.max_players).contains(&count) {
            let payload = json!({ "state": "WAITING", "reason": "INSUFFICIENT_PLAYERS",
                "message": "Not enough players for this game." });
            self.action(id, "STATE_CHANGED", payload);
            let text = if count < def.min_players {
                format!("{} needs at least {} players — the game was cancelled.", def.display_name, def.min_players)
            } else {
                format!("{} allows at most {} players — the game was cancelled.", def.display_name, def.max_players)
            };
            self.system_chat(id, &text);
            self.abort_flow(id);
            return;
        }
        self.new_game(id, minigame_id);
        if let Some(lobby) = self.lobbies.get_mut(id) {
            lobby.round_number = 0;
        }
        let selected = json!({ "game": { "minigameId": minigame_id, "displayName": def.display_name,
            "phase": "instructions", "timeRemaining": null, "publicState": {}, "privateState": {} } });
        self.action(id, "GAME_SELECTED", selected);
        self.start_instructions(id, def);
    }

    fn start_instructions(&mut self, id: &str, def: &'static rmhbox_rules::types::Minigame) {
        let seconds = match def.instruction_seconds {
            0 => DEFAULT_INSTRUCTION_SECONDS,
            n => i64::from(n),
        };
        let now = self.now;
        let Some(lobby) = self.lobbies.get_mut(id) else { return };
        lobby.state = LobbyState::Instructions;
        lobby.last_activity = now;
        let count = lobby.players.len();
        self.state_changed(id, "INSTRUCTIONS");
        let payload = json!({
            "minigameId": def.id,
            "title": def.display_name,
            "description": def.description,
            "rules": [],
            "tips": [],
            "controls": [],
            "durationSeconds": seconds,
            "estimatedGameDuration": def.estimated_seconds,
            "playerCount": { "min": def.min_players, "max": def.max_players, "current": count },
            "teams": def.supports_teams,
        });
        self.emit_lobby(id, s2c::GAME_INSTRUCTIONS, payload.clone());
        self.full_sync(id);
        self.drop_lifecycle(id);
        self.start_countdown_timer(id, seconds, Then::Instructions);
        self.lifecycles.entry(id.to_owned()).or_default().instructions = Some(payload);
    }

    fn start_preloading(&mut self, id: &str) {
        let now = self.now;
        let Some(def) = self.game_id(id).and_then(|g| minigame(&g)) else { return };
        let Some(lobby) = self.lobbies.get_mut(id) else { return };
        lobby.state = LobbyState::Preloading;
        lobby.last_activity = now;
        self.state_changed(id, "PRELOADING");
        let manifest = json!({ "manifest": {
            "images": def.preload_images,
            "sounds": def.preload_sounds,
            "data": def.preload_data,
            "estimatedSizeBytes": def.preload_bytes,
        } });
        self.emit_lobby(id, s2c::GAME_PRELOAD_START, manifest);
        self.full_sync(id);
        let key = self.arm(PRELOAD_TIMEOUT_MS, Timer::Preload(id.to_owned()));
        let life = self.lifecycles.entry(id.to_owned()).or_default();
        life.ready.clear();
        let old = life.preload.replace(key);
        self.disarm(old);
    }

    pub(crate) fn preload_timed_out(&mut self, id: &str) {
        if self.lobbies.get(id).is_none_or(|l| l.state != LobbyState::Preloading) {
            return;
        }
        self.system_chat(id, "Preloading timed out — starting game.");
        self.start_countdown(id);
    }

    /// The progress, and whether every connected player is ready.
    fn preload_progress(&self, id: &str) -> (Value, bool) {
        let mut players = Vec::new();
        let (mut waiting, mut all) = (0, true);
        if let Some(lobby) = self.lobbies.get(id) {
            for p in lobby.players.values() {
                let ready = self.lifecycles.get(id).is_some_and(|l| l.ready.contains(&p.user_id));
                players.push(json!({ "userId": p.user_id, "userName": p.user_name, "ready": ready,
                    "connected": p.is_connected }));
                if p.is_connected {
                    waiting += 1;
                    all &= ready;
                }
            }
        }
        let all = all && waiting > 0;
        (json!({ "players": players, "allReady": all }), all)
    }

    fn maybe_advance_preload(&mut self, id: &str) {
        if self.lobbies.get(id).is_none_or(|l| l.state != LobbyState::Preloading) || !self.lifecycles.contains_key(id) {
            return;
        }
        let (progress, all) = self.preload_progress(id);
        self.emit_lobby(id, s2c::GAME_PRELOAD_PROGRESS, progress);
        if all {
            self.clear_lifecycle_timers(id);
            self.start_countdown(id);
        }
    }

    pub(crate) fn on_ready_to_render(&mut self, _sid: &str, user: &str, data: &Value) -> Handled {
        let named = string(object(data, "payload")?, "lobbyId")?;
        let Some(id) = self.user_lobby.get(user).filter(|id| *id == named).cloned() else { return Ok(()) };
        if self.lobbies.get(&id).is_none_or(|l| l.state != LobbyState::Preloading) {
            return Ok(());
        }
        let Some(life) = self.lifecycles.get_mut(&id) else { return Ok(()) };
        life.ready.insert(user.to_owned());
        self.maybe_advance_preload(&id);
        Ok(())
    }

    fn start_countdown(&mut self, id: &str) {
        let now = self.now;
        let Some(lobby) = self.lobbies.get_mut(id) else { return };
        lobby.state = LobbyState::Countdown;
        lobby.last_activity = now;
        self.state_changed(id, "COUNTDOWN");
        self.emit_lobby(id, s2c::GAME_COUNTDOWN, json!({ "seconds": COUNTDOWN_SECONDS }));
        self.full_sync(id);
        self.start_countdown_timer(id, COUNTDOWN_SECONDS, Then::Countdown);
    }

    fn start_playing(&mut self, id: &str) {
        let Some(picked) = self.game_id(id) else { return };
        self.clear_lifecycle_timers(id);
        // Players can leave during instructions, preloading or the countdown.
        if let Some(def) = minigame(&picked)
            && self.lobbies.get(id).is_some_and(|l| l.players.len() < def.min_players)
        {
            self.cancel_for_player_count(id, def.display_name, def.min_players);
            return;
        }
        let factory = self.factory;
        let built = catch_unwind(AssertUnwindSafe(|| factory(&picked, &self.data_dir)));
        let Ok(Some(game)) = built else {
            if built.is_err() {
                self.game_error(id);
                return;
            }
            if let Some(lobby) = self.lobbies.get_mut(id) {
                lobby.pending = None;
            }
            self.system_chat(id, "That game is not available — pick another one.");
            self.return_to_waiting(id);
            return;
        };
        let now = self.now;
        let seed = i32::from_le_bytes(super::random_bytes());
        let Some(lobby) = self.lobbies.get_mut(id) else { return };
        lobby.state = LobbyState::Playing;
        lobby.last_activity = now;
        lobby.round_number += 1;
        self.state_changed(id, "PLAYING");
        self.emit_lobby(id, s2c::GAME_STARTED, json!({ "minigameId": picked }));
        self.full_sync(id);

        let serial = self.serial();
        let Some(lobby) = self.lobbies.get_mut(id) else { return };
        let roster = lobby
            .players
            .values()
            .map(|p| {
                let member = Member {
                    user_id: p.user_id.clone(),
                    user_name: p.user_name.clone(),
                    avatar_url: p.avatar_url.clone(),
                    is_connected: p.is_connected,
                };
                (member, p.seat)
            })
            .collect();
        lobby.game = Some(Game {
            minigame: picked.clone(),
            host: Some(Host::new(game, seed, now)),
            started_at: now,
            serial,
            roster,
            settings: lobby.resolved.clone().unwrap_or_default(),
            lobby_settings: lobby.settings.clone(),
            prior_games: lobby.history.iter().filter(|m| m.minigame_id == picked).count() as u32,
        });
        let Some(env) = self.env(id) else { return };
        let Some(host) = self.lobbies.get_mut(id).and_then(|l| l.game.as_mut()).and_then(|g| g.host.as_mut()) else {
            return;
        };
        let Ok(out) = catch_unwind(AssertUnwindSafe(|| host.start(&env))) else {
            log::error("game_start_error", json!({ "lobbyId": id, "minigameId": picked }));
            self.game_error(id);
            return;
        };
        self.apply(id, serial, out);
        if !self.current(id, serial) {
            return;
        }
        // Who is mid-disconnect counts against the floor as they would a second later.
        self.check_player_floor(id);
        // So that the page has the whole state before the game's screen is there to listen.
        self.drive(id, Fault::End, |g, cx| g.broadcast_initial_state(cx));

        let spectators: Vec<String> =
            self.lobbies.get(id).map(|l| l.spectators.keys().cloned().collect()).unwrap_or_default();
        let mode = self.call(id, |g, _| g.spectator_mode());
        for spectator in spectators {
            let mut target = self.spectator_target(id, &spectator);
            let room = member_room(id, &spectator);
            if mode == Some(SpectatorMode::CompetitiveIndividual) {
                let seated = |t: &String| self.lobbies.get(id).is_some_and(|l| l.players.contains_key(t));
                if !target.as_ref().is_some_and(seated) {
                    target = self.default_target(id);
                    if let Some(target) = &target {
                        self.follow(id, &spectator, target);
                    }
                }
                let told = self.target_state(id, target.as_deref());
                self.emit_room(&room, s2c::SPECTATOR_TARGET_STATE, told);
            }
            if let Some(state) = self.spectator_snapshot(id, target.as_deref()) {
                self.emit_room(&room, s2c::GAME_STATE_SNAPSHOT, state);
            }
        }
    }

    // ─── The end of a game ───────────────────────────────────────

    fn complete_game(&mut self, id: &str, serial: u64) {
        // Only a playing lobby can complete: a late end must not count twice.
        if !self.current(id, serial) || self.lobbies.get(id).is_none_or(|l| l.state != LobbyState::Playing) {
            return;
        }
        let Some((results, _, mut out)) = self.call_raw(id, |g, cx| g.results(cx)) else {
            self.game_error(id);
            return;
        };
        out.retain(|o| *o != Out::Finish);
        self.apply(id, serial, out);
        self.finish_round(id, results);
    }

    fn finish_round(&mut self, id: &str, results: Results) {
        self.cancel_disconnect_grace(id);
        self.call_raw(id, |_, cx| cx.cleanup());
        let now = self.now;
        let Some(lobby) = self.lobbies.get_mut(id) else { return };
        for ranking in &results.rankings {
            if let Some(player) = lobby.players.get_mut(&ranking.user_id) {
                player.round_score = ranking.score;
                player.score += ranking.score;
            }
        }
        lobby.state = LobbyState::RoundResults;
        lobby.last_activity = now;
        let Some(game) = &lobby.game else { return };
        let (picked, started) = (game.minigame.clone(), game.started_at);
        let round = lobby.round_number;
        lobby.history.push(Match {
            minigame_id: picked.clone(),
            round_number: round,
            started_at: started,
            ended_at: now,
            standings: results
                .rankings
                .iter()
                .map(|r: &Ranking| Entry {
                    user_id: r.user_id.clone(),
                    user_name: r.user_name.clone(),
                    score: r.score,
                    rank: f64::from(r.rank),
                })
                .collect(),
        });
        let mut order: Vec<_> = lobby.players.values().collect();
        order.sort_by(|a, b| b.score.total_cmp(&a.score));
        let standings: Vec<Value> = order
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let wins = lobby
                    .history
                    .iter()
                    .filter(|m| m.standings.first().is_some_and(|s| s.user_id == p.user_id))
                    .count();
                json!({ "userId": p.user_id, "userName": p.user_name, "totalScore": number(p.score), "wins": wins,
                    "rank": i + 1 })
            })
            .collect();
        let names = lobby.players.values().map(|p| (p.user_id.clone(), p.user_name.clone())).collect();
        let shown = json!({
            "minigameId": picked,
            "rankings": results.rankings,
            "awards": results.awards,
            "roundNumber": round,
            "sessionStandings": standings,
        });
        self.state_changed(id, "ROUND_RESULTS");
        self.emit_lobby(id, s2c::GAME_ROUND_RESULTS, shown.clone());
        let game_log = results.game_specific_data.get("gameLog").filter(|v| !v.is_null()).cloned();
        self.job(Job::Persist(Box::new(MatchRecord {
            lobby_id: id.to_owned(),
            minigame_id: picked,
            duration: results.duration,
            rankings: results.rankings,
            names,
            game_log,
        })));
        self.full_sync(id);
        // No end to it: the host moves on.
        self.action(id, "TIMER_START", json!({ "totalDuration": -1, "timeRemaining": -1, "showSkip": true }));
        let endless = Countdown { total: -1, remaining: -1, paused: false, done: false, key: None, then: None };
        let life = self.lifecycles.entry(id.to_owned()).or_default();
        life.results = Some(shown);
        let old = life.countdown.replace(endless);
        self.disarm(old.and_then(|o| o.key));
    }

    pub(crate) fn game_error(&mut self, id: &str) {
        if !self.lobbies.contains_key(id) {
            return;
        }
        log::error("game_error", json!({ "lobbyId": id }));
        self.call_raw(id, |_, cx| cx.cleanup());
        let now = self.now;
        if let Some(lobby) = self.lobbies.get_mut(id) {
            lobby.game = None;
            lobby.state = LobbyState::Waiting;
            lobby.last_activity = now;
        }
        let payload = json!({ "state": "WAITING", "reason": "GAME_ERROR",
            "message": "The game encountered an error and was ended. Sorry about that!" });
        self.action(id, "STATE_CHANGED", payload);
        self.system_chat(id, "The game encountered an error and was ended.");
        self.full_sync(id);
        self.drop_lifecycle(id);
        self.cancel_disconnect_grace(id);
        self.spectator_targets.remove(id);
    }

    fn return_to_waiting(&mut self, id: &str) {
        let now = self.now;
        let Some(lobby) = self.lobbies.get_mut(id) else { return };
        // The same game picked again, for the host to repeat.
        lobby.selected = lobby
            .game
            .take()
            .and_then(|g| minigame(&g.minigame))
            .map(|d| SelectedGame { minigame_id: d.id.to_owned(), display_name: d.display_name.to_owned() });
        lobby.state = LobbyState::Waiting;
        lobby.last_activity = now;
        let host = lobby.host_user_id.clone();
        for player in lobby.players.values_mut() {
            player.is_ready = player.user_id == host;
            player.round_score = 0.0;
        }
        self.promote_all(id);
        self.state_changed(id, "WAITING");
        self.full_sync(id);
        self.drop_lifecycle(id);
        self.cancel_disconnect_grace(id);
        self.spectator_targets.remove(id);
    }

    // ─── The host's controls ─────────────────────────────────────

    pub(crate) fn on_force_skip(&mut self, sid: &str, user: &str, data: &Value) -> Handled {
        let of = object(data, "payload")?;
        let from = schema::opt_string(of, "fromState")?;
        if from.is_some_and(|f| schema::chars(f) > 32) {
            return Err(schema::Invalid("fromState"));
        }
        let Some(id) = self.hosted_own(sid, user, data, "Only the host can force-skip.")? else { return Ok(()) };
        let Some(state) = self.lobbies.get(&id).map(|l| l.state) else { return Ok(()) };
        // A double tap must not skip two phases.
        if from.is_some_and(|f| !f.is_empty() && json!(state).as_str() != Some(f)) {
            return Ok(());
        }
        match state {
            LobbyState::Voting => self.resolve_vote(&id),
            LobbyState::GameSettings => {
                let Some(picked) = self.game_id(&id) else { return Ok(()) };
                self.clear_lifecycle_timers(&id);
                self.system_chat(&id, "Host skipped game settings.");
                self.resolve_and_start(&id, &picked);
            }
            LobbyState::Instructions => {
                self.clear_lifecycle_timers(&id);
                self.system_chat(&id, "Host skipped instructions.");
                self.start_preloading(&id);
            }
            LobbyState::Preloading => {
                self.clear_lifecycle_timers(&id);
                self.system_chat(&id, "Host skipped preloading.");
                self.start_countdown(&id);
            }
            LobbyState::Countdown => {
                self.clear_lifecycle_timers(&id);
                self.system_chat(&id, "Host skipped countdown.");
                self.start_playing(&id);
            }
            LobbyState::RoundResults => {
                self.clear_lifecycle_timers(&id);
                self.return_to_waiting(&id);
            }
            LobbyState::Playing => self.drive(&id, Fault::End, |g, cx| g.host_skip(cx)),
            _ => {}
        }
        Ok(())
    }

    pub(crate) fn on_force_end(&mut self, sid: &str, user: &str, data: &Value) -> Handled {
        let Some(id) = self.hosted_own(sid, user, data, "Only the host can force-end.")? else { return Ok(()) };
        let Some(state) = self.lobbies.get(&id).map(|l| l.state) else { return Ok(()) };
        match state {
            LobbyState::GameSettings | LobbyState::Instructions | LobbyState::Preloading | LobbyState::Countdown => {
                self.clear_lifecycle_timers(&id);
                self.system_chat(&id, "Host cancelled the game.");
                self.return_to_waiting(&id);
            }
            LobbyState::Playing => {
                self.clear_lifecycle_timers(&id);
                self.call_raw(&id, |_, cx| cx.cleanup());
                self.system_chat(&id, "Host force-ended the game.");
                self.return_to_waiting(&id);
            }
            LobbyState::RoundResults => {
                self.clear_lifecycle_timers(&id);
                self.return_to_waiting(&id);
            }
            _ => {}
        }
        Ok(())
    }

    fn paused(&self, id: &str) -> bool {
        self.lobbies.get(id).and_then(|l| l.game.as_ref()).and_then(|g| g.host.as_ref()).is_some_and(Host::paused)
    }

    pub(crate) fn on_pause(&mut self, sid: &str, user: &str, data: &Value) -> Handled {
        let Some(id) = self.hosted_own(sid, user, data, "Only the host can pause/resume.")? else { return Ok(()) };
        match self.lobbies.get(&id).map(|l| l.state) {
            Some(LobbyState::Instructions | LobbyState::Countdown | LobbyState::RoundResults) => {
                let Some(t) = self.lifecycles.get_mut(&id).and_then(|l| l.countdown.as_mut()) else { return Ok(()) };
                if t.done {
                    return Ok(());
                }
                t.paused = !t.paused;
                let kind = if t.paused { "TIMER_PAUSED" } else { "TIMER_RESUMED" };
                let left = if t.total == -1 { -1 } else { t.remaining.max(0) };
                self.action(&id, kind, json!({ "timeRemaining": left }));
            }
            Some(LobbyState::Playing) => {
                let paused = self.paused(&id);
                let Some(env) = self.env(&id) else { return Ok(()) };
                let now = self.now;
                let Some(game) = self.lobbies.get_mut(&id).and_then(|l| l.game.as_mut()) else { return Ok(()) };
                let serial = game.serial;
                let Some(host) = game.host.as_mut() else { return Ok(()) };
                host.now = now;
                let out = catch_unwind(AssertUnwindSafe(|| if paused { host.resume(&env) } else { host.pause(&env) }));
                match out {
                    Ok(out) => self.apply(&id, serial, out),
                    Err(_) => self.game_error(&id),
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub(crate) fn on_input(&mut self, _sid: &str, user: &str, data: &Value) -> Handled {
        let of = object(data, "payload")?;
        let (named, action) = (string(of, "lobbyId")?, string(of, "action")?);
        if !(1..=128).contains(&schema::chars(action)) {
            return Err(schema::Invalid("action"));
        }
        let Some(id) = self.user_lobby.get(user).filter(|id| *id == named).cloned() else { return Ok(()) };
        let Some(lobby) = self.lobbies.get(&id) else { return Ok(()) };
        // Paused means paused.
        if lobby.state != LobbyState::Playing || self.paused(&id) {
            return Ok(());
        }
        let data = of.get("data").cloned().unwrap_or(Value::Null);
        // Only an audience vote passes from a spectator.
        if !lobby.players.contains_key(user) {
            if action == "AUDIENCE_VOTE" && lobby.spectators.contains_key(user) {
                self.drive(&id, Fault::Log, |g, cx| g.audience_vote(user, &data, cx));
            }
            return Ok(());
        }
        self.drive(&id, Fault::Log, |g, cx| g.input(user, action, &data, cx));
        Ok(())
    }
}
