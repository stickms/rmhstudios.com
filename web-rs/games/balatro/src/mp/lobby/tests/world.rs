//! A whole multiplayer world on one fake clock (`__tests__/session/world.test-support.ts`): a small copy of the hub's
//! rooms, peer connections on in-memory channels, and a Lua that validates every message as the mailbox does.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use crate::mp::bridge_codec::{encode_js_line, parse_l2j, split_l2j};
use crate::mp::bridge_protocol::{J2L, L2J};
use crate::mp::history::MemoryKv;
use crate::mp::lobby::context::RuntimeDeps;
use crate::mp::lobby::runtime::{MpRuntime, RuntimeOptions, StartIntent};
use crate::mp::rejoin::rejoin_store::MemorySnapshotStore;
use crate::mp::rng::Rng;
use crate::mp::seams::{
    BridgeLike, Cancel, FsLike, HubAccount, HubLike, HubStatus, OnL2j, OnS2c, OnStatus, PeerAttempt,
    PeerConnectOptions, PeerConnector, PeerSignalIn, Scheduler,
};
use crate::mp::types::{GameEvent, LobbyState, RefMsg};
use crate::mp::value::{Value, to_value};
use crate::net::events::*;
use crate::p2p::fake_channel::{FakeConnection, FakeNet, FakeSched, PathConfig, fake_connection};
use crate::p2p::wire::{ReliableAssembler, decode_control};
use crate::p2p::{
    ChannelLike, ChannelPair, Failed, OnEvent, OnMessage, PathKind, ReadyState, Role as PeerRole, SdpType, SendError,
    SessionDescriptionLike, SignalOut, decode_relay, encode_relay, relay_slot_of,
};

pub const T0: f64 = 1_762_000_000_000.0;
const HASH: &str = "aaaaaaaaaaaaaaaaaaaaaaaa-v1";
const LATENCY: f64 = 2.0;
const CODE: &str = "ABCDEF";

fn sched(net: &Rc<FakeNet>) -> Rc<dyn Scheduler> {
    Rc::new(FakeSched(net.clone()))
}

/* ─── The hub ────────────────────────────────────────────────────────────── */

#[derive(Clone)]
struct Member {
    peer_id: String,
    user: String,
    sock: Option<u64>,
    spectator: bool,
    admitted: bool,
}

struct Room {
    token: String,
    host_sock: Option<u64>,
    host_user: String,
    host_peer: String,
    members: Vec<Member>,
    kicked: Vec<String>,
    seats: Vec<String>,
    forfeited: Vec<String>,
    state: Option<RoomState>,
}

#[derive(Default)]
struct Server {
    room: Option<Room>,
    socks: Vec<(u64, Weak<FakeHub>)>,
    peers: u32,
}

pub struct HubServer {
    net: Rc<FakeNet>,
    s: RefCell<Server>,
}

impl HubServer {
    fn emit(&self, sock: Option<u64>, msg: S2C) {
        let Some(sock) = sock else { return };
        let Some(hub) = self.s.borrow().socks.iter().find(|e| e.0 == sock).and_then(|e| e.1.upgrade()) else { return };
        hub.deliver(sock, msg);
    }

    fn peer_id(&self, slot: u32) -> String {
        let mut s = self.s.borrow_mut();
        s.peers += 1;
        format!("peer{:06}{slot:02x}", s.peers)
    }

    fn room<R>(&self, f: impl FnOnce(&mut Room) -> R) -> Option<R> {
        self.s.borrow_mut().room.as_mut().map(f)
    }

    fn join_request(&self, m: &Member, name: &str) -> S2C {
        let rejoin = self.room(|r| r.seats.contains(&m.user)).unwrap_or(false);
        S2C::JoinRequest(JoinRequest {
            peer_id: m.peer_id.clone(),
            user_id: m.user.clone(),
            name: name.to_uppercase(),
            avatar_url: None,
            role: if m.spectator { Role::Spectator } else { Role::Player },
            rejoin,
        })
    }

    fn fail(&self, sock: u64, event: &str, code: HubErrorCode, held: Option<&str>) {
        let held_code = held.map(str::to_owned);
        self.emit(Some(sock), S2C::Error(HubError { event: event.to_owned(), code, held_code }));
    }

    fn handle(self: &Rc<Self>, sock: u64, user: &str, msg: C2S) {
        let name = msg.name();
        match msg {
            C2S::Host(d) => {
                let resumed = d.resume.as_ref().and_then(|r| {
                    self.room(|room| {
                        (r.code == CODE && r.token == room.token && room.host_user == user).then(|| {
                            room.host_sock = Some(sock);
                        })
                    })
                    .flatten()
                });
                if resumed.is_none() {
                    if self.s.borrow().room.is_some() {
                        return self.fail(sock, name, HubErrorCode::SeatHeld, Some(CODE));
                    }
                    let host_peer = self.peer_id(0);
                    self.s.borrow_mut().room = Some(Room {
                        token: "t".repeat(24),
                        host_sock: Some(sock),
                        host_user: user.to_owned(),
                        host_peer,
                        members: Vec::new(),
                        kicked: Vec::new(),
                        seats: vec![user.to_owned()],
                        forfeited: Vec::new(),
                        state: None,
                    });
                }
                let hosted = self.room(|r| Hosted {
                    code: CODE.to_owned(),
                    token: r.token.clone(),
                    peer_id: r.host_peer.clone(),
                    ice: Vec::new(),
                });
                if let Some(hosted) = hosted {
                    self.emit(Some(sock), S2C::Hosted(hosted));
                }
            }
            C2S::Join(d) => {
                if d.code != CODE || self.s.borrow().room.is_none() {
                    return self.fail(sock, name, HubErrorCode::NotFound, None);
                }
                let error = self.room(|r| {
                    let rejoin = r.seats.iter().any(|u| u == user);
                    let started = r.state.as_ref().is_some_and(|s| s.started);
                    if r.kicked.iter().any(|u| u == user) {
                        Some(HubErrorCode::Kicked)
                    } else if r.forfeited.iter().any(|u| u == user) {
                        Some(HubErrorCode::Forfeited)
                    } else if d.role == Role::Player && !rejoin && started {
                        Some(HubErrorCode::Started)
                    } else {
                        None
                    }
                });
                if let Some(Some(code)) = error {
                    return self.fail(sock, name, code, None);
                }
                let slot = self.room(|r| {
                    r.members.retain(|m| m.user != user);
                    (1..=15).find(|s| !r.members.iter().any(|m| relay_slot_of(&m.peer_id) == Some(*s))).unwrap_or(1)
                });
                let peer_id = self.peer_id(u32::from(slot.unwrap_or(1)));
                let m = Member {
                    peer_id: peer_id.clone(),
                    user: user.to_owned(),
                    sock: Some(sock),
                    spectator: d.role == Role::Spectator,
                    admitted: false,
                };
                let Some((host, host_user)) = self.room(|r| {
                    r.members.push(m.clone());
                    (r.host_sock, r.host_user.clone())
                }) else {
                    return;
                };
                let joining = Joining { code: CODE.to_owned(), peer_id, host_user_id: host_user };
                self.emit(Some(sock), S2C::Joining(joining));
                self.emit(host, self.join_request(&m, user));
            }
            C2S::Admit(d) => {
                let found = self.room(|r| {
                    let i = r.members.iter().position(|m| m.peer_id == d.peer_id)?;
                    let target = r.members[i].sock;
                    if d.accept {
                        r.members[i].admitted = true;
                        if !r.members[i].spectator && !r.seats.contains(&r.members[i].user) {
                            r.seats.push(r.members[i].user.clone());
                        }
                    } else {
                        r.members.remove(i);
                    }
                    Some((target, r.host_peer.clone()))
                });
                let Some(Some((target, host_peer_id))) = found else { return };
                if d.accept {
                    let admitted = Admitted { code: CODE.to_owned(), ice: Vec::new(), host_peer_id };
                    self.emit(target, S2C::Admitted(admitted));
                } else {
                    let reason = d.reason.map_or_else(|| "host-refused".to_owned(), |r| crate::mp::types::name_of(&r));
                    self.emit(target, S2C::Rejected(Rejected { code: CODE.to_owned(), reason }));
                }
            }
            C2S::Signal(d) => {
                let route = self.room(|r| {
                    if r.host_sock == Some(sock) {
                        let to = d.to.as_deref()?;
                        let m = r.members.iter().find(|m| m.peer_id == to)?;
                        Some((m.sock, r.host_peer.clone()))
                    } else {
                        let m = r.members.iter().find(|m| m.sock == Some(sock))?;
                        Some((r.host_sock, m.peer_id.clone()))
                    }
                });
                if let Some(Some((to, from))) = route {
                    let down = SignalDown { from, description: d.description, candidate: d.candidate };
                    self.emit(to, S2C::Signal(down));
                }
            }
            C2S::RelayStart => {}
            C2S::Relay(bytes) => {
                let Some(frame) = decode_relay(&bytes) else { return };
                let route = self.room(|r| {
                    if r.host_sock == Some(sock) {
                        let m = r.members.iter().find(|m| relay_slot_of(&m.peer_id) == Some(frame.slot))?;
                        Some((m.sock, frame.slot))
                    } else {
                        let m = r.members.iter().find(|m| m.sock == Some(sock))?;
                        Some((r.host_sock, relay_slot_of(&m.peer_id)?))
                    }
                });
                if let Some(Some((to, slot))) = route {
                    self.emit(to, S2C::Relay(encode_relay(slot, frame.reliable, frame.payload)));
                }
            }
            C2S::State(d) => {
                self.room(|r| r.state = Some(d));
            }
            C2S::Kick(d) => {
                let out = self.room(|r| {
                    let i = r.members.iter().position(|m| m.peer_id == d.peer_id)?;
                    let m = r.members.remove(i);
                    r.seats.retain(|u| *u != m.user);
                    r.kicked.push(m.user.clone());
                    Some(m)
                });
                if let Some(Some(m)) = out {
                    let rejected = Rejected { code: CODE.to_owned(), reason: "kicked".to_owned() };
                    self.emit(m.sock, S2C::Rejected(rejected));
                    let left = MemberLeft { peer_id: m.peer_id, user_id: m.user, reason: LeftReason::Kicked };
                    self.emit(Some(sock), S2C::MemberLeft(left));
                }
            }
            C2S::ForfeitSeat(d) => {
                self.room(|r| {
                    r.seats.retain(|u| *u != d.user_id);
                    r.forfeited.push(d.user_id);
                });
            }
            C2S::Leave => {
                let is_host = self.room(|r| r.host_sock == Some(sock)).unwrap_or(false);
                if is_host {
                    self.room(|r| r.seats.retain(|u| u != user));
                    self.promote();
                    return;
                }
                let out = self.room(|r| {
                    r.seats.retain(|u| u != user);
                    let i = r.members.iter().position(|m| m.sock == Some(sock))?;
                    let m = r.members.remove(i);
                    Some((r.host_sock, m))
                });
                if let Some(Some((host, m))) = out {
                    let left = MemberLeft { peer_id: m.peer_id, user_id: m.user, reason: LeftReason::Left };
                    self.emit(host, S2C::MemberLeft(left));
                }
            }
            C2S::SeatQuery => {
                let seat = self.room(|r| {
                    r.seats.iter().any(|u| u == user).then(|| Seat {
                        code: Some(CODE.to_owned()),
                        host_online: r.host_sock.is_some(),
                        run_id: r.state.as_ref().and_then(|s| s.run_id.clone()),
                        started: r.state.as_ref().is_some_and(|s| s.started),
                    })
                });
                let none = Seat { code: None, host_online: false, run_id: None, started: false };
                self.emit(Some(sock), S2C::Seat(seat.flatten().unwrap_or(none)));
            }
            _ => {}
        }
    }

    /// The host is gone: the named successor (else the first admitted player) takes the room.
    fn promote(self: &Rc<Self>) {
        let next = self.room(|r| {
            let named = r.state.as_ref().and_then(|s| s.successor.clone());
            let ok = |m: &Member| m.admitted && !m.spectator && m.sock.is_some();
            let i = r
                .members
                .iter()
                .position(|m| ok(m) && Some(&m.peer_id) == named.as_ref())
                .or_else(|| r.members.iter().position(ok))?;
            let m = r.members.remove(i);
            r.host_sock = m.sock;
            r.host_user = m.user.clone();
            r.host_peer = m.peer_id;
            Some((r.host_sock, r.token.clone(), r.host_peer.clone(), r.host_user.clone(), r.members.clone()))
        });
        let Some(next) = next else { return };
        let Some((host, token, host_peer_id, host_user_id, members)) = next else {
            self.s.borrow_mut().room = None;
            return;
        };
        self.emit(host, S2C::Promote(Promote { code: CODE.to_owned(), token, ice: Vec::new() }));
        for m in members {
            let changed = HostChanged {
                code: CODE.to_owned(),
                host_peer_id: host_peer_id.clone(),
                host_user_id: host_user_id.clone(),
            };
            self.emit(m.sock, S2C::HostChanged(changed));
            self.emit(host, self.join_request(&m, &m.user));
        }
    }

    fn disconnect(self: &Rc<Self>, sock: u64) {
        let gone = self.room(|r| {
            if r.host_sock == Some(sock) {
                r.host_sock = None;
                return (true, None);
            }
            let away = r.members.iter_mut().find(|m| m.sock == Some(sock)).map(|m| {
                m.sock = None;
                (r.host_sock, m.peer_id.clone())
            });
            (false, away)
        });
        match gone {
            Some((true, _)) => {
                let me = self.clone();
                drop(sched(&self.net).after(2_000.0, Box::new(move || me.promote())));
            }
            Some((false, Some((host, peer_id)))) => {
                self.emit(host, S2C::MemberAway(MemberAway { peer_id, away: true }));
            }
            _ => {}
        }
    }

    pub fn room_state(&self) -> Option<RoomState> {
        self.room(|r| r.state.clone()).flatten()
    }
}

/* ─── The hub as one peer sees it ────────────────────────────────────────── */

pub struct FakeHub {
    me: Weak<FakeHub>,
    server: Rc<HubServer>,
    user: String,
    sock: Cell<u64>,
    online: Cell<bool>,
    /// The socket is not up yet: emits are lost, as in the browser.
    connecting: Cell<bool>,
    ids: Cell<u32>,
    listeners: RefCell<Vec<(u32, &'static str, OnS2c)>>,
    status_listeners: RefCell<Vec<(u32, OnStatus)>>,
    pub emitted: RefCell<Vec<C2S>>,
}

impl FakeHub {
    fn deliver(&self, sock: u64, msg: S2C) {
        // Every payload must pass the schema the real client checks.
        let msg = match msg.data() {
            Some(data) => parse_s2c(msg.name(), &data).unwrap_or_else(|| panic!("hub sent an invalid {}", msg.name())),
            None => msg,
        };
        let me = self.me.clone();
        self.server.net.at(self.server.net.now() + LATENCY, move || {
            let Some(me) = me.upgrade() else { return };
            if me.sock.get() != sock || !me.online.get() {
                return;
            }
            let listeners: Vec<OnS2c> =
                me.listeners.borrow().iter().filter(|l| l.1 == msg.name()).map(|l| l.2.clone()).collect();
            for f in listeners {
                f(&msg);
            }
        });
    }

    pub fn start_connecting(&self) {
        self.connecting.set(true);
    }

    /// The first connect.
    pub fn connect_first(&self) {
        self.connecting.set(false);
        let listeners: Vec<OnStatus> = self.status_listeners.borrow().iter().map(|l| l.1.clone()).collect();
        for f in listeners {
            f(HubStatus::Connected, false, None);
        }
    }

    /// The socket drops (tab closed, network gone).
    pub fn drop_line(&self) {
        if !self.online.replace(false) {
            return;
        }
        self.server.disconnect(self.sock.get());
        let listeners: Vec<OnStatus> = self.status_listeners.borrow().iter().map(|l| l.1.clone()).collect();
        for f in listeners {
            f(HubStatus::Offline, false, None);
        }
    }
}

impl HubLike for FakeHub {
    fn status(&self) -> HubStatus {
        if self.connecting.get() {
            HubStatus::Connecting
        } else if self.online.get() {
            HubStatus::Connected
        } else {
            HubStatus::Offline
        }
    }
    fn emit(&self, msg: C2S) {
        if !self.online.get() || self.connecting.get() {
            return;
        }
        self.emitted.borrow_mut().push(msg.clone());
        let me = self.me.clone();
        let sock = self.sock.get();
        self.server.net.at(self.server.net.now() + LATENCY, move || {
            if let Some(me) = me.upgrade().filter(|me| me.sock.get() == sock && me.online.get()) {
                me.server.handle(sock, &me.user, msg);
            }
        });
    }
    fn on(&self, event: &'static str, f: OnS2c) -> Cancel {
        let id = self.ids.replace(self.ids.get() + 1);
        self.listeners.borrow_mut().push((id, event, f));
        let me = self.me.clone();
        Box::new(move || {
            if let Some(me) = me.upgrade() {
                me.listeners.borrow_mut().retain(|l| l.0 != id);
            }
        })
    }
    fn on_status(&self, f: OnStatus) -> Cancel {
        let id = self.ids.replace(self.ids.get() + 1);
        self.status_listeners.borrow_mut().push((id, f));
        let me = self.me.clone();
        Box::new(move || {
            if let Some(me) = me.upgrade() {
                me.status_listeners.borrow_mut().retain(|l| l.0 != id);
            }
        })
    }
    fn account(&self, done: Box<dyn FnOnce(Option<HubAccount>)>) {
        done(Some(HubAccount { id: self.user.clone(), name: self.user.to_uppercase(), avatar_url: None }));
    }
    fn destroy(&self) {
        self.drop_line();
    }
}

/* ─── Lua and the files ──────────────────────────────────────────────────── */

#[derive(Default)]
pub struct FakeLua {
    pub sent: RefCell<Vec<J2L>>,
    pub invalid: RefCell<Vec<String>>,
    handlers: Rc<RefCell<Vec<(u32, String, OnL2j)>>>,
    seq: Cell<u64>,
}

impl BridgeLike for FakeLua {
    fn send(&self, msg: &J2L) -> i64 {
        self.seq.set(self.seq.get() + 1);
        if let Err(e) = encode_js_line(self.seq.get(), msg) {
            self.invalid.borrow_mut().push(format!("{e:?}: {msg:?}"));
            return -1;
        }
        self.sent.borrow_mut().push(msg.clone());
        self.seq.get() as i64
    }
    fn on(&self, t: &str, f: OnL2j) -> Cancel {
        let id = self.seq.replace(self.seq.get() + 1) as u32;
        self.handlers.borrow_mut().push((id, t.to_owned(), f));
        let handlers = self.handlers.clone();
        Box::new(move || handlers.borrow_mut().retain(|h| h.0 != id))
    }
}

impl FakeLua {
    /// Lua sends a message, checked as the mailbox checks it.
    pub fn emit(&self, msg: L2J) {
        let (t, d) = split_l2j(&msg);
        self.seq.set(self.seq.get() + 1);
        let line = Value::Obj(
            [("s", Value::Num(self.seq.get() as f64)), ("t", Value::Str(t.clone())), ("d", d)].into_iter().collect(),
        );
        let parsed = parse_l2j(&line).unwrap_or_else(|e| panic!("fake Lua sent an invalid {t}: {e:?}"));
        let handlers: Vec<OnL2j> = self.handlers.borrow().iter().filter(|h| h.1 == t).map(|h| h.2.clone()).collect();
        for f in handlers {
            f(&parsed.msg, parsed.s);
        }
    }

    pub fn all<R>(&self, f: impl Fn(&J2L) -> Option<R>) -> Vec<R> {
        self.sent.borrow().iter().filter_map(f).collect()
    }
    pub fn lobby(&self) -> Option<LobbyState> {
        self.all(|m| match m {
            J2L::LobbyView { state, .. } => Some((**state).clone()),
            _ => None,
        })
        .pop()
    }
    pub fn outcomes(&self) -> Vec<(RefMsg, u64)> {
        self.all(|m| match m {
            J2L::Outcome { o, hs } => Some((o.clone(), *hs)),
            _ => None,
        })
    }
    pub fn count(&self, t: &str) -> usize {
        self.outcomes().iter().filter(|(o, _)| to_value(o).get("t").and_then(Value::as_str) == Some(t)).count()
    }
    pub fn errors(&self) -> Vec<String> {
        self.all(|m| match m {
            J2L::LobbyError { code } => Some(code.clone()),
            _ => None,
        })
    }
    pub fn run_id(&self) -> Option<String> {
        self.all(|m| match m {
            J2L::MatchStart(m) => Some(m.started.run_id.clone()),
            _ => None,
        })
        .pop()
    }
}

#[derive(Default)]
pub struct MemFs(pub RefCell<Vec<(String, Vec<u8>)>>);

impl FsLike for MemFs {
    fn read_file(&self, path: &str) -> Option<Vec<u8>> {
        self.0.borrow().iter().find(|f| f.0 == path).map(|f| f.1.clone())
    }
    fn write_file(&self, path: &str, data: &[u8]) -> bool {
        self.0.borrow_mut().retain(|f| f.0 != path);
        self.0.borrow_mut().push((path.to_owned(), data.to_vec()));
        true
    }
    fn exists(&self, path: &str) -> bool {
        self.0.borrow().iter().any(|f| f.0 == path)
    }
    fn mkdir(&self, _: &str) -> bool {
        true
    }
}

/* ─── Peer connections ───────────────────────────────────────────────────── */

/// The envelopes sent over every reliable channel, as text.
pub type Tape = Rc<RefCell<Vec<String>>>;

struct Taped {
    inner: Rc<dyn ChannelLike>,
    tape: Tape,
    assembler: RefCell<ReliableAssembler>,
}

impl ChannelLike for Taped {
    fn ready_state(&self) -> ReadyState {
        self.inner.ready_state()
    }
    fn buffered_amount(&self) -> usize {
        self.inner.buffered_amount()
    }
    fn buffered_amount_low_threshold(&self) -> usize {
        self.inner.buffered_amount_low_threshold()
    }
    fn set_buffered_amount_low_threshold(&self, bytes: usize) {
        self.inner.set_buffered_amount_low_threshold(bytes);
    }
    fn send(&self, data: &[u8]) -> Result<(), SendError> {
        if let Ok(Some(message)) = self.assembler.borrow_mut().push(data)
            && let Some(text) = decode_control(&message)
        {
            self.tape.borrow_mut().push(text.to_owned());
        }
        self.inner.send(data)
    }
    fn set_on_message(&self, f: OnMessage) {
        self.inner.set_on_message(f);
    }
    fn set_on_open(&self, f: OnEvent) {
        self.inner.set_on_open(f);
    }
    fn set_on_close(&self, f: OnEvent) {
        self.inner.set_on_close(f);
    }
    fn set_on_buffered_amount_low(&self, f: OnEvent) {
        self.inner.set_on_buffered_amount_low(f);
    }
    fn close(&self) {
        self.inner.close();
    }
}

#[derive(Default)]
pub struct Wires {
    conns: RefCell<Vec<(String, Rc<FakeConnection>)>>,
    seq: Cell<i32>,
    pub tape: Tape,
}

impl Wires {
    fn tape(&self, pair: ChannelPair) -> ChannelPair {
        let reliable = Rc::new(Taped { inner: pair.reliable, tape: self.tape.clone(), assembler: RefCell::default() });
        ChannelPair { unreliable: pair.unreliable, reliable }
    }
}

pub struct FakeConnector {
    net: Rc<FakeNet>,
    wires: Rc<Wires>,
    pub block_direct: Cell<bool>,
    mine: RefCell<Vec<Rc<FakeConnection>>>,
}

struct Attempt {
    handle: Box<dyn Fn(PeerSignalIn)>,
    done: Rc<Cell<bool>>,
}

impl PeerAttempt for Attempt {
    fn handle(&self, signal: PeerSignalIn) {
        (self.handle)(signal);
    }
    fn close(&self) {
        self.done.set(true);
    }
}

fn description(kind: SdpType, sdp: &str) -> SignalOut {
    SignalOut { description: Some(SessionDescriptionLike { kind, sdp: sdp.to_owned() }), candidate: None }
}

impl FakeConnector {
    /// Every channel this peer used dies at once (the tab closed).
    pub fn kill(&self) {
        for c in self.mine.borrow().iter() {
            c.host.reliable.kill();
            c.host.unreliable.kill();
        }
    }
}

struct Connector(Rc<FakeConnector>);

impl PeerConnector for Connector {
    fn connect(&self, o: PeerConnectOptions) -> Rc<dyn PeerAttempt> {
        let this = self.0.clone();
        let done = Rc::new(Cell::new(false));
        let (timeout, failed) = (done.clone(), o.on_failed.clone());
        this.net.at(this.net.now() + 8_000.0, move || {
            if !timeout.replace(true) {
                failed(Failed::Timeout);
            }
        });
        let of = done.clone();
        let handle: Box<dyn Fn(PeerSignalIn)> = if o.role == PeerRole::Host {
            this.wires.seq.set(this.wires.seq.get() + 1);
            let seq = this.wires.seq.get();
            let token = format!("fake-sdp-{seq}");
            if !this.block_direct.get() {
                let path = PathConfig { latency_ms: 5.0, seed: seq, ..PathConfig::default() };
                let conn = Rc::new(fake_connection(&this.net, path, 100.0));
                this.mine.borrow_mut().push(conn.clone());
                this.wires.conns.borrow_mut().push((token.clone(), conn));
            }
            (o.signal)(description(SdpType::Offer, &token));
            let on_channels = o.on_channels.clone();
            Box::new(move |s| {
                let answer = s.description.is_some_and(|d| d.kind == SdpType::Answer);
                let conn = this.wires.conns.borrow().iter().find(|c| c.0 == token).map(|c| c.1.clone());
                if let Some(conn) = conn.filter(|_| answer && !of.get() && !this.block_direct.get()) {
                    of.set(true);
                    on_channels(this.wires.tape(conn.host.channels()), PathKind::Direct);
                }
            })
        } else {
            let (on_channels, signal) = (o.on_channels.clone(), o.signal.clone());
            Box::new(move |s| {
                let Some(d) = s.description.filter(|d| d.kind == SdpType::Offer) else { return };
                let conn = this.wires.conns.borrow().iter().find(|c| c.0 == d.sdp).map(|c| c.1.clone());
                let Some(conn) = conn.filter(|_| !of.get() && !this.block_direct.get()) else { return };
                this.mine.borrow_mut().push(conn.clone());
                of.set(true);
                on_channels(this.wires.tape(conn.member.channels()), PathKind::Direct);
                signal(description(SdpType::Answer, &d.sdp));
            })
        };
        Rc::new(Attempt { handle, done })
    }
}

/* ─── Peers and the world ────────────────────────────────────────────────── */

pub struct Peer {
    pub hub: Rc<FakeHub>,
    pub lua: Rc<FakeLua>,
    pub connector: Rc<FakeConnector>,
    pub kv: Rc<MemoryKv>,
    pub fs: Rc<MemFs>,
    pub snapshots: Rc<MemorySnapshotStore>,
    pub runtime: Rc<MpRuntime>,
}

#[derive(Default)]
pub struct PeerOptions {
    pub intent: Option<StartIntent>,
    pub block_direct: bool,
    /// Reuse storage (a reload of the same browser).
    pub reload_of: Option<(Rc<MemoryKv>, Rc<MemorySnapshotStore>)>,
}

pub struct World {
    pub net: Rc<FakeNet>,
    pub server: Rc<HubServer>,
    pub wires: Rc<Wires>,
    rng: Rc<RefCell<Rng>>,
    socks: Cell<u64>,
    peers: RefCell<Vec<Rc<Peer>>>,
}

impl World {
    pub fn new() -> Self {
        let net = FakeNet::new();
        net.advance(T0);
        Self {
            server: Rc::new(HubServer { net: net.clone(), s: RefCell::default() }),
            net,
            wires: Rc::default(),
            rng: Rc::new(RefCell::new(Rng::new(12_345))),
            socks: Cell::new(0),
            peers: RefCell::default(),
        }
    }

    pub fn peer(&self, id: &str, o: PeerOptions) -> Rc<Peer> {
        self.socks.set(self.socks.get() + 1);
        let sock = self.socks.get();
        let server = self.server.clone();
        let hub = Rc::new_cyclic(|me| FakeHub {
            me: me.clone(),
            server,
            user: id.to_owned(),
            sock: Cell::new(sock),
            online: Cell::new(true),
            connecting: Cell::new(false),
            ids: Cell::new(0),
            listeners: RefCell::default(),
            status_listeners: RefCell::default(),
            emitted: RefCell::default(),
        });
        self.server.s.borrow_mut().socks.push((sock, Rc::downgrade(&hub)));
        let lua = Rc::new(FakeLua::default());
        let connector = Rc::new(FakeConnector {
            net: self.net.clone(),
            wires: self.wires.clone(),
            block_direct: Cell::new(o.block_direct),
            mine: RefCell::default(),
        });
        let (kv, snapshots) = o.reload_of.unwrap_or_default();
        let fs = Rc::new(MemFs::default());
        let (n, user) = (Cell::new(0_u32), id.to_owned());
        let (ids, seeds) = (self.rng.clone(), self.rng.clone());
        let deps = RuntimeDeps {
            bridge: lua.clone(),
            hub: hub.clone(),
            connector: Rc::new(Connector(connector.clone())),
            sched: sched(&self.net),
            fs: Some(fs.clone()),
            kv: Some(kv.clone()),
            snapshots: Some(snapshots.clone()),
            content_hash: HASH.to_owned(),
            test_build: true,
            random_id: Rc::new(move || {
                n.set(n.get() + 1);
                format!("{user}r{}{}", n.get(), ids.borrow_mut().int(1_000_000))
            }),
            random_seed: Rc::new(|| "SEEDABCD".to_owned()),
            random_int: Rc::new(move || seeds.borrow_mut().int(0x7fff_ffff) as i64),
            log: Rc::new(|_, _| {}),
            blocked_ids: None,
            packs: None,
        };
        let options = RuntimeOptions {
            intent: o.intent.unwrap_or(StartIntent::Menu),
            invite: None,
            language: Some("en-US".to_owned()),
        };
        let runtime = MpRuntime::new(deps, options);
        let peer = Rc::new(Peer { hub, lua, connector, kv, fs, snapshots, runtime });
        self.peers.borrow_mut().push(peer.clone());
        peer
    }

    pub fn step(&self, ms: f64) {
        let end = self.net.now() + ms;
        while self.net.now() < end {
            self.net.advance((self.net.now() + 10.0).min(end));
        }
    }

    pub fn until(&self, what: &str, max_ms: f64, check: impl Fn() -> bool) {
        let end = self.net.now() + max_ms;
        self.net.settle();
        while !check() {
            assert!(self.net.now() < end, "timed out waiting for {what}");
            self.step(10.0);
        }
    }

    /// Nobody sent Lua an invalid message; then the runtimes stop.
    pub fn close(&self) {
        for p in self.peers.borrow().iter() {
            assert_eq!(*p.lua.invalid.borrow(), Vec::<String>::new());
            p.runtime.stop();
        }
    }
}

/* ─── Scenario helpers ───────────────────────────────────────────────────── */

pub fn lobby_with(w: &World, names: &[&str], blocked: &[&str]) -> Vec<Rc<Peer>> {
    let host = w.peer("alice", PeerOptions::default());
    w.step(20.0);
    host.lua.emit(L2J::UiCreateLobby {
        queue_mode: QueueMode::PvpNemesis,
        kind: crate::mp::bridge_protocol::CreateKind::Private,
    });
    w.until("hosted", 5_000.0, || host.lua.lobby().is_some_and(|l| l.code == CODE));
    let mut all = vec![host];
    for name in names {
        let m = w.peer(name, PeerOptions { block_direct: blocked.contains(name), ..Default::default() });
        w.step(20.0);
        m.lua.emit(L2J::UiJoin { code: CODE.to_owned() });
        all.push(m);
    }
    let n = all.len();
    w.until("everyone in the lobby", 30_000.0, || {
        all.iter().all(|p| p.lua.lobby().is_some_and(|l| l.players.len() == n))
    });
    all
}

pub fn start_match(w: &World, all: &[Rc<Peer>], options: &[(&str, Value)]) {
    for (key, value) in options {
        all[0].lua.emit(L2J::UiSetOption { key: (*key).to_owned(), value: value.clone() });
    }
    for m in &all[1..] {
        m.lua.emit(L2J::UiReady { ready: true });
    }
    w.until("can start", 5_000.0, || {
        all[0]
            .lua
            .all(|m| match m {
                J2L::LobbyView { can_start, .. } => Some(*can_start),
                _ => None,
            })
            .last()
            == Some(&true)
    });
    all[0].lua.emit(L2J::UiStart {});
    w.until("match_start everywhere", 5_000.0, || all.iter().all(|p| p.lua.run_id().is_some()));
}

pub fn ev(p: &Peer, e: GameEvent) {
    p.lua.emit(L2J::Ev { e });
}
