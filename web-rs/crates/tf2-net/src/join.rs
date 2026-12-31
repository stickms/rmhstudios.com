//! Joining a match between peers: the hub is asked for the room and vouches for our account, the host lets us in and
//! offers a path, and we play over the link. With no path in time the hub relays.
//!
//! A link that drops, and was not ended by the host, is asked for again for thirty seconds: the host holds our seat.
//!
//! When the host leaves, the match goes on in another member's browser. It may be ours: the hub says `promoted`, and the
//! match starts from the newest checkpoint the host had sent us. Otherwise the hub says who hosts now, and we wait to be
//! let in there, on our old seat.

use serde_json::Value;
use source_sim::net::clock::ClockEstimate;

use crate::control::{Chat, Command, Joined, PeerRow};
use crate::direct::{self, Act, Direct, Event};
use crate::host::{ConnId, Net};
use crate::link::{Channel, Stats};
use crate::member::{self, End, Member};
use crate::signal::{
    self, Admitted, Hosted, IceServer, Join, Promoted, RelayReady, RoomEnd, SignalIn, event, servers_to_use,
};
use crate::wire;
use crate::words::{Goodbye, MIGRATE_GRACE_MS, Path, SEAT_GRACE_MS, words};

/// How long to wait for the hub to say who hosts next.
const MIGRATION_WAIT_MS: f64 = MIGRATE_GRACE_MS + 6000.0;
/// A dropped link is asked for again after this, when the hub has decided about a migration.
const REJOIN_MS: f64 = MIGRATE_GRACE_MS + 1000.0;
/// The host asks for the relay too, and gets to be first.
const RELAY_ASK_MS: f64 = 1500.0;
const UPKEEP_MS: f64 = 100.0;
/// The goodbye has this long to leave.
const LEAVE_MS: f64 = 200.0;
const CLOSE_MS: f64 = 300.0;

words!(
    /// Why it is over, for the player.
    Ended {
        HostLeft = "host-left",
        Kicked = "kicked",
        Refused = "refused",
        Full = "full",
        NoSuchRoom = "no-such-room",
        AuthRequired = "auth-required",
        ConnectionLost = "connection-lost",
        /// There is no path to the host, and the hub relays as many as it will.
        RelayFull = "relay-full",
        ServerError = "server-error",
        Locked = "locked",
        Password = "password",
        /// The room's match is another game's.
        WrongGame = "wrong-game",
    }
);

#[derive(Clone, Debug)]
pub enum Out {
    Net(Net),
    Admitted(Admitted),
    Connected(Path),
    Joined(Joined),
    Snapshot(Vec<u8>),
    Events(Vec<u8>),
    Chat(Chat),
    Peers(Vec<PeerRow>),
    Clock(ClockEstimate),
    /// The link dropped, and the seat is held.
    Reconnecting,
    /// The match moves to this account's browser. The next `Joined` starts from nothing, on our seat.
    Migrating(String),
    /// The match is ours, from this checkpoint. With none it cannot go on. Nothing more is said here.
    Promoted {
        hosted: Hosted,
        previous_host: String,
        checkpoint: Option<Vec<u8>>,
    },
    Ended(Ended),
}

#[derive(Clone, Debug, Default)]
pub struct Options {
    /// The game of this page, `tf2` or `csgo`. A room of another one is left.
    pub game: Option<&'static str>,
    pub spectate: bool,
    /// Whether this browser may take the match over.
    pub can_host: bool,
    pub password: Option<String>,
    /// The page's own ICE servers, for when the hub names none.
    pub servers: Option<Vec<IceServer>>,
}

pub struct Joining {
    code: String,
    options: Options,
    member: Option<Member>,
    direct: Option<Direct>,
    conn: ConnId,
    slot: Option<u8>,
    admitted: Option<Admitted>,
    path: Option<Path>,
    started: bool,
    ended: bool,
    ever_joined: bool,
    rejoin_until: Option<f64>,
    rejoin_at: Option<f64>,
    migration_at: Option<f64>,
    relay_at: Option<f64>,
    upkeep_at: Option<f64>,
    leave_at: Option<f64>,
    close_at: Option<f64>,
    checkpoint: Option<(Vec<u8>, f64)>,
    admitted_at: f64,
    /// How long the link took from being let in.
    pub connect_ms: Option<f64>,
    pub migrations: u32,
}

impl Joining {
    pub fn new(code: &str, options: Options) -> Self {
        Self {
            code: code.to_owned(),
            options,
            member: None,
            direct: None,
            conn: 0,
            slot: None,
            admitted: None,
            path: None,
            started: false,
            ended: false,
            ever_joined: false,
            rejoin_until: None,
            rejoin_at: None,
            migration_at: None,
            relay_at: None,
            upkeep_at: None,
            leave_at: None,
            close_at: None,
            checkpoint: None,
            admitted_at: 0.0,
            connect_ms: None,
            migrations: 0,
        }
    }

    pub fn start(&mut self, now: f64, out: &mut Vec<Out>) {
        if !self.started {
            self.started = true;
            self.upkeep_at = Some(now + UPKEEP_MS);
            self.ask(out);
        }
    }

    fn ask(&self, out: &mut Vec<Out>) {
        let join = Join {
            code: &self.code,
            spectate: self.options.spectate && !self.ever_joined,
            can_host: self.options.can_host,
            password: self.options.password.as_deref(),
        };
        out.push(Out::Net(Net::Hub(join.emit())));
    }

    pub fn path(&self) -> Option<Path> {
        self.path
    }

    pub fn stats(&self) -> Option<&Stats> {
        self.member.as_ref().map(|m| &m.link.stats)
    }

    pub fn ping_ms(&self) -> Option<f64> {
        self.member.as_ref()?.link.clock().map(|c| c.rtt_ms)
    }

    /// The size of the newest checkpoint, and when it came.
    pub fn checkpoint(&self) -> Option<(usize, f64)> {
        self.checkpoint.as_ref().map(|(bytes, at)| (bytes.len(), *at))
    }

    fn is_open(&self) -> bool {
        self.member.as_ref().is_some_and(|m| m.link.is_open())
    }

    // ── From the game ───────────────────────────────────────────────────────────────────────────────────────────────

    pub fn send_input(&mut self, packet: &[u8], now: f64, out: &mut Vec<Out>) {
        self.with_member(now, out, |member, said| member.send_input(packet, now, said));
    }

    /// A command or a line of chat.
    pub fn command(&mut self, command: Command, now: f64, out: &mut Vec<Out>) {
        self.with_member(now, out, |member, said| member.command(command, now, said));
    }

    /// Leaves for good: the host frees the seat at once.
    pub fn stop(&mut self, now: f64, out: &mut Vec<Out>) {
        if self.ended {
            return;
        }
        self.with_member(now, out, |member, said| member.leave(now, said));
        self.ended = true;
        self.stop_timers();
        out.push(Out::Net(Net::Hub(signal::leave())));
        self.leave_at = Some(now + LEAVE_MS);
        self.close_at = Some(now + CLOSE_MS);
    }

    // ── From the hub ────────────────────────────────────────────────────────────────────────────────────────────────

    pub fn on_hub(&mut self, name: &str, data: &Value, now: f64, out: &mut Vec<Out>) {
        if self.ended || !self.started {
            return;
        }
        match name {
            event::ADMITTED => {
                if let Some(admitted) = Admitted::read(data).filter(|a| a.code == self.code) {
                    self.on_admitted(admitted, now, out);
                }
            }
            event::SIGNAL => {
                if let Some(signal) = SignalIn::read(data).filter(|s| s.code == self.code && s.from == "host") {
                    self.with_direct(now, out, |direct, said| direct.signal(signal.signal, said));
                }
            }
            event::RELAY_READY => {
                if let Some(ready) = RelayReady::read(data).filter(|r| r.code == self.code) {
                    self.on_relay_ready(&ready, now, out);
                }
            }
            event::CLOSED => {
                if let Some((_, why)) = signal::closed(data).filter(|(code, _)| *code == self.code) {
                    self.on_room_end(why, now, out);
                }
            }
            event::MIGRATING => {
                if let Some((_, host)) = signal::migrating(data).filter(|(code, _)| *code == self.code) {
                    self.on_migrating(host, now, out);
                }
            }
            event::PROMOTED => {
                if let Some(promoted) = Promoted::read(data).filter(|p| p.hosted.code == self.code) {
                    self.on_promoted(promoted, now, out);
                }
            }
            event::ERROR => self.on_error(data, now, out),
            _ => {}
        }
    }

    /// The connection to the hub is there again, and our place in the room went with the old one. A link of our own does
    /// not need it.
    pub fn hub_connected(&mut self, out: &mut Vec<Out>) {
        let direct = matches!(self.path, Some(Path::Direct | Path::Turn));
        if !self.ended && self.admitted.is_some() && !direct {
            self.ask(out);
        }
    }

    /// A packet of the host that the hub relays.
    pub fn on_relay(&mut self, bytes: &[u8], now: f64, out: &mut Vec<Out>) {
        let Some(packet) = wire::read_relayed(bytes).filter(|_| self.slot.is_some() && !self.ended) else { return };
        let channel = if packet.reliable { Channel::Reliable } else { Channel::Unreliable };
        self.with_member(now, out, |member, said| member.received(channel, packet.payload, now, said));
    }

    fn on_error(&mut self, data: &Value, now: f64, out: &mut Vec<Out>) {
        let word = |name: &str| data.get(name).and_then(Value::as_str);
        match word("event") {
            Some(event::RELAY_START) => {
                if !self.is_open() {
                    self.end(Ended::RelayFull, now, out);
                }
            }
            Some(event::JOIN) => {
                let why = match word("code") {
                    Some("rate-limited") => return,
                    Some("no-such-room") if self.ever_joined => Ended::HostLeft,
                    Some("no-such-room") => Ended::NoSuchRoom,
                    Some("room-full") => Ended::Full,
                    Some("kicked") => Ended::Kicked,
                    Some("auth-required") => Ended::AuthRequired,
                    Some("locked") => Ended::Locked,
                    Some("password") => Ended::Password,
                    _ => Ended::Refused,
                };
                self.end(why, now, out);
            }
            _ => {}
        }
    }

    fn on_room_end(&mut self, why: RoomEnd, now: f64, out: &mut Vec<Out>) {
        let why = match why {
            RoomEnd::Kicked => Ended::Kicked,
            RoomEnd::Refused => Ended::Refused,
            RoomEnd::Full => Ended::Full,
            RoomEnd::RelayOverflow => Ended::ConnectionLost,
            // With a link that is open, the host says goodbye itself.
            RoomEnd::HostLeft | RoomEnd::HostClosed if self.is_open() => return,
            RoomEnd::HostLeft | RoomEnd::HostClosed => Ended::HostLeft,
        };
        self.end(why, now, out);
    }

    fn on_migrating(&mut self, host: String, now: f64, out: &mut Vec<Out>) {
        self.migrations += 1;
        self.clear_waits();
        self.tear_down(now, out);
        self.admitted = None;
        out.push(Out::Migrating(host));
        // If the new host never lets us in, we ask ourselves.
        self.wait_for_migration(now);
    }

    fn on_promoted(&mut self, promoted: Promoted, now: f64, out: &mut Vec<Out>) {
        self.migrations += 1;
        // Nothing is said to the hub: our place in the room became the room.
        self.ended = true;
        self.stop_timers();
        self.tear_down(now, out);
        out.push(Out::Promoted {
            hosted: promoted.hosted,
            previous_host: promoted.previous_host,
            checkpoint: self.checkpoint.take().map(|(bytes, _)| bytes),
        });
    }

    // ── Connecting ──────────────────────────────────────────────────────────────────────────────────────────────────

    fn on_admitted(&mut self, admitted: Admitted, now: f64, out: &mut Vec<Out>) {
        self.clear_waits();
        self.admitted = Some(admitted.clone());
        self.admitted_at = now;
        self.connect_ms = None;
        let servers = servers_to_use(admitted.ice.as_ref(), self.options.servers.as_ref());
        let game = admitted.game.unwrap_or("tf2");
        out.push(Out::Admitted(admitted));
        if self.options.game.is_some_and(|ours| ours != game) {
            self.stop(now, out);
            out.push(Out::Ended(Ended::WrongGame));
            return;
        }
        self.tear_down(now, out);
        self.relay_at = None;
        self.conn = self.conn.wrapping_add(1);
        let mut said = Vec::new();
        self.direct = Some(Direct::new(false, servers, now, &mut said));
        self.carry_out(said, now, out);
    }

    fn on_relay_ready(&mut self, ready: &RelayReady, now: f64, out: &mut Vec<Out>) {
        let ours = self.admitted.as_ref().is_some_and(|a| a.peer_id == ready.peer_id);
        if !ours || self.slot.is_some() || self.is_open() {
            return;
        }
        self.close_direct(now, out);
        self.slot = Some(ready.slot);
        self.connect(Path::Relayed, now, out);
    }

    fn connect(&mut self, path: Path, now: f64, out: &mut Vec<Out>) {
        if self.ended {
            return;
        }
        if let Some(mut old) = self.member.take() {
            old.close(now, &mut Vec::new());
        }
        self.path = Some(path);
        self.connect_ms = Some(now - self.admitted_at);
        out.push(Out::Connected(path));
        self.member = Some(Member::new(path != Path::Relayed, now));
        for channel in [Channel::Unreliable, Channel::Reliable] {
            let early = self.direct.as_mut().map(|d| d.take_early(channel)).unwrap_or_default();
            for data in early {
                self.with_member(now, out, |member, said| member.received(channel, &data, now, said));
            }
        }
        for channel in [Channel::Unreliable, Channel::Reliable] {
            self.with_member(now, out, |member, said| member.channel_opened(channel, now, said));
        }
    }

    /// What the browser says of our connection.
    pub fn on_event(&mut self, conn: ConnId, event: Event, now: f64, out: &mut Vec<Out>) {
        if conn != self.conn {
            return;
        }
        if !event.is_of_channel() || !self.direct.as_ref().is_some_and(Direct::is_ready) {
            self.with_direct(now, out, |direct, said| direct.event(event, now, said));
            return;
        }
        self.with_member(now, out, |member, said| match event {
            Event::Message(channel, data) => member.received(channel, &data, now, said),
            Event::Buffered(channel, bytes) => member.link.buffered(channel, bytes),
            Event::Drained => member.drained(now, said),
            Event::Closed(_) => member.channel_closed(now, said),
            _ => {}
        });
    }

    fn with_direct(&mut self, now: f64, out: &mut Vec<Out>, run: impl FnOnce(&mut Direct, &mut Vec<direct::Out>)) {
        let Some(direct) = &mut self.direct else { return };
        let mut said = Vec::new();
        run(direct, &mut said);
        self.carry_out(said, now, out);
    }

    fn carry_out(&mut self, said: Vec<direct::Out>, now: f64, out: &mut Vec<Out>) {
        for one in said {
            match one {
                direct::Out::Act(act) => out.push(Out::Net(Net::Direct(self.conn, act))),
                direct::Out::Signal(signal) => out.push(Out::Net(Net::Hub(signal.emit(None)))),
                direct::Out::Ready { turn } => self.connect(if turn { Path::Turn } else { Path::Direct }, now, out),
                direct::Out::Failed => {
                    if !self.is_open() {
                        self.relay_at = Some(now + RELAY_ASK_MS);
                    }
                }
            }
        }
    }

    fn with_member(&mut self, now: f64, out: &mut Vec<Out>, run: impl FnOnce(&mut Member, &mut Vec<member::Out>)) {
        let Some(member) = &mut self.member else { return };
        let mut said = Vec::new();
        run(member, &mut said);
        for one in said {
            self.member_says(one, now, out);
        }
    }

    fn member_says(&mut self, one: member::Out, now: f64, out: &mut Vec<Out>) {
        match one {
            member::Out::Send(channel, data) => out.push(Out::Net(match self.slot {
                Some(slot) => {
                    let reliable = channel == Channel::Reliable;
                    Net::Relay { packet: wire::relayed(slot, reliable, &data), reliable }
                }
                None => Net::Direct(self.conn, Act::Send(channel, data)),
            })),
            member::Out::Hang => {
                if self.direct.as_ref().is_some_and(|d| !d.is_closed()) {
                    out.push(Out::Net(Net::Direct(self.conn, Act::CloseChannels)));
                }
            }
            // We left, and the link is only there for the goodbye.
            _ if self.ended => {}
            member::Out::Joined(info) => {
                self.ever_joined = true;
                self.rejoin_until = None;
                out.push(Out::Joined(info));
            }
            member::Out::Snapshot(data) => out.push(Out::Snapshot(data)),
            member::Out::Events(data) => out.push(Out::Events(data)),
            member::Out::Chat(line) => out.push(Out::Chat(line)),
            member::Out::Peers(rows) => out.push(Out::Peers(rows)),
            member::Out::Clock(estimate) => out.push(Out::Clock(estimate)),
            member::Out::Checkpoint(data) => self.checkpoint = Some((data, now)),
            member::Out::Ended(why) => self.on_link_end(why, now, out),
        }
    }

    fn on_link_end(&mut self, why: End, now: f64, out: &mut Vec<Out>) {
        match why {
            End::Host(Goodbye::HostLeft) => return self.end(Ended::HostLeft, now, out),
            End::Host(Goodbye::Kicked) => return self.end(Ended::Kicked, now, out),
            End::Host(Goodbye::ServerError | Goodbye::MapFailed) => return self.end(Ended::ServerError, now, out),
            End::Host(Goodbye::Congested | Goodbye::Migrating) | End::Link(_) => {}
        }
        self.tear_down(now, out);
        if why == End::Host(Goodbye::Migrating) || self.checkpoint.is_some() {
            // The hub decides who hosts next. The old host's door is not the one to knock on.
            out.push(Out::Reconnecting);
            self.wait_for_migration(now);
            return;
        }
        let until = *self.rejoin_until.get_or_insert(now + SEAT_GRACE_MS);
        if now > until {
            return self.end(Ended::ConnectionLost, now, out);
        }
        out.push(Out::Reconnecting);
        self.rejoin_at = Some(now + REJOIN_MS);
    }

    fn close_direct(&mut self, now: f64, out: &mut Vec<Out>) {
        self.with_direct(now, out, Direct::close);
        self.direct = None;
    }

    fn tear_down(&mut self, now: f64, out: &mut Vec<Out>) {
        self.close_direct(now, out);
        self.slot = None;
        self.path = None;
        self.member = None;
    }

    fn end(&mut self, why: Ended, now: f64, out: &mut Vec<Out>) {
        if self.ended {
            return;
        }
        self.ended = true;
        self.stop_timers();
        self.tear_down(now, out);
        out.push(Out::Ended(why));
    }

    // ── Time ────────────────────────────────────────────────────────────────────────────────────────────────────────

    fn wait_for_migration(&mut self, now: f64) {
        self.migration_at.get_or_insert(now + MIGRATION_WAIT_MS);
    }

    fn clear_waits(&mut self) {
        self.rejoin_at = None;
        self.migration_at = None;
    }

    fn stop_timers(&mut self) {
        self.clear_waits();
        self.upkeep_at = None;
        self.relay_at = None;
    }

    /// When [`Joining::wake`] has something to do.
    pub fn wake_at(&self) -> Option<f64> {
        let ours = [self.rejoin_at, self.migration_at, self.relay_at, self.upkeep_at, self.leave_at, self.close_at];
        let direct = self.direct.as_ref().and_then(Direct::wake_at);
        ours.into_iter().flatten().chain(direct).min_by(f64::total_cmp)
    }

    pub fn wake(&mut self, now: f64, out: &mut Vec<Out>) {
        let due = |at: &mut Option<f64>| at.take_if(|at| *at <= now).is_some();
        if due(&mut self.upkeep_at) {
            self.upkeep_at = Some(now + UPKEEP_MS);
            self.with_member(now, out, |member, said| member.update(now, said));
        }
        self.with_direct(now, out, |direct, said| direct.wake(now, said));
        if due(&mut self.relay_at) && self.slot.is_none() && !self.is_open() && !self.ended {
            out.push(Out::Net(Net::Hub(signal::relay_start(None))));
        }
        // Either is asked once, and only when nobody has let us in meanwhile.
        let again = [due(&mut self.rejoin_at), due(&mut self.migration_at)].into_iter().filter(|due| *due).count();
        if self.member.is_none() && !self.ended {
            (0..again).for_each(|_| self.ask(out));
        }
        if due(&mut self.leave_at) {
            self.with_member(now, out, |member, said| member.close(now, said));
        }
        if due(&mut self.close_at) {
            self.tear_down(now, out);
        }
    }
}
