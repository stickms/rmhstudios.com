//! Worlds that players host in turn (`lib/worlds`, docs/hosted-worlds.md). One rule carries the rest: a host is a
//! number, `epoch`. Every write of a host is an update that names its epoch, so the database decides between two who
//! both think they host, and the loser hears `not_host`.
//!
//! What touches object storage stays with Node: `GET` and `PUT` of a save, going back to an older one, and deleting a
//! world, which takes its saves' bytes with it.

use std::collections::{HashMap, HashSet};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use http::Method;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio_postgres::Row;
use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::{self, Reply};
use crate::valid::{No, array, boolean, integer, object, one_of, text};

const HOUR: u64 = 60 * 60_000;
const TEN_MINUTES: u64 = 10 * 60_000;

pub fn endpoints() -> Vec<Endpoint> {
    // `worldsCaller`: the site's session, or a game's token with the scope `worlds`.
    let of = |endpoint: Endpoint| endpoint.for_whom(Who::Anybody).tokens("worlds");
    let write = |name: &'static str, most: f64| Limit { most, name, ..WRITE }.by_member();
    vec![
        of(endpoint(Method::GET, "/api/worlds", list)).limit(READ),
        of(endpoint(Method::POST, "/api/worlds", create)).limit(Limit::new("world-create", 5.0, HOUR).by_member()),
        of(endpoint(Method::PATCH, "/api/worlds/$id", change)).limit(write("world-change", 20.0)),
        of(endpoint(Method::POST, "/api/worlds/$id/ban", ban)).limit(write("world-ban", 20.0)),
        of(endpoint(Method::POST, "/api/worlds/$id/beat", beat)).limit(write("world-beat", 15.0)),
        of(endpoint(Method::POST, "/api/worlds/$id/leave", leave)).limit(write("world-leave", 20.0)),
        of(endpoint(Method::POST, "/api/worlds/$id/pass", pass)).limit(write("world-pass", 20.0)),
        of(endpoint(Method::POST, "/api/worlds/$id/rest", rest)).limit(write("world-rest", 20.0)),
        of(endpoint(Method::GET, "/api/worlds/$id/saves", saves)).limit(READ),
        of(endpoint(Method::GET, "/api/worlds/code/$code", by_code)).limit(Limit::new("world-code", 20.0, 60_000)),
        of(endpoint(Method::POST, "/api/worlds/enter", enter)).limit(write("world-enter", 10.0)),
        of(endpoint(Method::POST, "/api/worlds/join", join)).limit(write("world-join", 40.0)),
        of(endpoint(Method::GET, "/api/worlds/me", me)).limit(READ),
        of(endpoint(Method::GET, "/api/worlds/mine", mine)).limit(READ),
    ]
}

/* ---------------------------------------------------------------- refusing */

/// `refuse(code, text)`.
fn refusal(code: &str, text: Option<&str>) -> Reply {
    let (status, usual) = match code {
        "sign_in" => (401, "Sign in with RMH Studios first."),
        "not_found" => (404, "There is no such world."),
        "password_needed" => (403, "This world has a password."),
        "wrong_password" => (403, "That is not the password."),
        "full" => (409, "This world is full."),
        "banned" => (403, "The owner of this world has shut you out."),
        "other_build" => (409, "This world runs in another version of the game."),
        "newer_save" => (409, "This world was last played in a newer version. Update the game."),
        "not_host" => (409, "Somebody else hosts this world now."),
        "too_many" => (429, "Too many tries. Wait a little."),
        _ => (400, "That cannot be right."),
    };
    Reply::code(status, code, text.unwrap_or(usual))
}

fn refuse(code: &str) -> Fail {
    refusal(code, None).into()
}

fn saying(code: &str, text: &str) -> Fail {
    refusal(code, Some(text)).into()
}

/// `answered`: a call for somebody who is signed in.
fn signed_in(ctx: &Ctx) -> Result<String, Fail> {
    ctx.user_id().map(str::to_owned).ok_or_else(|| refuse("sign_in"))
}

/// `invalid: () => refuse('bad_input')`.
fn bad() -> Invalid {
    Invalid::Saying(Box::new(refusal("bad_input", None)))
}

fn body(_: No) -> Invalid {
    bad()
}

/* ------------------------------------------------------------------- input */

const GAMES: &[&str] = &["industrial-messiah"];
const VISIBILITY: &[&str] = &["public", "unlisted"];
const EPOCHS: std::ops::RangeInclusive<i64> = 1..=2_000_000_000;

/// One line, no control or invisible characters, no runs of spaces.
fn world_name(value: &Json) -> Result<String, No> {
    let raw = value.as_str().filter(|raw| js::len(raw) <= 200).ok_or(No)?;
    let seen: String = raw
        .nfc()
        .filter(|c| {
            !matches!(
                c.general_category(),
                GeneralCategory::Control
                    | GeneralCategory::Format
                    | GeneralCategory::LineSeparator
                    | GeneralCategory::ParagraphSeparator
            )
        })
        .collect();
    let name = seen.split(js::is_space).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    if (1..=40).contains(&js::len(&name)) { Ok(name) } else { Err(No) }
}

/* -------------------------------------------------------------------- rows */

const WORLD: &str = r#"w.id, w.game, w."ownerId", w.name, w.listed, w.code, w."passwordHash", w."passwordVersion",
    w."maxPlayers", w.epoch, w."hostId", w."hostKey", w."beatAt", w."leaseUntil", w."passTo", w."passUntil",
    w."playerIds", w.version, w.build, w."playedSeconds", w."lastPlayedAt", w."createdAt", coalesce(p."displayName", u.name),
    u.handle"#;
const FROM: &str =
    r#"hosted_world w join "user" u on u.id = w."ownerId" left join user_profile p on p."userId" = u.id"#;

#[derive(Clone)]
struct World {
    id: String,
    game: String,
    owner: String,
    name: String,
    listed: bool,
    code: String,
    password_hash: Option<String>,
    password_version: i32,
    most: i32,
    epoch: i32,
    host: Option<String>,
    host_key: Option<String>,
    beat_at: Option<At>,
    lease_until: Option<At>,
    pass_to: Option<String>,
    pass_until: Option<At>,
    players: Vec<String>,
    version: Option<String>,
    build: Option<String>,
    played: i32,
    last_played: Option<At>,
    created: At,
    owner_name: Option<String>,
    owner_handle: Option<String>,
}

impl World {
    fn read(row: &Row) -> Result<World, Fail> {
        Ok(World {
            id: row.try_get(0)?,
            game: row.try_get(1)?,
            owner: row.try_get(2)?,
            name: row.try_get(3)?,
            listed: row.try_get(4)?,
            code: row.try_get(5)?,
            password_hash: row.try_get(6)?,
            password_version: row.try_get(7)?,
            most: row.try_get(8)?,
            epoch: row.try_get(9)?,
            host: row.try_get(10)?,
            host_key: row.try_get(11)?,
            beat_at: row.try_get(12)?,
            lease_until: row.try_get(13)?,
            pass_to: row.try_get(14)?,
            pass_until: row.try_get(15)?,
            players: row.try_get::<_, Option<Vec<String>>>(16)?.unwrap_or_default(),
            version: row.try_get(17)?,
            build: row.try_get(18)?,
            played: row.try_get(19)?,
            last_played: row.try_get(20)?,
            created: row.try_get(21)?,
            owner_name: row.try_get(22)?,
            owner_handle: row.try_get(23)?,
        })
    }

    fn running(&self, now: At) -> bool {
        self.host.is_some() && self.lease_until.is_some_and(|until| until > now)
    }
}

/// `nameOf`.
fn name_of(name: Option<String>) -> String {
    name.filter(|name| !name.is_empty()).unwrap_or_else(|| "Somebody".to_owned())
}

#[derive(Serialize)]
struct Person {
    id: String,
    name: String,
    handle: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Shown {
    id: String,
    name: String,
    owner: Person,
    visibility: &'static str,
    locked: bool,
    running: bool,
    players: usize,
    max_players: i32,
    version: Option<String>,
    played_seconds: i32,
    last_played_at: Option<At>,
    created_at: At,
    mine: bool,
    member: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<String>,
}

fn show(row: &World, viewer: Option<&str>, member: bool, now: At) -> Shown {
    let running = row.running(now);
    let mine = viewer == Some(row.owner.as_str());
    Shown {
        id: row.id.clone(),
        name: row.name.clone(),
        owner: Person {
            id: row.owner.clone(),
            name: name_of(row.owner_name.clone()),
            handle: row.owner_handle.clone(),
        },
        visibility: if row.listed { "public" } else { "unlisted" },
        locked: row.password_hash.is_some(),
        running,
        players: if running { row.players.len() } else { 0 },
        max_players: row.most,
        version: row.version.clone(),
        played_seconds: row.played,
        last_played_at: row.last_played,
        created_at: row.created,
        mine,
        member,
        code: (mine || member).then(|| {
            let (first, last) = row.code.split_at_checked(4).unwrap_or((&row.code, ""));
            format!("{first}-{last}")
        }),
    }
}

async fn find(ctx: &Ctx, column: &str, value: &str) -> Result<Option<World>, Fail> {
    let sql = format!("select {WORLD} from {FROM} where w.{column} = $1");
    let row = ctx.db.one("hostedWorld.find", &sql, &[&value]).await?;
    row.as_ref().map(World::read).transpose()
}

struct Member {
    banned: bool,
    password_version: i32,
}

async fn member_of(ctx: &Ctx, world: &str, user: &str) -> Result<Option<Member>, Fail> {
    let sql = r#"select banned, "passwordVersion" from hosted_world_member where "worldId" = $1 and "userId" = $2"#;
    let row = ctx.db.one("hostedWorldMember.find", sql, &[&world, &user]).await?;
    row.map(|row| Ok(Member { banned: row.try_get(0)?, password_version: row.try_get(1)? })).transpose()
}

/// The world, for its owner alone. To anybody else it is not there.
async fn own(ctx: &Ctx, user: &str, id: &str) -> Result<World, Fail> {
    find(ctx, "id", id).await?.filter(|world| world.owner == user).ok_or_else(|| refuse("not_found"))
}

/* ----------------------------------------------------------------- finding */

const PAGE: usize = 40;
/// A public world nobody has opened for so long leaves the list.
const LISTED_DAYS: i64 = 60;

struct Search {
    game: &'static str,
    q: Option<String>,
    cursor: Option<String>,
}

impl Input for Search {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        let read = || {
            Ok::<_, Invalid>((query.one_of("game", GAMES)?, query.text("q", 0..=40)?, query.text("cursor", 0..=100)?))
        };
        let (Some(game), q, cursor) = read().map_err(|_| bad())? else { return Err(bad()) };
        Ok(Search { game, q: q.map(str::to_owned), cursor: cursor.map(str::to_owned) })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    worlds: Vec<Shown>,
    next_cursor: Option<String>,
}

async fn list(ctx: Ctx, search: Search) -> Result<reply::Json<Listed>, Fail> {
    let me = signed_in(&ctx)?;
    let now = At::now();
    let mut parts = search.cursor.as_deref().unwrap_or_default().split('_');
    let (ms, last) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
    let before = (!ms.is_empty() && !last.is_empty()).then(|| js::number(ms)).filter(|ms| ms.is_finite());
    // A moment the database has no place for is Node's to answer.
    if before.is_some_and(|ms| !(0.0..=253_402_300_799_999.0).contains(&ms)) {
        return Err(Fail::Node);
    }

    let mut sql = Sql::new(&format!("select {WORLD} from {FROM} where w.game = "));
    let game = sql.arg(search.game.to_owned());
    let since = sql.arg(now.plus(-LISTED_DAYS * js::DAY));
    sql.push(&format!(r#"{game} and w.listed and w."lastPlayedAt" > {since}"#));
    if let Some(q) = search.q.as_deref().map(js::trim).filter(|q| !q.is_empty()) {
        // Not escaped, as Node's is not.
        let q = sql.arg(format!("%{q}%"));
        sql.push(&format!(" and w.name ilike {q}"));
    }
    if let Some(ms) = before {
        let at = sql.arg(At(ms.trunc() as i64));
        let id = sql.arg(last.to_owned());
        sql.push(&format!(r#" and (w."lastPlayedAt" < {at} or (w."lastPlayedAt" = {at} and w.id < {id}))"#));
    }
    sql.push(&format!(r#" order by w."lastPlayedAt" desc, w.id desc limit {}"#, PAGE + 1));
    let rows = sql.all(&ctx.db, "hostedWorld.listed").await?;
    let rows = rows.iter().map(World::read).collect::<Result<Vec<_>, _>>()?;
    let page = &rows[..rows.len().min(PAGE)];

    let ids: Vec<String> = page.iter().map(|row| row.id.clone()).collect();
    let sql = r#"select "worldId", banned from hosted_world_member where "userId" = $1 and "worldId" = any($2)"#;
    let members = ctx.db.all("hostedWorldMember.ofPage", sql, &[&me, &ids]).await?;
    let members = members.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?)));
    let members = members.collect::<Result<HashMap<String, bool>, Fail>>()?;
    let worlds = page
        .iter()
        .filter(|row| members.get(&row.id) != Some(&true))
        .map(|row| show(row, Some(&me), members.contains_key(&row.id), now));
    let (mut running, idle): (Vec<_>, Vec<_>) = worlds.partition(|world| world.running);
    running.extend(idle);
    let next_cursor = page
        .last()
        .filter(|_| rows.len() > PAGE)
        .and_then(|row| row.last_played.map(|at| format!("{}_{}", at.0, row.id)));
    Ok(reply::Json(Listed { worlds: running, next_cursor }))
}

struct Game(&'static str);

impl Input for Game {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.one_of("game", GAMES).map_err(|_| bad())?.map(Game).ok_or_else(bad)
    }
}

#[derive(Serialize)]
struct Worlds {
    worlds: Vec<Shown>,
}

/// Own worlds, then those one has been in, the last visited first.
async fn mine(ctx: Ctx, Game(game): Game) -> Result<reply::Json<Worlds>, Fail> {
    let me = signed_in(&ctx)?;
    let own =
        format!(r#"select {WORLD} from {FROM} where w.game = $1 and w."ownerId" = $2 order by w."createdAt" desc"#);
    let member = format!(
        r#"select {WORLD} from hosted_world_member m join {FROM} on w.id = m."worldId"
        where m."userId" = $2 and not m.banned and w.game = $1 and w."ownerId" <> $2
        order by m."lastSeenAt" desc, m."worldId", m."userId" limit 60"#
    );
    let args: [&dyn crate::db::Arg; 2] = [&game, &me];
    let (own, member) = tokio::try_join!(
        ctx.db.all("hostedWorld.own", &own, &args),
        ctx.db.all("hostedWorld.member", &member, &args),
    )?;
    let now = At::now();
    let worlds = own.iter().chain(&member).map(|row| World::read(row).map(|row| show(&row, Some(&me), true, now)));
    Ok(reply::Json(Worlds { worlds: worlds.collect::<Result<_, _>>()? }))
}

/// No 0, O, 1 or I: people read these out to each other.
const CODE_LETTERS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// What somebody typed, or a whole invite link, as it is stored. None when it cannot be a code.
fn read_code(typed: &str) -> Option<String> {
    let start = js::trim(typed).split(['?', '#']).next().unwrap_or_default();
    let last = start.split('/').rfind(|part| !part.is_empty()).unwrap_or_default();
    let code: String = last.to_uppercase().chars().filter(|c| !js::is_space(*c) && *c != '-').collect();
    (code.len() == 8 && code.bytes().all(|b| CODE_LETTERS.contains(&b))).then_some(code)
}

/// Not one of the letters is missed or favoured: there are 32.
fn fresh_code() -> Result<String, Fail> {
    let mut bytes = [0; 8];
    getrandom::fill(&mut bytes).map_err(Fail::broke)?;
    Ok(bytes.iter().map(|byte| char::from(CODE_LETTERS[usize::from(*byte) % CODE_LETTERS.len()])).collect())
}

#[derive(Serialize)]
struct One {
    world: Shown,
}

/// What stands behind a code. Whoever has the code sees the world, never where it runs.
async fn by_code(ctx: Ctx, (): ()) -> Result<reply::Json<One>, Fail> {
    let row = match read_code(ctx.param("code")) {
        Some(code) => find(&ctx, "code", &code).await?,
        None => None,
    };
    let row = row.ok_or_else(|| refuse("not_found"))?;
    let viewer = ctx.user_id().map(str::to_owned);
    let member = match &viewer {
        Some(user) => member_of(&ctx, &row.id, user).await?.is_some_and(|member| !member.banned),
        None => false,
    };
    Ok(reply::Json(One { world: show(&row, viewer.as_deref(), member, At::now()) }))
}

#[derive(Serialize)]
struct Me {
    user: Myself,
}

#[derive(Serialize)]
struct Myself {
    id: String,
    name: String,
    handle: Option<String>,
    who: String,
}

/// The same person in every world, for the game's records (`whoOf`).
fn who_of(user: &str) -> String {
    let digest = Sha256::digest(format!("world-player:{user}"));
    digest.iter().take(8).map(|byte| format!("{byte:02x}")).collect()
}

/// The name a member goes by, and their handle. None when there is no such member.
async fn person(ctx: &Ctx, id: &str) -> Result<Option<(String, Option<String>)>, Fail> {
    let sql = r#"select coalesce(p."displayName", u.name), u.handle from "user" u
        left join user_profile p on p."userId" = u.id where u.id = $1"#;
    let row = ctx.db.one("user.worldPerson", sql, &[&id]).await?;
    row.map(|row| Ok((name_of(row.try_get(0)?), row.try_get(1)?))).transpose()
}

async fn me(ctx: Ctx, (): ()) -> Result<reply::Json<Me>, Fail> {
    let id = signed_in(&ctx)?;
    let (name, handle) = person(&ctx, &id).await?.ok_or_else(|| refuse("sign_in"))?;
    let who = who_of(&id);
    Ok(reply::Json(Me { user: Myself { id, name, handle, who } }))
}

/* ------------------------------------------------------------------- saves */

#[derive(Serialize)]
struct Saves {
    saves: Vec<Save>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Save {
    id: String,
    created_at: At,
    played_seconds: i32,
    size: i32,
    version: Option<String>,
    by: Option<String>,
}

/// The saves the owner can go back to.
async fn saves(ctx: Ctx, (): ()) -> Result<reply::Json<Saves>, Fail> {
    let me = signed_in(&ctx)?;
    let id = ctx.param("id");
    let sql = r#"select "ownerId" from hosted_world where id = $1"#;
    let world = ctx.db.one("hostedWorld.owner", sql, &[&id]).await?;
    let owner: Option<String> = world.map(|row| row.try_get(0)).transpose()?;
    if owner.as_ref() != Some(&me) {
        return Err(refuse("not_found"));
    }
    let sql = r#"select s.id, s."createdAt", s."playedSeconds", s.size, s.version, u.id, coalesce(p."displayName", u.name)
        from hosted_world_save s left join "user" u on u.id = s."byId" left join user_profile p on p."userId" = u.id
        where s."worldId" = $1 order by s."createdAt" desc, s.id desc"#;
    let rows = ctx.db.all("hostedWorldSave.list", sql, &[&id]).await?;
    let saves = rows.iter().map(|row| {
        let by: Option<String> = row.try_get(5)?;
        Ok(Save {
            id: row.try_get(0)?,
            created_at: row.try_get(1)?,
            played_seconds: row.try_get(2)?,
            size: row.try_get(3)?,
            version: row.try_get(4)?,
            by: match by {
                Some(_) => Some(name_of(row.try_get(6)?)),
                None => None,
            },
        })
    });
    Ok(reply::Json(Saves { saves: saves.collect::<Result<_, Fail>>()? }))
}

/* --------------------------------------------------------------- passwords */

/// `scrypt` with Node's cost: N = 16384, r = 8, p = 1, 32 bytes, of the password in NFKC.
fn derive(password: &str, salt: &[u8]) -> Result<[u8; 32], Fail> {
    let password: String = password.nfkc().collect();
    let params = scrypt::Params::new(14, 8, 1).map_err(Fail::broke)?;
    let mut key = [0; 32];
    scrypt::scrypt(password.as_bytes(), salt, &params, &mut key).map_err(Fail::broke)?;
    Ok(key)
}

fn hash_with(password: &str, salt: &[u8]) -> Result<String, Fail> {
    Ok(format!("{}.{}", URL_SAFE_NO_PAD.encode(salt), URL_SAFE_NO_PAD.encode(derive(password, salt)?)))
}

/// On a thread of its own: it takes tens of milliseconds and 16 MB.
async fn hash_password(password: String) -> Result<String, Fail> {
    let mut salt = [0; 16];
    getrandom::fill(&mut salt).map_err(Fail::broke)?;
    tokio::task::spawn_blocking(move || hash_with(&password, &salt)).await.map_err(Fail::broke)?
}

fn check_password(stored: &str, password: &str) -> Result<bool, Fail> {
    let mut parts = stored.split('.');
    let (Some(salt), Some(key)) = (parts.next(), parts.next()) else { return Ok(false) };
    let (Ok(salt), Ok(key)) = (URL_SAFE_NO_PAD.decode(salt), URL_SAFE_NO_PAD.decode(key)) else { return Ok(false) };
    if salt.is_empty() || key.len() != 32 {
        return Ok(false);
    }
    // The comparison is as long whatever differs.
    let got = derive(password, &salt)?;
    Ok(got.iter().zip(&key).fold(0, |all, (a, b)| all | (a ^ b)) == 0)
}

/* ------------------------------------------------------------------- owner */

struct New {
    game: &'static str,
    name: String,
    listed: bool,
    password: Option<String>,
    most: i32,
}

impl Input for New {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body).map_err(body)?;
        let read = || {
            Ok::<_, No>(New {
                game: fields.must("game", one_of(GAMES))?,
                name: fields.must("name", world_name)?,
                listed: fields.must("visibility", one_of(VISIBILITY))? == "public",
                password: fields.maybe("password", text(1..=64))?.map(str::to_owned),
                most: fields.must("maxPlayers", integer(1..=32))? as i32,
            })
        };
        read().map_err(body)
    }
}

async fn create(ctx: Ctx, new: New) -> Result<reply::Json<One>, Fail> {
    let me = signed_in(&ctx)?;
    let sql = r#"select count(*) from hosted_world where "ownerId" = $1 and game = $2"#;
    let count: i64 = match ctx.db.one("hostedWorld.count", sql, &[&me, &new.game]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    if count >= 3 {
        return Err(saying("too_many", "You have 3 worlds already. Delete one first."));
    }
    let code = fresh_code()?;
    let password = match new.password {
        Some(password) => Some(hash_password(password).await?),
        None => None,
    };
    let id = crate::id::cuid();
    let sql = r#"insert into hosted_world
        (id, game, "ownerId", name, listed, code, "passwordHash", "maxPlayers", "updatedAt", "createdAt")
        values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $9)"#;
    let args: [&dyn crate::db::Arg; 9] =
        [&id, &new.game, &me, &new.name, &new.listed, &code, &password, &new.most, &At::now()];
    ctx.db.all("hostedWorld.create", sql, &args).await?;
    let row = own(&ctx, &me, &id).await?;
    Ok(reply::Json(One { world: show(&row, Some(&me), true, At::now()) }))
}

struct Change {
    name: Option<String>,
    listed: Option<bool>,
    /// The inner None takes the password away.
    password: Option<Option<String>>,
    new_code: bool,
}

impl Input for Change {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body).map_err(body)?;
        let read = || {
            Ok::<_, No>(Change {
                name: fields.maybe("name", world_name)?,
                listed: fields.maybe("visibility", one_of(VISIBILITY))?.map(|visibility| visibility == "public"),
                password: fields.nullable("password", text(1..=64))?.map(|password| password.map(str::to_owned)),
                new_code: fields.maybe("newCode", boolean)?.unwrap_or(false),
            })
        };
        read().map_err(body)
    }
}

async fn change(ctx: Ctx, change: Change) -> Result<reply::Json<One>, Fail> {
    let me = signed_in(&ctx)?;
    let id = ctx.param("id").to_owned();
    own(&ctx, &me, &id).await?;
    // With nothing to change, Node writes nothing at all, and the time of the last change stays.
    let nothing = change.name.is_none() && change.listed.is_none() && change.password.is_none() && !change.new_code;
    let mut sql = Sql::new(r#"update hosted_world set "updatedAt" = "#);
    let now = sql.arg(At::now());
    sql.push(&now);
    if let Some(name) = change.name {
        let name = sql.arg(name);
        sql.push(&format!(", name = {name}"));
    }
    if let Some(listed) = change.listed {
        let listed = sql.arg(listed);
        sql.push(&format!(", listed = {listed}"));
    }
    if let Some(password) = change.password {
        sql.push(r#", "passwordVersion" = "passwordVersion" + 1"#);
        let hash = match password {
            Some(password) => Some(hash_password(password).await?),
            None => None,
        };
        let hash = sql.arg(hash);
        sql.push(&format!(r#", "passwordHash" = {hash}"#));
    }
    if change.new_code {
        let code = sql.arg(fresh_code()?);
        sql.push(&format!(", code = {code}"));
    }
    let of = sql.arg(id.clone());
    sql.push(&format!(" where id = {of} returning id"));
    // Gone between the two: Node's `update` then throws.
    if !nothing && sql.one(&ctx.db, "hostedWorld.change").await?.is_none() {
        return Err(Fail::broke("the world is gone"));
    }
    let row = own(&ctx, &me, &id).await?;
    Ok(reply::Json(One { world: show(&row, Some(&me), true, At::now()) }))
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

struct Ban {
    user: String,
    banned: bool,
}

impl Input for Ban {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body).map_err(body)?;
        let read = || {
            Ok::<_, No>(Ban {
                user: fields.must("userId", text(1..=64))?.to_owned(),
                banned: fields.must("banned", boolean)?,
            })
        };
        read().map_err(body)
    }
}

/// Shuts somebody out, or lets them back in. If they host just now, the world is free for the others at once.
async fn ban(ctx: Ctx, ban: Ban) -> Result<reply::Json<Done>, Fail> {
    let me = signed_in(&ctx)?;
    let id = ctx.param("id");
    let world = own(&ctx, &me, id).await?;
    if ban.user == me {
        return Err(saying("bad_input", "It is your world."));
    }
    let sql = r#"update hosted_world_member set banned = $3 where "worldId" = $1 and "userId" = $2 returning "userId""#;
    let changed = ctx.db.all("hostedWorldMember.ban", sql, &[&id, &ban.user, &ban.banned]).await?;
    if ban.banned {
        if changed.is_empty() {
            return Err(saying("not_found", "They have never been in this world."));
        }
        if world.host.as_deref() == Some(&ban.user) {
            end_hosting(&ctx, id, &ban.user, None).await?;
        }
    }
    Ok(reply::Json(Done { ok: true }))
}

/// A member no longer. The world leaves their list. A ban stays.
async fn leave(ctx: Ctx, (): ()) -> Result<reply::Json<Done>, Fail> {
    let me = signed_in(&ctx)?;
    let sql = r#"delete from hosted_world_member where "worldId" = $1 and "userId" = $2 and not banned"#;
    ctx.db.all("hostedWorldMember.leave", sql, &[&ctx.param("id"), &me]).await?;
    Ok(reply::Json(Done { ok: true }))
}

/* ---------------------------------------------------------------- the host */

struct Beat {
    epoch: i32,
    players: Vec<String>,
    seconds: f64,
}

impl Input for Beat {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body).map_err(body)?;
        let read = || {
            Ok::<_, No>(Beat {
                epoch: fields.must("epoch", integer(EPOCHS))? as i32,
                players: fields.must("players", array(0..=64, |id| text(1..=64)(id).map(str::to_owned)))?,
                seconds: fields.must("seconds", |seconds| {
                    seconds.as_f64().filter(|seconds| (0.0..=2_000_000_000.0).contains(seconds)).ok_or(No)
                })?,
            })
        };
        read().map_err(body)
    }
}

#[derive(Serialize)]
struct Beaten {
    ok: bool,
    banned: Vec<String>,
}

async fn beat(ctx: Ctx, beat: Beat) -> Result<reply::Json<Beaten>, Fail> {
    let me = signed_in(&ctx)?;
    let id = ctx.param("id");
    let now = At::now();
    let sql = r#"select "userId", banned from hosted_world_member where "worldId" = $1 and "userId" = any($2)"#;
    let rows = ctx.db.all("hostedWorldMember.named", sql, &[&id, &beat.players]).await?;
    let (mut banned, mut inside) = (Vec::new(), HashSet::new());
    for row in &rows {
        let user: String = row.try_get(0)?;
        if row.try_get(1)? {
            banned.push(user);
        } else {
            inside.insert(user);
        }
    }
    let sql = r#"select "ownerId" from hosted_world where id = $1"#;
    if let Some(row) = ctx.db.one("hostedWorld.owner", sql, &[&id]).await? {
        inside.insert(row.try_get(0)?);
    }
    // Only who has been let in counts, whatever the host says.
    let mut players = vec![me.clone()];
    for player in &beat.players {
        if *player != me && inside.contains(player) && !players.contains(player) {
            players.push(player.clone());
        }
    }
    let sql = r#"update hosted_world set "beatAt" = $4, "leaseUntil" = $5, "lastPlayedAt" = $4, "playerIds" = $6,
        "playedSeconds" = $7, "updatedAt" = $4 where id = $1 and epoch = $2 and "hostId" = $3 returning id"#;
    let lease = now.plus(LEASE_MS);
    let played = beat.seconds.floor() as i32;
    let args: [&dyn crate::db::Arg; 7] = [&id, &beat.epoch, &me, &now, &lease, &players, &played];
    if ctx.db.all("hostedWorld.beat", sql, &args).await?.is_empty() {
        return Err(refuse("not_host"));
    }
    Ok(reply::Json(Beaten { ok: true, banned }))
}

struct Pass {
    epoch: i32,
    to: String,
}

impl Input for Pass {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body).map_err(body)?;
        let read = || {
            Ok::<_, No>(Pass {
                epoch: fields.must("epoch", integer(EPOCHS))? as i32,
                to: fields.must("to", text(1..=64))?.to_owned(),
            })
        };
        read().map_err(body)
    }
}

/// Keeps the world for one player for a moment, who then hosts it.
async fn pass(ctx: Ctx, pass: Pass) -> Result<reply::Json<Done>, Fail> {
    let me = signed_in(&ctx)?;
    let id = ctx.param("id");
    let world = find(&ctx, "id", id).await?;
    let may = if world.as_ref().is_some_and(|world| world.owner == pass.to) {
        true
    } else {
        member_of(&ctx, id, &pass.to).await?.is_some_and(|member| !member.banned)
    };
    if world.is_none() || !may || pass.to == me {
        return Err(refuse("bad_input"));
    }
    let now = At::now();
    let sql = r#"update hosted_world set "passTo" = $4, "passUntil" = $5, "updatedAt" = $6
        where id = $1 and epoch = $2 and "hostId" = $3 returning id"#;
    let until = now.plus(PASS_MS);
    let args: [&dyn crate::db::Arg; 6] = [&id, &pass.epoch, &me, &pass.to, &until, &now];
    if ctx.db.all("hostedWorld.pass", sql, &args).await?.is_empty() {
        return Err(refuse("not_host"));
    }
    Ok(reply::Json(Done { ok: true }))
}

struct Rest {
    epoch: i32,
}

impl Input for Rest {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body).map_err(body)?;
        Ok(Rest { epoch: fields.must("epoch", integer(EPOCHS)).map_err(body)? as i32 })
    }
}

/// The host has gone and nobody took over. The next to come hosts.
async fn rest(ctx: Ctx, rest: Rest) -> Result<reply::Json<Done>, Fail> {
    let me = signed_in(&ctx)?;
    if !end_hosting(&ctx, ctx.param("id"), &me, Some(rest.epoch)).await? {
        return Err(refuse("not_host"));
    }
    Ok(reply::Json(Done { ok: true }))
}

async fn end_hosting(ctx: &Ctx, id: &str, host: &str, epoch: Option<i32>) -> Result<bool, Fail> {
    let sql = r#"update hosted_world set "hostId" = null, "hostKey" = null, "leaseUntil" = null, "passTo" = null,
        "passUntil" = null, "playerIds" = '{}', "updatedAt" = $3
        where id = $1 and "hostId" = $2 and ($4::int4 is null or epoch = $4) returning id"#;
    let args: [&dyn crate::db::Arg; 4] = [&id, &host, &At::now(), &epoch];
    Ok(!ctx.db.all("hostedWorld.rest", sql, &args).await?.is_empty())
}

/* ---------------------------------------------------------------- entering */

/// By which door somebody comes.
#[derive(Default)]
struct Door<'a> {
    id: Option<&'a str>,
    code: Option<&'a str>,
    password: Option<&'a str>,
    game: Option<&'a str>,
}

/// Whether somebody may enter, by code, by the list, or because they have before. Makes them a member.
async fn admit(ctx: &Ctx, user: &str, door: Door<'_>) -> Result<World, Fail> {
    let code = door.code.and_then(read_code);
    let row = match (door.id, &code) {
        (Some(id), _) => find(ctx, "id", id).await?,
        (None, Some(code)) => find(ctx, "code", code).await?,
        (None, None) => None,
    };
    let row = row.filter(|row| door.game.is_none_or(|game| row.game == game)).ok_or_else(|| refuse("not_found"))?;
    if row.owner == user {
        return Ok(row);
    }

    let member = member_of(ctx, &row.id, user).await?;
    // An id alone opens only what is listed. Without this, a ban would also tell that the world exists.
    if code.is_none() && !row.listed && member.is_none() {
        return Err(refuse("not_found"));
    }
    if member.as_ref().is_some_and(|member| member.banned) {
        return Err(refuse("banned"));
    }
    if let Some(hash) = row.password_hash.as_ref().filter(|hash| !hash.is_empty())
        && member.as_ref().map(|member| member.password_version) != Some(row.password_version)
    {
        let password = door.password.ok_or_else(|| refuse("password_needed"))?;
        // The true limits, without the site's generous factor: this is a guess at a secret. Both count.
        let tries = Limit::new("world-password", 10.0, TEN_MINUTES).exact();
        let tries = ctx.limiter.check(&tries, &format!("{user}:{}", row.id)).await;
        let all = Limit::new("world-password-all", 200.0, TEN_MINUTES).exact();
        let all = ctx.limiter.check(&all, &row.id).await;
        if tries.is_some() || all.is_some() {
            return Err(refuse("too_many"));
        }
        let (hash, password) = (hash.clone(), password.to_owned());
        let right = tokio::task::spawn_blocking(move || check_password(&hash, &password));
        if !right.await.map_err(Fail::broke)?? {
            return Err(refuse("wrong_password"));
        }
    }
    let sql = r#"insert into hosted_world_member ("worldId", "userId", "passwordVersion", "lastSeenAt", "joinedAt")
        values ($1, $2, $3, $4, $4) on conflict ("worldId", "userId")
        do update set "passwordVersion" = excluded."passwordVersion", "lastSeenAt" = excluded."lastSeenAt""#;
    let args: [&dyn crate::db::Arg; 4] = [&row.id, &user, &row.password_version, &At::now()];
    ctx.db.all("hostedWorldMember.admit", sql, &args).await?;
    Ok(row)
}

struct Enter {
    code: String,
    password: Option<String>,
}

impl Input for Enter {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body).map_err(body)?;
        let read = || {
            Ok::<_, No>(Enter {
                code: fields.must("code", text(0..=40))?.to_owned(),
                password: fields.maybe("password", text(0..=64))?.map(str::to_owned),
            })
        };
        read().map_err(body)
    }
}

/// Enter from the website: from then on the world is in the player's own list in the game.
async fn enter(ctx: Ctx, enter: Enter) -> Result<reply::Json<One>, Fail> {
    let me = signed_in(&ctx)?;
    let password = enter.password.as_deref().filter(|password| !password.is_empty());
    let door = Door { code: Some(&enter.code), password, ..Door::default() };
    let row = admit(&ctx, &me, door).await?;
    Ok(reply::Json(One { world: show(&row, Some(&me), true, At::now()) }))
}

struct JoinAsk {
    game: &'static str,
    id: Option<String>,
    code: Option<String>,
    password: Option<String>,
    version: String,
    build: String,
    format: i32,
    lost: Option<i64>,
}

impl Input for JoinAsk {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body).map_err(body)?;
        let owned = |text: Option<&str>| text.filter(|text| !text.is_empty()).map(str::to_owned);
        let read = || {
            Ok::<_, No>(JoinAsk {
                game: fields.must("game", one_of(GAMES))?,
                id: owned(fields.maybe("id", text(1..=64))?),
                code: owned(fields.maybe("code", text(0..=40))?),
                password: owned(fields.maybe("password", text(0..=64))?),
                version: fields.must("version", text(1..=32))?.to_owned(),
                build: fields.must("build", text(1..=64))?.to_owned(),
                format: fields.must("format", integer(0..=1_000_000))? as i32,
                lost: fields.maybe("lost", integer(0..=js::MAX_SAFE_INTEGER))?,
            })
        };
        let ask = read().map_err(body)?;
        // Give an id or a code.
        if ask.id.is_some() == ask.code.is_some() {
            return Err(bad());
        }
        Ok(ask)
    }
}

/// A host calls every 10 s. Three missed calls and its world is free.
const LEASE_MS: i64 = 30_000;
/// Guests that lost the host may have the world once it has missed one call.
const LOST_MS: i64 = 13_000;
const PASS_MS: i64 = 30_000;

enum Turn {
    Host,
    Guest,
    Wait(i64),
    Refuse(&'static str),
}

/// What somebody who may enter becomes: the host, a guest of the host there is, or told to ask again shortly.
fn turn_of(world: &World, user: &str, build: &str, lost: Option<i64>, now: At) -> Turn {
    if let Some(to) = world.pass_to.as_deref().filter(|to| !to.is_empty())
        && world.pass_until.is_some_and(|until| until > now)
    {
        return if to == user { Turn::Host } else { Turn::Wait(1000) };
    }
    // Its host again, after a crash or on another machine. The new epoch ends whatever still runs under the old one.
    if !world.running(now) || world.host.as_deref() == Some(user) {
        return Turn::Host;
    }
    if lost == Some(i64::from(world.epoch)) {
        let silent = now.0 - world.beat_at.map_or(0, |at| at.0);
        return if silent >= LOST_MS { Turn::Host } else { Turn::Wait((LOST_MS - silent).min(1000)) };
    }
    if world.build.as_deref() != Some(build) {
        return Turn::Refuse("other_build");
    }
    if !world.players.iter().any(|player| player == user) && world.players.len() as i64 >= i64::from(world.most) {
        return Turn::Refuse("full");
    }
    Turn::Guest
}

/// `signNote`: what two players and the crossing trust each other by.
fn sign_note<T: Serialize>(payload: &T, key: &str) -> Result<String, Fail> {
    let text = URL_SAFE_NO_PAD.encode(js::stringify(payload)?);
    let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).map_err(Fail::broke)?;
    mac.update(text.as_bytes());
    Ok(format!("{text}.{}", URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())))
}

/// A guest knocks at once. A slow line and a second try fit in.
const GUEST_SECONDS: i64 = 120;
/// A host shows its note for as long as it hosts. A later epoch replaces it.
const HOST_SECONDS: i64 = 7 * 24 * 60 * 60;

#[derive(Serialize)]
struct Ticket<'a> {
    w: &'a str,
    e: i32,
    u: &'a str,
    i: String,
    n: &'a str,
    x: i64,
}

#[derive(Serialize)]
struct Note<'a> {
    w: &'a str,
    e: i32,
    u: &'a str,
    r: &'a str,
    x: i64,
}

#[derive(Serialize)]
struct Crossing {
    host: String,
    port: f64,
    token: String,
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

/// The key the crossing checks notes with. The same label as in deploy.sh, which gives the crossing its key.
fn crossing_key() -> Result<Option<String>, Fail> {
    if let Some(own) = env("CROSSING_SECRET") {
        return Ok(Some(own));
    }
    let Some(secret) = env("BETTER_AUTH_SECRET") else { return Ok(None) };
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).map_err(Fail::broke)?;
    mac.update(b"rmhstudios crossing v1");
    Ok(Some(mac.finalize().into_bytes().iter().map(|byte| format!("{byte:02x}")).collect()))
}

/// Where the crossing is, with the note that opens it. None where none is set up.
fn crossing_for(world: &str, epoch: i32, user: &str, role: &str, now: At) -> Result<Option<Crossing>, Fail> {
    let (Some(secret), Some(host)) = (crossing_key()?, env("CROSSING_HOST")) else { return Ok(None) };
    let x = now.0 / 1000 + if role == "host" { HOST_SECONDS } else { GUEST_SECONDS };
    let port = env("CROSSING_PORT").map_or(f64::NAN, |port| js::number(&port));
    let port = if port.is_nan() || port == 0.0 { 24600.0 } else { port };
    Ok(Some(Crossing { host, port, token: sign_note(&Note { w: world, e: epoch, u: user, r: role, x }, &secret)? }))
}

#[derive(Serialize)]
#[serde(tag = "role", rename_all = "lowercase")]
enum Joined {
    #[serde(rename_all = "camelCase")]
    Wait {
        world: Shown,
        retry_ms: i64,
    },
    Guest {
        world: Shown,
        epoch: i32,
        ticket: String,
        crossing: Option<Crossing>,
    },
    #[serde(rename_all = "camelCase")]
    Host {
        world: Shown,
        epoch: i32,
        host_key: String,
        has_save: bool,
        crossing: Option<Crossing>,
    },
}

/// The only way into a world, or to hosting it.
async fn join(ctx: Ctx, ask: JoinAsk) -> Result<reply::Json<Joined>, Fail> {
    let me = signed_in(&ctx)?;
    let door = Door {
        game: Some(ask.game),
        id: ask.id.as_deref(),
        code: ask.code.as_deref(),
        password: ask.password.as_deref(),
    };
    let row = admit(&ctx, &me, door).await?;
    let now = At::now();
    match turn_of(&row, &me, &ask.build, ask.lost, now) {
        Turn::Refuse(code) => Err(refuse(code)),
        Turn::Wait(retry_ms) => Ok(reply::Json(Joined::Wait { world: show(&row, Some(&me), true, now), retry_ms })),
        Turn::Guest => {
            let name = person(&ctx, &me).await?.map_or_else(|| "Somebody".to_owned(), |(name, _)| name);
            let ticket = Ticket {
                w: &row.id,
                e: row.epoch,
                u: &me,
                i: who_of(&me),
                n: js::head(&name, 40),
                x: now.0 / 1000 + GUEST_SECONDS,
            };
            let ticket = sign_note(&ticket, row.host_key.as_deref().unwrap_or_default())?;
            let crossing = crossing_for(&row.id, row.epoch, &me, "guest", now)?;
            let world = show(&row, Some(&me), true, now);
            Ok(reply::Json(Joined::Guest { world, epoch: row.epoch, ticket, crossing }))
        }
        Turn::Host => host(ctx, me, row, ask, now).await,
    }
}

async fn host(ctx: Ctx, me: String, row: World, ask: JoinAsk, now: At) -> Result<reply::Json<Joined>, Fail> {
    let sql = r#"select format from hosted_world_save where "worldId" = $1 order by "createdAt" desc, id desc limit 1"#;
    let save = ctx.db.one("hostedWorldSave.newest", sql, &[&row.id]).await?;
    let format: Option<i32> = save.as_ref().map(|row| row.try_get(0)).transpose()?.flatten();
    if format.is_some_and(|format| format > ask.format) {
        return Err(refuse("newer_save"));
    }
    let mut key = [0; 32];
    getrandom::fill(&mut key).map_err(Fail::broke)?;
    let host_key = URL_SAFE_NO_PAD.encode(key);
    let epoch = row.epoch.checked_add(1).ok_or_else(|| Fail::broke("the epochs are used up"))?;
    let lease = now.plus(LEASE_MS);
    let players = vec![me.clone()];
    // Two can ask in the same moment. The database gives it to one, the other asks again and finds a host. The host may
    // have called, or named another player, since the row was read: then nobody takes its world.
    let sql = r#"update hosted_world set epoch = $2, "hostId" = $3, "hostKey" = $4, "beatAt" = $5, "leaseUntil" = $6,
        "passTo" = null, "passUntil" = null, "playerIds" = $7, version = $8, build = $9, format = $10,
        "lastPlayedAt" = $5, "updatedAt" = $5
        where id = $1 and epoch = $11 and "beatAt" is not distinct from $12::timestamp
        and "passTo" is not distinct from $13::text and "passUntil" is not distinct from $14::timestamp returning id"#;
    let args: [&dyn crate::db::Arg; 14] = [
        &row.id,
        &epoch,
        &me,
        &host_key,
        &now,
        &lease,
        &players,
        &ask.version,
        &ask.build,
        &ask.format,
        &row.epoch,
        &row.beat_at,
        &row.pass_to,
        &row.pass_until,
    ];
    if ctx.db.all("hostedWorld.take", sql, &args).await?.is_empty() {
        return Ok(reply::Json(Joined::Wait { world: show(&row, Some(&me), true, now), retry_ms: 300 }));
    }
    let crossing = crossing_for(&row.id, epoch, &me, "host", now)?;
    let taken = World {
        epoch,
        host: Some(me.clone()),
        beat_at: Some(now),
        lease_until: Some(lease),
        pass_to: None,
        pass_until: None,
        players,
        version: Some(ask.version),
        build: Some(ask.build),
        last_played: Some(now),
        ..row
    };
    let world = show(&taken, Some(&me), true, now);
    Ok(reply::Json(Joined::Host { world, epoch, host_key, has_save: save.is_some(), crossing }))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Written by Node: scryptSync, createHmac and createHash of the same things.
    #[test]
    fn passwords_and_notes_are_nodes() {
        let salt: Vec<u8> = (0..16).collect();
        let stored = "AAECAwQFBgcICQoLDA0ODw.pJ6RjRArzXUhebGQboHJubxYFbHiQ1FYA0ztRPwdmJY";
        assert_eq!(hash_with("pässwörd ① x", &salt).unwrap(), stored);
        assert!(check_password(stored, "pässwörd 1 x").unwrap() && !check_password(stored, "password").unwrap());
        #[derive(Serialize)]
        struct Payload {
            w: &'static str,
            e: i32,
            u: &'static str,
            i: &'static str,
            n: &'static str,
            x: i64,
        }
        let note = Payload { w: "w1", e: 2, u: "u\"1", i: "abc", n: "Né 👍\u{1}", x: 100 };
        assert_eq!(
            sign_note(&note, "k").unwrap(),
            "eyJ3IjoidzEiLCJlIjoyLCJ1IjoidVwiMSIsImkiOiJhYmMiLCJuIjoiTsOpIPCfkY1cdTAwMDEiLCJ4IjoxMDB9.Ckg0Ud6gR2ndJgoJ1PLXH4uAyBs2Ouzd7gP77wnjZ_s"
        );
        assert_eq!(who_of("u1"), "4a9b4fe628ed16f0");
    }

    #[test]
    fn a_code_is_read_from_what_was_typed() {
        for typed in ["abcd-efgh", " https://rmhstudios.com/w/ABCDEFGH/?x=1 ", "abcd efgh#top"] {
            assert_eq!(read_code(typed).as_deref(), Some("ABCDEFGH"), "{typed}");
        }
        for wrong in ["", "abcd-efg0", "abcdefghj", "////"] {
            assert_eq!(read_code(wrong), None, "{wrong}");
        }
    }
}
