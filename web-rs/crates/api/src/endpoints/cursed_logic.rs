//! Cursed Logic's board (`features/cursed-logic/api`). Its score route goes through the games' shared pipeline.

use http::Method;
use serde::Serialize;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, LEADERBOARD, Who, endpoint};
use crate::fail::Fail;
use crate::js::Json as Any;
use crate::limit::Limit;
use crate::reply::Json;
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    const BOARD: Limit = Limit::new("cursed-logic-leaderboard", 30.0, 60_000);
    vec![
        endpoint(Method::GET, "/api/cursed-logic/leaderboard", leaderboard)
            .for_whom(Who::Unasked)
            .limit(BOARD)
            .cached(LEADERBOARD),
    ]
}

#[derive(Serialize)]
struct Run {
    rank: usize,
    username: String,
    score: i32,
    duels: i32,
    sector: f64,
    victory: bool,
    pacts: f64,
}

#[derive(Serialize)]
struct Board {
    entries: Vec<Run>,
}

/// `cleanMeta`, for one key: a number, rounded and held between 0 and `most`.
fn bounded(meta: &Any, key: &str, most: f64) -> Option<f64> {
    meta.get(key).and_then(Any::as_f64).map(|value| (value + 0.5).floor().clamp(0.0, most))
}

async fn leaderboard(ctx: Ctx, (): ()) -> Result<Json<Board>, Fail> {
    let hidden = visible::hidden_from_boards(&ctx).await?;
    let mut sql = Sql::new(
        r#"select coalesce(username, 'Player'), score, progress, meta from game_stat
        where "gameId" = 'cursed-logic' and score > 0"#,
    );
    if !hidden.is_empty() {
        let hidden = sql.arg(hidden.to_vec());
        sql.push(&format!(r#" and "userId" <> all({hidden})"#));
    }
    sql.push(r#" order by score desc, "updatedAt", id limit 10"#);
    let rows = sql.all(&ctx.read, "gameStat.cursedLogic").await?;
    let entries = rows
        .iter()
        .zip(1..)
        .map(|(row, rank)| {
            let meta: Any = row.try_get(3)?;
            Ok(Run {
                rank,
                username: row.try_get(0)?,
                score: row.try_get(1)?,
                duels: row.try_get(2)?,
                sector: bounded(&meta, "sector", 5.0).unwrap_or(1.0),
                victory: bounded(&meta, "victory", 1.0) == Some(1.0),
                pacts: bounded(&meta, "pacts", 4.0).unwrap_or(0.0),
            })
        })
        .collect::<Result<_, Fail>>()?;
    Ok(Json(Board { entries }))
}
