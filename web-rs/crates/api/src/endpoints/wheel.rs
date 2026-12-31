//! The daily wheel as it stands (`lib/wheel/api/wheel.server.ts`). And the day's one spin.

use http::Method;
use serde::Serialize;

use crate::coins::{self, Kind, Move};
use crate::endpoint::{Ctx, Endpoint, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::At;
use crate::limit::Limit;
use crate::progress;
use crate::reply::{Json, Reply};

/// `WHEEL_SEGMENTS` (`lib/wheel/wheel.ts`): reward and weight, clockwise.
const SEGMENTS: [(u32, u32); 8] = [(5, 28), (10, 24), (15, 16), (25, 12), (40, 9), (60, 6), (100, 4), (250, 1)];

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/wheel", wheel).for_whom(Who::Anybody),
        endpoint(Method::POST, "/api/wheel/spin", spin).limit(Limit::new("wheel-spin", 10.0, 60_000)),
    ]
}

/// `pickSegment`.
fn pick_segment() -> Result<usize, Fail> {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).map_err(Fail::broke)?;
    let unit = (u64::from_le_bytes(bytes) >> 11) as f64 / (1u64 << 53) as f64;
    let mut roll = unit * f64::from(SEGMENTS.iter().map(|segment| segment.1).sum::<u32>());
    for (at, segment) in SEGMENTS.iter().enumerate() {
        roll -= f64::from(segment.1);
        if roll < 0.0 {
            return Ok(at);
        }
    }
    Ok(SEGMENTS.len() - 1)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Won {
    segment: usize,
    reward: u32,
    new_balance: i64,
}

/// The row and the coins together. None when today's was taken.
async fn take(ctx: &Ctx, user: &str, day: &str, segment: usize, reward: u32) -> Result<Option<i64>, Fail> {
    let tx = ctx.db.begin().await?;
    let (row, at) = (i32::try_from(reward).map_err(Fail::broke)?, i32::try_from(segment).map_err(Fail::broke)?);
    let made = tx
        .all(
            "dailyWheelSpin.create",
            r#"insert into daily_wheel_spin (id, "userId", "dateKey", reward, segment) values ($1, $2, $3, $4, $5)
               on conflict ("userId", "dateKey") do nothing returning 1"#,
            &[&id::cuid(), &user, &day, &row, &at],
        )
        .await?;
    if made.is_empty() {
        return Ok(None);
    }
    let key = format!("wheel:{user}:{day}");
    let opts = Move::new(Kind::Reward).note("Daily wheel").about("wheel", day).key(&key);
    coins::credit(&tx, user, i64::from(reward), opts).await?;
    let coins = tx.one("coins.balance", r#"select coins from user_profile where "userId" = $1"#, &[&user]).await?;
    let balance = coins.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
    tx.commit().await?;
    Ok(Some(balance))
}

async fn spin(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let user = &ctx.me()?.id;
    let day = At::now().to_string()[..10].to_owned();
    let segment = pick_segment()?;
    let reward = SEGMENTS[segment].0;
    let new_balance = match take(&ctx, user, &day, segment, reward).await {
        Ok(Some(balance)) => balance,
        // Also a key of the ledger's that another spin took, which Node answers alike.
        Ok(None) => return Ok(Reply::error(409, "Already spun today")),
        Err(error) if error.is_unique_violation() => return Ok(Reply::error(409, "Already spun today")),
        Err(error) => return Err(error),
    };
    progress::award_xp(&ctx.app, user, 10).await;
    progress::grant_achievement(&ctx.app, user, "economy.first_wheel").await;
    Reply::json(&Won { segment, reward, new_balance })
}

#[derive(Serialize)]
struct Spun {
    reward: i32,
    segment: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Wheel {
    segments: [u32; 8],
    weights: [u32; 8],
    signed_in: bool,
    can_spin: bool,
    today: Option<Spun>,
}

async fn wheel(ctx: Ctx, (): ()) -> Result<Json<Wheel>, Fail> {
    let mut wheel = Wheel {
        segments: SEGMENTS.map(|segment| segment.0),
        weights: SEGMENTS.map(|segment| segment.1),
        signed_in: false,
        can_spin: false,
        today: None,
    };
    if let Some(user) = ctx.member() {
        let day = At::now().to_string()[..10].to_owned();
        let sql = r#"select reward, segment from daily_wheel_spin where "userId" = $1 and "dateKey" = $2"#;
        let row = ctx.db.one("dailyWheelSpin.today", sql, &[&user.id, &day]).await?;
        wheel.today =
            row.map(|row| Ok::<_, Fail>(Spun { reward: row.try_get(0)?, segment: row.try_get(1)? })).transpose()?;
        wheel.signed_in = true;
        wheel.can_spin = wheel.today.is_none();
    }
    Ok(Json(wheel))
}
