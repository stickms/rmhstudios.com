//! Carries the packets between a player who hosts a world and the guests, so that neither side ever learns the other's
//! address (docs/hosted-worlds.md). It runs no world and reads no game: the site signs who may come, and from then on it
//! moves packets between two sockets. The world runs on the host's machine.
//!
//! It can not be used to flood others. It answers a stranger only to a token the site signed, never with more bytes
//! than came in, and passes game traffic only between two addresses that each showed such a token on that very port.
//!
//! One thread, and nothing is allocated for a packet that is passed on. Only `H`, `G` and `B` cost more, a few a minute
//! for each player.

use std::collections::{HashMap, VecDeque};
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket as StdSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use mio::net::UdpSocket;
use mio::{Events, Interest, Poll, Token};
use socket2::{Domain, Socket, Type};

use crate::packet::{self, Pass, Role, Seal};

const HOST_GONE: Duration = Duration::from_secs(20);
const LINE_GONE: Duration = Duration::from_secs(60);
/// How long a side says nothing before a pass that has run out may move it. A game that is there speaks twice a second.
const SILENT: Duration = Duration::from_secs(1);
const SWEEP: Duration = Duration::from_millis(500);
/// Lines one player may hold at once: a second try while the first is still dying.
const LINES_EACH: usize = 3;
/// Packets taken from one socket before the others get their turn.
const TURN: usize = 64;
const MAIN: usize = 0;

pub struct Options {
    pub secret: String,
    pub bind: Ipv4Addr,
    pub port: u16,
    /// The lines take the ports after `port`, one each. As many guests at once as there are.
    pub lines: u16,
    /// Bytes a second one line may carry, both ways together.
    pub line_bytes: u32,
    /// The same for all lines together. The site is on this machine too.
    pub total_bytes: u32,
}

#[derive(Clone, Copy)]
pub struct Clock {
    pub at: Instant,
    pub unix: u64,
}

impl Clock {
    pub fn now() -> Self {
        Self { at: Instant::now(), unix: SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
    }
}

/// Read by `/health`, on a thread of its own.
#[derive(Default)]
pub struct Counts {
    pub hosts: AtomicU64,
    pub lines: AtomicU64,
    pub free: AtomicU64,
    pub bytes: AtomicU64,
    pub packets: AtomicU64,
    pub dropped: AtomicU64,
    /// Unix seconds of the last sweep. An old one says that the loop hangs.
    pub alive: AtomicU64,
}

/// Holds two seconds' worth: a save goes through at once, a flood does not.
struct Bucket {
    rate: f64,
    left: f64,
    filled: Instant,
}

impl Bucket {
    fn new(rate: u32, now: Instant) -> Self {
        Self { rate: rate.into(), left: rate.into(), filled: now }
    }

    #[inline]
    fn holds(&mut self, bytes: f64, now: Instant) -> bool {
        let since = now.saturating_duration_since(self.filled).as_secs_f64();
        self.left = (self.left + since * self.rate).min(2.0 * self.rate);
        self.filled = now;
        self.left >= bytes
    }
}

struct Host {
    epoch: u64,
    user: Box<str>,
    control: SocketAddr,
    seen: Instant,
}

/// Where one of the two is, and when a packet last came from there.
#[derive(Clone, Copy)]
struct Side {
    at: SocketAddr,
    spoke: Instant,
}

struct Line {
    socket: UdpSocket,
    port: u16,
    world: Box<str>,
    epoch: u64,
    guest_user: Box<str>,
    host_user: Box<str>,
    /// Where the guest called from. Told to nobody.
    asked: SocketAddr,
    guest: Option<Side>,
    host: Option<Side>,
    heard: bool,
    told: u8,
    used: Instant,
    budget: Bucket,
}

pub struct Crossing {
    options: Options,
    seal: Seal,
    poll: Poll,
    events: Events,
    main: UdpSocket,
    hosts: HashMap<Box<str>, Host>,
    /// Line `i` has the port `options.port + 1 + i` and the token `i + 1`.
    lines: Vec<Option<Line>>,
    /// The least lately used port first, so late packets of a line that ended find nobody.
    free: VecDeque<usize>,
    budget: Bucket,
    /// Sockets that may still hold packets. The system says so only once.
    ready: VecDeque<usize>,
    /// By token: whether it stands in `ready`.
    waits: Box<[bool]>,
    swept: Instant,
    counts: Arc<Counts>,
    buffer: Box<[u8; 65536]>,
}

fn open(at: Ipv4Addr, port: u16) -> io::Result<UdpSocket> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, None)?;
    // Room for a save that comes all at once. The system may give less, and that is no reason to stop.
    let _ = socket.set_recv_buffer_size(1 << 20);
    let _ = socket.set_send_buffer_size(1 << 20);
    socket.set_nonblocking(true)?;
    socket.bind(&SocketAddr::from((at, port)).into())?;
    Ok(UdpSocket::from_std(StdSocket::from(socket)))
}

impl Crossing {
    pub fn open(options: Options, clock: Clock) -> io::Result<Self> {
        let poll = Poll::new()?;
        let mut main = open(options.bind, options.port)?;
        poll.registry().register(&mut main, Token(MAIN), Interest::READABLE)?;
        let lines = usize::from(options.lines);
        let crossing = Self {
            seal: Seal::new(&options.secret),
            poll,
            events: Events::with_capacity(1024),
            main,
            hosts: HashMap::new(),
            lines: (0..lines).map(|_| None).collect(),
            free: (0..lines).collect(),
            budget: Bucket::new(options.total_bytes, clock.at),
            ready: VecDeque::with_capacity(lines + 1),
            waits: vec![false; lines + 1].into(),
            swept: clock.at,
            counts: Arc::default(),
            buffer: Box::new([0; 65536]),
            options,
        };
        crossing.count(clock);
        Ok(crossing)
    }

    pub fn counts(&self) -> Arc<Counts> {
        Arc::clone(&self.counts)
    }

    pub fn run(mut self) -> io::Result<()> {
        loop {
            self.turn(SWEEP, Clock::now)?;
        }
    }

    /// Waits for packets, at most so long, and sees to one turn of each socket that has some.
    pub fn turn(&mut self, wait: Duration, clock: impl Fn() -> Clock) -> io::Result<()> {
        let wait = if self.ready.is_empty() { wait } else { Duration::ZERO };
        if let Err(error) = self.poll.poll(&mut self.events, Some(wait))
            && error.kind() != io::ErrorKind::Interrupted
        {
            return Err(error);
        }
        for event in &self.events {
            let at = event.token().0;
            if !std::mem::replace(&mut self.waits[at], true) {
                self.ready.push_back(at);
            }
        }
        let now = clock();
        for _ in 0..self.ready.len() {
            let Some(at) = self.ready.pop_front() else { break };
            let more = if at == MAIN { self.read_main(now) } else { self.read_line(at - 1, now) };
            self.waits[at] = more;
            if more {
                self.ready.push_back(at);
            }
        }
        if now.at.saturating_duration_since(self.swept) >= SWEEP {
            self.sweep(now);
        }
        Ok(())
    }

    /// True while there may be more.
    fn read_main(&mut self, now: Clock) -> bool {
        // Longer than any packet to this port. What does not fit is none.
        let mut bytes = [0; 2048];
        for _ in 0..TURN {
            match self.main.recv_from(&mut bytes) {
                Ok((length, from)) => self.on_main(&bytes[..length], from, now),
                Err(error) => return error.kind() != io::ErrorKind::WouldBlock,
            }
        }
        true
    }

    fn say(&self, bytes: &[u8], to: SocketAddr) {
        // Not sent is lost on the way, as any packet may be.
        let _ = self.main.send_to(bytes, to);
    }

    fn on_main(&mut self, bytes: &[u8], from: SocketAddr, now: Clock) {
        let Some((kind, rest)) = packet::read(bytes) else { return };
        if kind == b'L' {
            return self.on_heard(rest, from);
        }
        if kind == b'S' {
            return self.on_asked(rest, from, now);
        }
        if kind != b'H' && kind != b'G' {
            return;
        }
        let Some(pass) = self.seal.read(rest, now.unix) else { return };
        match (kind, pass.role) {
            (b'H', Role::Host) => self.on_host(pass, from, now),
            (b'G', Role::Guest) => self.on_guest(&pass, from, now),
            _ => {}
        }
    }

    /// `S` with a nonce and a note: the site asks for the numbers. Told only to a machine on a network of our own that
    /// shows the note the site signs for it, and in fewer bytes than came in.
    fn on_asked(&self, rest: &[u8], from: SocketAddr, now: Clock) {
        if !near(from.ip()) {
            return;
        }
        let Some((nonce, note)) = rest.split_first_chunk() else { return };
        if self.seal.read(note, now.unix).is_none_or(|pass| pass.role != Role::Stats) {
            return;
        }
        let counts = &self.counts;
        let numbers = [&counts.hosts, &counts.lines, &counts.free, &counts.bytes, &counts.packets, &counts.dropped]
            .map(|count| count.load(Relaxed));
        self.say(&packet::numbers(nonce, numbers), from);
    }

    fn on_host(&mut self, pass: Pass, from: SocketAddr, now: Clock) {
        // The site numbers its hosts. One that was replaced is not listened to. The lines to the host before stay until
        // they fall silent: over them he tells his guests that there is a new one.
        if self.hosts.get(&pass.world).is_some_and(|known| known.epoch > pass.epoch) {
            return;
        }
        let host = Host { epoch: pass.epoch, user: pass.user, control: from, seen: now.at };
        self.hosts.insert(pass.world, host);
        self.say(&packet::answer(b'h'), from);
    }

    fn on_guest(&mut self, pass: &Pass, from: SocketAddr, now: Clock) {
        let host = self.hosts.get(&pass.world).filter(|host| host.epoch == pass.epoch);
        let Some((host_user, control)) = host.map(|host| (host.user.clone(), host.control)) else {
            return self.say(&packet::answer(b'w'), from);
        };
        let own = || self.lines.iter().enumerate().filter_map(|(at, line)| Some((at, line.as_ref()?)));
        let own = || own().filter(|(_, line)| line.guest_user == pass.user);
        let same = |line: &Line| line.world == pass.world && line.epoch == pass.epoch && line.asked == from;
        if let Some((_, line)) = own().find(|(_, line)| same(line)) {
            return self.say(&packet::line(b'g', line.port), from);
        }
        if own().count() >= LINES_EACH
            && let Some((oldest, _)) = own().min_by_key(|(_, line)| line.used)
        {
            self.drop_line(oldest);
        }
        let Some(port) = self.lay(pass, host_user, from, now) else {
            return self.say(&packet::answer(b'w'), from);
        };
        self.say(&packet::line(b'l', port), control);
        self.say(&packet::line(b'g', port), from);
        self.count(now);
    }

    fn lay(&mut self, pass: &Pass, host_user: Box<str>, asked: SocketAddr, now: Clock) -> Option<u16> {
        let at = self.free.pop_front()?;
        let port = self.options.port + 1 + u16::try_from(at).ok()?;
        let socket = open(self.options.bind, port).and_then(|mut socket| {
            self.poll.registry().register(&mut socket, Token(at + 1), Interest::READABLE)?;
            Ok(socket)
        });
        let socket = match socket {
            Ok(socket) => socket,
            Err(error) => {
                eprintln!("[crossing] line {port}: {error}");
                self.free.push_back(at);
                return None;
            }
        };
        self.lines[at] = Some(Line {
            socket,
            port,
            world: pass.world.clone(),
            epoch: pass.epoch,
            guest_user: pass.user.clone(),
            host_user,
            asked,
            guest: None,
            host: None,
            heard: false,
            told: 1,
            used: now.at,
            budget: Bucket::new(self.options.line_bytes, now.at),
        });
        Some(port)
    }

    fn on_heard(&mut self, rest: &[u8], from: SocketAddr) {
        let &[high, low, ..] = rest else { return };
        let Some(at) = u16::from_be_bytes([high, low]).checked_sub(self.options.port + 1) else { return };
        let Some(Some(line)) = self.lines.get_mut(usize::from(at)) else { return };
        if self.hosts.get(&line.world).is_some_and(|host| host.control == from) {
            line.heard = true;
        }
    }

    /// True while there may be more.
    fn read_line(&mut self, at: usize, now: Clock) -> bool {
        let Some(Some(line)) = self.lines.get_mut(at) else { return false };
        let (mut bytes, mut packets, mut dropped) = (0, 0, 0);
        let mut more = true;
        for _ in 0..TURN {
            let (length, from) = match line.socket.recv_from(&mut self.buffer[..]) {
                Ok(got) => got,
                Err(error) => {
                    // An address that cannot be reached is told here too, and is no reason to stop.
                    more = error.kind() != io::ErrorKind::WouldBlock;
                    break;
                }
            };
            let got = &self.buffer[..length];
            if let Some((kind, rest)) = packet::read(got) {
                if kind == b'B'
                    && let Some(pass) = self.seal.signed(rest)
                {
                    line.meet(&pass, from, now);
                }
                continue;
            }
            let (side, other) = if line.guest.is_some_and(|side| side.at == from) {
                (&mut line.guest, line.host)
            } else if line.host.is_some_and(|side| side.at == from) {
                (&mut line.host, line.guest)
            } else {
                continue;
            };
            if let Some(side) = side {
                side.spoke = now.at;
            }
            let Some(Side { at: to, .. }) = other else { continue };
            let size = length as f64;
            if !line.budget.holds(size, now.at) || !self.budget.holds(size, now.at) {
                dropped += 1;
                continue;
            }
            line.budget.left -= size;
            self.budget.left -= size;
            line.used = now.at;
            if line.socket.send_to(got, to).is_ok() {
                bytes += length as u64;
                packets += 1;
            } else {
                dropped += 1;
            }
        }
        self.counts.bytes.fetch_add(bytes, Relaxed);
        self.counts.packets.fetch_add(packets, Relaxed);
        self.counts.dropped.fetch_add(dropped, Relaxed);
        more
    }

    pub fn sweep(&mut self, now: Clock) {
        self.swept = now.at;
        let since = |then: Instant| now.at.saturating_duration_since(then);
        self.hosts.retain(|_, host| since(host.seen) <= HOST_GONE);
        for at in 0..self.lines.len() {
            let Some(line) = &mut self.lines[at] else { continue };
            if since(line.used) > LINE_GONE {
                self.drop_line(at);
            } else if !line.heard
                && line.told < 10
                && let Some(host) = self.hosts.get(&line.world).filter(|host| host.epoch == line.epoch)
            {
                line.told += 1;
                let _ = self.main.send_to(&packet::line(b'l', line.port), host.control);
            }
        }
        self.count(now);
    }

    fn drop_line(&mut self, at: usize) {
        if let Some(mut line) = self.lines[at].take() {
            let _ = self.poll.registry().deregister(&mut line.socket);
            self.free.push_back(at);
        }
    }

    fn count(&self, now: Clock) {
        self.counts.hosts.store(self.hosts.len() as u64, Relaxed);
        self.counts.lines.store((self.lines.len() - self.free.len()) as u64, Relaxed);
        self.counts.free.store(self.free.len() as u64, Relaxed);
        self.counts.alive.store(now.unix, Relaxed);
    }
}

/// This machine or a private network, as its containers are.
fn near(ip: IpAddr) -> bool {
    matches!(ip, IpAddr::V4(ip) if ip.is_loopback() || ip.is_private())
}

impl Line {
    /// `B`: somebody shows on this port who they are. From then on their packets are carried.
    ///
    /// Whose address changes says it again from the new one, maybe long after the pass has run out. Such a pass counts
    /// for a side that was opened in time and has fallen silent, and opens none: who once saw a pass on its way must not
    /// take the line from somebody who is playing. Nor does it hold the line open, or it could be sent for ever: the
    /// game's packets from the new address do that.
    fn meet(&mut self, pass: &Pass, from: SocketAddr, now: Clock) {
        if pass.world != self.world || pass.epoch != self.epoch {
            return;
        }
        let (side, user) = match pass.role {
            Role::Host => (&mut self.host, &self.host_user),
            Role::Guest => (&mut self.guest, &self.guest_user),
            Role::Stats => return,
        };
        if pass.user != *user {
            return;
        }
        let over = pass.over(now.unix);
        if over && !side.is_some_and(|side| now.at.saturating_duration_since(side.spoke) >= SILENT) {
            return;
        }
        *side = Some(Side { at: from, spoke: now.at });
        if !over && matches!(pass.role, Role::Guest) {
            self.used = now.at;
        }
    }
}

#[cfg(test)]
mod tests;
