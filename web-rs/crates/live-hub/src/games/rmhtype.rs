//! `server/socket-server/handlers/rmhtype.ts`: typing races in rooms, solo practice and challenge races, the
//! leaderboard. A visitor who is not signed in may play; their id is empty here and left out of what is told.

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Value, json};
use site_api::js;
use socketioxide::socket::Sid;

use super::rmhtype_db::{self as store, Match, Standing};
use super::rmhtype_run::{self as run, round2};
use super::shared::{Keyed, after, base36, clean, num, random36, room_code, text};
use crate::hub::{Hub, Who, now};
use crate::limit::Rule;
use crate::log;

/// The handler's rows of `SOCKET_RATE_LIMITS`: event, most, window in ms.
pub const RULES: &[Rule] = &[
    ("rmhtype:room:create", 3, 60_000),
    ("rmhtype:room:join", 10, 60_000),
    ("rmhtype:room:chat", 30, 60_000),
    ("rmhtype:game:progress", 600, 60_000),
    ("rmhtype:game:start", 10, 60_000),
    ("rmhtype:solo:start", 10, 60_000),
    ("rmhtype:solo:ai", 4, 60_000),
    ("rmhtype:solo:ai:global", 60, 60_000),
];

/// The first part of the names of its events (`family:…`).
pub const FAMILIES: &[&str] = &["rmhtype"];

const MAX_PLAYERS: f64 = 16.0;
const ROUND_TIMEOUT_MS: u64 = 300_000;
const COUNTDOWN: u32 = 5;
const GRACE_MS: u64 = 15_000;

struct Settings {
    public: bool,
    max_players: f64,
    difficulty: &'static str,
    length: &'static str,
    rounds: f64,
    password: Option<String>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            public: false,
            max_players: 8.0,
            difficulty: "medium",
            length: "medium",
            rounds: 3.0,
            password: None,
        }
    }
}

impl Settings {
    fn apply(&mut self, raw: &Value) {
        if let Some(public) = raw["isPublic"].as_bool() {
            self.public = public;
        }
        if let Some(most) = raw["maxPlayers"].as_f64() {
            self.max_players = most.clamp(2.0, MAX_PLAYERS);
        }
        if let Some(named) = raw["difficulty"].as_str().filter(|v| ["easy", "medium", "hard"].contains(v)) {
            self.difficulty = run::difficulty(Some(named));
        }
        if let Some(named) = raw["passageLength"].as_str().filter(|v| ["short", "medium", "long"].contains(v)) {
            self.length = run::length(Some(named));
        }
        if let Some(rounds) = raw["rounds"].as_f64() {
            self.rounds = rounds.clamp(1.0, 10.0);
        }
        if let Some(password) = raw.get("password") {
            self.password = password.as_str().filter(|p| !p.is_empty()).map(|p| js::head(p, 64).to_owned());
            if self.password.is_some() {
                self.public = false;
            }
        }
    }
}

struct Player {
    sid: Sid,
    user: String,
    name: String,
    image: Option<String>,
    connected: bool,
    host: bool,
    ready: bool,
    score: i64,
    position: i64,
    errors: i64,
    wpm: f64,
    accuracy: f64,
    finished: bool,
    finish_ms: Option<u64>,
    finish_rank: usize,
    last_progress: u64,
    dnf: Option<&'static str>,
}

impl Player {
    fn new(who: &Who, host: bool) -> Player {
        Player {
            sid: who.sid(),
            user: who.user_id().to_owned(),
            name: name_of(who),
            image: who.image().filter(|i| !i.is_empty()),
            connected: true,
            host,
            ready: host,
            score: 0,
            position: 0,
            errors: 0,
            wpm: 0.0,
            accuracy: 100.0,
            finished: false,
            finish_ms: None,
            finish_rank: 0,
            last_progress: 0,
            dnf: None,
        }
    }

    fn reset(&mut self) {
        (self.position, self.errors, self.wpm, self.accuracy) = (0, 0, 0.0, 100.0);
        (self.finished, self.finish_ms, self.finish_rank) = (false, None, 0);
        (self.last_progress, self.dnf) = (0, None);
    }
}

struct Room {
    /// Tells this room from a later one of the same code.
    serial: u64,
    id: String,
    host: String,
    state: &'static str,
    settings: Settings,
    players: Vec<Player>,
    banned: Vec<Value>,
    round: u32,
    total_rounds: f64,
    passage: Option<(String, String)>,
    started: Option<u64>,
    finish_order: usize,
    chat: Vec<Value>,
    /// The countdown, round timeout or next-round delay it waits on.
    timer: u64,
    /// Each round's ranking rows.
    results: Vec<Vec<Value>>,
    practice: bool,
    challenge: Option<(String, bool)>,
    /// What a solo run's player is told when the countdown ends.
    opening: Value,
    /// Whom it waits for: user, name, when they are dropped, timer.
    held: Vec<(String, String, u64, u64)>,
}

impl Room {
    fn player(&mut self, user: &str) -> Option<&mut Player> {
        self.players.iter_mut().find(|p| p.user == user)
    }

    fn passage_len(&self) -> usize {
        self.passage.as_ref().map_or(0, |p| js::len(&p.1))
    }

    fn waiting(&self) -> Value {
        if self.held.is_empty() {
            return Value::Null;
        }
        let peers: Vec<Value> = self.held.iter().map(|h| known(json!({ "userId": h.0, "userName": h.1 }))).collect();
        json!({ "peers": peers, "kickAt": self.held.iter().map(|h| h.2).min() })
    }
}

/// What it keeps in memory.
#[derive(Default)]
pub struct State {
    rooms: Vec<Room>,
    socket_room: HashMap<Sid, String>,
    ai: Keyed,
    serial: u64,
}

impl State {
    fn next(&mut self) -> u64 {
        self.serial += 1;
        self.serial
    }

    fn at(&self, id: &str) -> Option<usize> {
        self.rooms.iter().position(|r| r.id == id)
    }

    fn of(&self, sid: Sid) -> Option<usize> {
        self.at(self.socket_room.get(&sid)?)
    }
}

fn name_of(who: &Who) -> String {
    if who.name().is_empty() { "Player".to_owned() } else { who.name().to_owned() }
}

/// Without the ids of nobody, which Node leaves undefined.
fn known(mut value: Value) -> Value {
    if let Some(map) = value.as_object_mut() {
        map.retain(|key, v| !matches!(key.as_str(), "userId" | "hostUserId" | "myUserId" | "winnerUserId") || v != "");
    }
    value
}

fn channel(id: &str) -> String {
    format!("rmhtype:{id}")
}

fn error(who: &Who, message: &str) {
    who.emit("rmhtype:error", &json!({ "message": message }));
}

fn to(hub: &Hub, room: &Room, event: &str, data: &Value) {
    hub.to_room(&channel(&room.id), event, data);
}

fn line(c: &Value) -> Value {
    known(json!({
        "id": c["id"], "userId": c["userId"], "userName": c["userName"], "message": c["content"],
        "timestamp": c["createdAt"], "reactions": {},
    }))
}

fn progress(room: &Room, p: &Player) -> Value {
    known(json!({
        "userId": p.user, "userName": p.name, "charsTyped": p.position, "totalChars": room.passage_len(),
        "wpm": num(round2(p.wpm)), "finished": p.finished,
    }))
}

fn snapshot(room: &Room, user: &str) -> Value {
    let typing = room.state == "TYPING";
    let players: Vec<Value> = room
        .players
        .iter()
        .map(|p| {
            known(json!({
                "userId": p.user, "userName": p.name, "avatarUrl": p.image, "isHost": p.host, "isReady": p.ready,
                "isConnected": p.connected,
            }))
        })
        .collect();
    let chat: Vec<Value> = room.chat[room.chat.len().saturating_sub(100)..].iter().map(line).collect();
    let passage = room.passage.as_ref().filter(|_| typing);
    let banned: Vec<Value> = room.banned.iter().cloned().map(known).collect();
    let racing: Vec<Value> = if typing { room.players.iter().map(|p| progress(room, p)).collect() } else { Vec::new() };
    known(json!({
        "roomCode": room.id, "hostUserId": room.host, "isPublic": room.settings.public, "status": room.state,
        "settings": {
            "difficulty": room.settings.difficulty, "passageLength": room.settings.length,
            "rounds": num(room.settings.rounds),
        },
        "bannedUsers": banned, "players": players, "chat": chat, "myUserId": user,
        "currentRound": room.round, "totalRounds": num(room.total_rounds),
        "passage": passage.map(|p| &p.1), "passageId": passage.map(|p| &p.0),
        "progress": racing, "roundResults": null, "finalResults": null,
        "countdownSeconds": (room.state == "COUNTDOWN").then_some(COUNTDOWN),
    }))
}

fn broadcast(hub: &Hub, room: &Room) {
    for p in room.players.iter().filter(|p| p.connected) {
        if let Some(socket) = hub.socket(p.sid) {
            let _ = socket.emit("rmhtype:room:state", &snapshot(room, &p.user));
        }
    }
    to(hub, room, "rmhtype:peers:waiting", &room.waiting());
}

/// Runs `then` on the room if it still waits on this timer.
fn room_after(
    hub: &Arc<Hub>,
    id: String,
    timer: u64,
    ms: u64,
    then: impl FnOnce(&Arc<Hub>, &mut State, usize) + Send + 'static,
) {
    after(hub, ms, move |hub| {
        let mut world = hub.world();
        let s = &mut world.games.rmhtype;
        if let Some(at) = s.at(&id).filter(|&at| s.rooms[at].timer == timer) {
            then(hub, s, at);
        }
    });
}

/// The challenge race a removed room was running, if it never finished: "Did not finish".
fn settle_left(hub: &Arc<Hub>, challenge: String) {
    let db = hub.db.clone();
    hub.write("rmhtype_challenge_settle", async move { store::settle(&db, &challenge, None, None).await.map(drop) });
}

fn remove_room(hub: &Arc<Hub>, s: &mut State, at: usize) {
    let room = s.rooms.remove(at);
    if !room.held.is_empty() {
        to(hub, &room, "rmhtype:peers:waiting", &Value::Null);
    }
    log::info("rmhtype_room_removed", json!({ "roomId": room.id }));
    if let Some((challenge, false)) = room.challenge {
        settle_left(hub, challenge);
    }
}

fn migrate_host(room: &mut Room) {
    let Some(next) = room.players.iter().position(|p| p.connected) else { return };
    let old = room.host.clone();
    if let Some(old) = room.player(&old) {
        old.host = false;
    }
    let next = &mut room.players[next];
    (next.host, next.ready) = (true, true);
    room.host = next.user.clone();
}

/// Stops waiting for somebody, and says whom it still waits for.
fn release(hub: &Hub, room: &mut Room, user: &str) {
    let before = room.held.len();
    room.held.retain(|h| h.0 != user);
    if room.held.len() < before {
        to(hub, room, "rmhtype:peers:waiting", &room.waiting());
    }
}

fn hold(hub: &Arc<Hub>, s: &mut State, at: usize, user: &str, name: &str) {
    let timer = s.next();
    let room = &mut s.rooms[at];
    let entry = (user.to_owned(), name.to_owned(), now() + GRACE_MS, timer);
    match room.held.iter_mut().find(|h| h.0 == user) {
        Some(held) => *held = entry,
        None => room.held.push(entry),
    }
    to(hub, room, "rmhtype:peers:waiting", &room.waiting());
    let (id, user) = (room.id.clone(), user.to_owned());
    after(hub, GRACE_MS, move |hub| {
        let mut world = hub.world();
        let s = &mut world.games.rmhtype;
        let Some(at) = s.at(&id) else { return };
        let room = &mut s.rooms[at];
        if !room.held.iter().any(|h| h.0 == user && h.3 == timer) {
            return;
        }
        room.held.retain(|h| h.0 != user);
        if room.player(&user).is_some_and(|p| !p.connected) {
            room.players.retain(|p| p.user != user);
            if room.players.is_empty() {
                remove_room(hub, s, at);
            } else {
                if room.host == user {
                    migrate_host(room);
                }
                broadcast(hub, room);
                if room.state == "TYPING" {
                    check_finished(hub, s, at);
                }
            }
        }
        let waiting = s.at(&id).map_or(Value::Null, |at| s.rooms[at].waiting());
        hub.to_room(&channel(&id), "rmhtype:peers:waiting", &waiting);
    });
}

// ─── Rounds ───

fn check_finished(hub: &Arc<Hub>, s: &mut State, at: usize) {
    let mut there = s.rooms[at].players.iter().filter(|p| p.connected).peekable();
    if there.peek().is_some() && there.all(|p| p.finished) {
        end_round(hub, s, at);
    }
}

fn round_results(room: &mut Room) -> Vec<Value> {
    let mut order: Vec<usize> =
        (0..room.players.len()).filter(|&i| room.players[i].connected || room.players[i].finished).collect();
    order.sort_by_key(|&i| {
        let p = &room.players[i];
        // "Did not finish" below everyone; then finishers, the fastest first; then the furthest.
        let by = if p.finished { p.finish_ms.unwrap_or(u64::MAX) } else { u64::MAX - p.position as u64 };
        (p.dnf.is_some(), !p.finished, by)
    });
    order
        .into_iter()
        .enumerate()
        .map(|(index, i)| {
            let p = &mut room.players[i];
            let failed = p.dnf.is_some();
            let rank = if p.finished && !failed { p.finish_rank } else { index + 1 };
            let bonus: i64 = match (failed, rank) {
                (true, _) => 0,
                (false, 1) => 500,
                (false, 2) => 300,
                (false, 3) => 150,
                _ => 50,
            };
            let score = if failed { 0 } else { (p.wpm * (p.accuracy / 100.0) * 10.0 + 0.5).floor() as i64 + bonus };
            p.score += score;
            json!({
                "userId": p.user, "userName": p.name, "rank": rank,
                "wpm": num(if failed { 0.0 } else { round2(p.wpm) }),
                "accuracy": num(if failed { 0.0 } else { round2(p.accuracy) }),
                "finishTime": p.finish_ms, "roundScore": score, "totalScore": p.score, "positionBonus": bonus,
                "reason": p.dnf,
            })
        })
        .collect()
}

struct Final {
    user: String,
    name: String,
    image: Option<String>,
    rank: usize,
    score: i64,
    wpm: f64,
    accuracy: f64,
    unranked: bool,
}

fn final_results(room: &Room) -> Vec<Final> {
    let mut order: Vec<&Player> = room.players.iter().collect();
    order.sort_by_key(|p| std::cmp::Reverse(p.score));
    let rounds = room.results.len();
    order
        .into_iter()
        .enumerate()
        .map(|(index, p)| {
            let mine: Vec<&Value> =
                room.results.iter().flat_map(|r| r.iter().filter(|row| row["userId"] == p.user.as_str())).collect();
            let average = |key: &str| {
                if rounds == 0 {
                    return 0.0;
                }
                let sum: f64 = room
                    .results
                    .iter()
                    .map(|r| r.iter().find(|row| row["userId"] == p.user.as_str()).and_then(|row| row[key].as_f64()))
                    .map(|v| v.unwrap_or(0.0))
                    .sum();
                round2(sum / rounds as f64)
            };
            Final {
                user: p.user.clone(),
                name: p.name.clone(),
                image: p.image.clone(),
                rank: index + 1,
                score: p.score,
                wpm: average("wpm"),
                accuracy: average("accuracy"),
                unranked: !mine.is_empty() && mine.iter().all(|row| !row["reason"].is_null()),
            }
        })
        .collect()
}

fn end_round(hub: &Arc<Hub>, s: &mut State, at: usize) {
    let timer = s.next();
    let room = &mut s.rooms[at];
    // The round timeout goes.
    room.timer = timer;
    let rows = round_results(room);
    room.results.push(rows.clone());
    let last = f64::from(room.round) >= room.total_rounds;
    let rankings: Vec<Value> = rows
        .iter()
        .map(|r| {
            let mut row = known(json!({
                "userId": r["userId"], "userName": r["userName"], "wpm": r["wpm"], "accuracy": r["accuracy"],
                "timeMs": r["finishTime"].as_u64().unwrap_or(0), "score": r["roundScore"], "rank": r["rank"],
            }));
            if !r["reason"].is_null() {
                row["didNotFinish"] = true.into();
                row["reason"] = r["reason"].clone();
            }
            row
        })
        .collect();
    to(
        hub,
        room,
        "rmhtype:game:roundResults",
        &json!({ "round": room.round, "rankings": rankings, "isLastRound": last }),
    );
    if !last {
        room.state = "ROUND_RESULTS";
        return room_after(hub, room.id.clone(), timer, 5_000, |hub, s, at| {
            if s.rooms[at].state == "ROUND_RESULTS" {
                start_round(hub, s, at);
            }
        });
    }
    room.state = "FINAL_RESULTS";
    let standings = final_results(room);
    let rankings: Vec<Value> = standings
        .iter()
        .map(|f| {
            known(json!({
                "userId": f.user, "userName": f.name, "wpm": num(f.wpm), "accuracy": num(f.accuracy), "timeMs": 0,
                "score": f.score, "rank": f.rank, "totalScore": f.score,
            }))
        })
        .collect();
    to(hub, room, "rmhtype:game:finalResults", &json!({ "rankings": rankings }));
    persist_match(hub, room, &standings);
}

/// The match and the profiles, then the leaderboard to the room.
fn persist_match(hub: &Arc<Hub>, room: &Room, standings: &[Final]) {
    let winner = standings.iter().find(|f| !f.unranked).map(|f| f.user.clone());
    let kept: Vec<Value> = standings
        .iter()
        .map(|f| {
            known(json!({
                "userId": f.user, "userName": f.name, "avatarUrl": f.image, "finalRank": f.rank,
                "totalScore": f.score, "avgWpm": num(f.wpm), "avgAccuracy": num(f.accuracy), "unranked": f.unranked,
            }))
        })
        .collect();
    let rounds: Vec<Value> =
        room.results.iter().map(|r| json!({ "rankings": r.iter().cloned().map(known).collect::<Vec<_>>() })).collect();
    let record = Match {
        room: room.id.clone(),
        difficulty: room.settings.difficulty,
        passage: room.passage.as_ref().map_or_else(|| "unknown".to_owned(), |p| p.0.clone()),
        length: room.settings.length,
        rounds: room.total_rounds.round() as i32,
        duration_ms: room.started.map_or(0, |at| now().saturating_sub(at) as i64),
        winner: winner.clone().filter(|w| !w.is_empty()),
        players: room.players.len() as i32,
        solo: false,
        results: known(json!({
            "standings": kept, "winnerUserId": winner, "totalRounds": num(room.total_rounds), "roundResults": rounds,
        })),
    };
    let rows: Vec<Standing> = standings
        .iter()
        .filter(|f| !f.unranked)
        .filter_map(|f| {
            let p = room.players.iter().find(|p| p.user == f.user)?;
            Some(Standing {
                user: Some(f.user.clone()).filter(|u| !u.is_empty()),
                name: f.name.clone(),
                rank: f.rank as i32,
                wpm: f.wpm,
                accuracy: f.accuracy,
                chars: p.position as i32,
                time_ms: p.finish_ms.unwrap_or(0) as i32,
                score: i32::try_from(f.score).unwrap_or(i32::MAX),
            })
        })
        .collect();
    let (hub, id, difficulty) = (hub.clone(), room.id.clone(), room.settings.difficulty);
    let inner = hub.clone();
    hub.write("rmhtype_persist_match", async move {
        store::persist(&inner, record, rows).await;
        let leaderboard = store::leaderboard(&inner.db, difficulty, 20).await?;
        let told = json!({ "leaderboard": leaderboard, "difficulty": difficulty });
        inner.to_room(&channel(&id), "rmhtype:leaderboard:data", &told);
        Ok(())
    });
}

/// Counts down to the passage, one tick a second.
fn count_down(hub: &Arc<Hub>, id: String, timer: u64, left: u32, only: Option<Sid>) {
    after(hub, 1_000, move |hub| {
        let mut world = hub.world();
        let s = &mut world.games.rmhtype;
        let Some(at) = s.at(&id).filter(|&at| s.rooms[at].timer == timer) else { return };
        if left == 1 {
            return type_now(hub, s, at, only);
        }
        let told = json!({ "seconds": left - 1 });
        match only {
            Some(sid) => {
                if let Some(socket) = hub.socket(sid) {
                    let _ = socket.emit("rmhtype:solo:countdown", &told);
                }
            }
            None => to(hub, &s.rooms[at], "rmhtype:game:countdown", &told),
        }
        count_down(hub, id, timer, left - 1, only);
    });
}

fn start_round(hub: &Arc<Hub>, s: &mut State, at: usize) {
    let timer = s.next();
    let room = &mut s.rooms[at];
    let passage = run::select(room.settings.difficulty, room.settings.length);
    room.passage = Some((passage.id, passage.text));
    room.round += 1;
    room.players.iter_mut().for_each(Player::reset);
    room.finish_order = 0;
    room.state = "COUNTDOWN";
    room.timer = timer;
    to(hub, room, "rmhtype:game:countdown", &json!({ "seconds": COUNTDOWN }));
    count_down(hub, room.id.clone(), timer, COUNTDOWN, None);
}

/// The countdown is over, for a room or for the one socket of a solo run.
fn type_now(hub: &Arc<Hub>, s: &mut State, at: usize, solo: Option<Sid>) {
    let room = &mut s.rooms[at];
    if room.state != "COUNTDOWN" {
        return;
    }
    room.state = "TYPING";
    room.started = Some(now());
    if let Some(socket) = solo.and_then(|sid| hub.socket(sid)) {
        let _ = socket.emit("rmhtype:solo:started", &room.opening);
    }
    if solo.is_none() {
        let Some((id, text)) = &room.passage else { return };
        let told = json!({ "passageId": id, "text": text, "round": room.round, "totalRounds": num(room.total_rounds) });
        to(hub, room, "rmhtype:game:passage", &told);
        // Everybody's progress in one message, five times a second.
        let (hub, id, serial, round) = (hub.clone(), room.id.clone(), room.serial, room.round);
        tokio::spawn(async move {
            let mut every = tokio::time::interval(std::time::Duration::from_millis(200));
            every.tick().await;
            loop {
                every.tick().await;
                let world = hub.world();
                let s = &world.games.rmhtype;
                let Some(room) = s.at(&id).map(|at| &s.rooms[at]) else { return };
                if room.serial != serial || room.round != round || room.state != "TYPING" {
                    return;
                }
                let all: Vec<Value> = room.players.iter().filter(|p| p.connected).map(|p| progress(room, p)).collect();
                if !all.is_empty() {
                    to(&hub, room, "rmhtype:game:progress", &Value::Array(all));
                }
            }
        });
    }
    let timer = room.timer;
    room_after(hub, room.id.clone(), timer, ROUND_TIMEOUT_MS, move |hub, s, at| {
        if s.rooms[at].state != "TYPING" {
            return;
        }
        let Some(sid) = solo else { return end_round(hub, s, at) };
        let practice = s.rooms[at].practice;
        let Some(p) = s.rooms[at].players.iter_mut().find(|p| !p.finished) else { return };
        p.finished = true;
        p.finish_ms = Some(ROUND_TIMEOUT_MS);
        if let Some(socket) = hub.socket(sid) {
            let _ = socket.emit(
                "rmhtype:solo:result",
                &json!({
                    "wpm": num(round2(p.wpm)), "accuracy": num(round2(p.accuracy)), "timeMs": ROUND_TIMEOUT_MS,
                    "timedOut": true, "ranked": false, "scorePosted": false, "practice": practice,
                }),
            );
            socket.leave(channel(&s.rooms[at].id));
        }
        s.socket_room.remove(&sid);
        remove_room(hub, s, at);
    });
}

// ─── Room management ───

fn leave(hub: &Arc<Hub>, s: &mut State, who: &Who, id: &str) {
    let user = who.user_id();
    let Some(at) = s.at(id).filter(|&at| s.rooms[at].players.iter().any(|p| p.user == user)) else {
        s.socket_room.remove(&who.sid());
        return;
    };
    s.rooms[at].players.retain(|p| p.user != user);
    who.socket.leave(channel(id));
    s.socket_room.remove(&who.sid());
    release(hub, &mut s.rooms[at], user);
    if s.rooms[at].players.is_empty() {
        return remove_room(hub, s, at);
    }
    let room = &mut s.rooms[at];
    if room.host == user {
        migrate_host(room);
    }
    broadcast(hub, room);
    if room.state == "TYPING" {
        check_finished(hub, s, at);
    }
}

fn blank_room(serial: u64, id: String, settings: Settings, host: Player) -> Room {
    Room {
        serial,
        id,
        host: host.user.clone(),
        state: "WAITING",
        total_rounds: settings.rounds,
        settings,
        players: vec![host],
        banned: Vec::new(),
        round: 0,
        passage: None,
        started: None,
        finish_order: 0,
        chat: Vec::new(),
        timer: 0,
        results: Vec::new(),
        practice: false,
        challenge: None,
        opening: Value::Null,
        held: Vec::new(),
    }
}

fn create(hub: &Arc<Hub>, who: &Who, data: &Value) {
    if !hub.allowed(who, "rmhtype:room:create") {
        return error(who, "Rate limit exceeded");
    }
    let mut world = hub.world();
    let s = &mut world.games.rmhtype;
    let mut id = room_code();
    for _ in 0..99 {
        if s.at(&id).is_none() {
            break;
        }
        id = room_code();
    }
    if s.at(&id).is_some() {
        return error(who, "Could not generate room code");
    }
    let mut settings = Settings::default();
    settings.apply(&data["settings"]);
    let room = blank_room(s.next(), id.clone(), settings, Player::new(who, true));
    who.socket.join(channel(&id));
    s.socket_room.insert(who.sid(), id.clone());
    who.emit("rmhtype:room:created", &json!({ "roomId": id }));
    who.emit("rmhtype:room:state", &snapshot(&room, who.user_id()));
    s.rooms.push(room);
    log::info("rmhtype_room_created", json!({ "roomId": id, "userId": who.user_id() }));
}

fn join(hub: &Arc<Hub>, who: &Who, data: &Value) {
    if !hub.allowed(who, "rmhtype:room:join") {
        return error(who, "Rate limit exceeded");
    }
    let given = data.get("roomCode").filter(|v| !v.is_null()).or_else(|| data.get("roomId"));
    let id = clean(given.and_then(Value::as_str).unwrap_or_default(), 16);
    if id.is_empty() {
        return error(who, "Room ID required");
    }
    let user = who.user_id();
    let mut world = hub.world();
    let s = &mut world.games.rmhtype;
    let Some(mut at) = s.at(&id) else { return error(who, "Room not found") };
    let room = &mut s.rooms[at];
    if room.banned.iter().any(|b| b["userId"] == user) {
        return who.emit("rmhtype:error", &json!({ "code": "BANNED", "message": "You are banned from this room" }));
    }
    if room.settings.password.as_deref().is_some_and(|p| p != text(data, "password")) {
        return error(who, "Incorrect password");
    }
    if let Some(p) = room.player(user) {
        (p.sid, p.connected) = (who.sid(), true);
        p.name = name_of(who);
        p.image = who.image().filter(|i| !i.is_empty());
        s.socket_room.insert(who.sid(), id.clone());
        who.socket.join(channel(&id));
        release(hub, room, user);
        broadcast(hub, room);
        who.emit("rmhtype:peers:waiting", &room.waiting());
        return;
    }
    if room.players.len() as f64 >= room.settings.max_players {
        return error(who, "Room is full");
    }
    if room.state != "WAITING" && room.state != "ROUND_RESULTS" {
        return error(who, "Game is in progress");
    }
    if let Some(old) = s.socket_room.get(&who.sid()).cloned()
        && old != id
    {
        leave(hub, s, who, &old);
        let Some(found) = s.at(&id) else { return };
        at = found;
    }
    let room = &mut s.rooms[at];
    room.players.push(Player::new(who, false));
    who.socket.join(channel(&id));
    s.socket_room.insert(who.sid(), id.clone());
    broadcast(hub, room);
    log::info("rmhtype_player_joined", json!({ "roomId": id, "userId": user }));
}

/// The events of somebody already in a room.
fn seated(hub: &Arc<Hub>, who: &Who, event: &str, data: &Value) {
    let user = who.user_id();
    let mut world = hub.world();
    let s = &mut world.games.rmhtype;
    if event == "rmhtype:room:leave" {
        if let Some(id) = s.socket_room.get(&who.sid()).cloned() {
            leave(hub, s, who, &id);
        }
        return;
    }
    let Some(at) = s.of(who.sid()) else {
        // Node answers this one even with no room.
        if event == "rmhtype:game:start" && s.socket_room.contains_key(&who.sid()) {
            error(who, "Only the host can start the game");
        }
        return;
    };
    let room = &mut s.rooms[at];
    let hosting = room.host == user;
    match event {
        "rmhtype:room:ready" => {
            if room.state != "WAITING" {
                return;
            }
            let Some(p) = room.player(user).filter(|p| !p.host) else { return };
            p.ready = !p.ready;
            broadcast(hub, room);
        }
        "rmhtype:room:kick" | "rmhtype:room:ban" | "rmhtype:room:unban" | "rmhtype:room:transfer_host" => {
            let target = text(data, "targetUserId");
            if !hosting || target.is_empty() {
                return;
            }
            if event == "rmhtype:room:unban" {
                let Some(held) = room.banned.iter().position(|b| b["userId"] == target) else { return };
                room.banned.remove(held);
                return broadcast(hub, room);
            }
            if target == user {
                return;
            }
            let Some(found) = room.players.iter().position(|p| p.user == target) else { return };
            if event == "rmhtype:room:transfer_host" {
                if !room.players[found].connected {
                    return;
                }
                if let Some(mine) = room.player(user) {
                    mine.host = false;
                }
                (room.players[found].host, room.players[found].ready) = (true, true);
                room.host = target.to_owned();
                return broadcast(hub, room);
            }
            let mut told = json!({ "roomId": room.id });
            if event == "rmhtype:room:ban" {
                if room.banned.iter().any(|b| b["userId"] == target) {
                    return;
                }
                let reason = js::trim(text(data, "reason"));
                room.banned.push(json!({
                    "userId": target, "userName": room.players[found].name, "bannedAt": now(), "bannedBy": user,
                    "reason": (!reason.is_empty()).then(|| js::head(reason, 200)),
                }));
                told["reason"] = "banned".into();
            }
            let sid = room.players[found].sid;
            if let Some(socket) = hub.socket(sid) {
                let _ = socket.emit("rmhtype:room:kicked", &told);
                socket.leave(channel(&room.id));
                s.socket_room.remove(&sid);
            }
            room.players.remove(found);
            broadcast(hub, room);
        }
        "rmhtype:room:update_settings" => {
            let raw = &data["settings"];
            if !hosting || room.state != "WAITING" || !(raw.is_object() || raw.is_array()) {
                return;
            }
            room.settings.apply(raw);
            if raw["rounds"].is_number() {
                room.total_rounds = room.settings.rounds;
            }
            broadcast(hub, room);
        }
        "rmhtype:room:chat" => {
            if !room.players.iter().any(|p| p.user == user) {
                return;
            }
            let given = data.get("message").filter(|v| !v.is_null()).or_else(|| data.get("content"));
            let content = clean(given.and_then(Value::as_str).unwrap_or_default(), 300);
            if content.is_empty() {
                return;
            }
            let at = now();
            let held = json!({
                "id": format!("{at}-{}", random36(6)), "userId": user, "userName": name_of(who), "content": content,
                "createdAt": at,
            });
            let told = line(&held);
            room.chat.push(held);
            let over = room.chat.len().saturating_sub(200);
            room.chat.drain(..over);
            to(hub, room, "rmhtype:room:chat", &told);
        }
        "rmhtype:game:start" => {
            if !hosting {
                return error(who, "Only the host can start the game");
            }
            if room.state != "WAITING" && room.state != "ROUND_RESULTS" {
                return error(who, "Cannot start game in current state");
            }
            if !room.players.iter().any(|p| p.connected) {
                return error(who, "Not enough players");
            }
            if room.state == "WAITING" {
                room.round = 0;
                room.total_rounds = room.settings.rounds;
                room.results.clear();
                room.players.iter_mut().for_each(|p| p.score = 0);
            }
            start_round(hub, s, at);
        }
        "rmhtype:game:progress" => {
            let (len, state) = (room.passage_len(), room.state);
            let Some(started) = room.started.filter(|_| state == "TYPING") else { return };
            let Some(p) = room.player(user).filter(|p| !p.finished) else { return };
            let at = now();
            let (position, errors) = run::clamp_counts(data["position"].as_f64(), data["errors"].as_f64(), len);
            let since = if p.last_progress == 0 { started } else { p.last_progress };
            p.position = run::clamp_progress(p.position, position, len, at.saturating_sub(since));
            p.errors = errors.min(p.position);
            p.last_progress = at;
            let elapsed = at.saturating_sub(started);
            if elapsed > 0 && p.position > 0 {
                p.wpm = p.position as f64 / 5.0 / (elapsed as f64 / 60_000.0);
                p.accuracy = ((p.position - p.errors) as f64 / p.position as f64 * 100.0).max(0.0);
            }
        }
        "rmhtype:game:finish" => {
            let (len, state, order) = (room.passage_len(), room.state, room.finish_order);
            let Some(started) = room.started.filter(|_| state == "TYPING") else { return };
            let Some(p) = room.player(user).filter(|p| !p.finished) else { return };
            let time = now().saturating_sub(started);
            (p.finished, p.finish_ms) = (true, Some(time));
            let figures = run::evaluate(
                len,
                data["position"].as_f64().unwrap_or(p.position as f64),
                data["errors"].as_f64().unwrap_or(p.errors as f64),
                time,
                data.get("samples"),
            );
            (p.position, p.errors) = (figures.position, figures.errors);
            match figures.reason {
                Some(reason) => (p.dnf, p.wpm, p.accuracy) = (Some(reason), 0.0, 0.0),
                None => {
                    p.finish_rank = order + 1;
                    (p.wpm, p.accuracy) = (figures.wpm, figures.accuracy.max(0.0));
                }
            }
            let mut told = known(json!({
                "userId": p.user, "userName": p.name, "wpm": num(round2(p.wpm)),
                "accuracy": num(round2(p.accuracy)), "timeMs": time, "rank": p.finish_rank,
            }));
            if let Some(reason) = figures.reason {
                told["didNotFinish"] = true.into();
                told["reason"] = reason.into();
            } else {
                room.finish_order += 1;
            }
            to(hub, room, "rmhtype:game:playerFinished", &told);
            check_finished(hub, s, at);
        }
        _ => {}
    }
}

// ─── Solo ───

async fn solo_start(hub: &Arc<Hub>, who: &Who, data: &Value) {
    if !hub.allowed(who, "rmhtype:solo:start") {
        return error(who, "Rate limit exceeded");
    }
    let user = who.user_id().to_owned();
    // Starting anything else abandons a challenge race this socket is still in: one attempt.
    {
        let mut world = hub.world();
        let s = &mut world.games.rmhtype;
        if let Some(at) = s.of(who.sid())
            && s.rooms[at].id.starts_with("solo-")
            && s.rooms[at].challenge.is_some()
        {
            who.socket.leave(channel(&s.rooms[at].id));
            s.socket_room.remove(&who.sid());
            remove_room(hub, s, at);
        }
    }
    let mut race = None;
    if let Some(wanted) = data.get("challengeId") {
        let wanted = js::head(wanted.as_str().unwrap_or_default(), 40);
        match store::claim(&hub.db, &user, wanted).await {
            Err(why) => {
                log::error("rmhtype_challenge_claim_error", json!({ "userId": user, "error": format!("{why:?}") }));
                return error(who, "Could not start the challenge");
            }
            Ok(Err((message, code))) => {
                return who.emit("rmhtype:error", &json!({ "message": message, "code": code }));
            }
            // Gone while the claim ran: it was the one attempt.
            Ok(Ok(claimed)) if !who.socket.connected() => return settle_left(hub, claimed.id),
            Ok(Ok(claimed)) => race = Some(claimed),
        }
    }
    let mut difficulty = run::difficulty(data["difficulty"].as_str());
    let length = run::length(data["passageLength"].as_str());
    let source = if race.is_some() { "standard" } else { data["source"].as_str().unwrap_or("standard") };
    let source = if ["code", "lore"].contains(&source) { source } else { "standard" };
    let topic = if race.is_none() && source == "standard" { clean(text(data, "topic"), 80) } else { String::new() };
    let mut passage = run::select(difficulty, length);
    let mut practice = false;
    if let Some((found, code)) = race.as_ref().and_then(|r| run::challenge_passage(&r.passage)) {
        difficulty = found.difficulty;
        (passage, practice) = (found, code);
    }
    let unavailable = || who.emit("rmhtype:solo:aiUnavailable", &json!({}));
    // Code, lore and written passages are practice only: nothing of theirs is ranked.
    if source == "code" {
        let (id, text) = run::snippet();
        (passage.id, passage.text, practice) = (format!("code-{id}"), text.to_owned(), true);
    } else if source == "lore" {
        match store::lore(&hub.db, length).await {
            Ok(Some((id, text))) => (passage.id, passage.text, practice) = (format!("lore-{id}"), text, true),
            Ok(None) => {}
            Err(why) => log::warn("rmhtype_lore_passage_error", json!({ "userId": user, "error": format!("{why:?}") })),
        }
        if !practice {
            unavailable();
        }
        if !who.socket.connected() {
            return;
        }
    }
    // A topic costs a paid call: signed in only, a count per account and one for the process.
    if !topic.is_empty() && user.is_empty() {
        unavailable();
    } else if !topic.is_empty() {
        let allowed = {
            let mut world = hub.world();
            let ai = &mut world.games.rmhtype.ai;
            ai.check(RULES, &format!("user:{user}"), "rmhtype:solo:ai")
                && ai.check(RULES, "global", "rmhtype:solo:ai:global")
        };
        if !allowed {
            return error(who, "Too many AI passages — try again in a minute");
        }
        who.emit("rmhtype:solo:generating", &json!({ "topic": topic }));
        if let Some(text) = store::written(&hub.db, &topic, difficulty, length).await {
            (passage.id, passage.text, practice) = (format!("ai-{}", base36(now())), text, true);
        }
        if !practice {
            unavailable();
        }
        if !who.socket.connected() {
            return;
        }
    }
    let id = format!("solo-{user}-{}", now());
    let mut world = hub.world();
    let s = &mut world.games.rmhtype;
    let settings = Settings { difficulty, length, rounds: 1.0, ..Settings::default() };
    let mut room = blank_room(s.next(), id.clone(), settings, Player::new(who, true));
    let timer = s.next();
    (room.state, room.round, room.timer, room.practice) = ("COUNTDOWN", 1, timer, practice);
    room.passage = Some((passage.id.clone(), passage.text.clone()));
    room.challenge = race.as_ref().map(|r| (r.id.clone(), false));
    if let Some(at) = s.at(&id) {
        s.rooms.remove(at);
    }
    s.rooms.push(room);
    who.socket.join(channel(&id));
    s.socket_room.insert(who.sid(), id.clone());
    who.emit("rmhtype:solo:countdown", &json!({ "seconds": COUNTDOWN }));
    let mut opening = json!({ "passage": passage.text, "passageId": passage.id });
    if let Some(r) = race {
        opening["challenge"] = json!({
            "id": r.id, "challengerName": r.challenger,
            "ghost": { "passageId": passage.id, "wpm": num(r.wpm), "timeMs": r.time_ms, "samples": r.samples },
        });
    }
    if let Some(at) = s.at(&id) {
        s.rooms[at].opening = opening;
    }
    count_down(hub, id, timer, COUNTDOWN, Some(who.sid()));
}

fn solo_finish(hub: &Arc<Hub>, who: &Who, data: &Value) {
    let user = who.user_id().to_owned();
    let mut world = hub.world();
    let s = &mut world.games.rmhtype;
    let Some(at) = s.of(who.sid()).filter(|&at| s.rooms[at].id.starts_with("solo-")) else { return };
    let room = &mut s.rooms[at];
    let (len, practice, state) = (room.passage_len(), room.practice, room.state);
    let Some(started) = room.started.filter(|_| state == "TYPING") else { return };
    let (difficulty, length) = (room.settings.difficulty, room.settings.length);
    let passage = room.passage.as_ref().map_or_else(|| "unknown".to_owned(), |p| p.0.clone());
    let Some(p) = room.player(&user).filter(|p| !p.finished) else { return };
    let time = now().saturating_sub(started);
    (p.finished, p.finish_ms) = (true, Some(time));
    let curve = data.get("samples");
    let figures = run::evaluate(
        len,
        data["position"].as_f64().unwrap_or(p.position as f64),
        data["errors"].as_f64().unwrap_or(p.errors as f64),
        time,
        curve,
    );
    (p.position, p.errors) = (figures.position, figures.errors);
    (p.wpm, p.accuracy) =
        if time > 0 && figures.position > 0 { (figures.wpm, figures.accuracy.max(0.0)) } else { (0.0, 100.0) };
    let (wpm, accuracy, name) = (p.wpm, p.accuracy, p.name.clone());
    let ranked = !practice && figures.finished && store::qualifies(wpm, accuracy);
    let mut told = json!({
        "wpm": num(round2(wpm)), "accuracy": num(round2(accuracy)), "timeMs": time, "timedOut": false,
        "ranked": ranked, "scorePosted": ranked, "practice": practice,
    });
    if let Some(reason) = figures.reason.filter(|_| !practice) {
        told["reason"] = reason.into();
    }
    who.emit("rmhtype:solo:result", &told);
    // A generated passage is practice, and a run that failed the check writes nothing.
    if !practice && figures.finished {
        let owner = Some(user.clone()).filter(|u| !u.is_empty());
        let record = Match {
            room: format!("solo-{user}-{}", now()),
            difficulty,
            passage: passage.clone(),
            length,
            rounds: 1,
            duration_ms: time as i64,
            winner: owner.clone(),
            players: 1,
            solo: true,
            results: json!({ "wpm": num(wpm), "accuracy": num(accuracy), "timeMs": time }),
        };
        let row = Standing {
            user: owner,
            name,
            rank: 1,
            wpm,
            accuracy,
            chars: figures.position as i32,
            time_ms: time as i32,
            score: (wpm * (accuracy / 100.0) * 10.0 + 0.5).floor() as i32,
        };
        let inner = hub.clone();
        hub.write("rmhtype_solo_persist", async move {
            store::persist(&inner, record, vec![row]).await;
            Ok(())
        });
    }
    // The run's curve, kept as the member's ghost on a new best of the passage.
    if !practice && figures.finished && !user.is_empty() {
        let (db, user, curve) = (hub.db.clone(), user.clone(), curve.cloned());
        hub.write("rmhtype_ghost_save", async move {
            store::save_ghost(&db, &user, &passage, len, (wpm, accuracy, time), curve.as_ref()).await
        });
    }
    // A challenge settles once, from the figures checked here; marked first, so removing the room does not.
    if let Some((challenge, done)) = &mut s.rooms[at].challenge
        && !*done
    {
        *done = true;
        let (db, challenge, socket) = (hub.db.clone(), challenge.clone(), who.socket.clone());
        hub.write("rmhtype_challenge_settle", async move {
            if let Some(settled) = store::settle(&db, &challenge, Some(&figures), Some(&user)).await? {
                let _ = socket.emit("rmhtype:solo:challengeResult", &settled);
            }
            Ok(())
        });
    }
    who.socket.leave(channel(&s.rooms[at].id));
    s.socket_room.remove(&who.sid());
    remove_room(hub, s, at);
}

pub async fn event(hub: &Arc<Hub>, who: Who, event: &str, data: Value) {
    match event {
        "rmhtype:room:create" => create(hub, &who, &data),
        "rmhtype:room:join" => join(hub, &who, &data),
        "rmhtype:room:chat" | "rmhtype:game:progress" => {
            if hub.allowed(&who, event) {
                seated(hub, &who, event, &data);
            }
        }
        "rmhtype:game:start" => {
            if !hub.allowed(&who, event) {
                return error(&who, "Rate limit exceeded");
            }
            seated(hub, &who, event, &data);
        }
        "rmhtype:solo:start" => solo_start(hub, &who, &data).await,
        "rmhtype:solo:finish" => solo_finish(hub, &who, &data),
        "rmhtype:room:browse" => {
            let world = hub.world();
            let rooms: Vec<Value> = world
                .games
                .rmhtype
                .rooms
                .iter()
                .filter(|r| {
                    r.settings.public && r.state == "WAITING" && (r.players.len() as f64) < r.settings.max_players
                })
                .map(|r| {
                    let host = r.players.iter().find(|p| p.user == r.host);
                    json!({
                        "roomId": r.id, "hostUserName": host.map_or("Unknown", |p| &p.name),
                        "playerCount": r.players.len(), "maxPlayers": num(r.settings.max_players),
                        "difficulty": r.settings.difficulty, "passageLength": r.settings.length,
                        "rounds": num(r.settings.rounds),
                    })
                })
                .collect();
            who.emit("rmhtype:room:list", &json!({ "rooms": rooms }));
        }
        "rmhtype:leaderboard:fetch" => {
            let limit = data["limit"].as_f64().unwrap_or(50.0).clamp(1.0, 100.0) as i64;
            let difficulty = run::difficulty(data["difficulty"].as_str());
            match store::leaderboard(&hub.db, difficulty, limit).await {
                Ok(leaderboard) => {
                    let told = json!({ "leaderboard": leaderboard, "difficulty": difficulty });
                    who.emit("rmhtype:leaderboard:data", &told);
                }
                Err(why) => {
                    log::error("rmhtype_leaderboard_fetch_error", json!({ "error": format!("{why:?}") }));
                    error(&who, "Failed to fetch leaderboard");
                }
            }
        }
        "rmhtype:room:leave"
        | "rmhtype:room:ready"
        | "rmhtype:room:kick"
        | "rmhtype:room:ban"
        | "rmhtype:room:unban"
        | "rmhtype:room:transfer_host"
        | "rmhtype:room:update_settings"
        | "rmhtype:game:finish" => seated(hub, &who, event, &data),
        _ => {}
    }
}

/// A solo run ends with its socket; a player in a room is waited for.
pub fn disconnect(hub: &Arc<Hub>, who: &Who) {
    let mut world = hub.world();
    let s = &mut world.games.rmhtype;
    let Some(id) = s.socket_room.remove(&who.sid()) else { return };
    let user = who.user_id();
    let Some(at) = s.at(&id) else { return };
    let room = &mut s.rooms[at];
    let Some(p) = room.player(user) else { return };
    if id.starts_with("solo-") {
        return remove_room(hub, s, at);
    }
    p.connected = false;
    let name = p.name.clone();
    broadcast(hub, room);
    if room.players.iter().all(|p| !p.connected) {
        // Nobody to wait for, but the table may all be on the same bad connection.
        if !room.held.is_empty() {
            room.held.clear();
            to(hub, room, "rmhtype:peers:waiting", &Value::Null);
        }
        let serial = room.serial;
        after(hub, 60_000, move |hub| {
            let mut world = hub.world();
            let s = &mut world.games.rmhtype;
            if let Some(at) = s.at(&id)
                && s.rooms[at].serial == serial
                && s.rooms[at].players.iter().all(|p| !p.connected)
            {
                remove_room(hub, s, at);
            }
        });
        return;
    }
    if room.host == user {
        migrate_host(room);
    }
    hold(hub, s, at, user, &name);
    if s.rooms[at].state == "TYPING" {
        check_finished(hub, s, at);
    }
}
