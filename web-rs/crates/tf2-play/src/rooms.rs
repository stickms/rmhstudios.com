//! A room between players' browsers (`client/tf2-client.ts`, its peer-to-peer half): this page's match that others come
//! into, or a seat in somebody else's, which this page goes on with when its host leaves. Who comes in and who is sent
//! away `tf2_net`'s host decides.

use crate::client::{Room, Tf2Client};
use source_play::client::{ClientEvent, Connection};
use source_play::online::{self, BEATS, Online, Role, Wire};
use source_sim::net::lobby::CLASS_CHOICES;
use std::cell::RefCell;
use std::rc::Rc;
use tf2_client::hud::state::ChatLine;
use tf2_net::control::{Chat, Command, Joined, PlayerInfo};
use tf2_net::host::{self, Host};
use tf2_net::join::{self, Ended, Joining};
use tf2_net::listen::{Hosting, LOCAL_PLAYER, Listen, Match, Setup};
use tf2_net::load::{Stage as Part, Trouble};
use tf2_net::session::SeatInfo;
use tf2_net::signal::{self, Hosted};

/// What the hub calls this game's rooms.
pub const GAME: &str = "tf2";
const LEVELS: [&str; 4] = ["easy", "normal", "hard", "expert"];

/// Whose match it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Session {
    /// This page's, with nobody else in it.
    #[default]
    Offline,
    /// This page's, under a name in the hub's list.
    Host(String),
    /// Somebody else's, by its code.
    Join(String),
}

#[derive(Default)]
pub(crate) struct Rooms {
    pub session: Session,
    pub wire: Rc<RefCell<Wire>>,
    pub online: Option<Online>,
    /// The seat in somebody else's match.
    joined: Option<Joined>,
    /// The match of a host who left, to go on with.
    restore: Option<Vec<u8>>,
}

impl Rooms {
    pub fn name(&self) -> String {
        if let Session::Host(name) = &self.session { name.clone() } else { "Offline".to_owned() }
    }
    pub fn member(&mut self) -> Option<&mut Joining> {
        self.online.as_mut().and_then(Online::member)
    }
    pub fn is_member(&self) -> bool {
        matches!(&self.online, Some(Online { role: Role::Member(_), .. }))
    }
    pub fn take_match(&mut self) -> Option<Vec<u8>> {
        self.restore.take()
    }
    /// None where nobody knows it. A host is where the match is.
    pub fn ping(&self) -> Option<f64> {
        match self.online.as_ref().map(|online| &online.role) {
            Some(Role::Member(member)) => member.ping_ms(),
            _ => Some(0.0),
        }
    }
    pub fn seats(&self) -> Option<Vec<SeatInfo>> {
        match &self.online.as_ref()?.role {
            Role::Host(host) => Some(host.seats()),
            Role::Member(_) => None,
        }
    }
}

/// What the wall clock is ahead of the page's.
fn wall_ms() -> f64 {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Date::now() - kit::browser::now();
    #[cfg(not(target_arch = "wasm32"))]
    return 0.0;
}

impl Tf2Client {
    /// The same game in a room; `wire` is the page's end of the hub.
    pub fn in_room(mut self, session: Session, wire: Rc<RefCell<Wire>>) -> Self {
        (self.rooms.session, self.rooms.wire) = (session, wire);
        self
    }

    /// Whose match it is, once the page begins.
    pub(crate) fn open_session(&mut self) {
        self.rooms.wire.borrow_mut().heard.clear();
        match self.rooms.session.clone() {
            Session::Offline => self.run("Offline".to_owned(), Hosting::default()),
            Session::Host(name) => self.open(name, None),
            Session::Join(code) => {
                let options = join::Options { game: Some(GAME), can_host: true, ..join::Options::default() };
                let mut member = Joining::new(&code, options);
                let mut out = Vec::new();
                member.start(self.at, &mut out);
                self.rooms.online = Some(Online::new(Role::Member(Box::new(member)), self.rooms.wire.clone()));
                self.carry_member(out, self.at);
            }
        }
    }

    /// A match of this page's that others may come into. `seat` is the one it had as a member, when it takes over.
    fn open(&mut self, name: String, seat: Option<i32>) {
        let announced = signal::Room {
            game: Some(GAME),
            map: self.room.map.clone(),
            mode: Some(self.room.mode()),
            max_players: self.room.players as i32,
            bot_count: self.room.bots as i32,
            bot_difficulty: LEVELS[self.room.difficulty.clamp(0, 3) as usize].to_owned(),
            name: name.clone(),
            ..signal::Room::default()
        };
        let options = host::Options { local_player: seat.unwrap_or(LOCAL_PLAYER), servers: None, wall_ms: wall_ms() };
        let host = Host::new(announced, options);
        self.rooms.online = Some(Online::new(Role::Host(Box::new(host)), self.rooms.wire.clone()));
        self.run(name, Hosting { peers: Some(BEATS), restored: seat.is_some(), local_player: seat });
    }

    /// The listen server, which asks for the match.
    fn run(&mut self, name: String, hosting: Hosting) {
        let setup = Setup {
            match_id: "LOCAL".to_owned(),
            map: self.room.map.clone(),
            mode: self.room.mode(),
            name,
            max_players: self.room.players as i32,
        };
        let me = PlayerInfo { name: self.room.player.clone(), ..PlayerInfo::default() };
        self.listen.start(setup, hosting, me, self.at, &mut Vec::new());
    }

    /// The hub and the other players, once for each frame.
    pub(crate) fn talk(&mut self, now: f64) {
        let Some(online) = &mut self.rooms.online else { return };
        match online.listen(now) {
            online::Out::Host(out) => self.carry_host(out, now),
            online::Out::Member(out) => self.carry_member(out, now),
        }
    }

    pub(crate) fn go_offline(&mut self) {
        if let Some(mut online) = self.rooms.online.take() {
            online.stop(self.at);
        }
    }

    /// Something for the room, when this page hosts one, and what comes of it.
    pub(crate) fn as_host(&mut self, now: f64, what: impl FnOnce(&mut Host, &mut Vec<host::Out>)) {
        let mut out = Vec::new();
        if let Some(host) = self.rooms.online.as_mut().and_then(Online::host) {
            what(host, &mut out);
        }
        self.carry_host(out, now);
    }

    fn carry_host(&mut self, out: Vec<host::Out>, now: f64) {
        for one in out {
            let Some(online) = &mut self.rooms.online else { return };
            match one {
                host::Out::Net(net) => online.carry(net),
                host::Out::Match(ask) => {
                    let mut out = Vec::new();
                    self.listen.peer(ask, &mut out);
                    self.carry(out, now);
                }
                host::Out::Checkpoint => {
                    let mut out = Vec::new();
                    self.listen.write_down(&mut out);
                    self.carry(out, now);
                }
                host::Out::Hosted(hosted) => {
                    online.account = Some(hosted.host_user_id);
                    self.runtime.tell(ClientEvent::Room(hosted.code));
                }
                host::Out::Refused(why) if why == "auth-required" => {
                    self.fail(Trouble::AuthRequired, signal::event::HOST);
                }
                host::Out::Chat(line) => self.has_said(&line),
                // Nothing hands a room over by hand.
                host::Out::Refused(_) | host::Out::Seats | host::Out::Transferred(_) => {}
            }
        }
    }

    /// The match, for whoever goes on with it when this page is gone.
    pub(crate) fn write_down(&mut self, now: f64) {
        let local = self.listen.local_player();
        let seats = self.rooms.online.as_mut().map(|online| online.seats(local)).unwrap_or_default();
        let written = self.listen.game().and_then(|game| {
            let tick = Match::tick_count(game);
            Some((online::pack(&seats, &game.host.checkpoint().ok()?), tick))
        });
        let mut out = Vec::new();
        self.listen.written_down(written, &mut out);
        self.carry(out, now);
    }

    pub(crate) fn carry_member(&mut self, out: Vec<join::Out>, now: f64) {
        for one in out {
            let Some(online) = &mut self.rooms.online else { return };
            match one {
                join::Out::Net(net) => online.carry(net),
                join::Out::Admitted(room) => self.runtime.tell(ClientEvent::Room(room.code)),
                join::Out::Joined(joined) => self.has_joined(joined, now),
                join::Out::Snapshot(bytes) => self.net.snapshot(&bytes, now),
                join::Out::Events(bytes) => self.net.reliable(&bytes, now),
                join::Out::Reconnecting => self.is_away(),
                join::Out::Migrating(_) => {
                    // The match moves: what was known of the old host's goes.
                    self.net.restart();
                    self.rooms.joined = None;
                    self.is_away();
                }
                join::Out::Promoted { hosted, checkpoint, .. } => {
                    self.become_host(hosted, checkpoint, now);
                    return;
                }
                join::Out::Ended(why) => self.has_ended(why),
                join::Out::Chat(line) => self.has_said(&line),
                join::Out::Connected(_) | join::Out::Peers(_) | join::Out::Clock(_) => {}
            }
        }
        self.start_prediction();
    }

    fn has_said(&mut self, line: &Chat) {
        let shown = ChatLine {
            name: line.name.clone(),
            team: line.team,
            text: line.text.clone(),
            team_only: line.team_only,
            system: line.from <= 0.0,
            ..ChatLine::default()
        };
        self.net.log.say(shown, self.net.now);
    }

    fn is_away(&mut self) {
        self.connected = false;
        self.runtime.tell(ClientEvent::Connection(Connection::Reconnecting));
    }

    fn has_joined(&mut self, joined: Joined, now: f64) {
        if !self.has_asked_for_map() {
            self.room.map.clone_from(&joined.map);
            self.load_map();
        }
        self.progress.finish(Part::Connect);
        self.connected = true;
        self.runtime.tell(ClientEvent::Connection(Connection::Connected));
        let had = self.rooms.joined.as_ref();
        let same = had.is_some_and(|had| had.code == joined.code && had.player_id == joined.player_id);
        self.rooms.joined = Some(joined);
        if !same {
            self.net.restart();
            self.send_loadouts(now);
            self.choose_class(now);
        }
    }

    /// The class of the menu.
    pub(crate) fn choose_class(&mut self, now: f64) {
        if let Some(class) = CLASS_CHOICES.iter().find(|class| **class == self.room.class) {
            self.ask(Command::Class(class), now);
        }
    }

    fn has_ended(&mut self, why: Ended) {
        let (code, detail) = match why {
            Ended::HostLeft => (Trouble::HostLeft, "the host left"),
            Ended::Kicked => (Trouble::Kicked, "kicked by the host"),
            Ended::AuthRequired => (Trouble::AuthRequired, signal::event::JOIN),
            Ended::ConnectionLost | Ended::RelayFull => (Trouble::PeerConnect, why.word()),
            Ended::WrongGame => (Trouble::WrongGame, why.word()),
            _ => (Trouble::Room, why.word()),
        };
        self.fail(code, detail);
    }

    /// The hub made this page the host: the match goes on here from what the host before wrote down, on our seat, and
    /// the others are let in on theirs. Without that it cannot go on.
    fn become_host(&mut self, hosted: Hosted, written: Option<Vec<u8>>, now: f64) {
        let written = written.as_deref().and_then(online::unpack).map(|(seats, game)| (seats, game.to_vec()));
        let (Some((seats, game)), Some(joined)) = (written, self.rooms.joined.take()) else {
            if let Some(online) = &mut self.rooms.online {
                online.emit(signal::close(false));
            }
            return self.fail(Trouble::HostLeft, "the host left (nothing to continue from)");
        };
        self.room = Room {
            map: joined.map,
            players: joined.max_players.max(0) as usize,
            bots: 0,
            difficulty: 1,
            class: self.room.class.clone(),
            player: hosted.host_name.clone(),
        };
        self.net.restart();
        self.listen = Listen::default();
        self.rooms.restore = Some(game);
        self.runtime.tell(ClientEvent::Room(hosted.code.clone()));
        let account = hosted.host_user_id.clone();
        self.open(joined.name, Some(joined.player_id));
        if let Some(online) = &mut self.rooms.online {
            online.account = Some(account);
        }
        self.as_host(now, |host, out| {
            host.start_promoted(hosted, now, out);
            host.seats_restored(seats, now, out);
        });
    }
}
