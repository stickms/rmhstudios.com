//! One game's cloud save, its history and its backups (`lib/game-saves/api`, `lib/game-saves/snapshots.server.ts`).
//! The list of them all is in `saves.rs`.

use bytes::Bytes;
use http::{Method, StatusCode, header};
use serde::Serialize;

use crate::db::{Arg, Tx};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::Reply;
use crate::valid::object;

/// `MAX_SAVE_BYTES`, `SNAPSHOT_KEEP`, `SNAPSHOT_INTERVAL_MS`.
const MOST: usize = 500_000;
const KEPT: i64 = 10;
const INTERVAL: i64 = 6 * 3_600_000;

pub fn endpoints() -> Vec<Endpoint> {
    const SAVE: Limit = Limit::new("game-save", 20.0, 60_000);
    const WIPE: Limit = Limit::new("game-wipe", 10.0, 60_000);
    vec![
        endpoint(Method::GET, "/api/game-saves/$gameId", load),
        endpoint(Method::POST, "/api/game-saves/$gameId", store).limit(SAVE).own_body(),
        endpoint(Method::DELETE, "/api/game-saves/$gameId", wipe).limit(WIPE),
        endpoint(Method::GET, "/api/game-saves/$gameId/snapshots", snapshots).limit(READ),
        endpoint(Method::GET, "/api/game-saves/$gameId/snapshots/$id", download).limit(READ),
        endpoint(Method::POST, "/api/game-saves/$gameId/restore", restore).limit(WRITE),
    ]
}

/// `isSharedSaveGame`: the listed games, and the one that is not listed.
fn shared(ctx: &Ctx) -> Option<String> {
    let game = ctx.param("gameId");
    let listed = game == "balatro" || ctx.build.saved_games.iter().any(|known| known == game);
    listed.then(|| game.to_owned())
}

fn unknown() -> Result<Reply, Fail> {
    Ok(Reply::error(404, "Unknown game"))
}

/// `JSON.stringify(value).length`.
fn size(value: &Json) -> Result<usize, Fail> {
    Ok(js::len(&String::from_utf8_lossy(&js::stringify(value)?)))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Loaded {
    save_data: Json,
    updated_at: Option<At>,
}

async fn load(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some(game) = shared(&ctx) else { return unknown() };
    let sql = r#"select "saveData", "updatedAt" from game_save where "userId" = $1 and "gameId" = $2"#;
    let loaded = match ctx.db.one("gameSave.one", sql, &[me, &game]).await? {
        Some(row) => Loaded { save_data: row.try_get(0)?, updated_at: Some(row.try_get(1)?) },
        None => Loaded { save_data: Json::Null, updated_at: None },
    };
    Reply::json(&loaded)
}

/// `snapshotBeforeWrite`: a copy of the live save, if there is one, and no more than are kept.
async fn keep(tx: &Tx, me: &String, game: &String, reason: &str) -> Result<(), Fail> {
    let sql = r#"select "saveData" from game_save where "userId" = $1 and "gameId" = $2"#;
    let Some(row) = tx.one("gameSave.current", sql, &[me, game]).await? else { return Ok(()) };
    let data: Json = row.try_get(0)?;
    let bytes = size(&data)? as i32;
    let sql = r#"insert into game_save_snapshot ("userId", "gameId", "saveData", "sizeBytes", reason)
        values ($1, $2, $3, $4, $5)"#;
    let args: [&dyn Arg; 5] = [me, game, &data, &bytes, &reason];
    tx.all("gameSaveSnapshot.create", sql, &args).await?;
    let sql = r#"delete from game_save_snapshot where id in (select id from game_save_snapshot
        where "userId" = $1 and "gameId" = $2 order by "createdAt" desc, id desc offset $3)"#;
    tx.all("gameSaveSnapshot.prune", sql, &[me, game, &KEPT]).await?;
    Ok(())
}

/// `snapshotIfDue`.
async fn keep_if_due(tx: &Tx, me: &String, game: &String) -> Result<(), Fail> {
    let sql = r#"select "createdAt" from game_save_snapshot where "userId" = $1 and "gameId" = $2
        order by "createdAt" desc limit 1"#;
    if let Some(row) = tx.one("gameSaveSnapshot.newest", sql, &[me, game]).await? {
        let newest: At = row.try_get(0)?;
        if At::now().0 - newest.0 < INTERVAL {
            return Ok(());
        }
    }
    keep(tx, me, game, "auto").await
}

async fn upsert(tx: &Tx, me: &String, game: &String, data: &Json) -> Result<At, Fail> {
    let sql = r#"insert into game_save (id, "userId", "gameId", "saveData", "updatedAt") values ($1, $2, $3, $4, $5)
        on conflict ("userId", "gameId") do update set "saveData" = excluded."saveData",
            "updatedAt" = excluded."updatedAt"
        returning "updatedAt""#;
    let (new, now) = (id::uuid_v7(), At::now());
    let args: [&dyn Arg; 5] = [&new, me, game, data, &now];
    Ok(tx.must("gameSave.upsert", sql, &args).await?.try_get(0)?)
}

/// The body unread: the handler reads it itself, after it has looked at the game.
struct Raw(Bytes);

impl Input for Raw {
    const BODY: bool = true;
    const RAW: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Raw(given.raw.clone()))
    }
}

/// `z.string().datetime()`: a date that there is, `T`, a time, `Z`.
fn iso_time(text: &str) -> Option<At> {
    let bytes = text.strip_suffix('Z')?.as_bytes();
    let digits = |at: usize, many: usize| -> Option<u32> {
        let part = bytes.get(at..at + many)?;
        part.iter().all(u8::is_ascii_digit).then(|| part.iter().fold(0, |n, d| n * 10 + u32::from(d - b'0')))
    };
    let sign = |at: usize, sign: u8| (bytes.get(at) == Some(&sign)).then_some(());
    let (year, month, day) = (digits(0, 4)?, digits(5, 2)?, digits(8, 2)?);
    sign(4, b'-')?;
    sign(7, b'-')?;
    sign(10, b'T')?;
    let (hour, minute) = (digits(11, 2)?, digits(14, 2)?);
    sign(13, b':')?;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    if !(1..=days).contains(&day) || hour > 23 || minute > 59 {
        return None;
    }
    if bytes.len() > 16 {
        sign(16, b':')?;
        if digits(17, 2)? > 59 {
            return None;
        }
        if bytes.len() > 19 {
            sign(19, b'.')?;
            let rest = &bytes[20..];
            if rest.is_empty() || !rest.iter().all(u8::is_ascii_digit) {
                return None;
            }
        }
    }
    At::parse(text)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    success: bool,
    updated_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Elsewhere {
    error: &'static str,
    updated_at: Option<At>,
}

async fn store(ctx: Ctx, Raw(raw): Raw) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let Some(game) = shared(&ctx) else { return unknown() };
    let Some(body) = Json::parse(String::from_utf8_lossy(&raw).as_bytes()) else {
        return Ok(Reply::error(400, "Invalid JSON body"));
    };
    // Node takes `null` apart and fails.
    if body.is_null() {
        return Err(Fail::broke("a save's body is null"));
    }
    let data = body.get("saveData").filter(|data| matches!(data, Json::Object(_) | Json::Array(_)));
    let Some(data) = data else { return Ok(Reply::error(400, "Missing or invalid saveData")) };
    let expected = match body.get("expectedUpdatedAt") {
        None => None,
        Some(Json::Null) => Some(None),
        Some(value) => match value.as_str().and_then(iso_time) {
            Some(at) => Some(Some(at)),
            None => return Ok(Reply::error(400, "Invalid expectedUpdatedAt")),
        },
    };
    if size(data)? > MOST {
        return Ok(Reply::error(413, "Payload too large"));
    }
    let tx = ctx.db.begin().await?;
    let Some(expected) = expected else {
        keep_if_due(&tx, &me, &game).await?;
        let updated_at = upsert(&tx, &me, &game, data).await?;
        tx.commit().await?;
        return Reply::json(&Saved { success: true, updated_at });
    };
    match compare_and_set(&tx, &me, &game, data, expected).await {
        Ok(Some(updated_at)) => {
            tx.commit().await?;
            return Reply::json(&Saved { success: true, updated_at });
        }
        Ok(None) => {}
        Err(error) if error.is_unique_violation() => {}
        Err(error) => return Err(error),
    }
    drop(tx);
    let sql = r#"select "updatedAt" from game_save where "userId" = $1 and "gameId" = $2"#;
    let now = ctx.db.one("gameSave.updatedAt", sql, &[&me, &game]).await?;
    let updated_at = now.map(|row| row.try_get(0)).transpose()?;
    Ok(Reply::json(&Elsewhere { error: "Save changed elsewhere", updated_at })?.status(StatusCode::CONFLICT))
}

/// Written only if the stored row is the one the writer last saw. None when it is not.
async fn compare_and_set(
    tx: &Tx,
    me: &String,
    game: &String,
    data: &Json,
    expected: Option<At>,
) -> Result<Option<At>, Fail> {
    let sql = r#"select "updatedAt" from game_save where "userId" = $1 and "gameId" = $2"#;
    let current = tx.one("gameSave.updatedAt", sql, &[me, game]).await?;
    let current: Option<At> = current.map(|row| row.try_get(0)).transpose()?;
    let Some(expected) = expected else {
        if current.is_some() {
            return Ok(None);
        }
        let sql = r#"insert into game_save (id, "userId", "gameId", "saveData", "updatedAt")
            values ($1, $2, $3, $4, $5) returning "updatedAt""#;
        let (new, now) = (id::uuid_v7(), At::now());
        let args: [&dyn Arg; 5] = [&new, me, game, data, &now];
        return Ok(Some(tx.must("gameSave.create", sql, &args).await?.try_get(0)?));
    };
    if current != Some(expected) {
        return Ok(None);
    }
    keep_if_due(tx, me, game).await?;
    let next = At(At::now().0.max(expected.0 + 1));
    let sql = r#"update game_save set "saveData" = $1, "updatedAt" = $2
        where "userId" = $3 and "gameId" = $4 and "updatedAt" = $5 returning id"#;
    let args: [&dyn Arg; 5] = [data, &next, me, game, &expected];
    Ok((tx.all("gameSave.claim", sql, &args).await?.len() == 1).then_some(next))
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

async fn wipe(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let Some(game) = shared(&ctx) else { return unknown() };
    let tx = ctx.db.begin().await?;
    keep(&tx, &me, &game, "before-delete").await?;
    let sql = r#"delete from game_save where "userId" = $1 and "gameId" = $2"#;
    tx.all("gameSave.delete", sql, &[&me, &game]).await?;
    tx.commit().await?;
    Reply::json(&Success { success: true })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    id: String,
    reason: String,
    size_bytes: i32,
    created_at: At,
}

#[derive(Serialize)]
struct Snapshots {
    snapshots: Vec<Snapshot>,
}

async fn snapshots(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some(game) = shared(&ctx) else { return unknown() };
    let sql = r#"select id, reason, "sizeBytes", "createdAt" from game_save_snapshot
        where "userId" = $1 and "gameId" = $2 order by "createdAt" desc, id desc limit $3"#;
    let rows = ctx.db.all("gameSaveSnapshot.list", sql, &[me, &game, &KEPT]).await?;
    let snapshots = rows.iter().map(|row| {
        Ok(Snapshot {
            id: row.try_get::<_, i64>(0)?.to_string(),
            reason: row.try_get(1)?,
            size_bytes: row.try_get(2)?,
            created_at: row.try_get(3)?,
        })
    });
    Reply::json(&Snapshots { snapshots: snapshots.collect::<Result<_, Fail>>()? })
}

/// `snapshotIdString`.
fn snapshot_id(text: &str) -> Option<i64> {
    let digits = (1..=18).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
    digits.then(|| text.parse().ok()).flatten()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Backup {
    format: &'static str,
    version: u8,
    game_id: String,
    saved_at: At,
    save_data: Json,
}

async fn download(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let not_found = || Ok(Reply::error(404, "Not found"));
    let (Some(game), Some(id)) = (shared(&ctx), snapshot_id(ctx.param("id"))) else { return not_found() };
    let sql = r#"select "saveData", "createdAt" from game_save_snapshot
        where id = $1 and "userId" = $2 and "gameId" = $3"#;
    let Some(row) = ctx.db.one("gameSaveSnapshot.one", sql, &[&id, me, &game]).await? else { return not_found() };
    let (data, at): (Json, At) = (row.try_get(0)?, row.try_get(1)?);
    let day = at.to_string().chars().take(10).collect::<String>();
    let name = format!("attachment; filename=\"{game}-{day}.json\"");
    let backup = Backup { format: "rmh-cloud-save", version: 1, game_id: game, saved_at: at, save_data: data };
    Ok(Reply::json(&backup)?
        .header(header::CONTENT_DISPOSITION, &name)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::CACHE_CONTROL, "private, no-store"))
}

/// `restoreBody`: a snapshot's id, or a backup of any kind, and not both.
enum Source {
    Snapshot(i64),
    Backup(Json),
}

impl Input for Source {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let snapshot = match fields.get("snapshotId") {
            Some(value) => Some(value.as_str().and_then(snapshot_id).ok_or(Invalid::Body)?),
            None => None,
        };
        match (snapshot, fields.get("backup")) {
            (Some(id), None) => Ok(Source::Snapshot(id)),
            (None, Some(backup)) => Ok(Source::Backup(backup.clone())),
            _ => Err(Invalid::Body),
        }
    }
}

/// `validateBackup`: the save in it, or the status and the sentence that refuse it.
fn validate(backup: &Json, game: &str) -> Result<Result<Json, (u16, &'static str)>, Fail> {
    let refused = |text| Ok(Err((400, text)));
    if backup.get("format").and_then(Json::as_str) != Some("rmh-cloud-save") {
        return refused("This is not a cloud save backup");
    }
    if backup.get("version").and_then(Json::as_f64) != Some(1.0) {
        return refused("This backup version is not supported");
    }
    if backup.get("gameId").and_then(Json::as_str) != Some(game) {
        return refused("This backup is for a different game");
    }
    if backup.get("savedAt").and_then(Json::as_str).and_then(At::parse).is_none() {
        return refused("The backup has no valid save date");
    }
    let Some(data @ Json::Object(_)) = backup.get("saveData") else {
        return refused("The backup does not contain a save");
    };
    if size(data)? > MOST {
        return Ok(Err((413, "The backup is too large")));
    }
    Ok(Ok(data.clone()))
}

async fn restore(ctx: Ctx, source: Source) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let Some(game) = shared(&ctx) else { return unknown() };
    let (snapshot, backup) = match source {
        Source::Snapshot(id) => (Some(id), None),
        Source::Backup(backup) => match validate(&backup, &game)? {
            Ok(data) => (None, Some(data)),
            Err((status, text)) => return Ok(Reply::error(status, text)),
        },
    };
    let tx = ctx.db.begin().await?;
    let data = match backup {
        Some(data) => data,
        None => {
            let sql = r#"select "saveData" from game_save_snapshot
                where id = $1 and "userId" = $2 and "gameId" = $3"#;
            let Some(row) = tx.one("gameSaveSnapshot.data", sql, &[&snapshot, &me, &game]).await? else {
                return Ok(Reply::error(404, "Snapshot not found"));
            };
            row.try_get(0)?
        }
    };
    keep(&tx, &me, &game, "before-restore").await?;
    let updated_at = upsert(&tx, &me, &game, &data).await?;
    tx.commit().await?;
    Reply::json(&Saved { success: true, updated_at })
}
