//! `lib/wishlist/price-alerts.server.ts` and `decideAlert` of `price-alerts.ts`.

use std::collections::{HashMap, HashSet};

use site_api::fail::Fail;
use site_api::featured::featured as daily_featured;
use site_api::js::Json;
use site_api::notify::{self, Notice, Param, Preview, Type};

use crate::Ctx;

const PAGE: i64 = 500;
const MAX_PAGES: usize = 40;

pub async fn alerts(ctx: &Ctx) -> Result<(), Fail> {
    let app = ctx.app().await?;
    let shop = &app.build.shop;
    let (year, month, day) = ctx.now.date();
    let date = format!("{year:04}-{month:02}-{day:02}");
    let featured: HashSet<String> = daily_featured(&shop.items, &date).into_iter().collect();

    let mut cursor = String::new();
    for _ in 0..MAX_PAGES {
        let entries = ctx
            .db
            .all(
                "jobs.wishlist.page",
                r#"select id, "userId", "entityType", "entityId", "targetPrice", "lastSeenPrice", "lastAlertKey"
                   from wishlist_entry where "entityType" in ('shop_item', 'market_cosmetic') and id > $1
                   order by id limit $2"#,
                &[&cursor, &PAGE],
            )
            .await?;
        let Some(last) = entries.last() else { break };
        cursor = last.try_get(0)?;

        let mut users = Vec::new();
        let mut items = Vec::new();
        let mut market = Vec::new();
        for row in &entries {
            users.push(row.try_get::<_, String>(1)?);
            let item: String = row.try_get(3)?;
            if row.try_get::<_, String>(2)? == "market_cosmetic" {
                market.push(item.clone());
            }
            items.push(item);
        }
        let lowest: HashMap<String, i32> = ctx
            .db
            .all(
                "jobs.wishlist.market",
                r#"select "itemId", min("priceCoins") from listing
                   where kind = 'COSMETIC' and "itemId" = any($1) and status = 'ACTIVE' group by "itemId""#,
                &[&market],
            )
            .await?
            .iter()
            .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
            .collect::<Result<_, Fail>>()?;
        let owned: HashSet<(String, String)> = ctx
            .db
            .all(
                "jobs.wishlist.owned",
                r#"select "userId", "itemId" from user_inventory where "userId" = any($1) and "itemId" = any($2)"#,
                &[&users, &items],
            )
            .await?
            .iter()
            .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
            .collect::<Result<_, Fail>>()?;

        for row in &entries {
            let id: String = row.try_get(0)?;
            let user: String = row.try_get(1)?;
            let kind: String = row.try_get(2)?;
            let item: String = row.try_get(3)?;
            let target: Option<i32> = row.try_get(4)?;
            let seen: Option<i32> = row.try_get(5)?;
            let last_key: Option<String> = row.try_get(6)?;
            let is_shop = kind == "shop_item";
            let price: Option<i32> = if is_shop {
                shop.item(&item).and_then(|one| one.get("price")).and_then(Json::as_f64).map(|price| price as i32)
            } else {
                lowest.get(&item).copied()
            };
            let decision = (!owned.contains(&(user.clone(), item.clone())))
                .then(|| decide(price, seen, target, is_shop && featured.contains(&item), &date, last_key.as_deref()))
                .flatten();

            let Some((reason, key)) = decision else {
                if price.is_some() && price != seen {
                    ctx.db
                        .all(
                            "jobs.wishlist.price",
                            r#"update wishlist_entry set "lastSeenPrice" = $2 where id = $1"#,
                            &[&id, &price],
                        )
                        .await?;
                }
                continue;
            };
            // The claim: of two runs at once one gets the row, and only it says so.
            let claim = ctx
                .db
                .all(
                    "jobs.wishlist.claim",
                    r#"update wishlist_entry set "lastAlertKey" = $2, "lastAlertAt" = $3,
                         "lastSeenPrice" = coalesce($4, "lastSeenPrice")
                       where id = $1 and "lastAlertKey" is distinct from $2 returning 1"#,
                    &[&id, &key, &ctx.now, &price],
                )
                .await?;
            if claim.is_empty() {
                continue;
            }
            let name = shop.text(&item, "name").unwrap_or(&item);
            let mut params: Vec<(&str, Param)> = vec![("item", name.into())];
            if reason != Reason::DailyShop {
                params.push(("price", price.map_or_else(|| Param::from(""), |p| Param::Number(f64::from(p)))));
            }
            let (words, link) = match reason {
                Reason::PriceDrop => ("wishlist-price-drop", None),
                Reason::TargetMet => ("wishlist-target-met", None),
                Reason::DailyShop => ("wishlist-daily-shop", Some("/store?tab=daily")),
            };
            let link = link.unwrap_or(if is_shop { "/store?tab=shop" } else { "/store?tab=market" });
            notify::create(
                app,
                &Notice {
                    entity: Some((&kind, &item)),
                    preview: Preview::key(words, params),
                    link: Some(link),
                    ..Notice::new(&user, Type::System)
                },
            )
            .await;
        }
        if (entries.len() as i64) < PAGE {
            break;
        }
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq)]
enum Reason {
    PriceDrop,
    TargetMet,
    DailyShop,
}

/// The first reason that holds and was not the last one told.
fn decide(
    price: Option<i32>,
    seen: Option<i32>,
    target: Option<i32>,
    in_daily: bool,
    date: &str,
    last: Option<&str>,
) -> Option<(Reason, String)> {
    let drop = price.filter(|p| seen.is_some_and(|seen| *p < seen)).map(|p| (Reason::PriceDrop, format!("drop:{p}")));
    let met =
        price.filter(|p| target.is_some_and(|target| *p <= target)).map(|p| (Reason::TargetMet, format!("target:{p}")));
    let daily = in_daily.then(|| (Reason::DailyShop, format!("daily:{date}")));
    [drop, met, daily].into_iter().flatten().find(|(_, key)| Some(key.as_str()) != last)
}
