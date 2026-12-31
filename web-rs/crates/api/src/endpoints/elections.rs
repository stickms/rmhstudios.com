//! RMH Elections, what of it needs no results feed (`lib/elections`): watch rooms, the live chat and its stream,
//! friends' leagues (made, listed, joined and left) and the election markets. A room's code is the key to it.
//!
//! Node's still: whatever reads the results snapshot (`source.server.ts`) or another source.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use http::{Method, StatusCode, header};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use tokio::sync::OnceCell;
use tokio_postgres::Row;

use crate::App;
use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json as Any};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::{Json, Reply};
use crate::stream;
use crate::valid::{self, No, object};
use crate::zone::Zone;

const CREATE_ROOM: Limit = Limit::new("elections:room:create", 6.0, 3_600_000);
const SAY: Limit = Limit::new("elections:chat", 8.0, 20_000);
const REACT: Limit = Limit::new("elections:react", 20.0, 10_000);
const LISTEN: Limit = Limit::new("elections:chat:stream", 20.0, 60_000);

const REACTIONS: [&str; 8] = ["🔥", "😮", "😂", "😡", "👏", "🗳️", "💙", "❤️"];
const LAYOUTS: [&str; 5] = ["1", "2h", "2v", "3l", "4"];
const OFFICES: [&str; 4] = ["president", "senate", "governor", "house"];
const FOLLOWS: [&str; 5] = ["off", "major", "calls", "closings", "all"];
const STATES: &str = "AL AK AZ AR CA CO CT DE DC FL GA HI ID IL IN IA KS KY LA ME MD MA MI MN MS MO MT NE NV NH NJ \
                      NM NY NC ND OH OK OR PA RI SC SD TN TX UT VT VA WA WV WI WY";
const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const HISTORY: usize = 100;

pub fn endpoints() -> Vec<Endpoint> {
    let rooms = "/api/elections/rooms";
    let room = "/api/elections/rooms/$code";
    let league = "/api/elections/leagues/$code";
    vec![
        endpoint(Method::GET, rooms, public_rooms)
            .for_whom(Who::Unasked)
            .limit(READ)
            .cached(Cached::public(5).shared(10))
            .etag(false)
            .not_micro(),
        endpoint(Method::POST, rooms, create_room).limit(CREATE_ROOM),
        endpoint(Method::GET, room, one_room).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::PATCH, room, update_room).limit(WRITE),
        endpoint(Method::DELETE, room, delete_room).limit(WRITE),
        endpoint(Method::POST, "/api/elections/chat", say).limit(SAY),
        endpoint(Method::DELETE, "/api/elections/chat", unsay).limit(WRITE),
        endpoint(Method::POST, "/api/elections/chat/react", react).limit(REACT),
        endpoint(Method::GET, "/api/elections/chat/stream", listen).for_whom(Who::Unasked),
        endpoint(Method::GET, "/api/elections/leagues", my_leagues).limit(READ),
        endpoint(Method::POST, "/api/elections/leagues", create_league).limit(WRITE),
        endpoint(Method::POST, league, join).limit(WRITE),
        endpoint(Method::DELETE, league, leave).limit(WRITE),
        endpoint(Method::GET, "/api/elections/markets", markets)
            .for_whom(Who::Unasked)
            .limit(READ)
            .cached(Cached::public(10).shared(15))
            .etag(false)
            .not_micro(),
    ]
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

const DONE: Done = Done { ok: true };

fn refused(status: u16, error: &str) -> Result<Reply, Fail> {
    Ok(Reply::error(status, error))
}

fn created<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    let mut reply = Reply::json(value)?;
    reply.status = StatusCode::CREATED;
    Ok(reply)
}

/* ── election days (`calendar.ts`) ───────────────────────────────────────── */

/// The Tuesday after the first Monday of November.
fn general_day(year: i64) -> String {
    let first = At::parse(&format!("{year}-11-01")).map_or(0, |at| at.0 / 86_400_000);
    // 1970-01-01 was a Thursday.
    let weekday = (first + 4).rem_euclid(7);
    format!("{year}-11-{:02}", 2 + (8 - weekday) % 7)
}

struct Day {
    date: String,
    year: i64,
    /// Neither a presidential nor a midterm day.
    other: bool,
}

fn cycle_year(year: f64) -> Option<i64> {
    let whole = year.fract() == 0.0 && (2020.0..=2100.0).contains(&year);
    Some(year as i64).filter(|year| whole && year % 2 == 0)
}

/// `parseDay`: an even year from 2020, its election day, or any day of 2000 to 2100.
fn parse_day(raw: &str) -> Option<Day> {
    if let Some(year) = cycle_year(js::number(js::head(raw, 4))) {
        let date = general_day(year);
        if js::len(raw) == 4 || raw == date {
            return Some(Day { date, year, other: false });
        }
    }
    let shaped = raw.len() == 10
        && raw.bytes().enumerate().all(|(at, b)| if matches!(at, 4 | 7) { b == b'-' } else { b.is_ascii_digit() });
    if !shaped {
        return None;
    }
    let part = |from: usize, to: usize| raw[from..to].parse::<i64>().ok();
    let (year, month, day) = (part(0, 4)?, part(5, 7)?, part(8, 10)?);
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => 28 + i64::from(leap),
        _ => return None,
    };
    if !(2000..=2100).contains(&year) || !(1..=days).contains(&day) {
        return None;
    }
    let is_general = year % 2 == 0 && year >= 2020 && raw == general_day(year);
    Some(Day { date: raw.to_owned(), year, other: !is_general })
}

/// `roomExpiry`: four days after the day starts in New York.
async fn expiry(app: &App, date: &str) -> Result<At, Fail> {
    let midnight = At::parse(date).ok_or_else(|| Fail::broke("a day that is none"))?;
    let zone = Zone::find(app, "America/New_York").await?.ok_or_else(|| Fail::broke("no New York"))?;
    Ok(zone.wall_to_utc(app, midnight.0).await?.plus(4 * 86_400_000))
}

/* ── stream links (`streams.ts`, `lib/rmhtube/media.ts`) ─────────────────── */

/// Whether `parseEmbed` takes it: a YouTube video or a Twitch channel or video.
fn embeddable(raw: &str) -> bool {
    if js::len(raw) > 300 {
        return false;
    }
    let Ok(url) = url::Url::parse(js::trim(raw)) else { return false };
    if !matches!(url.scheme(), "http" | "https") {
        return false;
    }
    let host = url.host_str().unwrap_or_default();
    let host = host.strip_prefix("www.").unwrap_or(host).to_ascii_lowercase();
    let path = url.path();
    let query = |name: &str| url.query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.into_owned());
    let video = |id: &str| id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    let channel =
        |name: &str| (3..=25).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    let number = |id: &str| (3..=12).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit());
    match host.as_str() {
        "youtu.be" => video(path.split('/').find(|part| !part.is_empty()).unwrap_or_default()),
        "youtube.com" | "m.youtube.com" | "music.youtube.com" | "youtube-nocookie.com" => {
            if path == "/watch" || path == "/watch/" {
                return video(&query("v").unwrap_or_default());
            }
            let rest = ["/embed/", "/v/", "/shorts/", "/live/", "/watch/"].iter().find_map(|p| path.strip_prefix(p));
            rest.is_some_and(|rest| video(rest.split('/').next().unwrap_or_default()))
        }
        "twitch.tv" | "go.twitch.tv" | "player.twitch.tv" => {
            if host == "player.twitch.tv" {
                if query("channel").is_some_and(|name| channel(&name)) {
                    return true;
                }
                let id = query("video").unwrap_or_default();
                return number(id.strip_prefix('v').unwrap_or(&id));
            }
            let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
            match parts.as_slice() {
                ["videos", id, ..] => number(id),
                [name] => channel(name),
                _ => false,
            }
        }
        _ => false,
    }
}

/* ── a room's screen (`room-config.ts`) ──────────────────────────────────── */

#[derive(Serialize, Clone)]
struct Pane {
    id: String,
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    follow: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    office: Option<&'static str>,
}

impl Pane {
    fn bare(id: &str, kind: &'static str) -> Pane {
        Pane { id: id.to_owned(), kind, url: None, follow: None, state: None, office: None }
    }

    /// `paneSchema`.
    fn read(value: &Any) -> Result<Pane, No> {
        let f = object(value)?;
        let kind = f.must("kind", valid::one_of(&["stream", "race", "graph", "map", "wire", "chat", "events"]))?;
        let mut pane = Pane::bare(f.must("id", valid::text(1..=24))?, kind);
        let office = || Ok::<_, No>(f.maybe("office", valid::one_of(&OFFICES))?.unwrap_or("senate"));
        let state = || {
            let state = f.nullable("state", |value| {
                let state = valid::text(2..=2)(value)?;
                STATES.split_whitespace().any(|known| known == state).then(|| state.to_owned()).ok_or(No)
            })?;
            Ok::<_, No>(state.flatten())
        };
        match kind {
            "stream" => pane.url = Some(f.maybe("url", valid::text(0..=300))?.unwrap_or_default().to_owned()),
            "race" | "graph" => {
                pane.follow = Some(f.maybe("follow", valid::one_of(&FOLLOWS))?.unwrap_or("off"));
                pane.state = Some(state()?);
                pane.office = Some(office()?);
            }
            "map" => pane.office = Some(office()?),
            "wire" => pane.state = Some(state()?),
            _ => {}
        }
        Ok(pane)
    }
}

#[derive(Serialize)]
struct Config {
    layout: &'static str,
    panes: Vec<Pane>,
}

fn panes_of(layout: &str) -> usize {
    match layout {
        "1" => 1,
        "2h" | "2v" => 2,
        "3l" => 3,
        _ => 4,
    }
}

fn defaults() -> Vec<Pane> {
    let stream = Pane { url: Some(String::new()), ..Pane::bare("p1", "stream") };
    let race = Pane { follow: Some("major"), state: Some(None), office: Some("senate"), ..Pane::bare("p2", "race") };
    vec![stream, race, Pane::bare("p3", "chat")]
}

/// `sanitizeRoomConfig`.
fn sanitize(raw: &Any) -> Config {
    let given = raw.get("layout").and_then(Any::as_str);
    let layout = LAYOUTS.iter().find(|known| Some(**known) == given).copied().unwrap_or("3l");
    let mut panes: Vec<Pane> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut streams = 0;
    for value in raw.get("panes").and_then(Any::as_array).unwrap_or_default().iter().take(4) {
        let Ok(mut pane) = Pane::read(value) else { continue };
        if seen.contains(&pane.id) {
            pane.id = format!("{}-{}", pane.id, panes.len());
        }
        if pane.kind == "stream" {
            streams += 1;
            if streams > 4 {
                continue;
            }
            pane.url = pane.url.map(|url| if embeddable(&url) { url } else { String::new() });
        }
        seen.insert(pane.id.clone());
        panes.push(pane);
    }
    let need = panes_of(layout);
    let mut fallbacks = defaults();
    fallbacks.push(Pane::bare("p4", "events"));
    for pane in fallbacks {
        if panes.len() >= need {
            break;
        }
        if seen.insert(pane.id.clone()) {
            panes.push(pane);
        }
    }
    while panes.len() < need {
        panes.push(Pane::bare(&format!("x{}", panes.len()), "events"));
    }
    panes.truncate(4);
    Config { layout, panes }
}

/// `validateRoomConfig`, with its own words.
fn validate(raw: &Any) -> Result<Config, &'static str> {
    if raw.as_object().is_none() && raw.as_array().is_none() {
        return Err("config must be an object");
    }
    if !raw.get("layout").and_then(Any::as_str).is_some_and(|layout| LAYOUTS.contains(&layout)) {
        return Err("unknown layout");
    }
    let panes = raw.get("panes").and_then(Any::as_array).filter(|panes| (1..=4).contains(&panes.len()));
    let Some(panes) = panes else { return Err("1–4 panes") };
    for value in panes {
        let Ok(pane) = Pane::read(value) else { return Err("invalid pane") };
        if pane.url.is_some_and(|url| !url.is_empty() && !embeddable(&url)) {
            return Err("stream link is not an embeddable YouTube or Twitch link");
        }
    }
    Ok(sanitize(raw))
}

/// `describeConfig`: "2 streams · race · chat".
fn describe(config: &Any) -> String {
    let mut counts: Vec<(&str, u32)> = Vec::new();
    for pane in config.get("panes").and_then(Any::as_array).unwrap_or_default().iter().take(4) {
        let Some(kind) = pane.get("kind").and_then(Any::as_str) else { continue };
        match counts.iter_mut().find(|(known, _)| *known == kind) {
            Some((_, n)) => *n += 1,
            None => counts.push((kind, 1)),
        }
    }
    let said: Vec<String> =
        counts.iter().map(|(kind, n)| if *n > 1 { format!("{n} {kind}s") } else { (*kind).to_owned() }).collect();
    said.join(" · ")
}

/* ── rooms (`rooms.server.ts`) ───────────────────────────────────────────── */

#[derive(Serialize)]
struct Owner {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

struct Room {
    code: String,
    name: String,
    visibility: String,
    date: String,
    config: Any,
    owner_id: String,
    owner: Option<Owner>,
    expires: At,
}

const ROOM: &str = r#"select r.code, r.name, r.visibility::text, r."electionDate", r.config, r."ownerId",
    r."expiresAt", u.id, coalesce(p."displayName", u.name, u.username), u.handle,
    coalesce(p."customImage", u.image) from election_room r left join "user" u on u.id = r."ownerId"
    left join user_profile p on p."userId" = u.id"#;

impl Room {
    fn read(row: &Row) -> Result<Room, Fail> {
        let owner_id: String = row.try_get(5)?;
        let owner = match row.try_get::<_, Option<String>>(7)? {
            Some(_) => Some(Owner {
                id: owner_id.clone(),
                name: row.try_get(8)?,
                handle: row.try_get(9)?,
                image: row.try_get(10)?,
            }),
            None => None,
        };
        let config: js::Json = row.try_get(4)?;
        Ok(Room {
            code: row.try_get(0)?,
            name: row.try_get(1)?,
            visibility: row.try_get(2)?,
            date: row.try_get(3)?,
            config,
            owner_id,
            owner,
            expires: row.try_get(6)?,
        })
    }

    fn view(self, viewer: Option<&str>) -> View {
        View {
            mine: viewer == Some(self.owner_id.as_str()),
            code: self.code,
            name: self.name,
            visibility: self.visibility,
            election_date: self.date,
            config: sanitize(&self.config),
            owner: self.owner,
            expires_at: self.expires,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct View {
    code: String,
    name: String,
    visibility: String,
    election_date: String,
    config: Config,
    owner: Option<Owner>,
    mine: bool,
    expires_at: At,
}

#[derive(Serialize)]
struct OneRoom {
    room: View,
}

fn is_code(code: &str) -> bool {
    code.len() == 8 && code.bytes().all(|b| CODE_ALPHABET.contains(&b))
}

/// A live room. One that is over is gone.
async fn find_room(app: &App, code: &str) -> Result<Option<Room>, Fail> {
    if !is_code(code) {
        return Ok(None);
    }
    let sql = format!("{ROOM} where r.code = $1");
    let row = app.db.one("electionRoom.byCode", &sql, &[&code]).await?;
    let room = row.map(|row| Room::read(&row)).transpose()?;
    Ok(room.filter(|room| room.expires > At::now()))
}

fn new_code() -> Result<String, Fail> {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).map_err(Fail::broke)?;
    // 32 letters: every byte gives each the same chance.
    Ok(bytes.iter().map(|b| char::from(CODE_ALPHABET[usize::from(b % 32)])).collect())
}

struct Cycle(String);

impl Input for Cycle {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.text("cycle", 0..=10)?.map(|cycle| Cycle(cycle.to_owned())).ok_or(Invalid::Query)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    code: String,
    name: String,
    election_date: String,
    owner: Option<Owner>,
    summary: String,
}

#[derive(Serialize)]
struct Rooms {
    rooms: Vec<Listed>,
}

async fn public_rooms(ctx: Ctx, Cycle(cycle): Cycle) -> Result<Reply, Fail> {
    let Some(day) = parse_day(&cycle) else { return refused(400, "Unknown election") };
    let now = At::now();
    let app = ctx.app.clone();
    tokio::spawn(async move {
        let sql = r#"delete from election_room where "expiresAt" <= $1"#;
        let _ = app.db.all("electionRoom.sweep", sql, &[&now]).await;
    });
    let sql = format!(
        r#"{ROOM} where r.visibility::text = 'PUBLIC' and r."electionDate" = $1 and r."expiresAt" > $2
        order by r."createdAt" desc, r.id asc limit 30"#
    );
    let mut rooms = Vec::new();
    for row in ctx.db.all("electionRoom.public", &sql, &[&day.date, &now]).await? {
        let room = Room::read(&row)?;
        rooms.push(Listed {
            summary: describe(&room.config),
            code: room.code,
            name: room.name,
            election_date: room.date,
            owner: room.owner,
        });
    }
    Reply::json(&Rooms { rooms })
}

/// `name`, `visibility` and `config` of a room, as a body has them.
struct Change {
    name: Option<String>,
    visibility: Option<&'static str>,
    config: Option<Any>,
}

impl Change {
    fn of(body: &Any) -> Result<Change, No> {
        let f = object(body)?;
        Ok(Change {
            name: f.maybe("name", valid::trimmed(2..=60))?.map(str::to_owned),
            visibility: f.maybe("visibility", valid::one_of(&["PUBLIC", "PRIVATE"]))?,
            config: f.get("config").cloned(),
        })
    }
}

impl Input for Change {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Change::of(given.body)?)
    }
}

struct NewRoom {
    name: String,
    visibility: &'static str,
    cycle: String,
    config: Option<Any>,
}

impl Input for NewRoom {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let change = Change::of(given.body)?;
        let cycle = object(given.body)?.must("cycle", valid::text(0..=10))?.to_owned();
        let (Some(name), Some(visibility)) = (change.name, change.visibility) else { return Err(Invalid::Body) };
        Ok(NewRoom { name, visibility, cycle, config: change.config })
    }
}

async fn create_room(ctx: Ctx, wanted: NewRoom) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let Some(day) = parse_day(&wanted.cycle) else { return refused(400, "Unknown election") };
    let config = match &wanted.config {
        Some(raw) => match validate(raw) {
            Ok(config) => Some(config),
            Err(why) => return refused(422, why),
        },
        None => None,
    };
    let now = At::now();
    let sql = r#"select count(*) from election_room where "ownerId" = $1 and "expiresAt" > $2"#;
    let active: i64 = match ctx.db.one("electionRoom.mine", sql, &[&me, &now]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    if active >= 10 {
        return refused(429, "You can have 10 active rooms at a time. Delete one first.");
    }
    let expires = expiry(&ctx.app, &day.date).await?;
    if expires <= now {
        return refused(422, "That election is over.");
    }
    let config = config.unwrap_or_else(|| Config { layout: "3l", panes: defaults() });
    let config = js::Json::parse(&js::stringify(&config)?).ok_or_else(|| Fail::broke("a config that is no JSON"))?;
    for _ in 0..5 {
        let code = new_code()?;
        let sql = r#"insert into election_room (id, code, name, visibility, "ownerId", "electionDate", config,
            "expiresAt", "updatedAt") values ($1, $2, $3, $4::text::"ElectionRoomVisibility", $5, $6, $7, $8, $9)
            on conflict (code) do nothing returning id"#;
        let args: [&dyn crate::db::Arg; 9] =
            [&id::cuid(), &code, &wanted.name, &wanted.visibility, &me, &day.date, &config, &expires, &now];
        if ctx.db.one("electionRoom.create", sql, &args).await?.is_none() {
            continue;
        }
        let room = find_room(&ctx.app, &code).await?.ok_or_else(|| Fail::broke("a room that was not written"))?;
        return created(&OneRoom { room: room.view(Some(&me)) });
    }
    refused(503, "Could not allocate a room code. Try again.")
}

async fn one_room(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let code = ctx.param("code").to_uppercase();
    let Some(room) = find_room(&ctx.app, &code).await? else { return refused(404, "Room not found.") };
    let viewer = ctx.member().map(|user| user.id.clone());
    let reply = Reply::json(&OneRoom { room: room.view(viewer.as_deref()) })?;
    Ok(reply.header(header::CACHE_CONTROL, "private, no-store"))
}

async fn update_room(ctx: Ctx, change: Change) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let code = ctx.param("code").to_uppercase();
    if !is_code(&code) {
        return refused(404, "Room not found.");
    }
    let config = match &change.config {
        Some(raw) => match validate(raw) {
            Ok(config) => Some(config),
            Err(why) => return refused(422, why),
        },
        None => None,
    };
    let Some(room) = find_room(&ctx.app, &code).await? else { return refused(404, "Room not found.") };
    if room.owner_id != me {
        return refused(403, "Only the host can change this room.");
    }
    let stored = match &config {
        Some(config) => js::Json::parse(&js::stringify(config)?),
        None => None,
    };
    let sql = r#"update election_room set name = coalesce($2, name),
        visibility = coalesce($3::text::"ElectionRoomVisibility", visibility), config = coalesce($4, config),
        "updatedAt" = $5 where code = $1 returning id"#;
    let args: [&dyn crate::db::Arg; 5] = [&code, &change.name, &change.visibility, &stored, &At::now()];
    ctx.db.one("electionRoom.update", sql, &args).await?.ok_or_else(|| Fail::broke("the room is gone"))?;
    let room = find_room(&ctx.app, &code).await?.ok_or_else(|| Fail::broke("the room is gone"))?;
    let view = room.view(Some(&me));
    if config.is_some() {
        let key = format!("room:{code}");
        ring(&ctx.app, &key).await;
        ctx.bus.publish(CHAT, &key, &ConfigSaid { kind: "config", config: &view.config }).await;
    }
    Reply::json(&OneRoom { room: view })
}

async fn delete_room(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let code = ctx.param("code").to_uppercase();
    let Some(room) = find_room(&ctx.app, &code).await? else { return refused(404, "Room not found.") };
    if room.owner_id != me && !ctx.is_admin() {
        return refused(403, "Only the host can delete this room.");
    }
    let sql = "delete from election_room where code = $1 returning id";
    ctx.db.one("electionRoom.delete", sql, &[&code]).await?.ok_or_else(|| Fail::broke("the room is gone"))?;
    Reply::json(&DONE)
}

/* ── the chat (`chat.server.ts`, `chat.ts`) ──────────────────────────────── */

const CHAT: &str = "elections-chat";

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Message {
    id: String,
    room: String,
    user_id: String,
    name: String,
    handle: Option<String>,
    image: Option<String>,
    text: String,
    at: i64,
}

#[derive(Serialize)]
struct MessageSaid<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    msg: &'a Message,
}

#[derive(Serialize)]
struct ReactionSaid {
    #[serde(rename = "type")]
    kind: &'static str,
    emoji: &'static str,
    at: i64,
}

#[derive(Serialize)]
struct ConfigSaid<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    config: &'a Config,
}

#[derive(Serialize)]
struct Gone<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    id: &'a str,
}

/// Anything said on the channel.
#[derive(Deserialize)]
struct Said {
    #[serde(rename = "type")]
    kind: String,
    msg: Option<Message>,
    id: Option<String>,
    emoji: Option<String>,
    at: Option<i64>,
    config: Option<Box<RawValue>>,
}

type Ring = Arc<Mutex<VecDeque<Message>>>;

static RINGS: LazyLock<Mutex<HashMap<String, Arc<OnceCell<Ring>>>>> = LazyLock::new(Mutex::default);

/// `ensureRoom`: the last messages of a channel, kept by each process from the first time it is asked of.
async fn ring(app: &Arc<App>, room: &str) -> Ring {
    let cell = RINGS.lock().unwrap_or_else(PoisonError::into_inner).entry(room.to_owned()).or_default().clone();
    cell.get_or_init(|| async {
        let ring = Ring::default();
        let mut heard = app.bus.subscribe(CHAT, room).await;
        let kept = ring.clone();
        tokio::spawn(async move {
            while let Some(message) = heard.next().await {
                let Ok(said) = serde_json::from_slice::<Said>(&message) else { continue };
                let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
                match (said.kind.as_str(), said.msg, said.id) {
                    ("msg", Some(msg), _) => {
                        kept.push_back(msg);
                        while kept.len() > HISTORY {
                            kept.pop_front();
                        }
                    }
                    ("del", _, Some(id)) => {
                        if let Some(at) = kept.iter().position(|msg| msg.id == id) {
                            kept.remove(at);
                        }
                    }
                    _ => {}
                }
            }
        });
        ring
    })
    .await
    .clone()
}

struct Channel {
    key: String,
    room: Option<String>,
}

/// `resolveChannel`: a room by its code, else an election day's main room.
async fn channel(app: &App, cycle: &str, room: Option<&str>) -> Result<Option<Channel>, Fail> {
    if let Some(room) = room.filter(|room| !room.is_empty()) {
        let code = room.to_uppercase();
        let found = find_room(app, &code).await?;
        return Ok(found.map(|_| Channel { key: format!("room:{code}"), room: Some(code) }));
    }
    Ok(parse_day(cycle).map(|day| Channel { key: day.date, room: None }))
}

fn unknown() -> Result<Reply, Fail> {
    refused(404, "Unknown election or room")
}

/// Where a body or a query says which channel.
struct Where {
    cycle: String,
    room: Option<String>,
}

impl Where {
    fn of(body: &Any) -> Result<Where, No> {
        let f = object(body)?;
        Ok(Where {
            cycle: f.must("cycle", valid::text(0..=10))?.to_owned(),
            room: f.maybe("room", valid::text(0..=12))?.map(str::to_owned),
        })
    }

    fn asked(given: &Given<'_>) -> Result<Where, Invalid> {
        Ok(Where {
            cycle: given.query.text("cycle", 0..=10)?.ok_or(Invalid::Query)?.to_owned(),
            room: given.query.text("room", 0..=12)?.map(str::to_owned),
        })
    }
}

impl Input for Where {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Where::asked(&given)
    }
}

struct Line(Where, String);

impl Input for Line {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let text = object(given.body)?.must("text", valid::text(1..=1000))?.to_owned();
        Ok(Line(Where::of(given.body)?, text))
    }
}

fn word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

/// A word, a dot however it is spelled, and an ending that addresses have.
fn has_domain(text: &[u8]) -> bool {
    const ENDINGS: &str = "com net org io co gg ly tv me xyz ru cn app dev info biz us vote gov link click top site \
                           online shop live news";
    let label = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-';
    let boundary = |at: usize| {
        let before = at > 0 && word(text[at - 1]);
        before != text.get(at).is_some_and(|c| word(*c))
    };
    let mut starts = false;
    for end in 0..text.len() {
        if !label(text[end]) {
            starts = false;
            continue;
        }
        starts = starts || boundary(end);
        if !starts {
            continue;
        }
        let after = &text[end + 1..];
        for space in [0, 1] {
            if space == 1 && after.first() != Some(&b' ') {
                continue;
            }
            for dot in [".", "[dot]", "(dot)", " dot "] {
                let Some(rest) = after[space..].strip_prefix(dot.as_bytes()) else { continue };
                let rest = rest.strip_prefix(b" ").unwrap_or(rest);
                let ends = ENDINGS.split_whitespace().any(|ending| {
                    rest.strip_prefix(ending.as_bytes()).is_some_and(|more| !more.first().is_some_and(|c| word(*c)))
                });
                if ends {
                    return true;
                }
            }
        }
    }
    false
}

fn has_link(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let at_start = |needle: &str| lower.match_indices(needle).any(|(at, _)| at == 0 || !word(lower.as_bytes()[at - 1]));
    ["https://", "http://", "www."].iter().any(|needle| lower.contains(needle))
        || has_domain(lower.as_bytes())
        || at_start("t.me/")
        || at_start("bit.ly")
}

/// `sanitizeChatText`, with the words of each refusal.
fn clean_line(raw: &str) -> Result<String, &'static str> {
    let visible: String = raw
        .chars()
        .filter(|c| {
            !matches!(c, '\0'..='\u{8}' | '\u{b}'..='\u{1f}' | '\u{7f}' | '\u{200b}'..='\u{200f}'
                | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
        })
        .collect();
    let mut text = String::new();
    let (mut last, mut run) = (None, 0);
    for c in js::one_line(&visible).chars() {
        run = if last == Some(c) { run + 1 } else { 1 };
        last = Some(c);
        // Six or more of one character become three.
        if run == 6 {
            for _ in 0..2 {
                text.pop();
            }
        }
        if run < 6 {
            text.push(c);
        }
    }
    let text = js::trim(&text).to_owned();
    if text.is_empty() {
        Err("Say something first.")
    } else if js::len(&text) > 280 {
        Err("Keep it under 280 characters.")
    } else if has_link(&text) {
        Err("No links in election chat — it keeps scams and fake results sites out.")
    } else {
        Ok(text)
    }
}

/// `randomUUID`.
fn uuid() -> Result<String, Fail> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).map_err(Fail::broke)?;
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let hex: String = b.iter().map(|byte| format!("{byte:02x}")).collect();
    Ok([&hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..]].join("-"))
}

/// `z.string().uuid()`.
fn is_uuid(text: &str) -> bool {
    let bytes = text.as_bytes();
    let shaped = bytes.len() == 36
        && bytes
            .iter()
            .enumerate()
            .all(|(at, b)| if matches!(at, 8 | 13 | 18 | 23) { *b == b'-' } else { b.is_ascii_hexdigit() });
    let versioned = shaped && matches!(bytes[14], b'1'..=b'8') && matches!(bytes[19] | 0x20, b'8' | b'9' | b'a' | b'b');
    versioned || text == "00000000-0000-0000-0000-000000000000" || text == "ffffffff-ffff-ffff-ffff-ffffffffffff"
}

#[derive(Serialize)]
struct Posted {
    id: String,
}

async fn say(ctx: Ctx, Line(at, text): Line) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let Some(channel) = channel(&ctx.app, &at.cycle, at.room.as_deref()).await? else { return unknown() };
    let text = match clean_line(&text) {
        Ok(text) => text,
        Err(why) => return refused(422, why),
    };
    let sql = r#"select coalesce(p."displayName", u.name, u.username, 'Member'), u.handle,
        coalesce(p."customImage", u.image) from "user" u left join user_profile p on p."userId" = u.id
        where u.id = $1"#;
    let Some(row) = ctx.db.one("user.display", sql, &[&me]).await? else { return refused(401, "Unauthorized") };
    ring(&ctx.app, &channel.key).await;
    let message = Message {
        id: uuid()?,
        room: channel.key.clone(),
        user_id: me,
        name: js::stored(&row.try_get::<_, String>(0)?, 40),
        handle: row.try_get(1)?,
        image: row.try_get(2)?,
        text,
        at: At::now().0,
    };
    ctx.bus.publish(CHAT, &channel.key, &MessageSaid { kind: "msg", msg: &message }).await;
    Reply::json(&Posted { id: message.id })
}

struct Unsay(Where, String);

impl Input for Unsay {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let id = given.query.last("id").filter(|id| is_uuid(id)).ok_or(Invalid::Query)?;
        Ok(Unsay(Where::asked(&given)?, id.to_owned()))
    }
}

async fn unsay(ctx: Ctx, Unsay(at, id): Unsay) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let Some(channel) = channel(&ctx.app, &at.cycle, at.room.as_deref()).await? else { return unknown() };
    // The main room is the site admins' to keep; a watch room also its host's.
    let allowed = ctx.is_admin()
        || match &channel.room {
            Some(code) => find_room(&ctx.app, code).await?.is_some_and(|room| room.owner_id == me),
            None => false,
        };
    if !allowed {
        return refused(403, "Forbidden");
    }
    ring(&ctx.app, &channel.key).await;
    ctx.bus.publish(CHAT, &channel.key, &Gone { kind: "del", id: &id }).await;
    Reply::json(&DONE)
}

struct Reaction(Where, String);

impl Input for Reaction {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let emoji = object(given.body)?.must("emoji", valid::text(0..=8))?.to_owned();
        Ok(Reaction(Where::of(given.body)?, emoji))
    }
}

async fn react(ctx: Ctx, Reaction(at, emoji): Reaction) -> Result<Reply, Fail> {
    // A closed vocabulary: anything else is refused and not passed on.
    let Some(emoji) = REACTIONS.iter().find(|known| **known == emoji).copied() else {
        return refused(422, "Unknown reaction");
    };
    let Some(channel) = channel(&ctx.app, &at.cycle, at.room.as_deref()).await? else { return unknown() };
    ring(&ctx.app, &channel.key).await;
    ctx.bus.publish(CHAT, &channel.key, &ReactionSaid { kind: "react", emoji, at: At::now().0 }).await;
    Reply::json(&DONE)
}

#[derive(Serialize)]
struct Deleted<'a> {
    id: &'a str,
}

#[derive(Serialize)]
struct Reacted<'a> {
    emoji: &'a str,
    at: i64,
}

fn plain(status: u16, text: &'static str) -> Reply {
    let mut reply = Reply::empty(status).header(header::CONTENT_TYPE, "text/plain;charset=UTF-8");
    reply.body = text.into();
    reply
}

async fn listen(ctx: Ctx, at: Where) -> Result<Reply, Fail> {
    let Some(channel) = channel(&ctx.app, &at.cycle, at.room.as_deref()).await? else {
        return Ok(plain(404, "Unknown election or room"));
    };
    if let Some(over) = ctx.limiter.check(&LISTEN, &format!("ip:{}", ctx.ip())).await {
        let wait = over.headers.get(header::RETRY_AFTER).and_then(|value| value.to_str().ok()).unwrap_or("60");
        return Ok(plain(429, "Too Many Connections").header(header::RETRY_AFTER, wait));
    }
    let app = ctx.app.clone();
    Ok(stream::open(&ctx, None, move |events| async move {
        let ring = ring(&app, &channel.key).await;
        let mut heard = app.bus.subscribe(CHAT, &channel.key).await;
        let history: Vec<Message> = ring.lock().unwrap_or_else(PoisonError::into_inner).iter().cloned().collect();
        events.json("history", &history);
        let beat = async {
            loop {
                tokio::time::sleep(Duration::from_secs(20)).await;
                events.comment("ping");
            }
        };
        let hear = async {
            while let Some(message) = heard.next().await {
                let Ok(said) = serde_json::from_slice::<Said>(&message) else { continue };
                match said.kind.as_str() {
                    "msg" => said.msg.map(|msg| events.json("msg", &msg)),
                    "del" => said.id.map(|id| events.json("del", &Deleted { id: &id })),
                    "react" => {
                        said.emoji.zip(said.at).map(|(emoji, at)| events.json("react", &Reacted { emoji: &emoji, at }))
                    }
                    _ => said.config.map(|config| events.json("config", &config)),
                };
            }
        };
        tokio::select! { () = beat => {}, () = hear => {} }
    }))
}

/* ── leagues (`leagues.server.ts`) ───────────────────────────────────────── */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct League {
    code: String,
    name: String,
    cycle: String,
    member_count: i64,
    is_owner: bool,
}

#[derive(Serialize)]
struct Leagues {
    leagues: Vec<League>,
}

async fn my_leagues(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select l.code, l.name, l.cycle, l."ownerId" = $1,
        (select count(*) from election_league_member c where c."leagueId" = l.id)
        from election_league l where exists
        (select 1 from election_league_member m where m."leagueId" = l.id and m."userId" = $1)
        order by l."createdAt" desc, l.id asc limit 30"#;
    let mut leagues = Vec::new();
    for row in ctx.db.all("electionLeague.mine", sql, &[me]).await? {
        leagues.push(League {
            code: row.try_get(0)?,
            name: row.try_get(1)?,
            cycle: row.try_get(2)?,
            is_owner: row.try_get(3)?,
            member_count: row.try_get(4)?,
        });
    }
    Ok(Reply::json(&Leagues { leagues })?.header(header::CACHE_CONTROL, "private, no-store"))
}

struct NewLeague(String, String);

impl Input for NewLeague {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let f = object(given.body)?;
        let name = f.must("name", |value| value.as_str().ok_or(No))?;
        // Controls go, then spaces are one and the ends trimmed.
        let name = js::one_line(&name.chars().filter(|c| u32::from(*c) > 31).collect::<String>());
        if !(2..=60).contains(&js::points(&name)) {
            return Err(Invalid::Body);
        }
        Ok(NewLeague(name, f.must("cycle", valid::text(4..=10))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Code {
    code: String,
}

async fn create_league(ctx: Ctx, NewLeague(name, cycle): NewLeague) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let Some(day) = parse_day(&cycle) else { return refused(422, "Unknown election.") };
    let sql = r#"select count(*) from election_league where "ownerId" = $1"#;
    let owned: i64 = match ctx.db.one("electionLeague.owned", sql, &[&me]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    if owned >= 10 {
        return refused(429, "You can own 10 leagues. Delete one first.");
    }
    let label = if day.other { day.date } else { day.year.to_string() };
    for _ in 0..5 {
        let code = new_code()?;
        let tx = ctx.db.begin().await?;
        let (league, now) = (id::cuid(), At::now());
        let sql = r#"insert into election_league (id, code, name, cycle, "ownerId") values ($1, $2, $3, $4, $5)
            on conflict (code) do nothing returning id"#;
        if tx.one("electionLeague.create", sql, &[&league, &code, &name, &label, &me]).await?.is_none() {
            continue;
        }
        let sql = r#"insert into election_league_member (id, "leagueId", "userId", "joinedAt")
            values ($1, $2, $3, $4)"#;
        tx.all("electionLeagueMember.owner", sql, &[&id::cuid(), &league, &me, &now]).await?;
        tx.commit().await?;
        return created(&Code { code });
    }
    refused(503, "Could not create the league. Try again.")
}

/// The league of the code in the path: its id and its owner.
async fn league(ctx: &Ctx) -> Result<Option<(String, String)>, Fail> {
    let code = ctx.param("code").to_uppercase();
    if !is_code(&code) {
        return Ok(None);
    }
    let sql = r#"select id, "ownerId" from election_league where code = $1"#;
    let row = ctx.db.one("electionLeague.byCode", sql, &[&code]).await?;
    row.map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).transpose()
}

async fn join(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some((league, _)) = league(&ctx).await? else { return refused(404, "League not found.") };
    let sql = r#"select count(*), bool_or("userId" = $2) from election_league_member where "leagueId" = $1"#;
    let row = ctx.db.one("electionLeagueMember.count", sql, &[&league, me]).await?;
    let (members, already) = match row {
        Some(row) => (row.try_get::<_, i64>(0)?, row.try_get::<_, Option<bool>>(1)?.unwrap_or(false)),
        None => (0, false),
    };
    if !already {
        if members >= 50 {
            return refused(409, "That league is full.");
        }
        let sql = r#"insert into election_league_member (id, "leagueId", "userId") values ($1, $2, $3)
            on conflict ("leagueId", "userId") do nothing"#;
        ctx.db.all("electionLeagueMember.create", sql, &[&id::cuid(), &league, me]).await?;
    }
    Reply::json(&DONE)
}

async fn leave(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some((league, owner)) = league(&ctx).await? else { return refused(404, "League not found.") };
    if owner == *me {
        // The owner leaving closes the league.
        let sql = "delete from election_league where id = $1 returning id";
        ctx.db.one("electionLeague.delete", sql, &[&league]).await?.ok_or_else(|| Fail::broke("no league"))?;
    } else {
        let sql = r#"delete from election_league_member where "leagueId" = $1 and "userId" = $2"#;
        ctx.db.all("electionLeagueMember.leave", sql, &[&league, me]).await?;
    }
    Reply::json(&DONE)
}

/* ── markets ─────────────────────────────────────────────────────────────── */

/// `serializeMarket`, for nobody in particular.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Market {
    id: String,
    title: String,
    description: Option<String>,
    status: String,
    is_ai_generated: bool,
    is_auto: bool,
    subject_url: Option<String>,
    yes_percent: f64,
    q_yes: f64,
    q_no: f64,
    b: f64,
    volume: i32,
    closes_at: Option<At>,
    resolved_at: Option<At>,
    created_at: At,
    creator: Option<()>,
    position: Option<()>,
}

#[derive(Serialize)]
struct Markets {
    markets: Vec<Market>,
}

async fn markets(ctx: Ctx, (): ()) -> Result<Json<Markets>, Fail> {
    let sql = r#"select id, title, description, status::text, "isAiGenerated", "resolverKey" is not null,
        "subjectUrl", "qYes", "qNo", b, volume, "closesAt", "resolvedAt", "createdAt" from prediction
        where "resolverKey" in ('election.chamber', 'election.race')
        and status::text in ('OPEN', 'RESOLVED_YES', 'RESOLVED_NO') order by "createdAt" desc, id asc limit 24"#;
    let mut markets = Vec::new();
    for row in ctx.db.all("prediction.elections", sql, &[]).await? {
        let (yes, no, b): (f64, f64, f64) = (row.try_get(7)?, row.try_get(8)?, row.try_get(9)?);
        let most = (yes / b).max(no / b);
        let (for_yes, for_no) = (libm::exp(yes / b - most), libm::exp(no / b - most));
        markets.push(Market {
            id: row.try_get(0)?,
            title: row.try_get(1)?,
            description: row.try_get(2)?,
            status: row.try_get(3)?,
            is_ai_generated: row.try_get(4)?,
            is_auto: row.try_get(5)?,
            subject_url: row.try_get(6)?,
            yes_percent: (for_yes / (for_yes + for_no) * 100.0 + 0.5).floor().clamp(1.0, 99.0),
            q_yes: yes,
            q_no: no,
            b,
            volume: row.try_get(10)?,
            closes_at: row.try_get(11)?,
            resolved_at: row.try_get(12)?,
            created_at: row.try_get(13)?,
            creator: None,
            position: None,
        });
    }
    Ok(Json(Markets { markets }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_read_as_node_reads_it() {
        assert_eq!(general_day(2026), "2026-11-03");
        assert_eq!(general_day(2028), "2028-11-07");
        assert!(parse_day("2026").is_some_and(|day| !day.other && day.date == "2026-11-03"));
        assert!(parse_day("2025-11-04").is_some_and(|day| day.other));
        assert!(parse_day("2026-02-31").is_none() && parse_day("2025").is_none());
    }

    #[test]
    fn the_chat_refuses_what_node_refuses() {
        assert_eq!(clean_line(" a\u{200b}aaaaaaa \n b "), Ok("aaa b".to_owned()));
        for link in ["see x.com", "x dot com", "x(dot) gg", "HTTP://a", "go t.me/x", "bit.ly/q"] {
            assert!(clean_line(link).is_err(), "{link}");
        }
        assert!(clean_line("end. come on").is_ok() && clean_line("a.comet").is_ok());
    }

    #[test]
    fn a_screen_is_mended() {
        assert!(embeddable("https://youtu.be/abcdefghijk") && !embeddable("https://vimeo.com/1"));
        assert!(embeddable("https://www.twitch.tv/some_one") && !embeddable("javascript:1"));
        let raw = Any::parse(br#"{"layout":"2h","panes":[{"id":"p1","kind":"chat"},{"id":"p1","kind":"nope"}]}"#);
        let config = sanitize(&raw.unwrap());
        assert_eq!(config.panes.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["p1", "p2"]);
        assert!(is_uuid(&uuid().unwrap()));
    }
}
