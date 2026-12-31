//! The dedicated server's loop: WebSocket connections, the door, the clock and the match, on one thread. It speaks
//! plain `ws://`; put it behind a proxy that ends TLS. Operator lines come over a channel (the binary reads them
//! from standard input): nobody can administer it over the network.

use crate::door::{Bars, ConnId, Door, MESSAGE_MAX_BYTES, Out};
use crate::host::{MatchHost, Tf2MatchHost};
use crate::level::Level;
use crate::runner::MatchRunner;
use source_sim::game::checkpoint::CheckpointError;
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tungstenite::handshake::MidHandshake;
use tungstenite::handshake::server::{NoCallback, ServerHandshake};
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Error, HandshakeError, Message, WebSocket};

/// Connections at once, joined or not.
const MAX_CONNECTIONS: usize = 64;
/// To get through the handshake and join.
const JOIN_TIME_MS: f64 = 10_000.0;
/// What may wait to be written to one connection before it is dropped.
const WRITE_BUFFER_MAX: usize = 4 << 20;
/// Messages taken from one connection in one turn of the loop.
const READS_PER_TURN: usize = 64;
const SUMMARY_INTERVAL_MS: f64 = 1000.0;

// A handshake lasts a moment and there are 64 connections at most.
#[allow(clippy::large_enum_variant)]
enum Socket {
    Handshake(Option<MidHandshake<ServerHandshake<TcpStream, NoCallback>>>),
    Open(Box<WebSocket<TcpStream>>),
}

struct Conn {
    socket: Socket,
    since: f64,
    /// The last flush would have blocked: snapshots are dropped.
    backed_up: bool,
    closing: bool,
}

/// A saved match: the door's seats and bars, and the host's checkpoint.
pub type Save = (Vec<(String, i32, String)>, Bars, Vec<u8>);

/// Loads a map for `map <name>`: the level and its mode.
pub type LoadLevel = Box<dyn Fn(&str) -> Result<(Level, String), String>>;

pub struct Server {
    listener: TcpListener,
    pub door: Door,
    pub host: Tf2MatchHost,
    runner: MatchRunner,
    conns: BTreeMap<ConnId, Conn>,
    next_conn: ConnId,
    start: Instant,
    summarised: f64,
    operator: Receiver<String>,
    load_level: Option<LoadLevel>,
    stopped: bool,
}

fn config() -> WebSocketConfig {
    WebSocketConfig::default()
        .max_message_size(Some(MESSAGE_MAX_BYTES))
        .max_frame_size(Some(MESSAGE_MAX_BYTES))
        .write_buffer_size(0)
        .max_write_buffer_size(WRITE_BUFFER_MAX)
}

fn would_block(e: &Error) -> bool {
    matches!(e, Error::Io(e) if e.kind() == ErrorKind::WouldBlock)
}

impl Server {
    pub fn new(
        listener: TcpListener,
        door: Door,
        host: Tf2MatchHost,
        operator: Receiver<String>,
        load_level: Option<LoadLevel>,
    ) -> std::io::Result<Self> {
        listener.set_nonblocking(true)?;
        Ok(Self {
            listener,
            door,
            host,
            runner: MatchRunner::default(),
            conns: BTreeMap::new(),
            next_conn: 1,
            start: Instant::now(),
            summarised: f64::NEG_INFINITY,
            operator,
            load_level,
            stopped: false,
        })
    }

    /// The match, its seats and who is kept out as bytes (the password in clear: keep the file private); [`Server::read_save`] reads them back.
    pub fn save(&self) -> Result<Vec<u8>, CheckpointError> {
        Ok(postcard::to_stdvec(&(self.door.seats(), self.door.bars(), self.host.checkpoint()?))?)
    }

    /// (seats, bars, the host's checkpoint) of a saved match.
    pub fn read_save(bytes: &[u8]) -> Result<Save, CheckpointError> {
        Ok(postcard::from_bytes(bytes)?)
    }

    fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64() * 1000.0
    }

    /// Runs until the operator says `quit`.
    pub fn run(&mut self) {
        while !self.stopped {
            self.turn();
            let wait = self.runner.wait(self.now()).clamp(0.5, 2.0);
            std::thread::sleep(Duration::from_secs_f64(wait / 1000.0));
        }
    }

    /// One turn: what came in, the ticks that are due, what goes out.
    pub fn turn(&mut self) {
        let now = self.now();
        while let Ok(line) = self.operator.try_recv() {
            let said = self.command(&line);
            println!("{said}");
        }
        self.accept(now);
        self.read(now);
        let door = &mut self.door;
        self.runner.pump(now, &mut self.host, |_, packets| door.deliver(packets));
        if now - self.summarised >= SUMMARY_INTERVAL_MS {
            self.summarised = now;
            self.door.on_summary(&self.host.summary());
        }
        self.door.update(&mut self.host, now);
        self.write(now);
    }

    /// An operator's line: `lock`, `unlock`, `password [word]`, `kick <who>`, `map <name>`, `save <file>`, `status`, `quit`.
    pub fn command(&mut self, line: &str) -> String {
        let (verb, rest) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
        let rest = rest.trim();
        match verb {
            "lock" | "unlock" => {
                self.door.set_locked(verb == "lock");
                format!("{verb}ed")
            }
            "password" => {
                self.door.set_password(rest);
                if rest.is_empty() { "password cleared".into() } else { "password set".into() }
            }
            "kick" => {
                if self.door.kick(rest, &mut self.host) {
                    "kicked".into()
                } else {
                    format!("no player \"{rest}\"")
                }
            }
            "map" => match self.load_level.as_ref().map(|load| load(rest)) {
                Some(Ok((level, mode))) => {
                    self.host.change_level(rest, &mode, level);
                    format!("changed level to {rest}")
                }
                Some(Err(e)) => format!("map: {e}"),
                None => "map: this server has one map".into(),
            },
            "save" => match self.save().map(|bytes| std::fs::write(rest, bytes)) {
                Ok(Ok(())) => format!("saved to {rest}"),
                Ok(Err(e)) => format!("save: {e}"),
                Err(e) => format!("save: {e}"),
            },
            "status" => serde_json::to_string(&self.host.summary()).unwrap_or_default(),
            "quit" => {
                self.stopped = true;
                "stopping".into()
            }
            _ => "commands: lock, unlock, password [word], kick <who>, map <name>, save <file>, status, quit".into(),
        }
    }

    fn accept(&mut self, now: f64) {
        while let Ok((stream, _)) = self.listener.accept() {
            if self.conns.len() >= MAX_CONNECTIONS
                || stream.set_nonblocking(true).is_err()
                || stream.set_nodelay(true).is_err()
            {
                continue;
            }
            let socket = match tungstenite::accept_with_config(stream, Some(config())) {
                Ok(ws) => Socket::Open(Box::new(ws)),
                Err(HandshakeError::Interrupted(mid)) => Socket::Handshake(Some(mid)),
                Err(HandshakeError::Failure(_)) => continue,
            };
            self.conns.insert(self.next_conn, Conn { socket, since: now, backed_up: false, closing: false });
            self.next_conn += 1;
        }
    }

    fn read(&mut self, now: f64) {
        let unix = SystemTime::now().duration_since(UNIX_EPOCH).map_or(u64::MAX, |d| d.as_secs());
        let ids: Vec<ConnId> = self.conns.keys().copied().collect();
        for id in ids {
            let Some(conn) = self.conns.get_mut(&id) else { continue };
            let mut gone = !self.door.joined(id) && now - conn.since > JOIN_TIME_MS;
            if let Socket::Handshake(mid) = &mut conn.socket {
                match mid.take().map(MidHandshake::handshake) {
                    Some(Ok(ws)) => conn.socket = Socket::Open(Box::new(ws)),
                    Some(Err(HandshakeError::Interrupted(again))) => *mid = Some(again),
                    _ => gone = true,
                }
            }
            let mut messages = Vec::new();
            if let Socket::Open(ws) = &mut conn.socket {
                while messages.len() < READS_PER_TURN && !gone {
                    match ws.read() {
                        Ok(Message::Binary(data)) => messages.push(data),
                        Ok(Message::Ping(_) | Message::Pong(_)) => {}
                        Ok(_) => gone = true,
                        Err(e) if would_block(&e) => break,
                        Err(_) => gone = true,
                    }
                }
            }
            for data in messages {
                self.door.message(id, &data, &mut self.host, now, unix);
            }
            if gone {
                self.door.disconnected(id, now);
                self.conns.remove(&id);
            }
        }
    }

    fn write(&mut self, now: f64) {
        for out in self.door.take() {
            match out {
                Out::Send { to, data, reliable } => {
                    let Some(conn) = self.conns.get_mut(&to).filter(|c| !c.closing) else { continue };
                    let Socket::Open(ws) = &mut conn.socket else { continue };
                    if conn.backed_up && !reliable {
                        continue;
                    }
                    match ws.write(Message::Binary(data.into())) {
                        Ok(()) => {}
                        Err(e) if would_block(&e) => conn.backed_up = true,
                        // Congested past the buffer, or gone.
                        Err(_) => conn.closing = true,
                    }
                }
                Out::Close(id) => {
                    if let Some(conn) = self.conns.get_mut(&id) {
                        if let Socket::Open(ws) = &mut conn.socket {
                            let _ = ws.close(None);
                        }
                        conn.closing = true;
                    }
                }
            }
        }
        let mut closed = Vec::new();
        for (&id, conn) in &mut self.conns {
            if let Socket::Open(ws) = &mut conn.socket {
                match ws.flush() {
                    Ok(()) => conn.backed_up = false,
                    Err(e) if would_block(&e) => conn.backed_up = true,
                    Err(_) => conn.closing = true,
                }
            }
            if conn.closing {
                closed.push(id);
            }
        }
        for id in closed {
            self.door.disconnected(id, now);
            self.conns.remove(&id);
        }
    }
}
