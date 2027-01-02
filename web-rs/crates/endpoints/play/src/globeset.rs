//! A member's record at GlobeSet races, which the games hub writes (`lib/globeset`).

use http::Method;
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Who, endpoint};
use crate::fail::Fail;
use crate::limit::Limit;
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::GET, "/api/globeset/record", record).for_whom(Who::Anybody).limit(Limit::new(
        "globeset-record",
        60.0,
        60_000,
    ))]
}

#[derive(Serialize)]
struct Answer {
    record: Option<Record>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    races_played: i32,
    races_won: i32,
    best_race_ms: Option<i32>,
    sets_found: i32,
}

async fn record(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let Some(user) = ctx.member() else { return Reply::json(&Answer { record: None }) };
    let sql = r#"select "racesPlayed", "racesWon", "bestRaceMs", "setsFound" from globeset_player where "userId" = $1"#;
    let row = ctx.db.one("globeSetPlayer.record", sql, &[&user.id]).await?;
    let record = row
        .map(|row| {
            Ok::<_, Fail>(Record {
                races_played: row.try_get(0)?,
                races_won: row.try_get(1)?,
                best_race_ms: row.try_get(2)?,
                sets_found: row.try_get(3)?,
            })
        })
        .transpose()?;
    Reply::json(&Answer { record })
}
