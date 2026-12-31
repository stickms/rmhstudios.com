//! The top of a game's own board (`*.leaderboard.server.ts`): the same bytes for every caller. Who is off every board
//! is left out before the list is cut, and rows that nobody owns (old scores without a name to them) stay.

use http::Method;
use serde::Serialize;

use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, LEADERBOARD, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At};
use crate::limit::Limit;
use crate::reply::{Json, Reply};
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    let board = |endpoint: Endpoint, name: &'static str, most: f64| {
        endpoint.for_whom(Who::Unasked).limit(Limit::new(name, most, 60_000)).cached(LEADERBOARD)
    };
    vec![
        board(endpoint(Method::GET, "/api/void-breaker/leaderboard", void_breaker), "void-breaker-leaderboard", 20.0),
        board(endpoint(Method::GET, "/api/neon-driftway/leaderboard", neon), "neon-driftway-leaderboard", 20.0),
        board(endpoint(Method::GET, "/api/vega/leaderboard", vega), "vega-leaderboard", 20.0),
        board(endpoint(Method::GET, "/api/signal-forge/leaderboard", signal_forge), "signal-forge-leaderboard", 20.0),
        board(endpoint(Method::GET, "/api/laundry-sort/leaderboard", laundry), "laundry-leaderboard", 30.0),
        board(endpoint(Method::GET, "/api/gabriels-horn/leaderboard", horn), "gabriels-horn-leaderboard", 30.0),
    ]
}

/// The rows of one board. `rest` follows `where (…is not hidden)`; its values come after `$1`.
async fn rows(
    ctx: &Ctx,
    name: &'static str,
    select: &str,
    rest: &str,
    more: &[&dyn Arg],
) -> Result<Vec<tokio_postgres::Row>, Fail> {
    let hidden = visible::hidden_from_boards(ctx).await?;
    let sql = format!(r#"{select} where ("userId" is null or "userId" <> all($1)) {rest}"#);
    let ids: &[String] = &hidden;
    let mut args: Vec<&dyn Arg> = vec![&ids];
    args.extend_from_slice(more);
    ctx.db.all(name, &sql, &args).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Score {
    username: String,
    high_score: i32,
}

async fn high_scores(ctx: &Ctx, name: &'static str, table: &str) -> Result<Vec<Score>, Fail> {
    let select = format!(r#"select username, "highScore" from "{table}""#);
    let rows = rows(ctx, name, &select, r#"order by "highScore" desc, id limit 10"#, &[]).await?;
    rows.iter().map(|row| Ok(Score { username: row.try_get(0)?, high_score: row.try_get(1)? })).collect()
}

async fn void_breaker(ctx: Ctx, (): ()) -> Result<Json<Vec<Score>>, Fail> {
    Ok(Json(high_scores(&ctx, "voidBreakerPlayer.top", "VoidBreakerPlayer").await?))
}

async fn neon(ctx: Ctx, (): ()) -> Result<Json<Vec<Score>>, Fail> {
    Ok(Json(high_scores(&ctx, "neonDriftwayPlayer.top", "NeonDriftwayPlayer").await?))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VegaRow {
    username: String,
    highest_loop: i32,
    highest_level: i32,
    updated_at: At,
}

async fn vega(ctx: Ctx, (): ()) -> Result<Json<Vec<VegaRow>>, Fail> {
    let select = r#"select username, "highestLoop", "highestLevel", "updatedAt" from "VegaPlayer""#;
    let order = r#"order by "highestLevel" desc, "highestLoop" desc, id limit 10"#;
    let rows = rows(&ctx, "vegaPlayer.top", select, order, &[]).await?;
    let rows = rows.iter().map(|row| {
        Ok(VegaRow {
            username: row.try_get(0)?,
            highest_loop: row.try_get(1)?,
            highest_level: row.try_get(2)?,
            updated_at: row.try_get(3)?,
        })
    });
    Ok(Json(rows.collect::<Result<_, Fail>>()?))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ForgeRow {
    username: String,
    high_score: i32,
    floor_reached: i32,
    games_played: i32,
    updated_at: At,
}

async fn signal_forge(ctx: Ctx, (): ()) -> Result<Json<Vec<ForgeRow>>, Fail> {
    let select = r#"select username, "highScore", "floorReached", "gamesPlayed", "updatedAt" from "SignalForgePlayer""#;
    let order = r#"order by "highScore" desc, "floorReached" desc, id limit 100"#;
    let rows = rows(&ctx, "signalForgePlayer.top", select, order, &[]).await?;
    let rows = rows.iter().map(|row| {
        Ok(ForgeRow {
            username: row.try_get(0)?,
            high_score: row.try_get(1)?,
            floor_reached: row.try_get(2)?,
            games_played: row.try_get(3)?,
            updated_at: row.try_get(4)?,
        })
    });
    Ok(Json(rows.collect::<Result<_, Fail>>()?))
}

/// `z.coerce.number().int().min(1).max(50).default(10)`.
fn limit_of(text: Option<&str>) -> Result<i64, Invalid> {
    let Some(text) = text else { return Ok(10) };
    let limit = js::number(text);
    if limit.fract() == 0.0 && (1.0..=50.0).contains(&limit) { Ok(limit as i64) } else { Err(Invalid::Query) }
}

/// Read by hand in Node, so the first of several counts.
struct Laundry {
    versus: bool,
    limit: i64,
}

impl Input for Laundry {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query: &Query = given.query;
        let versus = match query.first("mode") {
            None | Some("solo") => false,
            Some("versus") => true,
            Some(_) => return Err(Invalid::Query),
        };
        Ok(Laundry { versus, limit: limit_of(query.first("limit"))? })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LaundryRow {
    username: String,
    high_score: i32,
    games_played: i32,
    versus_wins: i32,
    versus_played: i32,
    versus_best: i32,
    best_combo: i32,
    total_sorted: i32,
}

async fn laundry(ctx: Ctx, asked: Laundry) -> Result<Reply, Fail> {
    let select = r#"select username, "highScore", "gamesPlayed", "versusWins", "versusPlayed", "versusBest",
        "bestCombo", "totalSorted" from "LaundryPlayer""#;
    // Someone who has never raced has nothing to rank.
    let order = if asked.versus {
        r#"and "versusPlayed" > 0 order by "versusWins" desc, "versusBest" desc, id limit $2"#
    } else {
        r#"and "highScore" > 0 order by "highScore" desc, id limit $2"#
    };
    let rows = rows(&ctx, "laundryPlayer.top", select, order, &[&asked.limit]).await?;
    let rows = rows.iter().map(|row| {
        Ok(LaundryRow {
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
    Reply::json(&rows.collect::<Result<Vec<_>, Fail>>()?)
}

struct Limited(i64);

impl Input for Limited {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Limited(limit_of(given.query.last("limit"))?))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HornRow {
    username: String,
    wins: i32,
    games_played: i32,
    best_hand: Option<i32>,
    horns_sounded: i32,
    horns_won: i32,
}

#[derive(Serialize)]
struct Horn {
    rows: Vec<HornRow>,
}

async fn horn(ctx: Ctx, Limited(limit): Limited) -> Result<Json<Horn>, Fail> {
    let select = r#"select username, wins, "gamesPlayed", "bestHand", "hornsSounded", "hornsWon"
        from "GabrielsHornPlayer""#;
    let order = r#"and "gamesPlayed" > 0 order by wins desc, "gamesPlayed", id limit $2"#;
    let rows = rows(&ctx, "gabrielsHornPlayer.top", select, order, &[&limit]).await?;
    let rows = rows.iter().map(|row| {
        Ok(HornRow {
            username: row.try_get(0)?,
            wins: row.try_get(1)?,
            games_played: row.try_get(2)?,
            best_hand: row.try_get(3)?,
            horns_sounded: row.try_get(4)?,
            horns_won: row.try_get(5)?,
        })
    });
    Ok(Json(Horn { rows: rows.collect::<Result<_, Fail>>()? }))
}
