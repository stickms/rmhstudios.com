//! The replay library and the race ghosts, read (`lib/replays.server.ts`, `lib/game/friend-ghosts.server.ts`).
//! Saving a replay or a ghost runs the game again or settles an assisted run, and stays Node's.

use std::collections::{HashMap, HashSet};

use http::{Method, header};
use serde::Serialize;
use tokio_postgres::Row;

use crate::cache::Keep;
use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{At, Json};
use crate::limit::{Limit, READ};
use crate::reply::Reply;
use crate::valid::{object, one_of};
use crate::visible;

/// `replayableGames` (`lib/game/replay.ts`): the game, its logic version, whether the server derives its score, and
/// whether fewer is better.
const GAMES: &[(&str, &str, bool, bool)] = &[
    ("lights-out", "lo-1", true, true),
    ("slice-it", "si-1", true, false),
    ("daily-puzzle", "dp-1", true, false),
    ("neon-driftway", "nd-ghost-1", false, false),
];
const GHOST: &str = "neon-driftway";
const PAGE: usize = 20;

pub fn endpoints() -> Vec<Endpoint> {
    const VISIBILITY: Limit = Limit::new("replay-visibility", 30.0, 60_000);
    const DELETE: Limit = Limit::new("replay-delete", 30.0, 60_000);
    vec![
        endpoint(Method::GET, "/api/replays/mine", mine).limit(READ),
        endpoint(Method::GET, "/api/replays/board", board).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/replays/ghost", ghost).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/replays/ghost/friends", friends).limit(READ),
        endpoint(Method::GET, "/api/replays/$id", one).for_whom(Who::Anybody),
        endpoint(Method::PATCH, "/api/replays/$id", set_visibility).limit(VISIBILITY),
        endpoint(Method::DELETE, "/api/replays/$id", delete).limit(DELETE),
    ]
}

fn replayable(game: &str) -> Option<&'static (&'static str, &'static str, bool, bool)> {
    GAMES.iter().find(|(known, ..)| *known == game)
}

/// `replayIdSchema`.
fn is_id(text: &str) -> bool {
    (1..=40).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn not_found() -> Result<Reply, Fail> {
    Ok(Reply::error(404, "Not found"))
}

#[derive(Serialize)]
struct Author {
    id: String,
    name: Option<String>,
    image: Option<String>,
    handle: Option<String>,
}

/// `userDisplaySelect` as resolved, of `"user" u left join user_profile up`.
const AUTHOR: &str = r#"u.id, coalesce(up."displayName", u.name), coalesce(up."customImage", u.image), u.handle"#;
const USERS: &str = r#""user" u on u.id = r."userId" left join user_profile up on up."userId" = u.id"#;

impl Author {
    fn read(row: &Row, at: usize) -> Result<Author, Fail> {
        Ok(Author {
            id: row.try_get(at)?,
            name: row.try_get(at + 1)?,
            image: row.try_get(at + 2)?,
            handle: row.try_get(at + 3)?,
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Mine {
    id: String,
    game: String,
    score: Option<i32>,
    duration_ms: i32,
    visibility: &'static str,
    kind: &'static str,
    created_at: At,
}

const LIBRARY: &str = r#"id, game, score, "durationMs", visibility, "createdAt""#;

/// `replayKind`.
fn kind(game: &str, proof: bool) -> &'static str {
    match () {
        () if proof => "speedrun",
        () if game == GHOST => "ghost",
        () => "run",
    }
}

fn library(row: &Row, proofs: &HashSet<String>) -> Result<Mine, Fail> {
    let (id, game): (String, String) = (row.try_get(0)?, row.try_get(1)?);
    let visibility: &str = row.try_get(4)?;
    Ok(Mine {
        kind: kind(&game, proofs.contains(&id)),
        visibility: if visibility == "public" { "public" } else { "unlisted" },
        score: row.try_get(2)?,
        duration_ms: row.try_get(3)?,
        created_at: row.try_get(5)?,
        id,
        game,
    })
}

async fn proofs(ctx: &Ctx, ids: &[String]) -> Result<HashSet<String>, Fail> {
    if ids.is_empty() {
        return Ok(HashSet::new());
    }
    let sql = r#"select "replayId" from speedrun_entry where "replayId" = any($1)"#;
    let rows = ctx.db.all("speedrunEntry.proofs", sql, &[&ids]).await?;
    rows.iter().map(|row| Ok(row.try_get(0)?)).collect()
}

struct MineQuery {
    game: Option<String>,
    cursor: Option<String>,
}

impl Input for MineQuery {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let game = given.query.last("game");
        let cursor = given.query.last("cursor");
        if game.is_some_and(|game| replayable(game).is_none()) || cursor.is_some_and(|cursor| !is_id(cursor)) {
            return Err(Invalid::Query);
        }
        Ok(MineQuery { game: game.map(str::to_owned), cursor: cursor.map(str::to_owned) })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MinePage {
    items: Vec<Mine>,
    next_cursor: Option<String>,
    games: Vec<String>,
}

async fn mine(ctx: Ctx, asked: MineQuery) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let mut sql = Sql::new(&format!(r#"select {LIBRARY} from game_replay where "userId" = "#));
    let member = sql.arg(me.clone());
    sql.push(&member);
    if let Some(game) = asked.game {
        let game = sql.arg(game);
        sql.push(&format!(" and game = {game}"));
    }
    let skip = usize::from(asked.cursor.is_some());
    if let Some(cursor) = asked.cursor {
        let cursor = sql.arg(cursor);
        sql.push(&format!(
            r#" and ("createdAt", id) <= (select "createdAt", id from game_replay where id = {cursor})"#
        ));
    }
    sql.push(&format!(r#" order by "createdAt" desc, id desc limit {} offset {skip}"#, PAGE + 1));
    let rows = sql.all(&ctx.db, "gameReplay.mine").await?;
    let ids = rows.iter().take(PAGE).map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;
    let games = r#"select game from game_replay where "userId" = $1 group by game order by game"#;
    let args: [&dyn Arg; 1] = [&me];
    let (proofs, games) = tokio::try_join!(proofs(&ctx, &ids), ctx.db.all("gameReplay.games", games, &args))?;
    let page = MinePage {
        items: rows.iter().take(PAGE).map(|row| library(row, &proofs)).collect::<Result<_, _>>()?,
        next_cursor: if rows.len() > PAGE { ids.last().cloned() } else { None },
        games: games.iter().map(|row| row.try_get(0)).collect::<Result<_, _>>()?,
    };
    Ok(Reply::json(&page)?.header(header::CACHE_CONTROL, "private, no-store"))
}

struct BoardQuery {
    game: &'static (&'static str, &'static str, bool, bool),
    seed: Option<i64>,
}

impl Input for BoardQuery {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query: &Query = given.query;
        let game = query.last("game").and_then(replayable).ok_or(Invalid::Query)?;
        let seed = query.integer("seed", 0..=99_999_999)?;
        if seed.is_some() && game.0 != "lights-out" {
            return Err(Invalid::Query);
        }
        Ok(BoardQuery { game, seed })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OnBoard {
    id: String,
    score: Option<i32>,
    duration_ms: i32,
    created_at: At,
    author: Author,
}

#[derive(Serialize)]
struct Board {
    items: Vec<OnBoard>,
}

async fn board(ctx: Ctx, asked: BoardQuery) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone());
    let &(game, version, trusted, lower) = asked.game;
    let mut items = Vec::new();
    if trusted {
        let mut left = visible::blocked(&ctx, viewer.as_deref()).await?;
        let hidden = visible::hidden_from_boards(&ctx).await?;
        left.extend(hidden.iter().filter(|id| Some(id.as_str()) != viewer.as_deref()).cloned());
        let mut sql = Sql::new(&format!(
            r#"select r.id, r.score, r."durationMs", r."createdAt", {AUTHOR} from game_replay r
            join {USERS} where r.visibility = 'public' and r.score is not null and r.game = "#
        ));
        let named = sql.arg(game.to_owned());
        let version = sql.arg(version.to_owned());
        let left = sql.arg(left);
        let now = sql.arg(At::now());
        sql.push(&format!(
            r#"{named} and r.version = {version} and r."userId" <> all({left})
            and (u."bannedUntil" is null or u."bannedUntil" <= {now})"#
        ));
        if let Some(seed) = asked.seed {
            let seed = sql.arg(seed);
            sql.push(&format!(" and r.data -> 'seed' = to_jsonb({seed}::int8)"));
        }
        let way = if lower { "asc" } else { "desc" };
        let take = if asked.seed.is_some() { 3 } else { 10 };
        sql.push(&format!(r#" order by r.score {way}, r."createdAt" desc, r.id limit {take}"#));
        for row in &sql.all(&ctx.db, "gameReplay.board").await? {
            items.push(OnBoard {
                id: row.try_get(0)?,
                score: row.try_get(1)?,
                duration_ms: row.try_get(2)?,
                created_at: row.try_get(3)?,
                author: Author::read(row, 4)?,
            });
        }
    }
    let kept = if viewer.is_some() { "private, no-store" } else { "public, max-age=30, s-maxage=60" };
    Ok(Reply::json(&Board { items })?.header(header::CACHE_CONTROL, kept).header(header::VARY, "Cookie"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct View {
    id: String,
    game: String,
    version: String,
    current_version: Option<&'static str>,
    version_match: bool,
    score: Option<i32>,
    duration_ms: i32,
    data: Json,
    visibility: String,
    created_at: At,
    author: Author,
}

#[derive(Serialize)]
struct OneReplay {
    replay: View,
}

async fn one(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = format!(
        r#"select r.id, r.game, r.version, r.score, r."durationMs", r.data, r.visibility, r."createdAt", {AUTHOR}
        from game_replay r join {USERS} where r.id = $1"#
    );
    let Some(row) = ctx.db.one("gameReplay.view", &sql, &[&ctx.param("id")]).await? else { return not_found() };
    let (game, version): (String, String) = (row.try_get(1)?, row.try_get(2)?);
    let current = replayable(&game).map(|known| known.1);
    let data: Json = row.try_get(5)?;
    let view = View {
        id: row.try_get(0)?,
        version_match: current == Some(version.as_str()),
        current_version: current,
        score: row.try_get(3)?,
        duration_ms: row.try_get(4)?,
        data: if data.is_null() { Json::Object(Vec::new()) } else { data },
        visibility: row.try_get(6)?,
        created_at: row.try_get(7)?,
        author: Author::read(&row, 8)?,
        game,
        version,
    };
    let viewer = ctx.member().map(|user| user.id.as_str());
    if viewer != Some(view.author.id.as_str())
        && (view.visibility != "public" || visible::blocked(&ctx, viewer).await?.contains(&view.author.id))
    {
        return not_found();
    }
    Reply::json(&OneReplay { replay: view })
}

struct Visibility(&'static str);

impl Input for Visibility {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Visibility(object(given.body)?.must("visibility", one_of(&["public", "unlisted"]))?))
    }
}

/// The 409 of an owner's action on a speedrun's proof.
fn refusal(error: &str, reason: &str) -> Result<Reply, Fail> {
    #[derive(Serialize)]
    struct Refused<'a> {
        error: &'a str,
        reason: &'a str,
    }
    Ok(Reply::json(&Refused { error, reason })?.status(http::StatusCode::CONFLICT))
}

const PROOF: &str = "This replay is the proof for a speedrun entry and cannot be deleted or unlisted.";

async fn set_visibility(ctx: Ctx, Visibility(next): Visibility) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id").to_owned();
    if !is_id(&id) {
        return not_found();
    }
    let sql = format!(r#"select {LIBRARY} from game_replay where id = $1 and "userId" = $2"#);
    let Some(row) = ctx.db.one("gameReplay.own", &sql, &[&id, me]).await? else { return not_found() };
    let proofs = proofs(&ctx, std::slice::from_ref(&id)).await?;
    let mut replay = library(&row, &proofs)?;
    if replay.kind == "speedrun" {
        return refusal(PROOF, "speedrun");
    }
    if replay.kind == "ghost" && next == "public" {
        return refusal("A race ghost is always unlisted.", "ghost");
    }
    let sql = r#"update game_replay set visibility = $1 where id = $2 and "userId" = $3"#;
    ctx.db.all("gameReplay.visibility", sql, &[&next, &id, me]).await?;
    replay.visibility = next;
    Reply::json(&replay)
}

async fn delete(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    #[derive(Serialize)]
    struct Done {
        ok: bool,
    }
    let me = &ctx.me()?.id;
    let id = ctx.param("id").to_owned();
    if !is_id(&id) {
        return not_found();
    }
    let sql = r#"select id from game_replay where id = $1 and "userId" = $2"#;
    if ctx.db.one("gameReplay.mineById", sql, &[&id, me]).await?.is_none() {
        return not_found();
    }
    if !proofs(&ctx, std::slice::from_ref(&id)).await?.is_empty() {
        return refusal(PROOF, "speedrun");
    }
    let sql = r#"delete from game_replay where id = $1 and "userId" = $2"#;
    ctx.db.all("gameReplay.delete", sql, &[&id, me]).await?;
    Reply::json(&Done { ok: true })
}

/// `friendIds`: mutual follows who are on the boards and not blocked either way.
async fn friend_ids(ctx: &Ctx, viewer: &str) -> Result<Vec<String>, Fail> {
    let sql = r#"select "followingId" from follow where "followerId" = $1 order by "createdAt" desc, id limit 5000"#;
    let load = async || visible::ids(ctx, "follow.ids", sql, viewer).await;
    let following = ctx.cache.get(&format!("following-ids:{viewer}"), Keep::ms(30_000), load).await?;
    if following.is_empty() {
        return Ok(Vec::new());
    }
    let sql = r#"select "followerId" from follow where "followerId" = any($1) and "followingId" = $2
        order by id limit 5000"#;
    let back = ctx.db.all("follow.back", sql, &[&*following, &viewer]).await?;
    let hidden = visible::hidden_from_boards(ctx).await?;
    let blocked = visible::blocked(ctx, Some(viewer)).await?;
    let mut ids = Vec::new();
    for row in &back {
        let id: String = row.try_get(0)?;
        if id != viewer && !hidden.contains(&id) && !blocked.contains(&id) && ids.len() < 500 {
            ids.push(id);
        }
    }
    Ok(ids)
}

async fn board_scores(ctx: &Ctx, ids: &[String]) -> Result<HashMap<String, i32>, Fail> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let sql = r#"select "userId", "highScore" from "NeonDriftwayPlayer" where "userId" = any($1) and "highScore" > 0"#;
    let rows = ctx.db.all("neonDriftwayPlayer.scores", sql, &[&ids]).await?;
    rows.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).collect()
}

/// The ghosts of one level at the game's version, of `game_replay r`.
fn ghosts(sql: &mut Sql, level: i64) {
    let level = sql.arg(level);
    sql.push(&format!(
        r#" r.game = 'neon-driftway' and r.version = 'nd-ghost-1' and r.data -> 'level' = to_jsonb({level}::int8)"#
    ));
}

/// An account that is not banned now and not waiting to be deleted, of `"user" u`.
fn active(sql: &mut Sql) {
    let now = sql.arg(At::now());
    sql.push(&format!(
        r#" and u."deletionScheduledAt" is null and (u."bannedUntil" is null or u."bannedUntil" <= {now})"#
    ));
}

/// `userChipSelect`.
#[derive(Serialize)]
struct Chip {
    id: String,
    handle: Option<String>,
    name: Option<String>,
    image: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Trace {
    replay_id: String,
    data: Json,
    owner: Chip,
}

const TRACE: &str = r#"select r.id, r.data, u.id, u.handle, u.name, u.image from game_replay r
    join "user" u on u.id = r."userId" where "#;

async fn trace(ctx: &Ctx, sql: Sql) -> Result<Option<Trace>, Fail> {
    let Some(row) = sql.one(&ctx.db, "gameReplay.ghost").await? else { return Ok(None) };
    Ok(Some(Trace {
        replay_id: row.try_get(0)?,
        data: row.try_get(1)?,
        owner: Chip { id: row.try_get(2)?, handle: row.try_get(3)?, name: row.try_get(4)?, image: row.try_get(5)? },
    }))
}

/// One member's best ghost, no better than `most` when that is said.
async fn best(
    ctx: &Ctx,
    member: &str,
    level: i64,
    most: Option<i32>,
    only_active: bool,
) -> Result<Option<Trace>, Fail> {
    let mut sql = Sql::new(TRACE);
    ghosts(&mut sql, level);
    let member = sql.arg(member.to_owned());
    sql.push(&format!(r#" and r."userId" = {member}"#));
    if let Some(most) = most {
        let most = sql.arg(most);
        sql.push(&format!(" and r.score <= {most}"));
    }
    if only_active {
        active(&mut sql);
    }
    sql.push(r#" order by r.score desc, r."createdAt" desc limit 1"#);
    trace(ctx, sql).await
}

struct GhostQuery {
    level: i64,
    vs: &'static str,
    friend: Option<String>,
}

fn level(query: &Query) -> Result<i64, Invalid> {
    if query.last("game") != Some(GHOST) {
        return Err(Invalid::Query);
    }
    query.integer("level", 1..=3)?.ok_or(Invalid::Query)
}

impl Input for GhostQuery {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        let level = level(query)?;
        let vs = query.one_of("vs", &["pb", "top", "friend"])?.unwrap_or("pb");
        let friend = query.text("friend", 1..=64)?.map(str::to_owned);
        if vs == "friend" && friend.is_none() {
            return Err(Invalid::Query);
        }
        Ok(GhostQuery { level, vs, friend })
    }
}

#[derive(Serialize)]
struct Ghost {
    ghost: Option<Trace>,
}

async fn ghost(ctx: Ctx, asked: GhostQuery) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone());
    if asked.vs == "friend" {
        let Some(viewer) = viewer else { return Ok(Reply::code(401, "UNAUTHORIZED", "Sign in to continue")) };
        let friend = asked.friend.unwrap_or_default();
        let mut found = None;
        if friend != viewer && friend_ids(&ctx, &viewer).await?.contains(&friend) {
            let limit = board_scores(&ctx, std::slice::from_ref(&friend)).await?.get(&friend).copied();
            if let Some(limit) = limit {
                found = best(&ctx, &friend, asked.level, Some(limit), true).await?;
            }
        }
        let Some(found) = found else {
            return Ok(Reply::code(404, "GHOST_FRIEND_UNAVAILABLE", "That ghost is not available"));
        };
        return Ok(Reply::json(&Ghost { ghost: Some(found) })?.header(header::CACHE_CONTROL, "private, max-age=60"));
    }
    let found = if asked.vs == "pb" {
        match &viewer {
            Some(viewer) => best(&ctx, viewer, asked.level, None, false).await?,
            None => None,
        }
    } else {
        top(&ctx, asked.level).await?
    };
    let reply = Reply::json(&Ghost { ghost: found })?;
    Ok(match reply.body.as_ref() {
        b"{\"ghost\":null}" => reply,
        _ => reply.header(header::CACHE_CONTROL, "private, max-age=300"),
    })
}

/// The best ghost among the first five of the validated board.
async fn top(ctx: &Ctx, level: i64) -> Result<Option<Trace>, Fail> {
    let hidden = visible::hidden_from_boards(ctx).await?;
    let take = 5 + hidden.len().min(200) as i64;
    let sql = r#"select "userId", "highScore" from "NeonDriftwayPlayer" order by "highScore" desc, id limit $1"#;
    let mut board = Vec::new();
    for row in &ctx.db.all("neonDriftwayPlayer.board", sql, &[&take]).await? {
        let member: Option<String> = row.try_get(0)?;
        if board.len() < 5 && !member.as_ref().is_some_and(|member| hidden.contains(member)) {
            board.push((member, row.try_get::<_, i32>(1)?));
        }
    }
    for (member, score) in board {
        let Some(member) = member.filter(|member| !member.is_empty()) else { continue };
        if let Some(found) = best(ctx, &member, level, Some(score), false).await? {
            return Ok(Some(found));
        }
    }
    Ok(None)
}

struct Level(i64);

impl Input for Level {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        level(given.query).map(Level)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Friend {
    user_id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    time_ms: i32,
}

#[derive(Serialize)]
struct Friends {
    friends: Vec<Friend>,
}

async fn friends(ctx: Ctx, Level(level): Level) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let ids = friend_ids(&ctx, &me).await?;
    let board = board_scores(&ctx, &ids).await?;
    let mut friends: Vec<Friend> = Vec::new();
    if !board.is_empty() {
        let mut sql = Sql::new(
            r#"select r."userId", r.score, r."durationMs", u.name, u.handle, u.image from game_replay r
            join "user" u on u.id = r."userId" where "#,
        );
        ghosts(&mut sql, level);
        let members = sql.arg(board.keys().cloned().collect::<Vec<_>>());
        sql.push(&format!(r#" and r."userId" = any({members})"#));
        active(&mut sql);
        sql.push(r#" order by r."durationMs""#);
        for row in &sql.all(&ctx.db, "gameReplay.friendGhosts").await? {
            let user_id: String = row.try_get(0)?;
            let score: Option<i32> = row.try_get(1)?;
            let within = board.get(&user_id).is_some_and(|limit| score.is_some_and(|score| score <= *limit));
            if !within || friends.iter().any(|friend| friend.user_id == user_id) {
                continue;
            }
            friends.push(Friend {
                time_ms: row.try_get(2)?,
                name: row.try_get(3)?,
                handle: row.try_get(4)?,
                image: row.try_get(5)?,
                user_id,
            });
            if friends.len() >= 20 {
                break;
            }
        }
    }
    Ok(Reply::json(&Friends { friends })?.header(header::CACHE_CONTROL, "private, max-age=60"))
}
