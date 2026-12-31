//! `state-sync.ts` and `reconnection.ts`: the numbered actions, the snapshots and a member who comes back.

use rmhbox_rules::types::{PlayerInfo, SpectatorInfo, SpectatorMode, TimerSnapshot};
use rmhbox_rules::{MINIGAMES, s2c};
use serde_json::{Value, json};

use super::{Hub, Match, lobby_room, member_room, players_room, spectators_room};
use crate::log;
use rmhbox_rules::types::LobbyState;

pub(crate) fn display_name(id: &str) -> String {
    MINIGAMES.iter().find(|g| g.id == id).map_or_else(|| id.to_owned(), |g| g.display_name.to_owned())
}

/// A whole number as `JSON.stringify` writes one.
pub fn number(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 9e15 { json!(n as i64) } else { json!(n) }
}

pub(crate) fn match_summary(m: &Match) -> Value {
    json!({
        "matchId": format!("{}-{}", m.minigame_id, m.round_number),
        "minigameId": m.minigame_id,
        "minigameDisplayName": display_name(&m.minigame_id),
        "playerCount": m.standings.len(),
        "winnerUserName": m.standings.first().map(|s| &s.user_name),
        "rankings": m.standings,
        "durationMs": m.ended_at.saturating_sub(m.started_at),
        "playedAt": m.started_at,
    })
}

/// What of a snapshot is the same for every member.
pub(crate) struct Shared {
    players: Value,
    spectators: Value,
    history: Value,
    seq: u64,
    /// The spectators' view of the game, made once.
    spectator_game: Option<Value>,
}

impl Hub {
    /// `broadcastAction`: the lobby's next number on it.
    pub(crate) fn action(&mut self, id: &str, kind: &str, payload: Value) {
        let mut seq = self.seq.get(id).copied().unwrap_or(0) + 1;
        if self.lobbies.contains_key(id) {
            self.seq.insert(id.to_owned(), seq);
            // A countdown tick changes nothing worth saving.
            if kind != "TIMER_TICK" {
                self.mark_changed(id);
            }
        } else {
            seq = 1;
        }
        let full = json!({ "type": kind, "payload": payload, "seq": seq, "timestamp": self.now });
        self.emit_lobby(id, s2c::GAME_ACTION, full);
    }

    pub(crate) fn state_changed(&mut self, id: &str, state: &str) {
        self.action(id, "STATE_CHANGED", json!({ "state": state }));
    }

    pub(crate) fn shared_parts(&self, id: &str) -> Option<Shared> {
        let lobby = self.lobbies.get(id)?;
        let players: Vec<PlayerInfo> = lobby
            .players
            .values()
            .map(|p| PlayerInfo {
                user_id: p.user_id.clone(),
                user_name: p.user_name.clone(),
                avatar_url: p.avatar_url.clone(),
                is_connected: p.is_connected,
                is_ready: p.is_ready,
                is_away: p.is_away,
                score: p.score,
                round_score: p.round_score,
                is_host: p.user_id == lobby.host_user_id,
            })
            .collect();
        let spectators: Vec<SpectatorInfo> = lobby
            .spectators
            .values()
            .map(|s| SpectatorInfo {
                user_id: s.user_id.clone(),
                user_name: s.user_name.clone(),
                avatar_url: s.avatar_url.clone(),
                is_connected: s.is_connected,
            })
            .collect();
        Some(Shared {
            players: json!(players),
            spectators: json!(spectators),
            history: lobby.history.iter().map(match_summary).collect(),
            seq: self.seq.get(id).copied().unwrap_or(0),
            spectator_game: None,
        })
    }

    /// `buildClientState`: the one way lobby state leaves.
    pub(crate) fn client_state(&mut self, id: &str, user: &str, shared: &mut Shared) -> Value {
        let is_player = self.lobbies.get(id).is_some_and(|l| l.players.contains_key(user));
        let mut game_state = json!({});
        let mut mode: Option<SpectatorMode> = None;
        let running = self.lobbies.get(id).and_then(|l| l.game.as_ref()).is_some_and(|g| g.host.is_some());
        if running {
            mode = self.call(id, |g, _| g.spectator_mode());
            if is_player {
                game_state = self.call(id, |g, cx| g.state_for_player(user, cx)).unwrap_or_else(|| json!({}));
            } else {
                if shared.spectator_game.is_none() {
                    shared.spectator_game = self.call(id, |g, cx| g.state_for_spectator(cx));
                }
                game_state = shared.spectator_game.clone().unwrap_or_else(|| json!({}));
            }
            if !game_state.is_object() && !game_state.is_array() {
                game_state = json!({});
            }
        }
        let timer = self.timer_snapshot(id);
        let Some(lobby) = self.lobbies.get(id) else { return Value::Null };
        let current = lobby.game.as_ref().map(|game| {
            let phase = match lobby.state {
                LobbyState::Instructions => "instructions",
                LobbyState::Preloading => "preloading",
                LobbyState::Countdown => "countdown",
                LobbyState::RoundResults => "results",
                _ => "playing",
            };
            json!({
                "minigameId": game.minigame,
                "displayName": display_name(&game.minigame),
                "phase": phase,
                "timeRemaining": null,
                "publicState": game_state,
                "privateState": {},
                "spectatorMode": mode,
            })
        });
        json!({
            "lobbyId": lobby.id,
            "hostUserId": lobby.host_user_id,
            "state": lobby.state,
            "settings": lobby.settings,
            "players": shared.players,
            "spectators": shared.spectators,
            "currentGame": current,
            "selectedGame": lobby.selected,
            "roundNumber": lobby.round_number,
            "chat": lobby.chat,
            "myRole": if is_player { "player" } else { "spectator" },
            "myUserId": user,
            "seq": shared.seq,
            "matchHistory": shared.history,
            "timer": timer,
        })
    }

    pub(crate) fn snapshot_to(&mut self, sid: &str, id: &str, user: &str) {
        if let Some(mut shared) = self.shared_parts(id) {
            let state = self.client_state(id, user, &mut shared);
            self.emit_sid(sid, s2c::LOBBY_STATE_SNAPSHOT, state);
        }
    }

    fn timer_snapshot(&mut self, id: &str) -> Option<TimerSnapshot> {
        let lobby = self.lobbies.get(id)?;
        if lobby.state == LobbyState::Playing {
            return self.call(id, |_, cx| cx.timer_snapshot())?;
        }
        self.lifecycles.get(id)?.timer_snapshot()
    }

    /// `sendFullSyncToAll`.
    fn sync_all(&mut self, id: &str) {
        let Some(mut shared) = self.shared_parts(id) else { return };
        let Some(lobby) = self.lobbies.get(id) else { return };
        let members: Vec<String> = lobby
            .players
            .values()
            .filter(|p| p.is_connected && p.socket_id.is_some())
            .map(|p| p.user_id.clone())
            .chain(
                lobby
                    .spectators
                    .values()
                    .filter(|s| s.is_connected && s.socket_id.is_some())
                    .map(|s| s.user_id.clone()),
            )
            .collect();
        for user in members {
            let state = self.client_state(id, &user, &mut shared);
            self.emit_room(&member_room(id, &user), s2c::LOBBY_STATE_SNAPSHOT, state);
        }
    }

    /// `broadcastFullSync`: at a change of phase, which is also a save point.
    pub(crate) fn full_sync(&mut self, id: &str) {
        if self.lobbies.contains_key(id) {
            self.sync_all(id);
            self.mark_changed(id);
        }
    }

    pub(crate) fn heartbeat(&mut self) {
        let playing: Vec<String> =
            self.lobbies.iter().filter(|(_, l)| l.state == LobbyState::Playing).map(|(id, _)| id.clone()).collect();
        for id in playing {
            self.sync_all(&id);
        }
    }

    // ─── Reconnection ────────────────────────────────────────────

    pub(crate) fn attempt_reconnect(&mut self, sid: &str) {
        let Some(who) = self.conns.get(sid).cloned() else { return };
        let user = who.user_id.as_str();
        let Some(id) = self.user_lobby.get(user).filter(|id| self.lobbies.contains_key(*id)).cloned() else {
            self.emit_sid(sid, s2c::NOT_IN_LOBBY, json!({ "userId": user }));
            return;
        };
        let now = self.now;
        let Some(lobby) = self.lobbies.get_mut(&id) else { return };
        let is_player = lobby.players.contains_key(user);
        let (old, member_name) = if let Some(p) = lobby.players.get_mut(user) {
            p.is_connected = true;
            p.last_seen = now;
            (p.socket_id.replace(sid.to_owned()), p.user_name.clone())
        } else if let Some(s) = lobby.spectators.get_mut(user) {
            s.is_connected = true;
            (s.socket_id.replace(sid.to_owned()), s.user_name.clone())
        } else {
            return;
        };
        if let Some(old) = old.filter(|old| old != sid)
            && self.conns.contains_key(&old)
        {
            self.fail(&old, "DUPLICATE_SESSION", "Connected from another device");
            self.close_socket(&old);
            log::info(
                "duplicate_session_disconnected",
                json!({ "userId": user, "oldSocketId": old, "newSocketId": sid }),
            );
        }
        self.cancel_grace(user);
        self.join_room(sid, lobby_room(&id));
        self.join_room(sid, if is_player { players_room(&id) } else { spectators_room(&id) });
        self.join_room(sid, member_room(&id, user));
        self.snapshot_to(sid, &id, user);
        let waiting = self.waiting(&id);
        self.emit_sid(sid, s2c::PEERS_WAITING, waiting);

        let playing = self.lobbies.get(&id).is_some_and(|l| l.state == LobbyState::Playing);
        if playing && self.lobbies.get(&id).and_then(|l| l.game.as_ref()).is_some_and(|g| g.host.is_some()) {
            let target = (!is_player).then(|| self.spectator_target(&id, user)).flatten();
            if let Some(state) =
                self.call(&id, |g, cx| g.reconnection_snapshot(user, !is_player, target.as_deref(), cx))
            {
                self.emit_sid(sid, s2c::GAME_STATE_SNAPSHOT, state);
            }
            if is_player {
                self.drive(&id, super::coordinator::Fault::Log, |g, cx| g.player_reconnect(user, cx));
            } else if self.call(&id, |g, _| g.spectator_mode()) == Some(SpectatorMode::CompetitiveIndividual) {
                self.send_target(sid, &id, target.as_deref());
            }
        }
        // Vote, instructions, results and the like go out once: the current one again.
        if self.lobbies.get(&id).is_some_and(|l| l.state != LobbyState::Playing) {
            self.resync(&id, user, sid);
        }
        self.action(&id, "PLAYER_CONNECTED", json!({ "userId": user, "userName": member_name }));
        self.system_chat(&id, &format!("{} reconnected", who.user_name));
        log::info(
            "player_reconnected",
            json!({ "userId": user, "userName": who.user_name, "lobbyId": id, "socketId": sid }),
        );
    }
}
