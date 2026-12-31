//! Stamps and the walls they are collected on (`lib/profile/stamps.server.ts`). Making one, deleting one and serving its
//! picture are Node's, which has the files.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use http::{Method, header};
use serde::Serialize;

use crate::App;
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::limit::{Limit, READ};
use crate::people::{self, Person};
use crate::profile_modules;
use crate::reply::Reply;

const WALL: Limit = Limit::new("stamp-wall", 60.0, 60_000);
/// The stamps on one wall.
const MOST_ON_WALL: i64 = 50;
const PAGE: usize = 40;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/stamps", browse).for_whom(Who::Anybody).limit(READ),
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
