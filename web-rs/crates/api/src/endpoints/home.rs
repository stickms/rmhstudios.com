//! What the front of the site says about itself (`lib/delight/museum.server.ts`).

use http::Method;
use serde::{Deserialize, Serialize};

use crate::cache::Keep;
use crate::endpoint::{Cached, Ctx, Endpoint, Who, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::limit::READ;
use crate::reply::Json;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        // What an admin writes shows at once: the write drops the key, and the whole answer is not kept.
        endpoint(Method::GET, "/api/museum", museum)
            .for_whom(Who::Unasked)
            .limit(READ)
            .not_micro()
            .cached(Cached::public(60).shared(300)),
    ]
}

/// A time in the site's own history.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Era {
    id: String,
    era_date: String,
    title: String,
    body: String,
    image_url: Option<String>,
}

#[derive(Serialize)]
struct Museum {
    eras: std::sync::Arc<Vec<Era>>,
}

async fn museum(ctx: Ctx, (): ()) -> Result<Json<Museum>, Fail> {
    let load = async || {
        let sql =
            r#"select id, "eraDate", title, body, "imageUrl" from site_era order by "eraDate" desc, id limit 200"#;
        let era = |row: &tokio_postgres::Row| {
            Ok(Era {
                id: row.try_get(0)?,
                era_date: row.try_get::<_, At>(1)?.to_string().chars().take(10).collect(),
                title: row.try_get(2)?,
                body: row.try_get(3)?,
                image_url: row.try_get(4)?,
            })
        };
        ctx.db.all("siteEra.list", sql, &[]).await?.iter().map(era).collect()
    };
    Ok(Json(Museum { eras: ctx.cache.get("delight:museum", Keep::ms(300_000).here(), load).await? }))
}
