//! A member's marathon lists and the one behind a share link (`lib/tools/tools.server.ts`, `marathonListSchema`).

use base64::Engine;
use http::{Method, StatusCode, header};
use serde::Serialize;

use crate::days;
use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{At, Json as Any};
use crate::limit::{READ, WRITE};
use crate::reply::Reply;
use crate::valid::{No, array, integer, object, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/marathon-lists", lists).limit(READ),
        endpoint(Method::POST, "/api/marathon-lists", create).limit(WRITE),
        endpoint(Method::PUT, "/api/marathon-lists/$id", update).limit(WRITE),
        endpoint(Method::DELETE, "/api/marathon-lists/$id", delete).limit(WRITE),
        endpoint(Method::GET, "/api/marathon-lists/shared/$shareId", shared).for_whom(Who::Unasked).limit(READ),
    ]
}

/// `MAX_LISTS`.
const MOST_LISTS: i64 = 20;

#[derive(Serialize)]
struct Lists {
    lists: Vec<List>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct List {
    id: String,
    user_id: String,
    title: String,
    items: Any,
    deadline: String,
    share_id: String,
    created_at: At,
    updated_at: At,
}

async fn lists(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select id, "userId", title, items, deadline, "shareId", "createdAt", "updatedAt" from marathon_list
        where "userId" = $1 order by "updatedAt" desc, id asc limit 20"#;
    let rows = ctx.db.all("marathonList.own", sql, &[&ctx.me()?.id]).await?;
    let lists = rows.iter().map(|row| {
        Ok(List {
            id: row.try_get(0)?,
            user_id: row.try_get(1)?,
            title: row.try_get(2)?,
            items: row.try_get(3)?,
            deadline: row.try_get(4)?,
            share_id: row.try_get(5)?,
            created_at: row.try_get(6)?,
            updated_at: row.try_get(7)?,
        })
    });
    let lists = lists.collect::<Result<_, Fail>>()?;
    Ok(Reply::json(&Lists { lists })?.header(header::CACHE_CONTROL, "private, no-store"))
}

/// `marathonListSchema`, with its items as they are stored.
struct Asked {
    title: String,
    deadline: String,
    items: Any,
}

impl Input for Asked {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let item = |value| {
            let item = object(value)?;
            let title = item.must("title", trimmed(1..=100))?;
            let minutes = item.must("minutes", integer(1..=2000))?;
            Ok(Any::Object(vec![
                ("title".to_owned(), Any::String(title.to_owned())),
                ("minutes".to_owned(), Any::Number(minutes as f64)),
            ]))
        };
        let deadline = |value: &'_ Any| value.as_str().filter(|day| days::is_shaped(day)).map(str::to_owned).ok_or(No);
        Ok(Asked {
            title: fields.must("title", trimmed(1..=120))?.to_owned(),
            deadline: fields.must("deadline", deadline)?,
            items: Any::Array(fields.must("items", array(1..=150, item))?),
        })
    }
}

#[derive(Serialize)]
struct Made {
    id: String,
}

async fn create(ctx: Ctx, asked: Asked) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select count(*) from marathon_list where "userId" = $1"#;
    let count = ctx.db.one("marathonList.count", sql, &[me]).await?;
    if count.map(|row| row.try_get::<_, i64>(0)).transpose()?.unwrap_or(0) >= MOST_LISTS {
        return Ok(Reply::error(409, "Limit reached"));
    }
    let mut bytes = [0u8; 9];
    getrandom::fill(&mut bytes).map_err(Fail::broke)?;
    let share = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes);
    let sql = r#"insert into marathon_list (id, "userId", title, items, deadline, "shareId", "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $7)"#;
    let (id, now) = (id::cuid(), At::now());
    let args: [&dyn Arg; 7] = [&id, me, &asked.title, &asked.items, &asked.deadline, &share, &now];
    ctx.db.all("marathonList.create", sql, &args).await?;
    Ok(Reply::json(&Made { id })?.status(StatusCode::CREATED))
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

/// What a write of one's own row answers, by whether there was one.
fn done(rows: usize) -> Result<Reply, Fail> {
    if rows > 0 { Reply::json(&Done { ok: true }) } else { Ok(Reply::error(404, "Not found")) }
}

async fn update(ctx: Ctx, asked: Asked) -> Result<Reply, Fail> {
    let sql = r#"update marathon_list set title = $3, deadline = $4, items = $5, "updatedAt" = $6
        where id = $1 and "userId" = $2 returning id"#;
    let (id, now) = (ctx.param("id"), At::now());
    let args: [&dyn Arg; 6] = [&id, &ctx.me()?.id, &asked.title, &asked.deadline, &asked.items, &now];
    done(ctx.db.all("marathonList.update", sql, &args).await?.len())
}

async fn delete(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"delete from marathon_list where id = $1 and "userId" = $2 returning id"#;
    done(ctx.db.all("marathonList.delete", sql, &[&ctx.param("id"), &ctx.me()?.id]).await?.len())
}

#[derive(Serialize)]
struct Shared {
    list: Open,
}

#[derive(Serialize)]
struct Open {
    title: String,
    deadline: String,
    items: Any,
}

async fn shared(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select title, deadline, items from marathon_list where "shareId" = $1"#;
    let Some(row) = ctx.db.one("marathonList.shared", sql, &[&ctx.param("shareId")]).await? else {
        return Ok(Reply::error(404, "Not found"));
    };
    let list = Open { title: row.try_get(0)?, deadline: row.try_get(1)?, items: row.try_get(2)? };
    Ok(Reply::json(&Shared { list })?.header(header::CACHE_CONTROL, "public, max-age=30"))
}
