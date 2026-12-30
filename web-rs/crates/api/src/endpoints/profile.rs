//! What a member has done and is (`lib/achievements.server.ts`).

use std::collections::HashMap;

use http::Method;
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, LIVE_LIST, Who, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::reply::{Json, Reply};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/achievements/$userId", achievements)
            .for_whom(Who::Unasked)
            .cached(LIVE_LIST)
            // Who has just unlocked something looks here.
            .not_micro(),
    ]
}

#[derive(Serialize)]
struct Achievements {
    stats: Stats,
    achievements: Vec<Achieved>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    unlocked: usize,
    total: usize,
    coins_earned: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Achieved {
    id: String,
    name: String,
    description: String,
    icon: String,
    category: String,
    tier: String,
    group: Option<String>,
    target: f64,
    coin_reward: f64,
    secret: bool,
    unlocked: bool,
    unlocked_at: Option<At>,
    progress: f64,
}

async fn achievements(ctx: Ctx, (): ()) -> Result<Json<Achievements>, Fail> {
    let sql = r#"select id from "user" where id = $1 or handle = $1 limit 1"#;
    let Some(member) = ctx.db.one("user.byIdOrHandle", sql, &[&ctx.param("userId")]).await? else {
        return Err(Reply::error(404, "User not found").into());
    };
    let sql = r#"select "achievementId", progress, "unlockedAt" from user_achievement where "userId" = $1"#;
    let rows = ctx.db.all("userAchievement.ofMember", sql, &[&member.try_get::<_, String>(0)?]).await?;
    let rows = rows
        .iter()
        .map(|row| Ok((row.try_get(0)?, (row.try_get(1)?, row.try_get(2)?))))
        .collect::<Result<HashMap<&str, (i32, Option<At>)>, Fail>>()?;
    let achieved: Vec<Achieved> = ctx
        .build
        .achievements
        .iter()
        .map(|def| {
            let (progress, unlocked_at) = rows.get(def.id.as_str()).copied().unwrap_or_default();
            let unlocked = unlocked_at.is_some();
            // A secret is kept until it is found.
            let shown = |text: &String, masked: &str| {
                if def.secret && !unlocked { masked.to_owned() } else { text.clone() }
            };
            Achieved {
                id: def.id.clone(),
                name: shown(&def.name, "???"),
                description: shown(&def.description, "Hidden achievement"),
                icon: shown(&def.icon, "❓"),
                category: def.category.clone(),
                tier: def.tier.clone(),
                group: def.group.clone(),
                target: def.target,
                coin_reward: def.coin_reward,
                secret: def.secret,
                unlocked,
                unlocked_at,
                progress: f64::from(progress).min(def.target),
            }
        })
        .collect();
    let unlocked = achieved.iter().filter(|one| one.unlocked);
    Ok(Json(Achievements {
        stats: Stats {
            unlocked: unlocked.clone().count(),
            total: achieved.len(),
            coins_earned: unlocked.map(|one| one.coin_reward).sum::<f64>() + 0.0,
        },
        achievements: achieved,
    }))
}
