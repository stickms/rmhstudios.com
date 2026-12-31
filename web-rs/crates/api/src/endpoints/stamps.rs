//! Stamps and the walls they are collected on (`lib/profile/stamps.server.ts`). The picture is a
//! WebP under `profile-stamps/`.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use http::{Method, StatusCode, header};
use serde::Serialize;

use crate::App;
use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{At, DAY};
use crate::limit::{Limit, READ, WRITE};
use crate::multipart::Form;
use crate::people::{self, Person};
use crate::picture::{self, Format, Want};
use crate::profile_modules;
use crate::reply::Reply;
use crate::storage::keys;
use crate::{id, js, sniff};

const WALL: Limit = Limit::new("stamp-wall", 60.0, 60_000);
/// The stamps on one wall.
const MOST_ON_WALL: i64 = 50;
const PAGE: usize = 40;
const CREATE: Limit = Limit::new("stamp-create", 6.0, 60_000).saying("Too many uploads. Try again in a minute.");
/// `STAMP_MAX_UPLOAD_BYTES`, and what is stored at most.
const MOST_UPLOAD: usize = 96 * 1024;
const MOST_STORED: usize = 64 * 1024;
const PREFIX: &str = "profile-stamps/";

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/stamps", browse).for_whom(Who::Anybody).limit(READ),
        // A longer body than any stamp's gets the handler's own word for it, up to this.
        endpoint(Method::POST, "/api/stamps", create).limit(CREATE).most_body(8 * 1024 * 1024),
        endpoint(Method::DELETE, "/api/stamps/$id", delete).limit(WRITE),
        endpoint(Method::GET, "/api/stamps/image/$filename", image).for_whom(Who::Unasked).limit(READ).etag(false),
        endpoint(Method::GET, "/api/stamps/mine", mine).limit(READ),
        endpoint(Method::POST, "/api/stamps/$id/wall", add).limit(WALL),
        endpoint(Method::DELETE, "/api/stamps/$id/wall", remove).limit(WALL),
    ]
}

#[derive(Serialize)]
struct Creator {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Stamp {
    id: String,
    name: String,
    image_url: String,
    width: i32,
    height: i32,
    add_count: i32,
    creator: Creator,
    #[serde(skip_serializing_if = "Option::is_none")]
    on_my_wall: Option<bool>,
}

const COLUMNS: &str = r#"id, name, "imageUrl", width, height, "addCount", "creatorId""#;

async fn views(app: &App, rows: &[tokio_postgres::Row], wall: Option<HashSet<String>>) -> Result<Vec<Stamp>, Fail> {
    let creators = rows.iter().map(|row| row.try_get(6)).collect::<Result<Vec<String>, _>>()?;
    let people: HashMap<String, Arc<Person>> = people::fresh(app, &creators).await?;
    rows.iter()
        .zip(creators)
        .map(|(row, by)| {
            let id: String = row.try_get(0)?;
            let person = people.get(&by);
            Ok(Stamp {
                on_my_wall: wall.as_ref().map(|wall| wall.contains(&id)),
                id,
                name: row.try_get(1)?,
                image_url: row.try_get(2)?,
                width: row.try_get(3)?,
                height: row.try_get(4)?,
                add_count: row.try_get(5)?,
                creator: Creator {
                    id: by,
                    name: person.and_then(|person| person.name.clone()),
                    handle: person.and_then(|person| person.handle.clone()),
                },
            })
        })
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    stamps: Vec<Stamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_cursor: Option<Option<String>>,
}

fn private(page: &Page) -> Result<Reply, Fail> {
    Ok(Reply::json(page)?.header(header::CACHE_CONTROL, "private, no-store"))
}

/// `browseStampsQuery`.
struct Browse {
    popular: bool,
    cursor: Option<String>,
}

impl Input for Browse {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Browse {
            popular: given.query.one_of("sort", &["new", "popular"])? == Some("popular"),
            cursor: given.query.text("cursor", 0..=64)?.filter(|cursor| !cursor.is_empty()).map(str::to_owned),
        })
    }
}

async fn browse(ctx: Ctx, asked: Browse) -> Result<Reply, Fail> {
    let key = if asked.popular { r#""addCount""# } else { r#""createdAt""# };
    let mut sql = Sql::new(&format!(r#"select {COLUMNS} from stamp where "removedAt" is null"#));
    // The place of the cursor's row, which is itself the first and is left out.
    if let Some(cursor) = &asked.cursor {
        let cursor = sql.arg(cursor.clone());
        sql.push(&format!(" and ({key}, id) <= (select {key}, id from stamp where id = {cursor})"));
    }
    sql.push(&format!(" order by {key} desc, id desc limit {}", PAGE + 1));
    if asked.cursor.is_some() {
        sql.push(" offset 1");
    }
    let mut rows = sql.all(&ctx.db, "stamp.browse").await?;
    let has_more = rows.len() > PAGE;
    rows.truncate(PAGE);
    let ids = rows.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;
    let wall = match ctx.member() {
        Some(member) if !ids.is_empty() => {
            let sql = r#"select "stampId" from profile_stamp where "userId" = $1 and "stampId" = any($2)"#;
            let rows = ctx.db.all("profileStamp.mine", sql, &[&member.id, &ids]).await?;
            Some(rows.iter().map(|row| row.try_get(0)).collect::<Result<HashSet<String>, _>>()?)
        }
        _ => None,
    };
    let next = ids.last().filter(|_| has_more).cloned();
    private(&Page { stamps: views(&ctx, &rows, wall).await?, next_cursor: Some(next) })
}

async fn mine(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = format!(
        r#"select {COLUMNS} from stamp where "creatorId" = $1 and "removedAt" is null
        order by "createdAt" desc, id limit 12"#
    );
    let rows = ctx.db.all("stamp.mine", &sql, &[me]).await?;
    private(&Page { stamps: views(&ctx, &rows, None).await?, next_cursor: None })
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

async fn add(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let stamp = ctx.param("id");
    let missing = || Reply::error(404, "Stamp not found.");
    let sql = r#"select "removedAt" is not null, "creatorId" from stamp where id = $1"#;
    let Some(row) = ctx.db.one("stamp.one", sql, &[&stamp]).await? else { return Ok(missing()) };
    let (removed, creator): (bool, String) = (row.try_get(0)?, row.try_get(1)?);
    if removed {
        return Ok(missing());
    }
    let sql = r#"select 1 from user_block where ("blockerId" = $1 and "blockedId" = $2)
        or ("blockerId" = $2 and "blockedId" = $1) limit 1"#;
    if ctx.db.one("userBlock.between", sql, &[me, &creator]).await?.is_some() {
        return Ok(missing());
    }
    let tx = ctx.db.begin().await?;
    let sql = r#"select (select count(*) from profile_stamp where "userId" = $1),
        exists (select 1 from profile_stamp where "userId" = $1 and "stampId" = $2)"#;
    let row = tx.one("profileStamp.have", sql, &[me, &stamp]).await?;
    let row = row.ok_or_else(|| Fail::broke("nothing was counted"))?;
    let (have, there): (i64, bool) = (row.try_get(0)?, row.try_get(1)?);
    if !there {
        if have >= MOST_ON_WALL {
            return Ok(Reply::error(409, "Your wall is full (50 stamps)."));
        }
        let sql = r#"insert into profile_stamp ("userId", "stampId") values ($1, $2)"#;
        tx.all("profileStamp.create", sql, &[me, &stamp]).await?;
        let sql = r#"update stamp set "addCount" = "addCount" + 1 where id = $1"#;
        tx.all("stamp.added", sql, &[&stamp]).await?;
    }
    tx.commit().await?;
    if !there {
        profile_modules::set(&ctx, me, "stamps", true).await?;
    }
    Reply::json(&Success { success: true })
}

async fn remove(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let stamp = ctx.param("id");
    let tx = ctx.db.begin().await?;
    let sql = r#"delete from profile_stamp where "userId" = $1 and "stampId" = $2 returning 1"#;
    if !tx.all("profileStamp.delete", sql, &[me, &stamp]).await?.is_empty() {
        let sql = r#"update stamp set "addCount" = "addCount" - 1 where id = $1"#;
        tx.all("stamp.removed", sql, &[&stamp]).await?;
    }
    tx.commit().await?;
    Reply::json(&Success { success: true })
}

fn too_large(text: &str) -> Reply {
    Reply::error(413, text)
}

async fn create(ctx: Ctx, form: Form) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let declared = ctx.header("content-length").map_or(0.0, |length| js::number(&length));
    if declared > (MOST_UPLOAD + 64 * 1024) as f64 {
        return Ok(Reply::code(413, "POST_IMAGE_TOO_LARGE", "That image is too large."));
    }
    if form.0.is_none() {
        return Ok(Reply::error(400, "Invalid input"));
    }
    let Some(file) = form.file("image") else {
        return Ok(Reply::code(400, "POST_IMAGE_MISSING", "No image provided"));
    };
    let name = form.text("name");
    let Some(name) = name.as_deref().map(js::trim).filter(|name| (1..=40).contains(&js::len(name))) else {
        return Ok(Reply::error(400, "Give your stamp a name (up to 40 characters)."));
    };
    let over = "That file is too big — stamps are capped at 96 KB.";
    if file.data.len() > MOST_UPLOAD {
        return Ok(too_large(over));
    }
    let now = At::now();
    let sql = r#"select count(*), count(*) filter (where "createdAt" >= $2) from stamp where "creatorId" = $1"#;
    let row = ctx.db.one("stamp.made", sql, &[me, &now.plus(-DAY)]).await?;
    let row = row.ok_or_else(|| Fail::broke("nothing was counted"))?;
    if row.try_get::<_, i64>(0)? >= 12 {
        return Ok(Reply::error(409, "You can create up to 12 stamps."));
    }
    if row.try_get::<_, i64>(1)? >= 3 {
        return Ok(Reply::error(429, "You can create 3 stamps a day."));
    }
    // `judgeStampImage`.
    let format = "Stamps must be a PNG, GIF or WebP.";
    let kind = sniff::image_type(&file.data).filter(|kind| *kind != "image/jpeg");
    let (Some(kind), Some((width, height))) = (kind, picture::dimensions(&file.data)) else {
        return Ok(Reply::error(400, format));
    };
    if !matches!(kind, "image/png" | "image/gif" | "image/webp") {
        return Ok(Reply::error(400, format));
    }
    if width > 176 || height > 176 {
        return Ok(Reply::error(400, "Stamps are at most 176×176 pixels."));
    }
    // One thin edge is fine when the other is wide, as on the classic 88x31 button.
    if (width < 16 || height < 16) && (width.max(height) < 32 || width.min(height) < 8) {
        return Ok(Reply::error(400, "That image is too small to read."));
    }
    let want = Want {
        quality: 90,
        format: Format::Webp,
        animated: matches!(kind, "image/gif" | "image/webp"),
        ..Want::default()
    };
    let made = picture::optimize(file.data.clone(), want)
        .await
        .map_err(|why| Fail::broke(format!("a picture could not be read: {}", why.0)))?;
    if made.data.len() > MOST_STORED {
        return Ok(too_large(over));
    }
    let mut random = [0u8; 4];
    getrandom::fill(&mut random).map_err(Fail::broke)?;
    let filename = format!("{me}-{}-{}.webp", now.0, u32::from_le_bytes(random) % 1_000_000_000);
    let key = format!("{PREFIX}{filename}");
    ctx.storage.put(&key, made.data.clone(), made.content_type).await?;
    let cdn = &ctx.build.cdn;
    let url = if cdn.is_empty() { format!("/api/stamps/image/{filename}") } else { format!("{cdn}/{key}") };
    let sql = format!(
        r#"insert into stamp (id, "creatorId", name, "imageKey", "imageUrl", width, height, bytes)
        values ($1, $2, $3, $4, $5, $6, $7, $8) returning {COLUMNS}"#
    );
    let (width, height) = (made.width as i32, made.height as i32);
    let bytes = made.data.len() as i32;
    let args: [&dyn Arg; 8] = [&id::cuid(), me, &name, &key, &url, &width, &height, &bytes];
    let rows = ctx.db.all("stamp.create", &sql, &args).await?;
    let stamp = views(&ctx, &rows, None).await?.pop().ok_or_else(|| Fail::broke("no stamp was written"))?;

    #[derive(Serialize)]
    struct Made {
        stamp: Stamp,
    }
    Ok(Reply::json(&Made { stamp })?.status(StatusCode::CREATED))
}

async fn delete(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"delete from stamp where id = $1 and "creatorId" = $2 returning "imageKey""#;
    let rows = ctx.db.all("stamp.delete", sql, &[&ctx.param("id"), me]).await?;
    let Some(row) = rows.first() else { return Ok(Reply::error(404, "Not found")) };
    let key: String = row.try_get(0)?;
    if let Err(fail) = ctx.storage.delete(&key).await {
        eprintln!("[stamps] the picture stays: {fail:?}");
    }
    Reply::json(&Success { success: true })
}

async fn image(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let missing = || {
        let mut reply = Reply::empty(404).header(header::CONTENT_TYPE, "text/plain;charset=UTF-8");
        reply.body = "Not found".into();
        Ok(reply)
    };
    let filename = ctx.param("filename");
    if !keys::is_safe_filename(filename) || !filename.ends_with(".webp") {
        return missing();
    }
    let Some(object) = ctx.storage.get(&format!("{PREFIX}{filename}")).await? else { return missing() };
    let mut reply = Reply::empty(200)
        .header(header::CONTENT_TYPE, "image/webp")
        .header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    reply.body = object.body;
    Ok(reply)
}
