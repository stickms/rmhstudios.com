//! A room between players' browsers, from this one's side: the hub's events in and out, the paths to the others, and
//! `tf2_net`'s host or member, which decides who comes in, who is sent away and who takes the match over.

use crate::rtc::Rtc;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use tf2_net::control::HeldSeat;
use tf2_net::host::{self, Host, Net};
use tf2_net::hub::Hub;
use tf2_net::join::{self, Joining};
use tf2_net::listen::Beats;
use tf2_net::signal::{Emit, event};

pub const GAME: &str = "csgo";
/// The heartbeat of a room, and how often the match is written down for whoever goes on with it.
pub const BEATS: Beats = Beats { upkeep_ms: 100.0, checkpoint_ms: 2000.0 };

/// What the page hears from the hub.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    Up,
    Lost,
    /// An event, and what came with it as JSON.
    Event(String, String),
}

/// Between the page, which has the connection to the hub, and the game.
#[derive(Default)]
pub struct Wire {
    /// Whether the hub is there now.
    pub up: bool,
    pub heard: VecDeque<Heard>,
    /// For the hub.
    pub asks: Vec<Emit>,
    /// Packets that the hub is to carry to a player with no path of their own, and whether each has to arrive.
    pub relayed: Vec<(Vec<u8>, bool)>,
}

impl Wire {
    /// `kept` while there is a room to hear it.
    pub fn hear(&mut self, what: Heard, kept: bool) {
        match what {
            Heard::Up => self.up = true,
            Heard::Lost => self.up = false,
            Heard::Event(..) => {}
        }
        if kept {
            self.heard.push_back(what);
        }
    }
}

pub enum Role {
    Host(Box<Host>),
    Member(Box<Joining>),
}

pub struct Online {
    pub role: Role,
    pub rtc: Rtc,
    /// This player's account, once the hub has said it: the match written down says whose its seats are.
    pub account: Option<String>,
    wire: Rc<RefCell<Wire>>,
    hub: Hub,
}

/// What a round of listening came to.
pub enum Out {
    Host(Vec<host::Out>),
    Member(Vec<join::Out>),
}

impl Online {
    pub fn new(role: Role, wire: Rc<RefCell<Wire>>) -> Self {
        let mut hub = Hub::default();
        if wire.borrow().up {
            hub.connected(true);
        }
        Self { role, rtc: Rtc::default(), account: None, wire, hub }
    }

    pub fn host(&mut self) -> Option<&mut Host> {
        if let Role::Host(host) = &mut self.role { Some(host) } else { None }
    }
    pub fn member(&mut self) -> Option<&mut Joining> {
        if let Role::Member(member) = &mut self.role { Some(member) } else { None }
    }

    pub fn emit(&mut self, emit: Emit) {
        if let Some(emit) = self.hub.emit(emit) {
            self.wire.borrow_mut().asks.push(emit);
        }
    }

    pub fn carry(&mut self, net: Net) {
        match net {
            Net::Hub(emit) => self.emit(emit),
            // How much waits in the socket only the page's line knows, and drops by.
            Net::Relay { packet, reliable } => {
                if self.hub.may_relay(reliable, 0) {
                    self.wire.borrow_mut().relayed.push((packet, reliable));
                }
            }
            Net::Direct(conn, act) => self.rtc.carry(conn, act),
        }
    }

    /// What the hub and the paths have said, and what is due.
    pub fn listen(&mut self, now: f64) -> Out {
        let (mut host, mut member) = (Vec::new(), Vec::new());
        let mut heard = std::mem::take(&mut self.wire.borrow_mut().heard);
        while let Some(what) = heard.pop_front() {
            match what {
                Heard::Up => {
                    // What waited goes out before anybody asks for a room again.
                    let waited = self.hub.connected(true);
                    self.wire.borrow_mut().asks.extend(waited);
                    match &mut self.role {
                        Role::Host(it) => it.hub_connected(&mut host),
                        Role::Member(it) => it.hub_connected(&mut member),
                    }
                }
                Heard::Lost => self.hub.lost(),
                Heard::Event(name, data) if name == event::RELAY => {
                    let Some(bytes) = kit::bytes_of(&data) else { continue };
                    match &mut self.role {
                        Role::Host(it) => it.on_relay(&bytes, now, &mut host),
                        Role::Member(it) => it.on_relay(&bytes, now, &mut member),
                    }
                }
                Heard::Event(name, data) => {
                    let Ok(data) = serde_json::from_str::<Value>(&data) else { continue };
                    match &mut self.role {
                        Role::Host(it) => it.on_hub(&name, &data, now, &mut host),
                        Role::Member(it) => it.on_hub(&name, &data, now, &mut member),
                    }
                    if name == event::PROMOTED {
                        // What comes after it is for the host that this page becomes.
                        break;
                    }
                }
            }
        }
        self.wire.borrow_mut().heard = heard;
        for (conn, event) in self.rtc.heard() {
            match &mut self.role {
                Role::Host(it) => it.on_event(conn, event, now, &mut host),
                Role::Member(it) => it.on_event(conn, event, now, &mut member),
            }
        }
        match &mut self.role {
            Role::Host(it) => {
                if it.wake_at().is_some_and(|at| at <= now) {
                    it.wake(now, &mut host);
                }
                Out::Host(host)
            }
            Role::Member(it) => {
                if it.wake_at().is_some_and(|at| at <= now) {
                    it.wake(now, &mut member);
                }
                Out::Member(member)
            }
        }
    }

    /// Leaves, with a word to the others. The connections close a moment later by themselves.
    pub fn stop(&mut self, now: f64) {
        let mut nets = Vec::new();
        match &mut self.role {
            Role::Host(it) => {
                let mut out = Vec::new();
                it.stop(now, &mut out);
                nets.extend(out.into_iter().filter_map(|one| match one {
                    host::Out::Net(net) => Some(net),
                    _ => None,
                }));
            }
            Role::Member(it) => {
                let mut out = Vec::new();
                it.stop(now, &mut out);
                nets.extend(out.into_iter().filter_map(|one| match one {
                    join::Out::Net(net) => Some(net),
                    _ => None,
                }));
            }
        }
        nets.into_iter().for_each(|net| self.carry(net));
    }

    /// Whose the seats of the match are, this host's own among them.
    pub fn seats(&mut self, local: i32) -> Vec<HeldSeat> {
        let account = self.account.clone();
        let Some(host) = self.host() else { return Vec::new() };
        let own = HeldSeat { player_id: local, user_id: account, name: host.host_name().unwrap_or("").to_owned() };
        let others = host.seats().into_iter().map(|seat| HeldSeat {
            player_id: seat.player_id,
            user_id: Some(seat.user_id),
            name: seat.name,
        });
        std::iter::once(own).chain(others).collect()
    }
}

/// As every match on the wire begins, and a version that the TypeScript has not: it refuses what it cannot read.
const MAGIC: &[u8] = b"TF2M\xc8";

/// A match written down, with whose its seats are.
pub fn pack(seats: &[HeldSeat], game: &[u8]) -> Vec<u8> {
    let row = |seat: &HeldSeat| serde_json::json!([seat.player_id, seat.user_id, seat.name]);
    let seats = Value::Array(seats.iter().map(row).collect()).to_string();
    [MAGIC, &(seats.len() as u32).to_le_bytes(), seats.as_bytes(), game].concat()
}

/// None for what is not one: it comes from another player.
pub fn unpack(bytes: &[u8]) -> Option<(Vec<HeldSeat>, &[u8])> {
    let (size, rest) = bytes.strip_prefix(MAGIC)?.split_first_chunk::<4>()?;
    let (seats, game) = rest.split_at_checked(u32::from_le_bytes(*size) as usize)?;
    let seats: Vec<(i32, Option<String>, String)> = serde_json::from_slice(seats).ok()?;
    let held = |(player_id, user_id, name)| HeldSeat { player_id, user_id, name };
    Some((seats.into_iter().map(held).collect(), game))
}
