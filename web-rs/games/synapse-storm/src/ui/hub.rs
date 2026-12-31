//! The hub's side of a match (`engine/multiplayerClient.ts`, `MultiplayerProvider.tsx`): the same events with the same
//! data, both ways, and the events of the server (`server/handlers.ts`).

use kit::{Cx, Live, json};
use serde::{Deserialize, Serialize};

use super::{Msg, Storm, Top};
use crate::engine::run::{Match, Stats};
use crate::engine::types::Flags;

const USER_ID: &str = "ss_mp_userId";
pub const DISPLAY_NAME: &str = "ss_mp_displayName";
const LOBBY_CODE: &str = "ss_mp_lobbyCode";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Conn {
    #[default]
    Disconnected,
    Connecting,
    Connected,
    Reconnecting,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Player {
    pub id: String,
    pub user_id: String,
    pub display_name: String,
    pub is_ready: bool,
    pub is_host: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Lobby {
    pub code: String,
    pub players: Vec<Player>,
    pub host_user_id: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Entry {
    pub user_id: String,
    pub display_name: String,
    pub score: f64,
    pub max_combo: i64,
    pub puzzles_solved: i64,
    pub puzzles_missed: i64,
    pub finished: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MatchStart {
    pub match_id: String,
    pub seed: f64,
    pub start_at: f64,
    pub status: String,
    pub leaderboard: Vec<Entry>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Board {
    leaderboard: Vec<Entry>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Heard {
    countdown_ends_at: f64,
    server_time: f64,
    client_time: f64,
    message: String,
}

#[derive(Clone, Debug, Default)]
pub struct Playing {
    pub id: String,
    pub finished: bool,
}

#[derive(Default)]
pub struct Mp {
    pub conn: Conn,
    joined_socket: bool,
    /// Kept to be sent once there is a connection.
    queue: Vec<(&'static str, Out)>,
    pub lobby: Option<Lobby>,
    pub match_: Option<Playing>,
    pub board: Vec<Entry>,
    /// When the match starts, by the hub's clock.
    pub countdown: Option<f64>,
    ticking: bool,
    pub error: Option<String>,
    pub name: String,
    /// What is sent as `userId`. The hub does not believe it, and names a player by the session or the connection.
    user_id: String,
    /// Which player of the lobby this one is.
    pub me: String,
    finding_me: bool,
    code: Option<String>,
    offset: f64,
    /// Whether the callsign is done.
    pub choosing: bool,
    pub join_code: String,
    game_started: bool,
    match_started: bool,
}

/// What goes out: each event has some of these.
#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Out {
    #[serde(skip_serializing_if = "Option::is_none")]
    client_time: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    match_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    score: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_combo: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    puzzles_solved: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    puzzles_missed: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    user_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    display_name: Option<String>,
}

fn random_id(cx: &mut Cx<Msg>) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut id = "guest-".to_owned();
    for _ in 0..8 {
        id.push(DIGITS[(cx.random() * 36.0) as usize % 36] as char);
    }
    let mut time = cx.clock as u64;
    let mut digits = Vec::new();
    while time > 0 {
        digits.push(DIGITS[(time % 36) as usize] as char);
        time /= 36;
    }
    id.extend(digits.iter().rev());
    id
}

impl Storm {
    /// The multiplayer screens open: who this device is, and the name it used.
    pub fn open_multiplayer(&mut self, cx: &mut Cx<Msg>) {
        self.top = Top::Multi;
        self.mp = Mp { name: self.stored_name.clone(), ..Mp::default() };
        self.mp.user_id = match self.stored_id.clone() {
            Some(id) => id,
            None => {
                let id = random_id(cx);
                cx.store(USER_ID, &id);
                self.stored_id = Some(id.clone());
                id
            }
        };
        // The member's own id is what the hub seats them by.
        self.mp.me = self.user_id.clone().unwrap_or_default();
    }

    /// Back to the game's own menu, and off the hub.
    pub fn leave_multiplayer(&mut self, cx: &mut Cx<Msg>) {
        cx.leave();
        cx.forget(LOBBY_CODE);
        self.mp = Mp::default();
        self.top = Top::Main;
        self.reset_run(cx);
        self.run.mp = None;
        self.show_menu(cx);
    }

    fn mine(&self) -> Out {
        Out { user_id: Some(self.mp.user_id.clone()), display_name: Some(self.mp.name.clone()), ..Out::default() }
    }

    fn in_lobby(&self) -> Out {
        Out { code: Some(self.mp.code.clone()), user_id: Some(self.mp.user_id.clone()), ..Out::default() }
    }

    /// Sent now, or kept for when there is a connection.
    fn say(&mut self, name: &'static str, data: Out, cx: &mut Cx<Msg>) {
        if self.mp.conn == Conn::Connected {
            cx.emit(name, &data);
        } else if self.mp.joined_socket {
            self.mp.queue.push((name, data));
        }
    }

    pub fn connect(&mut self, cx: &mut Cx<Msg>) {
        if !self.mp.joined_socket {
            self.mp.joined_socket = true;
            self.mp.conn = Conn::Connecting;
            cx.join("/socket/", Msg::Heard);
        }
    }

    pub fn create_lobby(&mut self, cx: &mut Cx<Msg>) {
        self.mp.finding_me = true;
        let data = self.mine();
        self.say("ss:createLobby", data, cx);
    }

    pub fn join_lobby(&mut self, code: &str, cx: &mut Cx<Msg>) {
        self.mp.code = Some(code.to_owned());
        cx.store(LOBBY_CODE, code);
        self.mp.finding_me = true;
        let data = Out { code: Some(self.mp.code.clone()), ..self.mine() };
        self.say("ss:joinLobby", data, cx);
    }

    pub fn leave_lobby(&mut self, cx: &mut Cx<Msg>) {
        let data = self.in_lobby();
        self.say("ss:leaveLobby", data, cx);
        self.mp.code = None;
        cx.forget(LOBBY_CODE);
        self.mp.lobby = None;
        self.mp.match_ = None;
        self.mp.board.clear();
        self.mp.countdown = None;
        // The menu is drawn anew: the callsign is asked again.
        self.mp.choosing = false;
        self.mp.join_code.clear();
        self.matches.shown = false;
        self.after_match(cx);
    }

    pub fn toggle_ready(&mut self, cx: &mut Cx<Msg>) {
        let data = self.in_lobby();
        self.say("ss:toggleReady", data, cx);
    }

    pub fn start_match(&mut self, cx: &mut Cx<Msg>) {
        let data = self.in_lobby();
        self.say("ss:startMatch", data, cx);
        if self.sound.music_volume > 0.0 {
            super::browser::music_unlock();
        }
    }

    pub fn return_to_lobby(&mut self, cx: &mut Cx<Msg>) {
        let data = self.in_lobby();
        self.say("ss:returnToLobby", data, cx);
    }

    fn report(&self, stats: Stats) -> Option<Out> {
        let playing = self.mp.match_.as_ref()?;
        Some(Out {
            match_id: Some(playing.id.clone()),
            score: Some(stats.score),
            max_combo: Some(stats.max_combo),
            puzzles_solved: Some(stats.puzzles_solved),
            puzzles_missed: Some(stats.puzzles_missed),
            ..self.mine()
        })
    }

    pub fn send_score(&mut self, stats: Stats, cx: &mut Cx<Msg>) {
        // A running report that cannot go is not kept: the next one says more.
        if let Some(data) = self.report(stats)
            && self.mp.conn == Conn::Connected
        {
            cx.emit("ss:scoreUpdate", &data);
        }
    }

    pub fn send_finish(&mut self, stats: Stats, cx: &mut Cx<Msg>) {
        if let Some(data) = self.report(stats) {
            self.say("ss:finishMatch", data, cx);
        }
    }

    pub fn server_time(&self, cx: &Cx<Msg>) -> f64 {
        cx.clock + self.mp.offset
    }

    pub fn countdown_step(&mut self, cx: &mut Cx<Msg>) {
        let Some(ends) = self.mp.countdown else {
            self.mp.ticking = false;
            return;
        };
        if ends - self.server_time(cx) <= 0.0 {
            self.mp.countdown = None;
            self.mp.ticking = false;
        } else {
            cx.later(100.0, Msg::Countdown);
        }
    }

    /// Whether this match's own game is under way or over.
    pub fn match_running(&self) -> bool {
        self.mp.match_.as_ref().is_some_and(|m| !m.finished)
    }

    fn started(&mut self, start: MatchStart, cx: &mut Cx<Msg>) {
        self.mp.board = start.leaderboard;
        self.mp.countdown = None;
        let finished = start.status == "FINISHED";
        self.mp.match_ = Some(Playing { id: start.match_id, finished });
        if start.status == "RUNNING" && !self.mp.game_started {
            self.mp.game_started = true;
            self.mp.match_started = true;
            self.flags = Flags::default();
            self.run.assist = Flags::default();
            self.run.mp = Some(Match { seed: start.seed as i64, start_at: start.start_at });
            self.begin(None, cx);
        }
    }

    /// Back in the lobby after a match: its board is cleared away.
    fn after_match(&mut self, cx: &mut Cx<Msg>) {
        self.mp.game_started = false;
        if std::mem::take(&mut self.mp.match_started) {
            self.reset_run(cx);
        }
    }

    pub fn heard(&mut self, live: Live, cx: &mut Cx<Msg>) {
        if self.top != Top::Multi {
            return;
        }
        match live {
            Live::Connected { .. } => {
                self.mp.conn = Conn::Connected;
                cx.emit("ss:timeSync", &Out { client_time: Some(cx.clock), ..Out::default() });
                // The hub keys a seat by the connection, which is new: join again.
                if let Some(code) = self.mp.code.clone() {
                    // One kept for sending would be the same join twice.
                    self.mp.queue.retain(|(name, _)| *name != "ss:joinLobby");
                    self.join_lobby(&code, cx);
                }
                for (name, data) in std::mem::take(&mut self.mp.queue) {
                    cx.emit(name, &data);
                }
                if let Some(code) = self.invite.take() {
                    self.join_lobby(&code.to_uppercase(), cx);
                }
            }
            Live::Lost => self.mp.conn = Conn::Reconnecting,
            Live::Event(name, data) => self.event(&name, &data, cx),
        }
    }

    fn event(&mut self, name: &str, data: &str, cx: &mut Cx<Msg>) {
        let said = || json::read::<Heard>(data).unwrap_or_default();
        match name {
            "ss:lobbyUpdate" => {
                let Some(lobby) = json::read::<Lobby>(data) else { return };
                if self.mp.code.is_none() && !lobby.code.is_empty() {
                    self.mp.code = Some(lobby.code.clone());
                    cx.store(LOBBY_CODE, &lobby.code);
                }
                if self.mp.finding_me {
                    self.mp.finding_me = false;
                    let member = self.user_id.as_deref();
                    let own = lobby.players.iter().find(|p| member == Some(p.user_id.as_str()));
                    // A guest is named by the connection: the one just seated is the last.
                    let own = own.or_else(|| lobby.players.iter().rfind(|p| p.user_id.starts_with("guest:")));
                    if let Some(own) = own {
                        self.mp.me = own.user_id.clone();
                    }
                }
                self.mp.lobby = Some(lobby);
                self.mp.error = None;
                if !self.match_running() && self.mp.match_.is_none() {
                    self.after_match(cx);
                }
            }
            "ss:countdown" => {
                self.mp.countdown = Some(said().countdown_ends_at);
                if !self.mp.ticking {
                    self.mp.ticking = true;
                    cx.later(100.0, Msg::Countdown);
                }
            }
            "ss:matchStart" => {
                if let Some(start) = json::read::<MatchStart>(data) {
                    self.started(start, cx);
                }
            }
            "ss:leaderboardUpdate" => {
                if let Some(board) = json::read::<Board>(data) {
                    self.mp.board = board.leaderboard;
                }
            }
            "ss:matchFinished" => {
                if let Some(board) = json::read::<Board>(data) {
                    self.mp.board = board.leaderboard;
                    if let Some(playing) = &mut self.mp.match_ {
                        playing.finished = true;
                    }
                    self.mp.game_started = false;
                }
            }
            "ss:timeSync" => {
                let said = said();
                self.mp.offset = said.server_time - cx.clock + (cx.clock - said.client_time) / 2.0;
            }
            "ss:error" => self.mp.error = Some(said().message),
            "ss:returnToLobby" => {
                self.mp.match_ = None;
                self.mp.board.clear();
                self.mp.countdown = None;
                self.after_match(cx);
            }
            _ => {}
        }
    }
}
