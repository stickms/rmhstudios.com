//! A member's own recent activity (`app/routes/api/activity`). Adding to it is Node's, which gathers the events of two
//! seconds into one write.

use http::Method;
use serde::Serialize;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::js::{At, Json as Any};
use crate::limit::READ;
use crate::reply::Json;

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::GET, "/api/activity", list).limit(READ)]
}

struct Asked {
    limit: i64,
    kind: Option<String>,
    entity: Option<String>,
}

impl Input for Asked {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let limit = given.query.integer("limit", 1..=50)?.unwrap_or(20);
        let kind = given.query.text("kind", 0..=24)?.filter(|kind| !kind.is_empty()).map(str::to_owned);
        let entity = given.query.text("entityId", 0..=191)?.filter(|entity| !entity.is_empty()).map(str::to_owned);
        Ok(Asked { limit, kind, entity })
    }
}

#[derive(Serialize)]
struct Items {
    items: Vec<Item>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: String,
    verb: String,
    kind: String,
    entity_id: String,
    meta: Any,
    at: At,
}

async fn list(ctx: Ctx, asked: Asked) -> Result<Json<Items>, Fail> {
    let mut sql = Sql::new(
        r#"select a.id::text, a.verb::text, a.kind, a."entityId",
            case when a.meta = 'null'::jsonb then '{}'::jsonb else a.meta end, a.at from activity a where "#,
    );
    let me = sql.arg(ctx.me()?.id.clone());
    sql.push(&format!(r#"a."userId" = {me}"#));
    if let Some(kind) = asked.kind {
        let kind = sql.arg(kind);
        sql.push(&format!(" and a.kind = {kind}"));
    }
    if let Some(entity) = asked.entity {
        let entity = sql.arg(entity);
        sql.push(&format!(r#" and a."entityId" = {entity}"#));
    }
    let most = sql.arg(asked.limit);
    sql.push(&format!(" order by a.at desc, a.id limit {most}"));
    let rows = sql.all(&ctx.db, "activity.own").await?;
    let item = |row: &tokio_postgres::Row| {
        Ok(Item {
            id: row.try_get(0)?,
            verb: row.try_get(1)?,
            kind: row.try_get(2)?,
            entity_id: row.try_get(3)?,
            meta: row.try_get(4)?,
            at: row.try_get(5)?,
        })
    };
    Ok(Json(Items { items: rows.iter().map(item).collect::<Result<_, Fail>>()? }))
}
