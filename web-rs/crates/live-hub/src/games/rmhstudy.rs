//! `server/socket-server/handlers/rmhstudy.ts`: study rooms with one shared Pomodoro timer, chat, tasks and a quiz.

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Value, json};
use site_api::fail::Fail;
use site_api::id;
use site_api::js::{self, At};
use socketioxide::socket::Sid;

use super::economy;
use super::quiz::{self, Quiz};
use super::shared::{Keyed, after, base36, clean, random36, room_code, text, user_name};
use crate::hub::{Hub, Who, now};
use crate::limit::Rule;
use crate::log;

/// The handler's rows of `SOCKET_RATE_LIMITS`: event, most, window in ms.
pub const RULES: &[Rule] = &[
    ("rmhstudy:room:create", 3, 60_000),
    ("rmhstudy:room:join", 10, 60_000),
    ("rmhstudy:room:chat", 30, 60_000),
    ("rmhstudy:timer:start", 10, 60_000),
    ("rmhstudy:task:add", 30, 60_000),
    ("rmhstudy:chat:react", 30, 60_000),
    ("rmhstudy:room:status", 30, 60_000),
    ("rmhstudy:room:settings", 60, 60_000),
    ("rmhstudy:task:toggle", 60, 60_000),
    ("rmhstudy:task:delete", 60, 60_000),
    ("rmhstudy:quiz:start", 5, 60_000),
    ("rmhstudy:quiz:answer", 60, 60_000),
    ("rmhstudy:quiz:stop", 10, 60_000),
];

/// The first part of the names of its events (`family:…`).
pub const FAMILIES: &[&str] = &["rmhstudy"];

const MAX_MEMBERS: usize = 20;
const MAX_HISTORY: usize = 200;
const MAX_TASKS: usize = 50;
const REACTIONS: [&str; 6] = ["👍", "❤️", "😂", "😮", "😢", "🔥"];

#[derive(Clone, Copy)]
struct Settings {
    work: i64,
    short: i64,
    long: i64,
    before_long: i64,
    auto_breaks: bool,
    auto_work: bool,
}

impl Settings {
    fn parse(raw: Option<&Value>) -> Settings {
        let int = |key: &str, least: i64, most: i64, or: i64| {
            raw.and_then(|r| r.get(key))
                .and_then(Value::as_f64)
                .map_or(or, |v| v.floor().clamp(least as f64, most as f64) as i64)
        };
        let flag = |key: &str, or: bool| raw.and_then(|r| r.get(key)).and_then(Value::as_bool).unwrap_or(or);
        Settings {
            work: int("workDurationMs", 60_000, 7_200_000, 1_500_000),
            short: int("shortBreakMs", 30_000, 3_600_000, 300_000),
            long: int("longBreakMs", 60_000, 7_200_000, 900_000),
            before_long: int("sessionsBeforeLongBreak", 1, 12, 4),
            auto_breaks: flag("autoStartBreaks", true),
            auto_work: flag("autoStartWork", false),
        }
    }

    fn told(&self) -> Value {
        json!({
            "workDurationMs": self.work, "shortBreakMs": self.short, "longBreakMs": self.long,
            "sessionsBeforeLongBreak": self.before_long, "autoStartBreaks": self.auto_breaks,
            "autoStartWork": self.auto_work,
        })
    }
}

struct Task {
    id: String,
    text: String,
    done: bool,
    created: u64,
}

struct Member {
    sid: Sid,
    user: String,
    name: String,
    image: Option<String>,
    connected: bool,
    status: &'static str,
    tasks: Vec<Task>,
}

struct Line {
    id: String,
    user: String,
    name: String,
    message: String,
    at: u64,
    reactions: Vec<(&'static str, Vec<String>)>,
}

impl Line {
    fn reactions(&self) -> Value {
        Value::Object(self.reactions.iter().map(|(emoji, users)| ((*emoji).to_owned(), json!(users))).collect())
    }

    fn told(&self) -> Value {
        json!({
            "id": self.id, "userId": self.user, "userName": self.name, "message": self.message,
            "timestamp": self.at, "reactions": self.reactions(),
        })
    }
}

struct Room {
    /// Tells this room from a later one of the same code.
    serial: u64,
    code: String,
    host: String,
    public: bool,
    settings: Settings,
    phase: &'static str,
    remaining: i64,
    total: i64,
    session: i64,
    total_sessions: i64,
    paused: bool,
    /// The interval that ticks, or none.
    ticker: u64,
    members: Vec<Member>,
    banned: Vec<Value>,
    chat: Vec<Line>,
    /// The quiz and the timer it waits on.
    quiz: Option<(Quiz, u64)>,
    quiz_loading: bool,
}

/// What it keeps in memory.
#[derive(Default)]
pub struct State {
    rooms: Vec<Room>,
    user_socket: HashMap<String, Sid>,
    socket_user: HashMap<Sid, String>,
    socket_room: HashMap<Sid, String>,
    grace: HashMap<String, u64>,
    by_user: Keyed,
    serial: u64,
}

impl State {
    fn next(&mut self) -> u64 {
        self.serial += 1;
        self.serial
    }

    fn at(&self, code: &str) -> Option<usize> {
        self.rooms.iter().position(|r| r.code == code)
    }

    fn user(&self, sid: Sid) -> Option<String> {
        self.socket_user.get(&sid).cloned()
    }

    /// The socket's room, by what it joined, and who it is there.
    fn seated(&self, sid: Sid) -> Option<(usize, String, String)> {
        let code = self.socket_room.get(&sid)?.clone();
        Some((self.at(&code)?, code, self.user(sid)?))
    }
}

fn channel(code: &str) -> String {
    format!("rmhstudy:{code}")
}

fn error(who: &Who, message: &str) {
    who.emit("rmhstudy:error", &json!({ "message": message }));
}

fn coded(who: &Who, message: &str, code: &str) {
    who.emit("rmhstudy:error", &json!({ "message": message, "code": code }));
}

fn to(hub: &Hub, room: &Room, event: &str, data: &Value) {
    hub.to_room(&channel(&room.code), event, data);
}

fn room_state(room: &Room, user: &str) -> Value {
    let members: Vec<Value> = room
        .members
        .iter()
        .map(|m| {
            json!({
                "userId": m.user, "userName": m.name, "avatarUrl": m.image, "isHost": m.user == room.host,
                "isConnected": m.connected, "status": m.status,
                "tasksCompleted": m.tasks.iter().filter(|t| t.done).count(), "tasksTotal": m.tasks.len(),
            })
        })
        .collect();
    let chat: Vec<Value> = room.chat[room.chat.len().saturating_sub(50)..].iter().map(Line::told).collect();
    json!({
        "roomCode": room.code, "hostUserId": room.host, "isPublic": room.public, "settings": room.settings.told(),
        "bannedUsers": room.banned,
        "timer": {
            "phase": room.phase, "remainingMs": room.remaining, "totalMs": room.total,
            "sessionNumber": room.session, "totalSessions": room.total_sessions, "isPaused": room.paused,
        },
        "members": members, "chat": chat, "myUserId": user,
    })
}

fn broadcast(hub: &Hub, room: &Room) {
    for member in room.members.iter().filter(|m| m.connected) {
        if let Some(socket) = hub.socket(member.sid) {
            let _ = socket.emit("rmhstudy:room:state", &room_state(room, &member.user));
        }
    }
}

fn tasks(who: &Who, member: &Member) {
    let tasks: Vec<Value> = member
        .tasks
        .iter()
        .map(|t| json!({ "id": t.id, "text": t.text, "completed": t.done, "createdAt": t.created }))
        .collect();
    who.emit("rmhstudy:task:list", &json!({ "tasks": tasks }));
}

fn present(room: &Room) -> Vec<String> {
    room.members.iter().filter(|m| m.connected).map(|m| m.user.clone()).collect()
}

fn make_id() -> String {
    format!("st_{}{}", random36(8), base36(now()))
}

// ─── Quiz ───

fn end_quiz(hub: &Hub, room: &mut Room, notify: bool) {
    let Some((mut quiz, _)) = room.quiz.take() else { return };
    if notify {
        to(hub, room, "rmhstudy:quiz:end", &quiz.end());
    }
}

/// Runs `then` on the room if its quiz still waits on this timer.
fn quiz_after(hub: &Arc<Hub>, code: String, timer: u64, ms: u64, then: fn(&Arc<Hub>, &mut State, usize)) {
    after(hub, ms, move |hub| {
        let mut world = hub.world();
        let s = &mut world.games.rmhstudy;
        if let Some(at) = s.at(&code)
            && s.rooms[at].quiz.as_ref().is_some_and(|(_, held)| *held == timer)
        {
            then(hub, s, at);
        }
    });
}

fn open_question(hub: &Arc<Hub>, s: &mut State, at: usize) {
    let timer = s.next();
    let room = &mut s.rooms[at];
    let Some((quiz, held)) = &mut room.quiz else { return };
    *held = timer;
    quiz_after(hub, room.code.clone(), timer, quiz.deadline.saturating_sub(now()), reveal_question);
    hub.to_room(&channel(&room.code), "rmhstudy:quiz:question", &quiz.question());
}

fn reveal_question(hub: &Arc<Hub>, s: &mut State, at: usize) {
    let timer = s.next();
    let room = &mut s.rooms[at];
    let Some((quiz, held)) = &mut room.quiz else { return };
    if quiz.phase != "question" {
        return;
    }
    *held = timer;
    let view = quiz.reveal();
    hub.to_room(&channel(&room.code), "rmhstudy:quiz:reveal", &view);
    quiz_after(hub, room.code.clone(), timer, quiz::REVEAL_MS, |hub, s, at| {
        let room = &mut s.rooms[at];
        let here = present(room);
        let Some((quiz, _)) = &mut room.quiz else { return };
        if quiz.advance(here, now()) {
            open_question(hub, s, at);
        } else {
            end_quiz(hub, room, true);
        }
    });
}

fn quiz_member_gone(hub: &Arc<Hub>, s: &mut State, at: usize, user: &str) {
    let room = &mut s.rooms[at];
    let here = present(room);
    let Some((quiz, _)) = &mut room.quiz else { return };
    quiz.remove(user);
    if quiz.phase == "question" && quiz.all_answered(&here) {
        reveal_question(hub, s, at);
    }
}

// ─── Timer ───

fn timer_told(room: &Room) -> Value {
    json!({
        "phase": room.phase, "remainingMs": room.remaining, "totalMs": room.total,
        "sessionNumber": room.session, "totalSessions": room.total_sessions,
    })
}

fn phase_ms(room: &Room, phase: &str) -> i64 {
    match phase {
        "working" => room.settings.work,
        "short_break" => room.settings.short,
        "long_break" => room.settings.long,
        _ => 0,
    }
}

fn start_interval(hub: &Arc<Hub>, s: &mut State, at: usize) {
    let ticker = s.next();
    s.rooms[at].ticker = ticker;
    let (hub, code) = (hub.clone(), s.rooms[at].code.clone());
    tokio::spawn(async move {
        let mut every = tokio::time::interval(std::time::Duration::from_secs(1));
        every.tick().await;
        loop {
            every.tick().await;
            let mut world = hub.world();
            let s = &mut world.games.rmhstudy;
            let Some(at) = s.at(&code).filter(|&at| s.rooms[at].ticker == ticker) else { return };
            tick(&hub, s, at);
        }
    });
}

fn tick(hub: &Arc<Hub>, s: &mut State, at: usize) {
    let room = &mut s.rooms[at];
    if room.paused || room.phase == "idle" {
        room.ticker = 0;
        return;
    }
    room.remaining -= 1000;
    if room.remaining <= 0 {
        room.remaining = 0;
        return complete_phase(hub, s, at);
    }
    to(hub, room, "rmhstudy:timer:tick", &timer_told(room));
}

fn complete_phase(hub: &Arc<Hub>, s: &mut State, at: usize) {
    let room = &mut s.rooms[at];
    let done = room.phase;
    let next = match done {
        "working" if room.session >= room.settings.before_long => "long_break",
        "working" => "short_break",
        _ => "working",
    };
    if next == "working" {
        end_quiz(hub, room, true);
    }
    if done == "working" {
        persist_work(hub, room);
    }
    if done == "short_break" || done == "long_break" {
        persist_break(hub, room, room.total - room.remaining);
        if done == "long_break" {
            room.session = 0;
        }
    }
    to(
        hub,
        room,
        "rmhstudy:timer:phaseComplete",
        &json!({ "completedPhase": done, "nextPhase": next, "sessionNumber": room.session }),
    );
    log::info("rmhstudy_phase_complete", json!({ "roomCode": room.code, "completedPhase": done, "nextPhase": next }));
    let auto = if next == "working" { room.settings.auto_work } else { room.settings.auto_breaks };
    if auto {
        return transition(hub, s, at, next);
    }
    room.ticker = 0;
    room.phase = next;
    room.total = phase_ms(room, next);
    room.remaining = room.total;
    room.paused = true;
    if next == "working" {
        room.session += 1;
    }
    to(hub, room, "rmhstudy:timer:paused", &json!({ "phase": room.phase, "remainingMs": room.remaining }));
}

fn transition(hub: &Arc<Hub>, s: &mut State, at: usize, phase: &'static str) {
    let room = &mut s.rooms[at];
    if phase == "working" {
        end_quiz(hub, room, true);
        room.session += 1;
    }
    room.total = phase_ms(room, phase);
    room.phase = phase;
    room.remaining = room.total;
    room.paused = false;
    start_interval(hub, s, at);
    let room = &s.rooms[at];
    to(hub, room, "rmhstudy:timer:tick", &timer_told(room));
}

// ─── Database ───

fn persist_work(hub: &Arc<Hub>, room: &Room) {
    let (focus, sessions) = (room.settings.work as i32, room.session as i32);
    for member in &room.members {
        economy::award(hub, &member.user, 15, None);
        let (inner, user, code) = (hub.clone(), member.user.clone(), room.code.clone());
        hub.write(
            "rmhstudy_db_persist_session",
            async move { persist_member(&inner, &user, &code, focus, sessions).await },
        );
    }
}

/// The streak counts days in the member's own zone, from the profile as it was before this session.
async fn persist_member(hub: &Hub, user: &str, code: &str, focus: i32, sessions: i32) -> Result<(), Fail> {
    let at = At::now();
    let previous = hub
        .db
        .one(
            "live.study.previous",
            r#"with p as (select "currentStreak", "longestStreak", "lastStudyDate",
                 coalesce((select name from pg_timezone_names where lower(name) = lower("timeZone") limit 1), 'UTC') z
                 from "rmhstudy_profile" where "userId" = $1)
               select "currentStreak", "longestStreak", (($2::timestamp at time zone 'UTC') at time zone z)::date
                 - (("lastStudyDate" at time zone 'UTC') at time zone z)::date from p"#,
            &[&user, &at],
        )
        .await?;
    let (current, longest, gap): (i32, i32, Option<i32>) = match previous {
        Some(row) => (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?),
        None => (0, 0, None),
    };
    let current = match gap {
        None => 1,
        Some(gap) if gap <= 0 => current.max(1),
        Some(1) => current + 1,
        Some(_) => 1,
    };
    let longest = longest.max(current);
    let (new_profile, new_session, focus_total) = (id::cuid(), id::cuid(), i64::from(focus));
    let Some(profile) = hub
        .db
        .one(
            "live.study.profile",
            r#"insert into "rmhstudy_profile" (id, "userId", "totalFocusTimeMs", "sessionsCompleted", "currentStreak",
                 "longestStreak", "lastStudyDate", "updatedAt") values ($1, $2, $3, 1, $4, $5, $6, $6)
               on conflict ("userId") do update set
                 "totalFocusTimeMs" = "rmhstudy_profile"."totalFocusTimeMs" + $3,
                 "sessionsCompleted" = "rmhstudy_profile"."sessionsCompleted" + 1,
                 "currentStreak" = $4, "longestStreak" = $5, "lastStudyDate" = $6, "updatedAt" = $6
               returning id"#,
            &[&new_profile, &user, &focus_total, &current, &longest, &at],
        )
        .await?
    else {
        return Ok(());
    };
    let profile: String = profile.try_get(0)?;
    let began = At(at.0 - i64::from(focus));
    hub.db
        .all(
            "live.study.session",
            r#"insert into "rmhstudy_session" (id, "profileId", "userId", "roomId", "focusTimeMs", "breakTimeMs",
                 "sessionsInRun", "startedAt", "endedAt") values ($1, $2, $3, $4, $5, 0, $6, $7, $8)"#,
            &[&new_session, &profile, &user, &code, &focus, &sessions, &began, &at],
        )
        .await?;
    Ok(())
}

/// A break that ended is added to the work session it followed, if there was one in the last two hours.
fn persist_break(hub: &Arc<Hub>, room: &Room, ran: i64) {
    if ran <= 0 {
        return;
    }
    let since = At(At::now().0 - 7_200_000);
    for member in &room.members {
        let (inner, user, code, ran) = (hub.clone(), member.user.clone(), room.code.clone(), ran as i32);
        hub.write("rmhstudy_db_persist_break", async move {
            inner
                .db
                .all(
                    "live.study.break",
                    r#"update "rmhstudy_session" set "breakTimeMs" = $4 where id = (select id from "rmhstudy_session"
                         where "userId" = $1 and "roomId" = $2 and "breakTimeMs" = 0 and "endedAt" >= $3
                         order by "startedAt" desc limit 1)"#,
                    &[&user, &code, &since, &ran],
                )
                .await
                .map(drop)
        });
    }
}

/// The member's zone, for their streak; a missing or unknown one changes nothing.
fn remember_zone(hub: &Arc<Hub>, user: &str, raw: &str) {
    if raw.is_empty() || js::len(raw) > 40 {
        return;
    }
    let (inner, user, zone) = (hub.clone(), user.to_owned(), raw.to_owned());
    hub.write("rmhstudy_db_persist_timezone", async move {
        let row = id::cuid();
        inner
            .db
            .all(
                "live.study.zone",
                r#"insert into "rmhstudy_profile" (id, "userId", "timeZone", "updatedAt")
                   select $1, $2, $3, $4 where exists (select 1 from pg_timezone_names where lower(name) = lower($3))
                   on conflict ("userId") do update set "timeZone" = $3, "updatedAt" = $4"#,
                &[&row, &user, &zone, &At::now()],
            )
            .await
            .map(drop)
    });
}

// ─── Rooms ───

fn remove_player(hub: &Arc<Hub>, s: &mut State, user: &str, code: &str) {
    let Some(at) = s.at(code) else { return };
    if let Some(member) = s.rooms[at].members.iter().find(|m| m.user == user) {
        s.socket_user.remove(&member.sid);
        s.socket_room.remove(&member.sid);
    }
    s.rooms[at].members.retain(|m| m.user != user);
    s.user_socket.remove(user);
    s.grace.remove(user);
    if s.rooms[at].members.is_empty() {
        s.rooms.remove(at);
        log::info("rmhstudy_room_deleted", json!({ "roomCode": code }));
        return;
    }
    // The host leaving ends the quiz they started; anyone else leaving is just out of it.
    if s.rooms[at].host == user {
        end_quiz(hub, &mut s.rooms[at], true);
    } else {
        quiz_member_gone(hub, s, at, user);
    }
    let room = &mut s.rooms[at];
    if room.host == user
        && let Some(next) = room.members.iter().find(|m| m.connected).or_else(|| room.members.first())
    {
        room.host = next.user.clone();
    }
    broadcast(hub, room);
}

fn seat(hub: &Arc<Hub>, s: &mut State, who: &Who, at: usize, member: Member) {
    let code = s.rooms[at].code.clone();
    let user = member.user.clone();
    let members = &mut s.rooms[at].members;
    match members.iter().position(|m| m.user == user) {
        Some(held) => members[held] = member,
        None => members.push(member),
    }
    s.user_socket.insert(user.clone(), who.sid());
    s.socket_user.insert(who.sid(), user);
    s.socket_room.insert(who.sid(), code.clone());
    who.socket.join(channel(&code));
    broadcast(hub, &s.rooms[at]);
}

fn create_room(
    hub: &Arc<Hub>,
    s: &mut State,
    who: &Who,
    name: String,
    settings: Settings,
    public: bool,
    fixed: Option<&str>,
) {
    let user = who.user_id().to_owned();
    if let Some(old) = s.socket_room.get(&who.sid()).cloned() {
        remove_player(hub, s, &user, &old);
    }
    let mut code = fixed.map_or_else(room_code, str::to_owned);
    for _ in 0..20 {
        if fixed.is_some() || s.at(&code).is_none() {
            break;
        }
        code = room_code();
    }
    let room = Room {
        serial: s.next(),
        code: code.clone(),
        host: user.clone(),
        public,
        settings,
        phase: "idle",
        remaining: 0,
        total: 0,
        session: 0,
        total_sessions: settings.before_long,
        paused: false,
        ticker: 0,
        members: Vec::new(),
        banned: Vec::new(),
        chat: Vec::new(),
        quiz: None,
        quiz_loading: false,
    };
    let at = match s.at(&code) {
        Some(at) => {
            s.rooms[at] = room;
            at
        }
        None => {
            s.rooms.push(room);
            s.rooms.len() - 1
        }
    };
    let member = Member {
        sid: who.sid(),
        user: user.clone(),
        name,
        image: who.image(),
        connected: true,
        status: "idle",
        tasks: Vec::new(),
    };
    seat(hub, s, who, at, member);
    log::info("rmhstudy_room_created", json!({ "roomCode": code, "userId": user }));
}

fn chosen_name(who: &Who, data: &Value) -> String {
    let given = text(data, "userName");
    if !js::trim(given).is_empty() {
        return user_name(given);
    }
    if who.name().is_empty() { "Player".to_owned() } else { who.name().to_owned() }
}

fn code_of(data: &Value) -> String {
    js::trim(&text(data, "roomCode").to_uppercase()).to_owned()
}

async fn join(hub: &Arc<Hub>, who: &Who, data: &Value) {
    if !hub.allowed(who, "rmhstudy:room:join") {
        return error(who, "Rate limited. Please wait before joining.");
    }
    let code = code_of(data);
    let user = who.user_id().to_owned();
    let name = chosen_name(who, data);
    if code.is_empty() || user.is_empty() {
        return error(who, "Missing roomCode or not authenticated");
    }
    let match_id: String = {
        let mut world = hub.world();
        let s = &mut world.games.rmhstudy;
        match s.at(&code) {
            Some(at) => return enter(hub, s, who, at, name, data),
            None => js::head(text(data, "matchId"), 40).to_owned(),
        }
    };
    if match_id.is_empty() {
        return error(who, "Room not found");
    }
    open_match(hub, who, &code, &match_id, name).await;
}

fn enter(hub: &Arc<Hub>, s: &mut State, who: &Who, mut at: usize, name: String, data: &Value) {
    let (user, code) = (who.user_id().to_owned(), s.rooms[at].code.clone());
    let room = &s.rooms[at];
    if room.banned.iter().any(|b| b["userId"] == user.as_str()) {
        return who.emit("rmhstudy:error", &json!({ "code": "BANNED", "message": "You are banned from this room" }));
    }
    if room.members.len() >= MAX_MEMBERS && !room.members.iter().any(|m| m.user == user) {
        return error(who, "Room is full");
    }
    if let Some(old) = s.socket_room.get(&who.sid()).cloned()
        && old != code
    {
        remove_player(hub, s, &user, &old);
        let Some(found) = s.at(&code) else { return };
        at = found;
    }
    s.grace.remove(&user);
    if let Some(old) = s.user_socket.get(&user).copied()
        && old != who.sid()
    {
        s.socket_user.remove(&old);
        s.socket_room.remove(&old);
    }
    remember_zone(hub, &user, text(data, "timeZone"));
    let held = s.rooms[at].members.iter_mut().find(|m| m.user == user);
    let (status, kept) = held.map_or(("idle", Vec::new()), |m| (m.status, std::mem::take(&mut m.tasks)));
    let member =
        Member { sid: who.sid(), user: user.clone(), name, image: who.image(), connected: true, status, tasks: kept };
    seat(hub, s, who, at, member);
    let room = &s.rooms[at];
    if let Some((quiz, _)) = &room.quiz {
        who.emit("rmhstudy:quiz:state", &json!({ "quiz": quiz.snapshot(&user) }));
    }
    if let Some(member) = room.members.iter().find(|m| m.user == user) {
        tasks(who, member);
    }
    log::info("rmhstudy_player_joined", json!({ "roomCode": code, "userId": user }));
}

/// A body-doubling match's room, opened by one of the pair inside the session's window.
async fn open_match(hub: &Arc<Hub>, who: &Who, code: &str, match_id: &str, name: String) {
    let row = hub
        .db
        .one(
            "live.study.match",
            r#"select "roomCode", "lengthMin", "startsAt", "endsAt", "userAId", "userBId" from "study_buddy_match"
               where id = $1"#,
            &[&match_id],
        )
        .await;
    type Match = (String, i32, At, At, String, String);
    let found: Result<Option<Match>, Fail> = row.and_then(|row| {
        row.map(|r| Ok((r.try_get(0)?, r.try_get(1)?, r.try_get(2)?, r.try_get(3)?, r.try_get(4)?, r.try_get(5)?)))
            .transpose()
    });
    let found = match found {
        Ok(found) => found,
        Err(why) => {
            log::error("rmhstudy_match_room_failed", json!({ "roomCode": code, "err": format!("{why:?}") }));
            return error(who, "Could not open your study room.");
        }
    };
    let user = who.user_id();
    let Some((_, minutes, starts, ends, _, _)) = found.filter(|m| m.0 == code && (m.4 == user || m.5 == user)) else {
        return error(who, "Room not found");
    };
    let at = At::now().0;
    if at < starts.0 - 300_000 {
        return error(who, "Your study session has not opened yet. Come back a few minutes before it starts.");
    }
    if at > ends.0 {
        return error(who, "This study session has ended.");
    }
    // The partner may have opened it while the match was read.
    if hub.world().games.rmhstudy.at(code).is_some() {
        return Box::pin(join(hub, who, &json!({ "roomCode": code }))).await;
    }
    let settings = Settings::parse(Some(&json!({
        "workDurationMs": i64::from(minutes) * 60_000, "sessionsBeforeLongBreak": 1,
    })));
    let mut world = hub.world();
    create_room(hub, &mut world.games.rmhstudy, who, name, settings, false, Some(code));
}

async fn chat(hub: &Arc<Hub>, who: &Who, data: &Value) {
    if !hub.allowed(who, "rmhstudy:room:chat") {
        return error(who, "Rate limited. Slow down chat messages.");
    }
    let code = code_of(data);
    let message = clean(text(data, "message"), 300);
    if code.is_empty() || message.is_empty() {
        return;
    }
    let (user, name) = {
        let world = hub.world();
        let s = &world.games.rmhstudy;
        let Some(at) = s.at(&code) else { return };
        let Some(user) = s.user(who.sid()) else { return };
        let Some(member) = s.rooms[at].members.iter().find(|m| m.user == user) else { return };
        (user, member.name.clone())
    };
    if hub.restricted(&user).await {
        let message = "This is restricted on your account. See Settings, Account status";
        return coded(who, message, "FEATURE_RESTRICTED");
    }
    let mut world = hub.world();
    let s = &mut world.games.rmhstudy;
    let Some(at) = s.at(&code) else { return };
    let room = &mut s.rooms[at];
    let line = Line { id: make_id(), user, name, message, at: now(), reactions: Vec::new() };
    let told = line.told();
    room.chat.push(line);
    let over = room.chat.len().saturating_sub(MAX_HISTORY);
    room.chat.drain(..over);
    to(hub, room, "rmhstudy:room:chat", &told);
}

async fn start_quiz(hub: &Arc<Hub>, who: &Who, data: &Value) {
    if !hub.allowed(who, "rmhstudy:quiz:start") {
        return coded(who, "Rate limited.", "RATE_LIMITED");
    }
    let deck = js::head(text(data, "deckId"), 64).to_owned();
    let count = data.get("count").and_then(Value::as_f64).filter(|n| [5.0, 10.0, 15.0].contains(n));
    let (code, serial, user, count) = {
        let mut world = hub.world();
        let s = &mut world.games.rmhstudy;
        let Some((at, code, user)) = s.seated(who.sid()) else {
            return coded(who, "Room not found", "ROOM_NOT_FOUND");
        };
        let room = &mut s.rooms[at];
        if room.host != user {
            return coded(who, "Only the host can run a quiz", "NOT_HOST");
        }
        if room.phase == "working" {
            return coded(who, "A quiz can run only on a break", "QUIZ_REFUSED");
        }
        if room.quiz.is_some() || room.quiz_loading {
            return coded(who, "A quiz is already running", "QUIZ_REFUSED");
        }
        let Some(count) = count.filter(|_| !deck.is_empty()) else {
            return coded(who, "Pick a deck and 5, 10 or 15 questions", "INVALID_PAYLOAD");
        };
        room.quiz_loading = true;
        (code, room.serial, user, count as usize)
    };
    let confirmed = data.get("confirmPrivate") == Some(&Value::Bool(true));
    let loaded = quiz::load(&hub.db, &user, &deck, confirmed).await;
    let mut world = hub.world();
    let s = &mut world.games.rmhstudy;
    let Some(at) = s.at(&code).filter(|&at| s.rooms[at].serial == serial) else { return };
    let room = &mut s.rooms[at];
    room.quiz_loading = false;
    let (title, cards) = match loaded {
        Err(why) => {
            log::error("rmhstudy_quiz_start_failed", json!({ "roomCode": code, "err": format!("{why:?}") }));
            return coded(who, "Could not start the quiz.", "QUIZ_REFUSED");
        }
        Ok(_) if room.host != user || room.phase == "working" || room.quiz.is_some() => return,
        Ok(Err(refusal)) => return coded(who, refusal, "QUIZ_REFUSED"),
        Ok(Ok(deck)) => deck,
    };
    let Some(quiz) = Quiz::new(title, &cards, count, present(room), now()) else {
        return coded(who, "This deck needs at least four different answers to make a quiz", "QUIZ_REFUSED");
    };
    log::info("rmhstudy_quiz_started", json!({ "roomCode": code, "questions": quiz.len() }));
    room.quiz = Some((quiz, 0));
    open_question(hub, s, at);
}

/// The host's hold on the timer: the room, after the refusals every timer event shares.
fn hosted(s: &State, who: &Who, code: &str) -> Option<usize> {
    let Some(at) = s.at(code) else {
        error(who, "Room not found");
        return None;
    };
    if s.user(who.sid()).is_none_or(|user| s.rooms[at].host != user) {
        error(who, "Only the host can control the timer");
        return None;
    }
    Some(at)
}

fn timer(hub: &Arc<Hub>, who: &Who, event: &str, data: &Value) {
    if !hub.allowed(who, "rmhstudy:timer:start") {
        return error(who, "Rate limited.");
    }
    let code = code_of(data);
    let mut world = hub.world();
    let s = &mut world.games.rmhstudy;
    let Some(at) = hosted(s, who, &code) else { return };
    let (idle, paused) = (s.rooms[at].phase == "idle", s.rooms[at].paused);
    let resume = |hub: &Arc<Hub>, s: &mut State| {
        s.rooms[at].paused = false;
        start_interval(hub, s, at);
        to(hub, &s.rooms[at], "rmhstudy:timer:tick", &timer_told(&s.rooms[at]));
    };
    match event {
        "start" if idle => transition(hub, s, at, "working"),
        "start" if paused => resume(hub, s),
        "start" => error(who, "Timer is already running"),
        "pause" if idle || paused => error(who, "Timer is not running"),
        "pause" => {
            let room = &mut s.rooms[at];
            room.paused = true;
            room.ticker = 0;
            to(hub, room, "rmhstudy:timer:paused", &json!({ "phase": room.phase, "remainingMs": room.remaining }));
        }
        "resume" if !paused || idle => error(who, "Timer is not paused"),
        "resume" => resume(hub, s),
        "skip" if idle => error(who, "Nothing to skip"),
        "skip" => {
            s.rooms[at].ticker = 0;
            s.rooms[at].remaining = 0;
            complete_phase(hub, s, at);
        }
        _ => {
            let room = &mut s.rooms[at];
            (room.ticker, room.phase, room.paused) = (0, "idle", false);
            (room.remaining, room.total, room.session) = (0, 0, 0);
            room.total_sessions = room.settings.before_long;
            to(hub, room, "rmhstudy:timer:reset", &json!({}));
            broadcast(hub, room);
        }
    }
}

/// `withinRateLimit`: charged to the socket and, once it sits in a room, to the account.
fn within(hub: &Arc<Hub>, who: &Who, event: &str) -> bool {
    if !hub.allowed(who, event) {
        return false;
    }
    let mut world = hub.world();
    let s = &mut world.games.rmhstudy;
    let Some(user) = s.user(who.sid()) else { return true };
    s.by_user.check(RULES, &user, event)
}

fn task(hub: &Arc<Hub>, who: &Who, event: &str, data: &Value) {
    let charged = if event == "rmhstudy:task:add" { hub.allowed(who, event) } else { within(hub, who, event) };
    if !charged {
        return error(who, "Rate limited.");
    }
    let code = code_of(data);
    let wanted = text(data, "taskId");
    let added = clean(text(data, "text"), 200);
    let add = event == "rmhstudy:task:add";
    if code.is_empty() || if add { added.is_empty() } else { wanted.is_empty() } {
        return;
    }
    let mut world = hub.world();
    let s = &mut world.games.rmhstudy;
    let Some(at) = s.at(&code) else { return };
    let Some(user) = s.user(who.sid()) else { return };
    let Some(member) = s.rooms[at].members.iter_mut().find(|m| m.user == user) else { return };
    if add {
        if member.tasks.len() >= MAX_TASKS {
            return error(who, "Task limit reached");
        }
        member.tasks.push(Task { id: make_id(), text: added, done: false, created: now() });
    } else {
        let Some(found) = member.tasks.iter().position(|t| t.id == wanted) else { return };
        if event == "rmhstudy:task:toggle" {
            member.tasks[found].done = !member.tasks[found].done;
        } else {
            member.tasks.remove(found);
        }
    }
    tasks(who, member);
    broadcast(hub, &s.rooms[at]);
}

fn react(hub: &Arc<Hub>, who: &Who, data: &Value) {
    if !within(hub, who, "rmhstudy:chat:react") {
        return error(who, "Rate limited.");
    }
    let message = text(data, "messageId");
    let emoji = REACTIONS.iter().find(|e| **e == text(data, "emoji"));
    let Some(&emoji) = emoji.filter(|_| !message.is_empty() && js::len(message) <= 64) else { return };
    let mut world = hub.world();
    let s = &mut world.games.rmhstudy;
    let Some((at, _, user)) = s.seated(who.sid()) else { return };
    let room = &mut s.rooms[at];
    let Some(line) = room.chat.iter_mut().find(|l| l.id == message) else { return };
    let held = line.reactions.iter().position(|r| r.0 == emoji).unwrap_or_else(|| {
        line.reactions.push((emoji, Vec::new()));
        line.reactions.len() - 1
    });
    let users = &mut line.reactions[held].1;
    match users.iter().position(|u| *u == user) {
        Some(mine) => {
            users.remove(mine);
        }
        None => users.push(user),
    }
    line.reactions.retain(|r| !r.1.is_empty());
    let told = json!({ "messageId": message, "reactions": line.reactions() });
    to(hub, room, "rmhstudy:chat:reaction", &told);
}

/// What only the host may do to another member, and the quiz's answer and stop.
fn moderate(hub: &Arc<Hub>, who: &Who, event: &str, data: &Value) {
    let mut world = hub.world();
    let s = &mut world.games.rmhstudy;
    let Some((at, code, user)) = s.seated(who.sid()) else { return };
    let room = &mut s.rooms[at];
    if event == "rmhstudy:quiz:answer" {
        let Some(name) = room.members.iter().find(|m| m.user == user).map(|m| m.name.clone()) else { return };
        let here = present(room);
        let Some((quiz, _)) = &mut room.quiz else { return };
        if !quiz.answer(&user, &name, data.get("choice"), now()) {
            return;
        }
        who.emit("rmhstudy:quiz:state", &json!({ "quiz": quiz.snapshot(&user) }));
        if quiz.all_answered(&here) {
            reveal_question(hub, s, at);
        }
        return;
    }
    if event == "rmhstudy:quiz:stop" {
        if room.quiz.is_none() {
            return;
        }
        if room.host != user {
            return coded(who, "Only the host can stop the quiz", "NOT_HOST");
        }
        return end_quiz(hub, room, true);
    }
    let target = text(data, "targetUserId").to_owned();
    if room.host != user || target.is_empty() {
        return;
    }
    if event == "rmhstudy:room:unban" {
        let Some(held) = room.banned.iter().position(|b| b["userId"] == target.as_str()) else { return };
        room.banned.remove(held);
        return broadcast(hub, room);
    }
    if target == user {
        return;
    }
    let Some(member) = room.members.iter().find(|m| m.user == target) else { return };
    if event == "rmhstudy:room:transfer_host" {
        if member.connected {
            room.host = target;
            broadcast(hub, room);
        }
        return;
    }
    let mut kicked = json!({ "roomCode": code });
    if event == "rmhstudy:room:ban" {
        if room.banned.iter().any(|b| b["userId"] == target.as_str()) {
            return;
        }
        let reason = js::trim(text(data, "reason"));
        room.banned.push(json!({
            "userId": target, "userName": member.name, "bannedAt": now(), "bannedBy": user,
            "reason": (!reason.is_empty()).then(|| js::head(reason, 200)),
        }));
        kicked["reason"] = "banned".into();
    }
    if let Some(sid) = s.user_socket.get(&target).copied()
        && let Some(socket) = hub.socket(sid)
    {
        let _ = socket.emit("rmhstudy:room:kicked", &kicked);
        socket.leave(channel(&code));
        s.socket_room.remove(&sid);
        s.socket_user.remove(&sid);
    }
    s.rooms[at].members.retain(|m| m.user != target);
    s.user_socket.remove(&target);
    s.grace.remove(&target);
    quiz_member_gone(hub, s, at, &target);
    broadcast(hub, &s.rooms[at]);
    log::info("rmhstudy_member_removed", json!({ "roomCode": code, "targetUserId": target, "hostUserId": user }));
}

pub async fn event(hub: &Arc<Hub>, who: Who, event: &str, data: Value) {
    match event {
        "rmhstudy:room:create" => {
            if !hub.allowed(&who, event) {
                return error(&who, "Rate limited. Please wait before creating another room.");
            }
            // Who they are comes from their session alone, never from the payload.
            if who.user_id().is_empty() {
                return error(&who, "Not authenticated");
            }
            let public = data.get("isPublic").and_then(Value::as_bool).unwrap_or(false);
            let settings = Settings::parse(data.get("settings"));
            let mut world = hub.world();
            let name = chosen_name(&who, &data);
            create_room(hub, &mut world.games.rmhstudy, &who, name, settings, public, None);
        }
        "rmhstudy:room:join" => join(hub, &who, &data).await,
        "rmhstudy:room:leave" => {
            let mut world = hub.world();
            let s = &mut world.games.rmhstudy;
            let mut code = code_of(&data);
            if code.is_empty() {
                code = s.socket_room.get(&who.sid()).cloned().unwrap_or_default();
            }
            if code.is_empty() {
                return;
            }
            if let Some(user) = s.user(who.sid()) {
                remove_player(hub, s, &user, &code);
            }
            who.socket.leave(channel(&code));
        }
        "rmhstudy:room:chat" => chat(hub, &who, &data).await,
        "rmhstudy:chat:react" => react(hub, &who, &data),
        "rmhstudy:room:settings" => {
            if !within(hub, &who, event) {
                return error(&who, "Rate limited.");
            }
            let code = code_of(&data);
            if code.is_empty() {
                return;
            }
            let mut world = hub.world();
            let s = &mut world.games.rmhstudy;
            let Some(at) = s.at(&code) else { return error(&who, "Room not found") };
            if s.user(who.sid()).is_none_or(|user| s.rooms[at].host != user) {
                return error(&who, "Only the host can change settings");
            }
            let room = &mut s.rooms[at];
            if room.phase != "idle" {
                return error(&who, "Settings can only be changed while timer is idle");
            }
            let raw = data.get("settings");
            room.settings = Settings::parse(raw);
            room.total_sessions = room.settings.before_long;
            if let Some(public) = raw.and_then(|r| r.get("isPublic")).and_then(Value::as_bool) {
                room.public = public;
            }
            broadcast(hub, room);
        }
        "rmhstudy:room:status" => {
            if !within(hub, &who, event) {
                return;
            }
            let code = code_of(&data);
            let status = ["studying", "break", "idle", "away"].into_iter().find(|v| *v == text(&data, "status"));
            let Some(status) = status.filter(|_| !code.is_empty()) else { return };
            let mut world = hub.world();
            let s = &mut world.games.rmhstudy;
            let Some(at) = s.at(&code) else { return };
            let Some(user) = s.user(who.sid()) else { return };
            let Some(member) = s.rooms[at].members.iter_mut().find(|m| m.user == user) else { return };
            member.status = status;
            broadcast(hub, &s.rooms[at]);
        }
        "rmhstudy:timer:start"
        | "rmhstudy:timer:pause"
        | "rmhstudy:timer:resume"
        | "rmhstudy:timer:skip"
        | "rmhstudy:timer:reset" => timer(hub, &who, event.rsplit(':').next().unwrap_or_default(), &data),
        "rmhstudy:task:add" | "rmhstudy:task:toggle" | "rmhstudy:task:delete" => task(hub, &who, event, &data),
        "rmhstudy:room:browse" => {
            let world = hub.world();
            let rooms: Vec<Value> = world
                .games
                .rmhstudy
                .rooms
                .iter()
                .filter(|r| r.public && !r.members.is_empty())
                .map(|r| {
                    let host = r.members.iter().find(|m| m.user == r.host);
                    json!({
                        "roomCode": r.code, "hostUserName": host.map_or("Unknown", |m| &m.name),
                        "memberCount": r.members.len(), "maxMembers": MAX_MEMBERS, "timerPhase": r.phase,
                        "workDurationMs": r.settings.work,
                    })
                })
                .collect();
            who.emit("rmhstudy:room:browse_result", &json!({ "rooms": rooms }));
        }
        "rmhstudy:quiz:start" => start_quiz(hub, &who, &data).await,
        "rmhstudy:quiz:answer" | "rmhstudy:quiz:stop" => {
            if hub.allowed(&who, event) {
                moderate(hub, &who, event, &data);
            }
        }
        "rmhstudy:room:kick" | "rmhstudy:room:ban" | "rmhstudy:room:unban" | "rmhstudy:room:transfer_host" => {
            moderate(hub, &who, event, &data);
        }
        _ => {}
    }
}

/// The member stays, shown as away, for the grace period.
pub fn disconnect(hub: &Arc<Hub>, who: &Who) {
    let mut world = hub.world();
    let s = &mut world.games.rmhstudy;
    let Some((at, code, user)) = s.seated(who.sid()) else { return };
    let Some(member) = s.rooms[at].members.iter_mut().find(|m| m.user == user) else { return };
    member.connected = false;
    s.socket_user.remove(&who.sid());
    s.socket_room.remove(&who.sid());
    broadcast(hub, &s.rooms[at]);
    let wait = s.next();
    s.grace.insert(user.clone(), wait);
    let ms = std::env::var("SOCKET_GRACE_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(120_000);
    after(hub, ms, move |hub| {
        let mut world = hub.world();
        let s = &mut world.games.rmhstudy;
        if s.grace.get(&user) != Some(&wait) {
            return;
        }
        s.grace.remove(&user);
        let gone = s.at(&code).is_some_and(|at| s.rooms[at].members.iter().any(|m| m.user == user && !m.connected));
        if gone {
            remove_player(hub, s, &user, &code);
        }
    });
}
