//! The battle pass as a member sees it (`lib/battlepass`). With the claim of a tier and the unlock of the premium track.

use http::Method;
use serde::Serialize;

use crate::arcade_lists::{BattlePass, Season};
use crate::cache::Keep;
use crate::coins::{self, Kind, Move};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{At, Json as Any};
use crate::limit::Limit;
use crate::progress;
use crate::reply::{Json, Reply};
use crate::valid;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/battlepass", pass).for_whom(Who::Anybody),
        endpoint(Method::POST, "/api/battlepass/claim", claim),
        endpoint(Method::POST, "/api/battlepass/unlock", unlock).limit(Limit::new("bp-unlock", 10.0, 60_000)),
    ]
}

/// The season that runs, and the scale of its XP. A build older than its last listed season knows none.
async fn running(ctx: &Ctx) -> Result<(&Season, f64), Fail> {
    let pass = &ctx.build.arcade.battle_pass;
    let now = At::now();
    let season = pass.seasons.iter().find(|season| season.starts_at <= now && now < season.ends_at);
    let season = season.ok_or_else(|| Fail::broke("the build knows no season that runs"))?;
    Ok((season, scale(ctx, pass, season).await.clamp(pass.min_scale, pass.max_scale)))
}

struct Claim {
    tier: i64,
    paid: bool,
}

impl Input for Claim {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = valid::object(given.body).map_err(|_| Invalid::Body)?;
        let tier = body.must("tier", valid::integer(1..=100)).map_err(|_| Invalid::Body)?;
        let track = body.must("track", valid::one_of(&["free", "paid"])).map_err(|_| Invalid::Body)?;
        Ok(Claim { tier, paid: track == "paid" })
    }
}

#[derive(Serialize)]
struct Claimed {
    success: bool,
    reward: Any,
}

async fn claim(ctx: Ctx, asked: Claim) -> Result<Reply, Fail> {
    let user = &ctx.me()?.id;
    let (season, scale) = running(&ctx).await?;
    let tier = usize::try_from(asked.tier).map_err(Fail::broke)?;
    let Some(rewards) = season.rewards.get(tier - 1) else { return Ok(Reply::error(404, "Unknown tier")) };
    let reward = if asked.paid { rewards.premium.clone() } else { rewards.free.clone() };
    if reward.is_null() {
        return Ok(Reply::error(400, "No reward on this track"));
    }
    // What the tier asks in all.
    let required: f64 =
        ctx.build.arcade.battle_pass.costs.iter().take(tier).map(|cost| (cost * scale + 0.5).floor()).sum();
    let kind = reward.get("type").and_then(Any::as_str).unwrap_or_default().to_owned();
    let amount = reward.get("amount").and_then(Any::as_f64).unwrap_or(0.0) as i64;

    let tx = ctx.db.begin().await?;
    tx.all("battlepass.serializable", "set transaction isolation level serializable", &[]).await?;
    let row = tx
        .one(
            "userSeasonProgress.claim",
            r#"select "seasonXp", premium, "claimedFree", "claimedPaid" from user_season_progress
               where "userId" = $1 and "seasonId" = $2"#,
            &[user, &season.id],
        )
        .await?;
    let (season_xp, premium, claimed) = match &row {
        Some(row) => {
            let claimed: Option<Any> = row.try_get(if asked.paid { 3 } else { 2 })?;
            (row.try_get::<_, i32>(0)?, row.try_get::<_, bool>(1)?, claimed.unwrap_or_default())
        }
        None => (0, false, Any::Null),
    };
    if f64::from(season_xp) < required {
        return Ok(Reply::error(403, "Tier not yet reached"));
    }
    if asked.paid && !premium {
        return Ok(Reply::error(403, "Premium track locked"));
    }
    let mut claimed = claimed.as_array().map(<[Any]>::to_vec).unwrap_or_default();
    if claimed.iter().any(|known| known.as_f64() == Some(asked.tier as f64)) {
        return Ok(Reply::error(409, "Already claimed"));
    }
    claimed.push(Any::Number(asked.tier as f64));
    let sql = if asked.paid {
        r#"update user_season_progress set "claimedPaid" = $3, "updatedAt" = $4
           where "userId" = $1 and "seasonId" = $2 returning 1"#
    } else {
        r#"update user_season_progress set "claimedFree" = $3, "updatedAt" = $4
           where "userId" = $1 and "seasonId" = $2 returning 1"#
    };
    tx.must("userSeasonProgress.claimed", sql, &[user, &season.id, &Any::Array(claimed), &At::now()]).await?;

    let entity = format!("{}:{}:{}", season.id, if asked.paid { "paid" } else { "free" }, asked.tier);
    let pays = |note| Move::new(Kind::Reward).note(note).about("battlepass", &entity);
    if kind == "coins" && amount != 0 {
        coins::credit(&tx, user, amount, pays("Battle pass reward")).await?;
    } else if kind == "item"
        && let Some(item) = reward.get("itemId").and_then(Any::as_str).and_then(|id| ctx.build.shop.item(id))
    {
        let text = |name: &str| item.get(name).and_then(Any::as_str).unwrap_or_default();
        let (item_id, item_kind) = (text("id"), text("kind"));
        let owned = tx
            .one(
                "userInventory.owned",
                r#"select id from user_inventory where "userId" = $1 and "itemId" = $2"#,
                &[user, &item_id],
            )
            .await?;
        if owned.is_some() {
            let price = item.get("price").and_then(Any::as_f64).unwrap_or(0.0) as i64;
            coins::credit(&tx, user, price, pays("Battle pass reward (duplicate item)")).await?;
        } else {
            tx.all(
                "userInventory.create",
                r#"insert into user_inventory (id, "userId", "itemId", kind)
                   values ($1, $2, $3, $4::text::"ShopItemKind")"#,
                &[&id::cuid(), user, &item_id, &item_kind],
            )
            .await?;
        }
    }
    tx.commit().await?;

    if kind == "xp" && amount != 0 {
        progress::award_xp(&ctx.app, user, amount).await;
    }
    Reply::json(&Claimed { success: true, reward })
}

#[derive(Serialize)]
struct Unlocked {
    success: bool,
}

async fn unlock(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let user = &ctx.me()?.id;
    let (season, _) = running(&ctx).await?;
    let now = At::now();
    let tx = ctx.db.begin().await?;
    tx.all(
        "userSeasonProgress.ensure",
        r#"insert into user_season_progress (id, "userId", "seasonId", "updatedAt") values ($1, $2, $3, $4)
           on conflict ("userId", "seasonId") do nothing"#,
        &[&id::cuid(), user, &season.id, &now],
    )
    .await?;
    let flipped = tx
        .all(
            "userSeasonProgress.unlock",
            r#"update user_season_progress set premium = true, "updatedAt" = $3
               where "userId" = $1 and "seasonId" = $2 and not premium returning 1"#,
            &[user, &season.id, &now],
        )
        .await?;
    if flipped.is_empty() {
        return Ok(Reply::error(409, "Already unlocked"));
    }
    let key = format!("battlepass:{user}:{}", season.id);
    let opts = Move::new(Kind::Purchase).note("Premium pass").about("battlepass", &season.id).key(&key);
    match coins::debit(&tx, user, season.premium_price, opts).await {
        Ok(_) => {}
        Err(coins::Error::Insufficient { .. }) => return Ok(Reply::error(400, "Not enough coins")),
        Err(error) => return Err(error.into()),
    }
    tx.commit().await?;
    Reply::json(&Unlocked { success: true })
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
