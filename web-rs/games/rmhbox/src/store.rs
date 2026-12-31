//! `lib/rmhbox/store.ts`: the lobby as the server's snapshots and numbered changes make it.

use kit::json::{self, Raw};
use rmhbox_rules::types::{ChatMessage, LobbyState, LobbyView, PlayerInfo, SelectedGame, SpectatorInfo, TimerSnapshot};
use serde::{Deserialize, Serialize};

use crate::wire::{Action, Change, LobbyPatch, SpectatorTarget, Val, Values};

pub const SETTINGS_KEY: &str = "rmhbox-settings";

/// `RMHboxUserSettings`, kept on the device.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UserSettings {
    pub master_volume: f64,
    pub sfx_volume: f64,
    pub music_volume: f64,
    pub show_chat: bool,
    pub chat_position: String,
    pub theme: String,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            master_volume: 0.7,
            sfx_volume: 0.8,
            music_volume: 0.5,
            show_chat: true,
            chat_position: "right".into(),
            theme: "light".into(),
        }
    }
}

/// How zustand's `persist` writes it.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Persisted {
    pub state: PersistedState,
    pub version: u32,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PersistedState {
    pub settings: UserSettings,
}

pub struct SettingsState {
    pub minigame_id: String,
    pub display_name: String,
    pub values: Values,
    /// Before the game (`lobby`), or in the phase after a vote.
    pub in_lobby: bool,
}

/// What a minigame's defaults are, by its schema.
pub fn defaults(id: &str) -> Values {
    rmhbox_rules::minigame(id)
        .map(|game| game.settings.iter().map(|s| (s.key.to_owned(), Val::of(&s.default))).collect())
        .unwrap_or_default()
}

fn lobby_settings(id: &str, name: &str) -> Option<SettingsState> {
    let game = rmhbox_rules::minigame(id).filter(|g| !g.settings.is_empty())?;
    Some(SettingsState {
        minigame_id: game.id.into(),
        display_name: name.to_owned(),
        values: defaults(id),
        in_lobby: true,
    })
}

#[derive(Default)]
pub struct Store {
    pub lobby: Option<LobbyView<Raw>>,
    pub last_seq: i64,
    /// The last `game:state_snapshot`, for a game whose screen comes after it.
    pub game_state: Option<String>,
    pub timer: Option<TimerSnapshot>,
    /// The game's own round, and of how many (0: turns without end).
    pub round: Option<(i64, i64)>,
    pub settings: Option<SettingsState>,
    pub target: Option<SpectatorTarget>,
    pub score: Option<f64>,
}

impl Store {
    /// `leaveLobby`.
    pub fn leave(&mut self) {
        *self = Store { last_seq: -1, ..Store::default() };
    }

    /// `applyFullSync`.
    pub fn sync(&mut self, lobby: LobbyView<Raw>) {
        self.last_seq = lobby.seq as i64;
        self.timer = lobby.timer;
        if let Some(game) = &lobby.selected_game
            && lobby.state == LobbyState::Waiting
            && let Some(settings) = lobby_settings(&game.minigame_id, &game.display_name)
        {
            self.settings = Some(settings);
        }
        self.lobby = Some(lobby);
    }

    /// `applyAction`: false for one that is old.
    pub fn apply(&mut self, action: &Action) -> bool {
        let Some(seq) = action.seq else { return false };
        if seq <= self.last_seq {
            return false;
        }
        self.last_seq = seq;
        if self.lobby.is_some() {
            let data: Change = json::read(&action.payload.0).unwrap_or_default();
            self.change(&action.kind, &action.payload.0, data);
        }
        true
    }

    fn change(&mut self, kind: &str, raw: &str, data: Change) {
        let Some(lobby) = self.lobby.as_mut() else { return };
        let player = |id: String, name: String, avatar: Option<String>| PlayerInfo {
            user_id: id,
            user_name: name,
            avatar_url: avatar,
            is_connected: true,
            is_ready: false,
            is_away: false,
            score: 0.0,
            round_score: 0.0,
            is_host: false,
        };
        let one = |players: &mut Vec<PlayerInfo>, id: &str, change: &dyn Fn(&mut PlayerInfo)| {
            players.iter_mut().filter(|p| p.user_id == id).for_each(change);
        };
        match kind {
            "PLAYER_JOINED" => {
                lobby.players.push(player(data.user_id, data.user_name.unwrap_or_default(), data.avatar_url));
            }
            "PLAYER_LEFT" | "PLAYER_KICKED" => lobby.players.retain(|p| p.user_id != data.user_id),
            "SPECTATOR_JOINED" => lobby.spectators.push(SpectatorInfo {
                user_id: data.user_id,
                user_name: data.user_name.unwrap_or_default(),
                avatar_url: data.avatar_url,
                is_connected: true,
            }),
            "SPECTATOR_LEFT" => lobby.spectators.retain(|s| s.user_id != data.user_id),
            "SPECTATOR_PROMOTED" => {
                let seat = lobby.spectators.iter().find(|s| s.user_id == data.user_id);
                let seat = match seat {
                    Some(s) => player(s.user_id.clone(), s.user_name.clone(), s.avatar_url.clone()),
                    None => {
                        player(data.user_id.clone(), data.user_name.clone().unwrap_or_else(|| "Player".into()), None)
                    }
                };
                if data.user_id == lobby.my_user_id {
                    lobby.my_role = "player".into();
                }
                lobby.spectators.retain(|s| s.user_id != data.user_id);
                if !lobby.players.iter().any(|p| p.user_id == data.user_id) {
                    lobby.players.push(seat);
                }
            }
            "HOST_TRANSFERRED" => {
                lobby.players.iter_mut().for_each(|p| p.is_host = p.user_id == data.new_host_user_id);
                lobby.host_user_id = data.new_host_user_id;
            }
            "SETTINGS_UPDATED" => {
                let patch: LobbyPatch = json::read(raw).unwrap_or_default();
                let s = &mut lobby.settings;
                s.is_public = patch.is_public.unwrap_or(s.is_public);
                s.max_players = patch.max_players.unwrap_or(s.max_players);
                s.max_spectators = patch.max_spectators.unwrap_or(s.max_spectators);
                s.allow_mid_game_join = patch.allow_mid_game_join.unwrap_or(s.allow_mid_game_join);
                s.allow_spectator_promotion = patch.allow_spectator_promotion.unwrap_or(s.allow_spectator_promotion);
            }
            "PLAYER_READY_CHANGED" => one(&mut lobby.players, &data.user_id, &|p| p.is_ready = data.is_ready),
            "STATE_CHANGED" => {
                let Some(state) = data.state else { return };
                lobby.state = state;
                if state == LobbyState::Waiting {
                    lobby.current_game = None;
                    (self.timer, self.round, self.settings, self.score) = (None, None, None, None);
                    return;
                }
                if matches!(state, LobbyState::Instructions | LobbyState::Playing) {
                    self.settings = None;
                }
                // A new game is on its way: the last one's state is not this one's.
                if matches!(state, LobbyState::Instructions | LobbyState::Preloading | LobbyState::Countdown) {
                    (self.game_state, self.round, self.score) = (None, None, None);
                }
            }
            "CHAT_MESSAGE" => lobby.chat.push(ChatMessage {
                id: data.id,
                user_id: data.user_id,
                user_name: data.user_name.unwrap_or_default(),
                content: data.content,
                timestamp: data.timestamp,
                kind: data.kind.unwrap_or_else(|| "user".into()),
            }),
            "PLAYER_CONNECTED" => one(&mut lobby.players, &data.user_id, &|p| p.is_connected = true),
            "PLAYER_DISCONNECTED" => one(&mut lobby.players, &data.user_id, &|p| p.is_connected = false),
            "PLAYER_AWAY_CHANGED" => one(&mut lobby.players, &data.user_id, &|p| p.is_away = data.is_away),
            "GAME_SELECTED" => lobby.current_game = data.game,
            "GAME_PICKED" => {
                self.settings = lobby_settings(&data.minigame_id, &data.display_name);
                lobby.selected_game =
                    Some(SelectedGame { minigame_id: data.minigame_id, display_name: data.display_name });
            }
            "TIMER_START" => {
                let total = data.total_duration as i64;
                let remaining = data.time_remaining.unwrap_or(0.0) as i64;
                let infinite = total == -1;
                self.timer = Some(TimerSnapshot {
                    total,
                    remaining,
                    paused: false,
                    infinite,
                    show_skip: infinite && data.show_skip.unwrap_or(true),
                });
            }
            "TIMER_TICK" => {
                let Some(time) = data.time_remaining.filter(|t| *t >= 0.0).map(|t| t as i64) else { return };
                match &mut self.timer {
                    Some(timer) => timer.remaining = time,
                    None => {
                        self.timer = Some(TimerSnapshot {
                            total: time,
                            remaining: time,
                            paused: false,
                            infinite: false,
                            show_skip: false,
                        });
                    }
                }
            }
            "TIMER_PAUSED" | "TIMER_RESUMED" => {
                let paused = kind == "TIMER_PAUSED";
                let had = self.timer.map(|t| t.remaining);
                let remaining = data.time_remaining.map(|t| t as i64).or(had).unwrap_or(0);
                match &mut self.timer {
                    Some(timer) => (timer.remaining, timer.paused) = (remaining, paused),
                    None => {
                        self.timer = Some(TimerSnapshot {
                            total: remaining,
                            remaining,
                            paused,
                            infinite: false,
                            show_skip: false,
                        });
                    }
                }
            }
            "MINIGAME_ROUND" => self.round = Some((data.current, data.total)),
            _ => {}
        }
    }
}
