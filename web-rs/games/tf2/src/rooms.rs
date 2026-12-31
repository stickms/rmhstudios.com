//! The rooms that players host, on the page: one of its own, the hub's list, and a code (`?lobby=ABC234` too).

use crate::{Msg, Tf2, t};
use kit::{Cx, Html, Live, act, html};
use serde::{Deserialize, Serialize};
use source_play::online::{Heard, Wire};
use source_sim::net::lobby::RoomAdmin;
use std::cell::RefCell;
use std::rc::Rc;
use tf2_net::hub::{Hub, RoomEntry, Say, room_admin};
use tf2_net::signal;
use tf2_play::rooms::{GAME, Session};

/// How often a room looks after itself while the page is in the background.
const BEAT_MS: f64 = 100.0;
/// The most that a room's name has.
pub const ROOM_NAME: usize = 40;

#[derive(Serialize, Deserialize)]
pub enum Ask {
    Host,
    Join(String),
    Refresh,
    Code(String),
    Password(String),
    /// Joins by the code that was typed.
    Enter,
    #[serde(skip)]
    Hub(Live),
    #[serde(skip)]
    Beat,
}

#[derive(Default)]
pub struct Rooms {
    pub member: bool,
    pub session: Session,
    /// Between the hub and a room.
    pub wire: Rc<RefCell<Wire>>,
    hub: Hub,
    has_hub: bool,
    /// None before the hub has said anything.
    pub list: Option<Vec<RoomEntry>>,
    code: String,
    /// For a room that asks for one.
    password: String,
    /// The page's clock at the last frame.
    pub framed: f64,
}

impl Rooms {
    pub fn new(member: bool) -> Self {
        Self { member, ..Self::default() }
    }
}

/// A room's code as it is said: six letters and digits.
fn code(text: &str) -> Option<String> {
    let code: String = text.trim().to_uppercase();
    (code.len() == 6 && code.bytes().all(|b| b.is_ascii_alphanumeric())).then_some(code)
}

impl Tf2 {
    /// The hub is there from the beginning: the menu has its list.
    pub(crate) fn open_hub(&mut self, cx: &mut Cx<Msg>) {
        if !std::mem::replace(&mut self.rooms.has_hub, true) {
            cx.join("/socket/", |what| Msg::Rooms(Ask::Hub(what)));
        }
    }

    pub(crate) fn enter(&mut self, session: Session, cx: &mut Cx<Msg>) {
        if session != Session::Offline {
            self.open_hub(cx);
            cx.later(BEAT_MS, Msg::Rooms(Ask::Beat));
        }
        self.rooms.session = session;
        self.go(cx);
    }

    fn in_room(&self) -> bool {
        self.shell.playing() && self.rooms.session != Session::Offline
    }

    /// `?lobby=`, and the same by hand. The hub refuses a visitor too.
    pub(crate) fn join(&mut self, text: &str, cx: &mut Cx<Msg>) {
        if let Some(code) = code(text).filter(|_| self.rooms.member) {
            self.enter(Session::Join(code), cx);
        }
    }

    /// What the room has for the hub.
    pub(crate) fn send(&mut self, cx: &mut Cx<Msg>) {
        let (asks, relayed) = {
            let mut wire = self.rooms.wire.borrow_mut();
            (std::mem::take(&mut wire.asks), std::mem::take(&mut wire.relayed))
        };
        for emit in asks {
            if let Ok(mut data) = serde_json::from_str::<serde_json::Value>(&emit.data) {
                // What the client's room and request do not carry of the menu's settings.
                if let Some(of) = data.as_object_mut() {
                    if emit.event == signal::event::HOST && self.choice.hosting.private {
                        of.insert("private".to_owned(), true.into());
                    }
                    if emit.event == signal::event::JOIN && !self.rooms.password.is_empty() {
                        of.insert("password".to_owned(), self.rooms.password.clone().into());
                    }
                }
                cx.emit(emit.event, &data);
            }
        }
        for (packet, reliable) in relayed {
            cx.emit_bytes("tf2:p2p:relay", packet, !reliable);
        }
    }

    fn ask_list(&mut self, cx: &mut Cx<Msg>) {
        #[derive(Serialize)]
        struct List {
            offset: u32,
            game: &'static str,
        }
        if self.rooms.hub.is_connected() {
            cx.emit("tf2:rooms:list", &List { offset: 0, game: GAME });
        }
    }

    pub(crate) fn on_rooms(&mut self, ask: Ask, cx: &mut Cx<Msg>) {
        match ask {
            Ask::Host if self.rooms.member => {
                let typed = self.choice.hosting.name.trim();
                let name = if typed.is_empty() {
                    t().with("play_room_default_name", "{{name}}’s server", &[("name", &self.player_name())])
                        .into_owned()
                } else {
                    typed.to_owned()
                };
                self.enter(Session::Host(name.chars().take(ROOM_NAME).collect()), cx);
            }
            Ask::Host => {}
            Ask::Join(code) => self.join(&code, cx),
            Ask::Refresh => self.ask_list(cx),
            Ask::Code(text) => self.rooms.code = text.to_uppercase(),
            Ask::Password(text) => self.rooms.password = text.chars().take(32).collect(),
            Ask::Enter => {
                let code = self.rooms.code.clone();
                self.join(&code, cx);
            }
            Ask::Beat if self.in_room() => {
                // A page in the background has no frames, and the others play on.
                if cx.now - self.rooms.framed > 2.0 * BEAT_MS {
                    self.shell.frame(cx);
                }
                cx.later(BEAT_MS, Msg::Rooms(Ask::Beat));
            }
            Ask::Beat => {}
            Ask::Hub(what) => self.on_hub(what, cx),
        }
    }

    fn on_hub(&mut self, what: Live, cx: &mut Cx<Msg>) {
        let said = match &what {
            Live::Connected { .. } => Heard::Up,
            Live::Lost => Heard::Lost,
            Live::Event(name, data) => Heard::Event(name.clone(), data.clone()),
        };
        self.rooms.wire.borrow_mut().hear(said, self.in_room());
        match what {
            Live::Connected { .. } => {
                self.rooms.hub.connected(self.rooms.member);
                self.ask_list(cx);
            }
            Live::Lost => {
                self.rooms.hub.lost();
                self.rooms.list.get_or_insert_default();
            }
            Live::Event(name, data) => {
                // The hub's door has the password, from when the room is there.
                let password = &self.choice.hosting.password;
                if name == signal::event::HOSTED
                    && !password.is_empty()
                    && matches!(self.rooms.session, Session::Host(_))
                {
                    let ask = room_admin(&RoomAdmin::Password { password: password.clone() });
                    if let Ok(data) = serde_json::from_str::<serde_json::Value>(&ask.data) {
                        cx.emit(ask.event, &data);
                    }
                }
                let Ok(data) = serde_json::from_str(&data) else { return };
                if let Some(Say::Rooms(page)) = self.rooms.hub.on_hub(&name, &data, cx.now) {
                    self.rooms.list = Some(page.rooms.into_iter().filter(|room| room.game == GAME).collect());
                }
            }
        }
    }

    pub(crate) fn rooms_view(&self) -> Html {
        let (t, rooms) = (t(), &self.rooms);
        let button = "min-h-11 rounded border border-stone-500 bg-stone-800 px-4 py-2 disabled:opacity-50";
        html! {
            section class="flex flex-col gap-2 border-t border-stone-600 pt-4" aria-labelledby="tf2-rooms" {
                div class="flex flex-wrap items-center justify-between gap-2" {
                    h2 id="tf2-rooms" class="text-lg font-bold" { (t.s("cs_rooms", "Games to join")) }
                    button type="button" class=(button) data-do=(act(&Msg::Rooms(Ask::Refresh))) { (t.s("play_refresh", "Refresh")) }
                }
                @match &rooms.list {
                    None => { p data-key="wait" { (t.s("play_status_connecting", "Connecting…")) } }
                    Some(list) if list.is_empty() => {
                        p data-key="none" { (t.s("cs_rooms_empty", "Nobody is hosting right now. Host a game, or practise offline.")) }
                    }
                    Some(list) => {
                        ul class="flex flex-col gap-1" data-key="list" {
                            @for room in list {
                                li data-key=(room.code) class="flex items-center gap-3" {
                                    span class="min-w-0 flex-1 truncate" { (if room.name.is_empty() { &room.code } else { &room.name }) }
                                    span { (t.with("play_room_players", "{{n}}/{{max}}", &[("n", &room.players), ("max", &room.max_players)])) }
                                    @if rooms.member {
                                        button type="button" class=(button) disabled[room.players >= room.max_players]
                                            data-do=(act(&Msg::Rooms(Ask::Join(room.code.clone())))) { (t.s("play_join", "Join")) }
                                    }
                                }
                            }
                        }
                    }
                }
                @if rooms.member {
                    form class="flex flex-wrap items-end gap-2" data-submit=(act(&Msg::Rooms(Ask::Enter))) {
                        label class="flex flex-col gap-1" {
                            span { (t.s("play_code", "Join by code")) }
                            input class="min-h-11 rounded border border-stone-500 bg-stone-900 px-3" value=(rooms.code) maxlength="6"
                                autocapitalize="characters" spellcheck="false" placeholder=(t.s("play_code_placeholder", "ABC234"))
                                data-input=(act(&Msg::Rooms(Ask::Code("$value".into()))));
                        }
                        label class="flex flex-col gap-1" {
                            span { (t.s("browser_password", "Password")) }
                            input type="password" autocomplete="off" maxlength="32" value=(rooms.password)
                                class="min-h-11 rounded border border-stone-500 bg-stone-900 px-3"
                                data-input=(act(&Msg::Rooms(Ask::Password("$value".into()))));
                        }
                        button type="submit" class=(button) disabled[code(&rooms.code).is_none()] { (t.s("play_join", "Join")) }
                    }
                    p { (t.s("cs_host_body", "The match runs in your browser and friends connect to you directly. Bots fill the empty seats.")) }
                    (self.hosting_view())
                    button type="button" class=(button) data-do=(act(&Msg::Rooms(Ask::Host))) { (t.s("cs_host", "Host a game")) }
                }
            }
        }
    }
}
