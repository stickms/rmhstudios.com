//! Playing with others (`net/client.ts`): the way onto the hub and back onto it, what it says and what it is told.

use kit::{Cx, Html, Live, Start, act, html, json, use_t};

use super::parts::{GHOST, t};
use super::{Copied, Laundry, Msg, PAGE, Screen, lobby};
use crate::engine::assist::Assists;
use crate::engine::protocol::{self as said, Out, c2s, s2c};
use crate::engine::round::Round;

const PATH: &str = "/socket/";
/// How long the ways in are held for a first connection.
const CONNECT_MS: f64 = 12_000.0;
/// How long a lost connection is only waited for, before a new one is offered.
const LOST_MS: f64 = 20_000.0;
/// How many sends wait for the connection.
const OUTBOX: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wire {
    /// Not joined yet.
    Idle,
    Connecting,
    Connected,
    Lost,
    /// Lost for long, or refused.
    Dead,
}

impl Laundry {
    /// A first connection is waited for.
    pub fn connecting(&self) -> bool {
        self.waiting
    }

    /// Joins the hub, once. False when nobody can: a race is for members.
    pub fn connect(&mut self, cx: &mut Cx<Msg>) -> bool {
        if !self.signed_in || !self.has_hub {
            self.say(t().s("error-connect", "Could not reach the game server."), true, cx);
            return false;
        }
        if matches!(self.wire, Wire::Idle | Wire::Dead) {
            self.wire = Wire::Connecting;
            self.waiting = true;
            cx.join(PATH, Msg::Heard);
            cx.later(CONNECT_MS, Msg::ConnectOver);
        }
        true
    }

    /// An event to the hub. One that still means the same a little later (`queue`) waits for the connection; a running
    /// score does not, for the next one says more.
    pub fn emit(&mut self, name: &'static str, data: Out, queue: bool, cx: &mut Cx<Msg>) {
        if self.wire == Wire::Connected {
            cx.emit(name, &data);
        } else if queue && self.wire != Wire::Idle {
            if self.outbox.len() >= OUTBOX {
                self.outbox.remove(0);
            }
            self.outbox.push((name, data));
        }
    }

    /// In a room a refusal stands where it happened; elsewhere it is a toast, or a refused press looks like a dead one.
    fn refuse(&mut self, code: String, cx: &mut Cx<Msg>) {
        if self.screen != Screen::Lobby {
            self.say(lobby::refusal(&code), true, cx);
        }
        self.error = Some(code);
        self.errors += 1;
        cx.later(5_000.0, Msg::ErrorOver(self.errors));
    }

    fn leave(&mut self, cx: &mut Cx<Msg>) {
        self.remembered = None;
        self.emit(c2s::LEAVE, Out::Nothing {}, true, cx);
        self.out_of_the_room(cx);
    }

    fn out_of_the_room(&mut self, cx: &mut Cx<Msg>) {
        self.lobby = None;
        self.versus = false;
        self.round = None;
        self.awaiting = false;
        self.countdown = None;
        self.results = None;
        self.race = None;
        self.live.clear();
        self.show(Screen::Menu, cx);
    }

    /// The messages of the screens for several players.
    pub fn with_others(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Quick => {
                if self.connect(cx) {
                    self.emit(c2s::QUICKPLAY, Out::Nothing {}, true, cx);
                }
            }
            Msg::Create => {
                if self.connect(cx) {
                    let (duration_sec, difficulty) = (self.seconds, self.difficulty);
                    self.emit(c2s::CREATE, Out::Create { is_public: true, duration_sec, difficulty }, true, cx);
                }
            }
            Msg::Browse => {
                if self.connect(cx) {
                    self.browsing = true;
                    self.show(Screen::Browse, cx);
                    self.emit(c2s::BROWSE, Out::Nothing {}, true, cx);
                }
            }
            Msg::Refresh => {
                self.browsing = true;
                self.emit(c2s::BROWSE, Out::Nothing {}, true, cx);
            }
            Msg::Back => self.show(Screen::Menu, cx),
            Msg::JoinCode => {
                let code = self.code.trim().to_uppercase();
                if code.len() >= 4 && !self.connecting() && self.connect(cx) {
                    self.emit(c2s::JOIN, Out::Code { code }, true, cx);
                }
            }
            Msg::Join(code) => self.emit(c2s::JOIN, Out::Code { code }, true, cx),
            Msg::CopyCode => {
                if let Some(lobby) = &self.lobby {
                    cx.copy_then(&lobby.code, |done| Msg::Copied(Copied::Code, done));
                }
            }
            Msg::CopyLink => {
                if let Some(lobby) = &self.lobby {
                    let link = Start::address_of(&[PAGE, "?lobby=", &lobby.code].concat());
                    cx.copy_then(&link, |done| Msg::Copied(Copied::Link, done));
                }
            }
            Msg::Leave => self.leave(cx),
            Msg::Kick(socket_id) => self.emit(c2s::KICK, Out::Player { socket_id }, true, cx),
            Msg::Ready(ready) => self.emit(c2s::READY, Out::Ready { ready }, true, cx),
            Msg::Public(is_public) => self.emit(c2s::SETTINGS, Out::Public { is_public }, true, cx),
            Msg::RoomSeconds(duration_sec) => self.emit(c2s::SETTINGS, Out::Duration { duration_sec }, true, cx),
            Msg::RoomPace(difficulty) => self.emit(c2s::SETTINGS, Out::Pace { difficulty }, true, cx),
            Msg::Start => self.emit(c2s::START, Out::Nothing {}, true, cx),
            Msg::Retry => drop(self.connect(cx)),
            Msg::Heard(what) => self.heard(what, cx),
            Msg::ConnectOver => {
                if std::mem::take(&mut self.waiting) {
                    self.say(t().s("error-connect", "Could not reach the game server."), true, cx);
                }
            }
            Msg::LostLong(loss) if loss == self.losses && self.wire == Wire::Lost => self.wire = Wire::Dead,
            Msg::RaceSettings(race, answer) if race == self.races && self.versus => {
                // A race's clock is everybody's: only the marks are the player's own.
                let view = answer.found::<super::AssistView>().unwrap_or_default();
                self.assists = view.assists.in_a_race();
            }
            _ => {}
        }
    }

    fn heard(&mut self, what: Live, cx: &mut Cx<Msg>) {
        match what {
            Live::Connected { .. } => {
                self.wire = Wire::Connected;
                self.waiting = false;
                self.losses += 1;
                // The hub knows this player by the connection: a new one says again which room it was in.
                let code = self.lobby.as_ref().map(|lobby| lobby.code.clone()).or_else(|| self.remembered.clone());
                if let Some(code) = code {
                    cx.emit(c2s::JOIN, &Out::Code { code });
                }
                for (name, data) in std::mem::take(&mut self.outbox) {
                    cx.emit(name, &data);
                }
            }
            Live::Lost => {
                self.wire = Wire::Lost;
                self.losses += 1;
                cx.later(LOST_MS, Msg::LostLong(self.losses));
            }
            Live::Event(name, data) => self.event(&name, &data, cx),
        }
    }

    fn event(&mut self, name: &str, data: &str, cx: &mut Cx<Msg>) {
        match name {
            s2c::LOBBY => {
                let Some(lobby) = json::read::<said::Lobby>(data) else { return };
                self.remembered = Some(lobby.code.clone());
                let waiting = lobby.state == "waiting";
                self.lobby = Some(lobby);
                self.error = None;
                if waiting {
                    // One that was called off counts no further.
                    self.countdown = None;
                    // The hub says where a member of the room belongs, unless they still read the standings.
                    if self.screen != Screen::Results {
                        self.show(Screen::Lobby, cx);
                    }
                }
            }
            s2c::JOINED => {
                let Some(joined) = json::read::<said::Joined>(data) else { return };
                self.remembered = Some(joined.code);
                self.self_id = Some(joined.socket_id);
                self.starting = None;
                // Back in the seat during a race, the race goes on.
                if self.screen != Screen::Playing || !self.versus {
                    self.round = None;
                    self.show(Screen::Lobby, cx);
                }
                self.versus = true;
            }
            s2c::BROWSE_RESULT => {
                self.lobbies = json::read(data).unwrap_or_default();
                self.browsing = false;
            }
            s2c::COUNTDOWN => {
                if let Some(countdown) = json::read::<said::Countdown>(data) {
                    self.countdown = Some(countdown.seconds);
                }
            }
            s2c::START => {
                let here = matches!(self.screen, Screen::Lobby | Screen::Results | Screen::Playing);
                // One that comes late, after the player left for something else, starts nothing.
                if let Some(start) = json::read::<said::Start>(data).filter(|_| self.versus && here) {
                    self.countdown = None;
                    self.live.clear();
                    self.races += 1;
                    self.assists = Assists::default();
                    let race = self.races;
                    cx.get(super::ASSISTS, move |answer| Msg::RaceSettings(race, answer));
                    self.begin(Round::new(start.seed as u32, start.duration_sec, start.difficulty, false));
                    self.race = Some(start);
                }
            }
            s2c::SCORES => self.live = json::read(data).unwrap_or_default(),
            s2c::RESULTS => {
                let here = matches!(self.screen, Screen::Playing | Screen::Results);
                if let Some(results) = json::read(data).filter(|_| self.versus && here) {
                    self.results = Some(results);
                    self.awaiting = false;
                    if let Some(round) = &mut self.round {
                        round.finish();
                    }
                    self.show(Screen::Results, cx);
                }
            }
            s2c::KICKED => {
                self.remembered = None;
                self.out_of_the_room(cx);
                self.refuse("kicked".into(), cx);
            }
            s2c::ERROR => {
                let code = json::read::<said::Refusal>(data).and_then(|error| error.message);
                self.refuse(code.unwrap_or_else(|| "error".into()), cx);
            }
            // The page is older than the hub, and will be until it is loaded anew.
            "protocol:outdated" => {
                self.wire = Wire::Dead;
                self.waiting = false;
                self.say(t().s("error-connect", "Could not reach the game server."), true, cx);
            }
            // `ls:hostChanged`: the room that follows carries it.
            _ => {}
        }
    }

    /// `ConnectionBanner`: what a player in a room sees of the connection.
    pub fn banner(&self) -> Html {
        let t = use_t("shared");
        let (tone, label) = match self.wire {
            Wire::Idle | Wire::Connected => return html! {},
            Wire::Connecting => ("#7cacd4", t.s("connecting", "Connecting…")),
            Wire::Lost => ("#d9c36e", t.s("reconnecting", "Reconnecting…")),
            Wire::Dead => ("#d98a8a", t.s("connection-lost", "Connection lost")),
        };
        html! {
            div class="pointer-events-auto absolute inset-x-0 top-0 z-50" data-key="banner" {
                div role="status" aria-live="polite" style={ "color:" (tone) }
                    class="ls-banner flex items-center justify-center gap-2 px-3 py-1.5 text-xs font-medium" {
                    @if self.wire != Wire::Dead { (super::parts::icon("loader", "h-3.5 w-3.5 shrink-0 animate-spin", None)) }
                    span { (label) }
                    @if self.wire == Wire::Dead {
                        (GHOST.size("sm").does(act(&Msg::Retry), html! {
                            (super::parts::icon("refresh", "h-3 w-3", None)) (t.s("try-again", "Try Again"))
                        }))
                    }
                }
            }
        }
    }
}
