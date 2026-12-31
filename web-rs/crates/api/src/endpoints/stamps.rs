//! The stamp wall (`lib/profile/stamps.server.ts`). Making a stamp and adding one to a wall stay with Node: the first
//! takes a picture, the second rewrites the member's profile layout by its schema.

use std::collections::HashSet;

use http::{Method, header};
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::limit::{Limit, READ};
use crate::reply::{Json, Reply};

const MOST_MADE: i64 = 12;
const WALL: i64 = 50;
const PAGE: usize = 40;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/stamps", browse).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/stamps/mine", mine).limit(READ),
        endpoint(Method::GET, "/api/profile/$id/stamps", wall).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::DELETE, "/api/stamps/$id/wall", take_down).limit(Limit::new("stamp-wall", 60.0, 60_000)),
    ]
}

fn private<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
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

#[derive(Serialize)]
struct Creator {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

/// What `stamp` reads: of `stamp s`, joined with `WITH`.
const COLUMNS: &str = r#"s.id, s.name, s."imageUrl", s.width, s.height, s."addCount", u.id,
    coalesce(up."displayName", u.name), u.handle"#;
const WITH: &str = r#"join "user" u on u.id = s."creatorId" left join user_profile up on up."userId" = u.id"#;

fn stamp(row: &Row) -> Result<Stamp, Fail> {
    Ok(Stamp {
        id: row.try_get(0)?,
        name: row.try_get(1)?,
        image_url: row.try_get(2)?,
        width: row.try_get(3)?,
        height: row.try_get(4)?,
        add_count: row.try_get(5)?,
        creator: Creator { id: row.try_get(6)?, name: row.try_get(7)?, handle: row.try_get(8)? },
        on_my_wall: None,
    })
}

/// Says of each whether the viewer has it on their wall.
async fn marked(ctx: &Ctx, mut stamps: Vec<Stamp>) -> Result<Vec<Stamp>, Fail> {
    let Some(user) = ctx.member().filter(|_| !stamps.is_empty()) else { return Ok(stamps) };
    let ids: Vec<String> = stamps.iter().map(|stamp| stamp.id.clone()).collect();
    let sql = r#"select "stampId" from profile_stamp where "userId" = $1 and "stampId" = any($2)"#;
    let args: [&dyn Arg; 2] = [&user.id, &ids];
    let rows = ctx.db.all("profileStamp.mine", sql, &args).await?;
    let mine = rows.iter().map(|row| row.try_get(0)).collect::<Result<HashSet<String>, _>>()?;
    for stamp in &mut stamps {
        stamp.on_my_wall = Some(mine.contains(&stamp.id));
    }
    Ok(stamps)
}

struct Browse {
    popular: bool,
    cursor: Option<String>,
}

impl Input for Browse {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let sort = given.query.one_of("sort", &["new", "popular"])?;
        let cursor = given.query.text("cursor", 0..=64)?.filter(|cursor| !cursor.is_empty()).map(str::to_owned);
        Ok(Browse { popular: sort == Some("popular"), cursor })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Browsed {
    stamps: Vec<Stamp>,
    next_cursor: Option<String>,
}

async fn browse(ctx: Ctx, ask: Browse) -> Result<Reply, Fail> {
    let by = if ask.popular { r#""addCount""# } else { r#""createdAt""# };
    let mut sql = Sql::new("select ");
    sql.push(&format!(r#"{COLUMNS} from stamp s {WITH} where s."removedAt" is null"#));
    let mut skip = "";
    if let Some(cursor) = ask.cursor {
        let cursor = sql.arg(cursor);
        sql.push(&format!(" and (s.{by}, s.id) <= (select c.{by}, c.id from stamp c where c.id = {cursor})"));
        skip = " offset 1";
    }
    sql.push(&format!(" order by s.{by} desc, s.id desc limit {}{skip}", PAGE + 1));
    let mut rows = sql.all(&ctx.db, "stamp.browse").await?;
    let more = rows.len() > PAGE;
    rows.truncate(PAGE);
    let stamps = rows.iter().map(stamp).collect::<Result<Vec<_>, _>>()?;
    let next_cursor = stamps.last().filter(|_| more).map(|last| last.id.clone());
    let stamps = marked(&ctx, stamps).await?;
    private(&Browsed { stamps, next_cursor })
}

#[derive(Serialize)]
struct Stamps {
    stamps: Vec<Stamp>,
}

async fn mine(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = format!(
        r#"select {COLUMNS} from stamp s {WITH} where s."creatorId" = $1 and s."removedAt" is null
            order by s."createdAt" desc, s.id limit $2"#
    );
    let rows = ctx.db.all("stamp.mine", &sql, &[&ctx.me()?.id, &MOST_MADE]).await?;
    private(&Stamps { stamps: rows.iter().map(stamp).collect::<Result<_, _>>()? })
}

async fn wall(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = format!(
        r#"select {COLUMNS} from profile_stamp w join stamp s on s.id = w."stampId" {WITH}
            where w."userId" = $1 and s."removedAt" is null order by w."createdAt" desc, w."stampId" limit $2"#
    );
    let rows = ctx.db.all("profileStamp.wall", &sql, &[&ctx.param("id"), &WALL]).await?;
    let stamps = rows.iter().map(stamp).collect::<Result<Vec<_>, _>>()?;
    let stamps = marked(&ctx, stamps).await?;
    private(&Stamps { stamps })
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

async fn take_down(ctx: Ctx, (): ()) -> Result<Json<Success>, Fail> {
    let id = ctx.param("id");
    let tx = ctx.db.begin().await?;
    let sql = r#"delete from profile_stamp where "userId" = $1 and "stampId" = $2 returning "stampId""#;
    let args: [&dyn Arg; 2] = [&ctx.me()?.id, &id];
    if !tx.all("profileStamp.remove", sql, &args).await?.is_empty() {
        tx.all("stamp.lessAdded", r#"update stamp set "addCount" = "addCount" - 1 where id = $1"#, &[&id]).await?;
    }
    tx.commit().await?;
    Ok(Json(Success { success: true }))
}
