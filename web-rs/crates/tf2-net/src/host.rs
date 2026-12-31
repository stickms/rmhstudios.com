//! Hosting a match between peers from this page. The listen server runs it with the host as its local player; this
//! opens it to others: the room is announced at the hub, somebody the hub vouches for asks to join, gets a direct path
//! to here (or the hub's relay, when there is none), and plays over a link that [`Session`] looks after.
//!
//! The clock is the listen server's worker's ([`Host::upkeep`]), which keeps its pace while the page is in the
//! background.
//!
//! The room can move. The best placed member is named to the hub as the successor and is sent every checkpoint of the
//! match. When the host leaves, the match goes on there. A host can start that way too ([`Host::start_promoted`]): the
//! room is ours already, the match comes from the checkpoint, and everybody's seat is held for them.

use serde_json::Value;
use source_sim::game::data::find_tf2_map;

use crate::control::{Chat, HeldSeat, PeerRow, Summary};
use crate::direct::{self, Act, Direct, Event};
use crate::link::{Channel, Stats};
use crate::session::{self, Ask, LinkId, Packet, SeatInfo, Session, Settings};
use crate::signal::{self, Emit, Hosted, IceServer, JoinRequest, RelayReady, Room, SignalIn, event, servers_to_use};
use crate::wire;
use crate::words::{Goodbye, Path};

const UPDATE_MS: f64 = 2000.0;
/// How often the successor is chosen again.
const SUCCESSOR_MS: f64 = 1000.0;
/// Members of a promoted host ask before its session is there.
const WAITING_MAX: usize = 32;
/// A handover waits this long for the checkpoint, and looks this often.
const TRANSFER_MS: f64 = 3000.0;
const TRANSFER_LOOK_MS: f64 = 50.0;
/// Goodbyes have this long to leave before the connections close.
const GOODBYE_MS: f64 = 300.0;
/// More than the hub lets into a room.
const PEERS_MAX: usize = 32;

/// A connection of this page's to one other. Numbered from 1.
pub type ConnId = u32;

/// What a connection wants done, on whichever side.
#[derive(Clone, Debug, PartialEq)]
pub enum Net {
    Hub(Emit),
    /// To the hub: a packet that it relays. One that is not reliable may be dropped.
    Relay {
        packet: Vec<u8>,
        reliable: bool,
    },
    Direct(ConnId, Act),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    Net(Net),
    /// For the match, from a remote player.
    Match(Ask),
    /// The match should write itself down now.
    Checkpoint,
    /// The room is announced: its code, and the name the hub knows this host by.
    Hosted(Hosted),
    /// A line for the host's own HUD.
    Chat(Chat),
    Seats,
    /// The hub refused the room.
    Refused(String),
    /// What became of [`Host::transfer`].
    Transferred(bool),
}

#[derive(Debug)]
struct Peer {
    id: String,
    conn: ConnId,
    direct: Option<Direct>,
    slot: Option<u8>,
    link: Option<LinkId>,
}

#[derive(Debug)]
struct Transfer {
    sent: u32,
    deadline: f64,
    look_at: f64,
}

pub struct Options {
    /// A promoted host keeps the seat it had as a member.
    pub local_player: i32,
    /// The page's own ICE servers, for when the hub names none.
    pub servers: Option<Vec<IceServer>>,
    /// What the wall clock is ahead of the clock that `now` is of.
    pub wall_ms: f64,
}

pub struct Host {
    room: Room,
    options: Options,
    session: Option<Session>,
    hosted: Option<Hosted>,
    peers: Vec<Peer>,
    next_conn: ConnId,
    summary: Option<Summary>,
    updated_at: f64,
    chosen_at: f64,
    started: bool,
    stopped: bool,
    promoted: bool,
    successor: Option<(i32, Option<String>)>,
    waiting: Vec<JoinRequest>,
    held: Option<Vec<HeldSeat>>,
    transfer: Option<Transfer>,
    drop_at: Option<f64>,
    /// How many checkpoints went to a successor, and how large the last was.
    pub checkpoints_sent: u32,
    pub checkpoint_bytes: usize,
}

impl Host {
    pub fn new(room: Room, options: Options) -> Self {
        Self {
            room,
            options,
            session: None,
            hosted: None,
            peers: Vec::new(),
            next_conn: 1,
            summary: None,
            updated_at: 0.0,
            chosen_at: 0.0,
            started: false,
            stopped: false,
            promoted: false,
            successor: None,
            waiting: Vec::new(),
            held: None,
            transfer: None,
            drop_at: None,
            checkpoints_sent: 0,
            checkpoint_bytes: 0,
        }
    }

    /// Announces the room. To be called once the match runs.
    pub fn start(&mut self, out: &mut Vec<Out>) {
        if !self.started && !self.stopped {
            self.started = true;
            out.push(Out::Net(Net::Hub(self.room.emit(None))));
        }
    }

    /// The hub made this page the host. The session starts once the seats of the checkpoint are known.
    pub fn start_promoted(&mut self, hosted: Hosted, now: f64, out: &mut Vec<Out>) {
        if !self.started && !self.stopped {
            self.started = true;
            self.promoted = true;
            self.on_hosted(hosted, now, out);
        }
    }

    /// Who had a seat in the checkpoint.
    pub fn seats_restored(&mut self, seats: Vec<HeldSeat>, now: f64, out: &mut Vec<Out>) {
        if self.stopped || self.held.is_some() {
            return;
        }
        self.held = Some(seats);
        if let Some(hosted) = self.hosted.clone() {
            self.on_hosted(hosted, now, out);
        }
    }

    // ── Looking ─────────────────────────────────────────────────────────────────────────────────────────────────────

    pub fn code(&self) -> Option<&str> {
        self.hosted.as_ref().map(|h| h.code.as_str())
    }

    pub fn host_name(&self) -> Option<&str> {
        self.hosted.as_ref().map(|h| h.host_name.as_str())
    }

    pub fn seats(&self) -> Vec<SeatInfo> {
        self.session.as_ref().map(Session::seat_list).unwrap_or_default()
    }

    /// Who takes over when this host leaves.
    pub fn successor(&self) -> Option<i32> {
        self.successor.as_ref().map(|(player, _)| *player)
    }

    /// How everybody is connected, for the scoreboard.
    pub fn rows(&self) -> Vec<PeerRow> {
        self.session.as_ref().map(Session::peer_rows).unwrap_or_default()
    }

    /// The numbers of each open link: the member's id, whether it is relayed, and the rest.
    pub fn link_stats(&self) -> Vec<(&str, bool, Stats)> {
        let stats = |p: &Peer| Some(*self.session.as_ref()?.stats(p.link?)?);
        self.peers.iter().filter_map(|p| Some((p.id.as_str(), p.slot.is_some(), stats(p)?))).collect()
    }

    // ── From the match ──────────────────────────────────────────────────────────────────────────────────────────────

    /// One tick's packets for the members.
    pub fn deliver(&mut self, tick: f64, packets: &[Packet], now: f64, out: &mut Vec<Out>) {
        self.with_session(now, out, |session, said| session.deliver(tick, packets, now, said));
    }

    pub fn on_summary(&mut self, summary: Summary, now: f64, out: &mut Vec<Out>) {
        self.with_session(now, out, |session, said| session.on_summary(&summary, now, said));
        if summary.map != self.room.map
            && let Some(map) = find_tf2_map(&summary.map)
        {
            self.room.map.clone_from(&map.name);
            self.room.mode = Some(map.mode.clone());
            if let Some(session) = &mut self.session {
                session.set_map(&map.name, &map.mode);
            }
        }
        self.summary = Some(summary);
    }

    /// The match written down, for the successor.
    pub fn on_checkpoint(&mut self, packed: &[u8], now: f64, out: &mut Vec<Out>) {
        let Some(player) = self.successor().filter(|_| !self.stopped) else { return };
        let mut sent = false;
        self.with_session(now, out, |session, said| sent = session.send_checkpoint(player, packed, now, said));
        if sent {
            self.checkpoints_sent += 1;
            self.checkpoint_bytes = packed.len();
        }
    }

    // ── From the host's own HUD ─────────────────────────────────────────────────────────────────────────────────────

    /// The host's own line. Before the room is there, it is for the match alone, which the caller tells: false then.
    pub fn chat(&mut self, text: &str, team_only: bool, now: f64, out: &mut Vec<Out>) -> bool {
        self.with_session(now, out, |session, said| session.host_chat(text, team_only, now, said))
    }

    /// A line of the server's own.
    pub fn server_say(&mut self, text: &str, now: f64, out: &mut Vec<Out>) {
        self.with_session(now, out, |session, said| session.server_say(text, now, said));
    }

    pub fn kick(&mut self, player: i32, now: f64, out: &mut Vec<Out>) {
        let mut kicked = None;
        self.with_session(now, out, |session, said| kicked = session.kick(player, now, said));
        if let Some(peer) = kicked {
            if !peer.is_empty() {
                out.push(Out::Net(Net::Hub(signal::kick(&peer))));
            }
            self.drop_peer(&peer, now, out);
        }
    }

    /// Hands the match to a member: it is sent a fresh checkpoint, and this host leaves. [`Out::Transferred`] says how
    /// it went.
    pub fn transfer(&mut self, player: i32, now: f64, out: &mut Vec<Out>) {
        let Some(seat) = self.seats().into_iter().find(|s| s.player_id == player && s.can_take_over()) else {
            out.push(Out::Transferred(false));
            return;
        };
        self.name_successor(Some(&seat), out);
        out.push(Out::Checkpoint);
        self.transfer = Some(Transfer {
            sent: self.checkpoints_sent,
            deadline: now + TRANSFER_MS,
            look_at: now + TRANSFER_LOOK_MS,
        });
    }

    fn look_at_transfer(&mut self, now: f64, out: &mut Vec<Out>) {
        let Some(transfer) = &mut self.transfer else { return };
        let sent = self.checkpoints_sent != transfer.sent;
        if !sent && now < transfer.deadline && !self.stopped {
            transfer.look_at = now + TRANSFER_LOOK_MS;
            return;
        }
        self.transfer = None;
        if sent {
            self.stop(now, out);
        }
        out.push(Out::Transferred(sent));
    }

    // ── Time ────────────────────────────────────────────────────────────────────────────────────────────────────────

    /// The worker's heartbeat, about every 100 ms.
    pub fn upkeep(&mut self, now: f64, out: &mut Vec<Out>) {
        if self.stopped {
            return;
        }
        self.with_session(now, out, |session, said| session.update(now, said));
        if now - self.updated_at >= UPDATE_MS {
            self.send_update(now, out);
        }
        if now - self.chosen_at >= SUCCESSOR_MS {
            self.chosen_at = now;
            self.choose_successor(out);
        }
    }

    /// When [`Host::wake`] has something to do.
    pub fn wake_at(&self) -> Option<f64> {
        let paths = self.peers.iter().filter_map(|p| p.direct.as_ref()?.wake_at());
        let links = self.session.as_ref().and_then(Session::wake_at);
        paths.chain(links).chain(self.drop_at).chain(self.transfer.as_ref().map(|t| t.look_at)).min_by(f64::total_cmp)
    }

    pub fn wake(&mut self, now: f64, out: &mut Vec<Out>) {
        let conns: Vec<ConnId> = self.peers.iter().map(|p| p.conn).collect();
        for conn in conns {
            self.on_direct(conn, now, out, |direct, said| direct.wake(now, said));
        }
        self.with_session(now, out, |session, said| session.wake(now, said));
        if self.transfer.as_ref().is_some_and(|t| t.look_at <= now) {
            self.look_at_transfer(now, out);
        }
        if self.drop_at.is_some_and(|at| at <= now) {
            self.drop_at = None;
            let peers: Vec<String> = self.peers.iter().map(|p| p.id.clone()).collect();
            for peer in peers {
                self.drop_peer(&peer, now, out);
            }
        }
    }

    /// The host leaves. With a successor that had a checkpoint, the match goes on there.
    pub fn stop(&mut self, now: f64, out: &mut Vec<Out>) {
        if self.stopped {
            return;
        }
        self.stopped = true;
        let migrate = self.successor.is_some() && self.checkpoints_sent > 0;
        let why = if migrate { Goodbye::Migrating } else { Goodbye::HostLeft };
        self.with_session(now, out, |session, said| session.close(why, now, said));
        if self.hosted.is_some() {
            out.push(Out::Net(Net::Hub(signal::close(migrate))));
        }
        self.drop_at = Some(now + GOODBYE_MS);
    }

    // ── The successor ───────────────────────────────────────────────────────────────────────────────────────────────

    fn choose_successor(&mut self, out: &mut Vec<Out>) {
        let seats = self.seats();
        let named = self.successor.as_ref().and_then(|(player, peer)| {
            let seat = seats.iter().find(|s| s.player_id == *player && s.in_match && s.can_take_over())?;
            Some((seat, peer.as_deref() == Some(&seat.peer_id)))
        });
        match named {
            // It stays while it can, however close two round trips are. The hub knows members by an id that changes
            // when they come back.
            Some((_, true)) => {}
            Some((seat, false)) => self.name_successor(Some(seat), out),
            None => {
                let best = self.session.as_ref().and_then(Session::successor);
                self.name_successor(best.as_ref(), out);
            }
        }
    }

    fn name_successor(&mut self, seat: Option<&SeatInfo>, out: &mut Vec<Out>) {
        let named = seat.map(|s| (s.player_id, Some(s.peer_id.clone()).filter(|id| !id.is_empty())));
        if named == self.successor {
            return;
        }
        self.successor = named;
        if self.hosted.is_some() {
            let peer = self.successor.as_ref().and_then(|(_, peer)| peer.as_deref());
            out.push(Out::Net(Net::Hub(signal::successor(peer))));
        }
        // It needs the match now, not in two seconds.
        if seat.is_some() {
            out.push(Out::Checkpoint);
        }
    }

    // ── From the hub ────────────────────────────────────────────────────────────────────────────────────────────────

    /// One event of the hub, with what came with it.
    pub fn on_hub(&mut self, name: &str, data: &Value, now: f64, out: &mut Vec<Out>) {
        if self.stopped || !self.started {
            return;
        }
        match name {
            event::HOSTED => {
                if let Some(hosted) = Hosted::read(data) {
                    self.on_hosted(hosted, now, out);
                }
            }
            event::JOIN_REQUEST => {
                if let Some(ask) = JoinRequest::read(data) {
                    self.on_join_request(ask, now, out);
                }
            }
            event::SIGNAL => {
                if let Some(signal) = SignalIn::read(data).filter(|s| self.code() == Some(&s.code))
                    && let Some(conn) = self.peers.iter().find(|p| p.id == signal.from).map(|p| p.conn)
                {
                    self.on_direct(conn, now, out, |direct, said| direct.signal(signal.signal, said));
                }
            }
            event::RELAY_READY => {
                if let Some(ready) = RelayReady::read(data).filter(|r| self.code() == Some(&r.code)) {
                    self.on_relay_ready(&ready, now, out);
                }
            }
            event::PEER_LEFT => {
                if let Some(peer) = signal::peer_left(data) {
                    self.with_session(now, out, |session, said| session.hub_lost(&peer, now, said));
                    // A path that is still being made for somebody who went.
                    let open = self.peers.iter().find(|p| p.id == peer).is_some_and(|p| self.is_open(p));
                    if !open {
                        self.drop_peer(&peer, now, out);
                    }
                }
            }
            event::ERROR => {
                let word = |name: &str| data.get(name).and_then(Value::as_str);
                if word("event") == Some(event::HOST) && self.hosted.is_none() {
                    out.push(Out::Refused(word("code").unwrap_or("unavailable").to_owned()));
                }
            }
            _ => {}
        }
    }

    /// The connection to the hub is there again: the room has to be asked back. The links never needed the hub.
    pub fn hub_connected(&mut self, out: &mut Vec<Out>) {
        if let Some(hosted) = self.hosted.as_ref().filter(|_| !self.stopped) {
            out.push(Out::Net(Net::Hub(self.room.emit(Some((&hosted.code, &hosted.token))))));
        }
    }

    /// A packet of a member that the hub relays.
    pub fn on_relay(&mut self, bytes: &[u8], now: f64, out: &mut Vec<Out>) {
        let Some(packet) = wire::read_relayed(bytes).filter(|_| !self.stopped) else { return };
        let Some(link) = self.peers.iter().find(|p| p.slot == Some(packet.slot)).and_then(|p| p.link) else { return };
        let channel = if packet.reliable { Channel::Reliable } else { Channel::Unreliable };
        self.with_session(now, out, |session, said| session.received(link, channel, packet.payload, now, said));
    }

    fn on_hosted(&mut self, hosted: Hosted, now: f64, out: &mut Vec<Out>) {
        if self.stopped || self.hosted.as_ref().is_some_and(|had| had.code != hosted.code) {
            return;
        }
        self.hosted = Some(hosted.clone());
        if self.session.is_none() && (!self.promoted || self.held.is_some()) {
            let settings = Settings {
                code: hosted.code.clone(),
                map: self.room.map.clone(),
                mode: self.room.mode.clone().unwrap_or_else(|| "ctf".into()),
                name: self.room.name.clone(),
                max_players: self.room.max_players,
                host_user_id: hosted.host_user_id.clone(),
                host_name: hosted.host_name.clone(),
                local_player: self.options.local_player,
                wall_ms: self.options.wall_ms,
            };
            self.session = Some(Session::new(settings, now));
            if let Some(held) = self.held.clone() {
                self.with_session(now, out, |session, said| session.restore(&held, now, said));
            }
            if let Some(summary) = self.summary.clone() {
                self.with_session(now, out, |session, said| session.on_summary(&summary, now, said));
            }
            for ask in std::mem::take(&mut self.waiting) {
                self.answer(&ask, now, out);
            }
        }
        out.push(Out::Hosted(hosted));
        self.send_update(now, out);
    }

    fn on_join_request(&mut self, ask: JoinRequest, now: f64, out: &mut Vec<Out>) {
        if self.session.is_some() {
            self.answer(&ask, now, out);
        } else if self.waiting.len() < WAITING_MAX {
            self.waiting.push(ask);
        }
    }

    fn answer(&mut self, ask: &JoinRequest, now: f64, out: &mut Vec<Out>) {
        let Some(hosted) = self.hosted.as_ref().filter(|h| h.code == ask.code) else { return };
        let servers = servers_to_use(hosted.ice.as_ref(), self.options.servers.as_ref());
        let mut answer = None;
        self.with_session(now, out, |session, said| answer = Some(session.admit(ask, now, said)));
        let Some(answer) = answer else { return };
        if let Err(why) = answer {
            out.push(Out::Net(Net::Hub(signal::admit(&ask.peer_id, Some(why)))));
            return;
        }
        // Asked twice, while the first was on its way: from the start.
        self.drop_peer(&ask.peer_id, now, out);
        if self.peers.len() >= PEERS_MAX
            && let Some(old) = self.peers.iter().find(|p| !self.is_open(p)).map(|p| p.id.clone())
        {
            self.drop_peer(&old, now, out);
        }
        out.push(Out::Net(Net::Hub(signal::admit(&ask.peer_id, None))));
        let conn = self.next_conn;
        self.next_conn = self.next_conn.wrapping_add(1);
        let mut said = Vec::new();
        let direct = Direct::new(true, servers, now, &mut said);
        self.peers.push(Peer { id: ask.peer_id.clone(), conn, direct: Some(direct), slot: None, link: None });
        self.carry_out(conn, said, now, out);
    }

    fn on_relay_ready(&mut self, ready: &RelayReady, now: f64, out: &mut Vec<Out>) {
        let other = self.peers.iter().find(|p| p.slot == Some(ready.slot) && p.id != ready.peer_id);
        if let Some(other) = other.map(|p| p.id.clone()) {
            self.drop_peer(&other, now, out);
        }
        let Some(at) = self.peers.iter().position(|p| p.id == ready.peer_id) else { return };
        // The direct path won after all, or the hub says it twice.
        if self.peers[at].slot.is_some() || self.is_open(&self.peers[at]) {
            return;
        }
        let conn = self.peers[at].conn;
        self.on_direct(conn, now, out, Direct::close);
        let peer = &mut self.peers[at];
        peer.direct = None;
        peer.slot = Some(ready.slot);
        self.attach(at, Path::Relayed, now, out);
    }

    // ── Members ─────────────────────────────────────────────────────────────────────────────────────────────────────

    fn is_open(&self, peer: &Peer) -> bool {
        self.session.as_ref().zip(peer.link).is_some_and(|(session, link)| session.stats(link).is_some())
    }

    /// The channels of a member are open: they are a link's from now on.
    fn attach(&mut self, at: usize, path: Path, now: f64, out: &mut Vec<Out>) {
        let (Some(peer), false) = (self.peers.get_mut(at), self.stopped) else { return };
        let Some(session) = &mut self.session else { return };
        let link = session.connect(&peer.id, path, now);
        peer.link = Some(link);
        // Taken at once: what comes out of it may end this link, and its member is gone from the list then.
        let mut early = |channel| peer.direct.as_mut().map(|d| d.take_early(channel)).unwrap_or_default();
        let early = [Channel::Unreliable, Channel::Reliable].map(|channel| (channel, early(channel)));
        for (channel, messages) in early {
            for data in messages {
                self.with_session(now, out, |session, said| session.received(link, channel, &data, now, said));
            }
        }
        for channel in [Channel::Unreliable, Channel::Reliable] {
            self.with_session(now, out, |session, said| session.channel_opened(link, channel, now, said));
        }
    }

    fn drop_peer(&mut self, id: &str, now: f64, out: &mut Vec<Out>) {
        let Some(at) = self.peers.iter().position(|p| p.id == id) else { return };
        let mut peer = self.peers.remove(at);
        if let Some(direct) = &mut peer.direct {
            let mut said = Vec::new();
            direct.close(&mut said);
            self.carry_out(peer.conn, said, now, out);
        }
        if let Some(link) = peer.link {
            self.with_session(now, out, |session, said| session.close_link(link, now, said));
        }
    }

    /// What the browser says of a connection.
    pub fn on_event(&mut self, conn: ConnId, event: Event, now: f64, out: &mut Vec<Out>) {
        let Some(peer) = self.peers.iter().find(|p| p.conn == conn) else { return };
        let ready = event.is_of_channel() && peer.direct.as_ref().is_some_and(Direct::is_ready);
        let link = peer.link.filter(|_| ready);
        let Some(link) = link else {
            self.on_direct(conn, now, out, |direct, said| direct.event(event, now, said));
            return;
        };
        self.with_session(now, out, |session, said| match event {
            Event::Message(channel, data) => session.received(link, channel, &data, now, said),
            Event::Buffered(channel, bytes) => session.buffered(link, channel, bytes),
            Event::Drained => session.drained(link, now, said),
            Event::Closed(_) => session.channel_closed(link, now, said),
            _ => {}
        });
    }

    fn on_direct(
        &mut self,
        conn: ConnId,
        now: f64,
        out: &mut Vec<Out>,
        run: impl FnOnce(&mut Direct, &mut Vec<direct::Out>),
    ) {
        let direct = self.peers.iter_mut().find(|p| p.conn == conn).and_then(|p| p.direct.as_mut());
        let Some(direct) = direct else { return };
        let mut said = Vec::new();
        run(direct, &mut said);
        self.carry_out(conn, said, now, out);
    }

    fn carry_out(&mut self, conn: ConnId, said: Vec<direct::Out>, now: f64, out: &mut Vec<Out>) {
        for one in said {
            let at = self.peers.iter().position(|p| p.conn == conn);
            match (one, at) {
                (direct::Out::Act(act), _) => out.push(Out::Net(Net::Direct(conn, act))),
                (direct::Out::Signal(signal), Some(at)) => {
                    out.push(Out::Net(Net::Hub(signal.emit(Some(&self.peers[at].id)))));
                }
                (direct::Out::Ready { turn }, Some(at)) => {
                    self.attach(at, if turn { Path::Turn } else { Path::Direct }, now, out);
                }
                (direct::Out::Failed, Some(at)) if self.peers[at].link.is_none() => {
                    out.push(Out::Net(Net::Hub(signal::relay_start(Some(&self.peers[at].id)))));
                }
                _ => {}
            }
        }
    }

    /// Runs one thing on the session, if there is one, and passes on what it says.
    fn with_session(
        &mut self,
        now: f64,
        out: &mut Vec<Out>,
        run: impl FnOnce(&mut Session, &mut Vec<session::Out>),
    ) -> bool {
        let Some(session) = &mut self.session else { return false };
        let mut said = Vec::new();
        run(session, &mut said);
        for one in said {
            match one {
                session::Out::Send(link, channel, data) => {
                    let Some(peer) = self.peers.iter().find(|p| p.link == Some(link)) else { continue };
                    out.push(Out::Net(match peer.slot {
                        Some(slot) => {
                            let reliable = channel == Channel::Reliable;
                            Net::Relay { packet: wire::relayed(slot, reliable, &data), reliable }
                        }
                        None => Net::Direct(peer.conn, Act::Send(channel, data)),
                    }));
                }
                session::Out::Hang(link) => {
                    let peer = self.peers.iter().find(|p| p.link == Some(link));
                    if let Some(peer) = peer.filter(|p| p.direct.as_ref().is_some_and(|d| !d.is_closed())) {
                        out.push(Out::Net(Net::Direct(peer.conn, Act::CloseChannels)));
                    }
                }
                session::Out::Gone(link) => {
                    if let Some(peer) = self.peers.iter().find(|p| p.link == Some(link)).map(|p| p.id.clone()) {
                        self.drop_peer(&peer, now, out);
                    }
                }
                session::Out::Match(ask) => out.push(Out::Match(ask)),
                session::Out::Chat(line) => out.push(Out::Chat(line)),
                session::Out::Seats => out.push(Out::Seats),
            }
        }
        true
    }

    // ── The server browser ──────────────────────────────────────────────────────────────────────────────────────────

    fn send_update(&mut self, now: f64, out: &mut Vec<Out>) {
        let Some(summary) = self.summary.as_ref().filter(|_| self.hosted.is_some()) else { return };
        self.updated_at = now;
        out.push(Out::Net(Net::Hub(signal::update(&self.room.map, summary))));
    }
}
