//! `server/socket-server/handlers/globeset.ts`: a race over one deal. Everyone in a room is dealt the same deck and
//! works their own board; a submission names cards, and the hub judges it and keeps the clock. The payloads are
//! `lib/globeset/net/events.ts`, and one that does not fit them ends the connection, as `bindEvents` does.
//!
//! Parties are still made in the Node process, so this is not in `AGREED_HANDLERS`: `create_room_for_party` and
//! `reap_if_empty` are what a party has to reach here first.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Value, json};
use site_api::js::{self, At};
use socketioxide::socket::Sid;
use tokio::task::JoinHandle;

use crate::hub::{Hub, Who, now};
use crate::limit::Rule;
use crate::log;

/// The handler's rows of `SOCKET_RATE_LIMITS`: event, most, window in ms.
pub const RULES: &[Rule] = &[
    ("globeset:create", 10, 60_000),
    ("globeset:join", 30, 60_000),
    ("globeset:quickplay", 20, 60_000),
    ("globeset:browse", 30, 60_000),
    ("globeset:leave", 30, 60_000),
    ("globeset:ready", 60, 60_000),
    ("globeset:settings", 60, 60_000),
    ("globeset:start", 20, 60_000),
    ("globeset:rematch", 30, 60_000),
    ("globeset:ticket", 20, 60_000),
    ("globeset:submit", 400, 60_000),
    ("globeset:forfeit", 10, 60_000),
];

/// The first part of the names of its events (`family:…`).
pub const FAMILIES: &[&str] = &["globeset"];

const DECK: u8 = 63;
const BOARD: usize = 7;
const MOST_PLAYERS: usize = 8;
const LEAST_PLAYERS: usize = 2;
const COUNTDOWN_S: u64 = 3;
const TICK: Duration = Duration::from_millis(600);
const RACE_MOST: Duration = Duration::from_secs(15 * 60);
const MOST_LOBBIES: usize = 2_000;
const BROWSE_MOST: usize = 30;
const SWEPT: u64 = 60_000;
const IDLE: u64 = 30 * 60_000;
const PARTY_GRACE: u64 = 5 * 60_000;

#[derive(Default)]
struct Run {
    deck: Vec<u8>,
    board: Vec<u8>,
    drawn: usize,
    found: usize,
    cleared: usize,
}

impl Run {
    fn new(deck: &[u8]) -> Run {
        let mut run = Run { deck: deck.to_vec(), ..Run::default() };
        run.refill();
        run
    }

    fn refill(&mut self) {
        while self.board.len() < BOARD && self.drawn < self.deck.len() {
            self.board.push(self.deck[self.drawn]);
            self.drawn += 1;
        }
    }

    fn complete(&self) -> bool {
        self.board.is_empty() && self.drawn >= self.deck.len()
    }
}

struct Seat {
    sid: Sid,
    user_id: String,
    name: String,
    avatar: Option<String>,
    ready: bool,
    run: Option<Run>,
    finished: Option<i64>,
    forfeited: bool,
}

impl Seat {
    fn cleared(&self) -> usize {
        self.run.as_ref().map_or(0, |r| r.cleared)
    }

    fn found(&self) -> usize {
        self.run.as_ref().map_or(0, |r| r.found)
    }
}

struct Lobby {
    serial: u64,
    code: String,
    /// None for a party's room that nobody has reached yet.
    host: Option<Sid>,
    pending_host: Option<String>,
    public: bool,
    goal: &'static str,
    target: u64,
    phase: &'static str,
    seats: Vec<Seat>,
    seed: u32,
    starts_at: i64,
    active: u64,
    timers: Vec<JoinHandle<()>>,
}

impl Drop for Lobby {
    fn drop(&mut self) {
        self.timers.iter().for_each(JoinHandle::abort);
    }
}

/// What it keeps in memory: the lobbies, oldest first.
#[derive(Default)]
pub struct State {
    lobbies: Vec<Lobby>,
    of: HashMap<Sid, String>,
    swept: u64,
}

impl State {
    fn sweep(&mut self) {
        let at = now();
        if at.saturating_sub(self.swept) >= SWEPT {
            self.swept = at;
            self.lobbies.retain(|l| {
                let idle = at.saturating_sub(l.active);
                !(l.seats.is_empty() && idle > PARTY_GRACE || idle > IDLE)
            });
        }
    }

    fn lobby(&mut self, code: &str) -> Option<&mut Lobby> {
        self.lobbies.iter_mut().find(|l| l.code == code)
    }

    /// The code of a new lobby.
    fn create(
        &mut self,
        serial: u64,
        public: bool,
        goal: &'static str,
        target: u64,
        host: Option<Sid>,
    ) -> Option<String> {
        if self.lobbies.len() >= MOST_LOBBIES {
            return None;
        }
        let code = (0..12).map(|_| super::room_code()).find(|c| !self.lobbies.iter().any(|l| l.code == *c))?;
        self.lobbies.push(Lobby {
            serial,
            code: code.clone(),
            host,
            pending_host: None,
            public,
            goal,
            target,
            phase: "waiting",
            seats: Vec::new(),
            seed: 0,
            starts_at: 0,
            active: now(),
            timers: Vec::new(),
        });
        Some(code)
    }
}

/// A party's room, made before any of them has connected. `None` when there is no space for one.
pub fn create_room_for_party(hub: &Hub, leader: Option<String>) -> Option<String> {
    let mut world = hub.world();
    let serial = world.serial();
    let state = &mut world.games.globeset;
    state.sweep();
    let code = state.create(serial, false, "clear", 10, None)?;
    state.lobby(&code)?.pending_host = leader;
    Some(code)
}

pub fn reap_if_empty(hub: &Hub, code: &str) {
    let code = code.to_uppercase();
    hub.world().games.globeset.lobbies.retain(|l| l.code != code || !l.seats.is_empty());
}

fn room(code: &str) -> String {
    format!("globeset:{code}")
}

fn fail(who: &Who, message: &str) {
    who.emit("globeset:error", &json!({ "message": message }));
}

fn reject(who: &Who, reason: &str) {
    who.emit("globeset:reject", &json!({ "reason": reason }));
}

fn snapshot(lobby: &Lobby) -> Value {
    let players: Vec<Value> = lobby
        .seats
        .iter()
        .map(|s| {
            json!({
                "socketId": s.sid.to_string(), "userId": s.user_id, "name": s.name, "avatarUrl": s.avatar,
                "ready": s.ready, "isHost": lobby.host == Some(s.sid),
            })
        })
        .collect();
    json!({
        "code": lobby.code, "phase": lobby.phase, "hostSocketId": host_id(lobby), "isPublic": lobby.public,
        "goal": lobby.goal, "sprintTarget": lobby.target, "maxPlayers": MOST_PLAYERS, "players": players,
    })
}

fn host_id(lobby: &Lobby) -> String {
    lobby.host.map(|sid| sid.to_string()).unwrap_or_default()
}

fn broadcast(hub: &Hub, lobby: &Lobby) {
    hub.to_room(&room(&lobby.code), "globeset:lobby", &snapshot(lobby));
}

/// A short tag for a guest, hashed from the whole socket id.
fn guest_tag(sid: &str) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut hash = sid.encode_utf16().fold(0x811c_9dc5_u32, |h, c| (h ^ u32::from(c)).wrapping_mul(0x0100_0193));
    let mut tag = String::new();
    for i in 0..4 {
        tag.push(char::from(ALPHABET[(hash % 32) as usize]));
        hash = match hash / 32 {
            0 => hash.wrapping_add(i + 1).wrapping_mul(0x0100_0193),
            rest => rest,
        };
    }
    tag
}

fn seat(hub: &Hub, state: &mut State, who: &Who, code: &str) {
    let Some(lobby) = state.lobby(code) else { return };
    if !lobby.seats.iter().any(|s| s.sid == who.sid()) {
        if lobby.seats.len() >= MOST_PLAYERS {
            return fail(who, "That lobby is full.");
        }
        if lobby.phase == "playing" || lobby.phase == "countdown" {
            return fail(who, "A race is already in progress.");
        }
        let user_id = match who.user_id() {
            "" => format!("guest:{}", who.sid()),
            id => id.to_owned(),
        };
        let name = match &who.member {
            Some(member) if !member.name.is_empty() => super::user_name(Some(&member.name)),
            _ => format!("Guest {}", guest_tag(&who.sid().to_string())),
        };
        if lobby.pending_host.as_deref() == Some(&user_id) {
            lobby.host = Some(who.sid());
            lobby.pending_host = None;
        }
        lobby.seats.push(Seat {
            sid: who.sid(),
            user_id,
            name,
            avatar: who.image(),
            ready: false,
            run: None,
            finished: None,
            forfeited: false,
        });
    }
    if !lobby.seats.iter().any(|s| lobby.host == Some(s.sid)) {
        lobby.host = Some(who.sid());
    }
    lobby.active = now();
    who.socket.join(room(code));
    who.emit("globeset:joined", &json!({ "code": code, "socketId": who.sid().to_string() }));
    broadcast(hub, lobby);
    state.of.insert(who.sid(), code.to_owned());
}

fn unseat(hub: &Arc<Hub>, state: &mut State, sid: Sid) {
    let Some(code) = state.of.remove(&sid) else { return };
    // Out of the room too, or a socket that moves on goes on hearing the old one.
    if let Some(socket) = hub.socket(sid) {
        socket.leave(room(&code));
    }
    let Some(lobby) = state.lobby(&code) else { return };
    lobby.seats.retain(|s| s.sid != sid);
    lobby.active = now();
    let Some(first) = lobby.seats.first().map(|s| s.sid) else {
        state.lobbies.retain(|l| l.code != code);
        return;
    };
    if lobby.host == Some(sid) {
        lobby.host = Some(first);
    }
    // One who leaves mid-race may be the last the room was waiting on.
    if lobby.phase == "playing" && settled(lobby) {
        finish(hub, lobby);
    } else {
        broadcast(hub, lobby);
    }
}

fn settled(lobby: &Lobby) -> bool {
    lobby.seats.iter().all(|s| s.forfeited || s.finished.is_some())
}

/// `dealFromSeed`: the page deals the same deck from the same seed (`createSeededRng`).
fn deal(mut seed: u32) -> Vec<u8> {
    let mut deck: Vec<u8> = (1..=DECK).collect();
    for i in (1..deck.len()).rev() {
        seed = seed.wrapping_add(0x6d2b_79f5);
        let mut t = (seed ^ (seed >> 15)).wrapping_mul(seed | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        let j = (u64::from(t ^ (t >> 14)) * (i as u64 + 1)) >> 32;
        deck.swap(i, j as usize);
    }
    deck
}

fn board(seat: &Seat) -> Value {
    let run = seat.run.as_ref();
    json!({
        "board": run.map_or(&[][..], |r| &r.board[..]), "drawIndex": run.map_or(0, |r| r.drawn),
        "cleared": seat.cleared(), "globeSets": seat.found(), "misses": 0, "finishedAtMs": seat.finished,
    })
}

fn count_down(hub: &Arc<Hub>, lobby: &mut Lobby) {
    lobby.timers.drain(..).for_each(|t| t.abort());
    lobby.phase = "countdown";
    let mut bytes = [0; 4];
    // A deal, which every racer is told.
    let _ = getrandom::fill(&mut bytes);
    lobby.seed = u32::from_le_bytes(bytes);
    lobby.starts_at = now() as i64 + (COUNTDOWN_S * 1000) as i64;
    let deck = deal(lobby.seed);
    for seat in &mut lobby.seats {
        seat.run = Some(Run::new(&deck));
        (seat.ready, seat.finished, seat.forfeited) = (false, None, false);
    }
    let roster: Vec<Value> = lobby
        .seats
        .iter()
        .map(|s| json!({ "socketId": s.sid.to_string(), "userId": s.user_id, "name": s.name, "avatarUrl": s.avatar }))
        .collect();
    let told = json!({
        "seed": lobby.seed, "goal": lobby.goal, "sprintTarget": lobby.target, "startsAt": lobby.starts_at,
        "roster": roster,
    });
    hub.to_room(&room(&lobby.code), "globeset:countdown", &told);
    broadcast(hub, lobby);
    let (hub, serial, starts_at) = (hub.clone(), lobby.serial, lobby.starts_at);
    lobby.timers.push(tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(COUNTDOWN_S)).await;
        start(&hub, serial, starts_at);
    }));
}

/// Runs `work` on the lobby of that serial, if it is in that phase still.
fn with(hub: &Arc<Hub>, serial: u64, phase: &str, work: impl FnOnce(&Arc<Hub>, &mut Lobby)) -> bool {
    let mut world = hub.world();
    let found = world.games.globeset.lobbies.iter_mut().find(|l| l.serial == serial && l.phase == phase);
    found.map(|lobby| work(hub, lobby)).is_some()
}

fn start(hub: &Arc<Hub>, serial: u64, starts_at: i64) {
    with(hub, serial, "countdown", |hub, lobby| {
        if lobby.starts_at != starts_at {
            return;
        }
        lobby.phase = "playing";
        lobby.active = now();
        for seat in &lobby.seats {
            if let Some(socket) = hub.socket(seat.sid) {
                let _ = socket.emit("globeset:board", &board(seat));
            }
        }
        let ticking = hub.clone();
        lobby.timers.push(tokio::spawn(async move {
            loop {
                tokio::time::sleep(TICK).await;
                if !with(&ticking, serial, "playing", standings) {
                    return;
                }
            }
        }));
        let over = hub.clone();
        lobby.timers.push(tokio::spawn(async move {
            tokio::time::sleep(RACE_MOST).await;
            with(&over, serial, "playing", finish);
        }));
        broadcast(hub, lobby);
    });
}

fn standings(hub: &Arc<Hub>, lobby: &mut Lobby) {
    let all: Vec<Value> = lobby
        .seats
        .iter()
        .map(|s| {
            json!({
                "socketId": s.sid.to_string(), "cleared": s.cleared(), "globeSets": s.found(), "misses": 0,
                "done": s.forfeited || s.finished.is_some(),
            })
        })
        .collect();
    hub.to_room(&room(&lobby.code), "globeset:standings", &json!({ "standings": all }));
}

struct Placed {
    user_id: String,
    place: usize,
    time: Option<i64>,
    found: i32,
    forfeited: bool,
}

/// Finishers by time, then those still racing by how far, then those who gave up.
fn finish(hub: &Arc<Hub>, lobby: &mut Lobby) {
    lobby.timers.drain(..).for_each(|t| t.abort());
    lobby.phase = "results";
    lobby.active = now();
    let mut order: Vec<&Seat> = lobby.seats.iter().collect();
    order.sort_by_key(|s| match (s.forfeited, s.finished) {
        (false, Some(time)) => (0, time),
        (false, None) => (1, -(s.cleared() as i64)),
        (true, _) => (2, -(s.cleared() as i64)),
    });
    let mut rows = Vec::new();
    let mut told = Vec::new();
    for (i, s) in order.iter().enumerate() {
        let time = s.finished.filter(|_| !s.forfeited);
        told.push(json!({
            "socketId": s.sid.to_string(), "userId": s.user_id, "name": s.name, "avatarUrl": s.avatar,
            "placement": i + 1, "timeMs": time, "cleared": s.cleared(), "globeSets": s.found(), "misses": 0,
            "forfeited": s.forfeited,
        }));
        rows.push(Placed {
            user_id: s.user_id.clone(),
            place: i + 1,
            time,
            found: i32::try_from(s.found()).unwrap_or(i32::MAX),
            forfeited: s.forfeited,
        });
    }
    hub.to_room(&room(&lobby.code), "globeset:results", &json!({ "standings": told }));
    log::info(
        "globeset_race_finished",
        json!({
            "code": lobby.code, "goal": lobby.goal, "sprintTarget": lobby.target, "players": rows.len(),
            "finishers": rows.iter().filter(|r| r.time.is_some()).count(),
        }),
    );
    // Each signed-in racer's record, on its own, after the results are out. A guest has nowhere to keep one.
    for row in rows.into_iter().filter(|r| !r.user_id.is_empty() && !r.user_id.starts_with("guest:")) {
        record(hub, row);
    }
    broadcast(hub, lobby);
}

fn record(hub: &Arc<Hub>, row: Placed) {
    let db = hub.db.clone();
    hub.write("globeset_race_persist", async move {
        let finished = row.time.is_some() && !row.forfeited;
        let won = i32::from(row.place == 1 && finished);
        let time = row.time.filter(|_| finished).and_then(|t| i32::try_from(t).ok());
        let found = db
            .one("globeset.player", r#"select id from "globeset_player" where "userId" = $1"#, &[&row.user_id])
            .await?;
        let at = At::now();
        if let Some(found) = found {
            let id: String = found.try_get(0)?;
            // `least` passes over a null, as `bestRaceMs` must over a race that was not finished.
            db.all(
                "globeset.player.add",
                r#"update "globeset_player" set "racesPlayed" = "racesPlayed" + 1, "racesWon" = "racesWon" + $2,
                   "setsFound" = "setsFound" + $3, "bestRaceMs" = least($4::int4, "bestRaceMs"), "updatedAt" = $5
                   where id = $1"#,
                &[&id, &won, &row.found, &time, &at],
            )
            .await?;
        } else {
            db.all(
                "globeset.player.new",
                r#"insert into "globeset_player"
                   (id, "userId", "racesPlayed", "racesWon", "setsFound", "bestRaceMs", "updatedAt")
                   values ($1, $2, 1, $3, $4, $5, $6)"#,
                &[&site_api::id::cuid(), &row.user_id, &won, &row.found, &time, &at],
            )
            .await?;
        }
        Ok(())
    });
}

/// `verifyPartyTicket`: who it names and which room. With no secret set, none verifies.
fn ticket(token: &str) -> Option<(String, String, String)> {
    let secret = ["PARTY_TICKET_SECRET", "INTERNAL_API_SECRET", "BETTER_AUTH_SECRET"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|s| !s.is_empty()))?;
    let (payload, signature) = token.split_once('.').filter(|(payload, _)| !payload.is_empty())?;
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(secret.as_bytes()).ok()?;
    mac.update(payload.as_bytes());
    mac.verify_slice(&URL_SAFE_NO_PAD.decode(signature).ok()?).ok()?;
    let body: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload).ok()?).ok()?;
    let text = |key: &str| body[key].as_str().map(str::to_owned);
    text("partyId")?;
    if body["exp"].as_f64()? < now() as f64 {
        return None;
    }
    Some((text("userId")?, text("game")?, text("roomId")?))
}

enum Asked {
    Create(bool, &'static str, u64),
    Join(String),
    Ready(bool),
    Settings(Option<bool>, Option<&'static str>, Option<u64>),
    Ticket(String),
    Submit(Vec<u8>),
    Bare,
}

/// The contract's schemas: what fits, or nothing.
fn parse(event: &str, data: &Value, bare: bool) -> Option<Asked> {
    // Those that may be left out altogether: `z.object({}).default({})`.
    if ["quickplay", "browse", "leave", "start", "rematch", "forfeit"].iter().any(|v| event.ends_with(v)) {
        return (bare || data.is_object()).then_some(Asked::Bare);
    }
    let all = data.as_object()?;
    let goal = || match all.get("goal") {
        None => Some(None),
        Some(goal) => match goal.as_str()? {
            "clear" => Some(Some("clear")),
            "sprint" => Some(Some("sprint")),
            _ => None,
        },
    };
    let target = || match all.get("sprintTarget") {
        None => Some(None),
        Some(target) => {
            let target = target.as_f64()?;
            [5_u64, 10, 15].into_iter().find(|t| *t as f64 == target).map(Some)
        }
    };
    let public = || match all.get("isPublic") {
        None => Some(None),
        Some(public) => public.as_bool().map(Some),
    };
    Some(match event {
        "globeset:create" => {
            Asked::Create(public()?.unwrap_or(true), goal()?.unwrap_or("clear"), target()?.unwrap_or(10))
        }
        "globeset:settings" => Asked::Settings(public()?, goal()?, target()?),
        "globeset:join" => {
            let code = js::trim(all.get("code")?.as_str()?).to_uppercase();
            let fits =
                (4..=8).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
            Asked::Join(fits.then_some(code)?)
        }
        "globeset:ready" => Asked::Ready(all.get("ready")?.as_bool()?),
        "globeset:ticket" => {
            let ticket = all.get("ticket")?.as_str().filter(|t| (1..=2048).contains(&js::len(t)))?;
            Asked::Ticket(ticket.to_owned())
        }
        "globeset:submit" => {
            let cards = all.get("cards")?.as_array().filter(|c| (1..=BOARD).contains(&c.len()))?;
            let card = |v: &Value| v.as_f64().filter(|n| n.fract() == 0.0 && (1.0..=f64::from(DECK)).contains(n));
            Asked::Submit(cards.iter().map(|v| card(v).map(|n| n as u8)).collect::<Option<_>>()?)
        }
        _ => return None,
    })
}

pub async fn event(hub: &Arc<Hub>, who: Who, event: &str, data: Value) {
    if !RULES.iter().any(|rule| rule.0 == event) {
        return;
    }
    if !hub.allowed(&who, event) {
        log::warn("rate_limited", json!({ "app": "globeset", "eventName": event, "userId": who.user_id() }));
        return fail(&who, "Slow down a moment.");
    }
    let Some(asked) = parse(event, &data, who.bare) else {
        log::warn("protocol_invalid_payload", json!({ "app": "globeset", "eventName": event }));
        who.emit("protocol:error", &json!({ "event": event, "reason": "invalid_payload" }));
        let _ = who.socket.clone().disconnect();
        return;
    };
    let sid = who.sid();
    let mut world = hub.world();
    let serial = world.serial();
    let state = &mut world.games.globeset;
    state.sweep();
    match asked {
        Asked::Create(public, goal, target) => {
            let Some(code) = state.create(serial, public, goal, target, Some(sid)) else {
                return fail(&who, "Could not create a lobby right now. Try again.");
            };
            unseat(hub, state, sid);
            seat(hub, state, &who, &code);
        }
        Asked::Join(code) => {
            if state.lobby(&code).is_none() {
                return fail(&who, "No lobby with that code.");
            }
            if state.of.get(&sid).is_some_and(|current| *current != code) {
                unseat(hub, state, sid);
            }
            seat(hub, state, &who, &code);
        }
        Asked::Ticket(token) => {
            // A ticket is a bearer secret that names one user and one room.
            let named = ticket(&token)
                .filter(|(user, game, _)| game == "globeset" && !who.user_id().is_empty() && user == who.user_id());
            let Some((_, _, code)) = named else { return fail(&who, "That invite has expired.") };
            if state.lobby(&code).is_none() {
                return fail(&who, "That lobby is gone.");
            }
            unseat(hub, state, sid);
            seat(hub, state, &who, &code);
        }
        Asked::Bare if event == "globeset:quickplay" => {
            // The fullest public lobby that can be joined, the oldest of those.
            let open = |l: &&Lobby| l.public && l.phase == "waiting" && l.seats.len() < MOST_PLAYERS;
            let best = state.lobbies.iter().filter(open).rev().max_by_key(|l| l.seats.len()).map(|l| l.code.clone());
            let Some(code) = best.or_else(|| state.create(serial, true, "clear", 10, Some(sid))) else {
                return fail(&who, "Could not find or create a lobby.");
            };
            unseat(hub, state, sid);
            seat(hub, state, &who, &code);
        }
        Asked::Bare if event == "globeset:browse" => {
            let rows: Vec<Value> = state
                .lobbies
                .iter()
                .filter(|l| l.public && l.phase == "waiting" && (1..MOST_PLAYERS).contains(&l.seats.len()))
                .take(BROWSE_MOST)
                .map(|l| {
                    let host = l.seats.iter().find(|s| l.host == Some(s.sid)).map_or("Host", |s| &s.name);
                    json!({
                        "code": l.code, "hostName": host, "playerCount": l.seats.len(), "maxPlayers": MOST_PLAYERS,
                        "goal": l.goal, "sprintTarget": l.target,
                    })
                })
                .collect();
            who.emit("globeset:browseResult", &json!({ "lobbies": rows }));
        }
        Asked::Bare if event == "globeset:leave" => unseat(hub, state, sid),
        asked => seated(hub, state, &who, event, asked),
    }
}

/// What only one who sits in a lobby may ask.
fn seated(hub: &Arc<Hub>, state: &mut State, who: &Who, event: &str, asked: Asked) {
    let sid = who.sid();
    let Some(code) = state.of.get(&sid).cloned() else { return };
    let Some(lobby) = state.lobby(&code) else {
        state.of.remove(&sid);
        return;
    };
    let is_host = lobby.host == Some(sid);
    let Some(at) = lobby.seats.iter().position(|s| s.sid == sid) else { return };
    match (event, asked) {
        (_, Asked::Ready(ready)) => {
            if lobby.phase != "waiting" {
                return;
            }
            lobby.seats[at].ready = ready;
            lobby.active = now();
            broadcast(hub, lobby);
        }
        (_, Asked::Settings(public, goal, target)) => {
            if !is_host {
                return fail(who, "Only the host can change settings.");
            }
            if lobby.phase != "waiting" {
                return fail(who, "A race is in progress.");
            }
            lobby.public = public.unwrap_or(lobby.public);
            lobby.goal = goal.unwrap_or(lobby.goal);
            lobby.target = target.unwrap_or(lobby.target);
            // New rules undo everyone's agreement to the old.
            lobby.seats.iter_mut().for_each(|s| s.ready = false);
            lobby.active = now();
            broadcast(hub, lobby);
        }
        ("globeset:start", _) => {
            if !is_host {
                return fail(who, "Only the host can start the race.");
            }
            if lobby.phase != "waiting" {
                return fail(who, "A race is already in progress.");
            }
            if lobby.seats.len() < LEAST_PLAYERS {
                return fail(who, "Need at least two players to start.");
            }
            if lobby.seats.iter().any(|s| lobby.host != Some(s.sid) && !s.ready) {
                return fail(who, "Not everyone is ready yet.");
            }
            lobby.active = now();
            count_down(hub, lobby);
        }
        ("globeset:rematch", _) => {
            if !is_host {
                return fail(who, "Only the host can start a rematch.");
            }
            if lobby.phase != "results" {
                return;
            }
            lobby.phase = "waiting";
            for s in &mut lobby.seats {
                (s.ready, s.run, s.finished, s.forfeited) = (false, None, None, false);
            }
            lobby.active = now();
            broadcast(hub, lobby);
        }
        (_, Asked::Submit(cards)) => submit(hub, lobby, who, at, &cards),
        ("globeset:forfeit", _) => {
            let seat = &mut lobby.seats[at];
            if lobby.phase != "playing" || seat.forfeited || seat.finished.is_some() {
                return;
            }
            seat.forfeited = true;
            lobby.active = now();
            if settled(lobby) {
                finish(hub, lobby);
            }
        }
        _ => {}
    }
}

fn submit(hub: &Arc<Hub>, lobby: &mut Lobby, who: &Who, at: usize, cards: &[u8]) {
    let (sprint, target, playing, starts_at) =
        (lobby.goal == "sprint", lobby.target, lobby.phase == "playing", lobby.starts_at);
    let seat = &mut lobby.seats[at];
    let Some(run) = seat.run.as_mut().filter(|_| playing) else { return reject(who, "not-playing") };
    if seat.forfeited || seat.finished.is_some() {
        return reject(who, "already-finished");
    }
    if cards.iter().enumerate().any(|(i, card)| cards[..i].contains(card)) {
        return reject(who, "duplicate-card");
    }
    if cards.iter().any(|card| !run.board.contains(card)) {
        return reject(who, "not-your-card");
    }
    if run.complete() || cards.iter().fold(0, |all, card| all ^ card) != 0 {
        return reject(who, "not-a-globeset");
    }
    run.board.retain(|card| !cards.contains(card));
    run.found += 1;
    run.cleared += cards.len();
    run.refill();
    let done = if sprint { run.found as u64 >= target } else { run.complete() };
    // The clock is the hub's.
    if done {
        seat.finished = Some(now() as i64 - starts_at);
    }
    lobby.active = now();
    who.emit("globeset:board", &board(&lobby.seats[at]));
    if settled(lobby) {
        finish(hub, lobby);
    }
}

pub fn disconnect(hub: &Arc<Hub>, who: &Who) {
    unseat(hub, &mut hub.world().games.globeset, who.sid());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `dealFromSeed(12345).slice(0, 8)` and `guestTag("abc123")`.
    #[test]
    fn the_deal_is_the_pages() {
        assert_eq!(deal(12345)[..8], [32, 24, 19, 57, 9, 61, 26, 48]);
        assert_eq!(guest_tag("abc123"), "FSGF");
    }
}
