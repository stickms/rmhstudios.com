//! The check-in streak as it stands (`lib/api/routes/streak.server.ts`, `lib/streak.server.ts`): the history, the day's
//! check-in and buying a freeze.

use http::Method;
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, endpoint};
use crate::fail::Fail;
use crate::js::{At, DAY};
use crate::limit::Limit;
use crate::progress::{self, FreezeError};
use crate::reply::{Json, Reply};

/// How far back the check-in history reaches, in days.
const HISTORY_DAYS: i64 = 400;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/streak", streak),
        endpoint(Method::POST, "/api/streak", check_in).limit(Limit::new("streak-checkin", 20.0, 60_000)),
        endpoint(Method::POST, "/api/streak/freeze", freeze).limit(Limit::new("streak-freeze", 10.0, 60_000)),
    ]
}

async fn check_in(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    match progress::check_in(&ctx.app, &ctx.me()?.id).await {
        Ok(done) => Reply::json(&done),
        Err(error) => {
            eprintln!("[api] Streak check-in error: {error:?}");
            Ok(Reply::error(500, "Internal Server Error"))
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bought {
    success: bool,
    cost: i64,
    freeze_tokens: i32,
    new_balance: i64,
}

async fn freeze(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    match progress::buy_freeze(&ctx.app, &ctx.me()?.id).await {
        Ok((freeze_tokens, new_balance)) => {
            Reply::json(&Bought { success: true, cost: progress::FREEZE_COST, freeze_tokens, new_balance })
        }
        Err(FreezeError::Most) => {
            let most = progress::MOST_FREEZES;
            Ok(Reply::error(400, &format!("You already hold the maximum of {most} freezes")))
        }
        Err(FreezeError::Coins(crate::coins::Error::Insufficient { .. })) => Ok(Reply::error(400, "Not enough coins")),
        Err(FreezeError::Coins(error)) => Err(error.into()),
    }
}

#[derive(Serialize)]
struct Day {
    day: String,
    coins: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Streak {
    current: i32,
    longest: i32,
    total_check_ins: i32,
    checked_in_today: bool,
    reward: i32,
    freeze_tokens: i32,
    freeze_used: i32,
    days: Vec<Day>,
    next_reward: i64,
}

fn day_key(at: At) -> String {
    at.to_string()[..10].to_owned()
}

/// `checkInReward`: 5, and 2 more for each full week, up to 25.
fn check_in_reward(streak: i64) -> i64 {
    (5 + (streak.max(1) - 1) / 7 * 2).min(25)
}

async fn streak(ctx: Ctx, (): ()) -> Result<Json<Streak>, Fail> {
    let me = &ctx.me()?.id;
    let now = At::now();
    let since = now.plus(-HISTORY_DAYS * DAY);
    let row_sql = r#"select current, longest, "totalDays", "lastDay", "freezeTokens" from streak
        where "userId" = $1 and kind = 'daily'"#;
    let paid_sql = r#"select amount::bigint, "createdAt" from coin_transaction
        where "recipientId" = $1 and type::text = 'REWARD' and "entityType" = 'streak' and "createdAt" >= $2
        order by "createdAt""#;
    let (row_args, paid_args): ([&dyn crate::db::Arg; 1], [&dyn crate::db::Arg; 2]) = ([me], [me, &since]);
    let (row, paid) = tokio::try_join!(
        ctx.db.one("streak.daily", row_sql, &row_args),
        ctx.db.all("coinTransaction.streakDays", paid_sql, &paid_args),
    )?;

    let today = day_key(now);
    let mut streak = Streak {
        current: 0,
        longest: 0,
        total_check_ins: 0,
        checked_in_today: false,
        reward: 0,
        freeze_tokens: 0,
        freeze_used: 0,
        days: Vec::new(),
        next_reward: 0,
    };
    if let Some(row) = row {
        let (current, last): (i32, Option<String>) = (row.try_get(0)?, row.try_get(3)?);
        streak.longest = row.try_get(1)?;
        streak.total_check_ins = row.try_get(2)?;
        streak.freeze_tokens = row.try_get(4)?;
        streak.checked_in_today = last.as_deref() == Some(today.as_str());
        // It survives a check-in today or yesterday, or a gap that the freezes held can bridge.
        let gap = last.filter(|last| !last.is_empty()).and_then(|last| {
            let (then, now) = (At::parse(&last)?, At::parse(&today)?);
            Some((now.0 - then.0).div_euclid(DAY))
        });
        if gap.is_some_and(|gap| gap <= 1 || gap - 1 <= i64::from(streak.freeze_tokens)) {
            streak.current = current;
        }
    }
    for row in &paid {
        let (coins, at): (i64, At) = (row.try_get(0)?, row.try_get(1)?);
        let day = day_key(at);
        match streak.days.iter_mut().find(|known| known.day == day) {
            Some(known) => known.coins = coins,
            None => streak.days.push(Day { day, coins }),
        }
    }
    streak.next_reward = check_in_reward(i64::from(streak.current) + 1);
    Ok(Json(streak))
}
