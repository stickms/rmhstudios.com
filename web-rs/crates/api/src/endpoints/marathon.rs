//! Marathon lists (`lib/tools/api/marathon-lists*.server.ts`): a member's own, and one shown behind its share link.

use base64::Engine;
use http::{Method, header};
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{At, Json as Any};
use crate::limit::{READ, WRITE};
use crate::reply::Reply;
use crate::valid::{No, array, integer, object, trimmed};

const MOST_LISTS: i64 = 20;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/marathon-lists", lists).limit(READ),
        endpoint(Method::POST, "/api/marathon-lists", create).limit(WRITE),
        endpoint(Method::PUT, "/api/marathon-lists/$id", update).limit(WRITE),
        endpoint(Method::DELETE, "/api/marathon-lists/$id", delete).limit(WRITE),
        endpoint(Method::GET, "/api/marathon-lists/shared/$shareId", shared).for_whom(Who::Unasked).limit(READ),
    ]
}

#[derive(Serialize)]
struct Item {
    title: String,
    minutes: i64,
}

/// `marathonListSchema`.
struct List {
    title: String,
    deadline: String,
    items: Any,
}

fn iso_day(value: &Any) -> Result<&str, No> {
    let text = value.as_str().ok_or(No)?;
    let shape = text.len() == 10
        && text.bytes().enumerate().all(|(at, b)| if at == 4 || at == 7 { b == b'-' } else { b.is_ascii_digit() });
    if shape { Ok(text) } else { Err(No) }
}

fn item(value: &Any) -> Result<Item, No> {
    let fields = object(value)?;
    Ok(Item {
        title: fields.must("title", trimmed(1..=100))?.to_owned(),
        minutes: fields.must("minutes", integer(1..=2000))?,
    })
}

impl Input for List {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let title = fields.must("title", trimmed(1..=120))?.to_owned();
        let deadline = fields.must("deadline", iso_day)?.to_owned();
        let items = fields.must("items", array(1..=150, item))?;
        let items = crate::js::stringify(&items).ok().and_then(|text| Any::parse(&text)).ok_or(Invalid::Body)?;
        Ok(List { title, deadline, items })
    }
}

fn own(value: &impl Serialize) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: String,
    user_id: String,
    title: String,
    items: Any,
    deadline: String,
    share_id: String,
    created_at: At,
    updated_at: At,
}

#[derive(Serialize)]
struct Lists {
    lists: Vec<Row>,
}

async fn lists(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select id, "userId", title::text, items, deadline::text, "shareId"::text, "createdAt", "updatedAt"
        from marathon_list where "userId" = $1 order by "updatedAt" desc, id limit $2"#;
    let rows = ctx.db.all("marathonList.own", sql, &[&ctx.me()?.id, &MOST_LISTS]).await?;
    let lists = rows.iter().map(|row| {
        Ok(Row {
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
    own(&Lists { lists: lists.collect::<Result<_, Fail>>()? })
}

#[derive(Serialize)]
struct Made {
    id: String,
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn create(ctx: Ctx, list: List) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select count(*) from marathon_list where "userId" = $1"#;
    let row = ctx.db.one("marathonList.count", sql, &[me]).await?;
    if row.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? >= MOST_LISTS {
        return Err(Reply::error(409, "Limit reached").into());
    }
    let mut random = [0u8; 9];
    getrandom::fill(&mut random).map_err(Fail::broke)?;
    let share = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(random);
    let (id, now) = (cuid(), At::now());
    let sql = r#"insert into marathon_list (id, "userId", title, items, deadline, "shareId", "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $7) returning id"#;
    let args: [&dyn crate::db::Arg; 7] = [&id, me, &list.title, &list.items, &list.deadline, &share, &now];
    ctx.db.one("marathonList.create", sql, &args).await?;
    Ok(Reply::json(&Made { id })?.status(http::StatusCode::CREATED))
}

fn found(found: bool) -> Result<Reply, Fail> {
    if found { Reply::json(&Done { ok: true }) } else { Ok(Reply::error(404, "Not found")) }
}

async fn update(ctx: Ctx, list: List) -> Result<Reply, Fail> {
    let sql = r#"update marathon_list set title = $3, items = $4, deadline = $5, "updatedAt" = $6
        where id = $1 and "userId" = $2 returning id"#;
    let (id, now) = (ctx.param("id").to_owned(), At::now());
    let args: [&dyn crate::db::Arg; 6] = [&id, &ctx.me()?.id, &list.title, &list.items, &list.deadline, &now];
    found(!ctx.db.all("marathonList.update", sql, &args).await?.is_empty())
}

async fn delete(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"delete from marathon_list where id = $1 and "userId" = $2 returning id"#;
    found(!ctx.db.all("marathonList.delete", sql, &[&ctx.param("id"), &ctx.me()?.id]).await?.is_empty())
}

#[derive(Serialize)]
struct Shown {
    title: String,
    deadline: String,
    items: Any,
}

#[derive(Serialize)]
struct Shared {
    list: Shown,
}

async fn shared(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select title::text, deadline::text, items from marathon_list where "shareId" = $1"#;
    let Some(row) = ctx.db.one("marathonList.shared", sql, &[&ctx.param("shareId")]).await? else {
        return Ok(Reply::error(404, "Not found"));
    };
    let list = Shown { title: row.try_get(0)?, deadline: row.try_get(1)?, items: row.try_get(2)? };
    Ok(Reply::json(&Shared { list })?.header(header::CACHE_CONTROL, "public, max-age=30"))
}
