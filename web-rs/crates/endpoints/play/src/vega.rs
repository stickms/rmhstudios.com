//! Project Vega's board (`lib/game/api/vega.leaderboard.server.ts`). The score stays Node's: quests and achievements.

use http::Method;
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, LEADERBOARD, Who, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::limit::Limit;
use crate::reply::Reply;
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/vega/leaderboard", leaderboard)
            .for_whom(Who::Unasked)
            .limit(Limit::new("vega-leaderboard", 20.0, 60_000))
            .cached(LEADERBOARD),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Ranked {
    username: String,
    highest_loop: i32,
    highest_level: i32,
    updated_at: At,
}

async fn leaderboard(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let hidden = visible::hidden_from_boards(&ctx).await?;
    let sql = r#"select username, "highestLoop", "highestLevel", "updatedAt" from "VegaPlayer"
        where "userId" is null or "userId" <> all($1) order by "highestLevel" desc, "highestLoop" desc, id limit 10"#;
    let rows = ctx.db.all("vegaPlayer.board", sql, &[&*hidden]).await?;
    let board = rows.iter().map(|row| {
        Ok(Ranked {
            username: row.try_get(0)?,
            highest_loop: row.try_get(1)?,
            highest_level: row.try_get(2)?,
            updated_at: row.try_get(3)?,
        })
    });
    Reply::json(&board.collect::<Result<Vec<_>, Fail>>()?)
}
