//! `server/socket-server/handlers/kowloon-knockout.ts`: rooms of up to four seats, the first of which is the host's,
//! whose browser runs the fight. Parties and queues stay with Node, which asks here for their rooms
//! (`/internal/party-room`).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use socketioxide::socket::Sid;

use crate::hub::{Hub, Who};
use crate::limit::Rule;

/// The handler's rows of `SOCKET_RATE_LIMITS`: it has none.
pub const RULES: &[Rule] = &[];

/// The first part of the names of its events (`family:…`).
pub const FAMILIES: &[&str] = &["kk"];

/// `KK_RESUME_GRACE_MS` and `PARTY_ROOM_GRACE_MS`.
const RESUME_GRACE: Duration = Duration::from_secs(15);
const PARTY_GRACE: Duration = Duration::from_secs(5 * 60);
const MAX_SEATS: usize = 4;
const DEFAULT_FIGHTER: &str = "stone_tiger";
const DEFAULT_MODEL: &str = "ybot";
const AI_DIFFICULTY: f64 = 0.6;
/// `ROOM_CODE_ALPHABET`: 32 signs, so a byte picks one without favour.
const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const AI_POOL: [&str; 9] = [
    "iron_bull",
    "silver_viper",
    "night_crane",
    "ghost_monkey",
    "black_tortoise",
    "red_phoenix",
    "smoke_leopard",
    "jade_dragon",
    "stone_tiger",
];
/// `AI_MODEL_POOL`.
const AI_MODELS: [&str; 17] = [
    DEFAULT_MODEL,
    "tf2_scout",
    "tf2_soldier",
    "tf2_pyro",
    "tf2_demoman",
    "tf2_heavy",
    "tf2_engineer",
    "tf2_medic",
    "tf2_sniper",
    "tf2_spy",
    "csgo_tm_phoenix",
    "csgo_ctm_sas",
    "hl2_police",
    "hl2_barney",
    "hl2_kleiner",
    "hl2_citizen_m1",
    "hl2_citizen_f6",
];
/// The roster (`FIGHTER_MODELS`): what is not in the pool above.
const OTHER_MODELS: [&str; 10] = [
    "hl2_alyx",
    "hl2_combine",
    "hl2_gman",
    "hl2_citizen_m2",
    "hl2_citizen_m3",
    "hl2_citizen_m7",
    "hl2_citizen_m8",
    "hl2_citizen_m9",
    "hl2_citizen_f7",
    "portal_chell",
];

struct Slot {
    sid: Sid,
    /// As the client sent it.
    class: Value,
    model: String,
    /// Presenting it takes the seat back after a drop.
    token: String,
    /// The number of the wait that holds the seat while its socket is gone.
    held: Option<u64>,
}

struct Room {
    code: String,
    serial: u64,
    teams: bool,
    /// How many fight. A number as JavaScript has them: nothing keeps it whole.
    arena: f64,
    rounds: f64,
    playing: bool,
    public: bool,
    slots: [Option<Slot>; MAX_SEATS],
}

/// What it keeps in memory.
#[derive(Default)]
pub struct State {
    /// In the order they were made, which is the order they are listed.
    rooms: Vec<Room>,
    room_of: HashMap<Sid, String>,
}

impl State {
    fn at(&self, code: &str) -> Option<usize> {
        self.rooms.iter().position(|r| r.code == code)
    }

    /// The room of a socket, and its seat there.
    fn seated(&self, sid: Sid) -> Option<(usize, usize)> {
        let room = self.at(self.room_of.get(&sid)?)?;
        Some((room, self.rooms[room].seat_of(sid)?))
    }
}

fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).unwrap_or_else(|error| panic!("no randomness: {error}"));
    bytes
}

fn unique_code(state: &State) -> Option<String> {
    (0..20)
        .map(|_| random::<6>().iter().map(|b| char::from(ALPHABET[usize::from(b % 32)])).collect::<String>())
        .find(|code| state.at(code).is_none())
}

fn model(raw: Option<&Value>) -> String {
    let id = raw.and_then(Value::as_str).filter(|id| AI_MODELS.contains(id) || OTHER_MODELS.contains(id));
    id.unwrap_or(DEFAULT_MODEL).to_owned()
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// `String(value)`.
fn text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Array(list) => {
            list.iter().map(|v| if v.is_null() { String::new() } else { text(v) }).collect::<Vec<_>>().join(",")
        }
        Value::Object(_) => "[object Object]".to_owned(),
        other => other.to_string(),
    }
}

/// A number as `JSON.stringify` writes it.
fn number(value: f64) -> Value {
    if value.fract() == 0.0 { json!(value as i64) } else { json!(value) }
}

fn new_slot(sid: Sid, data: &Value) -> Slot {
    let class = data.get("fighterClass").filter(|v| truthy(v)).cloned();
    Slot {
        sid,
        class: class.unwrap_or_else(|| json!(DEFAULT_FIGHTER)),
        model: model(data.get("fighterModel")),
        token: random::<16>().iter().map(|b| format!("{b:02x}")).collect(),
        held: None,
    }
}

impl Room {
    fn new(code: String, serial: u64) -> Room {
        let slots = [None, None, None, None];
        Room { code, serial, teams: false, arena: 2.0, rounds: 3.0, playing: false, public: true, slots }
    }

    fn mode(&self) -> &'static str {
        if self.teams { "teams" } else { "ffa" }
    }

    fn seat_of(&self, sid: Sid) -> Option<usize> {
        self.slots.iter().position(|s| s.as_ref().is_some_and(|s| s.sid == sid))
    }

    fn even(&mut self) {
        if self.teams && self.arena % 2.0 != 0.0 {
            self.teams = false;
        }
    }

    /// As many fighters as the arena holds: people where seats are filled, else the machine.
    fn roster(&self) -> Vec<(usize, Value, usize, bool, String)> {
        (0..MAX_SEATS)
            .take_while(|i| (*i as f64) < self.arena)
            .map(|i| {
                let team = if self.teams { i % 2 } else { i };
                match &self.slots[i] {
                    Some(slot) => (i, slot.class.clone(), team, true, slot.model.clone()),
                    None => (i, json!(AI_POOL[i]), team, false, AI_MODELS[i].to_owned()),
                }
            })
            .collect()
    }

    /// The seats as a match starts with them.
    fn fighters(&self) -> Vec<Value> {
        let name = |seat: usize, human| if human { format!("P{}", seat + 1) } else { "CPU".to_owned() };
        self.roster()
            .into_iter()
            .map(|(seat, class, team, human, model)| {
                json!({
                    "seat": seat, "className": class, "modelId": model, "team": team,
                    "kind": if human { "human" } else { "ai" }, "name": name(seat, human),
                })
            })
            .collect()
    }
}

fn tell(hub: &Arc<Hub>, sid: Sid, event: &str, data: &Value) {
    if let Some(socket) = hub.socket(sid) {
        let _ = socket.emit(event, data);
    }
}

fn lobby(hub: &Arc<Hub>, room: &Room) {
    let seats: Vec<Value> = room
        .roster()
        .into_iter()
        .map(|(seat, class, team, human, model)| {
            json!({
                "seat": seat, "className": class, "team": team,
                "name": if human { format!("P{}", seat + 1) } else { "CPU".to_owned() },
                "modelId": model, "connected": true, "human": human,
            })
        })
        .collect();
    for (i, slot) in room.slots.iter().enumerate() {
        let Some(slot) = slot else { continue };
        let told = json!({
            "you": i, "hostSeat": 0, "code": room.code, "isPublic": room.public, "mode": room.mode(),
            "arenaSize": number(room.arena), "maxRounds": number(room.rounds), "seats": seats,
            "resumeToken": slot.token,
        });
        tell(hub, slot.sid, "kk:lobby_update", &told);
    }
}

/// Frees a seat for good. The host's leaving ends the room.
fn remove_seat(hub: &Arc<Hub>, state: &mut State, at: usize, seat: usize) {
    let Some(leaving) = state.rooms[at].slots[seat].take() else { return };
    state.room_of.remove(&leaving.sid);
    if seat == 0 {
        let room = state.rooms.remove(at);
        for slot in room.slots.into_iter().flatten() {
            tell(hub, slot.sid, "kk:error", &json!({ "message": "Host left the room" }));
            state.room_of.remove(&slot.sid);
        }
        return;
    }
    let room = &state.rooms[at];
    for slot in room.slots.iter().flatten() {
        tell(hub, slot.sid, "kk:player_left", &json!({ "seat": seat }));
    }
    if !room.playing {
        lobby(hub, room);
    }
}

fn cleanup(hub: &Arc<Hub>, state: &mut State, sid: Sid) {
    let seated = state.seated(sid);
    state.room_of.remove(&sid);
    if let Some((at, seat)) = seated {
        remove_seat(hub, state, at, seat);
    }
}

fn peer_status(hub: &Arc<Hub>, room: &Room, seat: usize, connected: bool) {
    for slot in room.slots.iter().flatten().filter(|s| s.held.is_none()) {
        tell(hub, slot.sid, "kk:peer_status", &json!({ "seat": seat, "connected": connected }));
    }
}

/// A room with every seat empty, for a party or a match made by Node: not listed, and dropped if nobody comes.
pub fn party_room(hub: &Arc<Hub>, size: u64) -> Option<String> {
    let (code, serial) = {
        let mut world = hub.world();
        let serial = world.serial();
        let state = &mut world.games.kowloon;
        let code = unique_code(state)?;
        let mut room = Room::new(code.clone(), serial);
        (room.arena, room.public) = (size.clamp(2, 4) as f64, false);
        state.rooms.push(room);
        (code, serial)
    };
    let hub = hub.clone();
    tokio::spawn(async move {
        tokio::time::sleep(PARTY_GRACE).await;
        let state = &mut hub.world().games.kowloon;
        state.rooms.retain(|r| r.serial != serial || r.slots.iter().any(Option::is_some));
    });
    Some(code)
}

fn resume(hub: &Arc<Hub>, state: &mut State, who: &Who, data: &Value) {
    let code = data["code"].as_str().map(str::to_uppercase).unwrap_or_default();
    let token = data["token"].as_str().unwrap_or_default();
    let found = state.at(&code).and_then(|at| {
        let seat = state.rooms[at].slots.iter().position(|s| s.as_ref().is_some_and(|s| s.token == token))?;
        Some((at, seat))
    });
    let Some((at, seat)) = found else { return who.emit("kk:error", &json!({ "message": "Room closed" })) };
    let Some(slot) = state.rooms[at].slots[seat].as_mut() else { return };
    slot.held = None;
    if slot.sid != who.sid() {
        state.room_of.remove(&slot.sid);
        slot.sid = who.sid();
    }
    let token = slot.token.clone();
    state.room_of.insert(who.sid(), code);
    let room = &state.rooms[at];
    if !room.playing {
        // The match ended while they were away.
        return lobby(hub, room);
    }
    let told = json!({
        "you": seat, "code": room.code, "mode": room.mode(), "maxRounds": number(room.rounds),
        "aiDifficulty": AI_DIFFICULTY, "seats": room.fighters(), "resumeToken": token,
    });
    who.emit("kk:resumed", &told);
    peer_status(hub, room, seat, true);
}

pub async fn event(hub: &Arc<Hub>, who: Who, event: &str, data: Value) {
    let mut world = hub.world();
    let serial = world.serial();
    let state = &mut world.games.kowloon;
    let refuse = |message: &str| who.emit("kk:error", &json!({ "message": message }));
    let sid = who.sid();
    match event {
        "kk:create_room" => {
            cleanup(hub, state, sid);
            let Some(code) = unique_code(state) else { return };
            let mut room = Room::new(code.clone(), serial);
            room.teams = data["mode"] == "teams";
            room.public = data["isPublic"] != Value::Bool(false);
            room.slots[0] = Some(new_slot(sid, &data));
            state.room_of.insert(sid, code.clone());
            who.emit("kk:room_created", &json!({ "code": code, "seat": 0 }));
            lobby(hub, &room);
            state.rooms.push(room);
        }
        "kk:join_room" => {
            let code = data["code"].as_str().map(str::to_uppercase).unwrap_or_default();
            let Some(at) = state.at(&code) else { return refuse("Room not found") };
            if state.rooms[at].playing {
                return refuse("Match already in progress");
            }
            let Some(seat) = state.rooms[at].slots.iter().position(Option::is_none) else {
                return refuse("Room is full");
            };
            let serial = state.rooms[at].serial;
            cleanup(hub, state, sid);
            // Leaving may have ended this very room: the socket is then in one that is gone.
            state.room_of.insert(sid, code);
            let Some(room) = state.rooms.iter_mut().find(|r| r.serial == serial) else { return };
            room.slots[seat] = Some(new_slot(sid, &data));
            room.arena = room.arena.max((seat + 1) as f64);
            room.even();
            lobby(hub, room);
        }
        "kk:list_lobbies" => {
            let lobbies: Vec<Value> = state
                .rooms
                .iter()
                .filter(|r| !r.playing && r.public)
                .filter_map(|r| {
                    let players = r.slots.iter().flatten().count();
                    let host = r.slots[0].as_ref().map_or_else(|| json!(DEFAULT_FIGHTER), |s| s.class.clone());
                    (players < MAX_SEATS).then(|| {
                        json!({
                            "code": r.code, "mode": r.mode(), "arenaSize": number(r.arena), "players": players,
                            "host": host,
                        })
                    })
                })
                .collect();
            who.emit("kk:lobby_list", &json!({ "lobbies": lobbies }));
        }
        "kk:leave" => cleanup(hub, state, sid),
        "kk:resume" => resume(hub, state, &who, &data),
        "kk:set_fighter" | "kk:set_config" | "kk:return_lobby" | "kk:start" | "kk:input" | "kk:snapshot" => {
            let Some((at, seat)) = state.seated(sid) else { return };
            let room = &mut state.rooms[at];
            match event {
                "kk:set_fighter" if !room.playing => {
                    let Some(slot) = room.slots[seat].as_mut() else { return };
                    if let Some(class) = data.get("fighterClass").filter(|v| truthy(v)) {
                        slot.class = json!(text(class));
                    }
                    if let Some(raw) = data.get("fighterModel") {
                        slot.model = model(Some(raw));
                    }
                    lobby(hub, room);
                }
                "kk:set_config" if !room.playing && seat == 0 => {
                    if let Some(mode @ ("ffa" | "teams")) = data["mode"].as_str() {
                        room.teams = mode == "teams";
                    }
                    if let Some(asked) = data["arenaSize"].as_f64() {
                        let highest = room.slots.iter().rposition(Option::is_some).map_or(0, |i| i + 1);
                        room.arena = asked.min(MAX_SEATS as f64).max(highest.max(2) as f64);
                    }
                    if let Some(asked) = data["maxRounds"].as_f64() {
                        room.rounds = asked.clamp(1.0, 5.0);
                    }
                    if let Some(public) = data["isPublic"].as_bool() {
                        room.public = public;
                    }
                    room.even();
                    lobby(hub, room);
                }
                // Any seated player can.
                "kk:return_lobby" => {
                    room.playing = false;
                    lobby(hub, room);
                }
                "kk:start" if !room.playing && seat == 0 => {
                    room.playing = true;
                    let seats = room.fighters();
                    for (i, slot) in room.slots.iter().enumerate() {
                        let Some(slot) = slot else { continue };
                        let told = json!({
                            "you": i, "mode": room.mode(), "maxRounds": number(room.rounds),
                            "aiDifficulty": AI_DIFFICULTY, "seats": seats, "resumeToken": slot.token,
                        });
                        tell(hub, slot.sid, "kk:match_start", &told);
                    }
                }
                // Only guests send what they press, to the host.
                "kk:input" if seat > 0 => {
                    let Some(host) = &room.slots[0] else { return };
                    let mut told = json!({ "seat": seat });
                    if let Some(input) = data.get("input") {
                        told["input"] = input.clone();
                    }
                    tell(hub, host.sid, "kk:input", &told);
                }
                "kk:snapshot" if seat == 0 => {
                    for slot in room.slots.iter().skip(1).flatten() {
                        tell(hub, slot.sid, "kk:snapshot", &data);
                    }
                }
                _ => {}
            }
        }
        _ => {}
    }
}

/// Mid-match the seat is held for a while; in a lobby it is freed at once.
pub fn disconnect(hub: &Arc<Hub>, who: &Who) {
    let mut world = hub.world();
    let wait = world.serial();
    let state = &mut world.games.kowloon;
    let Some((at, seat)) = state.seated(who.sid()).filter(|(at, _)| state.rooms[*at].playing) else {
        return cleanup(hub, state, who.sid());
    };
    state.room_of.remove(&who.sid());
    let room = &mut state.rooms[at];
    let Some(slot) = room.slots[seat].as_mut() else { return };
    slot.held = Some(wait);
    let serial = room.serial;
    peer_status(hub, room, seat, false);
    let hub = hub.clone();
    tokio::spawn(async move {
        tokio::time::sleep(RESUME_GRACE).await;
        let state = &mut hub.world().games.kowloon;
        let Some(at) = state.rooms.iter().position(|r| r.serial == serial) else { return };
        if state.rooms[at].slots[seat].as_ref().is_some_and(|s| s.held == Some(wait)) {
            remove_seat(&hub, state, at, seat);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_roster_is_the_sites() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../lib/kowloon-knockout/render/fighter/");
        let models = std::fs::read_to_string(format!("{dir}models.ts")).unwrap();
        let mut theirs: Vec<String> = vec![DEFAULT_MODEL.into()];
        for line in models.lines() {
            for kind in ["tf2", "csgo", "hl2", "portal"] {
                if let Some(rest) = line.trim().strip_prefix(&format!("{kind}('")) {
                    theirs.push(format!("{kind}_{}", rest.split_once('\'').unwrap().0));
                }
            }
        }
        let mut ours: Vec<String> = AI_MODELS.iter().chain(&OTHER_MODELS).map(|m| (*m).to_owned()).collect();
        theirs.sort();
        ours.sort();
        assert_eq!(ours, theirs);
        let pool = std::fs::read_to_string(format!("{dir}aiPool.ts")).unwrap();
        let pool: Vec<&str> = pool.split_once("= [").unwrap().1.split_once("];").unwrap().0.split(',').collect();
        let pool: Vec<&str> = pool.iter().map(|p| p.trim().trim_matches('\'')).filter(|p| !p.is_empty()).collect();
        assert_eq!(pool[0], "DEFAULT_FIGHTER_MODEL");
        assert_eq!(pool[1..], AI_MODELS[1..]);
    }
}
