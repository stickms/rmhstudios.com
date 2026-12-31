//! Savings goals (`lib/economy/savings-goal.server.ts`): a view over the balance a member has. No goal holds a coin.

use http::{Method, StatusCode, header};
use serde::{Deserialize, Serialize};

use crate::cache::Keep;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, DAY, Json};
use crate::limit::{READ, WRITE};
use crate::reply::Reply;
use crate::valid;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/economy/savings-goals", goals).limit(READ),
        endpoint(Method::POST, "/api/economy/savings-goals", create).limit(WRITE),
        endpoint(Method::DELETE, "/api/economy/savings-goals/$id", delete).limit(WRITE),
    ]
}

const MOST: i64 = 5;
const LOOKBACK: i32 = 28;

/// `netRate`: the mean net of a day, recent days counting most.
fn rate(history: &[(i64, f64)], today: i64) -> f64 {
    let decay = 0.5f64.powf(1.0 / 7.0);
    let (mut sum, mut weights) = (0.0, 0.0);
    for age in 1..=LOOKBACK {
        let weight = decay.powf(f64::from(age - 1));
        let day = today - i64::from(age);
        sum += weight * history.iter().rev().find(|(known, _)| *known == day).map_or(0.0, |(_, net)| *net);
        weights += weight;
    }
    sum / weights
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "kebab-case", rename_all_fields = "camelCase")]
enum Projection {
    Reached,
    OnTrack { per_day: f64, days_left: f64, eta_day: f64 },
    Stalled { per_day: f64 },
}

fn project(balance: f64, target: f64, history: &[(i64, f64)], today: i64) -> Projection {
    if balance >= target {
        return Projection::Reached;
    }
    let per_day = rate(history, today);
    if per_day < 1.0 {
        return Projection::Stalled { per_day };
    }
    let days_left = ((target - balance) / per_day - 1e-9).ceil();
    Projection::OnTrack { per_day, days_left, eta_day: today as f64 + days_left }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Goal {
    id: String,
    kind: String,
    item_id: Option<String>,
    title: String,
    target_coins: i32,
    progress: f64,
    projection: Projection,
    eta_date: Option<String>,
}

#[derive(Serialize)]
struct Goals {
    balance: i64,
    goals: Vec<Goal>,
    max: i64,
}

#[derive(Serialize, Deserialize)]
struct History(Vec<(i64, f64)>);

async fn goals(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let user = ctx.me()?.id.clone();
    let now = At::now();
    let today = now.0.div_euclid(DAY);
    // What was earned less what was spent, by the day, kept for five minutes.
    let load = async || {
        let sql = r#"select floor(extract(epoch from "createdAt") / 86400)::int,
                (coalesce(sum(case when "recipientId" = $1 then amount else 0 end), 0)
                 - coalesce(sum(case when "senderId" = $1 then amount else 0 end), 0))::float8
            from coin_transaction where ("recipientId" = $1 or "senderId" = $1) and "createdAt" >= $2 group by 1"#;
        let since = At((today - 29) * DAY);
        let rows = ctx.db.all("coinTransaction.net", sql, &[&user, &since]).await?;
        let day = |row: &tokio_postgres::Row| Ok((i64::from(row.try_get::<_, i32>(0)?), row.try_get(1)?));
        Ok(History(rows.iter().map(day).collect::<Result<Vec<_>, Fail>>()?))
    };
    let goals = r#"select id, kind, "itemId", title, "targetCoins", "reachedAt" from savings_goal
        where "userId" = $1 order by "createdAt", id limit 5"#;
    let coins = r#"select coins from user_profile where "userId" = $1"#;
    let key = format!("savings:net:{user}");
    let args: [&dyn crate::db::Arg; 1] = [&user];
    let (rows, profile, history) = tokio::try_join!(
        ctx.db.all("savingsGoal.list", goals, &args),
        ctx.db.one("userProfile.coins", coins, &args),
        ctx.cache.get(&key, Keep::ms(5 * 60_000).here(), load),
    )?;
    let balance: i64 = profile.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
    let mut views = Vec::new();
    let mut reached = Vec::new();
    for row in &rows {
        let id: String = row.try_get(0)?;
        let target: i32 = row.try_get(4)?;
        let (have, want) = (balance as f64, f64::from(target));
        let projection = project(have, want, &history.0, today);
        let eta_date = match projection {
            Projection::OnTrack { eta_day, .. } => {
                // Past the end of JavaScript's calendar, where Node fails.
                if eta_day > 1e8 {
                    return Err(Fail::broke("a goal past the calendar"));
                }
                Some(js::head(&At(eta_day as i64 * DAY).to_string(), 10).to_owned())
            }
            _ => None,
        };
        if row.try_get::<_, Option<At>>(5)?.is_none() && balance >= i64::from(target) {
            reached.push(id.clone());
        }
        views.push(Goal {
            id,
            kind: row.try_get(1)?,
            item_id: row.try_get(2)?,
            title: row.try_get(3)?,
            target_coins: target,
            progress: if target <= 0 { 1.0 } else { (have / want).clamp(0.0, 1.0) },
            projection,
            eta_date,
        });
    }
    // The first time a goal is seen reached. It does not stop the answer.
    if !reached.is_empty() {
        let sql = r#"update savings_goal set "reachedAt" = $3 where id = any($1) and "userId" = $2"#;
        let _ = ctx.db.all("savingsGoal.reached", sql, &[&reached, &user, &now]).await;
    }
    let reply = Reply::json(&Goals { balance, goals: views, max: MOST })?;
    Ok(reply.header(header::CACHE_CONTROL, "private, no-store"))
}

/// `createSavingsGoalSchema`.
enum New {
    Item { market: bool, item: String },
    Custom { title: String, target: i32 },
}

impl Input for New {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let kind = fields.must("kind", valid::one_of(&["shop_item", "market_cosmetic", "custom"]))?;
        if kind == "custom" {
            let title = fields.must("title", valid::trimmed(1..=80))?.to_owned();
            let target = fields.must("targetCoins", valid::integer(1..=1_000_000))? as i32;
            return Ok(New::Custom { title, target });
        }
        let item = fields.must("itemId", valid::text(1..=64))?.to_owned();
        Ok(New::Item { market: kind == "market_cosmetic", item })
    }
}

async fn create(ctx: Ctx, new: New) -> Result<Reply, Fail> {
    let user = ctx.me()?.id.clone();
    let count = r#"select count(*) from savings_goal where "userId" = $1"#;
    let count = ctx.db.one("savingsGoal.count", count, &[&user]).await?;
    if count.map(|row| row.try_get::<_, i64>(0)).transpose()?.unwrap_or(0) >= MOST {
        return Ok(Reply::error(400, "TOO_MANY"));
    }
    let (kind, item, title, target) = match new {
        New::Custom { title, target } => ("custom", None, title, target),
        New::Item { market, item } => {
            let shop = &ctx.build.shop;
            let Some(found) = shop.item(&item) else { return Ok(Reply::error(400, "UNKNOWN_ITEM")) };
            let id = shop.text(&item, "id").unwrap_or(&item).to_owned();
            let title = js::head(shop.text(&item, "name").unwrap_or_default(), 80).to_owned();
            let price = |price: f64| i32::try_from(price as i64).map_err(|_| Fail::broke("a price past an int"));
            if !market {
                // The catalogue's price, never the client's.
                let target = price(found.get("price").and_then(Json::as_f64).unwrap_or(0.0))?;
                ("shop_item", Some(id), title, target)
            } else {
                // `isTradable`.
                let gated = found
                    .get("requiresTier")
                    .is_some_and(|tier| !matches!(tier, Json::Null | Json::Bool(false)) && tier.as_str() != Some(""));
                let kind = shop.text(&item, "kind").unwrap_or_default();
                if gated || !matches!(kind, "NAME_COLOR" | "AVATAR_FRAME" | "BADGE" | "POST_FLAIR") {
                    return Ok(Reply::error(400, "NOT_TRADABLE"));
                }
                let sql = r#"select "priceCoins" from listing
                    where kind = 'COSMETIC' and "itemId" = $1 and status = 'ACTIVE' order by "priceCoins" limit 1"#;
                let Some(row) = ctx.db.one("listing.lowest", sql, &[&id]).await? else {
                    return Ok(Reply::error(400, "NO_LISTING"));
                };
                ("market_cosmetic", Some(id), title, row.try_get(0)?)
            }
        }
    };
    let goal = id::cuid();
    let sql = r#"insert into savings_goal (id, "userId", kind, "itemId", title, "targetCoins")
        values ($1, $2, $3, $4, $5, $6)"#;
    ctx.db.all("savingsGoal.create", sql, &[&goal, &user, &kind, &item, &title, &target]).await?;
    #[derive(Serialize)]
    struct Made {
        id: String,
    }
    Ok(Reply::json(&Made { id: goal })?.status(StatusCode::CREATED))
}

async fn delete(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"delete from savings_goal where id = $1 and "userId" = $2 returning 1"#;
    let gone = ctx.db.all("savingsGoal.delete", sql, &[&ctx.param("id"), &ctx.me()?.id]).await?;
    if gone.is_empty() {
        return Ok(Reply::error(404, "NOT_FOUND"));
    }
    #[derive(Serialize)]
    struct Done {
        ok: bool,
    }
    Reply::json(&Done { ok: true })
}
