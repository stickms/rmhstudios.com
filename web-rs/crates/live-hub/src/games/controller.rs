//! `server/socket-server/handlers/controller.ts`: a screen opens a pairing, phones join it by its code, and their
//! buttons reach the screen only.

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Value, json};
use site_api::js;
use socketioxide::socket::Sid;

use crate::hub::{Hub, Who, now};
use crate::limit::Rule;

/// The handler's rows of `SOCKET_RATE_LIMITS`: event, most, window in ms.
pub const RULES: &[Rule] =
    &[("controller:host", 10, 60_000), ("controller:join", 20, 60_000), ("controller:input", 400, 10_000)];

/// The first part of the names of its events (`family:…`).
pub const FAMILIES: &[&str] = &["controller"];

const MOST_PAIRINGS: usize = 5_000;
const KEPT: u64 = 2 * 60 * 60 * 1000;
const SWEPT: u64 = 5 * 60 * 1000;

struct Pairing {
    host: Sid,
    /// Each phone and its slot.
    pads: HashMap<Sid, u8>,
    active: u64,
}

/// What it keeps in memory.
#[derive(Default)]
pub struct State {
    pairings: HashMap<String, Pairing>,
    host_of: HashMap<Sid, String>,
    pad_of: HashMap<Sid, String>,
    swept: u64,
}

impl State {
    fn sweep(&mut self) {
        let at = now();
        if at.saturating_sub(self.swept) >= SWEPT {
            self.swept = at;
            self.pairings.retain(|_, p| at.saturating_sub(p.active) <= KEPT);
        }
    }
}

fn room(code: &str) -> String {
    format!("controller:{code}")
}

fn to_socket(hub: &Hub, sid: Sid, event: &str, data: &Value) {
    if let Some(socket) = hub.socket(sid) {
        let _ = socket.emit(event, data);
    }
}

fn drop_pad(hub: &Hub, state: &mut State, sid: Sid) {
    let Some(code) = state.pad_of.remove(&sid) else { return };
    let Some(pairing) = state.pairings.get_mut(&code) else { return };
    let Some(slot) = pairing.pads.remove(&sid) else { return };
    to_socket(hub, pairing.host, "controller:left", &json!({ "slot": slot }));
}

fn close_host(hub: &Hub, state: &mut State, sid: Sid) {
    let Some(code) = state.host_of.remove(&sid) else { return };
    let Some(pairing) = state.pairings.remove(&code) else { return };
    for pad in pairing.pads.keys() {
        state.pad_of.remove(pad);
    }
    for socket in hub.sockets_in(&room(&code)) {
        // With no argument.
        let _ = socket.emit("controller:closed", &[(); 0]);
        socket.leave(room(&code));
    }
}

pub async fn event(hub: &Arc<Hub>, who: Who, event: &str, data: Value) {
    let sid = who.sid();
    let error = |code: &str| who.emit("controller:error", &json!({ "code": code }));
    match event {
        "controller:host" => {
            if !hub.allowed(&who, event) {
                return;
            }
            let mut world = hub.world();
            let state = &mut world.games.controller;
            state.sweep();
            close_host(hub, state, sid);
            if state.pairings.len() >= MOST_PAIRINGS {
                return error("BUSY");
            }
            let Some(code) = (0..20).map(|_| super::room_code()).find(|c| !state.pairings.contains_key(c)) else {
                return error("BUSY");
            };
            state.pairings.insert(code.clone(), Pairing { host: sid, pads: HashMap::new(), active: now() });
            state.host_of.insert(sid, code.clone());
            who.socket.join(room(&code));
            who.emit("controller:hosted", &json!({ "code": code }));
        }
        "controller:join" => {
            if !hub.allowed(&who, event) {
                return;
            }
            let given = data.get("code").and_then(Value::as_str).unwrap_or_default().to_uppercase();
            let code = js::head(&given, 6);
            let mut world = hub.world();
            let state = &mut world.games.controller;
            state.sweep();
            if !state.pairings.contains_key(code) {
                return error("NOT_FOUND");
            }
            drop_pad(hub, state, sid);
            let Some(pairing) = state.pairings.get_mut(code) else { return };
            let slot = match pairing.pads.get(&sid) {
                Some(&slot) => slot,
                None => {
                    let free = (0..4).find(|slot| !pairing.pads.values().any(|used| used == slot));
                    let Some(slot) = free.filter(|_| pairing.pads.len() < 4) else { return error("FULL") };
                    pairing.pads.insert(sid, slot);
                    slot
                }
            };
            state.pad_of.insert(sid, code.to_owned());
            pairing.active = now();
            who.socket.join(room(code));
            who.emit("controller:joined", &json!({ "slot": slot }));
            to_socket(hub, pairing.host, "controller:connected", &json!({ "slot": slot }));
        }
        "controller:input" => {
            if !hub.allowed(&who, event) {
                return;
            }
            let mut world = hub.world();
            let state = &mut world.games.controller;
            let Some(pairing) = state.pad_of.get(&sid).and_then(|code| state.pairings.get_mut(code)) else { return };
            let Some(&slot) = pairing.pads.get(&sid) else { return };
            let button = data.get("b").and_then(Value::as_str);
            let Some(button) = button.filter(|b| ["up", "down", "left", "right", "a", "b"].contains(b)) else { return };
            let Some(down) = data.get("down").and_then(Value::as_bool) else { return };
            pairing.active = now();
            to_socket(hub, pairing.host, "controller:input", &json!({ "slot": slot, "b": button, "down": down }));
        }
        "controller:leave" => drop_pad(hub, &mut hub.world().games.controller, sid),
        _ => {}
    }
}

pub fn disconnect(hub: &Arc<Hub>, who: &Who) {
    let mut world = hub.world();
    drop_pad(hub, &mut world.games.controller, who.sid());
    close_host(hub, &mut world.games.controller, who.sid());
}
