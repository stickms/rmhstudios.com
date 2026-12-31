//! What a member is told of (`lib/notifications.server.ts`).

use std::sync::Arc;
use std::time::Duration;

use http::Method;
use serde::Serialize;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::js::{At, Json as Any};
use crate::limit::WRITE;
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::valid::{array, boolean, object, one_of, text};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/notifications", notifications),
        endpoint(Method::PATCH, "/api/notifications/$id", set_one).limit(WRITE),
        endpoint(Method::DELETE, "/api/notifications/$id", dismiss_one).limit(WRITE),
        endpoint(Method::POST, "/api/notifications/dismiss", dismiss_some).limit(WRITE),
        endpoint(Method::POST, "/api/notifications/read", read).empty_body(),
    ]
}

/// Which kinds each filter shows (`NOTIFICATION_FILTERS`), of which the first shows all.
const FILTERS: [&str; 5] = ["all", "mentions", "follows", "likes", "system"];
const MENTIONS: [&str; 3] = ["MENTION", "REPLY", "COMMENT"];
const FOLLOWS: [&str; 1] = ["FOLLOW"];
const LIKES: [&str; 2] = ["LIKE", "REPOST"];
const SYSTEM: [&str; 1] = ["SYSTEM"];

fn kinds_of(filter: Option<&str>) -> Option<&'static [&'static str]> {
    match filter {
        Some("mentions") => Some(&MENTIONS),
        Some("follows") => Some(&FOLLOWS),
        Some("likes") => Some(&LIKES),
        Some("system") => Some(&SYSTEM),
        _ => None,
    }
}

struct Asked {
    cursor: Option<String>,
    limit: i64,
    kinds: Option<&'static [&'static str]>,
    /// Only what is unread, and these, which were when the reader began.
    unread: Option<Vec<String>>,
}

impl Input for Asked {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        let filter = query.one_of("filter", &FILTERS)?;
        let unread = query.one_of("unread", &["true"])?.is_some();
        let ids: Vec<String> = match query.last("unreadIds") {
            Some(ids) => ids.split(',').map(str::to_owned).collect(),
            None => Vec::new(),
        };
        let is_id = |id: &String| {
            (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        };
        if ids.len() > 100 || !ids.iter().all(is_id) {
            return Err(Invalid::Query);
        }
        Ok(Asked {
            cursor: query.text("cursor", 1..=64)?.map(str::to_owned),
            limit: query.integer("limit", 1..=50)?.unwrap_or(20),
            kinds: kinds_of(filter),
            unread: unread.then_some(ids),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    items: Vec<Notification>,
    next_cursor: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Notification {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    entity_type: Option<String>,
    entity_id: Option<String>,
    preview: Option<String>,
    preview_key: Option<String>,
    preview_params: Option<Any>,
    link: Option<String>,
    read: bool,
    created_at: At,
    actor: Option<Arc<Person>>,
}

async fn notifications(ctx: Ctx, asked: Asked) -> Result<Json<Page>, Fail> {
    let mut sql = Sql::new(
        r#"select n.id, n.type::text, n."entityType", n."entityId", n.preview, n."previewKey", n."previewParams",
            n.link, n.read, n."createdAt", n."actorId" from notification n where n."userId" = "#,
    );
    let me = sql.arg(ctx.me()?.id.clone());
    sql.push(&me);
    if let Some(kinds) = asked.kinds {
        let kinds = sql.arg(kinds);
        sql.push(&format!(r#" and n.type = any({kinds}::text[]::"NotificationType"[])"#));
    }
    if let Some(ids) = asked.unread {
        let ids = sql.arg(ids);
        sql.push(&format!(" and (not n.read or n.id = any({ids}))"));
    }
    if let Some(cursor) = &asked.cursor {
        let cursor = sql.arg(cursor.clone());
        let of = |column: &str| format!("(select c.{column} from notification c where c.id = {cursor})");
        let (at, id) = (of(r#""createdAt""#), of("id"));
        sql.push(&format!(r#" and (n."createdAt" < {at} or n."createdAt" = {at} and n.id >= {id})"#));
    }
    let skip = i32::from(asked.cursor.is_some());
    sql.push(&format!(r#" order by n."createdAt" desc, n.id limit {} offset {skip}"#, asked.limit + 1));
    let rows = sql.all(&ctx.db, "notification.page").await?;
    let has_more = rows.len() as i64 > asked.limit;
    let rows = &rows[..rows.len().min(asked.limit as usize)];
    let mut actors = Vec::new();
    for row in rows {
        actors.extend(row.try_get::<_, Option<String>>(10)?);
    }
    actors.sort_unstable();
    actors.dedup();
    let people = people::fresh(&ctx, &actors).await?;
    let item = |row: &tokio_postgres::Row| {
        Ok(Notification {
            id: row.try_get(0)?,
            kind: row.try_get(1)?,
            entity_type: row.try_get(2)?,
            entity_id: row.try_get(3)?,
            preview: row.try_get(4)?,
            preview_key: row.try_get(5)?,
            preview_params: row.try_get(6)?,
            link: row.try_get(7)?,
            read: row.try_get(8)?,
            created_at: row.try_get(9)?,
            actor: row.try_get::<_, Option<&str>>(10)?.and_then(|id| people.get(id).cloned()),
        })
    };
    let items = rows.iter().map(item).collect::<Result<Vec<_>, Fail>>()?;
    let next_cursor = items.last().filter(|_| has_more).map(|item| item.id.clone());
    Ok(Json(Page { items, next_cursor }))
}

/// The unread badge counts in Redis while somebody looks. It moves by what changed, and a count that is not there is
/// left to the next who reads it (`adjustNotifUnread`).
pub(super) async fn adjust_unread(ctx: &Ctx, member: &str, delta: i64) {
    let Some(redis) = &ctx.redis else { return };
    if delta == 0 {
        return;
    }
    let key = format!("notif:unread:{member}");
    let counted = redis.get(&key).await.and_then(|raw| Any::parse(&raw));
    if counted.and_then(|count| count.as_f64()).is_none() {
        return;
    }
    let ttl = Duration::from_secs(60);
    if let Some(next) = redis.add(&key, delta, ttl).await
        && next < 0
    {
        redis.add(&key, -next, ttl).await;
    }
}

/// Marks the member's own, and says how many of the ids are theirs and how many changed (`setRead`).
async fn set_read(ctx: &Ctx, ids: Vec<String>, read: bool) -> Result<(i64, i64), Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"update notification set read = $3 where "userId" = $1 and id = any($2) and read <> $3 returning id"#;
    let changed = ctx.db.all("notification.setRead", sql, &[me, &ids, &read]).await?.len() as i64;
    let found = if changed == ids.len() as i64 {
        changed
    } else {
        let sql = r#"select count(*) from notification where "userId" = $1 and id = any($2)"#;
        let row = ctx.db.one("notification.countOwn", sql, &[me, &ids]).await?;
        row.map_or(Ok(0), |row| row.try_get(0))?
    };
    if changed > 0 {
        adjust_unread(ctx, me, if read { -changed } else { changed }).await;
    }
    Ok((found, changed))
}

/// How many of the member's own went (`dismiss`). The unread go first, so the badge moves by exactly their number.
async fn dismiss(ctx: &Ctx, ids: Vec<String>) -> Result<i64, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"delete from notification where "userId" = $1 and id = any($2) and not read returning id"#;
    let unread = ctx.db.all("notification.dismissUnread", sql, &[me, &ids]).await?.len() as i64;
    let sql = r#"delete from notification where "userId" = $1 and id = any($2) returning id"#;
    let rest = ctx.db.all("notification.dismiss", sql, &[me, &ids]).await?.len() as i64;
    if unread > 0 {
        adjust_unread(ctx, me, -unread).await;
    }
    Ok(unread + rest)
}

fn not_found() -> Fail {
    Reply::error(404, "Notification not found").into()
}

struct SetRead(bool);

impl Input for SetRead {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(SetRead(object(given.body)?.must("read", boolean)?))
    }
}

#[derive(Serialize)]
struct Changed {
    success: bool,
    changed: i64,
}

async fn set_one(ctx: Ctx, SetRead(read): SetRead) -> Result<Json<Changed>, Fail> {
    let (found, changed) = set_read(&ctx, vec![ctx.param("id").to_owned()], read).await?;
    if found == 0 {
        return Err(not_found());
    }
    Ok(Json(Changed { success: true, changed }))
}

#[derive(Serialize)]
struct Done {
    success: bool,
}

async fn dismiss_one(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    if dismiss(&ctx, vec![ctx.param("id").to_owned()]).await? == 0 {
        return Err(not_found());
    }
    Ok(Json(Done { success: true }))
}

struct Ids(Vec<String>);

impl Input for Ids {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let ids = object(given.body)?.must("ids", array(1..=100, text(1..=64)))?;
        Ok(Ids(ids.into_iter().map(str::to_owned).collect()))
    }
}

#[derive(Serialize)]
struct Dismissed {
    success: bool,
    dismissed: i64,
}

async fn dismiss_some(ctx: Ctx, Ids(ids): Ids) -> Result<Json<Dismissed>, Fail> {
    let dismissed = dismiss(&ctx, ids).await?;
    if dismissed == 0 {
        return Err(not_found());
    }
    Ok(Json(Dismissed { success: true, dismissed }))
}

struct Read {
    all: bool,
    ids: Vec<String>,
    kinds: Option<&'static [&'static str]>,
    read: bool,
}

impl Input for Read {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let all = fields.maybe("all", boolean)?;
        let ids = fields.maybe("ids", array(0..=200, text(0..=64)))?;
        let filter = fields.maybe("filter", one_of(&FILTERS))?;
        let read = fields.maybe("read", boolean)?;
        Ok(Read {
            all: all == Some(true),
            ids: ids.unwrap_or_default().into_iter().map(str::to_owned).collect(),
            kinds: kinds_of(filter),
            read: read.unwrap_or(true),
        })
    }
}

#[derive(Serialize)]
struct Updated {
    success: bool,
    updated: i64,
}

async fn read(ctx: Ctx, asked: Read) -> Result<Json<Updated>, Fail> {
    let updated = if asked.all {
        let me = &ctx.me()?.id;
        let mut sql = Sql::new(r#"update notification set read = true where not read and "userId" = "#);
        let user = sql.arg(me.clone());
        sql.push(&user);
        if let Some(kinds) = asked.kinds {
            let kinds = sql.arg(kinds);
            sql.push(&format!(r#" and type = any({kinds}::text[]::"NotificationType"[])"#));
        }
        sql.push(" returning id");
        let changed = sql.all(&ctx.db, "notification.readAll").await?.len() as i64;
        if changed > 0 {
            adjust_unread(&ctx, me, -changed).await;
        }
        changed
    } else if asked.ids.is_empty() {
        0
    } else {
        set_read(&ctx, asked.ids, asked.read).await?.1
    };
    Ok(Json(Updated { success: true, updated }))
}
