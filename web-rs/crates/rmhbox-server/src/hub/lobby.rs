//! `lobby-manager.ts`, `chat.ts` and `presence-grace.ts`.

use indexmap::IndexMap;
use rmhbox_rules::types::{ChatMessage, LobbySettings, LobbyState, PublicLobby, SelectedGame};
use rmhbox_rules::{minigame, s2c};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::coordinator::default_settings;
use super::sync::{display_name, match_summary};
use super::{Handled, Hub, Job, Lobby, Timer, TimerKey, error, lobby_room, member_room, players_room, spectators_room};
use crate::log;
use crate::schema::{self, PartialSettings, object, string};

const DEFAULT_MAX_PLAYERS: u32 = 8;
const ABSOLUTE_MAX_PLAYERS: u32 = 16;
const DEFAULT_MAX_SPECTATORS: u32 = 20;
const MAX_SPECTATORS: u32 = 50;
const CHAT_MAX_LENGTH: usize = 200;
pub(crate) const CHAT_HISTORY_LENGTH: usize = 100;
pub(crate) const MIN_PLAYERS: usize = 2;
const ROOM_CODE_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
/// Delay before a disbanded lobby is fully cleaned up after session results.
const SESSION_RESULTS_DISBAND_DELAY_MS: u64 = 15_000;
/// A restored lobby's sequence counter restarts this far above the stored one.
pub const RESTORED_SEQ_GAP: u64 = 1_000;

#[derive(Clone, Debug)]
pub struct Player {
    pub user_id: String,
    pub user_name: String,
    pub avatar_url: Option<String>,
    pub socket_id: Option<String>,
    pub is_connected: bool,
    pub is_ready: bool,
    pub is_away: bool,
    pub score: f64,
    pub round_score: f64,
    pub joined_at: u64,
    pub last_seen: u64,
    /// Which sitting this is: a game's roster knows a seat that was left from one taken anew.
    pub seat: u64,
}

#[derive(Clone, Debug)]
pub struct Spectator {
    pub user_id: String,
    pub user_name: String,
    pub avatar_url: Option<String>,
    pub socket_id: Option<String>,
    pub is_connected: bool,
    pub joined_at: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub user_id: String,
    pub user_name: String,
    pub score: f64,
    pub rank: f64,
}

/// `ServerMatchSummary`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Match {
    pub minigame_id: String,
    pub round_number: u32,
    pub started_at: u64,
    pub ended_at: u64,
    pub standings: Vec<Entry>,
}

/// A member the room is waiting for.
pub(crate) struct Held {
    pub user_name: String,
    pub kick_at: u64,
    pub timer: TimerKey,
}

/// `sanitizeString`.
pub fn sanitize(raw: &str, max: usize) -> String {
    let kept: Vec<u16> = schema::js_trim(raw)
        .chars()
        .filter(|c| !matches!(c, '<' | '>' | '&' | '"' | '\''))
        .collect::<String>()
        .encode_utf16()
        .take(max)
        .collect();
    String::from_utf16_lossy(&kept)
}

fn room_code() -> String {
    super::random_bytes::<6>().iter().map(|b| ROOM_CODE_ALPHABET[(b & 31) as usize] as char).collect()
}

/// The sender's lobby, when it is the one the payload names.
macro_rules! own_lobby {
    ($hub:ident, $sid:ident, $user:ident, $of:ident, $message:literal) => {{
        let named = string($of, "lobbyId")?;
        match $hub.user_lobby.get($user).filter(|id| *id == named && $hub.lobbies.contains_key(*id)) {
            Some(id) => id.clone(),
            None => {
                $hub.fail($sid, "NOT_IN_LOBBY", $message);
                return Ok(());
            }
        }
    }};
}

impl Hub {
    // ─── Waiting for the dropped ─────────────────────────────────

    pub(crate) fn waiting(&self, id: &str) -> Value {
        let Some(room) = self.presence.get(id).filter(|r| !r.is_empty()) else { return Value::Null };
        let peers: Vec<Value> =
            room.iter().map(|(user, held)| json!({ "userId": user, "userName": held.user_name })).collect();
        json!({ "peers": peers, "kickAt": room.values().map(|h| h.kick_at).min() })
    }

    fn tell_waiting(&mut self, id: &str) {
        let waiting = self.waiting(id);
        self.emit_lobby(id, s2c::PEERS_WAITING, waiting);
    }

    fn hold(&mut self, id: &str, user: &str, name: &str) {
        let grace = self.cfg.grace_ms;
        let old = self.presence.get(id).and_then(|r| r.get(user)).map(|h| h.timer);
        self.disarm(old);
        let timer = self.arm(grace, Timer::Grace { lobby: id.to_owned(), user: user.to_owned() });
        let held = Held { user_name: name.to_owned(), kick_at: self.now + grace, timer };
        self.presence.entry(id.to_owned()).or_default().insert(user.to_owned(), held);
        self.tell_waiting(id);
    }

    fn release(&mut self, id: &str, user: &str) {
        let Some(held) = self.presence.get_mut(id).and_then(|r| r.shift_remove(user)) else { return };
        self.disarm(Some(held.timer));
        if self.presence.get(id).is_some_and(IndexMap::is_empty) {
            self.presence.remove(id);
        }
        self.tell_waiting(id);
    }

    pub(crate) fn cancel_grace(&mut self, user: &str) {
        if let Some(id) = self.user_lobby.get(user).cloned() {
            self.release(&id, user);
        }
    }

    pub(crate) fn grace_expired(&mut self, id: &str, user: &str) {
        if self.presence.get_mut(id).and_then(|r| r.shift_remove(user)).is_none() {
            return;
        }
        if self.presence.get(id).is_some_and(IndexMap::is_empty) {
            self.presence.remove(id);
        }
        if self.lobbies.get(id).and_then(|l| l.players.get(user)).is_some_and(|p| !p.is_connected) {
            log::info("grace_period_expired", json!({ "userId": user, "lobbyId": id }));
            self.remove_player(id, user);
        }
        self.tell_waiting(id);
    }

    // ─── Chat ────────────────────────────────────────────────────

    fn keep_chat(&mut self, id: &str, message: ChatMessage) {
        let Some(lobby) = self.lobbies.get_mut(id) else { return };
        lobby.chat.push(message.clone());
        let over = lobby.chat.len().saturating_sub(CHAT_HISTORY_LENGTH);
        lobby.chat.drain(..over);
        self.action(id, "CHAT_MESSAGE", json!(message));
    }

    pub(crate) fn system_chat(&mut self, id: &str, text: &str) {
        let message = ChatMessage {
            id: super::nanoid(),
            user_id: "system".into(),
            user_name: "System".into(),
            content: text.to_owned(),
            timestamp: self.now as f64,
            kind: "system".into(),
        };
        self.keep_chat(id, message);
    }

    pub(crate) fn on_chat(&mut self, sid: &str, user: &str, data: &Value) -> Handled {
        let of = object(data, "payload")?;
        string(of, "lobbyId")?;
        let content = string(of, "content")?;
        if !(1..=CHAT_MAX_LENGTH).contains(&schema::chars(content)) || schema::js_trim(content).is_empty() {
            return Err(schema::Invalid("content"));
        }
        let Some(id) = self.user_lobby.get(user).filter(|id| self.lobbies.contains_key(*id)).cloned() else {
            self.fail(sid, "NOT_IN_LOBBY", "You are not in a lobby.");
            return Ok(());
        };
        let member =
            self.lobbies.get(&id).is_some_and(|l| l.players.contains_key(user) || l.spectators.contains_key(user));
        if !member {
            self.fail(sid, "NOT_IN_LOBBY", "You are not in this lobby.");
            return Ok(());
        }
        let content = sanitize(content, CHAT_MAX_LENGTH);
        if !content.is_empty() {
            self.job(Job::ChatCheck { sid: sid.into(), user_id: user.into(), lobby_id: id, content });
        }
        Ok(())
    }

    /// The answer to [`Job::ChatCheck`]: a member timed out of messages is refused before the line is kept or sent.
    pub fn chat_checked(&mut self, sid: &str, user: &str, id: &str, content: &str, restricted: bool, now: u64) {
        self.advance(now);
        if restricted {
            let refused =
                error("FEATURE_RESTRICTED", "This is restricted on your account. See Settings, Account status");
            self.emit_sid(sid, s2c::ERROR, refused);
            return;
        }
        let name = match self.conns.get(sid) {
            Some(who) => who.user_name.clone(),
            None => {
                let lobby = self.lobbies.get(id);
                let name = lobby.and_then(|l| {
                    l.players.get(user).map(|p| &p.user_name).or_else(|| l.spectators.get(user).map(|s| &s.user_name))
                });
                match name {
                    Some(name) => name.clone(),
                    None => return,
                }
            }
        };
        let message = ChatMessage {
            id: super::nanoid(),
            user_id: user.to_owned(),
            user_name: name,
            content: content.to_owned(),
            timestamp: self.now as f64,
            kind: "user".into(),
        };
        if let Some(lobby) = self.lobbies.get_mut(id) {
            lobby.last_activity = self.now;
        }
        self.keep_chat(id, message);
    }

    // ─── Away, disconnect ────────────────────────────────────────

    pub(crate) fn set_away(&mut self, user: &str, away: bool) {
        let Some(id) = self.user_lobby.get(user).cloned() else { return };
        let Some(player) = self.lobbies.get_mut(&id).and_then(|l| l.players.get_mut(user)) else { return };
        if player.is_away == away {
            return;
        }
        player.is_away = away;
        self.action(&id, "PLAYER_AWAY_CHANGED", json!({ "userId": user, "isAway": away }));
    }

    pub(crate) fn lobby_disconnect(&mut self, sid: &str, user: &str) {
        if self.shutting_down {
            return;
        }
        let Some(id) = self.user_lobby.get(user).cloned() else { return };
        let now = self.now;
        let Some(lobby) = self.lobbies.get_mut(&id) else { return };
        if let Some(player) = lobby.players.get_mut(user) {
            // A late disconnect from an old tab must not mark the live session offline.
            if player.socket_id.as_deref() != Some(sid) {
                return;
            }
            player.is_connected = false;
            player.is_ready = false;
            player.socket_id = None;
            player.last_seen = now;
            lobby.last_activity = now;
            let name = player.user_name.clone();
            self.action(&id, "PLAYER_READY_CHANGED", json!({ "userId": user, "isReady": false }));
            log::info("player_disconnected", json!({ "userId": user, "lobbyId": id }));
            self.action(&id, "PLAYER_DISCONNECTED", json!({ "userId": user, "userName": name }));
            self.hold(&id, user, &name);
            return;
        }
        if lobby.spectators.get(user).is_some_and(|s| s.socket_id.as_deref() == Some(sid)) {
            self.drop_spectator(&id, user);
        }
    }

    /// Spectators are removed at once, with no grace.
    fn drop_spectator(&mut self, id: &str, user: &str) {
        let now = self.now;
        let Some(lobby) = self.lobbies.get_mut(id) else { return };
        let Some(spectator) = lobby.spectators.shift_remove(user) else { return };
        lobby.last_activity = now;
        self.user_lobby.remove(user);
        log::info("spectator_left", json!({ "userId": user, "lobbyId": id }));
        self.action(id, "SPECTATOR_LEFT", json!({ "userId": user, "userName": spectator.user_name }));
        self.system_chat(id, &format!("{} left", spectator.user_name));
    }

    pub(crate) fn drop_absent_spectators(&mut self, id: &str) {
        self.spectator_timers.remove(id);
        let Some(lobby) = self.lobbies.get(id) else { return };
        let absent: Vec<String> =
            lobby.spectators.values().filter(|s| !s.is_connected).map(|s| s.user_id.clone()).collect();
        for user in absent {
            self.drop_spectator(id, &user);
        }
    }

    // ─── Restore after a restart ─────────────────────────────────

    /// Puts a lobby read back from the store among the others, as if every member had just disconnected.
    pub(crate) fn restore_lobby(&mut self, mut lobby: Lobby, stored_seq: u64, cancelled: bool) -> bool {
        if self.lobbies.contains_key(&lobby.id) {
            return false;
        }
        lobby.players.retain(|user, _| !self.user_lobby.contains_key(user));
        lobby.spectators.retain(|user, _| !self.user_lobby.contains_key(user));
        if lobby.players.is_empty() || !lobby.players.contains_key(&lobby.host_user_id) {
            return false;
        }
        for player in lobby.players.values_mut() {
            player.seat = self.serial();
        }
        let id = lobby.id.clone();
        self.seq.insert(id.clone(), stored_seq + RESTORED_SEQ_GAP);
        for user in lobby.players.keys().chain(lobby.spectators.keys()) {
            self.user_lobby.insert(user.clone(), id.clone());
        }
        if let Some(key) = &lobby.channel_key {
            self.channel_lobby.entry(key.clone()).or_insert_with(|| id.clone());
        }
        let seated: Vec<(String, String)> =
            lobby.players.values().map(|p| (p.user_id.clone(), p.user_name.clone())).collect();
        let watched = !lobby.spectators.is_empty();
        let (players, spectators) = (lobby.players.len(), lobby.spectators.len());
        self.lobbies.insert(id.clone(), lobby);
        // Before the holds: equal timeouts run in the order they were set, so absent spectators are gone before the
        // last absent player's removal would hand one of them the lobby.
        if watched {
            let key = self.arm(self.cfg.grace_ms, Timer::RestoredSpectators(id.clone()));
            self.spectator_timers.insert(id.clone(), key);
        }
        for (user, name) in seated {
            self.hold(&id, &user, &name);
        }
        let text = if cancelled { "The server restarted; the round was cancelled." } else { "The server restarted." };
        self.system_chat(&id, text);
        log::info(
            "lobby_restored",
            json!({ "lobbyId": id, "players": players, "spectators": spectators, "roundCancelled": cancelled }),
        );
        true
    }

    // ─── Creating and joining ────────────────────────────────────

    /// Seats the socket in a new lobby; None when they are in one already (and are told).
    fn create_for(&mut self, sid: &str, partial: &PartialSettings, channel: Option<String>) -> Option<String> {
        let who = self.conns.get(sid)?.clone();
        if self.user_lobby.contains_key(&who.user_id) {
            self.fail(sid, "ALREADY_IN_LOBBY", "You are already in a lobby.");
            return None;
        }
        let Some(id) = (0..10).map(|_| room_code()).find(|code| !self.lobbies.contains_key(code)) else {
            self.fail(sid, "INTERNAL_ERROR", "An internal error occurred.");
            return None;
        };
        let settings = LobbySettings {
            is_public: partial.is_public.unwrap_or(false),
            max_players: partial.max_players.unwrap_or(DEFAULT_MAX_PLAYERS).clamp(2, ABSOLUTE_MAX_PLAYERS),
            max_spectators: partial.max_spectators.unwrap_or(DEFAULT_MAX_SPECTATORS).min(MAX_SPECTATORS),
            allow_mid_game_join: partial.allow_mid_game_join.unwrap_or(true),
            allow_spectator_promotion: partial.allow_spectator_promotion.unwrap_or(true),
            auto_start_threshold: partial.auto_start_threshold.unwrap_or(None),
            game_duration_override: partial.game_duration_override.unwrap_or(None),
        };
        let now = self.now;
        let player = Player {
            user_id: who.user_id.clone(),
            user_name: who.user_name.clone(),
            avatar_url: who.avatar_url.clone(),
            socket_id: Some(sid.to_owned()),
            is_connected: true,
            is_ready: true,
            is_away: false,
            score: 0.0,
            round_score: 0.0,
            joined_at: now,
            last_seen: now,
            seat: self.serial(),
        };
        let lobby = Lobby {
            id: id.clone(),
            host_user_id: who.user_id.clone(),
            settings,
            players: IndexMap::from([(who.user_id.clone(), player)]),
            spectators: IndexMap::new(),
            state: LobbyState::Waiting,
            chat: Vec::new(),
            created_at: now,
            last_activity: now,
            game: None,
            selected: None,
            history: Vec::new(),
            round_number: 0,
            pending: None,
            resolved: None,
            channel_key: channel.clone(),
        };
        self.lobbies.insert(id.clone(), lobby);
        self.user_lobby.insert(who.user_id.clone(), id.clone());
        self.seq.insert(id.clone(), 0);
        if let Some(key) = channel {
            self.channel_lobby.insert(key, id.clone());
        }
        self.mark_changed(&id);
        self.join_room(sid, lobby_room(&id));
        self.join_room(sid, players_room(&id));
        self.join_room(sid, member_room(&id, &who.user_id));
        log::info("lobby_created", json!({ "lobbyId": id, "userId": who.user_id, "userName": who.user_name }));
        Some(id)
    }

    pub(crate) fn on_create(&mut self, sid: &str, user: &str, data: &Value) -> Handled {
        let of = object(data, "payload")?;
        let partial = of.get("settings").map(schema::lobby_settings).transpose()?.unwrap_or_default();
        let Some(id) = self.create_for(sid, &partial, None) else { return Ok(()) };
        if let Some(mut shared) = self.shared_parts(&id) {
            let lobby = self.client_state(&id, user, &mut shared);
            self.emit_sid(sid, s2c::LOBBY_CREATED, json!({ "lobbyId": id, "lobby": lobby }));
        }
        Ok(())
    }

    /// Sends a seated member their lobby again. True when they were seated.
    fn resend_if_seated(&mut self, sid: &str, user: &str) -> bool {
        let Some(id) = self.user_lobby.get(user).cloned() else { return false };
        if self.lobbies.contains_key(&id) {
            self.snapshot_to(sid, &id, user);
            self.resync(&id, user, sid);
        }
        true
    }

    /// Everyone who opens the Activity from one voice channel lands in one lobby.
    pub(crate) fn auto_join(&mut self, sid: &str) {
        let Some(who) = self.conns.get(sid).cloned() else { return };
        if self.resend_if_seated(sid, &who.user_id) || !self.within(sid, rmhbox_rules::c2s::LOBBY_AUTO_JOIN) {
            return;
        }
        // The voice channel is Discord's answer for this verified user and instance, never the handshake's word.
        match (who.discord_id, who.instance_id) {
            (Some(discord_id), Some(instance_id)) => {
                self.job(Job::VoiceLocate { sid: sid.into(), discord_id, instance_id });
            }
            _ => self.fail(sid, "NO_VOICE_CHANNEL", "No voice channel to auto-join."),
        }
    }

    /// The answer to [`Job::VoiceLocate`]: the guild and channel, or nothing.
    pub fn voice_located(&mut self, sid: &str, location: Option<(Option<String>, String)>, now: u64) {
        self.advance(now);
        let Some(who) = self.conns.get(sid).cloned() else { return };
        // A lobby may have been made or joined while Discord was asked.
        if self.resend_if_seated(sid, &who.user_id) {
            return;
        }
        let Some((guild, channel)) = location else {
            self.fail(sid, "NO_VOICE_CHANNEL", "No voice channel to auto-join.");
            return;
        };
        let key = format!("{}:{channel}", guild.as_deref().unwrap_or("dm"));
        if let Some(id) = self.channel_lobby.get(&key).cloned() {
            if self.lobbies.get(&id).is_some_and(|l| l.state != LobbyState::Disbanded) {
                self.join(sid, &who.user_id, &id, false);
                return;
            }
            self.channel_lobby.remove(&key);
        }
        let Some(id) = self.create_for(sid, &PartialSettings::default(), Some(key)) else { return };
        self.snapshot_to(sid, &id, &who.user_id);
    }

    pub(crate) fn on_join(&mut self, sid: &str, user: &str, data: &Value) -> Handled {
        let of = object(data, "payload")?;
        let id = string(of, "lobbyId")?;
        if !(1..=64).contains(&id.len()) || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err(schema::Invalid("lobbyId"));
        }
        let watch = schema::opt_bool(of, "asSpectator")?.unwrap_or(false);
        self.join(sid, user, id, watch);
        Ok(())
    }

    fn join(&mut self, sid: &str, user: &str, id: &str, as_spectator: bool) {
        let Some(who) = self.conns.get(sid).cloned() else { return };
        let Some(lobby) = self.lobbies.get(id) else {
            self.fail(sid, "LOBBY_NOT_FOUND", "Lobby not found.");
            return;
        };
        if lobby.state == LobbyState::Disbanded {
            self.fail(sid, "LOBBY_NOT_FOUND", "Lobby has been disbanded.");
            return;
        }
        if let Some(existing) = self.user_lobby.get(user) {
            if existing != id {
                self.fail(sid, "ALREADY_IN_LOBBY", "You are already in a lobby.");
                return;
            }
            // The same lobby again (a page that was made anew): the snapshot again.
            self.join_room(sid, lobby_room(id));
            let now = self.now;
            let (mut plays, mut watches) = (false, false);
            if let Some(lobby) = self.lobbies.get_mut(id) {
                if let Some(player) = lobby.players.get_mut(user) {
                    player.socket_id = Some(sid.to_owned());
                    player.is_connected = true;
                    player.last_seen = now;
                    plays = true;
                }
                if let Some(spectator) = lobby.spectators.get_mut(user) {
                    spectator.socket_id = Some(sid.to_owned());
                    spectator.is_connected = true;
                    watches = true;
                }
            }
            if plays {
                self.join_room(sid, players_room(id));
            }
            if watches {
                self.join_room(sid, spectators_room(id));
            }
            self.join_room(sid, member_room(id, user));
            self.snapshot_to(sid, id, user);
            self.resync(id, user, sid);
            return;
        }

        let policy = lobby
            .game
            .as_ref()
            .filter(|_| lobby.state == LobbyState::Playing)
            .map(|g| minigame(&g.minigame).map_or("spectate_only", |d| d.join_policy));
        let mut watch = as_spectator;
        if !watch {
            match lobby.state {
                LobbyState::Playing => watch = policy != Some("join_immediately"),
                // The roster is about to be handed to the game: watch this one, play the next.
                LobbyState::Instructions | LobbyState::Preloading | LobbyState::Countdown => watch = true,
                _ => {}
            }
            if lobby.players.len() >= lobby.settings.max_players as usize {
                watch = true;
            }
        }
        let policy = if as_spectator { None } else { policy };
        let now = self.now;
        let joined = json!({ "userId": user, "userName": who.user_name, "avatarUrl": who.avatar_url });
        let playing = lobby.state == LobbyState::Playing;
        if watch {
            if lobby.spectators.len() >= lobby.settings.max_spectators as usize {
                self.fail(sid, "LOBBY_FULL", "Spectator slots are full.");
                return;
            }
            let spectator = Spectator {
                user_id: user.to_owned(),
                user_name: who.user_name.clone(),
                avatar_url: who.avatar_url.clone(),
                socket_id: Some(sid.to_owned()),
                is_connected: true,
                joined_at: now,
            };
            if let Some(lobby) = self.lobbies.get_mut(id) {
                lobby.spectators.insert(user.to_owned(), spectator);
                lobby.last_activity = now;
            }
            self.user_lobby.insert(user.to_owned(), id.to_owned());
            self.join_room(sid, lobby_room(id));
            self.join_room(sid, spectators_room(id));
            self.join_room(sid, member_room(id, user));
            self.action(id, "SPECTATOR_JOINED", joined);
            self.snapshot_to(sid, id, user);
            self.system_chat(id, &format!("{} joined", who.user_name));
            self.resync(id, user, sid);
            if policy == Some("join_next_subround") {
                self.pending_join.entry(id.to_owned()).or_default().push(user.to_owned());
            }
            if playing {
                self.spectator_joined_mid_game(id, user, sid);
            }
            log::info("spectator_joined", json!({ "lobbyId": id, "userId": user }));
        } else {
            if lobby.players.len() >= lobby.settings.max_players as usize {
                self.fail(sid, "LOBBY_FULL", "Player slots are full.");
                return;
            }
            let player = Player {
                user_id: user.to_owned(),
                user_name: who.user_name.clone(),
                avatar_url: who.avatar_url.clone(),
                socket_id: Some(sid.to_owned()),
                is_connected: true,
                is_ready: false,
                is_away: false,
                score: self.take_departed(id, user),
                round_score: 0.0,
                joined_at: now,
                last_seen: now,
                seat: self.serial(),
            };
            if let Some(lobby) = self.lobbies.get_mut(id) {
                lobby.players.insert(user.to_owned(), player);
                lobby.last_activity = now;
            }
            self.user_lobby.insert(user.to_owned(), id.to_owned());
            self.join_room(sid, lobby_room(id));
            self.join_room(sid, players_room(id));
            self.join_room(sid, member_room(id, user));
            self.action(id, "PLAYER_JOINED", joined);
            self.snapshot_to(sid, id, user);
            self.system_chat(id, &format!("{} joined", who.user_name));
            self.resync(id, user, sid);
            if policy == Some("join_immediately") {
                self.drive(id, super::coordinator::Fault::Log, |g, cx| g.player_join(user, cx));
            }
            log::info("player_joined", json!({ "lobbyId": id, "userId": user }));
        }
    }

    /// A returning player's earlier score in this session, forgotten once taken.
    pub(crate) fn take_departed(&mut self, id: &str, user: &str) -> f64 {
        self.departed.get_mut(id).and_then(|s| s.remove(user)).unwrap_or(0.0)
    }

    // ─── Leaving ─────────────────────────────────────────────────

    fn leave_rooms(&mut self, sid: &str, id: &str, user: &str) {
        for room in [lobby_room(id), players_room(id), spectators_room(id), member_room(id, user)] {
            self.leave_room(sid, &room);
        }
    }

    pub(crate) fn on_leave(&mut self, sid: &str, user: &str, data: &Value) -> Handled {
        let of = object(data, "payload")?;
        let id = own_lobby!(self, sid, user, of, "You are not in a lobby.");
        self.cancel_grace(user);
        let Some(lobby) = self.lobbies.get(&id) else { return Ok(()) };
        if lobby.players.contains_key(user) {
            self.remove_player(&id, user);
        } else if lobby.spectators.contains_key(user) {
            self.leave_rooms(sid, &id, user);
            self.drop_spectator(&id, user);
        }
        Ok(())
    }

    /// Takes a player out, hands the lobby on if they had it, and lets the running game know.
    pub(crate) fn remove_player(&mut self, id: &str, user: &str) {
        let now = self.now;
        let Some(lobby) = self.lobbies.get_mut(id) else { return };
        let Some(player) = lobby.players.shift_remove(user) else { return };
        let was_host = lobby.host_user_id == user;
        if player.score > 0.0 {
            self.departed.entry(id.to_owned()).or_default().insert(user.to_owned(), player.score);
        }
        lobby.last_activity = now;
        self.user_lobby.remove(user);
        if let Some(sid) = &player.socket_id {
            self.leave_rooms(sid, id, user);
        }
        let Some(lobby) = self.lobbies.get_mut(id) else { return };
        if was_host {
            if !lobby.players.is_empty() {
                // The earliest who is here and not away, else the earliest.
                let next = lobby
                    .players
                    .values()
                    .min_by_key(|p| (!(p.is_connected && !p.is_away), p.joined_at))
                    .map(|p| (p.user_id.clone(), p.user_name.clone(), p.is_ready));
                if let Some((next, name, ready)) = next {
                    lobby.host_user_id = next.clone();
                    if !ready {
                        if let Some(p) = lobby.players.get_mut(&next) {
                            p.is_ready = true;
                        }
                        self.action(id, "PLAYER_READY_CHANGED", json!({ "userId": next, "isReady": true }));
                    }
                    self.host_passed(id, &next, &name);
                }
            } else if !lobby.spectators.is_empty() {
                let first = lobby.spectators.values().min_by_key(|s| s.joined_at).map(|s| s.user_id.clone());
                if let Some(first) = first {
                    let seat = self.serial();
                    let Some(lobby) = self.lobbies.get_mut(id) else { return };
                    let Some(s) = lobby.spectators.shift_remove(&first) else { return };
                    let player = Player {
                        user_id: s.user_id.clone(),
                        user_name: s.user_name.clone(),
                        avatar_url: s.avatar_url,
                        socket_id: s.socket_id.clone(),
                        is_connected: s.is_connected,
                        is_ready: true,
                        is_away: false,
                        score: 0.0,
                        round_score: 0.0,
                        joined_at: s.joined_at,
                        last_seen: now,
                        seat,
                    };
                    lobby.players.insert(first.clone(), player);
                    lobby.host_user_id = first.clone();
                    if let Some(sid) = &s.socket_id {
                        self.leave_room(sid, &spectators_room(id));
                        self.join_room(sid, players_room(id));
                    }
                    self.host_passed(id, &first, &s.user_name);
                }
            } else {
                self.disband(id, "All players left");
                return;
            }
        }
        if self.lobbies.get(id).is_some_and(|l| l.players.is_empty() && l.spectators.is_empty()) {
            self.disband(id, "All players left");
            return;
        }
        self.action(id, "PLAYER_LEFT", json!({ "userId": user, "userName": player.user_name }));
        self.system_chat(id, &format!("{} left", player.user_name));
        log::info("player_left", json!({ "lobbyId": id, "userId": user }));
        self.player_removed(id, user);
    }

    fn host_passed(&mut self, id: &str, user: &str, name: &str) {
        self.action(id, "HOST_TRANSFERRED", json!({ "newHostUserId": user, "newHostUserName": name }));
        self.system_chat(id, &format!("Host transferred to {name}"));
        log::info("host_transferred", json!({ "lobbyId": id, "newHostUserId": user }));
    }

    // ─── Host controls ───────────────────────────────────────────

    /// The named lobby, if the sender hosts it; they are told why not.
    fn hosted(&mut self, sid: &str, user: &str, id: &str, not_host: &str) -> bool {
        match self.lobbies.get(id) {
            None => self.fail(sid, "LOBBY_NOT_FOUND", "Lobby not found."),
            Some(l) if l.host_user_id != user => self.fail(sid, "NOT_HOST", not_host),
            Some(_) => return true,
        }
        false
    }

    pub(crate) fn on_kick(&mut self, sid: &str, user: &str, data: &Value) -> Handled {
        let of = object(data, "payload")?;
        let (id, target) = (string(of, "lobbyId")?, string(of, "targetUserId")?);
        if !self.hosted(sid, user, id, "Only the host can kick players.") {
            return Ok(());
        }
        if target == user {
            self.fail(sid, "INVALID_PAYLOAD", "You cannot kick yourself.");
            return Ok(());
        }
        let Some(lobby) = self.lobbies.get(id) else { return Ok(()) };
        let found = lobby
            .players
            .get(target)
            .map(|p| (p.user_name.clone(), p.socket_id.clone(), true))
            .or_else(|| lobby.spectators.get(target).map(|s| (s.user_name.clone(), s.socket_id.clone(), false)));
        let Some((name, socket, was_player)) = found else {
            self.fail(sid, "NOT_IN_LOBBY", "Target user is not in this lobby.");
            return Ok(());
        };
        if let Some(socket) = socket {
            self.emit_sid(&socket, s2c::LOBBY_KICKED, json!({ "reason": "Kicked by host" }));
            self.leave_rooms(&socket, id, target);
        }
        self.release(id, target);
        let now = self.now;
        if let Some(lobby) = self.lobbies.get_mut(id) {
            lobby.players.shift_remove(target);
            lobby.spectators.shift_remove(target);
            lobby.last_activity = now;
        }
        self.user_lobby.remove(target);
        self.action(id, "PLAYER_KICKED", json!({ "userId": target, "userName": name }));
        self.system_chat(id, &format!("{name} was kicked by the host"));
        log::info("player_kicked", json!({ "lobbyId": id, "targetUserId": target, "byUserId": user }));
        if was_player {
            self.player_removed(id, target);
        }
        Ok(())
    }

    pub(crate) fn on_transfer_host(&mut self, sid: &str, user: &str, data: &Value) -> Handled {
        let of = object(data, "payload")?;
        let (id, target) = (string(of, "lobbyId")?, string(of, "targetUserId")?);
        if !self.hosted(sid, user, id, "Only the host can transfer host.") {
            return Ok(());
        }
        let now = self.now;
        let Some(lobby) = self.lobbies.get_mut(id) else { return Ok(()) };
        let Some(player) = lobby.players.get_mut(target) else {
            self.fail(sid, "NOT_IN_LOBBY", "Target user is not a player in this lobby.");
            return Ok(());
        };
        let (name, ready) = (player.user_name.clone(), player.is_ready);
        player.is_ready = true;
        lobby.host_user_id = target.to_owned();
        lobby.last_activity = now;
        if !ready {
            self.action(id, "PLAYER_READY_CHANGED", json!({ "userId": target, "isReady": true }));
        }
        self.host_passed(id, target, &name);
        Ok(())
    }

    pub(crate) fn on_update_settings(&mut self, sid: &str, user: &str, data: &Value) -> Handled {
        let of = object(data, "payload")?;
        let id = string(of, "lobbyId")?;
        let new = schema::lobby_settings(of.get("settings").ok_or(schema::Invalid("settings"))?)?;
        if !self.hosted(sid, user, id, "Only the host can update settings.") {
            return Ok(());
        }
        let now = self.now;
        let Some(lobby) = self.lobbies.get_mut(id) else { return Ok(()) };
        if lobby.state != LobbyState::Waiting {
            self.fail(sid, "LOBBY_IN_GAME", "Settings can only be changed in the waiting state.");
            return Ok(());
        }
        let s = &mut lobby.settings;
        s.is_public = new.is_public.unwrap_or(s.is_public);
        if let Some(n) = new.max_players {
            s.max_players = n.clamp(2, ABSOLUTE_MAX_PLAYERS);
        }
        if let Some(n) = new.max_spectators {
            s.max_spectators = n.min(MAX_SPECTATORS);
        }
        s.allow_mid_game_join = new.allow_mid_game_join.unwrap_or(s.allow_mid_game_join);
        s.allow_spectator_promotion = new.allow_spectator_promotion.unwrap_or(s.allow_spectator_promotion);
        s.auto_start_threshold = new.auto_start_threshold.unwrap_or(s.auto_start_threshold);
        s.game_duration_override = new.game_duration_override.unwrap_or(s.game_duration_override);
        let settings = json!(s);
        lobby.last_activity = now;
        self.action(id, "SETTINGS_UPDATED", settings);
        Ok(())
    }

    pub(crate) fn on_end_session(&mut self, sid: &str, user: &str, data: &Value) -> Handled {
        let of = object(data, "payload")?;
        let id = own_lobby!(self, sid, user, of, "You are not in a lobby.");
        let Some(lobby) = self.lobbies.get(&id) else { return Ok(()) };
        if lobby.host_user_id != user {
            self.fail(sid, "NOT_HOST", "Only the host can end the session.");
            return Ok(());
        }
        if matches!(lobby.state, LobbyState::SessionResults | LobbyState::Disbanded) {
            return Ok(());
        }
        // What is running stops first: its end must not land on the results.
        self.teardown(&id);
        let now = self.now;
        let Some(lobby) = self.lobbies.get_mut(&id) else { return Ok(()) };
        lobby.state = LobbyState::SessionResults;
        lobby.last_activity = now;
        let mut standings: Vec<(&Player, usize)> = lobby
            .players
            .values()
            .map(|p| {
                (
                    p,
                    lobby
                        .history
                        .iter()
                        .filter(|m| m.standings.first().is_some_and(|s| s.user_id == p.user_id))
                        .count(),
                )
            })
            .collect();
        standings.sort_by(|a, b| b.0.score.total_cmp(&a.0.score));
        let standings: Vec<Value> = standings
            .iter()
            .enumerate()
            .map(|(i, (p, wins))| {
                json!({ "userId": p.user_id, "userName": p.user_name, "totalScore": super::sync::number(p.score),
                    "wins": wins, "rank": i + 1 })
            })
            .collect();
        let history: Vec<Value> = lobby.history.iter().map(match_summary).collect();
        let results = json!({ "standings": standings, "matchHistory": history });
        self.mark_changed(&id);
        self.session_results.insert(id.clone(), results.clone());
        self.emit_lobby(&id, s2c::GAME_SESSION_RESULTS, results);
        let old = self.disband_timers.remove(&id);
        self.disarm(old);
        let key = self.arm(SESSION_RESULTS_DISBAND_DELAY_MS, Timer::Disband(id.clone()));
        self.disband_timers.insert(id, key);
        Ok(())
    }

    // ─── Ready, pick, promotion ──────────────────────────────────

    pub(crate) fn on_toggle_ready(&mut self, sid: &str, user: &str, data: &Value) -> Handled {
        let of = object(data, "payload")?;
        let id = own_lobby!(self, sid, user, of, "You are not in a lobby.");
        let now = self.now;
        let Some(lobby) = self.lobbies.get_mut(&id) else { return Ok(()) };
        let (host, picked) = (lobby.host_user_id.clone(), lobby.selected.is_some());
        let Some(player) = lobby.players.get_mut(user) else {
            self.fail(sid, "NOT_IN_LOBBY", "You are not a player in this lobby.");
            return Ok(());
        };
        if user == host {
            self.fail(sid, "INVALID_PAYLOAD", "Host cannot toggle ready state.");
            return Ok(());
        }
        if !player.is_ready && !picked {
            self.fail(sid, "INVALID_PAYLOAD", "Wait for the host to pick a game first.");
            return Ok(());
        }
        player.is_ready = !player.is_ready;
        let ready = player.is_ready;
        lobby.last_activity = now;
        let threshold = lobby.settings.auto_start_threshold;
        let count = lobby.players.values().filter(|p| p.is_ready).count();
        self.action(&id, "PLAYER_READY_CHANGED", json!({ "userId": user, "isReady": ready }));
        if let Some(threshold) = threshold.filter(|t| count >= *t as usize) {
            self.action(&id, "AUTO_START_TRIGGERED", json!({ "readyCount": count, "threshold": threshold }));
        }
        Ok(())
    }

    pub(crate) fn on_pick(&mut self, sid: &str, user: &str, data: &Value) -> Handled {
        let of = object(data, "payload")?;
        let picked = string(of, "minigameId")?;
        let id = own_lobby!(self, sid, user, of, "You are not in this lobby.");
        let now = self.now;
        let Some(lobby) = self.lobbies.get_mut(&id) else { return Ok(()) };
        if lobby.host_user_id != user {
            self.fail(sid, "NOT_HOST", "Only the host can pick a game.");
            return Ok(());
        }
        if lobby.state != LobbyState::Waiting {
            self.fail(sid, "INVALID_STATE", "Lobby must be in WAITING state.");
            return Ok(());
        }
        let vote = picked == "__vote__";
        let def = minigame(picked);
        if !vote && def.is_none() {
            self.fail(sid, "INVALID_GAME", "Unknown minigame.");
            return Ok(());
        }
        let name = if vote { "Player Vote".to_owned() } else { display_name(picked) };
        let previous = lobby.selected.as_ref().map(|s| s.minigame_id.clone());
        lobby.selected = Some(SelectedGame { minigame_id: picked.to_owned(), display_name: name.clone() });
        lobby.last_activity = now;
        match def.filter(|d| !d.settings.is_empty()) {
            // Reset only when the pick changes.
            Some(def) => {
                if previous.as_deref() != Some(picked) {
                    lobby.pending = Some(default_settings(def.settings));
                }
            }
            None => lobby.pending = None,
        }
        let mut changes = Vec::new();
        if let Some(host) = lobby.players.get_mut(user)
            && !host.is_ready
        {
            host.is_ready = true;
            changes.push((user.to_owned(), true));
        }
        // A changed pick unreadies the others.
        if previous.as_deref().is_some_and(|p| p != picked) {
            let host = lobby.host_user_id.clone();
            for player in lobby.players.values_mut().filter(|p| p.user_id != host && p.is_ready) {
                player.is_ready = false;
                changes.push((player.user_id.clone(), false));
            }
        }
        for (user, ready) in changes {
            self.action(&id, "PLAYER_READY_CHANGED", json!({ "userId": user, "isReady": ready }));
        }
        self.action(&id, "GAME_PICKED", json!({ "minigameId": picked, "displayName": name }));
        Ok(())
    }

    /// Between rounds, a spectator takes a free player slot.
    fn promote(&mut self, id: &str, user: &str) -> Option<String> {
        let score = self.take_departed(id, user);
        let (seat, now) = (self.serial(), self.now);
        let lobby = self.lobbies.get_mut(id)?;
        let s = lobby.spectators.shift_remove(user)?;
        let player = Player {
            user_id: s.user_id.clone(),
            user_name: s.user_name.clone(),
            avatar_url: s.avatar_url,
            socket_id: s.socket_id.clone(),
            is_connected: s.is_connected,
            is_ready: false,
            is_away: false,
            score,
            round_score: 0.0,
            joined_at: s.joined_at,
            last_seen: now,
            seat,
        };
        lobby.players.insert(user.to_owned(), player);
        if let Some(sid) = &s.socket_id {
            self.leave_room(sid, &spectators_room(id));
            self.join_room(sid, players_room(id));
        }
        Some(s.user_name)
    }

    /// For the end of a game: every spectator there is room for.
    pub(crate) fn promote_all(&mut self, id: &str) {
        let waiting: Vec<String> = match self.lobbies.get(id) {
            Some(l) if l.settings.allow_spectator_promotion => l.spectators.keys().cloned().collect(),
            _ => return,
        };
        for user in waiting {
            if self.lobbies.get(id).is_none_or(|l| l.players.len() >= l.settings.max_players as usize) {
                break;
            }
            if let Some(name) = self.promote(id, &user) {
                self.action(id, "SPECTATOR_PROMOTED", json!({ "userId": user, "userName": name }));
            }
        }
    }

    fn between_rounds(&mut self, sid: &str, id: &str) -> bool {
        let state = self.lobbies.get(id).map(|l| l.state);
        if matches!(state, Some(LobbyState::Waiting | LobbyState::RoundResults)) {
            return true;
        }
        self.fail(sid, "LOBBY_IN_GAME", "Promotion is only allowed between rounds.");
        false
    }

    pub(crate) fn on_request_promotion(&mut self, sid: &str, user: &str, data: &Value) -> Handled {
        let of = object(data, "payload")?;
        let id = own_lobby!(self, sid, user, of, "You are not in a lobby.");
        if !self.lobbies.get(&id).is_some_and(|l| l.spectators.contains_key(user)) {
            self.fail(sid, "NOT_IN_LOBBY", "You are not a spectator in this lobby.");
            return Ok(());
        }
        if !self.between_rounds(sid, &id) {
            return Ok(());
        }
        let Some(lobby) = self.lobbies.get(&id) else { return Ok(()) };
        if !lobby.settings.allow_spectator_promotion {
            self.fail(sid, "INVALID_PAYLOAD", "Spectator promotion is disabled.");
            return Ok(());
        }
        if lobby.players.len() >= lobby.settings.max_players as usize {
            self.fail(sid, "LOBBY_FULL", "Player slots are full.");
            return Ok(());
        }
        let now = self.now;
        if let Some(name) = self.promote(&id, user) {
            if let Some(lobby) = self.lobbies.get_mut(&id) {
                lobby.last_activity = now;
            }
            self.action(&id, "SPECTATOR_PROMOTED", json!({ "userId": user, "userName": name }));
            self.system_chat(&id, &format!("{name} joined as a player"));
        }
        Ok(())
    }

    pub(crate) fn on_promote_spectator(&mut self, sid: &str, user: &str, data: &Value) -> Handled {
        let of = object(data, "payload")?;
        let target = string(of, "userId")?;
        let id = own_lobby!(self, sid, user, of, "You are not in a lobby.");
        if self.lobbies.get(&id).is_none_or(|l| l.host_user_id != user) {
            self.fail(sid, "NOT_HOST", "Only the host can promote spectators.");
            return Ok(());
        }
        if !self.between_rounds(sid, &id) {
            return Ok(());
        }
        let Some(lobby) = self.lobbies.get(&id) else { return Ok(()) };
        if !lobby.spectators.contains_key(target) {
            self.fail(sid, "INVALID_PAYLOAD", "That user is not a spectator.");
            return Ok(());
        }
        if lobby.players.len() >= lobby.settings.max_players as usize {
            self.fail(sid, "LOBBY_FULL", "Player slots are full.");
            return Ok(());
        }
        let now = self.now;
        if let Some(name) = self.promote(&id, target) {
            if let Some(lobby) = self.lobbies.get_mut(&id) {
                lobby.last_activity = now;
            }
            self.action(&id, "SPECTATOR_PROMOTED", json!({ "userId": target, "userName": name }));
            self.system_chat(&id, &format!("{name} was promoted by the host"));
        }
        Ok(())
    }

    // ─── The browser of lobbies ──────────────────────────────────

    pub(crate) fn on_browse(&mut self, sid: &str, _user: &str, data: &Value) -> Handled {
        let of = object(data, "payload")?;
        let cursor = schema::opt_string(of, "cursor")?;
        let limit = schema::opt_int(of, "limit", 1, 50)?.unwrap_or(20) as usize;
        let mut public: Vec<&Lobby> =
            self.lobbies.values().filter(|l| l.settings.is_public && l.state != LobbyState::Disbanded).collect();
        public.sort_by_key(|l| std::cmp::Reverse(l.players.len()));
        let start =
            cursor.filter(|c| !c.is_empty()).and_then(|c| public.iter().position(|l| l.id == c)).map_or(0, |i| i + 1);
        let page: Vec<&&Lobby> = public.iter().skip(start).take(limit).collect();
        let next = (page.len() == limit && start + limit < public.len()).then(|| page.last().map(|l| &l.id)).flatten();
        let lobbies: Vec<PublicLobby> = page
            .iter()
            .map(|l| PublicLobby {
                lobby_id: l.id.clone(),
                host_name: l.players.get(&l.host_user_id).map_or("Unknown", |p| &p.user_name).to_owned(),
                player_count: l.players.len() as u32,
                max_players: l.settings.max_players,
                spectator_count: l.spectators.len() as u32,
                state: l.state,
                current_game: l.game.as_ref().map(|g| g.minigame.clone()),
                selected_game: l.selected.as_ref().map(|s| s.display_name.clone()),
                round_number: l.round_number,
            })
            .collect();
        let answer = json!({ "lobbies": lobbies, "nextCursor": next });
        self.emit_sid(sid, s2c::LOBBY_BROWSE_RESULT, answer);
        Ok(())
    }

    // ─── Garbage and disbanding ──────────────────────────────────

    pub(crate) fn collect_lobbies(&mut self) {
        let now = self.now;
        let dead: Vec<String> = self
            .lobbies
            .values()
            .filter(|l| {
                if l.state == LobbyState::Disbanded {
                    return false;
                }
                let gone =
                    !l.players.values().any(|p| p.is_connected) && !l.spectators.values().any(|s| s.is_connected);
                let quiet = now.saturating_sub(l.last_activity);
                let idle = l.state == LobbyState::Waiting && quiet > self.cfg.idle_timeout_ms;
                let expired = gone && quiet > self.cfg.absolute_timeout_ms;
                let empty = gone && quiet > self.cfg.empty_timeout_ms;
                idle || expired || empty
            })
            .map(|l| l.id.clone())
            .collect();
        for id in dead {
            log::info("lobby_gc", json!({ "lobbyId": id }));
            self.disband(&id, "Inactive lobby");
        }
    }

    pub(crate) fn disband(&mut self, id: &str, reason: &str) {
        if !self.lobbies.contains_key(id) {
            return;
        }
        self.teardown(id);
        log::info("lobby_disbanded", json!({ "lobbyId": id, "reason": reason }));
        self.emit_lobby(id, s2c::LOBBY_DISBANDED, json!({ "reason": reason }));
        let Some(lobby) = self.lobbies.shift_remove(id) else { return };
        let members = lobby
            .players
            .values()
            .map(|p| (&p.user_id, &p.socket_id))
            .chain(lobby.spectators.values().map(|s| (&s.user_id, &s.socket_id)));
        for (user, sid) in members {
            if let Some(sid) = sid {
                self.leave_rooms(sid, id, user);
            }
            self.user_lobby.remove(user);
        }
        if let Some(key) = &lobby.channel_key
            && self.channel_lobby.get(key).is_some_and(|l| l == id)
        {
            self.channel_lobby.remove(key);
        }
        if let Some(room) = self.presence.remove(id) {
            for held in room.values() {
                self.disarm(Some(held.timer));
            }
            self.emit_lobby(id, s2c::PEERS_WAITING, Value::Null);
        }
        self.session_results.remove(id);
        self.departed.remove(id);
        self.seq.remove(id);
        self.pending_join.remove(id);
        let disband = self.disband_timers.remove(id);
        self.disarm(disband);
        let spectators = self.spectator_timers.remove(id);
        self.disarm(spectators);
        self.mark_removed(id);
    }
}
