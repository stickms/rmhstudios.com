//! All of RMHbox's platform state and what happens to it: `lobby-manager.ts`, `game-coordinator.ts`,
//! `vote-manager.ts`, `chat.ts`, `reconnection.ts`, `state-sync.ts` and `presence-grace.ts`.
//!
//! It has no socket, clock or database. The server calls [`Hub::connect`], [`Hub::event`], [`Hub::disconnect`] and
//! [`Hub::advance`], then carries out what [`Hub::take`] hands back: messages to sockets and jobs whose answers come
//! back through [`Hub::answered`] and its like. A test does the same with no server at all.

mod coordinator;
mod lobby;
mod sync;
mod vote;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use rmhbox_rules::rng::Rng;
use rmhbox_rules::types::{ChatMessage, LobbySettings, LobbyState, SelectedGame, SettingValues};
use rmhbox_rules::{c2s, s2c};
use serde_json::{Value, json};

use crate::config::Config;
use crate::game::{Host, Member, Minigame, Tag};
use crate::limit::{self, Limiter};
use crate::log;
use crate::store::StoredLobby;

pub use lobby::{Entry, Match, Player, Spectator};
pub use sync::number;

pub type Sid = String;

/// Who a socket has proved to be.
#[derive(Clone, Debug, Default)]
pub struct Identity {
    pub user_id: String,
    pub user_name: String,
    pub avatar_url: Option<String>,
    /// Verified by Discord; only for an Activity socket.
    pub discord_id: Option<String>,
    /// The Activity instance the handshake claimed (shape checked, not trusted).
    pub instance_id: Option<String>,
}

/// A match for the database.
#[derive(Clone, Debug)]
pub struct MatchRecord {
    pub lobby_id: String,
    pub minigame_id: String,
    pub duration: f64,
    pub rankings: Vec<rmhbox_rules::types::Ranking>,
    /// The seated players' names; a ranking of nobody seated gets no profile.
    pub names: HashMap<String, String>,
    pub game_log: Option<Value>,
}

/// Work outside this process. Its answer, if any, comes back to the hub.
#[derive(Clone, Debug)]
pub enum Job {
    /// Is this member timed out of messages? Answer: [`Hub::chat_checked`].
    ChatCheck {
        sid: Sid,
        user_id: String,
        lobby_id: String,
        content: String,
    },
    /// A game's `Request`. Answer: [`Hub::answered`].
    Pack {
        game: GameRef,
        tag: Tag,
        code: String,
        pack: &'static str,
        checked: bool,
    },
    Restricted {
        game: GameRef,
        tag: Tag,
        user_id: String,
    },
    Fetch {
        game: GameRef,
        tag: Tag,
        url: String,
    },
    /// Which voice channel is this Activity instance in? Answer: [`Hub::voice_located`].
    VoiceLocate {
        sid: Sid,
        discord_id: String,
        instance_id: String,
    },
    Persist(Box<MatchRecord>),
    /// Answered to the socket directly.
    Leaderboard {
        sid: Sid,
        metric: String,
        limit: usize,
    },
    Save(Box<StoredLobby>),
    Remove(String),
}

/// Which running game an answer is for.
#[derive(Clone, Debug, PartialEq)]
pub struct GameRef {
    pub lobby_id: String,
    pub serial: u64,
}

#[derive(Debug)]
pub enum Effect {
    Emit {
        to: Vec<Sid>,
        event: String,
        data: Value,
    },
    /// Cut this socket off.
    Close(Sid),
    Job(Job),
}

#[derive(Clone, Debug)]
pub(crate) enum Timer {
    Grace {
        lobby: String,
        user: String,
    },
    Disband(String),
    RestoredSpectators(String),
    Preload(String),
    /// The one-second countdown of a phase outside the game.
    Tick(String),
    DisconnectGrace(String),
    VoteEnd(String),
    Heartbeat,
    Gc,
    Save(String),
}

pub(crate) type TimerKey = (u64, u64);

pub(crate) struct Game {
    pub minigame: String,
    /// None until PLAYING.
    pub host: Option<Host>,
    pub started_at: u64,
    pub serial: u64,
    /// The seats as the game was given them: a member and the seat's number. Who leaves stays here, disconnected.
    pub roster: Vec<(Member, u64)>,
    pub settings: SettingValues,
    pub lobby_settings: LobbySettings,
    pub prior_games: u32,
}

pub(crate) struct Lobby {
    pub id: String,
    pub host_user_id: String,
    pub settings: LobbySettings,
    /// In the order of joining, as the TypeScript's `Map`.
    pub players: IndexMap<String, Player>,
    pub spectators: IndexMap<String, Spectator>,
    pub state: LobbyState,
    pub chat: Vec<ChatMessage>,
    pub created_at: u64,
    pub last_activity: u64,
    pub game: Option<Game>,
    pub selected: Option<SelectedGame>,
    pub history: Vec<Match>,
    pub round_number: u32,
    pub pending: Option<SettingValues>,
    pub resolved: Option<SettingValues>,
    pub channel_key: Option<String>,
}

pub type Factory = fn(&str, &Path) -> Option<Box<dyn Minigame>>;

pub struct Hub {
    pub now: u64,
    pub cfg: Config,
    pub(crate) lobbies: IndexMap<String, Lobby>,
    pub(crate) user_lobby: HashMap<String, String>,
    pub(crate) channel_lobby: HashMap<String, String>,
    pub(crate) seq: HashMap<String, u64>,
    pub(crate) conns: HashMap<Sid, Identity>,
    rooms: HashMap<String, BTreeSet<Sid>>,
    joined: HashMap<Sid, HashSet<String>>,
    timers: BTreeMap<TimerKey, Timer>,
    next_id: u64,
    pub(crate) presence: HashMap<String, IndexMap<String, lobby::Held>>,
    pub(crate) disband_timers: HashMap<String, TimerKey>,
    pub(crate) spectator_timers: HashMap<String, TimerKey>,
    pub(crate) pending_join: HashMap<String, Vec<String>>,
    pub(crate) departed: HashMap<String, HashMap<String, f64>>,
    pub(crate) session_results: HashMap<String, Value>,
    pub(crate) lifecycles: HashMap<String, coordinator::Life>,
    pub(crate) disconnect_grace: HashMap<String, TimerKey>,
    pub(crate) spectator_targets: HashMap<String, IndexMap<String, String>>,
    pub(crate) votes: HashMap<String, vote::Vote>,
    save_timers: HashMap<String, TimerKey>,
    /// Durable lobbies are on: changes are saved.
    pub persist: bool,
    pub shutting_down: bool,
    effects: Vec<Effect>,
    pub(crate) rng: Rng,
    limiter: Limiter,
    pub(crate) factory: Factory,
    pub(crate) data_dir: PathBuf,
}

/// Bytes from the system's generator.
pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    if getrandom::fill(&mut bytes).is_err() {
        // Only a broken system: the clock is all there is.
        let now = log::now_ms().to_le_bytes();
        for (i, b) in bytes.iter_mut().enumerate() {
            *b = now[i % 8];
        }
    }
    bytes
}

/// `nanoid()`: 21 of 64.
pub(crate) fn nanoid() -> String {
    const ABC: &[u8; 64] = b"useandom-26T198340PX75pxJACKVERYMINDBUSHWOLF_GQZbfghjklqvwyzrict";
    random_bytes::<21>().iter().map(|b| ABC[(b & 63) as usize] as char).collect()
}

pub(crate) fn error(code: &str, message: &str) -> Value {
    json!({ "code": code, "message": message })
}

pub(crate) fn lobby_room(id: &str) -> String {
    format!("lobby:{id}")
}
pub(crate) fn players_room(id: &str) -> String {
    format!("lobby:{id}:players")
}
pub(crate) fn spectators_room(id: &str) -> String {
    format!("lobby:{id}:spectators")
}
pub(crate) fn member_room(id: &str, user: &str) -> String {
    format!("lobby:{id}:player:{user}")
}

impl Hub {
    pub fn new(cfg: Config, now: u64) -> Self {
        let data_dir = PathBuf::from(&cfg.data_dir);
        let mut hub = Self {
            now,
            cfg,
            lobbies: IndexMap::new(),
            user_lobby: HashMap::new(),
            channel_lobby: HashMap::new(),
            seq: HashMap::new(),
            conns: HashMap::new(),
            rooms: HashMap::new(),
            joined: HashMap::new(),
            timers: BTreeMap::new(),
            next_id: 0,
            presence: HashMap::new(),
            disband_timers: HashMap::new(),
            spectator_timers: HashMap::new(),
            pending_join: HashMap::new(),
            departed: HashMap::new(),
            session_results: HashMap::new(),
            lifecycles: HashMap::new(),
            disconnect_grace: HashMap::new(),
            spectator_targets: HashMap::new(),
            votes: HashMap::new(),
            save_timers: HashMap::new(),
            persist: false,
            shutting_down: false,
            effects: Vec::new(),
            rng: Rng(i32::from_le_bytes(random_bytes())),
            limiter: Limiter::default(),
            factory: crate::games::create,
            data_dir,
        };
        hub.arm(hub.cfg.heartbeat_ms, Timer::Heartbeat);
        hub.arm(hub.cfg.gc_interval_ms, Timer::Gc);
        hub
    }

    /// Another set of games than the registry's (tests).
    pub fn with_factory(mut self, factory: Factory) -> Self {
        self.factory = factory;
        self
    }

    /// The process is going: what runs stops, and every lobby is handed back to be saved.
    pub fn shutdown(&mut self) -> Vec<StoredLobby> {
        self.shutting_down = true;
        let ids: Vec<String> = self.lobbies.keys().cloned().collect();
        let entries = self.stored_all();
        for id in ids {
            self.teardown(&id);
        }
        self.effects.clear();
        entries
    }

    pub fn take(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    pub fn sockets(&self) -> usize {
        self.conns.len()
    }
    pub fn lobby_count(&self) -> usize {
        self.lobbies.len()
    }

    // ─── Sending ─────────────────────────────────────────────────

    pub(crate) fn emit_sid(&mut self, sid: &str, event: &str, data: Value) {
        if self.conns.contains_key(sid) {
            self.effects.push(Effect::Emit { to: vec![sid.to_owned()], event: event.to_owned(), data });
        }
    }
    pub(crate) fn emit_room(&mut self, room: &str, event: &str, data: Value) {
        if let Some(sids) = self.rooms.get(room) {
            let to = sids.iter().cloned().collect();
            self.effects.push(Effect::Emit { to, event: event.to_owned(), data });
        }
    }
    pub(crate) fn emit_lobby(&mut self, id: &str, event: &str, data: Value) {
        self.emit_room(&lobby_room(id), event, data);
    }
    pub(crate) fn fail(&mut self, sid: &str, code: &str, message: &str) {
        self.emit_sid(sid, s2c::ERROR, error(code, message));
    }
    pub(crate) fn job(&mut self, job: Job) {
        self.effects.push(Effect::Job(job));
    }
    pub(crate) fn close_socket(&mut self, sid: &str) {
        self.leave_all(sid);
        self.conns.remove(sid);
        self.effects.push(Effect::Close(sid.to_owned()));
    }

    pub(crate) fn join_room(&mut self, sid: &str, room: String) {
        if self.conns.contains_key(sid) {
            self.joined.entry(sid.to_owned()).or_default().insert(room.clone());
            self.rooms.entry(room).or_default().insert(sid.to_owned());
        }
    }
    pub(crate) fn leave_room(&mut self, sid: &str, room: &str) {
        if let Some(rooms) = self.joined.get_mut(sid) {
            rooms.remove(room);
        }
        if let Some(sids) = self.rooms.get_mut(room) {
            sids.remove(sid);
            if sids.is_empty() {
                self.rooms.remove(room);
            }
        }
    }
    fn leave_all(&mut self, sid: &str) {
        for room in self.joined.remove(sid).unwrap_or_default() {
            self.leave_room(sid, &room);
        }
    }

    // ─── Timers ──────────────────────────────────────────────────

    pub(crate) fn arm(&mut self, ms: u64, timer: Timer) -> TimerKey {
        self.next_id += 1;
        let key = (self.now + ms, self.next_id);
        self.timers.insert(key, timer);
        key
    }
    pub(crate) fn disarm(&mut self, key: Option<TimerKey>) {
        if let Some(key) = key {
            self.timers.remove(&key);
        }
    }
    pub(crate) fn serial(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    fn next_game_due(&self) -> Option<(u64, String)> {
        self.lobbies
            .iter()
            .filter_map(|(id, l)| Some((l.game.as_ref()?.host.as_ref()?.next_due()?, id)))
            .min_by_key(|(due, _)| *due)
            .map(|(due, id)| (due, id.clone()))
    }

    /// When [`Hub::advance`] next has something to do.
    pub fn next_due(&self) -> Option<u64> {
        let own = self.timers.keys().next().map(|k| k.0);
        let games = self.next_game_due().map(|g| g.0);
        own.into_iter().chain(games).min()
    }

    /// Runs everything that is due up to `until`, the hub's timers and the games', in order of time.
    pub fn advance(&mut self, until: u64) {
        // A game that asks to be woken at once, for ever, must not hold the server.
        for _ in 0..100_000 {
            let own = self.timers.keys().next().copied();
            let game = self.next_game_due();
            let own_first = match (&own, &game) {
                (Some(own), Some(game)) => own.0 <= game.0,
                (Some(_), None) => true,
                _ => false,
            };
            if own_first {
                let Some(key) = own.filter(|k| k.0 <= until) else { break };
                self.now = self.now.max(key.0);
                if let Some(timer) = self.timers.remove(&key) {
                    self.fire(timer, key);
                }
            } else {
                let Some((due, id)) = game.filter(|g| g.0 <= until) else { break };
                self.now = self.now.max(due);
                self.step_game(&id);
            }
        }
        self.now = self.now.max(until);
    }

    fn fire(&mut self, timer: Timer, key: TimerKey) {
        match timer {
            Timer::Grace { lobby, user } => self.grace_expired(&lobby, &user),
            Timer::Disband(id) => {
                self.disband_timers.remove(&id);
                self.disband(&id, "Session ended");
            }
            Timer::RestoredSpectators(id) => self.drop_absent_spectators(&id),
            Timer::Preload(id) => self.preload_timed_out(&id),
            Timer::Tick(id) => self.phase_tick(&id, key),
            Timer::DisconnectGrace(id) => self.disconnect_grace_expired(&id),
            Timer::VoteEnd(id) => self.resolve_vote(&id),
            Timer::Heartbeat => {
                self.arm(self.cfg.heartbeat_ms, Timer::Heartbeat);
                self.heartbeat();
            }
            Timer::Gc => {
                self.arm(self.cfg.gc_interval_ms, Timer::Gc);
                self.limiter.collect(self.now);
                self.collect_lobbies();
            }
            Timer::Save(id) => {
                self.save_timers.remove(&id);
                if let Some(entry) = self.stored(&id) {
                    self.job(Job::Save(Box::new(entry)));
                }
            }
        }
    }

    // ─── Durable lobbies ─────────────────────────────────────────

    /// The lobby changed in a way a client can see: saved once, half a second on.
    pub(crate) fn mark_changed(&mut self, id: &str) {
        if self.persist && !self.shutting_down && !self.save_timers.contains_key(id) {
            let key = self.arm(crate::store::SAVE_DEBOUNCE_MS, Timer::Save(id.to_owned()));
            self.save_timers.insert(id.to_owned(), key);
        }
    }

    pub(crate) fn mark_removed(&mut self, id: &str) {
        let key = self.save_timers.remove(id);
        self.disarm(key);
        if self.persist {
            self.job(Job::Remove(id.to_owned()));
        }
    }

    // ─── Connections ─────────────────────────────────────────────

    pub fn connect(&mut self, sid: &str, who: Identity, now: u64) {
        self.advance(now);
        log::info("connection", json!({ "userId": who.user_id, "userName": who.user_name, "socketId": sid }));
        self.conns.insert(sid.to_owned(), who);
        self.attempt_reconnect(sid);
        self.handle_reconnect(sid);
    }

    pub fn disconnect(&mut self, sid: &str, now: u64) {
        self.advance(now);
        // Gone already: a socket the hub closed itself.
        let Some(who) = self.conns.get(sid).cloned() else { return };
        log::info("disconnect", json!({ "userId": who.user_id, "userName": who.user_name, "socketId": sid }));
        self.leave_all(sid);
        self.lobby_disconnect(sid, &who.user_id);
        self.game_disconnect(&who.user_id);
        self.conns.remove(sid);
        self.limiter.cleanup(sid);
    }

    /// The rate limit of an event, if it has a rule. True lets it through.
    fn within(&mut self, sid: &str, event: &str) -> bool {
        limit::rule(event).is_none_or(|(name, max, window)| self.limiter.check(sid, name, max, window, self.now))
    }

    /// An event from a socket. `data` is `Value::Null` when none came with it.
    pub fn event(&mut self, sid: &str, event: &str, data: &Value, now: u64) {
        self.advance(now);
        let Some(who) = self.conns.get(sid).cloned() else { return };
        let user = who.user_id.as_str();
        match event {
            c2s::LOBBY_AUTO_JOIN => return self.auto_join(sid),
            c2s::PLAYER_AWAY => return self.set_away(user, true),
            c2s::PLAYER_ACTIVE => return self.set_away(user, false),
            _ => {}
        }
        let Some(handle) = Self::handler(event) else { return };
        if !self.within(sid, event) {
            log::warn("rate_limited", json!({ "socketId": sid, "eventName": event, "userId": user }));
            self.fail(sid, "RATE_LIMITED", &format!("Too many {event} requests. Please slow down."));
            return;
        }
        if let Err(refused) = handle(self, sid, user, data) {
            log::warn(
                "invalid_payload",
                json!({ "socketId": sid, "eventName": event, "userId": user, "field": refused.0 }),
            );
            let mut answer = error("INVALID_PAYLOAD", "Invalid payload.");
            answer["details"] = json!({ "issues": [{ "path": [refused.0] }] });
            self.emit_sid(sid, s2c::ERROR, answer);
        }
    }

    fn handler(event: &str) -> Option<Handler> {
        Some(match event {
            c2s::LOBBY_CREATE => Self::on_create,
            c2s::LOBBY_JOIN => Self::on_join,
            c2s::LOBBY_LEAVE => Self::on_leave,
            c2s::LOBBY_KICK => Self::on_kick,
            c2s::LOBBY_TRANSFER_HOST => Self::on_transfer_host,
            c2s::LOBBY_UPDATE_SETTINGS => Self::on_update_settings,
            c2s::LOBBY_END_SESSION => Self::on_end_session,
            c2s::LOBBY_TOGGLE_READY => Self::on_toggle_ready,
            c2s::LOBBY_REQUEST_PROMOTION => Self::on_request_promotion,
            c2s::LOBBY_PROMOTE_SPECTATOR => Self::on_promote_spectator,
            c2s::LOBBY_BROWSE => Self::on_browse,
            c2s::LOBBY_CHAT => Self::on_chat,
            c2s::GAME_PICK => Self::on_pick,
            c2s::GAME_SELECT => Self::on_select,
            c2s::GAME_FORCE_SKIP => Self::on_force_skip,
            c2s::GAME_FORCE_END => Self::on_force_end,
            c2s::GAME_PAUSE_TIMER => Self::on_pause,
            c2s::GAME_READY_TO_RENDER => Self::on_ready_to_render,
            c2s::GAME_SYNC_REQUEST => Self::on_sync_request,
            c2s::GAME_INPUT => Self::on_input,
            c2s::GAME_UPDATE_SETTINGS => Self::on_update_game_settings,
            c2s::GAME_CONFIRM_SETTINGS => Self::on_confirm_settings,
            c2s::GAME_RESET_SETTINGS => Self::on_reset_settings,
            c2s::GAME_START_VOTE => Self::on_start_vote,
            c2s::GAME_CAST_VOTE => Self::on_cast_vote,
            c2s::SPECTATOR_SELECT_PLAYER => Self::on_select_player,
            c2s::LEADERBOARD_FETCH => Self::on_leaderboard,
            _ => return None,
        })
    }

    /// `LeaderboardFetchSchema`: nothing at all, or a metric and a limit.
    fn on_leaderboard(&mut self, sid: &str, _user: &str, data: &Value) -> Handled {
        let mut metric = "score";
        let mut limit = 20;
        if !data.is_null() {
            let of = crate::schema::object(data, "payload")?;
            if let Some(m) = crate::schema::opt_string(of, "metric")? {
                if !["score", "wins", "games"].contains(&m) {
                    return Err(crate::schema::Invalid("metric"));
                }
                metric = m;
            }
            if let Some(n) = crate::schema::opt_int(of, "limit", 1, 50)? {
                limit = n as usize;
            }
        }
        self.job(Job::Leaderboard { sid: sid.to_owned(), metric: metric.to_owned(), limit });
        Ok(())
    }
}

pub(crate) type Handled = Result<(), crate::schema::Invalid>;
type Handler = fn(&mut Hub, &str, &str, &Value) -> Handled;
