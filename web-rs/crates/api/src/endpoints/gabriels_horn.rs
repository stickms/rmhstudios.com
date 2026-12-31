//! Gabriel's Horn: the record board and a member's own table reading (`features/gabriels-horn/api/*.server.ts`). The
//! house rule stays Node's: it asks a model.

use http::{Method, header};
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, LEADERBOARD, Who, endpoint};
use crate::fail::Fail;
use crate::limit::{Limit, READ};
use crate::reply::Reply;
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/gabriels-horn/leaderboard", leaderboard)
            .for_whom(Who::Unasked)
            .limit(Limit::new("gabriels-horn-leaderboard", 30.0, 60_000))
            .cached(LEADERBOARD),
        endpoint(Method::GET, "/api/gabriels-horn/table-read", table_read).limit(READ),
    ]
}

struct Most(i64);

impl Input for Most {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Most(given.query.integer("limit", 1..=50)?.unwrap_or(10)))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Ranked {
    username: String,
    wins: i32,
    games_played: i32,
    best_hand: Option<i32>,
    horns_sounded: i32,
    horns_won: i32,
}

#[derive(Serialize)]
struct Board {
    rows: Vec<Ranked>,
}

async fn leaderboard(ctx: Ctx, Most(most): Most) -> Result<Reply, Fail> {
    let hidden = visible::hidden_from_boards(&ctx).await?;
    let sql = r#"select username, wins, "gamesPlayed", "bestHand", "hornsSounded", "hornsWon"
        from "GabrielsHornPlayer" where "gamesPlayed" > 0 and ("userId" is null or "userId" <> all($1))
        order by wins desc, "gamesPlayed", id limit $2"#;
    let rows = ctx.db.all("gabrielsHornPlayer.board", sql, &[&*hidden, &most]).await?;
    let rows = rows.iter().map(|row| {
        Ok(Ranked {
            username: row.try_get(0)?,
            wins: row.try_get(1)?,
            games_played: row.try_get(2)?,
            best_hand: row.try_get(3)?,
            horns_sounded: row.try_get(4)?,
            horns_won: row.try_get(5)?,
        })
    });
    Reply::json(&Board { rows: rows.collect::<Result<_, Fail>>()? })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Career {
    games: i32,
    claims: i32,
    lies: i32,
    calls: i32,
    calls_correct: i32,
    lie_claim_ms: i32,
    truth_claim_ms: i32,
}

#[derive(Serialize)]
struct TableRead {
    career: Option<Career>,
}

async fn table_read(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select games, claims, lies, calls, "callsCorrect", "lieClaimMs", "truthClaimMs"
        from gabriels_horn_table_read where "userId" = $1"#;
    let career = match ctx.db.one("gabrielsHornTableRead.mine", sql, &[&ctx.me()?.id]).await? {
        None => None,
        Some(row) => Some(Career {
            games: row.try_get(0)?,
            claims: row.try_get(1)?,
            lies: row.try_get(2)?,
            calls: row.try_get(3)?,
            calls_correct: row.try_get(4)?,
            lie_claim_ms: row.try_get(5)?,
            truth_claim_ms: row.try_get(6)?,
        }),
    };
    Ok(Reply::json(&TableRead { career })?.header(header::CACHE_CONTROL, "private, no-store"))
}
