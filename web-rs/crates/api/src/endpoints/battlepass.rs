//! The battle pass as a member sees it (`lib/battlepass`). Claiming a tier pays coins or XP and unlocking the premium
//! track takes coins: both are Node's.

use http::Method;
use serde::Serialize;

use crate::arcade_lists::{BattlePass, Season};
use crate::cache::Keep;
use crate::endpoint::{Ctx, Endpoint, Who, endpoint};
use crate::fail::Fail;
use crate::js::{At, Json as Any};
use crate::reply::Json;

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::GET, "/api/battlepass", pass).for_whom(Who::Anybody)]
}

/// `MIN_SAMPLE`: fewer players than this and the percentile says more about them than the site.
const MIN_SAMPLE: i64 = 20;

/// `measureScale`: how much XP the season before was played for, against what the unscaled pass costs.
async fn measure(ctx: &Ctx, pass: &BattlePass, previous: &str) -> Result<f64, Fail> {
    let sql = r#"select percentile_cont(0.75) within group (order by "seasonXp")::float8, count(*)
        from user_season_progress where "seasonId" = $1 and "seasonXp" > 0"#;
    let row = ctx.db.one("userSeasonProgress.scale", sql, &[&previous]).await?;
    let row = row.ok_or_else(|| Fail::broke("nothing was counted"))?;
    let (p75, players): (Option<f64>, i64) = (row.try_get(0)?, row.try_get(1)?);
    let base: f64 = pass.costs.iter().sum();
    Ok(match p75 {
        Some(p75) if players >= MIN_SAMPLE => {
            ((p75 / base).clamp(pass.min_scale, pass.max_scale) * 20.0 + 0.5).floor() / 20.0
        }
        _ => 1.0,
    })
}

/// `seasonXpScale`, kept for six hours. Season 1 is never a sample, and a failed read is 1 for this request only.
async fn scale(ctx: &Ctx, pass: &BattlePass, season: &Season) -> f64 {
    let previous = season.number - 1;
    let load = async || {
        if previous < 2 { Ok(1.0) } else { measure(ctx, pass, &format!("S{previous}")).await }
    };
    let key = format!("battlepass:scale:{}", season.number);
    match ctx.cache.get(&key, Keep::ms(6 * 60 * 60_000), load).await {
        Ok(scale) => *scale,
        Err(error) => {
            eprintln!("[api] the battle pass's scale: {error:?}");
            1.0
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Pass {
    season: Running,
    tiers: Vec<Tier>,
    season_xp: i32,
    current_tier: usize,
    premium: bool,
    claimed_free: Any,
    claimed_paid: Any,
    signed_in: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Running {
    id: String,
    name: String,
    ends_at: At,
    premium_price: i64,
    xp_per_tier: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Tier {
    tier: usize,
    xp_required: f64,
    free: Any,
    premium: Any,
}

async fn pass(ctx: Ctx, (): ()) -> Result<Json<Pass>, Fail> {
    let pass = &ctx.build.arcade.battle_pass;
    let now = At::now();
    // A build older than its last listed season leaves the pass to Node.
    let season = pass.seasons.iter().find(|season| season.starts_at <= now && now < season.ends_at);
    let season = season.ok_or(Fail::Node)?;
    let scale = scale(&ctx, pass, season).await.clamp(pass.min_scale, pass.max_scale);
    let scaled = |cost: f64| (cost * scale + 0.5).floor();
    let mut required = 0.0;
    let tiers: Vec<Tier> = pass
        .costs
        .iter()
        .zip(&season.rewards)
        .enumerate()
        .map(|(at, (cost, rewards))| {
            required += scaled(*cost);
            let (free, premium) = (rewards.free.clone(), rewards.premium.clone());
            Tier { tier: at + 1, xp_required: required, free, premium }
        })
        .collect();
    let (mut season_xp, mut premium) = (0, false);
    let (mut claimed_free, mut claimed_paid) = (Any::Null, Any::Null);
    if let Some(me) = ctx.member() {
        let sql = r#"select "seasonXp", premium, "claimedFree", "claimedPaid" from user_season_progress
            where "userId" = $1 and "seasonId" = $2"#;
        if let Some(row) = ctx.db.one("userSeasonProgress.own", sql, &[&me.id, &season.id]).await? {
            (season_xp, premium) = (row.try_get(0)?, row.try_get(1)?);
            claimed_free = row.try_get::<_, Option<Any>>(2)?.unwrap_or_default();
            claimed_paid = row.try_get::<_, Option<Any>>(3)?.unwrap_or_default();
        }
    }
    let listed = |claimed: Any| if claimed.is_null() { Any::Array(Vec::new()) } else { claimed };
    let current_tier = tiers.iter().take_while(|tier| f64::from(season_xp) >= tier.xp_required).count();
    let running = Running {
        id: season.id.clone(),
        name: season.name.clone(),
        ends_at: season.ends_at,
        premium_price: season.premium_price,
        xp_per_tier: scaled(pass.costs.first().copied().unwrap_or(0.0)),
    };
    Ok(Json(Pass {
        season: running,
        tiers,
        season_xp,
        current_tier,
        premium,
        claimed_free: listed(claimed_free),
        claimed_paid: listed(claimed_paid),
        signed_in: ctx.member().is_some(),
    }))
}
