//! `server/socket-server/handlers/velum.ts`: the lobbies of a shared drive. The city needs no syncing, so only who is
//! there and where each car is are passed on. Node holds none of its events to a limit.

use std::sync::Arc;

use serde_json::{Value, json};
use site_api::js;
use socketioxide::socket::Sid;

use crate::hub::{Hub, Who, now};
use crate::limit::Rule;

/// The handler's rows of `SOCKET_RATE_LIMITS`: event, most, window in ms.
pub const RULES: &[Rule] = &[];

/// The first part of the names of its events (`family:…`).
pub const FAMILIES: &[&str] = &["velum"];

const MOST_PLAYERS: usize = 8;
const CHAT_MOST: usize = 300;
const DRIVING: [&str; 5] = ["x", "y", "z", "ry", "speed"];

struct Player {
    sid: Sid,
    name: String,
    ready: bool,
    colour: u8,
    /// `x`, `y`, `z`, `ry`, `speed`, as last heard.
    at: [Value; 5],
    drifting: bool,
}

struct Lobby {
    id: String,
    host: Sid,
    players: Vec<Player>,
    status: &'static str,
}

/// What it keeps in memory: the lobbies, oldest first.
#[derive(Default)]
pub struct State {
    lobbies: Vec<Lobby>,
}

fn room(id: &str) -> String {
    format!("velum:{id}")
}

fn view(lobby: &Lobby) -> Value {
    let players: Vec<Value> = lobby
        .players
        .iter()
        .map(|p| {
            json!({
                "id": p.sid.to_string(), "name": p.name, "ready": p.ready, "isHost": p.sid == lobby.host,
                "colorIndex": p.colour,
            })
        })
        .collect();
    json!({ "roomId": lobby.id, "status": lobby.status, "hostId": lobby.host.to_string(), "players": players })
}

fn broadcast(hub: &Hub, lobby: &Lobby) {
    hub.to_room(&room(&lobby.id), "velum:lobbyState", &view(lobby));
}

fn error(who: &Who, code: &str, message: &str) {
    who.emit("velum:error", &json!({ "code": code, "message": message }));
}

fn join(hub: &Hub, who: &Who, lobby: &mut Lobby, name: String) {
    if lobby.players.len() >= MOST_PLAYERS {
        return error(who, "FULL", "Lobby is full.");
    }
    if !lobby.players.iter().any(|p| p.sid == who.sid()) {
        let colour = (0..8).find(|i| !lobby.players.iter().any(|p| p.colour == *i)).unwrap_or(0);
        lobby.players.push(Player {
            sid: who.sid(),
            name,
            ready: false,
            colour,
            at: std::array::from_fn(|_| json!(0)),
            drifting: false,
        });
    }
    who.socket.join(room(&lobby.id));
    who.emit("velum:joined", &view(lobby));
    broadcast(hub, lobby);
}

/// Takes the socket out of a lobby it is in.
fn remove(hub: &Hub, state: &mut State, who: &Who, index: usize) {
    let lobby = &mut state.lobbies[index];
    lobby.players.retain(|p| p.sid != who.sid());
    who.socket.leave(room(&lobby.id));
    let Some(first) = lobby.players.first().map(|p| p.sid) else {
        state.lobbies.remove(index);
        return;
    };
    if lobby.host == who.sid() {
        lobby.host = first;
    }
    hub.to_room(&room(&lobby.id), "velum:playerLeft", &json!({ "id": who.sid().to_string() }));
    broadcast(hub, lobby);
}

pub async fn event(hub: &Arc<Hub>, who: Who, event: &str, data: Value) {
    let name = || {
        let given = data.get("playerName").filter(|v| !v.is_null());
        let own = who.member.as_ref().map(|m| m.name.as_str());
        super::user_name(given.map_or(own, Value::as_str))
    };
    let mut world = hub.world();
    let state = &mut world.games.velum;
    if event == "velum:createLobby" {
        let mut id = super::room_code();
        for _ in 0..20 {
            if !state.lobbies.iter().any(|l| l.id == id) {
                break;
            }
            id = super::room_code();
        }
        state.lobbies.retain(|l| l.id != id);
        let mut lobby = Lobby { id, host: who.sid(), players: Vec::new(), status: "WAITING" };
        who.emit("velum:lobbyCreated", &json!({ "roomId": lobby.id }));
        join(hub, &who, &mut lobby, name());
        state.lobbies.push(lobby);
        return;
    }
    let id = super::lobby_id(data.get("roomId"));
    let index = state.lobbies.iter().position(|l| l.id == id);
    if event == "velum:joinLobby" {
        match index {
            Some(index) => join(hub, &who, &mut state.lobbies[index], name()),
            None => error(&who, "NOT_FOUND", "No lobby with that code."),
        }
        return;
    }
    let Some(index) = index else { return };
    let lobby = &mut state.lobbies[index];
    if event == "velum:startGame" {
        if lobby.host != who.sid() {
            return;
        }
        lobby.status = "PLAYING";
        hub.to_room(&room(&id), "velum:gameStarted", &json!({ "roomId": id }));
        return broadcast(hub, lobby);
    }
    let Some(player) = lobby.players.iter_mut().find(|p| p.sid == who.sid()) else { return };
    match event {
        "velum:toggleReady" => {
            player.ready = !player.ready;
            broadcast(hub, lobby);
        }
        "velum:playerState" => {
            for (kept, key) in player.at.iter_mut().zip(DRIVING) {
                if let Some(given) = data.get(key).filter(|v| v.is_number()) {
                    *kept = given.clone();
                }
            }
            let drifting = data.get("drifting");
            player.drifting = !matches!(drifting, None | Some(Value::Null | Value::Bool(false)))
                && drifting.and_then(Value::as_f64) != Some(0.0)
                && drifting.and_then(Value::as_str) != Some("");
            let [x, y, z, ry, speed] = &player.at;
            let told = json!({
                "id": who.sid().to_string(), "name": player.name, "colorIndex": player.colour, "x": x, "y": y, "z": z,
                "ry": ry, "speed": speed, "drifting": player.drifting,
            });
            for socket in hub.sockets_in(&room(&id)) {
                if socket.id != who.sid() {
                    let _ = socket.emit("velum:playerState", &told);
                }
            }
        }
        "velum:chat" => {
            let raw = data.get("text").and_then(Value::as_str).unwrap_or_default();
            let text: String = js::trim(raw).chars().filter(|c| !matches!(c, '<' | '>' | '&' | '"' | '\'')).collect();
            let text = js::head(&text, CHAT_MOST);
            if text.is_empty() {
                return;
            }
            let told = json!({
                "id": who.sid().to_string(), "name": player.name, "colorIndex": player.colour, "text": text,
                "ts": now(),
            });
            hub.to_room(&room(&id), "velum:chat", &told);
        }
        "velum:leaveLobby" => remove(hub, state, &who, index),
        _ => {}
    }
}

pub fn disconnect(hub: &Arc<Hub>, who: &Who) {
    let mut world = hub.world();
    let state = &mut world.games.velum;
    // The first lobby it is in, as in Node.
    let Some(index) = state.lobbies.iter().position(|l| l.players.iter().any(|p| p.sid == who.sid())) else { return };
    remove(hub, state, who, index);
}
