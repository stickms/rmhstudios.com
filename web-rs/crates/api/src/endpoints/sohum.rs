//! The one switch of the Sohum tracker (`lib/sohumtracker/alerts.server.ts`): "tell me when he joins voice". The
//! dossier itself and its export are Node's: their days are those of New York, and the crate has no time zones.

use http::Method;
use serde::Serialize;

use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::limit::{Limit, READ};
use crate::reply::Json;
use crate::valid;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/sohumtracker/alert", alert).limit(READ).cached(Cached::private(0)),
        endpoint(Method::POST, "/api/sohumtracker/alert", set_alert).limit(Limit::new(
            "sohumtracker-alert",
            20.0,
            60_000,
        )),
    ]
}

/// `SUBJECT_DISCORD_ID` (`lib/sohumtracker/config.ts`).
const SUBJECT: &str = "169194892269060096";

#[derive(Serialize)]
struct Enabled {
    enabled: bool,
}

const FIND: &str = r#"select id from discord_watch_alert where "userId" = $1 and "discordId" = $2 and kind = 'voice'"#;

async fn alert(ctx: Ctx, (): ()) -> Result<Json<Enabled>, Fail> {
    let row = ctx.db.one("discordWatchAlert.find", FIND, &[&ctx.me()?.id, &SUBJECT]).await?;
    Ok(Json(Enabled { enabled: row.is_some() }))
}

struct Wanted(bool);

impl Input for Wanted {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Wanted(valid::object(given.body)?.must("enabled", valid::boolean)?))
    }
}

async fn set_alert(ctx: Ctx, Wanted(enabled): Wanted) -> Result<Json<Enabled>, Fail> {
    let user = &ctx.me()?.id;
    if enabled {
        let sql = r#"insert into discord_watch_alert (id, "userId", "discordId", kind) values ($1, $2, $3, 'voice')
            on conflict ("userId", "discordId", kind) do nothing"#;
        ctx.db.all("discordWatchAlert.create", sql, &[&id::cuid(), user, &SUBJECT]).await?;
    } else {
        let sql = r#"delete from discord_watch_alert where "userId" = $1 and "discordId" = $2 and kind = 'voice'"#;
        ctx.db.all("discordWatchAlert.delete", sql, &[user, &SUBJECT]).await?;
    }
    Ok(Json(Enabled { enabled }))
}
