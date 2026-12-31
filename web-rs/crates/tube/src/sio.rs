//! Engine.IO 4 and Socket.IO 5 as `socket.io` 4.8 speaks them for the hub: long polling and WebSocket, the upgrade
//! between them, the heartbeat, one namespace (`/`), rooms, and connection state recovery.
//!
//! `Conn` is a transport: a queue of packets that whichever request or socket is reading takes from. `Io` is what
//! `socket.io` keeps, and is part of the hub's one locked state, so that who is in a room and what was sent to it change
//! together.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, PoisonError};

use indexmap::{IndexMap, IndexSet};
use serde::Serialize;
use tokio::sync::Notify;

use crate::js;

/// Packets a client may leave unread. Node holds any number; past this the connection is given up.
const MOST_QUEUED: usize = 10_000;

#[derive(Default)]
struct Queue {
    packets: VecDeque<String>,
    /// No more will be added: the reader takes what is left and closes.
    closing: bool,
    /// Somebody waits for a packet, so a volatile one may go out.
    waiting: bool,
}

/// One Engine.IO session.
pub struct Conn {
    pub id: String,
    queue: Mutex<Queue>,
    pub readable: Notify,
    pub ponged: Notify,
    pub upgraded: AtomicBool,
    /// A Socket.IO CONNECT has been asked for.
    pub connected: AtomicBool,
    /// A long poll is being held.
    pub polling: AtomicBool,
}

impl Conn {
    pub fn new() -> Arc<Conn> {
        Arc::new(Conn {
            id: socket_id(),
            queue: Mutex::default(),
            readable: Notify::new(),
            ponged: Notify::new(),
            upgraded: AtomicBool::new(false),
            connected: AtomicBool::new(false),
            polling: AtomicBool::new(false),
        })
    }

    fn queue(&self) -> std::sync::MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// An Engine.IO packet, its type first.
    pub fn send(&self, packet: String) {
        let mut queue = self.queue();
        if queue.closing {
            return;
        }
        if queue.packets.len() >= MOST_QUEUED {
            queue.packets.clear();
            queue.closing = true;
        } else {
            queue.packets.push_back(packet);
        }
        drop(queue);
        self.readable.notify_waiters();
        self.readable.notify_one();
    }

    /// `volatile.emit`: dropped unless the transport is ready for it now.
    pub fn send_volatile(&self, packet: String) {
        let queue = self.queue();
        let ready = queue.waiting && queue.packets.is_empty();
        drop(queue);
        if ready {
            self.send(packet);
        }
    }

    pub fn close(&self) {
        self.queue().closing = true;
        self.readable.notify_waiters();
        self.readable.notify_one();
    }

    pub fn is_closing(&self) -> bool {
        self.queue().closing
    }

    /// What is queued, and whether that is the last there will be.
    pub fn take(&self) -> (Vec<String>, bool) {
        let mut queue = self.queue();
        (queue.packets.drain(..).collect(), queue.closing)
    }

    pub fn waits(&self, waiting: bool) {
        self.queue().waiting = waiting;
    }
}

/// Twenty characters of base64url, as `base64id` makes them.
pub fn socket_id() -> String {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(js::random::<15>())
}

/// Who a socket is, from its session.
#[derive(Clone, Debug)]
pub struct User {
    pub id: String,
    pub name: String,
    pub avatar: Option<String>,
    pub token: String,
}

pub struct Socket {
    pub id: String,
    pub pid: String,
    pub conn: Arc<Conn>,
    pub user: User,
    pub rooms: IndexSet<String>,
    /// When the session was last looked at, and whether it is being looked at.
    pub checked_at: i64,
    pub checking: bool,
}

/// A socket that dropped, for as long as it may come back.
struct Saved {
    sid: String,
    user_id: String,
    rooms: IndexSet<String>,
    at: i64,
}

/// A broadcast, kept for those who come back.
struct Logged {
    offset: String,
    room: String,
    except: Option<String>,
    /// The JSON array of the event, the offset in it.
    args: String,
    at: i64,
}

#[derive(Default)]
pub struct Io {
    pub sockets: IndexMap<String, Socket>,
    rooms: HashMap<String, IndexSet<String>>,
    by_conn: HashMap<String, String>,
    saved: HashMap<String, Saved>,
    log: VecDeque<Logged>,
    /// `maxDisconnectionDuration`.
    pub keep_ms: i64,
}

pub struct Recovered {
    pub sid: String,
    pub pid: String,
    pub rooms: Vec<String>,
    offset: String,
}

/// `["event",payload]`.
pub fn args<T: Serialize + ?Sized>(event: &str, payload: &T) -> String {
    serde_json::to_string(&(event, payload)).unwrap_or_default()
}

/// `["event"]`.
pub fn bare(event: &str) -> String {
    serde_json::to_string(&[event]).unwrap_or_default()
}

fn event_packet(args: &str) -> String {
    format!("42{args}")
}

impl Io {
    pub fn keeping(keep_ms: i64) -> Io {
        Io { keep_ms, ..Io::default() }
    }

    pub fn socket_of(&self, conn: &str) -> Option<&str> {
        self.by_conn.get(conn).map(String::as_str)
    }

    pub fn add(&mut self, sid: String, pid: String, conn: Arc<Conn>, user: User, now: i64) {
        self.by_conn.insert(conn.id.clone(), sid.clone());
        let socket =
            Socket { id: sid.clone(), pid, conn, user, rooms: IndexSet::new(), checked_at: now, checking: false };
        self.sockets.insert(sid.clone(), socket);
        // Every socket is in the room of its own id.
        self.join(&sid, &sid);
    }

    /// Takes a socket out. A drop the client did not ask for is remembered for recovery.
    pub fn remove(&mut self, sid: &str, recoverable: bool, now: i64) -> Option<Socket> {
        let socket = self.sockets.shift_remove(sid)?;
        self.by_conn.remove(&socket.conn.id);
        for room in &socket.rooms {
            self.drop_member(room, sid);
        }
        if recoverable {
            let saved =
                Saved { sid: socket.id.clone(), user_id: socket.user.id.clone(), rooms: socket.rooms.clone(), at: now };
            self.saved.insert(socket.pid.clone(), saved);
        }
        Some(socket)
    }

    /// `restoreSession`. Only for the member who held it: another's session on the same client is not taken over.
    pub fn recover(&mut self, pid: &str, offset: &str, user_id: &str, now: i64) -> Option<Recovered> {
        let saved = self.saved.get(pid)?;
        if now - saved.at >= self.keep_ms {
            self.saved.remove(pid);
            return None;
        }
        if saved.user_id != user_id || !self.log.iter().any(|logged| logged.offset == offset) {
            return None;
        }
        let saved = self.saved.remove(pid)?;
        Some(Recovered {
            sid: saved.sid,
            pid: pid.to_owned(),
            rooms: saved.rooms.into_iter().collect(),
            offset: offset.to_owned(),
        })
    }

    /// Sends what was said to these rooms since the last the client heard.
    pub fn replay(&self, recovered: &Recovered) {
        let Some(socket) = self.sockets.get(&recovered.sid) else { return };
        for logged in self.log.iter().skip_while(|logged| logged.offset != recovered.offset).skip(1) {
            if socket.rooms.contains(&logged.room) && logged.except.as_deref() != Some(&recovered.sid) {
                socket.conn.send(event_packet(&logged.args));
            }
        }
    }

    pub fn join(&mut self, sid: &str, room: &str) {
        if let Some(socket) = self.sockets.get_mut(sid) {
            socket.rooms.insert(room.to_owned());
            self.rooms.entry(room.to_owned()).or_default().insert(sid.to_owned());
        }
    }

    pub fn leave(&mut self, sid: &str, room: &str) {
        if let Some(socket) = self.sockets.get_mut(sid) {
            socket.rooms.shift_remove(room);
        }
        self.drop_member(room, sid);
    }

    fn drop_member(&mut self, room: &str, sid: &str) {
        if let Some(members) = self.rooms.get_mut(room) {
            members.shift_remove(sid);
            if members.is_empty() {
                self.rooms.remove(room);
            }
        }
    }

    pub fn sockets_leave(&mut self, room: &str) {
        for sid in self.rooms.remove(room).unwrap_or_default() {
            if let Some(socket) = self.sockets.get_mut(&sid) {
                socket.rooms.shift_remove(room);
            }
        }
    }

    pub fn rooms_len(&self) -> usize {
        self.rooms.len()
    }

    /// `socket.emit`. With recovery on, `socket.io` sends it as a broadcast to the socket's own room, so that it has an
    /// offset and is kept for a client that comes back.
    pub fn emit<T: Serialize + ?Sized>(&mut self, sid: &str, event: &str, payload: &T) {
        self.to_room(sid, args(event, payload), None, js::now());
    }

    pub fn emit_bare(&mut self, sid: &str, event: &str) {
        self.to_room(sid, bare(event), None, js::now());
    }

    /// `io.to(room).emit`, and with `except`, `socket.to(room).emit`.
    pub fn to_room(&mut self, room: &str, mut args: String, except: Option<&str>, now: i64) {
        let offset = js::nanoid(16);
        args.pop();
        args.push_str(",\"");
        args.push_str(&offset);
        args.push_str("\"]");
        if let Some(members) = self.rooms.get(room) {
            let packet = event_packet(&args);
            for sid in members.iter().filter(|sid| Some(sid.as_str()) != except) {
                if let Some(socket) = self.sockets.get(sid) {
                    socket.conn.send(packet.clone());
                }
            }
        }
        let except = except.map(str::to_owned);
        self.log.push_back(Logged { offset, room: room.to_owned(), except, args, at: now });
    }

    pub fn emit_room<T: Serialize + ?Sized>(&mut self, room: &str, event: &str, payload: &T) {
        self.to_room(room, args(event, payload), None, js::now());
    }

    pub fn volatile_room<T: Serialize + ?Sized>(&self, room: &str, event: &str, payload: &T) {
        let Some(members) = self.rooms.get(room) else { return };
        let packet = event_packet(&args(event, payload));
        for socket in members.iter().filter_map(|sid| self.sockets.get(sid)) {
            socket.conn.send_volatile(packet.clone());
        }
    }

    pub fn sweep(&mut self, now: i64) {
        while self.log.front().is_some_and(|logged| now - logged.at > self.keep_ms) {
            self.log.pop_front();
        }
        let keep = self.keep_ms;
        self.saved.retain(|_, saved| now - saved.at < keep);
    }
}

/// A Socket.IO packet from a client.
#[derive(Debug, PartialEq)]
pub enum Packet {
    Connect {
        nsp: String,
        auth: Option<serde_json::Value>,
    },
    Disconnect {
        nsp: String,
    },
    Event {
        nsp: String,
        name: String,
        payload: Option<serde_json::Value>,
    },
    /// An ack, which nothing here asks for.
    Ignored,
}

/// The names a client may not send (`socket.io-parser`).
const RESERVED: [&str; 6] =
    ["connect", "connect_error", "disconnect", "disconnecting", "newListener", "removeListener"];

/// What follows the `4` of an Engine.IO message. `None` closes the connection, as a parser error does.
pub fn decode(text: &str) -> Option<Packet> {
    let kind = text.chars().next()?;
    let mut rest = &text[1..];
    let mut nsp = "/".to_owned();
    if rest.starts_with('/') {
        let end = rest.find(',').unwrap_or(rest.len());
        nsp = rest[..end].to_owned();
        rest = rest.get(end + 1..).unwrap_or("");
    }
    let id = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    rest = &rest[id..];
    let data = if rest.is_empty() { None } else { Some(js::parse(rest)?) };
    match kind {
        '0' => match data {
            None => Some(Packet::Connect { nsp, auth: None }),
            Some(auth) if auth.is_object() => Some(Packet::Connect { nsp, auth: Some(auth) }),
            Some(_) => None,
        },
        '1' => data.is_none().then_some(Packet::Disconnect { nsp }),
        '2' => {
            let serde_json::Value::Array(mut list) = data? else { return None };
            if list.is_empty() {
                return None;
            }
            let name = match list.remove(0) {
                serde_json::Value::String(name) => name,
                serde_json::Value::Number(number) => number.to_string(),
                _ => return None,
            };
            if RESERVED.contains(&name.as_str()) {
                return None;
            }
            let payload = (!list.is_empty()).then(|| list.swap_remove(0));
            Some(Packet::Event { nsp, name, payload })
        }
        '3' => data.is_some_and(|data| data.is_array()).then_some(Packet::Ignored),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn packets_are_read() {
        assert_eq!(decode("0"), Some(Packet::Connect { nsp: "/".into(), auth: None }));
        assert_eq!(
            decode(r#"0{"token":"t"}"#),
            Some(Packet::Connect { nsp: "/".into(), auth: Some(json!({"token":"t"})) })
        );
        assert_eq!(
            decode(r#"212["a:b",{"x":1}]"#),
            Some(Packet::Event { nsp: "/".into(), name: "a:b".into(), payload: Some(json!({"x":1})) })
        );
        assert_eq!(
            decode(r#"2/other,["a"]"#),
            Some(Packet::Event { nsp: "/other".into(), name: "a".into(), payload: None })
        );
        assert_eq!(decode(r#"2["disconnect"]"#), None);
        assert_eq!(decode("2{}"), None);
        assert_eq!(decode("5-1[]"), None);
    }

    #[test]
    fn a_dropped_socket_gets_what_it_missed_and_nobody_else_takes_it() {
        let mut io = Io { keep_ms: 1000, ..Io::default() };
        let user = User { id: "u".into(), name: "n".into(), avatar: None, token: "t".into() };
        let conn = Conn::new();
        io.add("s".into(), "p".into(), conn.clone(), user.clone(), 0);
        io.join("s", "R");
        io.to_room("R", args("a", &1), None, 0);
        let (sent, _) = conn.take();
        let offset = sent[0].rsplit('"').nth(1).unwrap().to_owned();
        io.remove("s", true, 0);
        io.to_room("R", args("b", &2), None, 1);
        assert!(io.recover("p", &offset, "somebody else", 2).is_none());
        let recovered = io.recover("p", &offset, "u", 2).unwrap();
        let conn = Conn::new();
        io.add("s".into(), "p".into(), conn.clone(), user, 2);
        io.join("s", "R");
        io.replay(&recovered);
        let (sent, _) = conn.take();
        assert_eq!(sent.len(), 1);
        assert!(sent[0].starts_with(r#"42["b",2,""#), "{}", sent[0]);
    }
}
