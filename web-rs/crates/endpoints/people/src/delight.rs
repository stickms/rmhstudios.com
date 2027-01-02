//! The April Fools flag and whether a hunt is on (`lib/delight/config.server.ts`).

use http::Method;
use serde::{Deserialize, Serialize};

use crate::cache::Keep;
use crate::endpoint::{Cached, Ctx, Endpoint, Who, endpoint};
use crate::fail::Fail;
use crate::limit::READ;
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/delight/config", config)
            .for_whom(Who::Unasked)
            .limit(READ)
            // An admin's change clears the kept answer and must show at once.
            .not_micro()
            .cached(Cached::public(60).shared(60)),
    ]
}

#[derive(Serialize, Deserialize)]
struct Config {
    fools: bool,
    hunt: bool,
}

async fn config(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let load = async || {
        let sql = r#"select exists (select 1 from delight_setting where key = 'aprilfools' and value = '1'),
            exists (select 1 from hunt where active)"#;
        let row = ctx.db.one("delightSetting.config", sql, &[]).await?;
        let row = row.ok_or_else(|| Fail::broke("no row"))?;
        Ok(Config { fools: row.try_get(0)?, hunt: row.try_get(1)? })
    };
    Reply::json(&*ctx.cache.get("delight:config", Keep::ms(60_000).here(), load).await?)
}
