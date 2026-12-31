//! `server/socket-server/handlers/lights-out.ts`: the race lobby of the Discord Activity. Who a racer is, is what the
//! page says (`discordId`), as in Node.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use socketioxide::socket::Sid;

use crate::hub::{Hub, Who, now};
use crate::limit::Rule;

/// The handler's rows of `SOCKET_RATE_LIMITS`: event, most, window in ms.
pub const RULES: &[Rule] = &[
    ("lights-out:join", 5, 60_000),
    ("lights-out:ready", 30, 60_000),
    ("lights-out:start", 10, 60_000),
    ("lights-out:update", 120, 60_000),
    ("lights-out:leave", 10, 60_000),
    ("lights-out:return", 10, 60_000),
];

/// The first part of the names of its events (`family:…`).
pub const FAMILIES: &[&str] = &["lights-out"];

const KEPT: u64 = 30 * 60 * 1000;
const SWEPT: u64 = 5 * 60 * 1000;
const COUNTDOWN: Duration = Duration::from_secs(3);

struct Racer {
    id: String,
    username: Value,
    avatar: Value,
    socket: Sid,
    ready: bool,
    status: &'static str,
    moves: Value,
    finished: Value,
    joined: u64,
}

struct Lobby {
    phase: &'static str,
    host: String,
    racers: Vec<Racer>,
    seed: Option<i64>,
    round: u64,
    mode: &'static str,
    counting_from: Option<u64>,
    racing_from: Option<u64>,
    /// The countdown in hand.
    timer: u64,
    updated: u64,
}

/// What it keeps in memory.
#[derive(Default)]
pub struct State {
    lobbies: HashMap<String, Lobby>,
    of: HashMap<Sid, String>,
    swept: u64,
}

impl State {
    fn sweep(&mut self) {
        let at = now();
        if at.saturating_sub(self.swept) >= SWEPT {
            self.swept = at;
            self.lobbies.retain(|_, lobby| at.saturating_sub(lobby.updated) <= KEPT);
        }
    }
}

fn room(instance: &str) -> String {
    format!("lights-out:{instance}")
}

fn broadcast(hub: &Hub, instance: &str, lobby: &Lobby) {
    let racers: Vec<Value> = lobby
        .racers
        .iter()
        .map(|p| {
            json!({
                "discordId": p.id, "username": p.username, "avatar": p.avatar, "ready": p.ready, "status": p.status,
                "moves": p.moves, "finishedAt": p.finished,
            })
        })
        .collect();
    let told = json!({
        "phase": lobby.phase, "hostId": lobby.host, "seed": lobby.seed, "roundNumber": lobby.round,
        "raceMode": lobby.mode, "countdownStartedAt": lobby.counting_from, "raceStartedAt": lobby.racing_from,
        "participants": racers,
    });
    hub.to_room(&room(instance), "lights-out:state", &told);
}

/// After somebody has gone: the lobby with them, or a host for it and perhaps the end of the race.
fn settle(hub: &Hub, state: &mut State, instance: &str) {
    let Some(lobby) = state.lobbies.get_mut(instance) else { return };
    let Some(earliest) = lobby.racers.iter().rev().min_by_key(|p| p.joined).map(|p| p.id.clone()) else {
        state.lobbies.remove(instance);
        return;
    };
    if !lobby.racers.iter().any(|p| p.id == lobby.host) {
        lobby.host = earliest;
    }
    complete(lobby);
    lobby.updated = now();
    broadcast(hub, instance, lobby);
}

fn complete(lobby: &mut Lobby) {
    let racing = || lobby.racers.iter().filter(|p| p.status != "idle");
    if lobby.phase == "racing" && racing().next().is_some() && racing().all(|p| p.status != "solving") {
        lobby.phase = "results";
    }
}

/// `${instanceId}:${roundNumber}:${Date.now()}` hashed as the page's numbers are.
fn seed(instance: &str, round: u64) -> i64 {
    let text = format!("{instance}:{round}:{}", now());
    let hash = text.encode_utf16().fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(i32::from(c)));
    i64::from(hash).abs()
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

pub async fn event(hub: &Arc<Hub>, who: Who, event: &str, data: Value) {
    let known = ["join", "ready", "set-mode", "start", "update", "leave", "return"];
    let Some(verb) = event.strip_prefix("lights-out:").filter(|v| known.contains(v)) else { return };
    if !hub.allowed(&who, event) {
        if verb == "join" {
            who.emit("lights-out:error", &json!({ "message": "Rate limit exceeded" }));
        }
        return;
    }
    let text = |key: &str| data.get(key).and_then(Value::as_str).unwrap_or_default();
    let (instance, discord) = (text("instanceId"), text("discordId"));
    let mut world = hub.world();
    let state = &mut world.games.lights_out;
    state.sweep();

    if verb == "join" {
        if instance.is_empty() || discord.is_empty() {
            return;
        }
        let at = now();
        let lobby = state.lobbies.entry(instance.to_owned()).or_insert_with(|| Lobby {
            phase: "waiting",
            host: discord.to_owned(),
            racers: Vec::new(),
            seed: None,
            round: 0,
            mode: "time",
            counting_from: None,
            racing_from: None,
            timer: 0,
            updated: at,
        });
        let given = |key: &str| data.get(key).filter(|v| !v.is_null()).cloned();
        match lobby.racers.iter_mut().find(|p| p.id == discord) {
            Some(racer) => {
                if racer.socket != who.sid() {
                    if let Some(old) = hub.socket(racer.socket) {
                        old.leave(room(instance));
                    }
                    state.of.remove(&racer.socket);
                }
                racer.socket = who.sid();
                if let Some(username) = given("username") {
                    racer.username = username;
                }
                if let Some(avatar) = given("avatar") {
                    racer.avatar = avatar;
                }
            }
            None => lobby.racers.push(Racer {
                id: discord.to_owned(),
                username: given("username").unwrap_or_else(|| json!("Unknown")),
                avatar: given("avatar").unwrap_or(Value::Null),
                socket: who.sid(),
                ready: false,
                status: "idle",
                moves: json!(0),
                finished: Value::Null,
                joined: at,
            }),
        }
        who.socket.join(room(instance));
        state.of.insert(who.sid(), instance.to_owned());
        lobby.updated = at;
        return broadcast(hub, instance, lobby);
    }

    let Some(lobby) = state.lobbies.get_mut(instance) else { return };
    let is_host = lobby.host == discord;
    match verb {
        "ready" => {
            if lobby.phase != "waiting" {
                return;
            }
            let Some(racer) = lobby.racers.iter_mut().find(|p| p.id == discord) else { return };
            racer.ready = data.get("ready").is_some_and(truthy);
        }
        "set-mode" => {
            if lobby.phase != "waiting" || !is_host {
                return;
            }
            lobby.mode = match text("raceMode") {
                "time" => "time",
                "moves" => "moves",
                _ => return,
            };
        }
        "start" => {
            if lobby.phase != "waiting" || !is_host || !lobby.racers.iter().any(|p| p.id == discord && p.ready) {
                return;
            }
            lobby.round += 1;
            lobby.seed = Some(seed(instance, lobby.round));
            lobby.phase = "countdown";
            lobby.counting_from = Some(now());
            lobby.racing_from = None;
            for racer in &mut lobby.racers {
                racer.status = if racer.ready { "solving" } else { "idle" };
                (racer.moves, racer.finished, racer.ready) = (json!(0), Value::Null, false);
            }
        }
        "update" => {
            if lobby.phase != "racing" && lobby.phase != "countdown" {
                return;
            }
            let Some(racer) = lobby.racers.iter_mut().find(|p| p.id == discord && p.status != "idle") else { return };
            match text("status") {
                "solving" => racer.status = "solving",
                "solved" => racer.status = "solved",
                "dnf" => racer.status = "dnf",
                _ => {}
            }
            if let Some(moves) = data.get("moves").filter(|m| m.is_number()) {
                racer.moves = moves.clone();
            }
            if let Some(finished) = data.get("finishedAt").filter(|f| !f.is_null()) {
                racer.finished = finished.clone();
            }
            complete(lobby);
        }
        "leave" => {
            lobby.racers.retain(|p| p.id != discord);
            who.socket.leave(room(instance));
            state.of.remove(&who.sid());
            return settle(hub, state, instance);
        }
        _ => {
            if lobby.phase != "results" || !is_host {
                return;
            }
            lobby.phase = "waiting";
            (lobby.seed, lobby.counting_from, lobby.racing_from) = (None, None, None);
            for racer in &mut lobby.racers {
                (racer.ready, racer.status, racer.moves, racer.finished) = (false, "idle", json!(0), Value::Null);
            }
        }
    }
    lobby.updated = now();
    broadcast(hub, instance, lobby);
    if verb == "start" {
        drop(world);
        count_down(hub, instance.to_owned());
    }
}

/// Racing begins when the countdown ends, if the lobby that began it is still counting.
fn count_down(hub: &Arc<Hub>, instance: String) {
    let timer = {
        let mut world = hub.world();
        let timer = world.serial();
        let Some(lobby) = world.games.lights_out.lobbies.get_mut(&instance) else { return };
        lobby.timer = timer;
        timer
    };
    let hub = hub.clone();
    tokio::spawn(async move {
        tokio::time::sleep(COUNTDOWN).await;
        let mut world = hub.world();
        let Some(lobby) = world.games.lights_out.lobbies.get_mut(&instance) else { return };
        if lobby.timer != timer || lobby.phase != "countdown" {
            return;
        }
        lobby.phase = "racing";
        lobby.racing_from = Some(now());
        lobby.updated = now();
        broadcast(&hub, &instance, lobby);
    });
}

pub fn disconnect(hub: &Arc<Hub>, who: &Who) {
    let mut world = hub.world();
    let state = &mut world.games.lights_out;
    let Some(instance) = state.of.remove(&who.sid()) else { return };
    let Some(lobby) = state.lobbies.get_mut(&instance) else { return };
    lobby.racers.retain(|p| p.socket != who.sid());
    settle(hub, state, &instance);
}
