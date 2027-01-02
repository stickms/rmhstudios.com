//! The two boards of Laundry Sort (`features/laundry-sort/api/laundry-sort.leaderboard.server.ts`). The score stays
//! Node's: it counts towards quests and the arcade's challenges.

use http::Method;
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, LEADERBOARD, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js;
use crate::limit::Limit;
use crate::reply::Reply;
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/laundry-sort/leaderboard", leaderboard)
            .for_whom(Who::Unasked)
            .limit(Limit::new("laundry-leaderboard", 30.0, 60_000))
            .cached(LEADERBOARD),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Ranked {
    username: String,
    high_score: i32,
    games_played: i32,
    versus_wins: i32,
    versus_played: i32,
    versus_best: i32,
    best_combo: i32,
    total_sorted: i32,
}

async fn leaderboard(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let mode = query.first("mode").unwrap_or("solo");
    let limit = query.first("limit").map_or(10.0, js::number);
    if !matches!(mode, "solo" | "versus") || limit.fract() != 0.0 || !(1.0..=50.0).contains(&limit) {
        return Ok(Reply::error(400, "Invalid query"));
    }
    // Somebody who has never raced has nothing to rank.
    let (played, order) = if mode == "versus" {
        (r#""versusPlayed""#, r#""versusWins" desc, "versusBest" desc"#)
    } else {
        (r#""highScore""#, r#""highScore" desc"#)
    };
    let hidden = visible::hidden_from_boards(&ctx).await?;
    let sql = format!(
        r#"select username, "highScore", "gamesPlayed", "versusWins", "versusPlayed", "versusBest", "bestCombo",
            "totalSorted" from "LaundryPlayer"
        where {played} > 0 and ("userId" is null or "userId" <> all($1)) order by {order}, id limit $2"#
    );
    let rows = ctx.db.all("laundryPlayer.board", &sql, &[&*hidden, &(limit as i64)]).await?;
    let board = rows.iter().map(|row| {
        Ok(Ranked {
            username: row.try_get(0)?,
            high_score: row.try_get(1)?,
            games_played: row.try_get(2)?,
            versus_wins: row.try_get(3)?,
            versus_played: row.try_get(4)?,
            versus_best: row.try_get(5)?,
            best_combo: row.try_get(6)?,
            total_sorted: row.try_get(7)?,
        })
    });
    Reply::json(&board.collect::<Result<Vec<_>, Fail>>()?)
}
