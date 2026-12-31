//! Who is in a match and what they may do: `net/p2p/host-session.ts`, with the lock and password of the hub's
//! door (`handlers/tf2-p2p.ts`). The transport hands it each connection's messages and takes what it says to send;
//! it has no socket of its own.
//!
//! - **Seats** are by account. A seat whose connection drops is kept for [`SEAT_GRACE_MS`]; the same account coming
//!   back gets the same player. A second connection of an account takes the seat over.
//! - **Every packet is checked** as the hub checks it: its tag and length, the commands against `net::lobby`, and a
//!   rate per seat and kind. There is no loadout command (the item catalog is not here) and no console: nobody
//!   playing can change the match.
//! - **Kicked** accounts are refused for the rest of the server's life. A **lock** or **password** keeps out accounts
//!   that have not played here.
//!
//! The messages are those of `net/p2p/wire.ts`, a tag and a body, one to a WebSocket message. A snapshot goes
//! without the link's sequence header: the socket is ordered.
//!
//! A client's first message is `{"t":"join","ticket":…,"password"?:…,"spectate"?:…}` as a control message.

use crate::host::{MatchCommand, MatchHost, NAME_MAX_LENGTH, OutgoingPacket, PlayerInfo, RoomSummary, sanitize_name};
use crate::ticket::{Secret, Ticket};
use serde_json::{Value, json};
use source_sim::constants::{TEAM_UNASSIGNED, TICK_INTERVAL};
use source_sim::net::lobby;
use source_sim::net::usercmd_codec::INPUT_MAX_BYTES;
use std::collections::{BTreeMap, HashMap, HashSet};

pub const TAG_INPUT: u8 = 0x01;
pub const TAG_SNAPSHOT: u8 = 0x02;
pub const TAG_EVENTS: u8 = 0x20;
pub const TAG_CONTROL: u8 = 0x21;

pub const SEAT_GRACE_MS: f64 = 30_000.0;
/// Humans in a match, at most (`TF2_LIMITS.P2P_MAX_PLAYERS`).
pub const MAX_HUMANS: usize = 12;
/// The longest message a client may send.
pub const MESSAGE_MAX_BYTES: usize = 4096;
const RATE_WINDOW_MS: f64 = 60_000.0;

/// Per seat, per kind, per minute (`PEER_RATE_LIMITS`).
pub const RATE_LIMITS: [(&str, u32); 6] =
    [("input", 5000), ("chat", 40), ("team", 30), ("class", 60), ("voice", 60), ("extra", 120)];

/// A connection, as the transport numbers them; a number is never used again.
pub type ConnId = u64;

/// What the transport is to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    /// A message; one that is not `reliable` may be dropped when the connection is backed up.
    Send { to: ConnId, data: Vec<u8>, reliable: bool },
    /// Close it, after what was sent before this.
    Close(ConnId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Refused,
    Kicked,
    Full,
    Locked,
    Password,
}

impl Refusal {
    pub fn name(self) -> &'static str {
        match self {
            Refusal::Refused => "refused",
            Refusal::Kicked => "kicked",
            Refusal::Full => "full",
            Refusal::Locked => "locked",
            Refusal::Password => "password",
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DoorStats {
    /// Packets that failed validation.
    pub rejected: u64,
    pub rate_limited: u64,
}

struct Seat {
    player: i32,
    name: String,
    conn: Option<ConnId>,
    dropped_at: f64,
    /// Kind → (count, window start).
    counters: HashMap<&'static str, (u32, f64)>,
}

/// The kicked accounts, the lock and the password.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Bars {
    pub kicked: Vec<String>,
    pub locked: bool,
    pub password: String,
}

/// What the door is set up with.
pub struct DoorOptions {
    pub secret: Secret,
    /// The room's code: a ticket is for one room.
    pub code: String,
    pub name: String,
    pub max_players: usize,
}

pub struct Door {
    pub options: DoorOptions,
    pub stats: DoorStats,
    /// By account.
    seats: BTreeMap<String, Seat>,
    conns: HashMap<ConnId, String>,
    kicked: HashSet<String>,
    seen: HashSet<String>,
    locked: bool,
    password: String,
    next_player: i32,
    teams: HashMap<i32, i32>,
    out: Vec<Out>,
}

/// Control characters stripped, trimmed, 127 UTF-16 units at most.
pub fn clean_chat(raw: &str) -> String {
    let clean: String = raw.chars().filter(|&c| c >= ' ' && c != '\u{7f}').collect();
    let mut units = 0;
    clean
        .trim()
        .chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= lobby::CHAT_MAX_LENGTH
        })
        .collect()
}

/// A comparison whose time does not tell how much of a password was right.
fn same_password(a: &str, b: &str) -> bool {
    a.len() == b.len() && std::hint::black_box(a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y))) == 0
}

fn control(body: &Value) -> Vec<u8> {
    let mut data = vec![TAG_CONTROL];
    data.extend(body.to_string().into_bytes());
    data
}

/// A member's `cmd` as the match takes it, `None` for what the hub's schemas refuse.
fn command(cmd: &Value) -> Option<(&'static str, MatchCommand)> {
    Some(match cmd.get("kind")?.as_str()? {
        "team" => ("team", MatchCommand::Team(lobby::team(cmd)?.into())),
        "class" => ("class", MatchCommand::Class(lobby::class(cmd)?.into())),
        "voice" => {
            let (menu, item) = lobby::voice(cmd)?;
            ("voice", MatchCommand::Voice { menu, item })
        }
        "extra" => ("extra", MatchCommand::Extra(lobby::extra_command(cmd)?)),
        "chat" => {
            let chat = lobby::chat(cmd)?;
            ("chat", MatchCommand::Chat { text: chat.text, team_only: chat.team_only == Some(true) })
        }
        _ => return None,
    })
}

impl Door {
    pub fn new(mut options: DoorOptions) -> Self {
        options.max_players = options.max_players.clamp(2, 24);
        Self {
            options,
            stats: DoorStats::default(),
            seats: BTreeMap::new(),
            conns: HashMap::new(),
            kicked: HashSet::new(),
            seen: HashSet::new(),
            locked: false,
            password: String::new(),
            next_player: 1,
            teams: HashMap::new(),
            out: Vec::new(),
        }
    }

    /// Who is kept out, to be written beside a checkpoint with the seats: a restarted server is no looser.
    pub fn bars(&self) -> Bars {
        Bars { kicked: self.kicked.iter().cloned().collect(), locked: self.locked, password: self.password.clone() }
    }

    pub fn restore_bars(&mut self, bars: Bars) {
        self.kicked.extend(bars.kicked);
        self.locked = bars.locked;
        self.password = bars.password;
    }

    /// The seats, to be written beside a checkpoint: (account, player id, name).
    pub fn seats(&self) -> Vec<(String, i32, String)> {
        self.seats.iter().map(|(user, s)| (user.clone(), s.player, s.name.clone())).collect()
    }

    /// A door for a match restored from a checkpoint (`restoreSeats`): every seat is held for its account, and
    /// released after the grace like one that dropped.
    pub fn restore_seats(&mut self, seats: &[(String, i32, String)], now: f64) {
        for (user, player, name) in seats {
            self.next_player = self.next_player.max(player + 1);
            self.seen.insert(user.clone());
            self.seats.insert(
                user.clone(),
                Seat { player: *player, name: name.clone(), conn: None, dropped_at: now, counters: HashMap::new() },
            );
        }
    }

    pub fn take(&mut self) -> Vec<Out> {
        std::mem::take(&mut self.out)
    }

    /// Whether this connection has joined.
    pub fn joined(&self, conn: ConnId) -> bool {
        self.conns.contains_key(&conn)
    }

    pub fn human_count(&self) -> usize {
        self.seats.len()
    }

    pub fn player_of(&self, user: &str) -> Option<i32> {
        self.seats.get(user).map(|s| s.player)
    }

    /// The operator's lock and password (`tf2:room:admin`); '' clears the password.
    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }

    pub fn set_password(&mut self, password: &str) {
        self.password =
            password.chars().filter(|&c| c >= ' ' && c != '\u{7f}').take(lobby::ROOM_PASSWORD_MAX_LENGTH).collect();
    }

    /// The operator removes a player and refuses its account from now on; by account id, player id or name.
    pub fn kick(&mut self, who: &str, host: &mut dyn MatchHost) -> bool {
        let found = self
            .seats
            .iter()
            .find(|(user, s)| *user == who || s.name == who || s.player.to_string() == who)
            .map(|(user, _)| user.clone());
        let Some(user) = found else { return false };
        self.kicked.insert(user.clone());
        if let Some(conn) = self.seats.get(&user).and_then(|s| s.conn) {
            self.send(conn, control(&json!({ "t": "closed", "reason": "kicked" })));
            self.out.push(Out::Close(conn));
        }
        self.release(&user, host);
        true
    }

    fn send(&mut self, to: ConnId, data: Vec<u8>) {
        self.out.push(Out::Send { to, data, reliable: true });
    }

    fn release(&mut self, user: &str, host: &mut dyn MatchHost) {
        let Some(seat) = self.seats.remove(user) else { return };
        if let Some(conn) = seat.conn {
            self.conns.remove(&conn);
        }
        self.teams.remove(&seat.player);
        host.remove_player(seat.player);
    }

    fn admit(&self, ticket: &Ticket, password: &str) -> Result<(), Refusal> {
        if self.kicked.contains(&ticket.sub) {
            return Err(Refusal::Kicked);
        }
        if !self.seen.contains(&ticket.sub) {
            if self.locked {
                return Err(Refusal::Locked);
            }
            if !self.password.is_empty() && !same_password(password, &self.password) {
                return Err(Refusal::Password);
            }
        }
        if !self.seats.contains_key(&ticket.sub) && self.seats.len() >= self.options.max_players.min(MAX_HUMANS) {
            return Err(Refusal::Full);
        }
        Ok(())
    }

    fn join(&mut self, conn: ConnId, msg: &Value, host: &mut dyn MatchHost, unix: u64) {
        let ticket = msg
            .get("ticket")
            .and_then(Value::as_str)
            .and_then(|t| self.options.secret.verify(t, &self.options.code, unix));
        let password = msg.get("password").and_then(Value::as_str).unwrap_or("");
        let admitted = match ticket {
            Some(ticket) => self.admit(&ticket, password).map(|()| ticket),
            None => Err(Refusal::Refused),
        };
        let ticket = match admitted {
            Ok(ticket) => ticket,
            Err(refusal) => {
                self.send(conn, control(&json!({ "t": "refused", "reason": refusal.name() })));
                self.out.push(Out::Close(conn));
                return;
            }
        };
        self.seen.insert(ticket.sub.clone());
        let player = match self.seats.get_mut(&ticket.sub) {
            Some(seat) => {
                if let Some(old) = seat.conn.replace(conn) {
                    self.conns.remove(&old);
                    self.out.push(Out::Close(old));
                }
                host.resync_player(seat.player);
                seat.player
            }
            None => {
                let player = self.next_player;
                self.next_player += 1;
                let mut name: String = sanitize_name(&ticket.name).chars().take(NAME_MAX_LENGTH).collect();
                if name.is_empty() {
                    name = "Player".into();
                }
                host.add_player(
                    player,
                    PlayerInfo { name: name.clone(), spectate: msg.get("spectate") == Some(&Value::Bool(true)) },
                );
                self.seats.insert(
                    ticket.sub.clone(),
                    Seat { player, name, conn: Some(conn), dropped_at: 0.0, counters: HashMap::new() },
                );
                player
            }
        };
        self.conns.insert(conn, ticket.sub);
        let summary = host.summary();
        let info = json!({
            "code": self.options.code,
            "playerId": player,
            "map": summary.map,
            "mode": summary.mode,
            "name": self.options.name,
            "maxPlayers": self.options.max_players,
            "serverTick": summary.tick,
            "tickInterval": TICK_INTERVAL,
        });
        self.send(conn, control(&json!({ "t": "joined", "info": info })));
    }

    /// One message of a connection. `now` is the transport's monotonic milliseconds, `unix` the wall clock in
    /// seconds (a ticket runs out by it).
    pub fn message(&mut self, conn: ConnId, data: &[u8], host: &mut dyn MatchHost, now: f64, unix: u64) {
        let Some((&tag, body)) = data.split_first().filter(|_| data.len() <= MESSAGE_MAX_BYTES) else {
            self.stats.rejected += 1;
            return;
        };
        let parsed = (tag == TAG_CONTROL).then(|| serde_json::from_slice::<Value>(body).ok()).flatten();
        let kind = parsed.as_ref().and_then(|v| v.get("t")).and_then(Value::as_str);
        let Some(user) = self.conns.get(&conn).cloned() else {
            // Before joining, anything but a join ends the connection.
            match (kind, &parsed) {
                (Some("join"), Some(msg)) => self.join(conn, msg, host, unix),
                _ => {
                    self.stats.rejected += 1;
                    self.out.push(Out::Close(conn));
                }
            }
            return;
        };
        let Some(seat) = self.seats.get(&user) else { return };
        let player = seat.player;
        if tag == TAG_INPUT {
            if body.is_empty() || body.len() > INPUT_MAX_BYTES {
                self.stats.rejected += 1;
            } else if self.allow(&user, "input", now) {
                host.on_input(player, body);
            }
            return;
        }
        match (kind, &parsed) {
            (Some("leave"), _) => {
                self.release(&user, host);
                self.out.push(Out::Close(conn));
            }
            (Some("cmd"), Some(msg)) => {
                let Some((kind, cmd)) = msg.get("cmd").and_then(command) else {
                    self.stats.rejected += 1;
                    return;
                };
                if !self.allow(&user, kind, now) {
                    return;
                }
                if let MatchCommand::Chat { text, team_only } = cmd {
                    let text = clean_chat(&text);
                    if !text.is_empty() {
                        self.chat(player, &user, &text, team_only, now);
                        host.on_command(player, MatchCommand::Chat { text, team_only });
                    }
                    return;
                }
                host.on_command(player, cmd);
            }
            _ => self.stats.rejected += 1,
        }
    }

    fn allow(&mut self, user: &str, kind: &'static str, now: f64) -> bool {
        let Some(&(_, max)) = RATE_LIMITS.iter().find(|(k, _)| *k == kind) else { return false };
        let Some(seat) = self.seats.get_mut(user) else { return false };
        let c = seat.counters.entry(kind).or_insert((0, now));
        if now - c.1 >= RATE_WINDOW_MS {
            *c = (0, now);
        }
        if c.0 >= max {
            self.stats.rate_limited += 1;
            return false;
        }
        c.0 += 1;
        true
    }

    fn chat(&mut self, from: i32, user: &str, text: &str, team_only: bool, now: f64) {
        let team = |player: &i32, teams: &HashMap<i32, i32>| teams.get(player).copied().unwrap_or(TEAM_UNASSIGNED);
        let mine = team(&from, &self.teams);
        let name = self.seats.get(user).map_or_else(String::new, |s| s.name.clone());
        let message = control(&json!({ "t": "chat", "message": {
            "from": from, "name": name, "text": text, "teamOnly": team_only, "team": mine, "at": now.floor(),
        }}));
        let to: Vec<ConnId> = self
            .seats
            .values()
            .filter(|s| !team_only || team(&s.player, &self.teams) == mine)
            .filter_map(|s| s.conn)
            .collect();
        for conn in to {
            self.send(conn, message.clone());
        }
    }

    /// The match's packets for its players.
    pub fn deliver(&mut self, packets: Vec<OutgoingPacket>) {
        for p in packets {
            let Some(to) = self.seats.values().find(|s| s.player == p.to).and_then(|s| s.conn) else { continue };
            let mut data = Vec::with_capacity(p.data.len() + 1);
            data.push(if p.reliable { TAG_EVENTS } else { TAG_SNAPSHOT });
            data.extend(p.data);
            self.out.push(Out::Send { to, data, reliable: p.reliable });
        }
    }

    /// The match's digest, for team chat.
    pub fn on_summary(&mut self, summary: &RoomSummary) {
        self.teams = summary.players.iter().filter(|p| !p.bot).map(|p| (p.id, p.team)).collect();
    }

    /// The connection is gone: its seat is held.
    pub fn disconnected(&mut self, conn: ConnId, now: f64) {
        let Some(user) = self.conns.remove(&conn) else { return };
        if let Some(seat) = self.seats.get_mut(&user).filter(|s| s.conn == Some(conn)) {
            seat.conn = None;
            seat.dropped_at = now;
        }
    }

    /// Releases seats whose grace has run out. Call a few times a second.
    pub fn update(&mut self, host: &mut dyn MatchHost, now: f64) {
        let gone: Vec<String> = self
            .seats
            .iter()
            .filter(|(_, s)| s.conn.is_none() && now - s.dropped_at > SEAT_GRACE_MS)
            .map(|(user, _)| user.clone())
            .collect();
        for user in gone {
            self.release(&user, host);
        }
    }
}
