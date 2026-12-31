//! How well members forecast (`lib/forecasting`): the seasons with their boards, and a member's own calibration.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use http::{Method, header};
use serde::{Deserialize, Serialize};
use tokio_postgres::Row;

use crate::cache::Keep;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, LEADERBOARD, Who, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::limit::READ;
use crate::reply::Reply;
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/forecasting/seasons", seasons)
            .for_whom(Who::Unasked)
            .limit(READ)
            .cached(LEADERBOARD),
        endpoint(Method::GET, "/api/forecasting/calibration", calibration).limit(READ),
    ]
}

/// `positionForecast`: the chance of YES a position stands for.
fn forecast(last: Option<f64>, yes: f64, no: f64, spent: i32) -> Option<f64> {
    if let Some(last) = last.filter(|last| last.is_finite()) {
        return Some(last.clamp(0.0, 1.0));
    }
    let (held_yes, held_no) = (yes > 0.5, no > 0.5);
    if held_yes == held_no {
        return None;
    }
    let paid = f64::from(spent);
    Some(if held_yes { (paid / yes).clamp(0.0, 1.0) } else { (1.0 - paid / no).clamp(0.0, 1.0) })
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: String,
    title: String,
    starts_at: At,
    ends_at: At,
    market_count: i64,
}

#[derive(Serialize, Deserialize, Clone)]
struct Chip {
    id: String,
    handle: Option<String>,
    name: Option<String>,
    image: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Score {
    user_id: String,
    points: f64,
    scored: u32,
    brier: f64,
    user: Option<Chip>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Board {
    season: Summary,
    resolved_count: usize,
    leaderboard: Vec<Score>,
}

/// `rankSeason`: by points, then by how many were scored, and else as their first positions came.
fn rank(rows: impl IntoIterator<Item = (String, f64, bool)>) -> Vec<Score> {
    let mut places: HashMap<String, usize> = HashMap::new();
    let mut by: Vec<(String, f64, f64, u32)> = Vec::new();
    for (user, p, yes) in rows {
        let outcome = if yes { 1.0 } else { 0.0 };
        let square = (p - outcome) * (p - outcome);
        let at = *places.entry(user.clone()).or_insert_with(|| {
            by.push((user, 0.0, 0.0, 0));
            by.len() - 1
        });
        let entry = &mut by[at];
        entry.1 += (0.25 - square) * 100.0;
        entry.2 += square;
        entry.3 += 1;
    }
    let mut scores: Vec<Score> = by
        .into_iter()
        .map(|(user_id, points, squares, n)| Score {
            user_id,
            points: (points * 10.0 + 0.5).floor() / 10.0,
            scored: n,
            brier: squares / f64::from(n),
            user: None,
        })
        .collect();
    scores.sort_by(|a, b| b.points.total_cmp(&a.points).then(b.scored.cmp(&a.scored)));
    scores
}

/// `SEASON_BOARD_SIZE`, and `OVERFETCH_CAP` for the hidden who are left out after the cache.
const SIZE: usize = 50;
const SPARE: usize = 200;

const SEASONS: &str = r#"select s.id, s.title, s."startsAt", s."endsAt",
    (select count(*) from prediction_season_market m where m."seasonId" = s.id) from prediction_season s"#;

fn summary(row: &Row) -> Result<Summary, Fail> {
    Ok(Summary {
        id: row.try_get(0)?,
        title: row.try_get(1)?,
        starts_at: row.try_get(2)?,
        ends_at: row.try_get(3)?,
        market_count: row.try_get(4)?,
    })
}

async fn load_board(ctx: &Ctx, id: &str) -> Result<Option<Board>, Fail> {
    let sql = format!("{SEASONS} where s.id = $1");
    let Some(row) = ctx.db.one("predictionSeason.find", &sql, &[&id]).await? else { return Ok(None) };
    let season = summary(&row)?;
    let sql = r#"select p.id, p.status::text from prediction p
        join prediction_season_market m on m."predictionId" = p.id
        where m."seasonId" = $1 and p.status in ('RESOLVED_YES', 'RESOLVED_NO')"#;
    let mut outcomes: HashMap<String, bool> = HashMap::new();
    for row in ctx.db.all("prediction.resolved", sql, &[&id]).await? {
        outcomes.insert(row.try_get(0)?, row.try_get::<_, &str>(1)? == "RESOLVED_YES");
    }
    let mut rows = Vec::new();
    if !outcomes.is_empty() {
        let markets: Vec<String> = outcomes.keys().cloned().collect();
        let sql = r#"select "userId", "predictionId", "lastP", "yesShares", "noShares", spent from prediction_position
            where "predictionId" = any($1) order by id limit 20000"#;
        for row in ctx.db.all("predictionPosition.season", sql, &[&markets]).await? {
            let p = forecast(row.try_get(2)?, row.try_get(3)?, row.try_get(4)?, row.try_get(5)?);
            let outcome = outcomes.get(row.try_get::<_, &str>(1)?).copied();
            if let (Some(p), Some(outcome)) = (p, outcome) {
                rows.push((row.try_get::<_, String>(0)?, p, outcome));
            }
        }
    }
    let mut ranked = rank(rows);
    ranked.truncate(SIZE + SPARE);
    let ids: Vec<String> = ranked.iter().map(|score| score.user_id.clone()).collect();
    let sql = r#"select id, handle, name, image from "user" where id = any($1)"#;
    let mut chips = HashMap::new();
    for row in ctx.db.all("user.chips", sql, &[&ids]).await? {
        let chip = Chip { id: row.try_get(0)?, handle: row.try_get(1)?, name: row.try_get(2)?, image: row.try_get(3)? };
        chips.insert(chip.id.clone(), chip);
    }
    for score in &mut ranked {
        score.user = chips.get(&score.user_id).cloned();
    }
    Ok(Some(Board { season, resolved_count: outcomes.len(), leaderboard: ranked }))
}

/// `getSeasonBoard`: the ranking is kept for a minute with room to spare, and who is on no board is left out after.
async fn board(ctx: &Ctx, id: &str) -> Result<Option<Board>, Fail> {
    let ttl = |board: &Option<Board>| Duration::from_secs(if board.is_some() { 60 } else { 0 });
    let load = async || load_board(ctx, id).await;
    let key = format!("forecast:season:{id}");
    let kept = ctx.cache.through(&key, Keep::ms(60_000).here(), ttl, load).await?;
    let Some(mut board) = (*kept).clone() else { return Ok(None) };
    let hidden = visible::hidden_from_boards(ctx).await?;
    if !hidden.is_empty() {
        let hidden: HashSet<&String> = hidden.iter().collect();
        board.leaderboard.retain(|score| !hidden.contains(&score.user_id));
    }
    board.leaderboard.truncate(SIZE);
    Ok(Some(board))
}

struct Wanted(Option<String>);

impl Input for Wanted {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Wanted(given.query.text("id", 0..=40)?.map(str::to_owned)))
    }
}

#[derive(Serialize)]
struct Seasons {
    seasons: Vec<Summary>,
    board: Option<Board>,
}

async fn seasons(ctx: Ctx, Wanted(wanted): Wanted) -> Result<Reply, Fail> {
    let sql = format!(r#"{SEASONS} order by s."endsAt" desc, s.id limit 12"#);
    let rows = ctx.db.all("predictionSeason.list", &sql, &[]).await?;
    let seasons = rows.iter().map(summary).collect::<Result<Vec<_>, _>>()?;
    let id = wanted.or_else(|| seasons.first().map(|season| season.id.clone()));
    let board = match id.filter(|id| !id.is_empty()) {
        Some(id) => board(&ctx, &id).await?,
        None => None,
    };
    Reply::json(&Seasons { seasons, board })
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Bucket {
    from: f64,
    to: f64,
    count: u32,
    mean_forecast: f64,
    observed: f64,
}

#[derive(Serialize, Deserialize, Clone)]
struct Calibration {
    n: usize,
    brier: f64,
    skill: f64,
    buckets: Vec<Bucket>,
    enough: bool,
}

/// `calibrate` (`lib/predictions/calibration.ts`).
fn calibrate(forecasts: &[(f64, bool)]) -> Calibration {
    let n = forecasts.len();
    if n == 0 {
        return Calibration { n: 0, brier: 0.0, skill: 0.0, buckets: Vec::new(), enough: false };
    }
    let mut square = 0.0;
    let mut bins = [(0u32, 0.0f64, 0u32); 10];
    for &(p, yes) in forecasts {
        let outcome = if yes { 1.0 } else { 0.0 };
        square += (p - outcome) * (p - outcome);
        let bin = &mut bins[((p * 10.0).floor() as usize).min(9)];
        bin.0 += 1;
        bin.1 += p;
        bin.2 += u32::from(yes);
    }
    let brier = square / n as f64;
    let buckets = bins
        .iter()
        .enumerate()
        .filter(|(_, bin)| bin.0 > 0)
        .map(|(i, &(count, sum, yes))| Bucket {
            from: i as f64 / 10.0,
            to: (i + 1) as f64 / 10.0,
            count,
            mean_forecast: sum / f64::from(count),
            observed: f64::from(yes) / f64::from(count),
        })
        .collect();
    Calibration { n, brier, skill: 1.0 - brier / 0.25, buckets, enough: n >= 20 }
}

#[derive(Serialize)]
struct Profile<'a> {
    calibration: &'a Calibration,
}

async fn calibration(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let user = ctx.me()?.id.clone();
    let load = async || {
        let sql = r#"select s."lastP", s."yesShares", s."noShares", s.spent, p.status::text from prediction_position s
            join prediction p on p.id = s."predictionId"
            where s."userId" = $1 and p.status in ('RESOLVED_YES', 'RESOLVED_NO')
            order by s."updatedAt" desc, s.id limit 500"#;
        let mut forecasts = Vec::new();
        for row in ctx.db.all("predictionPosition.calibration", sql, &[&user]).await? {
            if let Some(p) = forecast(row.try_get(0)?, row.try_get(1)?, row.try_get(2)?, row.try_get(3)?) {
                forecasts.push((p, row.try_get::<_, &str>(4)? == "RESOLVED_YES"));
            }
        }
        Ok(calibrate(&forecasts))
    };
    let key = format!("forecast:calibration:{user}");
    let calibration = ctx.cache.get(&key, Keep::ms(10 * 60_000).here(), load).await?;
    Ok(Reply::json(&Profile { calibration: &calibration })?.header(header::CACHE_CONTROL, "private, no-store"))
}
