//! `GET /api/today`: the day's check-in, wheel, puzzles and quests at a glance (`lib/quests/api/today.server.ts`).

use http::Method;
use serde::Serialize;

use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, endpoint};
use crate::fail::Fail;
use crate::js::{self, At};
use crate::limit::Limit;
use crate::reply::Json;

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::GET, "/api/today", today).limit(Limit::new("today", 30.0, 60_000))]
}

const PUZZLE_MODES: [&str; 7] = ["lights-out", "alibi", "spectrum", "outcast", "chainlink", "impostor", "globeset"];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Today {
    date_key: String,
    streak: Streak,
    wheel: Wheel,
    puzzles: Vec<Puzzle>,
    quests: Quests,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Streak {
    current: i32,
    checked_in_today: bool,
    freeze_tokens: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Wheel {
    spun_today: bool,
}

#[derive(Serialize)]
struct Puzzle {
    mode: &'static str,
    done: bool,
}

#[derive(Serialize)]
struct Quests {
    total: usize,
    completed: usize,
    claimable: usize,
}

async fn today(ctx: Ctx, (): ()) -> Result<Json<Today>, Fail> {
    let me = &ctx.me()?.id;
    let now = At::now();
    // The day in UTC, `YYYY-MM-DD`: the streak's and the quests' key are the same.
    let day = now.to_string()[..10].to_owned();
    let streak = r#"select current, "lastDay", "freezeTokens" from streak where "userId" = $1 and kind = 'daily'"#;
    let wheel = r#"select id from daily_wheel_spin where "userId" = $1 and "dateKey" = $2"#;
    let puzzles = r#"select "gameMode" from daily_puzzle_score
        where "userId" = $1 and "dateKey" = $2 and "gameMode" = any($3)"#;
    let quests = r#"select completed, claimed from user_quest
        where "userId" = $1 and "periodKey" = $2 and "questId" = any($3)"#;
    let modes: &[&str] = &PUZZLE_MODES;
    let ids = &ctx.build.daily_quests;
    let (first, second): ([&dyn Arg; 1], [&dyn Arg; 2]) = ([me], [me, &day]);
    let (third, fourth): ([&dyn Arg; 3], [&dyn Arg; 3]) = ([me, &day, &modes], [me, &day, ids]);
    let (streak, wheel, puzzles, quests) = tokio::try_join!(
        ctx.db.one("streak.today", streak, &first),
        ctx.db.one("dailyWheelSpin.today", wheel, &second),
        ctx.db.all("dailyPuzzleScore.today", puzzles, &third),
        ctx.db.all("userQuest.today", quests, &fourth),
    )?;
    let (current, last, freezes): (i32, Option<String>, i32) = match &streak {
        Some(row) => (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?),
        None => (0, None, 0),
    };
    // A streak still shows while the check-in was yesterday, or enough freezes bridge the gap (`getStreak`).
    let gap = last.as_deref().filter(|last| !last.is_empty()).map(|last| match (At::parse(last), At::parse(&day)) {
        (Some(last), Some(day)) => Ok((day.0 - last.0 + js::DAY / 2).div_euclid(js::DAY)),
        _ => Err(Fail::broke("a streak's day that is none")),
    });
    let lives = gap.transpose()?.is_some_and(|gap| gap <= 1 || gap - 1 <= i64::from(freezes));
    let mut done: Vec<String> = Vec::new();
    for row in &puzzles {
        done.push(row.try_get(0)?);
    }
    let (mut completed, mut claimable) = (0, 0);
    for row in &quests {
        let (complete, claimed): (bool, bool) = (row.try_get(0)?, row.try_get(1)?);
        completed += usize::from(complete);
        claimable += usize::from(complete && !claimed);
    }
    Ok(Json(Today {
        streak: Streak {
            current: if lives { current } else { 0 },
            checked_in_today: last.as_deref() == Some(day.as_str()),
            freeze_tokens: freezes,
        },
        wheel: Wheel { spun_today: wheel.is_some() },
        puzzles: PUZZLE_MODES.map(|mode| Puzzle { mode, done: done.iter().any(|known| known == mode) }).into(),
        quests: Quests { total: ids.len(), completed, claimable },
        date_key: day,
    }))
}
