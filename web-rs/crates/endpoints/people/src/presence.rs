//! How many people are on the site (`lib/presence`). The number is kept under Node's key for fifteen seconds.

use http::{Method, header};
use serde::Serialize;

use crate::cache::Keep;
use crate::endpoint::{Ctx, Endpoint, Who, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::GET, "/api/presence/online-count", online).for_whom(Who::Unasked)]
}

#[derive(Serialize)]
struct Online {
    count: i64,
}

async fn online(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let count = ctx.cache.get("presence:online-count", Keep::ms(15_000), || counted(&ctx)).await;
    match count {
        Ok(count) => Ok(Reply::json(&Online { count: *count })?.header(header::CACHE_CONTROL, "public, max-age=30")),
        Err(fail) => {
            crate::metrics::error("GET /api/presence/online-count", &format!("{fail:?}"), None);
            Reply::json(&Online { count: 0 })
        }
    }
}

/// `getOnlinePresenceCount`: who Redis heard from in these two minutes, or who the database last saw then.
async fn counted(ctx: &Ctx) -> Result<i64, Fail> {
    if let Some(redis) = &ctx.redis {
        let minute = At::now().0.div_euclid(60_000);
        let keys = [format!("presence:min:{minute}"), format!("presence:min:{}", minute - 1)];
        if let Some(count) = redis.union_count(&[&keys[0], &keys[1]]).await {
            return Ok(count as i64);
        }
    }
    let sql = r#"select count(*) from "user" where "lastSeenAt" >= $1 and "isBot" = false"#;
    let row = ctx.db.one("user.online", sql, &[&At::now().plus(-2 * 60_000)]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?.unwrap_or(0))
}
