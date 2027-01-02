//! Void Breaker's board (`lib/game/api/void-breaker.leaderboard.server.ts`). The score stays Node's: the shared score
//! pipeline with its quests, achievements and notices.

use http::Method;
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, LEADERBOARD, Who, endpoint};
use crate::fail::Fail;
use crate::limit::Limit;
use crate::reply::Reply;
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/void-breaker/leaderboard", leaderboard)
            .for_whom(Who::Unasked)
            .limit(Limit::new("void-breaker-leaderboard", 20.0, 60_000))
            .cached(LEADERBOARD),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Ranked {
    username: String,
    high_score: i32,
}

async fn leaderboard(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let hidden = visible::hidden_from_boards(&ctx).await?;
    let sql = r#"select username, "highScore" from "VoidBreakerPlayer"
        where "userId" is null or "userId" <> all($1) order by "highScore" desc, id limit 10"#;
    let rows = ctx.db.all("voidBreakerPlayer.board", sql, &[&*hidden]).await?;
    let board = rows.iter().map(|row| Ok(Ranked { username: row.try_get(0)?, high_score: row.try_get(1)? }));
    Reply::json(&board.collect::<Result<Vec<_>, Fail>>()?)
}
