//! The lobbies (`engine/net/connection.ts`): the hub's events in and out, as the React client speaks them.

use kit::cx::{Cx, Live, Start};
use kit::json;
use serde::Serialize;

use super::{Msg, Rift, Screen};
use crate::engine::data::{CharId, Difficulty};
use crate::engine::keys::upper;
use crate::engine::lobby::{Browse, Failed, Heard, Joined, Lobby, PeerLeft, PublicLobby, Relay, Start as Begin};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Online {
    #[default]
    Idle,
    Connecting,
    Connected,
}

/// What the player asked of the hub while it was away: said again when it is back.
#[derive(Clone, Debug)]
pub enum Intent {
    Create(bool, Difficulty),
    Join(String),
    Quickplay,
    Char(CharId),
    Ready(bool),
    Level(Difficulty),
    Start,
    Kick(usize),
    Leave,
}

#[derive(Default)]
pub struct Net {
    /// On the multiplayer side of the menus.
    pub multi: bool,
    pub has_hub: bool,
    /// The page's one connection is open, or being opened.
    pub joined: bool,
    pub online: Online,
    pub lobby: Option<Lobby>,
    pub browse: Vec<PublicLobby>,
    pub self_id: String,
    pub error: Option<String>,
    /// The seat to ask for again after a drop: code and token.
    seat: Option<(String, String)>,
    resuming: bool,
    outbox: Vec<Intent>,
    pub invite: Option<String>,
    pub public: bool,
    pub code: String,
    /// The number of the "link copied" being said.
    pub copied: Option<u32>,
    polling: u32,
    /// The phone's pairing: its code, the pads on it with what each holds, and whether it failed.
    pub pad_open: bool,
    pub pad_code: Option<String>,
    pub pads: Vec<(u32, Vec<String>)>,
    pub pad_failed: bool,
}

impl Net {
    pub fn new(start: &Start) -> Self {
        Self { has_hub: start.has_hub(), public: true, ..Self::default() }
    }
}

/// A code from a link, as something that could join.
pub fn invite(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let part = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let fits = (3..=32).contains(&raw.len()) && raw.chars().all(part);
    (fits && raw.starts_with(|c: char| c.is_ascii_alphanumeric())).then(|| raw.to_owned())
}

#[derive(Serialize)]
struct Create {
    #[serde(rename = "isPublic")]
    is_public: bool,
    difficulty: Difficulty,
}
#[derive(Serialize)]
struct Code<'a> {
    code: &'a str,
}
#[derive(Serialize)]
struct Nothing {}
#[derive(Serialize)]
struct Pick {
    #[serde(rename = "charId")]
    char_id: CharId,
}
#[derive(Serialize)]
struct Ready {
    ready: bool,
}
#[derive(Serialize)]
struct Level {
    difficulty: Difficulty,
}
#[derive(Serialize)]
struct Slot {
    slot: usize,
}
#[derive(Serialize)]
struct Resume<'a> {
    code: &'a str,
    token: &'a str,
}

#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct Pad {
    code: Option<String>,
    slot: u32,
    b: String,
    down: bool,
}

fn send(intent: &Intent, cx: &mut Cx<Msg>) {
    match intent {
        Intent::Create(is_public, difficulty) => {
            cx.emit("dr:create", &Create { is_public: *is_public, difficulty: *difficulty });
        }
        Intent::Join(code) => cx.emit("dr:join", &Code { code }),
        Intent::Quickplay => cx.emit("dr:quickplay", &Nothing {}),
        Intent::Char(char_id) => cx.emit("dr:setChar", &Pick { char_id: *char_id }),
        Intent::Ready(ready) => cx.emit("dr:ready", &Ready { ready: *ready }),
        Intent::Level(difficulty) => cx.emit("dr:setSettings", &Level { difficulty: *difficulty }),
        Intent::Start => cx.emit("dr:start", &Nothing {}),
        Intent::Kick(slot) => cx.emit("dr:kick", &Slot { slot: *slot }),
        Intent::Leave => cx.emit("dr:leave", &Nothing {}),
    }
}

impl Rift {
    fn connect(&mut self, cx: &mut Cx<Msg>) {
        if self.net.joined || !self.net.has_hub {
            return;
        }
        self.net.joined = true;
        self.net.online = Online::Connecting;
        cx.join("/socket/", Msg::Heard);
    }

    /// Lobby intents wait out a blip.
    fn intend(&mut self, intent: Intent, cx: &mut Cx<Msg>) {
        if self.net.online == Online::Connected {
            send(&intent, cx);
        } else {
            self.net.outbox.push(intent);
            self.connect(cx);
        }
    }

    /// Positions and the like: lost when the connection is.
    pub fn relay(&self, relay: &Relay, cx: &mut Cx<Msg>) {
        if self.net.online == Online::Connected {
            cx.emit("dr:relay", relay);
        }
    }

    pub fn browse(&mut self, cx: &mut Cx<Msg>) {
        self.net.multi = true;
        self.open(Screen::Browser);
        self.connect(cx);
        if self.net.online == Online::Connected {
            cx.emit("dr:browse", &Nothing {});
        }
        let at = self.next();
        self.net.polling = at;
        cx.later(4000.0, Msg::Poll(at));
    }

    pub fn poll_lobbies(&mut self, at: u32, cx: &mut Cx<Msg>) {
        if at != self.net.polling || self.screen != Screen::Browser {
            return;
        }
        if self.net.online == Online::Connected {
            cx.emit("dr:browse", &Nothing {});
        }
        cx.later(4000.0, Msg::Poll(at));
    }

    pub fn quickplay(&mut self, cx: &mut Cx<Msg>) {
        self.intend(Intent::Quickplay, cx);
    }
    pub fn create(&mut self, cx: &mut Cx<Msg>) {
        self.intend(Intent::Create(self.net.public, self.prefs.difficulty), cx);
    }
    pub fn join(&mut self, code: &str, cx: &mut Cx<Msg>) {
        self.intend(Intent::Join(upper(code)), cx);
    }
    pub fn pick_in_lobby(&mut self, id: CharId, cx: &mut Cx<Msg>) {
        self.intend(Intent::Char(id), cx);
    }
    pub fn ready(&mut self, cx: &mut Cx<Msg>) {
        let ready = self.me().is_some_and(|me| me.ready);
        self.intend(Intent::Ready(!ready), cx);
    }
    pub fn host_level(&mut self, level: Difficulty, cx: &mut Cx<Msg>) {
        self.intend(Intent::Level(level), cx);
    }
    pub fn start_lobby(&mut self, cx: &mut Cx<Msg>) {
        self.intend(Intent::Start, cx);
    }
    pub fn kick(&mut self, slot: usize, cx: &mut Cx<Msg>) {
        self.intend(Intent::Kick(slot), cx);
    }
    pub fn leave_lobby(&mut self, cx: &mut Cx<Msg>) {
        self.net.seat = None;
        if self.net.joined {
            self.intend(Intent::Leave, cx);
        }
        self.net.lobby = None;
    }

    pub fn disconnect(&mut self, cx: &mut Cx<Msg>) {
        if self.net.joined {
            cx.leave();
            self.net.joined = false;
            self.net.online = Online::Idle;
        }
    }

    pub fn me(&self) -> Option<&crate::engine::lobby::LobbyPlayer> {
        let lobby = self.net.lobby.as_ref()?;
        lobby.players.iter().find(|p| p.socket_id == self.net.self_id)
    }

    pub fn copy_link(&mut self, cx: &mut Cx<Msg>) {
        let Some(lobby) = &self.net.lobby else { return };
        self.fx.copy(&["/dream-rift?lobby=", &lobby.code].concat());
        let at = self.next();
        self.net.copied = Some(at);
        cx.later(2000.0, Msg::Copied(at));
    }

    pub fn pad(&mut self, open: bool, cx: &mut Cx<Msg>) {
        self.net.pad_open = open;
        self.net.pad_code = None;
        self.net.pads.clear();
        self.net.pad_failed = !self.net.has_hub;
        self.fx.pad(&[]);
        if open {
            self.connect(cx);
            if self.net.online == Online::Connected {
                cx.emit("controller:host", &Nothing {});
            }
        } else if !self.net.multi {
            // The pairing lives as long as the connection.
            self.disconnect(cx);
        }
    }

    pub fn heard(&mut self, live: Live, cx: &mut Cx<Msg>) {
        match live {
            Live::Connected { .. } => {
                self.net.online = Online::Connected;
                // A dropped connection that comes back is a new socket: our held seat is asked for.
                if let Some((code, token)) = &self.net.seat {
                    self.net.resuming = true;
                    cx.emit("dr:resume", &Resume { code, token });
                }
                for intent in std::mem::take(&mut self.net.outbox) {
                    send(&intent, cx);
                }
                if self.screen == Screen::Browser {
                    cx.emit("dr:browse", &Nothing {});
                    if let Some(code) = self.net.invite.take() {
                        cx.emit("dr:join", &Code { code: &upper(&code) });
                    }
                }
                if self.net.pad_open {
                    cx.emit("controller:host", &Nothing {});
                }
            }
            Live::Lost => {
                self.net.online = Online::Connecting;
                self.lose_run(cx);
            }
            Live::Event(name, data) => self.event(&name, &data, cx),
        }
    }

    fn event(&mut self, name: &str, data: &str, cx: &mut Cx<Msg>) {
        match name {
            "dr:lobby" | "dr:hostChanged" => {
                // A host change says only who: the lobby that follows says the rest.
                if let Some(lobby) = json::read::<Lobby>(data).filter(|l| !l.code.is_empty()) {
                    let entered = self.net.lobby.as_ref().is_none_or(|had| had.code != lobby.code);
                    self.net.lobby = Some(lobby);
                    // Our character goes with us into a lobby.
                    let wanted = self.prefs.character;
                    if entered && self.me().is_some_and(|me| me.char_id != Some(wanted)) {
                        self.pick_in_lobby(wanted, cx);
                    }
                }
            }
            "dr:browseResult" => self.net.browse = json::read::<Browse>(data).unwrap_or_default().lobbies,
            "dr:joined" => {
                let Some(joined) = json::read::<Joined>(data) else { return };
                self.net.seat =
                    (!joined.resume_token.is_empty()).then_some((joined.code, joined.resume_token));
                self.net.self_id = joined.self_id;
                self.net.error = None;
                if self.screen != Screen::Playing {
                    self.open(Screen::Room);
                }
                // The lobby may have been told before we knew which of its seats is ours.
                let wanted = self.prefs.character;
                if self.me().is_some_and(|me| me.char_id != Some(wanted)) {
                    self.pick_in_lobby(wanted, cx);
                }
            }
            "dr:resumed" => {
                if let Some(joined) = json::read::<Joined>(data) {
                    self.net.self_id = joined.self_id;
                }
                self.net.error = None;
                self.net.resuming = false;
                self.back_in_run();
            }
            "dr:error" => {
                let message = json::read::<Failed>(data).and_then(|f| f.message).unwrap_or_else(|| "Error".into());
                if self.net.resuming {
                    // The only thing a resume can be refused for: the seat is gone.
                    self.net.resuming = false;
                    self.net.seat = None;
                    if self.playing.is_some() {
                        self.lost(cx);
                        return;
                    }
                }
                self.net.error = Some(message);
            }
            "dr:kicked" => {
                self.net.seat = None;
                self.net.lobby = None;
                self.browse(cx);
                self.net.error = Some("You were removed from the lobby.".into());
            }
            "dr:peerLeft" => {
                if let Some(slot) = json::read::<PeerLeft>(data).and_then(|p| p.slot) {
                    self.peer_left(slot, cx);
                }
            }
            "dr:start" => {
                if let Some(begin) = json::read::<Begin>(data) {
                    self.start_multi(begin, cx);
                }
            }
            "dr:relay" => {
                if let Some(heard) = json::read::<Heard>(data)
                    && let Some(run) = self.playing.as_mut().and_then(|p| p.run.as_mut())
                {
                    run.hear(&heard);
                    self.carry(cx);
                }
            }
            "controller:hosted" => self.net.pad_code = json::read::<Pad>(data).and_then(|p| p.code),
            "controller:error" => self.net.pad_failed = true,
            "controller:connected" | "controller:left" | "controller:input" => {
                let Some(pad) = json::read::<Pad>(data) else { return };
                if !self.net.pad_open {
                    return;
                }
                match name {
                    "controller:connected" => {
                        self.net.pads.retain(|p| p.0 != pad.slot);
                        self.net.pads.push((pad.slot, Vec::new()));
                    }
                    "controller:left" => self.net.pads.retain(|p| p.0 != pad.slot),
                    _ => {
                        if !self.net.pads.iter().any(|p| p.0 == pad.slot) {
                            self.net.pads.push((pad.slot, Vec::new()));
                        }
                        if let Some(held) = self.net.pads.iter_mut().find(|p| p.0 == pad.slot) {
                            held.1.retain(|b| *b != pad.b);
                            if pad.down {
                                held.1.push(pad.b);
                            }
                        }
                    }
                }
                // Several phones merge: a button is held if any of them holds it.
                let mut held: Vec<String> = self.net.pads.iter().flat_map(|p| p.1.clone()).collect();
                held.dedup();
                self.fx.pad(&held);
            }
            _ => {}
        }
    }
}
