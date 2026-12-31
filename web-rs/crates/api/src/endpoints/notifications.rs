//! What a member is told of (`lib/notifications.server.ts`).

use std::sync::Arc;

use http::Method;
use serde::Serialize;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::js::{At, Json as Any};
use crate::people::{self, Person};
use crate::reply::Json;

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::GET, "/api/notifications", notifications)]
}

/// Which kinds each filter shows (`NOTIFICATION_FILTERS`), of which the first shows all.
const FILTERS: [&str; 5] = ["all", "mentions", "follows", "likes", "system"];
const MENTIONS: [&str; 3] = ["MENTION", "REPLY", "COMMENT"];
const FOLLOWS: [&str; 1] = ["FOLLOW"];
const LIKES: [&str; 2] = ["LIKE", "REPOST"];
const SYSTEM: [&str; 1] = ["SYSTEM"];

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
            kinds: match filter {
                Some("mentions") => Some(&MENTIONS),
                Some("follows") => Some(&FOLLOWS),
                Some("likes") => Some(&LIKES),
                Some("system") => Some(&SYSTEM),
                _ => None,
            },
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
