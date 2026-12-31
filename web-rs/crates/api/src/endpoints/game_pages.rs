//! What a game's page asks and a member says of it that is no score: their backlog, following it, its patch notes
//! (`lib/arcade/api`). Publishing a note is Node's, which queues the word to followers.

use http::{Method, header};
use serde::{Deserialize, Serialize};

use crate::cache::Keep;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, LIVE_LIST, Who, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::At;
use crate::limit::{READ, WRITE};
use crate::reply::{Json, Reply};
use crate::valid::{integer, object, one_of, text, trimmed};

const STATUSES: &[&str] = &["want", "playing", "finished", "completed", "dropped"];
const PAGE: usize = 20;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/arcade/backlog", backlog).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::PUT, "/api/arcade/backlog", set_backlog).limit(WRITE),
        endpoint(Method::DELETE, "/api/arcade/backlog", clear_backlog).limit(WRITE),
        endpoint(Method::GET, "/api/games/$gameId/follow", follow_state).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::PUT, "/api/games/$gameId/follow", follow).limit(WRITE),
        endpoint(Method::DELETE, "/api/games/$gameId/follow", unfollow).limit(WRITE),
        endpoint(Method::GET, "/api/games/$gameId/updates", updates)
            .for_whom(Who::Unasked)
            .limit(READ)
            .cached(LIVE_LIST)
            .not_micro(),
        endpoint(Method::GET, "/api/arcade/patch-notes", latest_note).for_whom(Who::Unasked).limit(READ),
        endpoint(Method::PATCH, "/api/arcade/patch-notes/$id", edit_note).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::DELETE, "/api/arcade/patch-notes/$id", delete_note).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::GET, "/api/arcade/patch-notes/admin/$gameId", all_notes).for_whom(Who::Admin).limit(READ),
    ]
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

fn unknown_game() -> Reply {
    Reply::error(404, "Unknown game")
}

/// `updatesGame`: a game of the catalogue that is played here (`isOffSite`).
fn has_updates(ctx: &Ctx, game: &str) -> bool {
    ctx.build.games.get(game).is_some_and(|game| game.href.starts_with('/') && !game.href.starts_with("//"))
}

struct Game(String);

impl Input for Game {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.text("gameId", 0..=64)?.map(|id| Game(id.to_owned())).ok_or(Invalid::Query)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    median_minutes: Option<f64>,
    count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Mine {
    status: String,
    finish_minutes: Option<i32>,
}

#[derive(Serialize)]
struct Backlog {
    stats: std::sync::Arc<Stats>,
    mine: Option<Mine>,
}

async fn backlog(ctx: Ctx, Game(game): Game) -> Result<Reply, Fail> {
    if !ctx.build.games.contains_key(&game) {
        return Ok(unknown_game());
    }
    let load = async || {
        let sql = r#"select percentile_cont(0.5) within group (order by "finishMinutes")::float8, count(*)
            from game_play_status
            where "gameId" = $1 and status in ('finished', 'completed') and "finishMinutes" is not null"#;
        let row = ctx.db.one("gamePlayStatus.median", sql, &[&game]).await?;
        let (median, count): (Option<f64>, i64) = match row {
            Some(row) => (row.try_get(0)?, row.try_get(1)?),
            None => (None, 0),
        };
        Ok(Stats { median_minutes: median.map(|median| (median + 0.5).floor()), count })
    };
    let key = format!("arcade:median:{game}");
    let stats = ctx.cache.get(&key, Keep::ms(300_000), load);
    let mine = async {
        let Some(me) = ctx.member() else { return Ok(None) };
        let sql = r#"select status::text, "finishMinutes" from game_play_status where "userId" = $1 and "gameId" = $2"#;
        let row = ctx.db.one("gamePlayStatus.own", sql, &[&me.id, &game]).await?;
        row.map(|row| Ok::<_, Fail>(Mine { status: row.try_get(0)?, finish_minutes: row.try_get(1)? })).transpose()
    };
    let (stats, mine) = tokio::try_join!(stats, mine)?;
    Reply::json(&Backlog { stats, mine })
}

struct Status {
    game: String,
    status: &'static str,
    minutes: Option<i32>,
}

impl Input for Status {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let game = fields.must("gameId", text(0..=64))?.to_owned();
        let status = fields.must("status", one_of(STATUSES))?;
        let minutes = fields.nullable("finishMinutes", integer(1..=60_000))?.flatten();
        Ok(Status { game, status, minutes: minutes.and_then(|minutes| i32::try_from(minutes).ok()) })
    }
}

async fn set_backlog(ctx: Ctx, new: Status) -> Result<Reply, Fail> {
    if !ctx.build.games.contains_key(&new.game) {
        return Ok(unknown_game());
    }
    let minutes = new.minutes.filter(|_| matches!(new.status, "finished" | "completed"));
    let sql = r#"insert into game_play_status (id, "userId", "gameId", status, "finishMinutes", "updatedAt")
        values ($1, $2, $3, $4, $5, $6)
        on conflict ("userId", "gameId") do update set status = $4, "finishMinutes" = $5, "updatedAt" = $6"#;
    let (id, now) = (cuid(), At::now());
    let args: [&dyn crate::db::Arg; 6] = [&id, &ctx.me()?.id, &new.game, &new.status, &minutes, &now];
    ctx.db.all("gamePlayStatus.put", sql, &args).await?;
    Reply::json(&Done { ok: true })
}

async fn clear_backlog(ctx: Ctx, Game(game): Game) -> Result<Json<Done>, Fail> {
    let sql = r#"delete from game_play_status where "userId" = $1 and "gameId" = $2"#;
    ctx.db.all("gamePlayStatus.delete", sql, &[&ctx.me()?.id, &game]).await?;
    Ok(Json(Done { ok: true }))
}

#[derive(Serialize)]
struct Follow {
    following: bool,
    followers: i64,
}

async fn state(ctx: &Ctx, game: &str) -> Result<Follow, Fail> {
    let sql = r#"select count(*), coalesce(bool_or("userId" = $2), false) from game_follow where "gameId" = $1"#;
    let member = ctx.member().map(|me| me.id.clone());
    let row = ctx.db.one("gameFollow.state", sql, &[&game, &member]).await?;
    let row = row.ok_or_else(|| Fail::broke("nothing was counted"))?;
    Ok(Follow { following: row.try_get(1)?, followers: row.try_get(0)? })
}

async fn follow_state(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    if !has_updates(&ctx, ctx.param("gameId")) {
        return Ok(Reply::error(404, "Not found"));
    }
    Reply::json(&state(&ctx, ctx.param("gameId")).await?)
}

async fn follow(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let game = ctx.param("gameId").to_owned();
    if !has_updates(&ctx, &game) {
        return Ok(Reply::error(404, "Not found"));
    }
    let sql =
        r#"insert into game_follow ("userId", "gameId") values ($1, $2) on conflict ("userId", "gameId") do nothing"#;
    ctx.db.all("gameFollow.follow", sql, &[&ctx.me()?.id, &game]).await?;
    Reply::json(&state(&ctx, &game).await?)
}

/// A title that stopped being listed can still be let go of: the row is the member's own.
async fn unfollow(ctx: Ctx, (): ()) -> Result<Json<Follow>, Fail> {
    let game = ctx.param("gameId").to_owned();
    let sql = r#"delete from game_follow where "userId" = $1 and "gameId" = $2"#;
    ctx.db.all("gameFollow.unfollow", sql, &[&ctx.me()?.id, &game]).await?;
    Ok(Json(state(&ctx, &game).await?))
}

/// `z.string().max(80).optional()`; what is no cursor of ours is the first page (`decodeUpdatesCursor`).
struct After(Option<(At, String)>);

impl Input for After {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let cursor = given.query.text("cursor", 0..=80)?.and_then(|cursor| {
            let (ms, id) = cursor.split_once('_')?;
            let digits = (1..=15).contains(&ms.len()) && ms.bytes().all(|b| b.is_ascii_digit());
            let name =
                (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
            (digits && name).then(|| Some((At(ms.parse().ok()?), id.to_owned())))?
        });
        Ok(After(cursor))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Note {
    id: String,
    version: String,
    title: String,
    body: String,
    created_at: At,
}

impl Note {
    fn read(row: &tokio_postgres::Row) -> Result<Note, Fail> {
        Ok(Note {
            id: row.try_get(0)?,
            version: row.try_get(1)?,
            title: row.try_get(2)?,
            body: row.try_get(3)?,
            created_at: row.try_get(4)?,
        })
    }
}

const NOTE: &str = r#"id, version::text, title::text, body::text, "createdAt""#;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Notes {
    notes: Vec<Note>,
    next_cursor: Option<String>,
}

async fn page(ctx: &Ctx, game: &str, After(after): After) -> Result<Reply, Fail> {
    let mut sql = crate::db::Sql::new(&format!(r#"select {NOTE} from game_patch_note where "gameId" = "#));
    let place = sql.arg(game.to_owned());
    sql.push(&place);
    if let Some((at, id)) = after {
        // A year of five digits is written with a sign, which the database does not read: Node's 500.
        if at.0 >= 253_402_300_800_000 {
            return Err(Fail::broke("a cursor past the year 9999"));
        }
        let (at, id) = (sql.arg(at), sql.arg(id));
        sql.push(&format!(r#" and ("createdAt" < {at} or ("createdAt" = {at} and id < {id}))"#));
    }
    sql.push(&format!(r#" order by "createdAt" desc, id desc limit {}"#, PAGE + 1));
    let rows = sql.all(&ctx.db, "gamePatchNote.page").await?;
    let notes = rows.iter().take(PAGE).map(Note::read).collect::<Result<Vec<_>, _>>()?;
    let next_cursor =
        notes.last().filter(|_| rows.len() > PAGE).map(|last| format!("{}_{}", last.created_at.0, last.id));
    Reply::json(&Notes { notes, next_cursor })
}

async fn updates(ctx: Ctx, after: After) -> Result<Reply, Fail> {
    if !has_updates(&ctx, ctx.param("gameId")) {
        return Ok(Reply::error(404, "Not found"));
    }
    page(&ctx, ctx.param("gameId"), after).await
}

async fn all_notes(ctx: Ctx, after: After) -> Result<Reply, Fail> {
    if !ctx.build.games.contains_key(ctx.param("gameId")) {
        return Ok(Reply::error(404, "Not found"));
    }
    page(&ctx, ctx.param("gameId"), after).await
}

struct Path(String);

impl Input for Path {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.text("path", 0..=80)?.map(|path| Path(path.to_owned())).ok_or(Invalid::Query)
    }
}

#[derive(Serialize, Deserialize)]
struct Latest {
    version: String,
    title: String,
    body: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Launch {
    game_id: Option<String>,
    note: Option<std::sync::Arc<Option<Latest>>>,
}

/// The cache key of a game's latest note, which every write of one drops.
fn latest_key(game: &str) -> String {
    format!("arcade:patch:{game}")
}

async fn latest_note(ctx: Ctx, Path(path): Path) -> Result<Reply, Fail> {
    let game = ctx.build.games.iter().filter(|(_, game)| game.href == path).map(|(id, _)| id).min().cloned();
    let note = match &game {
        Some(game) => {
            let load = async || {
                let sql = r#"select version::text, title::text, body::text from game_patch_note where "gameId" = $1
                    order by "createdAt" desc limit 1"#;
                let row = ctx.db.one("gamePatchNote.latest", sql, &[game]).await?;
                row.map(|row| {
                    Ok::<_, Fail>(Latest { version: row.try_get(0)?, title: row.try_get(1)?, body: row.try_get(2)? })
                })
                .transpose()
            };
            Some(ctx.cache.get(&latest_key(game), Keep::ms(300_000), load).await?)
        }
        None => None,
    };
    Ok(Reply::json(&Launch { game_id: game, note })?.header(header::CACHE_CONTROL, "public, max-age=60"))
}

struct Edit {
    title: String,
    body: String,
}

impl Input for Edit {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Edit {
            title: fields.must("title", trimmed(1..=120))?.to_owned(),
            body: fields.must("body", trimmed(1..=1000))?.to_owned(),
        })
    }
}

/// `logAdminAction`: what was done is done, whether or not it could be written down.
async fn audit(ctx: &Ctx, action: &str, note: &str, game: &str) -> Result<(), Fail> {
    let sql = r#"insert into admin_audit_log (id, "adminId", action, "targetType", "targetId", detail)
        values ($1, $2, $3, 'game_patch_note', $4, $5)"#;
    let (id, admin) = (cuid(), ctx.me()?.id.clone());
    if let Err(error) = ctx.db.all("adminAuditLog.create", sql, &[&id, &admin, &action, &note, &game]).await {
        eprintln!("[audit] failed to log action: {error:?}");
    }
    Ok(())
}

#[derive(Serialize)]
struct Edited {
    note: Note,
}

async fn edit_note(ctx: Ctx, new: Edit) -> Result<Reply, Fail> {
    let id = ctx.param("id").to_owned();
    let sql =
        format!(r#"update game_patch_note set title = $2, body = $3 where id = $1 returning {NOTE}, "gameId"::text"#);
    let Some(row) = ctx.db.one("gamePatchNote.edit", &sql, &[&id, &new.title, &new.body]).await? else {
        return Ok(Reply::error(404, "Not found"));
    };
    let game: String = row.try_get(5)?;
    ctx.cache.drop_key(&latest_key(&game)).await;
    audit(&ctx, "game_patch_note.edit", &id, &game).await?;
    Reply::json(&Edited { note: Note::read(&row)? })
}

async fn delete_note(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let id = ctx.param("id").to_owned();
    let sql = r#"delete from game_patch_note where id = $1 returning "gameId"::text"#;
    let Some(row) = ctx.db.one("gamePatchNote.delete", sql, &[&id]).await? else {
        return Ok(Reply::error(404, "Not found"));
    };
    let game: String = row.try_get(0)?;
    ctx.cache.drop_key(&latest_key(&game)).await;
    audit(&ctx, "game_patch_note.delete", &id, &game).await?;
    Reply::json(&Done { ok: true })
}
