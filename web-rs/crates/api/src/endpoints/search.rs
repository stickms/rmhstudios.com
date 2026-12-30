//! Searches a member has kept (`lib/search/saved.server.ts`).

use http::Method;
use serde::{Deserialize, Serialize};

use crate::cache::Keep;
use crate::endpoint::{Ctx, Endpoint, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::reply::Json;

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::GET, "/api/search/saved", saved)]
}

const MOST_SAVED: i64 = 25;

#[derive(Serialize)]
struct Saved {
    saved: std::sync::Arc<Vec<Search>>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Search {
    id: String,
    query: String,
    types: Vec<String>,
    alerts: bool,
    created_at: At,
}

async fn saved(ctx: Ctx, (): ()) -> Result<Json<Saved>, Fail> {
    let me = &ctx.me()?.id;
    let load = async || {
        let sql = r#"select id, coalesce(query, ''), coalesce(types, '{}'), notify, "createdAt" from custom_feed
            where "ownerId" = $1 and kind = 'search' order by "createdAt" desc, id limit $2"#;
        let rows = ctx.db.all("customFeed.searches", sql, &[me, &MOST_SAVED]).await?;
        let search = |row: &tokio_postgres::Row| {
            Ok(Search {
                id: row.try_get(0)?,
                query: row.try_get(1)?,
                types: row.try_get(2)?,
                alerts: row.try_get(3)?,
                created_at: row.try_get(4)?,
            })
        };
        rows.iter().map(search).collect::<Result<_, Fail>>()
    };
    // Whoever saves or drops one drops the key.
    Ok(Json(Saved { saved: ctx.cache.get(&format!("saved-search:list:{me}"), Keep::ms(30_000).here(), load).await? }))
}
