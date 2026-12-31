//! The room of a match between peers, in the host's page: what the hub's own rooms were for matches that ran there.
//!
//! - A seat is an account's. The hub says who asks, a member never names itself. Somebody who drops out keeps the seat
//!   for thirty seconds, with its player, team, class and score.
//! - What members send is checked as the hub checks it: an input packet for its length, a command for its shape, and
//!   both for how many come in a minute.
//! - The match's packets go to each member's link, chat to those who may hear it, and how everybody is connected to
//!   all.
//! - Whoever is kicked stays out for as long as the room lives. When the host leaves, members are told, and the best
//!   placed one may go on with the match.

use std::collections::{BTreeMap, BTreeSet};

use source_sim::constants::{TEAM_UNASSIGNED, TICK_INTERVAL};
use source_sim::game::v::js;
use source_sim::net::usercmd_codec::INPUT_MAX_BYTES;

use crate::control::{Chat, Command, FromHost, FromMember, HeldSeat, Joined, PeerRow, PlayerInfo, Summary, clean_chat};
use crate::link::{self, Channel, Link, LinkEnd, Stats};
use crate::signal::{JoinRequest, Refusal};
use crate::wire::{TAG_CHECKPOINT, TAG_EVENTS, TAG_INPUT, TAG_SNAPSHOT, tagged};
use crate::words::{Goodbye, MAX_PLAYERS, PEER_MAX_PLAYERS, Path, SEAT_GRACE_MS};

/// How often everybody is told everybody's ping again.
const PEERS_MS: f64 = 2000.0;
const RATE_WINDOW_MS: f64 = 60_000.0;
/// A goodbye has this long to leave before its link closes.
const GOODBYE_MS: f64 = 250.0;

pub type LinkId = u32;

/// What the match is asked for a remote player.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Add(i32, PlayerInfo),
    Remove(i32),
    Input(i32, Vec<u8>),
    Command(i32, Command),
    /// The same seat from the start: a full snapshot, and commands numbered from 1.
    Resync(i32),
}

#[derive(Clone, Debug)]
pub enum Out {
    Send(LinkId, Channel, Vec<u8>),
    /// Close the link's channels.
    Hang(LinkId),
    /// The link is over, and its seat knows.
    Gone(LinkId),
    Match(Ask),
    /// A line for the host's own HUD.
    Chat(Chat),
    /// Somebody came, dropped out or left.
    Seats,
}

/// To whom a packet of the match goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    All,
    Player(i32),
}

/// One packet of the match, in a tick's order.
#[derive(Clone, Debug, PartialEq)]
pub struct Packet {
    pub to: To,
    pub reliable: bool,
    pub data: Vec<u8>,
}

/// For the host's list of players.
#[derive(Clone, Debug, PartialEq)]
pub struct SeatInfo {
    pub player_id: i32,
    pub user_id: String,
    pub name: String,
    pub peer_id: String,
    pub path: Option<Path>,
    /// False while the first connection is being made.
    pub in_match: bool,
    /// Since when the seat is only held.
    pub dropped_at: Option<f64>,
    pub ping_ms: Option<f64>,
    /// The share of their input that is lost.
    pub loss: f64,
    pub can_host: bool,
}

impl SeatInfo {
    /// Whether the match could move there. A checkpoint is too much for the hub's relay.
    pub fn can_take_over(&self) -> bool {
        self.dropped_at.is_none() && self.can_host && matches!(self.path, Some(Path::Direct | Path::Turn))
    }
}

#[derive(Debug)]
struct Seat {
    player_id: i32,
    user_id: String,
    name: String,
    peer_id: String,
    path: Option<Path>,
    in_match: bool,
    dropped_at: Option<f64>,
    can_host: bool,
    spectate: bool,
    link: Option<LinkId>,
    /// For each kind, how many came and since when.
    counts: [(u32, f64); 7],
}

/// What a member may send in a minute, the hub's numbers for the same.
#[derive(Clone, Copy)]
enum Kind {
    Input,
    Chat,
    Team,
    Class,
    Voice,
    Extra,
    Loadout,
}

const RATE_LIMITS: [u32; 7] = [5000, 40, 30, 60, 60, 120, 20];

#[derive(Debug)]
struct Connection {
    link: Link,
    peer_id: String,
    path: Path,
}

#[derive(Clone, Debug, Default)]
pub struct Settings {
    pub code: String,
    pub map: String,
    pub mode: String,
    pub name: String,
    pub max_players: i32,
    pub host_user_id: String,
    pub host_name: String,
    /// The host's own player in the match.
    pub local_player: i32,
    /// What the wall clock is ahead of the clock that `now` is of, for the time a line was said.
    pub wall_ms: f64,
}

#[derive(Debug)]
pub struct Session {
    settings: Settings,
    /// In the order they were taken.
    seats: Vec<Seat>,
    links: BTreeMap<LinkId, Connection>,
    next_link: LinkId,
    kicked: BTreeSet<String>,
    next_player: i32,
    teams: BTreeMap<i32, i32>,
    entities: BTreeMap<i32, i32>,
    last_tick: f64,
    last_tick_at: f64,
    peers_at: f64,
    /// Links that close once their goodbye had time to leave.
    leaving: Vec<(f64, LinkId)>,
    closed: bool,
    /// Messages that were not what a member may send, and those over the limit.
    pub rejected: u32,
    pub limited: u32,
}

impl Session {
    pub fn new(settings: Settings, now: f64) -> Self {
        Self {
            next_player: settings.local_player + 1,
            settings,
            seats: Vec::new(),
            links: BTreeMap::new(),
            next_link: 1,
            kicked: BTreeSet::new(),
            teams: BTreeMap::new(),
            entities: BTreeMap::new(),
            last_tick: 0.0,
            last_tick_at: now,
            peers_at: 0.0,
            leaving: Vec::new(),
            closed: false,
            rejected: 0,
            limited: 0,
        }
    }

    // ── Looking ─────────────────────────────────────────────────────────────────────────────────────────────────────

    fn seat(&self, player: i32) -> Option<&Seat> {
        self.seats.iter().find(|s| s.player_id == player)
    }

    fn seat_mut(&mut self, player: i32) -> Option<&mut Seat> {
        self.seats.iter_mut().find(|s| s.player_id == player)
    }

    fn by_peer(&self, peer_id: &str) -> Option<&Seat> {
        self.seats.iter().find(|s| s.peer_id == peer_id)
    }

    fn players(&self) -> Vec<i32> {
        self.seats.iter().map(|s| s.player_id).collect()
    }

    /// The numbers of a link that is open.
    pub fn stats(&self, link: LinkId) -> Option<&Stats> {
        self.links.get(&link).filter(|c| c.link.is_open()).map(|c| &c.link.stats)
    }

    fn seat_stats(&self, seat: &Seat) -> Option<&Stats> {
        self.stats(seat.link?)
    }

    pub fn seat_list(&self) -> Vec<SeatInfo> {
        let info = |s: &Seat| {
            let stats = self.seat_stats(s);
            SeatInfo {
                player_id: s.player_id,
                user_id: s.user_id.clone(),
                name: s.name.clone(),
                peer_id: s.peer_id.clone(),
                path: s.path,
                in_match: s.in_match,
                dropped_at: s.dropped_at,
                ping_ms: stats.and_then(|s| s.rtt_ms),
                loss: stats.map_or(0.0, |s| s.traffic_loss),
                can_host: s.can_host,
            }
        };
        self.seats.iter().map(info).collect()
    }

    /// The member best placed to take the match over: the one with the shortest round trip.
    pub fn successor(&self) -> Option<SeatInfo> {
        let far = |s: &SeatInfo| s.ping_ms.unwrap_or(f64::INFINITY);
        let able = self.seat_list().into_iter().filter(|s| s.in_match && s.can_take_over());
        able.reduce(|best, s| if far(&s) < far(&best) { s } else { best })
    }

    /// The match's tick now, as far as the last frame tells.
    pub fn tick_now(&self, now: f64) -> f64 {
        self.last_tick + js::max(0.0, ((now - self.last_tick_at) / (TICK_INTERVAL * 1000.0)).floor())
    }

    pub fn peer_rows(&self) -> Vec<PeerRow> {
        let host = self.entities.get(&self.settings.local_player);
        let mut rows: Vec<PeerRow> = host
            .map(|&entity| PeerRow { entity, path: Path::Host, ping_ms: Some(0.0), loss: Some(0.0) })
            .into_iter()
            .collect();
        for s in &self.seats {
            let (Some(&entity), Some(path)) = (self.entities.get(&s.player_id), s.path) else { continue };
            let stats = self.seat_stats(s);
            rows.push(PeerRow {
                entity,
                path,
                ping_ms: stats.and_then(|s| s.rtt_ms).map(js::round),
                loss: stats.map(|s| js::round(s.traffic_loss * 1000.0) / 1000.0),
            });
        }
        rows
    }

    // ── Links ───────────────────────────────────────────────────────────────────────────────────────────────────────

    /// A link for a member whose channels are being opened. The seat gets it when they are.
    pub fn connect(&mut self, peer_id: &str, path: Path, now: f64) -> LinkId {
        let id = self.next_link;
        self.next_link = self.next_link.wrapping_add(1);
        let link = Link::new(path != Path::Relayed, now);
        self.links.insert(id, Connection { link, peer_id: peer_id.to_owned(), path });
        id
    }

    /// Runs one thing on a link and deals with all it has to say.
    fn on(&mut self, id: LinkId, now: f64, out: &mut Vec<Out>, run: impl FnOnce(&mut Link, &mut Vec<link::Out>)) {
        let Some(connection) = self.links.get_mut(&id) else { return };
        let mut said = Vec::new();
        run(&mut connection.link, &mut said);
        self.hear(id, said, now, out);
    }

    fn hear(&mut self, id: LinkId, said: Vec<link::Out>, now: f64, out: &mut Vec<Out>) {
        let Some((peer_id, path)) = self.links.get(&id).map(|c| (c.peer_id.clone(), c.path)) else { return };
        for one in said {
            match one {
                link::Out::Send(channel, data) => out.push(Out::Send(id, channel, data)),
                link::Out::Open => {
                    self.attach(id, &peer_id, path, now, out);
                    self.on(id, now, out, |link, said| link.update(now, said));
                }
                link::Out::Unreliable(message) => self.on_unreliable(&peer_id, &message, now, out),
                link::Out::Reliable(message) => self.on_reliable(&peer_id, &message, now, out),
                link::Out::Clock(_) => {}
                link::Out::End(_) => {
                    out.push(Out::Hang(id));
                    self.links.remove(&id);
                    self.on_link_ended(&peer_id, now, out);
                    out.push(Out::Gone(id));
                }
            }
        }
    }

    pub fn channel_opened(&mut self, id: LinkId, channel: Channel, now: f64, out: &mut Vec<Out>) {
        self.on(id, now, out, |link, said| link.channel_opened(channel, now, said));
    }

    pub fn channel_closed(&mut self, id: LinkId, now: f64, out: &mut Vec<Out>) {
        self.on(id, now, out, Link::channel_closed);
    }

    pub fn received(&mut self, id: LinkId, channel: Channel, data: &[u8], now: f64, out: &mut Vec<Out>) {
        let tick = self.tick_now(now);
        self.on(id, now, out, |link, said| link.received(channel, data, now, tick, said));
    }

    pub fn buffered(&mut self, id: LinkId, channel: Channel, bytes: usize) {
        if let Some(c) = self.links.get_mut(&id) {
            c.link.buffered(channel, bytes);
        }
    }

    pub fn drained(&mut self, id: LinkId, now: f64, out: &mut Vec<Out>) {
        self.on(id, now, out, Link::drained);
    }

    pub fn close_link(&mut self, id: LinkId, now: f64, out: &mut Vec<Out>) {
        self.on(id, now, out, |link, said| link.close(LinkEnd::Local, said));
    }

    fn tell(&mut self, player: i32, message: &[u8], now: f64, out: &mut Vec<Out>) {
        if let Some(id) = self.seat(player).and_then(|s| s.link) {
            self.on(id, now, out, |link, said| {
                link.send_reliable(message, said);
            });
        }
    }

    // ── Joining ─────────────────────────────────────────────────────────────────────────────────────────────────────

    /// Somebody the hub vouches for asks to join.
    pub fn admit(&mut self, ask: &JoinRequest, now: f64, out: &mut Vec<Out>) -> Result<i32, Refusal> {
        if !self.closed && self.kicked.contains(&ask.user_id) {
            return Err(Refusal::Kicked);
        }
        if self.closed || ask.user_id == self.settings.host_user_id {
            return Err(Refusal::Refused);
        }
        if let Some(player) = self.seats.iter().find(|s| s.user_id == ask.user_id).map(|s| s.player_id) {
            // The same account again: back after a drop, or in a second tab, which takes the seat over.
            if let Some(old) = self.seat_mut(player).and_then(|s| s.link.take()) {
                self.close_link(old, now, out);
            }
            if let Some(seat) = self.seat_mut(player) {
                seat.peer_id.clone_from(&ask.peer_id);
                if !ask.name.is_empty() {
                    seat.name.clone_from(&ask.name);
                }
                seat.path = None;
                seat.can_host = ask.can_host;
            }
            out.push(Out::Seats);
            return Ok(player);
        }
        let most = PEER_MAX_PLAYERS.min(usize::try_from(self.settings.max_players).unwrap_or(0));
        if 1 + self.seats.len() >= most {
            return Err(Refusal::Full);
        }
        let player_id = self.next_player;
        self.next_player += 1;
        self.seats.push(Seat {
            player_id,
            user_id: ask.user_id.clone(),
            name: ask.name.clone(),
            peer_id: ask.peer_id.clone(),
            path: None,
            in_match: false,
            // A seat that never connects is let go like one that dropped.
            dropped_at: Some(now),
            can_host: ask.can_host,
            spectate: ask.spectate,
            link: None,
            counts: [(0, f64::NEG_INFINITY); 7],
        });
        out.push(Out::Seats);
        Ok(player_id)
    }

    /// A match that starts from a checkpoint holds the seats of all who were in it, but the host's own. Their accounts
    /// get them back, and one that nobody asks for in time is let go.
    pub fn restore(&mut self, held: &[HeldSeat], now: f64, out: &mut Vec<Out>) {
        for seat in held.iter().filter(|s| s.is_sound()).take(MAX_PLAYERS) {
            let Some(user) = seat.user_id.as_ref().filter(|id| !id.is_empty()) else { continue };
            if seat.player_id == self.settings.local_player || *user == self.settings.host_user_id {
                continue;
            }
            let restored = Seat {
                player_id: seat.player_id,
                user_id: user.clone(),
                name: seat.name.clone(),
                peer_id: String::new(),
                path: None,
                in_match: true,
                dropped_at: Some(now),
                can_host: true,
                spectate: false,
                link: None,
                counts: [(0, f64::NEG_INFINITY); 7],
            };
            // No two have one seat, and nobody has two: the later one counts.
            if self.seats.iter().any(|s| s.player_id == seat.player_id && s.user_id != *user) {
                continue;
            }
            match self.seats.iter().position(|s| s.user_id == *user) {
                Some(at) => self.seats[at] = restored,
                None => self.seats.push(restored),
            }
            self.next_player = self.next_player.max(seat.player_id + 1);
        }
        out.push(Out::Seats);
    }

    /// The member's link is open: it plays from here on.
    fn attach(&mut self, id: LinkId, peer_id: &str, path: Path, now: f64, out: &mut Vec<Out>) {
        let Some(player) = self.by_peer(peer_id).filter(|_| !self.closed).map(|s| s.player_id) else {
            self.close_link(id, now, out);
            return;
        };
        let Some(seat) = self.seat_mut(player) else { return };
        if let Some(old) = seat.link.replace(id).filter(|old| *old != id) {
            self.close_link(old, now, out);
        }
        let Some(seat) = self.seat_mut(player) else { return };
        seat.path = Some(path);
        seat.dropped_at = None;
        if seat.in_match {
            out.push(Out::Match(Ask::Resync(player)));
        } else {
            seat.in_match = true;
            let info =
                PlayerInfo { name: seat.name.clone(), user_id: Some(seat.user_id.clone()), spectate: seat.spectate };
            out.push(Out::Match(Ask::Add(player, info)));
        }
        let s = &self.settings;
        let info = Joined {
            code: s.code.clone(),
            player_id: player,
            map: s.map.clone(),
            mode: s.mode.clone(),
            name: s.name.clone(),
            max_players: s.max_players,
            server_tick: self.tick_now(now),
            tick_interval: TICK_INTERVAL,
        };
        self.tell(player, &FromHost::Joined(info).write(), now, out);
        self.tell_peers(now, out);
        out.push(Out::Seats);
    }

    /// The hub lost a member. One that plays through the hub is gone with it.
    pub fn hub_lost(&mut self, peer_id: &str, now: f64, out: &mut Vec<Out>) {
        let relayed = self.by_peer(peer_id).filter(|s| s.path == Some(Path::Relayed));
        if let Some(id) = relayed.and_then(|s| s.link) {
            self.on(id, now, out, Link::channel_closed);
        }
    }

    /// Takes a member out and keeps the account out. The member's id at the hub.
    pub fn kick(&mut self, player: i32, now: f64, out: &mut Vec<Out>) -> Option<String> {
        let seat = self.seat(player)?;
        let (user, peer_id) = (seat.user_id.clone(), seat.peer_id.clone());
        self.kicked.insert(user);
        self.tell(player, &FromHost::Closed(Goodbye::Kicked).write(), now, out);
        self.release(player, now, out);
        Some(peer_id)
    }

    // ── From members ────────────────────────────────────────────────────────────────────────────────────────────────

    fn allow(&mut self, player: i32, kind: Kind, now: f64) -> bool {
        let most = RATE_LIMITS[kind as usize];
        let Some(seat) = self.seat_mut(player) else { return false };
        let (count, since) = &mut seat.counts[kind as usize];
        if now - *since >= RATE_WINDOW_MS {
            (*count, *since) = (0, now);
        }
        if *count >= most {
            self.limited += 1;
            return false;
        }
        *count += 1;
        true
    }

    /// The player of a member that is in the match.
    fn playing(&self, peer_id: &str) -> Option<i32> {
        self.by_peer(peer_id).filter(|s| s.in_match && s.link.is_some()).map(|s| s.player_id)
    }

    fn on_unreliable(&mut self, peer_id: &str, message: &[u8], now: f64, out: &mut Vec<Out>) {
        let Some(player) = self.playing(peer_id) else { return };
        match message.split_first() {
            Some((&TAG_INPUT, packet)) if (1..=INPUT_MAX_BYTES).contains(&packet.len()) => {
                // Over the limit nothing is said back: an answer would double a flood.
                if self.allow(player, Kind::Input, now) {
                    out.push(Out::Match(Ask::Input(player, packet.to_vec())));
                }
            }
            _ => self.rejected += 1,
        }
    }

    fn on_reliable(&mut self, peer_id: &str, message: &[u8], now: f64, out: &mut Vec<Out>) {
        let Some(player) = self.playing(peer_id) else { return };
        let command = match FromMember::read(message) {
            None => {
                self.rejected += 1;
                return;
            }
            Some(FromMember::Leave) => return self.release(player, now, out),
            Some(FromMember::Command(command)) => command,
        };
        let kind = match command {
            Command::Team(_) => Kind::Team,
            Command::Class(_) => Kind::Class,
            Command::Chat { .. } => Kind::Chat,
            Command::Voice { .. } => Kind::Voice,
            Command::Extra(_) => Kind::Extra,
            Command::Loadout { .. } => Kind::Loadout,
        };
        if !self.allow(player, kind, now) {
            return;
        }
        if let Command::Chat { text, team_only } = &command {
            let name = self.seat(player).map(|s| s.name.clone()).unwrap_or_default();
            self.say(player, &name, text, *team_only, now, out);
        } else {
            out.push(Out::Match(Ask::Command(player, command)));
        }
    }

    // ── Chat ────────────────────────────────────────────────────────────────────────────────────────────────────────

    /// One line, to all who may hear it and to the match.
    fn say(&mut self, from: i32, name: &str, raw: &str, team_only: bool, now: f64, out: &mut Vec<Out>) {
        let text = clean_chat(raw);
        if text.is_empty() {
            return;
        }
        let team = self.team(from);
        let line = Chat {
            from: f64::from(from),
            name: name.to_owned(),
            text: text.clone(),
            team_only,
            team,
            at: (now + self.settings.wall_ms).floor(),
        };
        self.pass_on(&line, |on| !team_only || on == team, now, out);
        out.push(Out::Match(Ask::Command(from, Command::Chat { text, team_only })));
    }

    fn team(&self, player: i32) -> i32 {
        self.teams.get(&player).copied().unwrap_or(TEAM_UNASSIGNED)
    }

    fn pass_on(&mut self, line: &Chat, hears: impl Fn(i32) -> bool, now: f64, out: &mut Vec<Out>) {
        if hears(self.team(self.settings.local_player)) {
            out.push(Out::Chat(line.clone()));
        }
        let message = FromHost::Chat(line.clone()).write();
        for player in self.players() {
            if hears(self.team(player)) {
                self.tell(player, &message, now, out);
            }
        }
    }

    /// The host's own line.
    pub fn host_chat(&mut self, text: &str, team_only: bool, now: f64, out: &mut Vec<Out>) {
        let (id, name) = (self.settings.local_player, self.settings.host_name.clone());
        self.say(id, &name, text, team_only, now, out);
    }

    /// A line of the server's own, which nobody said.
    pub fn server_say(&mut self, text: &str, now: f64, out: &mut Vec<Out>) {
        let text = clean_chat(text);
        if text.is_empty() {
            return;
        }
        let at = (now + self.settings.wall_ms).floor();
        let line = Chat { from: 0.0, name: "Console".into(), text, team_only: false, team: TEAM_UNASSIGNED, at };
        self.pass_on(&line, |_| true, now, out);
    }

    // ── From the match ──────────────────────────────────────────────────────────────────────────────────────────────

    /// Whoever joins from now on loads another map.
    pub fn set_map(&mut self, map: &str, mode: &str) {
        self.settings.map = map.to_owned();
        self.settings.mode = mode.to_owned();
    }

    /// One tick's packets for the members.
    pub fn deliver(&mut self, tick: f64, packets: &[Packet], now: f64, out: &mut Vec<Out>) {
        self.last_tick = tick;
        self.last_tick_at = now;
        for packet in packets {
            let message = if packet.reliable { tagged(TAG_EVENTS, &packet.data) } else { packet.data.clone() };
            let players = match packet.to {
                To::All => self.players(),
                To::Player(player) => vec![player],
            };
            for player in players {
                let Some(id) = self.seat(player).and_then(|s| s.link) else { continue };
                self.on(id, now, out, |link, said| {
                    if packet.reliable {
                        // The stream cannot go on with a hole in it.
                        if !link.send_reliable(&message, said) {
                            link.close(LinkEnd::Congested, said);
                        }
                    } else {
                        link.send_sequenced(TAG_SNAPSHOT, &message, now, said);
                    }
                });
            }
        }
    }

    /// A packed checkpoint for the successor. False when it did not go.
    pub fn send_checkpoint(&mut self, player: i32, packed: &[u8], now: f64, out: &mut Vec<Out>) -> bool {
        let Some(id) = self.seat(player).and_then(|s| s.link) else { return false };
        let mut sent = false;
        self.on(id, now, out, |link, said| {
            sent = link.is_open() && link.send_reliable(&tagged(TAG_CHECKPOINT, packed), said);
        });
        sent
    }

    /// The match's digest: teams for the chat, entities for the scoreboard.
    pub fn on_summary(&mut self, summary: &Summary, now: f64, out: &mut Vec<Out>) {
        let people = || summary.players.iter().filter(|p| !p.bot);
        self.teams = people().map(|p| (p.id, p.team)).collect();
        let entities: BTreeMap<i32, i32> = people().filter_map(|p| Some((p.id, p.entity?))).collect();
        if entities != self.entities {
            self.entities = entities;
            self.tell_peers(now, out);
        }
    }

    fn tell_peers(&mut self, now: f64, out: &mut Vec<Out>) {
        let message = FromHost::Peers(self.peer_rows()).write();
        for player in self.players() {
            self.tell(player, &message, now, out);
        }
    }

    // ── Time ────────────────────────────────────────────────────────────────────────────────────────────────────────

    /// Looks after the links and the held seats. Some times a second.
    pub fn update(&mut self, now: f64, out: &mut Vec<Out>) {
        for player in self.players() {
            if let Some(id) = self.seat(player).and_then(|s| s.link) {
                self.on(id, now, out, |link, said| link.update(now, said));
            }
            let held = self.seat(player).filter(|s| s.link.is_none()).and_then(|s| s.dropped_at);
            if held.is_some_and(|since| now - since > SEAT_GRACE_MS) {
                self.release(player, now, out);
            }
        }
        if now - self.peers_at >= PEERS_MS {
            self.peers_at = now;
            self.tell_peers(now, out);
        }
    }

    /// When the next link has to be closed.
    pub fn wake_at(&self) -> Option<f64> {
        self.leaving.iter().map(|(at, _)| *at).min_by(f64::total_cmp)
    }

    pub fn wake(&mut self, now: f64, out: &mut Vec<Out>) {
        let (due, later): (Vec<_>, Vec<_>) = self.leaving.drain(..).partition(|(at, _)| *at <= now);
        self.leaving = later;
        for (_, id) in due {
            self.close_link(id, now, out);
        }
    }

    /// The seat is held from now on.
    fn on_link_ended(&mut self, peer_id: &str, now: f64, out: &mut Vec<Out>) {
        let link = self.by_peer(peer_id).and_then(|s| s.link);
        // It has no link any more, or another one that is open.
        let Some(player) = link.filter(|id| self.stats(*id).is_none()).and(self.by_peer(peer_id)).map(|s| s.player_id)
        else {
            return;
        };
        if let Some(seat) = self.seat_mut(player) {
            seat.link = None;
            seat.path = None;
            seat.dropped_at = Some(now);
        }
        self.tell_peers(now, out);
        out.push(Out::Seats);
    }

    fn release(&mut self, player: i32, now: f64, out: &mut Vec<Out>) {
        let Some(at) = self.seats.iter().position(|s| s.player_id == player) else { return };
        let seat = self.seats.remove(at);
        if let Some(id) = seat.link {
            self.close_link(id, now, out);
        }
        if seat.in_match {
            out.push(Out::Match(Ask::Remove(player)));
        }
        self.entities.remove(&player);
        self.tell_peers(now, out);
        out.push(Out::Seats);
    }

    /// The host leaves: the match is over, or it moves to the successor and members wait to be let in there.
    pub fn close(&mut self, why: Goodbye, now: f64, out: &mut Vec<Out>) {
        if self.closed {
            return;
        }
        self.closed = true;
        let message = FromHost::Closed(why).write();
        for player in self.players() {
            self.tell(player, &message, now, out);
            if let Some(id) = self.seat(player).and_then(|s| s.link) {
                self.leaving.push((now + GOODBYE_MS, id));
            }
        }
        self.seats.clear();
    }
}
