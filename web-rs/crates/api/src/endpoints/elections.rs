//! The election desk (`lib/elections/api`): the coin markets on an election, friends leagues and watch rooms.
//!
//! The rest of the desk is Node's: what needs the live results (asked of other sites and kept in Node's memory), and what
//! goes through the realtime channel of Node's process (chat, reactions, the streams, a host changing a room's screen).

use std::ops::RangeInclusive;

use http::{Method, StatusCode, header};
use serde::Serialize;
use tokio_postgres::Row;

use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY, Json};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::Reply;
use crate::valid;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/elections/markets", markets)
            .for_whom(Who::Unasked)
            .limit(READ)
            .cached(Cached::public(10).shared(15))
            .etag(false)
            .not_micro(),
        endpoint(Method::GET, "/api/elections/leagues", my_leagues).limit(READ),
        endpoint(Method::POST, "/api/elections/leagues", create_league).limit(WRITE),
        endpoint(Method::POST, "/api/elections/leagues/$code", join_league).limit(WRITE),
        endpoint(Method::DELETE, "/api/elections/leagues/$code", leave_league).limit(WRITE),
        endpoint(Method::GET, "/api/elections/rooms", public_rooms)
            .for_whom(Who::Unasked)
            .limit(READ)
            .cached(Cached::public(5).shared(10))
            .etag(false)
            .not_micro(),
        endpoint(Method::POST, "/api/elections/rooms", create_room).limit(Limit::new(
            "elections:room:create",
            6.0,
            3_600_000,
        )),
        endpoint(Method::GET, "/api/elections/rooms/$code", room).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::DELETE, "/api/elections/rooms/$code", delete_room).limit(WRITE),
    ]
}

/// `z.string().min(…).max(…)`: Zod counts characters, not the UTF-16 units that `valid::text` counts.
fn string(length: RangeInclusive<usize>) -> impl Fn(&Json) -> Result<&str, valid::No> {
    move |value| value.as_str().filter(|text| length.contains(&text.chars().count())).ok_or(valid::No)
}

/* ── The calendar (`lib/elections/calendar.ts`) ────────────────────────── */

/// An election day.
struct Day {
    year: i64,
    date: String,
    general: bool,
}

/// The day of the week, 0 a Sunday, of a moment.
fn weekday(at: At) -> i64 {
    (at.0.div_euclid(DAY) + 4).rem_euclid(7)
}

fn midnight(year: i64, month: i64, day: i64) -> Option<At> {
    At::parse(&format!("{year:04}-{month:02}-{day:02}"))
}

/// The Tuesday after the first Monday of November.
fn general_date(year: i64) -> Option<String> {
    let dow = weekday(midnight(year, 11, 1)?);
    Some(format!("{year}-11-{:02}", 2 + (8 - dow) % 7))
}

fn is_cycle_year(year: f64) -> bool {
    year.fract() == 0.0 && (2020.0..=2100.0).contains(&year) && year % 2.0 == 0.0
}

/// `parseDay`: a year or a general Election Day, or any other day from 2000 to 2100.
fn parse_day(raw: &str) -> Option<Day> {
    let year = js::number(js::head(raw, 4));
    if is_cycle_year(year) {
        let year = year as i64;
        let date = general_date(year)?;
        if js::len(raw) == 4 || raw == date {
            return Some(Day { year, date, general: true });
        }
    }
    let bytes = raw.as_bytes();
    let shaped = bytes.len() == 10
        && bytes.iter().enumerate().all(|(i, b)| if i == 4 || i == 7 { *b == b'-' } else { b.is_ascii_digit() });
    if !shaped {
        return None;
    }
    let (year, month, day): (i64, i64, i64) = (raw[..4].parse().ok()?, raw[5..7].parse().ok()?, raw[8..].parse().ok()?);
    // The 31st of a month with 30 days is read as a day of the next, which it is not.
    if !(2000..=2100).contains(&year) || midnight(year, month, day)?.date() != (year, month, day) {
        return None;
    }
    let general = general_date(year).is_some_and(|date| date == raw) && is_cycle_year(year as f64);
    Some(Day { year, date: raw.to_owned(), general })
}

/// `etDayStart`: when a day begins in New York. The guess it starts from, 05:00 UTC, is before the clocks change on the
/// day they go forward and after midnight on the day they go back.
fn day_start(date: &str) -> Option<At> {
    let at = At::parse(date)?;
    let (year, month, day) = at.date();
    let sunday = |month: i64, nth: i64| {
        let first = weekday(midnight(year, month, 1)?);
        Some((month, 1 + (7 - first) % 7 + 7 * (nth - 1)))
    };
    let (begins, ends) = if year >= 2007 {
        (sunday(3, 2)?, sunday(11, 1)?)
    } else {
        let last = sunday(10, 1)?.1;
        (sunday(4, 1)?, (10, if last + 28 <= 31 { last + 28 } else { last + 21 }))
    };
    let summer = (month, day) > begins && (month, day) <= ends;
    Some(at.plus(if summer { 4 } else { 5 } * 3_600_000))
}

/* ── The coin markets ──────────────────────────────────────────────────── */

/// `ELECTION_MARKET_KEYS`.
const MARKET_KEYS: [&str; 2] = ["election.chamber", "election.race"];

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

/// `priceYes` (`lib/predictions/lmsr.ts`), as a whole percent from 1 to 99.
fn yes_percent(q_yes: f64, q_no: f64, b: f64) -> f64 {
    let most = (q_yes / b).max(q_no / b);
    let (yes, no) = ((q_yes / b - most).exp(), (q_no / b - most).exp());
    (yes / (yes + no) * 100.0 + 0.5).floor().clamp(1.0, 99.0)
}

async fn markets(ctx: Ctx, _: ()) -> Result<Reply, Fail> {
    let sql = r#"select id, title, description, status::text, "isAiGenerated", "resolverKey" is not null, "subjectUrl",
            "qYes", "qNo", b, volume, "closesAt", "resolvedAt", "createdAt"
        from prediction
        where "resolverKey" = any($1) and status in ('OPEN', 'RESOLVED_YES', 'RESOLVED_NO')
        order by "createdAt" desc, id asc limit 24"#;
    let keys = MARKET_KEYS.map(str::to_owned).to_vec();
    let rows = ctx.db.all("prediction.elections", sql, &[&keys]).await?;
    let market = |row: &Row| {
        let (q_yes, q_no, b): (f64, f64, f64) = (row.try_get(7)?, row.try_get(8)?, row.try_get(9)?);
        Ok::<_, Fail>(Market {
            id: row.try_get(0)?,
            title: row.try_get(1)?,
            description: row.try_get(2)?,
            status: row.try_get(3)?,
            is_ai_generated: row.try_get(4)?,
            is_auto: row.try_get(5)?,
            subject_url: row.try_get(6)?,
            yes_percent: yes_percent(q_yes, q_no, b),
            q_yes,
            q_no,
            b,
            volume: row.try_get(10)?,
            closes_at: row.try_get(11)?,
            resolved_at: row.try_get(12)?,
            created_at: row.try_get(13)?,
            creator: None,
            position: None,
        })
    };
    #[derive(Serialize)]
    struct Markets {
        markets: Vec<Market>,
    }
    Reply::json(&Markets { markets: rows.iter().map(market).collect::<Result<_, _>>()? })
}

/* ── Friends leagues (`lib/elections/leagues.server.ts`) ───────────────── */

const MOST_LEAGUES: i64 = 10;
const MOST_MEMBERS: i64 = 50;
/// `ROOM_CODE_ALPHABET`: 32 characters, so that five random bits are any of them alike.
const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const CODE_LENGTH: usize = 8;

fn new_code() -> Result<String, Fail> {
    let mut bytes = [0; CODE_LENGTH];
    getrandom::fill(&mut bytes).map_err(|error| Fail::broke(format_args!("no randomness: {error}")))?;
    Ok(bytes.iter().map(|byte| char::from(ALPHABET[usize::from(byte & 31)])).collect())
}

/// The code in the address, in capitals, when it can be one.
fn code_of(ctx: &Ctx) -> Option<String> {
    let code = ctx.param("code").to_uppercase();
    (code.len() == CODE_LENGTH && code.bytes().all(|b| ALPHABET.contains(&b))).then_some(code)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LeagueItem {
    code: String,
    name: String,
    cycle: String,
    member_count: i64,
    is_owner: bool,
}

async fn my_leagues(ctx: Ctx, _: ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let sql = r#"select l.code, l.name, l.cycle,
            (select count(*) from election_league_member m where m."leagueId" = l.id), l."ownerId" = $1
        from election_league l
        where exists (select 1 from election_league_member m where m."leagueId" = l.id and m."userId" = $1)
        order by l."createdAt" desc, l.id asc limit 30"#;
    let rows = ctx.db.all("electionLeague.mine", sql, &[&me]).await?;
    let item = |row: &Row| {
        Ok::<_, Fail>(LeagueItem {
            code: row.try_get(0)?,
            name: row.try_get(1)?,
            cycle: row.try_get(2)?,
            member_count: row.try_get(3)?,
            is_owner: row.try_get(4)?,
        })
    };
    #[derive(Serialize)]
    struct Mine {
        leagues: Vec<LeagueItem>,
    }
    let mine = Mine { leagues: rows.iter().map(item).collect::<Result<_, _>>()? };
    Ok(Reply::json(&mine)?.header(header::CACHE_CONTROL, "private, no-store"))
}

/// `leagueCreateSchema`.
struct NewLeague {
    name: String,
    cycle: String,
}

impl Input for NewLeague {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let name = fields.get("name").and_then(Json::as_str).ok_or(Invalid::Body)?;
        let name = js::one_line(&name.chars().filter(|c| u32::from(*c) > 31).collect::<String>());
        if !(2..=60).contains(&name.chars().count()) {
            return Err(Invalid::Body);
        }
        let cycle = fields.must("cycle", string(4..=10))?.to_owned();
        Ok(NewLeague { name, cycle })
    }
}

async fn create_league(ctx: Ctx, new: NewLeague) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let Some(day) = parse_day(&new.cycle) else { return Ok(Reply::error(422, "Unknown election.")) };
    let sql = r#"select count(*) from election_league where "ownerId" = $1"#;
    let owned: i64 = match ctx.db.one("electionLeague.owned", sql, &[&me]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    if owned >= MOST_LEAGUES {
        return Ok(Reply::error(429, "You can own 10 leagues. Delete one first."));
    }
    let label = if day.general { day.year.to_string() } else { day.date };
    for _ in 0..5 {
        let code = new_code()?;
        match insert_league(&ctx, &code, &new.name, &label, &me).await {
            Ok(()) => {
                #[derive(Serialize)]
                struct Created {
                    code: String,
                }
                return Ok(Reply::json(&Created { code })?.status(StatusCode::CREATED));
            }
            Err(error) if error.is_unique_violation() => {}
            Err(error) => return Err(error),
        }
    }
    Ok(Reply::error(503, "Could not create the league. Try again."))
}

async fn insert_league(ctx: &Ctx, code: &str, name: &str, cycle: &str, me: &str) -> Result<(), Fail> {
    let (league, member) = (crate::id::cuid(), crate::id::cuid());
    let tx = ctx.db.begin().await?;
    let sql = r#"insert into election_league (id, code, name, cycle, "ownerId") values ($1, $2, $3, $4, $5)"#;
    tx.all("electionLeague.create", sql, &[&league, &code, &name, &cycle, &me]).await?;
    let sql = r#"insert into election_league_member (id, "leagueId", "userId") values ($1, $2, $3)"#;
    tx.all("electionLeagueMember.create", sql, &[&member, &league, &me]).await?;
    tx.commit().await
}

const NO_LEAGUE: &str = "League not found.";

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn join_league(ctx: Ctx, _: ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let Some(code) = code_of(&ctx) else { return Ok(Reply::error(404, NO_LEAGUE)) };
    let sql = r#"select l.id, (select count(*) from election_league_member m where m."leagueId" = l.id)
        from election_league l where l.code = $1"#;
    let Some(row) = ctx.db.one("electionLeague.byCode", sql, &[&code]).await? else {
        return Ok(Reply::error(404, NO_LEAGUE));
    };
    let (league, members): (String, i64) = (row.try_get(0)?, row.try_get(1)?);
    let sql = r#"select 1 from election_league_member where "leagueId" = $1 and "userId" = $2"#;
    if ctx.db.one("electionLeagueMember.mine", sql, &[&league, &me]).await?.is_none() {
        if members >= MOST_MEMBERS {
            return Ok(Reply::error(409, "That league is full."));
        }
        let sql = r#"insert into election_league_member (id, "leagueId", "userId") values ($1, $2, $3)"#;
        match ctx.db.all("electionLeagueMember.create", sql, &[&crate::id::cuid(), &league, &me]).await {
            // A double tap: already a member.
            Err(error) if !error.is_unique_violation() => return Err(error),
            _ => {}
        }
    }
    Reply::json(&Done { ok: true })
}

async fn leave_league(ctx: Ctx, _: ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let Some(code) = code_of(&ctx) else { return Ok(Reply::error(404, NO_LEAGUE)) };
    let sql = r#"select id, "ownerId" from election_league where code = $1"#;
    let Some(row) = ctx.db.one("electionLeague.byCode", sql, &[&code]).await? else {
        return Ok(Reply::error(404, NO_LEAGUE));
    };
    let (league, owner): (String, String) = (row.try_get(0)?, row.try_get(1)?);
    if owner == me {
        // The owner leaving closes the league.
        ctx.db.all("electionLeague.delete", "delete from election_league where id = $1", &[&league]).await?;
    } else {
        let sql = r#"delete from election_league_member where "leagueId" = $1 and "userId" = $2"#;
        ctx.db.all("electionLeagueMember.delete", sql, &[&league, &me]).await?;
    }
    Reply::json(&Done { ok: true })
}

/* ── Watch rooms (`lib/elections/rooms.server.ts`, `room-config.ts`) ───── */

/// `ROOM_LIFETIME_DAYS`, `MAX_ROOMS_PER_USER`.
const ROOM_DAYS: i64 = 4;
const MOST_ROOMS: i64 = 10;

const ROOM_COLUMNS: &str = r#"r.code, r.name, r.visibility::text, r."electionDate", r.config, r."ownerId",
    r."expiresAt", u.id, coalesce(up."displayName", u.name, u.username), u.handle,
    coalesce(up."customImage", u.image)"#;
const ROOM_FROM: &str = r#"election_room r left join "user" u on u.id = r."ownerId"
    left join user_profile up on up."userId" = u.id"#;

#[derive(Serialize)]
struct Owner {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

fn owner(row: &Row) -> Result<Option<Owner>, Fail> {
    if row.try_get::<_, Option<String>>(7)?.is_none() {
        return Ok(None);
    }
    Ok(Some(Owner { id: row.try_get(5)?, name: row.try_get(8)?, handle: row.try_get(9)?, image: row.try_get(10)? }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RoomView {
    code: String,
    name: String,
    visibility: String,
    election_date: String,
    config: Json,
    owner: Option<Owner>,
    mine: bool,
    expires_at: At,
}

#[derive(Serialize)]
struct OneRoom {
    room: RoomView,
}

fn view(row: &Row, viewer: Option<&str>) -> Result<RoomView, Fail> {
    let config: Json = row.try_get(4)?;
    let owner_id: String = row.try_get(5)?;
    Ok(RoomView {
        code: row.try_get(0)?,
        name: row.try_get(1)?,
        visibility: row.try_get(2)?,
        election_date: row.try_get(3)?,
        config: sanitized(&config)?,
        owner: owner(row)?,
        mine: viewer == Some(owner_id.as_str()),
        expires_at: row.try_get(6)?,
    })
}

/// `getRoom`: an expired one is gone.
async fn live_room(ctx: &Ctx, code: &str) -> Result<Option<Row>, Fail> {
    let sql = format!("select {ROOM_COLUMNS} from {ROOM_FROM} where r.code = $1");
    let Some(row) = ctx.db.one("electionRoom.byCode", &sql, &[&code]).await? else { return Ok(None) };
    let expires: At = row.try_get(6)?;
    Ok((expires > At::now()).then_some(row))
}

const NO_ROOM: &str = "Room not found.";

async fn room(ctx: Ctx, _: ()) -> Result<Reply, Fail> {
    let Some(code) = code_of(&ctx) else { return Ok(Reply::error(404, NO_ROOM)) };
    let Some(row) = live_room(&ctx, &code).await? else { return Ok(Reply::error(404, NO_ROOM)) };
    let room = view(&row, ctx.member().map(|user| user.id.as_str()))?;
    Ok(Reply::json(&OneRoom { room })?.header(header::CACHE_CONTROL, "private, no-store"))
}

async fn delete_room(ctx: Ctx, _: ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let Some(code) = code_of(&ctx) else { return Ok(Reply::error(404, NO_ROOM)) };
    let Some(row) = live_room(&ctx, &code).await? else { return Ok(Reply::error(404, NO_ROOM)) };
    if row.try_get::<_, String>(5)? != me && !ctx.is_admin() {
        return Ok(Reply::error(403, "Only the host can delete this room."));
    }
    ctx.db.all("electionRoom.delete", "delete from election_room where code = $1", &[&code]).await?;
    Reply::json(&Done { ok: true })
}

/// `?cycle=`, which the list must be given.
struct OfCycle(String);

impl Input for OfCycle {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let cycle = given.query.last("cycle").filter(|cycle| cycle.chars().count() <= 10).ok_or(Invalid::Query)?;
        Ok(OfCycle(cycle.to_owned()))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListedRoom {
    code: String,
    name: String,
    election_date: String,
    owner: Option<Owner>,
    summary: String,
}

/// `describeConfig`: "2 streams · race · chat".
fn describe(config: &Json) -> String {
    let Some(panes) = config.get("panes").and_then(Json::as_array) else { return String::new() };
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for kind in panes.iter().take(4).filter_map(|pane| pane.get("kind")?.as_str()) {
        match counts.iter_mut().find(|(known, _)| *known == kind) {
            Some((_, count)) => *count += 1,
            None => counts.push((kind, 1)),
        }
    }
    let said = |(kind, count): &(&str, usize)| {
        if *count > 1 { format!("{count} {kind}s") } else { (*kind).to_owned() }
    };
    counts.iter().map(said).collect::<Vec<_>>().join(" · ")
}

async fn public_rooms(ctx: Ctx, OfCycle(cycle): OfCycle) -> Result<Reply, Fail> {
    let Some(day) = parse_day(&cycle) else { return Ok(Reply::error(400, "Unknown election")) };
    let now = At::now();
    // Expired rooms are removed by the read, and a failure of that is nobody's concern.
    let sql = r#"delete from election_room where "expiresAt" <= $1"#;
    drop(ctx.db.all("electionRoom.sweep", sql, &[&now]).await);
    let sql = format!(
        r#"select {ROOM_COLUMNS} from {ROOM_FROM}
        where r.visibility = 'PUBLIC' and r."electionDate" = $1 and r."expiresAt" > $2
        order by r."createdAt" desc, r.id asc limit 30"#
    );
    let rows = ctx.db.all("electionRoom.public", &sql, &[&day.date, &now]).await?;
    let listed = |row: &Row| {
        let config: Json = row.try_get(4)?;
        Ok::<_, Fail>(ListedRoom {
            code: row.try_get(0)?,
            name: row.try_get(1)?,
            election_date: row.try_get(3)?,
            owner: owner(row)?,
            summary: describe(&config),
        })
    };
    #[derive(Serialize)]
    struct Rooms {
        rooms: Vec<ListedRoom>,
    }
    Reply::json(&Rooms { rooms: rows.iter().map(listed).collect::<Result<_, _>>()? })
}

struct NewRoom {
    name: String,
    visibility: &'static str,
    cycle: String,
    config: Option<Json>,
}

impl Input for NewRoom {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        Ok(NewRoom {
            name: fields
                .get("name")
                .and_then(Json::as_str)
                .map(js::trim)
                .filter(|name| (2..=60).contains(&name.chars().count()))
                .ok_or(Invalid::Body)?
                .to_owned(),
            visibility: fields.must("visibility", valid::one_of(&["PUBLIC", "PRIVATE"]))?,
            cycle: fields.must("cycle", string(0..=10))?.to_owned(),
            config: fields.get("config").cloned(),
        })
    }
}

async fn create_room(ctx: Ctx, new: NewRoom) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let Some(day) = parse_day(&new.cycle) else { return Ok(Reply::error(400, "Unknown election")) };
    let config = match &new.config {
        Some(raw) => match validated(raw)? {
            Ok(config) => config,
            Err(why) => return Ok(Reply::error(422, why)),
        },
        None => default_config(),
    };
    let now = At::now();
    let sql = r#"select count(*) from election_room where "ownerId" = $1 and "expiresAt" > $2"#;
    let active: i64 = match ctx.db.one("electionRoom.active", sql, &[&me, &now]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    if active >= MOST_ROOMS {
        return Ok(Reply::error(429, "You can have 10 active rooms at a time. Delete one first."));
    }
    let expires = day_start(&day.date).ok_or_else(|| Fail::broke("no such day"))?.plus(ROOM_DAYS * DAY);
    if expires <= now {
        return Ok(Reply::error(422, "That election is over."));
    }
    for _ in 0..5 {
        let code = new_code()?;
        let sql = r#"insert into election_room
                (id, code, name, visibility, "ownerId", "electionDate", config, "expiresAt", "updatedAt")
            values ($1, $2, $3, $4::text::"ElectionRoomVisibility", $5, $6, $7, $8, $9)"#;
        let args: [&dyn crate::db::Arg; 9] =
            [&crate::id::cuid(), &code, &new.name, &new.visibility, &me, &day.date, &config, &expires, &now];
        match ctx.db.all("electionRoom.create", sql, &args).await {
            Ok(_) => {}
            Err(error) if error.is_unique_violation() => continue,
            Err(error) => return Err(error),
        }
        let row = live_room(&ctx, &code).await?.ok_or_else(|| Fail::broke("the new room is not there"))?;
        return Ok(Reply::json(&OneRoom { room: view(&row, Some(&me))? })?.status(StatusCode::CREATED));
    }
    Ok(Reply::error(503, "Could not allocate a room code. Try again."))
}

/* ── The shared screen ─────────────────────────────────────────────────── */

const LAYOUTS: [(&str, usize); 5] = [("1", 1), ("2h", 2), ("2v", 2), ("3l", 3), ("4", 4)];
const FOLLOW: [&str; 5] = ["off", "major", "calls", "closings", "all"];
const OFFICES: [&str; 4] = ["president", "senate", "governor", "house"];
/// The keys of `STATE_NAMES`.
const STATES: [&str; 51] = [
    "AL", "AK", "AZ", "AR", "CA", "CO", "CT", "DE", "DC", "FL", "GA", "HI", "ID", "IL", "IN", "IA", "KS", "KY", "LA",
    "ME", "MD", "MA", "MI", "MN", "MS", "MO", "MT", "NE", "NV", "NH", "NJ", "NM", "NY", "NC", "ND", "OH", "OK", "OR",
    "PA", "RI", "SC", "SD", "TN", "TX", "UT", "VT", "VA", "WA", "WV", "WI", "WY",
];

fn text(value: &str) -> Json {
    Json::String(value.to_owned())
}

fn pane(id: &str, kind: &str, more: Vec<(&str, Json)>) -> Json {
    let mut fields = vec![("id".to_owned(), text(id)), ("kind".to_owned(), text(kind))];
    fields.extend(more.into_iter().map(|(name, value)| (name.to_owned(), value)));
    Json::Object(fields)
}

fn default_panes() -> [Json; 3] {
    [
        pane("p1", "stream", vec![("url", text(""))]),
        pane("p2", "race", vec![("follow", text("major")), ("state", Json::Null), ("office", text("senate"))]),
        pane("p3", "chat", Vec::new()),
    ]
}

fn config_of(layout: &str, panes: Vec<Json>) -> Json {
    Json::Object(vec![("layout".to_owned(), text(layout)), ("panes".to_owned(), Json::Array(panes))])
}

fn default_config() -> Json {
    config_of("3l", default_panes().into())
}

/// `paneSchema`: the pane as it is kept, or None for one it refuses.
fn read_pane(raw: &Json) -> Option<Json> {
    let id = string(1..=24)(raw.get("id")?).ok()?;
    let kind = raw.get("kind")?.as_str()?;
    let chosen = |name: &str, names: &[&str], fallback: &str| match raw.get(name) {
        None => Some(text(fallback)),
        Some(value) => value.as_str().filter(|value| names.contains(value)).map(text),
    };
    let state = || match raw.get("state") {
        None | Some(Json::Null) => Some(Json::Null),
        Some(value) => value.as_str().filter(|value| STATES.contains(value)).map(text),
    };
    let more = match kind {
        "stream" => {
            let url = match raw.get("url") {
                None => "",
                Some(value) => string(0..=300)(value).ok()?,
            };
            vec![("url", text(url))]
        }
        "race" | "graph" => vec![
            ("follow", chosen("follow", &FOLLOW, "off")?),
            ("state", state()?),
            ("office", chosen("office", &OFFICES, "senate")?),
        ],
        "map" => vec![("office", chosen("office", &OFFICES, "senate")?)],
        "wire" => vec![("state", state()?)],
        "chat" | "events" => Vec::new(),
        _ => return None,
    };
    Some(pane(id, kind, more))
}

fn layout_of(raw: &Json) -> Option<(&'static str, usize)> {
    let asked = raw.get("layout")?.as_str()?;
    LAYOUTS.into_iter().find(|(name, _)| *name == asked)
}

fn set(pane: &mut Json, name: &str, value: Json) {
    if let Json::Object(fields) = pane
        && let Some((_, known)) = fields.iter_mut().find(|(known, _)| known == name)
    {
        *known = value;
    }
}

fn id_of(pane: &Json) -> String {
    pane.get("id").and_then(Json::as_str).unwrap_or_default().to_owned()
}

/// `sanitizeRoomConfig`: keeps what is valid and fills the rest.
fn sanitized(raw: &Json) -> Result<Json, Fail> {
    if !matches!(raw, Json::Object(_) | Json::Array(_)) {
        return Ok(default_config());
    }
    let (layout, need) = layout_of(raw).unwrap_or(("3l", 3));
    let mut panes: Vec<Json> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for mut pane in raw.get("panes").and_then(Json::as_array).unwrap_or_default().iter().take(4).filter_map(read_pane) {
        let mut id = id_of(&pane);
        if seen.contains(&id) {
            id = format!("{id}-{}", panes.len());
            set(&mut pane, "id", text(&id));
        }
        // Keep only an address that a safe frame can be made of.
        if let Some(url) = pane.get("url").and_then(Json::as_str)
            && !url.is_empty()
            && !embeddable(url)?
        {
            set(&mut pane, "url", text(""));
        }
        seen.push(id);
        panes.push(pane);
    }
    // Up to the layout's size from the defaults, then plain event feeds, so a room is never blank.
    for fallback in default_panes().into_iter().chain([pane("p4", "events", Vec::new())]) {
        if panes.len() >= need {
            break;
        }
        let id = id_of(&fallback);
        if !seen.contains(&id) {
            seen.push(id);
            panes.push(fallback);
        }
    }
    while panes.len() < need {
        panes.push(pane(&format!("x{}", panes.len()), "events", Vec::new()));
    }
    panes.truncate(4);
    Ok(config_of(layout, panes))
}

/// `validateRoomConfig`: the same rules, and says what is wrong.
fn validated(raw: &Json) -> Result<Result<Json, &'static str>, Fail> {
    if !matches!(raw, Json::Object(_) | Json::Array(_)) {
        return Ok(Err("config must be an object"));
    }
    if layout_of(raw).is_none() {
        return Ok(Err("unknown layout"));
    }
    let Some(panes) = raw.get("panes").and_then(Json::as_array).filter(|panes| (1..=4).contains(&panes.len())) else {
        return Ok(Err("1–4 panes"));
    };
    for raw in panes {
        let Some(pane) = read_pane(raw) else { return Ok(Err("invalid pane")) };
        if let Some(url) = pane.get("url").and_then(Json::as_str)
            && !url.is_empty()
            && !embeddable(url)?
        {
            return Ok(Err("stream link is not an embeddable YouTube or Twitch link"));
        }
    }
    sanitized(raw).map(Ok)
}

/* ── Whether a link can be framed (`parseEmbed`, `lib/rmhtube/media.ts`) ── */

/// `[\w-]{11}`.
fn is_video_id(id: &str) -> bool {
    id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn is_channel(name: &str) -> bool {
    (3..=25).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// Whether `parseTimestamp` finds a start past the beginning.
fn is_start(raw: &str) -> bool {
    let value = js::trim(raw).to_lowercase();
    let value = value.strip_prefix("npt:").unwrap_or(&value).split(',').next().unwrap_or_default();
    let number = |text: &str| {
        let (whole, fraction) = text.split_once('.').map_or((text, None), |(a, b)| (a, Some(b)));
        is_digits(whole) && fraction.is_none_or(is_digits)
    };
    let positive = |text: &str| text.bytes().any(|b| matches!(b, b'1'..=b'9'));
    let clock: Vec<&str> = value.split(':').collect();
    if number(value) {
        return positive(value);
    }
    if (2..=3).contains(&clock.len()) {
        let last = clock.len() - 1;
        let shaped = is_digits(clock[0])
            && clock[1..last].iter().all(|part| is_digits(part) && part.len() <= 2)
            && number(clock[last])
            && clock[last].split('.').next().is_some_and(|whole| whole.len() <= 2);
        return shaped && positive(value);
    }
    // `1h2m3.5s`, each part there or not.
    let mut rest = value;
    for (unit, fraction) in [('h', false), ('m', false), ('s', true)] {
        if let Some((amount, after)) = rest.split_once(unit)
            && (if fraction { number(amount) } else { is_digits(amount) })
        {
            rest = after;
        }
    }
    rest.is_empty() && !value.is_empty() && positive(value)
}

/// Whether `url` is a YouTube or Twitch link that can be framed. Node fails on a start time in the fragment that it
/// cannot decode, and so does this.
fn embeddable(raw: &str) -> Result<bool, Fail> {
    if js::len(raw) > 300 {
        return Ok(false);
    }
    let Ok(url) = url::Url::parse(js::trim(raw)) else { return Ok(false) };
    if !matches!(url.scheme(), "http" | "https") {
        return Ok(false);
    }
    let full = url.host_str().unwrap_or_default();
    let host = full.strip_prefix("www.").unwrap_or(full);
    let param = |name: &str| url.query_pairs().find(|(known, _)| known == name).map(|(_, value)| value.into_owned());
    let path = url.path();
    let segments: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let started = |query: Option<String>| -> Result<(), Fail> {
        if query.is_some_and(|value| is_start(&value)) {
            return Ok(());
        }
        let part = url.fragment().unwrap_or_default().split('&').find_map(|part| part.strip_prefix("t="));
        match part {
            Some(part) if js::decode_component(part).is_none() => Err(Fail::broke("URI malformed")),
            _ => Ok(()),
        }
    };
    let youtube_start = || param("t").or_else(|| param("start"));
    match host {
        "youtube.com" | "m.youtube.com" | "music.youtube.com" | "youtube-nocookie.com" | "youtu.be" => {
            let id = if host == "youtu.be" {
                segments.first().map(|id| (*id).to_owned()).filter(|id| is_video_id(id))
            } else if path == "/watch" || path == "/watch/" {
                param("v").filter(|id| is_video_id(id))
            } else if let Some((prefix, rest)) = ["/embed/", "/v/", "/shorts/", "/live/", "/watch/"]
                .into_iter()
                .find_map(|prefix| path.strip_prefix(prefix).map(|rest| (prefix, rest)))
            {
                let id = rest.split('/').next().unwrap_or_default();
                if !is_video_id(id) {
                    return Ok(false);
                }
                // A live one keeps no start.
                if prefix == "/live/" {
                    return Ok(true);
                }
                Some(id.to_owned())
            } else {
                if path == "/playlist" && param("list").is_some_and(|list| !list.is_empty()) {
                    started(youtube_start())?;
                }
                return Ok(false);
            };
            if id.is_some() {
                started(youtube_start())?;
            }
            Ok(id.is_some())
        }
        "twitch.tv" | "go.twitch.tv" | "player.twitch.tv" => {
            let video = if host == "player.twitch.tv" {
                if param("channel").is_some_and(|channel| is_channel(&channel)) {
                    return Ok(true);
                }
                param("video").map(|video| video.strip_prefix('v').unwrap_or(&video).to_owned())
            } else if segments.len() >= 2 && segments[0] == "videos" {
                Some(segments[1].to_owned())
            } else {
                return Ok(segments.len() == 1 && is_channel(segments[0]));
            };
            let Some(video) = video.filter(|video| is_digits(video)) else { return Ok(false) };
            started(param("t"))?;
            Ok((3..=12).contains(&video.len()))
        }
        // Not framed, though Node reads them first, and can fail as it does.
        "vimeo.com" | "player.vimeo.com" => {
            if segments.iter().any(|part| is_digits(part)) {
                started(None)?;
            }
            Ok(false)
        }
        _ => {
            let lower = path.to_ascii_lowercase();
            let is_file =
                ["mp4", "ogg", "ogv", "webm", "mov", "m4v", "m4a", "mp3", "wav", "aac", "flac", "m3u8", "mpd"]
                    .iter()
                    .any(|end| lower.ends_with(&format!(".{end}")));
            if is_file {
                if js::decode_component(path.rsplit('/').next().unwrap_or_default()).is_none() {
                    return Err(Fail::broke("URI malformed"));
                }
                started(None)?;
            }
            Ok(false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn election_days_begin_at_midnight_in_new_york() {
        assert_eq!(general_date(2026).as_deref(), Some("2026-11-03"));
        assert_eq!(general_date(2028).as_deref(), Some("2028-11-07"));
        for (date, start) in [
            ("2026-11-03", "2026-11-03T05:00:00.000Z"),
            ("2026-11-01", "2026-11-01T04:00:00.000Z"),
            ("2026-03-08", "2026-03-08T05:00:00.000Z"),
            ("2026-03-09", "2026-03-09T04:00:00.000Z"),
            ("2004-10-31", "2004-10-31T04:00:00.000Z"),
            ("2004-04-05", "2004-04-05T04:00:00.000Z"),
        ] {
            assert_eq!(day_start(date).map(|at| at.to_string()).as_deref(), Some(start), "{date}");
        }
        assert!(parse_day("2026-02-31").is_none() && parse_day("2027").is_none() && parse_day("1999-01-01").is_none());
        assert!(parse_day("2026-11-03").is_some_and(|day| day.general));
        assert!(parse_day("2027-03-02").is_some_and(|day| !day.general));
    }

    #[test]
    fn only_youtube_and_twitch_are_framed() {
        for url in [
            "https://youtu.be/dQw4w9WgXcQ",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=10",
            "http://youtube.com/live/dQw4w9WgXcQ#t=%",
            "https://twitch.tv/somebody",
            "https://www.twitch.tv/videos/12345",
            "https://player.twitch.tv/?video=v12345",
        ] {
            assert!(matches!(embeddable(url), Ok(true)), "{url}");
        }
        for url in ["", "youtube.com", "ftp://youtu.be/dQw4w9WgXcQ", "https://vimeo.com/1", "https://twitch.tv/a/b"] {
            assert!(matches!(embeddable(url), Ok(false)), "{url}");
        }
        assert!(embeddable("https://youtu.be/dQw4w9WgXcQ#t=%").is_err());
        assert!(is_start("1h2m") && is_start("90") && is_start("1:05") && !is_start("0") && !is_start("x"));
    }
}
