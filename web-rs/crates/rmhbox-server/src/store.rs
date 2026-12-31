//! `lobby-store.ts`: durable lobbies. The same keys and the same JSON as the Node server, so that either can restore
//! what the other saved. Off unless `RMHBOX_DURABLE_LOBBIES=1` and `REDIS_STATE_URL` answers at boot.

use indexmap::IndexMap;
use rmhbox_rules::types::{ChatMessage, LobbySettings, LobbyState, SelectedGame, SettingValues};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};

use crate::hub::{Hub, Lobby, Match, Player, Spectator};
use crate::log;

pub const SAVE_DEBOUNCE_MS: u64 = 500;
pub const LOBBY_STORE_VERSION: u32 = 1;
/// Refreshed on every save.
pub const LOBBY_TTL_SECONDS: u64 = 30 * 60;
pub const LOBBY_KEY_PREFIX: &str = "rmhbox:lobby:";
pub const LOBBY_INDEX_KEY: &str = "rmhbox:lobbies";

/// `z.nullable()`: the field must be there, though it may be `null`.
fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(from: D) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(from)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredPlayer {
    user_id: String,
    user_name: String,
    #[serde(deserialize_with = "present")]
    avatar_url: Option<String>,
    is_ready: bool,
    is_away: bool,
    score: f64,
    round_score: f64,
    joined_at: u64,
    last_seen_at: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredSpectator {
    user_id: String,
    user_name: String,
    #[serde(deserialize_with = "present")]
    avatar_url: Option<String>,
    joined_at: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredSettings {
    is_public: bool,
    max_players: u32,
    max_spectators: u32,
    allow_mid_game_join: bool,
    allow_spectator_promotion: bool,
    #[serde(deserialize_with = "present")]
    auto_start_threshold: Option<u32>,
    #[serde(deserialize_with = "present")]
    game_duration_override: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredLobby {
    pub v: u32,
    pub id: String,
    host_user_id: String,
    settings: StoredSettings,
    players: Vec<StoredPlayer>,
    spectators: Vec<StoredSpectator>,
    state: LobbyState,
    chat: Vec<ChatMessage>,
    created_at: u64,
    last_activity_at: u64,
    #[serde(deserialize_with = "present")]
    selected_game: Option<SelectedGame>,
    match_history: Vec<Match>,
    round_number: u32,
    #[serde(deserialize_with = "present")]
    pending_game_settings: Option<SettingValues>,
    #[serde(deserialize_with = "present")]
    resolved_game_settings: Option<SettingValues>,
    #[serde(deserialize_with = "present")]
    discord_channel_key: Option<String>,
    pub seq: u64,
    saved_at: u64,
}

impl StoredLobby {
    /// None for what is corrupt or of another version.
    pub fn read(raw: &str) -> Option<Self> {
        let stored: Self = serde_json::from_str(raw).ok()?;
        let chat_kinds = stored.chat.iter().all(|c| c.kind == "user" || c.kind == "system");
        let named = !stored.id.is_empty()
            && !stored.host_user_id.is_empty()
            && stored.players.iter().all(|p| !p.user_id.is_empty())
            && stored.spectators.iter().all(|s| !s.user_id.is_empty());
        (stored.v == LOBBY_STORE_VERSION && chat_kinds && named).then_some(stored)
    }
}

/// How a stored lobby comes back, or why not (`planRestore`).
enum Plan {
    Restore(Box<Lobby>, bool),
    Drop(&'static str),
}

fn plan(s: StoredLobby, now: u64) -> Plan {
    if matches!(s.state, LobbyState::SessionResults | LobbyState::Disbanded) {
        return Plan::Drop("ended");
    }
    if s.players.is_empty() {
        return Plan::Drop("empty");
    }
    let cancelled = matches!(
        s.state,
        LobbyState::Instructions | LobbyState::Preloading | LobbyState::Countdown | LobbyState::Playing
    );
    let mut players: IndexMap<String, Player> = s
        .players
        .into_iter()
        .map(|p| {
            let player = Player {
                user_id: p.user_id.clone(),
                user_name: p.user_name,
                avatar_url: p.avatar_url,
                socket_id: None,
                is_connected: false,
                is_ready: p.is_ready,
                is_away: p.is_away,
                score: p.score,
                round_score: 0.0,
                joined_at: p.joined_at,
                last_seen: now,
                seat: 0,
            };
            (p.user_id, player)
        })
        .collect();
    // A host who left between saves: the earliest joined takes over.
    let mut host = s.host_user_id;
    if !players.contains_key(&host)
        && let Some(first) = players.values().min_by_key(|p| p.joined_at)
    {
        host = first.user_id.clone();
    }
    for player in players.values_mut() {
        player.is_ready = player.user_id == host;
    }
    let spectators = s
        .spectators
        .into_iter()
        .map(|p| {
            let spectator = Spectator {
                user_id: p.user_id.clone(),
                user_name: p.user_name,
                avatar_url: p.avatar_url,
                socket_id: None,
                is_connected: false,
                joined_at: p.joined_at,
            };
            (p.user_id, spectator)
        })
        .collect();
    let t = s.settings;
    let lobby = Lobby {
        id: s.id,
        host_user_id: host,
        settings: LobbySettings {
            is_public: t.is_public,
            max_players: t.max_players,
            max_spectators: t.max_spectators,
            allow_mid_game_join: t.allow_mid_game_join,
            allow_spectator_promotion: t.allow_spectator_promotion,
            auto_start_threshold: t.auto_start_threshold,
            game_duration_override: t.game_duration_override,
        },
        players,
        spectators,
        state: LobbyState::Waiting,
        chat: s.chat,
        created_at: s.created_at,
        last_activity: now,
        game: None,
        selected: s.selected_game,
        history: s.match_history,
        round_number: s.round_number,
        pending: if s.state == LobbyState::GameSettings { None } else { s.pending_game_settings },
        resolved: s.resolved_game_settings,
        channel_key: s.discord_channel_key,
    };
    Plan::Restore(Box::new(lobby), cancelled)
}

impl Hub {
    /// `serializeLobby`: all but what is tied to this process.
    pub fn stored(&self, id: &str) -> Option<StoredLobby> {
        let l = self.lobbies.get(id).filter(|l| l.state != LobbyState::Disbanded)?;
        let t = &l.settings;
        Some(StoredLobby {
            v: LOBBY_STORE_VERSION,
            id: l.id.clone(),
            host_user_id: l.host_user_id.clone(),
            settings: StoredSettings {
                is_public: t.is_public,
                max_players: t.max_players,
                max_spectators: t.max_spectators,
                allow_mid_game_join: t.allow_mid_game_join,
                allow_spectator_promotion: t.allow_spectator_promotion,
                auto_start_threshold: t.auto_start_threshold,
                game_duration_override: t.game_duration_override,
            },
            players: l
                .players
                .values()
                .map(|p| StoredPlayer {
                    user_id: p.user_id.clone(),
                    user_name: p.user_name.clone(),
                    avatar_url: p.avatar_url.clone(),
                    is_ready: p.is_ready,
                    is_away: p.is_away,
                    score: p.score,
                    round_score: p.round_score,
                    joined_at: p.joined_at,
                    last_seen_at: p.last_seen,
                })
                .collect(),
            spectators: l
                .spectators
                .values()
                .map(|s| StoredSpectator {
                    user_id: s.user_id.clone(),
                    user_name: s.user_name.clone(),
                    avatar_url: s.avatar_url.clone(),
                    joined_at: s.joined_at,
                })
                .collect(),
            state: l.state,
            chat: l.chat.clone(),
            created_at: l.created_at,
            last_activity_at: l.last_activity,
            selected_game: l.selected.clone(),
            match_history: l.history.clone(),
            round_number: l.round_number,
            pending_game_settings: l.pending.clone(),
            resolved_game_settings: l.resolved.clone(),
            discord_channel_key: l.channel_key.clone(),
            seq: self.seq.get(id).copied().unwrap_or(0),
            saved_at: self.now,
        })
    }

    /// Every lobby, for the last write before the process goes.
    pub fn stored_all(&self) -> Vec<StoredLobby> {
        self.lobbies.keys().filter_map(|id| self.stored(id)).collect()
    }

    /// Reads stored entries back before the server listens. Returns the ids to delete from the store.
    pub fn restore(&mut self, entries: Vec<(String, Option<String>)>) -> Vec<String> {
        let mut dropped = Vec::new();
        for (id, raw) in entries {
            let stored = raw.as_deref().and_then(StoredLobby::read).filter(|s| s.id == id);
            let Some(stored) = stored else {
                log::warn("durable_lobby_corrupt", json!({ "lobbyId": id }));
                dropped.push(id);
                continue;
            };
            let seq = stored.seq;
            match plan(stored, self.now) {
                Plan::Drop(reason) => {
                    log::info("durable_lobby_not_restored", json!({ "lobbyId": id, "reason": reason }));
                    dropped.push(id);
                }
                Plan::Restore(lobby, cancelled) => {
                    if self.restore_lobby(*lobby, seq, cancelled) {
                        // Restoring changed it: write the new shape back.
                        self.mark_changed(&id);
                    } else {
                        log::warn("durable_lobby_not_restored", json!({ "lobbyId": id, "reason": "conflict" }));
                        dropped.push(id);
                    }
                }
            }
        }
        dropped
    }
}

/// The store on Redis.
#[derive(Clone)]
pub struct RedisStore {
    conn: redis::aio::MultiplexedConnection,
}

impl RedisStore {
    /// None when the feature is off or the store does not answer: the server must always start.
    pub async fn open() -> Option<Self> {
        if std::env::var("RMHBOX_DURABLE_LOBBIES").ok().as_deref() != Some("1") {
            return None;
        }
        let Some(url) = std::env::var("REDIS_STATE_URL").ok().filter(|u| !u.is_empty()) else {
            log::info("durable_lobbies_disabled", json!({ "reason": "REDIS_STATE_URL unset" }));
            return None;
        };
        match connect(&url).await {
            Ok(conn) => {
                log::info("durable_lobbies_enabled", Value::Null);
                Some(Self { conn })
            }
            Err(error) => {
                log::warn(
                    "durable_lobbies_unavailable",
                    json!({ "error": error,
                    "fallback": "in-memory lobbies (lost on restart)" }),
                );
                None
            }
        }
    }

    pub async fn save(&self, entries: &[StoredLobby]) -> Result<(), redis::RedisError> {
        if entries.is_empty() {
            return Ok(());
        }
        let mut pipe = redis::pipe();
        pipe.atomic();
        for entry in entries {
            let body = serde_json::to_string(entry).unwrap_or_default();
            let key = format!("{LOBBY_KEY_PREFIX}{}", entry.id);
            pipe.cmd("SET").arg(key).arg(body).arg("EX").arg(LOBBY_TTL_SECONDS).ignore();
            pipe.cmd("SADD").arg(LOBBY_INDEX_KEY).arg(&entry.id).ignore();
        }
        pipe.query_async(&mut self.conn.clone()).await
    }

    pub async fn remove(&self, id: &str) -> Result<(), redis::RedisError> {
        redis::pipe()
            .atomic()
            .cmd("DEL")
            .arg(format!("{LOBBY_KEY_PREFIX}{id}"))
            .ignore()
            .cmd("SREM")
            .arg(LOBBY_INDEX_KEY)
            .arg(id)
            .ignore()
            .query_async(&mut self.conn.clone())
            .await
    }

    /// Each indexed id with its JSON; an id whose key has expired is pruned.
    pub async fn load(&self) -> Result<Vec<(String, Option<String>)>, redis::RedisError> {
        let mut conn = self.conn.clone();
        let ids: Vec<String> = redis::cmd("SMEMBERS").arg(LOBBY_INDEX_KEY).query_async(&mut conn).await?;
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let keys: Vec<String> = ids.iter().map(|id| format!("{LOBBY_KEY_PREFIX}{id}")).collect();
        let raws: Vec<Option<String>> = redis::cmd("MGET").arg(keys).query_async(&mut conn).await?;
        let mut out = Vec::new();
        for (id, raw) in ids.into_iter().zip(raws) {
            match raw {
                Some(raw) => out.push((id, Some(raw))),
                None => {
                    let _: () = redis::cmd("SREM").arg(LOBBY_INDEX_KEY).arg(id).query_async(&mut conn).await?;
                }
            }
        }
        Ok(out)
    }
}

/// One bounded attempt at a Redis plane.
pub async fn connect(url: &str) -> Result<redis::aio::MultiplexedConnection, String> {
    let client = redis::Client::open(url).map_err(|e| e.to_string())?;
    match tokio::time::timeout(std::time::Duration::from_secs(3), client.get_multiplexed_async_connection()).await {
        Ok(Ok(conn)) => Ok(conn),
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => Err("connect timeout".into()),
    }
}
