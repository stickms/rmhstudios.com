//! `server/rmhbox/minigames/base-minigame.ts`: what every minigame stands on.
//!
//! The TypeScript's closures on timers are [`Tag`]s here: a game asks to be woken with one and reads it in
//! [`Minigame::timer`]. What a handler sends it leaves in [`Cx`]; [`Host`] owns the game, its timers and its clock.

use rmhbox_rules::rng::Rng;
use rmhbox_rules::types::{Award, LobbySettings, Ranking, SettingValues, SpectatorMode, TimerSnapshot};
use serde::Serialize;
use serde_json::{Value, json};

/// A seat, as the game sees it. In the order the players joined, which is the order of the TypeScript's `Map`.
#[derive(Clone, Debug, PartialEq)]
pub struct Member {
    pub user_id: String,
    pub user_name: String,
    pub avatar_url: Option<String>,
    pub is_connected: bool,
}

/// What a game knows of its lobby. The coordinator writes it anew before every call, so it is the lobby as it is now.
#[derive(Clone, Debug)]
pub struct Env {
    pub lobby_id: String,
    pub players: Vec<Member>,
    pub host_id: String,
    pub game_settings: SettingValues,
    pub lobby_settings: LobbySettings,
    /// Games of this minigame the lobby has finished in this session.
    pub prior_games: u32,
}

impl Env {
    pub fn player(&self, user_id: &str) -> Option<&Member> {
        self.players.iter().find(|p| p.user_id == user_id)
    }
    pub fn name(&self, user_id: &str) -> &str {
        self.player(user_id).map_or("Unknown", |p| &p.user_name)
    }
}

/// Why a game is woken: a name of its own, and what it captured when it asked (a round, a player).
#[derive(Clone, Debug, PartialEq)]
pub struct Tag {
    pub kind: &'static str,
    pub n: i64,
    pub who: String,
}

impl Tag {
    pub fn new(kind: &'static str) -> Self {
        Self { kind, n: 0, who: String::new() }
    }
    pub fn n(kind: &'static str, n: i64) -> Self {
        Self { kind, n, who: String::new() }
    }
    pub fn who(kind: &'static str, who: impl Into<String>) -> Self {
        Self { kind, n: 0, who: who.into() }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimerId(u64);

#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Players and spectators.
    Lobby,
    Players,
    Spectators,
    Player(String),
    /// The spectators who follow this player.
    Followers(String),
}

/// What a game must have from outside before it goes on. The answer comes to [`Minigame::answered`].
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// A community pack's prompts by its share code (`pack-loader.ts`): a list of strings, or null.
    Pack { code: String, game: &'static str, checked: bool },
    /// Whether a moderator has timed this member out of messages (`restrictions.ts`): a bool; a failed read is false.
    Restricted { user_id: String },
    /// A GET of an address the game has built itself: `{ "status": n, "text": "…" }`, or null.
    Fetch { url: String },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    Send {
        to: To,
        event: String,
        data: Value,
    },
    /// Sent to the lobby with its next sequence number (`LobbyManager.broadcastAction`).
    Action {
        kind: &'static str,
        payload: Value,
    },
    Request {
        tag: Tag,
        request: Request,
    },
    /// The game is over: the host then asks for [`Minigame::results`].
    Finish,
}

/// `MinigameResults`.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Results {
    pub rankings: Vec<Ranking>,
    pub awards: Vec<Award>,
    pub game_specific_data: Value,
    pub duration: f64,
}

struct Timer {
    id: u64,
    /// Among those due at once. A tracked timeout that is resumed goes to the back, as its new `setTimeout` does.
    order: u64,
    due: u64,
    /// Some for an interval, which pausing does not stop.
    every: Option<u64>,
    /// What is left, while the game is paused.
    left: Option<u64>,
    tag: Tag,
}

const PHASE: &str = "$phase";

struct Core {
    timers: Vec<Timer>,
    next: u64,
    out: Vec<Out>,
    rng: Rng,
    paused: bool,
    phase: Option<u64>,
    remaining: i64,
    total: i64,
    show_skip: bool,
    running: bool,
}

/// A minigame's hands.
pub struct Cx<'a> {
    pub env: &'a Env,
    /// `Date.now()`.
    pub now: u64,
    core: &'a mut Core,
}

impl Cx<'_> {
    /// `this.getSetting(key, fallback)`.
    pub fn setting_num(&self, key: &str, fallback: i64) -> i64 {
        self.env.game_settings.get(key).and_then(|v| v.as_num()).map_or(fallback, |n| n as i64)
    }
    pub fn setting_bool(&self, key: &str, fallback: bool) -> bool {
        self.env.game_settings.get(key).and_then(|v| v.as_bool()).unwrap_or(fallback)
    }
    pub fn setting_str(&self, key: &str, fallback: &str) -> String {
        self.env.game_settings.get(key).and_then(|v| v.as_str()).unwrap_or(fallback).to_owned()
    }

    /// `Math.random()`.
    pub fn random(&mut self) -> f64 {
        self.core.rng.next_f64()
    }
    pub fn rng(&mut self) -> &mut Rng {
        &mut self.core.rng
    }

    fn add(&mut self, ms: u64, every: Option<u64>, tag: Tag) -> TimerId {
        self.core.next += 1;
        let id = self.core.next;
        let left = (self.core.paused && every.is_none()).then_some(ms);
        self.core.timers.push(Timer { id, order: id, due: self.now + ms, every, left, tag });
        TimerId(id)
    }

    /// The tracked `this.setTimeout`: waits while the host has paused.
    pub fn after(&mut self, ms: u64, tag: Tag) -> TimerId {
        self.add(ms, None, tag)
    }
    /// The tracked `this.setInterval`: goes on while paused.
    pub fn every(&mut self, ms: u64, tag: Tag) -> TimerId {
        self.add(ms.max(1), Some(ms.max(1)), tag)
    }
    /// `clearTrackedTimeout`, and `clearInterval`.
    pub fn cancel(&mut self, id: TimerId) {
        self.core.timers.retain(|t| t.id != id.0);
    }

    pub fn emit(&mut self, to: To, event: &str, data: impl Serialize) {
        let data = serde_json::to_value(data).unwrap_or(Value::Null);
        self.core.out.push(Out::Send { to, event: event.to_owned(), data });
    }
    /// `broadcastGameAction`: `rmhbox:game:action` to the lobby, without a number.
    pub fn game_action(&mut self, data: impl Serialize) {
        self.emit(To::Lobby, rmhbox_rules::s2c::GAME_ACTION, data);
    }
    /// `sendToPlayer(userId, 'rmhbox:game:action', data)`.
    pub fn player_action(&mut self, user_id: &str, data: impl Serialize) {
        self.emit(To::Player(user_id.to_owned()), rmhbox_rules::s2c::GAME_ACTION, data);
    }
    /// `context.broadcastAction`: numbered, `{ type, payload }`.
    pub fn broadcast_action(&mut self, kind: &'static str, payload: impl Serialize) {
        let payload = serde_json::to_value(payload).unwrap_or(Value::Null);
        self.core.out.push(Out::Action { kind, payload });
    }
    /// `broadcastRound`: the footer's round counter.
    pub fn round(&mut self, current: i64, total: i64) {
        self.broadcast_action("MINIGAME_ROUND", json!({ "current": current, "total": total }));
    }

    pub fn request(&mut self, tag: Tag, request: Request) {
        self.core.out.push(Out::Request { tag, request });
    }

    /// `this.cleanup(); this.context.onComplete(...)`.
    pub fn finish(&mut self) {
        self.cleanup();
        self.core.out.push(Out::Finish);
    }

    /// `isRunning`: set by [`Host::start`], cleared by cleanup.
    pub fn running(&self) -> bool {
        self.core.running
    }

    pub fn cleanup(&mut self) {
        self.clear_phase_timer();
        self.core.running = false;
        self.core.timers.clear();
    }

    // ─── The phase timer ─────────────────────────────────────────

    pub fn start_phase_timer(&mut self, seconds: i64) {
        self.clear_phase_timer();
        self.core.remaining = seconds;
        self.core.total = seconds;
        self.broadcast_action("TIMER_START", json!({ "totalDuration": seconds, "timeRemaining": seconds }));
        self.restate_pause();
        self.core.phase = Some(self.every(1000, Tag::new(PHASE)).0);
    }

    pub fn start_infinite_phase_timer(&mut self, show_skip: bool) {
        self.clear_phase_timer();
        self.core.remaining = -1;
        self.core.total = -1;
        self.core.show_skip = show_skip;
        self.broadcast_action(
            "TIMER_START",
            json!({ "totalDuration": -1, "timeRemaining": -1, "showSkip": show_skip }),
        );
        self.restate_pause();
    }

    pub fn clear_phase_timer(&mut self) {
        if let Some(id) = self.core.phase.take() {
            self.cancel(TimerId(id));
        }
        self.core.remaining = 0;
        self.core.total = 0;
        self.core.show_skip = false;
    }

    fn shown(&self) -> i64 {
        if self.core.remaining == -1 { -1 } else { self.core.remaining.max(0) }
    }

    fn restate_pause(&mut self) {
        if self.core.paused {
            let shown = self.shown();
            self.broadcast_action("TIMER_PAUSED", json!({ "timeRemaining": shown }));
        }
    }

    pub fn paused(&self) -> bool {
        self.core.paused
    }

    /// In the infinite phase with the host's "Next".
    pub fn skippable(&self) -> bool {
        self.core.remaining == -1 && self.core.show_skip
    }

    pub fn timer_snapshot(&self) -> Option<TimerSnapshot> {
        let core = &self.core;
        if core.phase.is_none() && core.remaining == 0 {
            return None;
        }
        let infinite = core.remaining == -1;
        Some(TimerSnapshot {
            total: if infinite { -1 } else { core.total },
            remaining: if infinite { -1 } else { core.remaining.max(0) },
            paused: core.paused,
            infinite,
            show_skip: infinite && core.show_skip,
        })
    }
}

/// `BaseMinigame`. A method the TypeScript class does not override keeps its default.
pub trait Minigame: Send {
    fn start(&mut self, cx: &mut Cx);
    /// `handleInput`. `data` is what the client sent, unchecked: hold it to the same schema.
    fn input(&mut self, user_id: &str, action: &str, data: &Value, cx: &mut Cx);
    /// A [`Tag`] that was asked for is due.
    fn timer(&mut self, tag: Tag, cx: &mut Cx);
    fn answered(&mut self, _tag: Tag, _answer: Value, _cx: &mut Cx) {}

    fn state_for_player(&self, user_id: &str, cx: &Cx) -> Value;
    fn state_for_spectator(&self, cx: &Cx) -> Value;
    fn results(&mut self, cx: &mut Cx) -> Results;
    fn spectator_mode(&self) -> SpectatorMode;

    fn state_for_spectator_viewing(&self, target: &str, cx: &Cx) -> Value {
        self.state_for_player(target, cx)
    }
    fn viewable_players(&self, cx: &Cx) -> Vec<(String, String)> {
        cx.env.players.iter().map(|p| (p.user_id.clone(), p.user_name.clone())).collect()
    }
    /// `buildReconnectionSnapshot`: override only where the TypeScript does.
    fn reconnection_snapshot(&self, user_id: &str, spectator: bool, target: Option<&str>, cx: &Cx) -> Value {
        if !spectator {
            return self.state_for_player(user_id, cx);
        }
        match target {
            Some(target) if self.spectator_mode() == SpectatorMode::CompetitiveIndividual => {
                self.state_for_spectator_viewing(target, cx)
            }
            _ => self.state_for_spectator(cx),
        }
    }
    /// `broadcastInitialState`.
    fn broadcast_initial_state(&mut self, cx: &mut Cx) {
        let players: Vec<String> = cx.env.players.iter().map(|p| p.user_id.clone()).collect();
        for user_id in players {
            let state = self.state_for_player(&user_id, cx);
            cx.emit(To::Player(user_id), rmhbox_rules::s2c::GAME_STATE_SNAPSHOT, state);
        }
    }

    fn player_join(&mut self, _user_id: &str, _cx: &mut Cx) {}
    fn player_disconnect(&mut self, _user_id: &str, _cx: &mut Cx) {}
    fn player_reconnect(&mut self, _user_id: &str, _cx: &mut Cx) {}
    fn audience_vote(&mut self, _user_id: &str, _data: &Value, _cx: &mut Cx) {}
    /// What a handler that overrides `pausePhaseTimer` or `resumePhaseTimer` does of its own, before the word goes out.
    fn pause_changed(&mut self, _paused: bool, _cx: &mut Cx) {}

    /// `handleHostSkip`.
    fn host_skip(&mut self, cx: &mut Cx) {
        if cx.skippable() {
            self.force_end("host_skip", cx);
        }
    }
    /// `forceEnd`.
    fn force_end(&mut self, _reason: &str, cx: &mut Cx) {
        cx.finish();
    }
}

/// A game with its timers: what the coordinator and the tests drive. Every call returns what is to be sent, in order.
pub struct Host {
    pub game: Box<dyn Minigame>,
    core: Core,
    pub now: u64,
}

impl Host {
    pub fn new(game: Box<dyn Minigame>, seed: i32, now: u64) -> Self {
        let core = Core {
            timers: Vec::new(),
            next: 0,
            out: Vec::new(),
            rng: Rng(seed),
            paused: false,
            phase: None,
            remaining: 0,
            total: 0,
            show_skip: false,
            running: false,
        };
        Self { game, core, now }
    }

    /// Calls into the game at the present time.
    pub fn with<T>(&mut self, env: &Env, call: impl FnOnce(&mut dyn Minigame, &mut Cx) -> T) -> (T, Vec<Out>) {
        let mut cx = Cx { env, now: self.now, core: &mut self.core };
        let result = call(self.game.as_mut(), &mut cx);
        (result, std::mem::take(&mut self.core.out))
    }

    pub fn start(&mut self, env: &Env) -> Vec<Out> {
        self.core.running = true;
        self.with(env, |game, cx| game.start(cx)).1
    }

    pub fn snapshot(&mut self, env: &Env) -> Option<TimerSnapshot> {
        self.with(env, |_, cx| cx.timer_snapshot()).0
    }

    pub fn paused(&self) -> bool {
        self.core.paused
    }

    /// When the next timer is due.
    pub fn next_due(&self) -> Option<u64> {
        self.core.timers.iter().filter(|t| t.left.is_none()).map(|t| t.due).min()
    }

    /// Runs the one timer that is due first, if it is due by `until`; false if none was.
    pub fn step(&mut self, env: &Env, until: u64, out: &mut Vec<Out>) -> bool {
        let due = self.core.timers.iter().enumerate().filter(|(_, t)| t.left.is_none() && t.due <= until);
        let Some((at, _)) = due.min_by_key(|(_, t)| (t.due, t.order)) else {
            return false;
        };
        let timer = &mut self.core.timers[at];
        self.now = timer.due.max(self.now);
        let tag = timer.tag.clone();
        match timer.every {
            Some(every) => timer.due += every,
            None => {
                self.core.timers.remove(at);
            }
        }
        if tag.kind == PHASE {
            if !self.core.paused {
                self.core.remaining -= 1;
                if self.core.remaining >= 0 {
                    let payload = json!({ "timeRemaining": self.core.remaining });
                    out.push(Out::Action { kind: "TIMER_TICK", payload });
                }
            }
        } else {
            out.extend(self.with(env, |game, cx| game.timer(tag, cx)).1);
        }
        true
    }

    /// Runs every timer due up to `until`.
    pub fn advance(&mut self, env: &Env, until: u64) -> Vec<Out> {
        let mut out = Vec::new();
        // A game that asks to be woken at once, for ever, must not hold the server.
        for _ in 0..10_000 {
            if !self.step(env, until, &mut out) {
                break;
            }
        }
        self.now = self.now.max(until);
        out
    }

    /// `pausePhaseTimer`.
    pub fn pause(&mut self, env: &Env) -> Vec<Out> {
        if self.core.paused {
            return Vec::new();
        }
        self.core.paused = true;
        let now = self.now;
        for timer in self.core.timers.iter_mut().filter(|t| t.every.is_none() && t.left.is_none()) {
            timer.left = Some(timer.due.saturating_sub(now));
        }
        self.with(env, |game, cx| {
            game.pause_changed(true, cx);
            let shown = cx.shown();
            cx.broadcast_action("TIMER_PAUSED", json!({ "timeRemaining": shown }));
        })
        .1
    }

    /// `resumePhaseTimer`.
    pub fn resume(&mut self, env: &Env) -> Vec<Out> {
        if !self.core.paused {
            return Vec::new();
        }
        self.core.paused = false;
        for timer in &mut self.core.timers {
            if let Some(left) = timer.left.take() {
                timer.due = self.now + left;
                self.core.next += 1;
                timer.order = self.core.next;
            }
        }
        self.with(env, |game, cx| {
            game.pause_changed(false, cx);
            let shown = cx.shown();
            cx.broadcast_action("TIMER_RESUMED", json!({ "timeRemaining": shown }));
        })
        .1
    }
}
