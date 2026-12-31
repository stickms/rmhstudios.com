//! The earnings of a member who makes things (`lib/creator`). Only ever their own.

use std::collections::HashMap;

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use crate::App;
use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, endpoint};
use crate::fail::Fail;
use crate::js::{At, Json as Any};
use crate::reply::Json;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/creator/studio-overview", studio),
        endpoint(Method::GET, "/api/creator/redeem", redemptions),
    ]
}

/// What counts as earned, of the rows of `coin_transaction`: tips and memberships, and sales. Coins that were won or
/// given by the site do not.
const GIVEN: &str = "amount > 0 and type in ('TIP', 'MEMBERSHIP')";
const SOLD: &str = r#"amount > 0 and type = 'PURCHASE' and "entityType" in ('storefront', 'rmhark', 'build')"#;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Earnings {
    lifetime_earned: f64,
    redeemed: f64,
    redeemable: f64,
    spendable: f64,
}

/// `getCreatorEarnings`.
async fn earnings(app: &App, id: &str) -> Result<Earnings, Fail> {
    let sql = format!(
        r#"select (select coalesce(sum(amount), 0)::float8 from coin_transaction where "recipientId" = $1 and {GIVEN}),
            (select coalesce(sum(amount), 0)::float8 from coin_transaction where "recipientId" = $1 and {SOLD}),
            (select coalesce(sum("amountCoins"), 0)::float8 from redemption_request
                where "userId" = $1 and status <> 'REJECTED'),
            coalesce((select coins from user_profile where "userId" = $1), 0)::float8"#
    );
    let row = app.db.one("coinTransaction.earnings", &sql, &[&id]).await?;
    let row = row.ok_or_else(|| Fail::broke("nothing was added up"))?;
    let lifetime_earned = row.try_get::<_, f64>(0)? + row.try_get::<_, f64>(1)?;
    let redeemed: f64 = row.try_get(2)?;
    let redeemable = (lifetime_earned - redeemed).max(0.0);
    Ok(Earnings { lifetime_earned, redeemed, redeemable, spendable: row.try_get(3)? })
}

#[derive(Serialize)]
struct Studio {
    overview: Overview,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Overview {
    earnings: Earnings,
    by_source: Sources,
    monthly: Vec<Month>,
    supporter_count: i64,
    tiers: Vec<Tier>,
    recent_tips: Vec<Tip>,
}

#[derive(Clone, Copy, Default, Serialize)]
struct Sources {
    tips: f64,
    memberships: f64,
    sales: f64,
}

#[derive(Serialize)]
struct Month {
    month: String,
    #[serde(flatten)]
    by: Sources,
    total: f64,
}

/// What supporters pay for, and what they get.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Tier {
    pub(super) id: String,
    name: String,
    price_coins: i32,
    perks: Vec<&'static str>,
    pub(super) sort_order: i32,
    pub(super) active: bool,
}

/// The perks of a stored or a given list that there are, each once.
pub(super) fn perks<'a>(given: impl Iterator<Item = &'a str>) -> Vec<&'static str> {
    let mut perks: Vec<&'static str> = Vec::new();
    for perk in given {
        perks.extend(PERKS.iter().find(|known| **known == perk && !perks.contains(*known)));
    }
    perks
}

impl Tier {
    /// What `TIER_COLUMNS` selects.
    pub(super) fn read(row: &Row) -> Result<Tier, Fail> {
        let stored: Any = row.try_get(3)?;
        Ok(Tier {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
            price_coins: row.try_get(2)?,
            perks: perks(stored.as_array().unwrap_or_default().iter().filter_map(Any::as_str)),
            sort_order: row.try_get(4)?,
            active: row.try_get(5)?,
        })
    }
}

pub(super) const TIER_COLUMNS: &str = r#"id, name, "priceCoins", perks, "sortOrder", active"#;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Tip {
    id: String,
    amount: f64,
    note: Option<String>,
    created_at: At,
    sender: Option<Sender>,
}

#[derive(Serialize)]
struct Sender {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

/// `PERK_KEYS`.
const PERKS: [&str; 4] = ["badge", "posts", "chat", "early_builds"];
const MONTHS: i64 = 6;

/// `2026-12`, when month 0 is the first of year 0.
fn month(at: i64) -> String {
    format!("{:04}-{:02}", at.div_euclid(12), at.rem_euclid(12) + 1)
}

async fn studio(ctx: Ctx, (): ()) -> Result<Json<Studio>, Fail> {
    Ok(Json(Studio { overview: overview(&ctx).await? }))
}

/// `getStudioOverview`, of the reader.
pub(super) async fn overview(ctx: &Ctx) -> Result<Overview, Fail> {
    let me = &ctx.me()?.id;
    let now = At::now();
    let (year, this_month, _) = now.date();
    let first = year * 12 + this_month - 1 - (MONTHS - 1);
    let since = At::parse(&format!("{}-01", month(first))).ok_or_else(|| Fail::broke("no such month"))?;
    let by_month = format!(
        r#"select date_trunc('month', "createdAt"), type::text, sum(amount)::float8 from coin_transaction
            where "recipientId" = $1 and "createdAt" >= $2 and ({GIVEN} or {SOLD}) group by 1, 2"#
    );
    let supporters = r#"select count(*) from creator_membership where "creatorId" = $1 and "expiresAt" > $2"#;
    let tiers = format!(
        r#"select {TIER_COLUMNS} from creator_tier where "creatorId" = $1 and active
        order by "sortOrder" asc"#
    );
    let tips = r#"select t.id, t.amount::float8, t.note, t."createdAt", u.id, u.name, u.handle, u.image from (
            select * from coin_transaction where "recipientId" = $1 and type = 'TIP' and amount > 0
            order by "createdAt" desc, id asc limit 8) t
        left join "user" u on u.id = t."senderId" order by t."createdAt" desc, t.id asc"#;
    let mine: [&dyn Arg; 1] = [me];
    let of_months: [&dyn Arg; 2] = [me, &since];
    let of_now: [&dyn Arg; 2] = [me, &now];
    let (earnings, sums, supporters, tiers, tips) = tokio::try_join!(
        earnings(ctx, me),
        ctx.db.all("coinTransaction.byMonth", &by_month, &of_months),
        ctx.db.one("creatorMembership.count", supporters, &of_now),
        ctx.db.all("creatorTier.active", &tiers, &mine),
        ctx.db.all("coinTransaction.lastTips", tips, &mine),
    )?;

    let mut by_source = Sources::default();
    let mut months: HashMap<i64, Sources> = HashMap::new();
    for row in &sums {
        let (year, month, _) = row.try_get::<_, At>(0)?.date();
        let (kind, amount): (&str, f64) = (row.try_get(1)?, row.try_get(2)?);
        for sources in [&mut by_source, months.entry(year * 12 + month - 1).or_default()] {
            *match kind {
                "TIP" => &mut sources.tips,
                "MEMBERSHIP" => &mut sources.memberships,
                _ => &mut sources.sales,
            } += amount;
        }
    }
    let monthly = (first..first + MONTHS).map(|at| {
        let by = months.get(&at).copied().unwrap_or_default();
        Month { month: month(at), by, total: by.tips + by.memberships + by.sales }
    });
    let tip = |row: &Row| {
        let sender = match row.try_get(4)? {
            Some(id) => Some(Sender { id, name: row.try_get(5)?, handle: row.try_get(6)?, image: row.try_get(7)? }),
            None => None,
        };
        Ok(Tip {
            id: row.try_get(0)?,
            amount: row.try_get(1)?,
            note: row.try_get(2)?,
            created_at: row.try_get(3)?,
            sender,
        })
    };
    Ok(Overview {
        earnings,
        by_source,
        monthly: monthly.collect(),
        supporter_count: supporters.map_or(Ok(0), |row| row.try_get(0))?,
        tiers: tiers.iter().map(Tier::read).collect::<Result<_, Fail>>()?,
        recent_tips: tips.iter().map(tip).collect::<Result<_, Fail>>()?,
    })
}

#[derive(Serialize)]
struct Redemptions {
    earnings: Earnings,
    requests: Vec<Redemption>,
}

/// A row of `redemption_request`, whole.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Redemption {
    id: String,
    user_id: String,
    kind: String,
    amount_coins: i32,
    tier_granted: Option<String>,
    months_granted: Option<i32>,
    fiat_value_cents: Option<i32>,
    note: Option<String>,
    status: String,
    reviewed_by_id: Option<String>,
    review_note: Option<String>,
    external_ref: Option<String>,
    created_at: At,
    reviewed_at: Option<At>,
    fulfilled_at: Option<At>,
}

async fn redemptions(ctx: Ctx, (): ()) -> Result<Json<Redemptions>, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select id, "userId", kind::text, "amountCoins", "tierGranted", "monthsGranted", "fiatValueCents", note,
            status::text, "reviewedById", "reviewNote", "externalRef", "createdAt", "reviewedAt", "fulfilledAt"
        from redemption_request where "userId" = $1 order by "createdAt" desc, id asc limit 30"#;
    let args: [&dyn Arg; 1] = [me];
    let (earnings, rows) = tokio::try_join!(earnings(&ctx, me), ctx.db.all("redemptionRequest.ofMember", sql, &args))?;
    let request = |row: &Row| {
        Ok(Redemption {
            id: row.try_get(0)?,
            user_id: row.try_get(1)?,
            kind: row.try_get(2)?,
            amount_coins: row.try_get(3)?,
            tier_granted: row.try_get(4)?,
            months_granted: row.try_get(5)?,
            fiat_value_cents: row.try_get(6)?,
            note: row.try_get(7)?,
            status: row.try_get(8)?,
            reviewed_by_id: row.try_get(9)?,
            review_note: row.try_get(10)?,
            external_ref: row.try_get(11)?,
            created_at: row.try_get(12)?,
            reviewed_at: row.try_get(13)?,
            fulfilled_at: row.try_get(14)?,
        })
    };
    Ok(Json(Redemptions { earnings, requests: rows.iter().map(request).collect::<Result<_, Fail>>()? }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_months_back_is_last_year() {
        let january = 2027 * 12;
        assert_eq!([month(january), month(january - 1), month(january - 5)], ["2027-01", "2026-12", "2026-08"]);
    }
}
