//! `server/socket-server/handlers/neon-driftway.ts`: race lobbies that pass on what each racer says of itself.
//! `ndw:abilityUsed` has nothing to port: no racer is ever given a charge, so Node answers it with nothing.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use socketioxide::socket::Sid;

use crate::hub::{Hub, Who};
use crate::limit::Rule;

/// The handler's rows of `SOCKET_RATE_LIMITS`: event, most, window in ms. It asks for this one only.
pub const RULES: &[Rule] = &[("ndw:playerUpdate", 3600, 60_000)];

/// The first part of the names of its events (`family:…`).
pub const FAMILIES: &[&str] = &["ndw"];

const MOST_PLAYERS: usize = 6;
const DRIVING: [&str; 5] = ["x", "speed", "distance", "score", "lane"];
const SCORE: usize = 3;

struct Racer {
    sid: Sid,
    name: String,
    /// `x`, `speed`, `distance`, `score`, `lane`, as last heard.
    at: [Value; 5],
    ready: bool,
    finished: bool,
}

struct Lobby {
    serial: u64,
    host: Sid,
    players: Vec<Racer>,
    status: &'static str,
    level: Value,
}

/// What it keeps in memory.
#[derive(Default)]
pub struct State {
    lobbies: HashMap<String, Lobby>,
}

fn room(id: &str) -> String {
    format!("ndw:{id}")
}

fn broadcast(hub: &Hub, id: &str, lobby: &Lobby) {
    let players: Vec<Value> = lobby
        .players
        .iter()
        .map(|p| json!({ "id": p.sid.to_string(), "name": p.name, "ready": p.ready, "isHost": p.sid == lobby.host }))
        .collect();
    let told = json!({
        "roomId": id, "players": players, "gameStarted": lobby.status == "PLAYING", "levelId": lobby.level,
    });
    hub.to_room(&room(id), "ndw:lobbyState", &told);
}

/// Ends the race once everybody left in it has finished.
fn maybe_end(hub: &Hub, id: &str, lobby: &mut Lobby) {
    if lobby.status != "PLAYING" || lobby.players.is_empty() || !lobby.players.iter().all(|p| p.finished) {
        return;
    }
    lobby.status = "WAITING";
    let score = |p: &Racer| p.at[SCORE].as_f64().unwrap_or_default();
    let mut order: Vec<&Racer> = lobby.players.iter().collect();
    order.sort_by(|a, b| score(b).total_cmp(&score(a)));
    let rankings: Vec<Value> = order
        .iter()
        .enumerate()
        .map(|(i, p)| json!({ "id": p.sid.to_string(), "name": p.name, "score": p.at[SCORE], "rank": i + 1 }))
        .collect();
    hub.to_room(&room(id), "ndw:gameOver", &json!({ "rankings": rankings }));
    for player in &mut lobby.players {
        (player.ready, player.finished) = (false, false);
    }
    broadcast(hub, id, lobby);
}

/// Takes a racer out, telling the rest how when `gone` is set.
fn remove(hub: &Hub, state: &mut State, id: &str, sid: Sid, gone: bool) {
    let Some(lobby) = state.lobbies.get_mut(id) else { return };
    lobby.players.retain(|p| p.sid != sid);
    let Some(first) = lobby.players.first().map(|p| p.sid) else {
        state.lobbies.remove(id);
        return;
    };
    if lobby.host == sid {
        lobby.host = first;
    }
    if gone {
        let told = json!({ "id": sid.to_string(), "reason": "disconnect" });
        hub.to_room(&room(id), "ndw:playerDisconnected", &told);
    }
    broadcast(hub, id, lobby);
    maybe_end(hub, id, lobby);
}

pub async fn event(hub: &Arc<Hub>, who: Who, event: &str, data: Value) {
    if event == "ndw:playerUpdate" && !hub.allowed(&who, event) {
        return;
    }
    let sid = who.sid();
    let id = super::lobby_id(data.get("roomId"));
    let number = |key: &str| data.get(key).filter(|v| v.is_number()).cloned();
    let mut world = hub.world();
    let serial = world.serial();
    let state = &mut world.games.neon_driftway;
    if event == "ndw:joinLobby" {
        let name = super::user_name(data.get("playerName").and_then(Value::as_str));
        let lobby = state.lobbies.entry(id.clone()).or_insert_with(|| Lobby {
            serial,
            host: sid,
            players: Vec::new(),
            status: "WAITING",
            level: json!(1),
        });
        if lobby.players.len() >= MOST_PLAYERS || lobby.status != "WAITING" {
            return;
        }
        let racer = Racer { sid, name, at: std::array::from_fn(|_| json!(0)), ready: false, finished: false };
        match lobby.players.iter_mut().find(|p| p.sid == sid) {
            Some(seated) => *seated = racer,
            None => lobby.players.push(racer),
        }
        who.socket.join(room(&id));
        return broadcast(hub, &id, lobby);
    }
    let Some(lobby) = state.lobbies.get_mut(&id) else { return };
    let playing = lobby.status == "PLAYING";
    let others = |event: &str, told: &Value| {
        for socket in hub.sockets_in(&room(&id)) {
            if socket.id != sid {
                let _ = socket.emit(event, told);
            }
        }
    };
    if event == "ndw:startGame" {
        if lobby.host != sid || lobby.status != "WAITING" {
            return;
        }
        lobby.level = number("levelId").unwrap_or_else(|| json!(1));
        lobby.status = "COUNTDOWN";
        for player in &mut lobby.players {
            // `score`, `speed` and `distance`.
            for i in [SCORE, 1, 2] {
                player.at[i] = json!(0);
            }
            player.finished = false;
        }
        hub.to_room(&room(&id), "ndw:startCountdown", &json!({ "countdownSeconds": 3, "levelId": lobby.level }));
        let (hub, id, serial) = (hub.clone(), id.clone(), lobby.serial);
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(3)).await;
            let mut world = hub.world();
            // The lobby may have emptied, and its id been taken again.
            let Some(lobby) = world.games.neon_driftway.lobbies.get_mut(&id).filter(|l| l.serial == serial) else {
                return;
            };
            if lobby.status != "COUNTDOWN" {
                return;
            }
            lobby.status = "PLAYING";
            hub.to_room(&room(&id), "ndw:gameStarted", &json!({ "levelId": lobby.level }));
            broadcast(&hub, &id, lobby);
        });
        return;
    }
    let Some(player) = lobby.players.iter_mut().find(|p| p.sid == sid) else { return };
    match event {
        "ndw:toggleReady" => {
            player.ready = !player.ready;
            broadcast(hub, &id, lobby);
        }
        "ndw:playerUpdate" if playing => {
            for (kept, key) in player.at.iter_mut().zip(DRIVING) {
                if let Some(given) = number(key) {
                    *kept = given;
                }
            }
            let [x, speed, distance, score, lane] = &player.at;
            let told = json!({
                "id": sid.to_string(), "name": player.name, "x": x, "speed": speed, "distance": distance,
                "score": score, "lane": lane,
            });
            others("ndw:playerUpdate", &told);
        }
        "ndw:scoreUpdate" => {
            if let Some(score) = number("score") {
                player.at[SCORE] = score;
            }
            let told = json!({ "id": sid.to_string(), "score": player.at[SCORE], "name": player.name });
            others("ndw:scoreUpdate", &told);
        }
        "ndw:playerFinished" if playing && !player.finished => {
            player.finished = true;
            if let Some(score) = number("finalScore") {
                player.at[SCORE] = score;
            }
            let told = json!({ "id": sid.to_string(), "reason": "finished" });
            hub.to_room(&room(&id), "ndw:playerDisconnected", &told);
            maybe_end(hub, &id, lobby);
        }
        "ndw:leaveLobby" => {
            who.socket.leave(room(&id));
            remove(hub, state, &id, sid, false);
        }
        _ => {}
    }
}

pub fn disconnect(hub: &Arc<Hub>, who: &Who) {
    let mut world = hub.world();
    let state = &mut world.games.neon_driftway;
    let found = state.lobbies.iter().find(|(_, l)| l.players.iter().any(|p| p.sid == who.sid()));
    let Some(id) = found.map(|(id, _)| id.clone()) else { return };
    remove(hub, state, &id, who.sid(), true);
}
