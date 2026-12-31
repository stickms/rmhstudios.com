//! `net/client.ts`: the room as the hub tells it, and what may be asked of it. A seat dropped in a match is asked for
//! again with its secret for as long as the hub holds it.

use kit::cx::{Cx, Live};
use kit::json;
use serde::{Deserialize, Serialize};

use super::protocol::{Snapshot, WireInput};
use crate::engine::world::Mode;
use crate::engine::{Class, classes, model};

const PATH: &str = "/socket/";
/// How long a dropped client keeps trying. The hub holds the seat this long (`KK_RESUME_GRACE_MS`).
pub const RESUME_WINDOW_MS: f64 = 15_000.0;

fn class_of(word: &str) -> Class {
    classes().find(|class| class.word() == word).unwrap_or(Class::StoneTiger)
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LobbySeat {
    pub seat: u8,
    pub class_name: String,
    pub model_id: Option<String>,
    pub team: u8,
    pub name: String,
    pub connected: bool,
    pub human: bool,
}

impl LobbySeat {
    pub fn class(&self) -> Class {
        class_of(&self.class_name)
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MatchSeat {
    pub seat: u8,
    pub class_name: String,
    pub model_id: Option<String>,
    pub team: u8,
    /// The hub says `human` or `ai`.
    pub kind: String,
    pub name: String,
}

impl MatchSeat {
    pub fn class(&self) -> Class {
        class_of(&self.class_name)
    }
    pub fn model(&self) -> &'static str {
        &model(self.model_id.as_deref().unwrap_or_default()).id
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Listing {
    pub code: String,
    pub mode: Mode,
    pub arena_size: u8,
    pub players: u8,
    pub host: String,
}

impl Listing {
    pub fn class(&self) -> Class {
        class_of(&self.host)
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Lobby {
    pub you: u8,
    pub host_seat: u8,
    pub code: String,
    pub is_public: bool,
    pub mode: Mode,
    pub arena_size: u8,
    pub max_rounds: u32,
    pub seats: Vec<LobbySeat>,
    pub resume_token: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Start {
    pub you: u8,
    pub mode: Mode,
    pub max_rounds: u32,
    pub ai_difficulty: f64,
    pub seats: Vec<MatchSeat>,
    pub resume_token: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Said {
    code: String,
    seat: u8,
    you: u8,
    connected: bool,
    message: String,
    input: Vec<f64>,
    lobbies: Vec<Listing>,
    resume_token: Option<String>,
}

/// What the client tells the game.
#[derive(Debug)]
pub enum Told {
    /// Joined the hub: what was waiting for it may be asked.
    Ready,
    Created(String),
    Lobby(Lobby),
    Lobbies(Vec<Listing>),
    Start(Start),
    Input(u8, Vec<f64>),
    Snapshot(Box<Snapshot>),
    PeerStatus(u8, bool),
    /// Our own link: down and being tried (with the number of this try's clock), or back.
    Reconnecting(u32),
    Live,
    Error(String),
}

/// What is asked of the hub.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<Mode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arena_size: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_public: Option<bool>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Fighter<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mode: Option<Mode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    team: Option<u8>,
    fighter_class: Class,
    fighter_model: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    is_public: Option<bool>,
}

#[derive(Serialize)]
struct Nothing {}

#[derive(Default)]
pub struct Client {
    /// The hub was joined, and `connected` while the line is up.
    open: bool,
    pub connected: bool,
    code: Option<String>,
    token: Option<String>,
    in_match: bool,
    resuming: bool,
    tries: u32,
}

impl Client {
    /// Joins the hub once. `hear` makes its events the game's messages.
    pub fn connect<M: 'static>(&mut self, cx: &mut Cx<M>, hear: impl Fn(Live) -> M + 'static) {
        if !self.open {
            self.open = true;
            cx.join(PATH, hear);
        }
    }

    fn close<M>(&mut self, cx: &mut Cx<M>) {
        cx.leave();
        *self = Self { tries: self.tries, ..Self::default() };
    }

    fn fail<M>(&mut self, message: &str, cx: &mut Cx<M>) -> Vec<Told> {
        self.close(cx);
        vec![Told::Error(message.to_owned())]
    }

    /// The window to take the seat back has passed.
    pub fn expire<M>(&mut self, tried: u32, cx: &mut Cx<M>) -> Vec<Told> {
        if self.resuming && tried == self.tries { self.fail("Disconnected", cx) } else { Vec::new() }
    }

    pub fn hear<M>(&mut self, live: Live, cx: &mut Cx<M>) -> Vec<Told> {
        if !self.open {
            return Vec::new();
        }
        match live {
            Live::Connected { again: false } => {
                self.connected = true;
                vec![Told::Ready]
            }
            Live::Connected { again: true } => {
                self.connected = true;
                match (self.resuming, &self.code, &self.token) {
                    (true, Some(code), Some(token)) => {
                        #[derive(Serialize)]
                        struct Resume<'a> {
                            code: &'a str,
                            token: &'a str,
                        }
                        cx.emit("kk:resume", &Resume { code, token });
                        Vec::new()
                    }
                    _ => self.fail("Disconnected", cx),
                }
            }
            Live::Lost => {
                self.connected = false;
                if self.in_match && self.code.is_some() && self.token.is_some() {
                    if self.resuming {
                        return Vec::new();
                    }
                    self.resuming = true;
                    self.tries += 1;
                    vec![Told::Reconnecting(self.tries)]
                } else {
                    self.fail("Disconnected", cx)
                }
            }
            Live::Event(name, data) => self.event(&name, &data),
        }
    }

    fn event(&mut self, name: &str, data: &str) -> Vec<Told> {
        if name == "kk:snapshot" {
            return json::read(data).map(|snap| vec![Told::Snapshot(Box::new(snap))]).unwrap_or_default();
        }
        if name == "kk:lobby_update" {
            let Some(lobby) = json::read::<Lobby>(data) else { return Vec::new() };
            self.code = Some(lobby.code.clone());
            self.token.clone_from(&lobby.resume_token);
            self.in_match = false;
            self.resuming = false;
            return vec![Told::Lobby(lobby)];
        }
        if name == "kk:match_start" {
            let Some(start) = json::read::<Start>(data) else { return Vec::new() };
            self.token.clone_from(&start.resume_token);
            self.in_match = true;
            return vec![Told::Start(start)];
        }
        let Some(said) = json::read::<Said>(data) else { return Vec::new() };
        vec![match name {
            "kk:room_created" => {
                self.code = Some(said.code.clone());
                Told::Created(said.code)
            }
            "kk:lobby_list" => Told::Lobbies(said.lobbies),
            "kk:resumed" => {
                if said.resume_token.is_some() {
                    self.token = said.resume_token;
                }
                self.in_match = true;
                self.resuming = false;
                Told::Live
            }
            "kk:peer_status" => Told::PeerStatus(said.seat, said.connected),
            "kk:input" => Told::Input(said.seat, said.input),
            "kk:error" => {
                self.in_match = false;
                self.resuming = false;
                Told::Error(said.message)
            }
            _ => return Vec::new(),
        }]
    }

    /// Hangs up on purpose: the seat is given up.
    pub fn disconnect<M>(&mut self, cx: &mut Cx<M>) {
        if self.open {
            cx.emit("kk:leave", &Nothing {});
            self.close(cx);
        }
    }

    pub fn create_room<M>(&self, mode: Mode, class: Class, model: &str, public: bool, cx: &mut Cx<M>) {
        let ask = Fighter {
            code: None,
            mode: Some(mode),
            team: None,
            fighter_class: class,
            fighter_model: model,
            is_public: Some(public),
        };
        cx.emit("kk:create_room", &ask);
    }

    pub fn join_room<M>(&self, code: &str, class: Class, model: &str, cx: &mut Cx<M>) {
        let ask = Fighter {
            code: Some(code),
            mode: None,
            team: None,
            fighter_class: class,
            fighter_model: model,
            is_public: None,
        };
        cx.emit("kk:join_room", &ask);
    }

    pub fn set_fighter<M>(&self, class: Class, team: u8, model: &str, cx: &mut Cx<M>) {
        let ask = Fighter {
            code: None,
            mode: None,
            team: Some(team),
            fighter_class: class,
            fighter_model: model,
            is_public: None,
        };
        cx.emit("kk:set_fighter", &ask);
    }

    pub fn set_config<M>(&self, config: &Config, cx: &mut Cx<M>) {
        cx.emit("kk:set_config", config);
    }

    pub fn list_lobbies<M>(&self, cx: &mut Cx<M>) {
        cx.emit("kk:list_lobbies", &Nothing {});
    }

    pub fn return_to_lobby<M>(&self, cx: &mut Cx<M>) {
        cx.emit("kk:return_lobby", &Nothing {});
    }

    pub fn start<M>(&self, cx: &mut Cx<M>) {
        cx.emit("kk:start", &Nothing {});
    }

    pub fn send_input<M>(&self, input: WireInput, cx: &mut Cx<M>) {
        #[derive(Serialize)]
        struct Sent {
            input: WireInput,
        }
        cx.emit("kk:input", &Sent { input });
    }

    pub fn send_snapshot<M>(&self, snapshot: &Snapshot, cx: &mut Cx<M>) {
        cx.emit("kk:snapshot", snapshot);
    }
}
