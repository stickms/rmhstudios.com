//! A member's saved replies (`lib/messages/saved-replies.server.ts`). Every statement names the member, so another's
//! row is as missing as one that never was.

use http::{Method, StatusCode};
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::{Arg, Tx};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::js::{self, At};
use crate::limit::{READ, WRITE};
use crate::reply::{Json, Reply};
use crate::valid;

const MOST: usize = 50;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/saved-replies", list).limit(READ),
        endpoint(Method::POST, "/api/saved-replies", create).limit(WRITE),
        endpoint(Method::PATCH, "/api/saved-replies/$id", update).limit(WRITE),
        endpoint(Method::DELETE, "/api/saved-replies/$id", remove).limit(WRITE),
        endpoint(Method::PUT, "/api/saved-replies/order", reorder).limit(WRITE),
        endpoint(Method::POST, "/api/saved-replies/$id/use", used).limit(WRITE).empty_body(),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Kept {
    id: String,
    title: String,
    body: String,
    position: i32,
    use_count: i32,
    last_used_at: Option<At>,
}

#[derive(Serialize)]
struct Replies {
    replies: Vec<Kept>,
}

#[derive(Serialize)]
struct One {
    reply: Kept,
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

const SELECT: &str = r#"id, title, body, position, "useCount", "lastUsedAt""#;

fn kept(row: &Row) -> Result<Kept, Fail> {
    Ok(Kept {
        id: row.try_get(0)?,
        title: row.try_get(1)?,
        body: row.try_get(2)?,
        position: row.try_get(3)?,
        use_count: row.try_get(4)?,
        last_used_at: row.try_get(5)?,
    })
}

fn not_found() -> Fail {
    Reply::code(404, "SAVED_REPLY_NOT_FOUND", "Saved reply not found").into()
}

async fn list(ctx: Ctx, (): ()) -> Result<Json<Replies>, Fail> {
    let sql = format!(r#"select {SELECT} from saved_reply where "userId" = $1 order by position asc, "createdAt" asc"#);
    let rows = ctx.db.all("savedReply.list", &sql, &[&ctx.me()?.id]).await?;
    Ok(Json(Replies { replies: rows.iter().map(kept).collect::<Result<_, _>>()? }))
}

/// `z.string().trim().min(1).max(n)`.
fn trimmed_field(value: &js::Json, most: usize) -> Result<String, valid::No> {
    Ok(valid::trimmed(1..=most)(value)?.to_owned())
}

struct New {
    title: String,
    body: String,
}

impl Input for New {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        Ok(New {
            title: fields.must("title", |value| trimmed_field(value, 60))?,
            body: fields.must("body", |value| trimmed_field(value, 2000))?,
        })
    }
}

/// `lockKey`: what counts and then writes does so one at a time.
async fn lock(tx: &Tx, member: &str) -> Result<(), Fail> {
    let key = format!("saved-replies:{member}");
    tx.all("savedReply.lock", "select pg_advisory_xact_lock(hashtext($1))::text", &[&key]).await?;
    Ok(())
}

async fn create(ctx: Ctx, new: New) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    let tx = ctx.db.begin().await?;
    lock(&tx, &member).await?;
    let sql = r#"select count(*), coalesce(max(position), -1) from saved_reply where "userId" = $1"#;
    let row = tx.one("savedReply.count", sql, &[&member]).await?.ok_or_else(|| Fail::broke("no count"))?;
    let (count, last): (i64, i32) = (row.try_get(0)?, row.try_get(1)?);
    if count >= MOST as i64 {
        #[derive(Serialize)]
        struct Full {
            error: &'static str,
            code: &'static str,
            refusal: &'static str,
        }
        let full = Full { error: "You can keep up to 50 saved replies", code: "limit", refusal: "SAVED_REPLY_LIMIT" };
        return Ok(Reply::json(&full)?.status(StatusCode::CONFLICT));
    }
    let sql = format!(
        r#"insert into saved_reply (id, "userId", title, body, position, "updatedAt")
        values ($1, $2, $3, $4, $5, $6) returning {SELECT}"#
    );
    let (id, position, now) = (crate::id::cuid(), last + 1, At::now());
    let args: [&dyn Arg; 6] = [&id, &member, &new.title, &new.body, &position, &now];
    let row = tx.one("savedReply.create", &sql, &args).await?.ok_or_else(|| Fail::broke("nothing made"))?;
    let reply = kept(&row)?;
    tx.commit().await?;
    Ok(Reply::json(&One { reply })?.status(StatusCode::CREATED))
}

struct Change {
    title: Option<String>,
    body: Option<String>,
}

impl Input for Change {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let change = Change {
            title: fields.maybe("title", |value| trimmed_field(value, 60))?,
            body: fields.maybe("body", |value| trimmed_field(value, 2000))?,
        };
        if change.title.is_none() && change.body.is_none() {
            return Err(Invalid::Body);
        }
        Ok(change)
    }
}

async fn update(ctx: Ctx, change: Change) -> Result<Json<One>, Fail> {
    let (member, id) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let sql = r#"update saved_reply set title = coalesce($3, title), body = coalesce($4, body), "updatedAt" = $5
        where id = $1 and "userId" = $2 returning id"#;
    let args: [&dyn Arg; 5] = [&id, &member, &change.title, &change.body, &At::now()];
    if ctx.db.all("savedReply.update", sql, &args).await?.is_empty() {
        return Err(not_found());
    }
    let sql = format!(r#"select {SELECT} from saved_reply where id = $1 and "userId" = $2"#);
    let args: [&dyn Arg; 2] = [&id, &member];
    let row = ctx.db.one("savedReply.one", &sql, &args).await?.ok_or_else(not_found)?;
    Ok(Json(One { reply: kept(&row)? }))
}

async fn remove(ctx: Ctx, (): ()) -> Result<Json<Success>, Fail> {
    let (member, id) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let sql = r#"delete from saved_reply where id = $1 and "userId" = $2 returning id"#;
    let args: [&dyn Arg; 2] = [&id, &member];
    if ctx.db.all("savedReply.delete", sql, &args).await?.is_empty() {
        return Err(not_found());
    }
    Ok(Json(Success { success: true }))
}

async fn used(ctx: Ctx, (): ()) -> Result<Json<Success>, Fail> {
    let (member, id) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let sql = r#"update saved_reply set "useCount" = "useCount" + 1, "lastUsedAt" = $3, "updatedAt" = $3
        where id = $1 and "userId" = $2 returning id"#;
    let args: [&dyn Arg; 3] = [&id, &member, &At::now()];
    if ctx.db.all("savedReply.use", sql, &args).await?.is_empty() {
        return Err(not_found());
    }
    Ok(Json(Success { success: true }))
}

/// `ids`: one list with commas, of 1 to 50 different ids of at most 64 units.
struct Order(Vec<String>);

impl Input for Order {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let all = valid::object(given.body)?.must("ids", valid::text(0..=MOST * 40))?;
        let ids: Vec<String> = all.split(',').map(str::to_owned).collect();
        let whole = ids.len() <= MOST && ids.iter().all(|id| (1..=64).contains(&js::len(id)));
        let different = ids.iter().collect::<std::collections::HashSet<_>>().len() == ids.len();
        if !(whole && different) {
            return Err(Invalid::Body);
        }
        Ok(Order(ids))
    }
}

async fn reorder(ctx: Ctx, Order(ids): Order) -> Result<Json<Replies>, Fail> {
    let member = ctx.me()?.id.clone();
    let tx = ctx.db.begin().await?;
    lock(&tx, &member).await?;
    let sql = r#"select id from saved_reply where "userId" = $1 order by position asc, "createdAt" asc"#;
    let rows = tx.all("savedReply.owned", sql, &[&member]).await?;
    let owned = rows.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;
    if ids.iter().any(|id| !owned.contains(id)) {
        return Err(not_found());
    }
    let rest = owned.iter().filter(|id| !ids.contains(id));
    let order: Vec<&String> = ids.iter().chain(rest).collect();
    let now = At::now();
    for (position, id) in (0i32..).zip(order) {
        let sql = r#"update saved_reply set position = $3, "updatedAt" = $4 where id = $1 and "userId" = $2"#;
        let args: [&dyn Arg; 4] = [id, &member, &position, &now];
        tx.all("savedReply.place", sql, &args).await?;
    }
    let sql = format!(r#"select {SELECT} from saved_reply where "userId" = $1 order by position asc"#);
    let rows = tx.all("savedReply.ordered", &sql, &[&member]).await?;
    let replies = rows.iter().map(kept).collect::<Result<_, _>>()?;
    tx.commit().await?;
    Ok(Json(Replies { replies }))
}
