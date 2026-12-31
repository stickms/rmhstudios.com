//! Coins and what they buy (`lib/shop`, `lib/wishlist`, `lib/api/routes/coins.server.ts`, `lib/listings`' membership tab,
//! `lib/discovery/api/tips.leaderboard.server.ts`).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use http::{Method, header};
use serde::Serialize;

use crate::App;
use crate::catalog::pick;
use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Query, Who, endpoint};
use crate::entitle::Tier;
use crate::fail::Fail;
use crate::js::{At, Big, DAY, Json as Any};
use crate::limit::READ;
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/coins", coins),
        endpoint(Method::GET, "/api/store/membership", membership).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/shop", shop).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/shop/daily", daily).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/shop/loadouts", loadouts).limit(READ),
        endpoint(Method::GET, "/api/wishlist", wishlist),
        endpoint(Method::GET, "/api/tips/leaderboard", tips).for_whom(Who::Unasked),
    ]
}

/// A member's own answer that not even their browser keeps.
fn own<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

async fn balance(app: &App, id: &str) -> Result<Option<Big>, Fail> {
    let row = app.db.one("userProfile.coins", r#"select coins from user_profile where "userId" = $1"#, &[&id]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?)
}

/// `Number(profile?.coins ?? 0)`.
fn number(coins: Option<Big>) -> f64 {
    coins.map_or(0.0, |coins| coins.0 as f64)
}

/// What a member has, and whether they wear it.
async fn inventory(app: &App, id: &str) -> Result<HashMap<String, bool>, Fail> {
    let sql = r#"select "itemId", equipped from user_inventory where "userId" = $1"#;
    let rows = app.db.all("userInventory.ofMember", sql, &[&id]).await?;
    rows.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).collect()
}

#[derive(Serialize)]
struct Coins {
    coins: Big,
}

async fn coins(ctx: Ctx, (): ()) -> Result<Json<Coins>, Fail> {
    // Who has no profile yet begins with ten.
    Ok(Json(Coins { coins: balance(&ctx, &ctx.me()?.id).await?.unwrap_or(Big(10)) }))
}

#[derive(Serialize)]
struct Membership {
    tier: Option<Tier>,
}

async fn membership(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    own(&Membership { tier: ctx.known.as_ref().map(|known| known.tier) })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Shop {
    coins: f64,
    items: Vec<Any>,
    signed_in: bool,
}

async fn shop(ctx: Ctx, (): ()) -> Result<Json<Shop>, Fail> {
    let (coins, owned) = match ctx.member() {
        Some(me) => tokio::try_join!(balance(&ctx, &me.id), inventory(&ctx, &me.id))?,
        None => (None, HashMap::new()),
    };
    let items = ctx.build.shop.items.iter().map(|item| {
        let worn = item.get("id").and_then(Any::as_str).and_then(|id| owned.get(id));
        let mut fields = item.as_object().unwrap_or_default().to_vec();
        fields.push(("owned".to_owned(), Any::Bool(worn.is_some())));
        fields.push(("equipped".to_owned(), Any::Bool(worn == Some(&true))));
        Any::Object(fields)
    });
    Ok(Json(Shop { coins: number(coins), items: items.collect(), signed_in: ctx.member().is_some() }))
}

/// `DAILY_FEATURED_COUNT`, `MAX_PER_KIND`, `BUNDLE_SIZE` and `BUNDLE_DISCOUNT_PCT` (`lib/shop/daily-shop.ts`).
const FEATURED: usize = 8;
const FEATURED_PER_KIND: usize = 2;
const BUNDLE: Bundle = Bundle { size: 3, discount_pct: 20 };

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Daily {
    date_key: String,
    rotates_at: At,
    items: Vec<Any>,
    coins: f64,
    signed_in: bool,
    bundle: Bundle,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bundle {
    size: u32,
    discount_pct: u32,
}

async fn daily(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let now = At::now();
    let day = now.to_string()[..10].to_owned();
    let ids = featured(&ctx.build.shop.items, &day);
    let (coins, owned) = match ctx.member() {
        Some(me) => {
            let sql = r#"select "itemId" from user_inventory where "userId" = $1 and "itemId" = any($2)"#;
            let owned = async {
                let rows = ctx.db.all("userInventory.featured", sql, &[&me.id, &ids]).await?;
                rows.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<HashSet<String>, Fail>>()
            };
            tokio::try_join!(balance(&ctx, &me.id), owned)?
        }
        None => (None, HashSet::new()),
    };
    let items = ids.iter().filter_map(|id| {
        let item = ctx.build.shop.item(id)?;
        let mut fields = pick(item, &["id", "kind", "name", "description", "price", "rarity", "data"]);
        fields.push(("owned".to_owned(), Any::Bool(owned.contains(id))));
        Some(Any::Object(fields))
    });
    own(&Daily {
        date_key: day,
        rotates_at: At((now.0.div_euclid(DAY) + 1) * DAY),
        items: items.collect(),
        coins: number(coins),
        signed_in: ctx.member().is_some(),
        bundle: BUNDLE,
    })
}

/// `dailyFeaturedIds`: the same shuffle of the same list for everybody all day.
pub fn featured(shop: &[Any], day: &str) -> Vec<String> {
    let text = |item: &'_ Any, field: &str| item.get(field).and_then(Any::as_str).unwrap_or_default().to_owned();
    let mut pool: Vec<(String, String)> = shop
        .iter()
        .filter(|item| {
            item.get("requiresTier").is_none()
                && item.get("price").and_then(Any::as_f64).is_some_and(|price| price > 0.0)
        })
        .map(|item| (text(item, "id"), text(item, "kind")))
        .collect();
    pool.sort();
    let seed = format!("rmh-daily-shop:{day}");
    let mut state = seed.bytes().fold(0x811c_9dc5_u32, |hash, b| (hash ^ u32::from(b)).wrapping_mul(0x0100_0193));
    // `mulberry32` (`lib/core/rng.ts`).
    let mut random = || {
        state = state.wrapping_add(0x6d2b_79f5);
        let mut t = (state ^ (state >> 15)).wrapping_mul(1 | state);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    };
    for at in (1..pool.len()).rev() {
        pool.swap(at, (random() * (at + 1) as f64) as usize);
    }
    let mut picked: Vec<&(String, String)> = Vec::new();
    for one in &pool {
        if picked.len() < FEATURED && picked.iter().filter(|(_, kind)| *kind == one.1).count() < FEATURED_PER_KIND {
            picked.push(one);
        }
    }
    // Too few kinds to fill it so.
    for one in &pool {
        if picked.len() < FEATURED && !picked.contains(&one) {
            picked.push(one);
        }
    }
    picked.into_iter().map(|(id, _)| id.clone()).collect()
}

/// `LOADOUT_MAX_PRESETS`.
const MOST_LOADOUTS: i64 = 10;

#[derive(Serialize)]
struct Loadouts {
    loadouts: Vec<Loadout>,
}

#[derive(Serialize)]
struct Loadout {
    id: String,
    name: String,
    active: bool,
    items: Vec<LoadoutItem>,
}

#[derive(Serialize)]
struct LoadoutItem {
    id: String,
    name: String,
    kind: String,
    owned: bool,
}

async fn loadouts(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select id, name, "itemIds" from loadout_preset where "userId" = $1
        order by "createdAt" asc, id asc limit $2"#;
    let args: [&dyn Arg; 2] = [me, &MOST_LOADOUTS];
    let (presets, owned) = tokio::try_join!(ctx.db.all("loadoutPreset.ofMember", sql, &args), inventory(&ctx, me))?;
    let worn = owned.values().filter(|worn| **worn).count();
    let loadouts = presets
        .iter()
        .map(|row| {
            let ids = row.try_get::<_, Option<Vec<String>>>(2)?.unwrap_or_default();
            let mine: Vec<bool> = ids.iter().filter_map(|id| owned.get(id).copied()).collect();
            let item = |id: String| LoadoutItem {
                name: ctx.build.shop.text(&id, "name").unwrap_or(&id).to_owned(),
                kind: ctx.build.shop.text(&id, "kind").unwrap_or("UNKNOWN").to_owned(),
                owned: owned.contains_key(&id),
                id,
            };
            Ok(Loadout {
                id: row.try_get(0)?,
                name: row.try_get(1)?,
                active: !mine.is_empty() && mine.len() == worn && mine.iter().all(|worn| *worn),
                items: ids.into_iter().map(item).collect(),
            })
        })
        .collect::<Result<_, Fail>>()?;
    own(&Loadouts { loadouts })
}

#[derive(Serialize)]
struct Wishes {
    items: Vec<Wish>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Wish {
    id: String,
    entity_type: String,
    entity_id: String,
    target_price: Option<i32>,
    created_at: At,
    title: String,
    href: Option<String>,
}

async fn wishlist(ctx: Ctx, (): ()) -> Result<Json<Wishes>, Fail> {
    let sql = r#"select id, "entityType", "entityId", "targetPrice", "createdAt" from wishlist_entry
        where "userId" = $1 order by "createdAt" desc"#;
    let rows = ctx.db.all("wishlistEntry.ofMember", sql, &[&ctx.me()?.id]).await?;
    let mut items = rows
        .iter()
        .map(|row| {
            Ok(Wish {
                id: row.try_get(0)?,
                entity_type: row.try_get(1)?,
                entity_id: row.try_get(2)?,
                target_price: row.try_get(3)?,
                created_at: row.try_get(4)?,
                title: String::new(),
                href: None,
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    let creators: Vec<String> =
        items.iter().filter(|wish| wish.entity_type == "creator_builds").map(|wish| wish.entity_id.clone()).collect();
    let creators = people::fresh(&ctx, &creators).await?;
    for wish in &mut items {
        let id = &wish.entity_id;
        let sold = || ctx.build.shop.text(id, "name").unwrap_or(id).to_owned();
        (wish.title, wish.href) = match wish.entity_type.as_str() {
            "creator_builds" => {
                let name =
                    creators.get(id).map(|one| one.name.as_deref().or(one.handle.as_deref()).unwrap_or("Creator"));
                let title = name
                    .filter(|name| !name.is_empty())
                    .map_or_else(|| "Creator builds".to_owned(), |name| format!("Builds by {name}"));
                (title, Some(format!("/u/{id}")))
            }
            "shop_item" => (sold(), Some("/store?tab=shop".to_owned())),
            "market_cosmetic" => (sold(), Some("/store?tab=market".to_owned())),
            _ => (id.clone(), None),
        };
    }
    Ok(Json(Wishes { items }))
}

#[derive(Serialize)]
struct Tips {
    range: &'static str,
    leaders: Vec<Leader>,
}

#[derive(Serialize)]
struct Leader {
    user: Arc<Person>,
    total: Big,
}

async fn tips(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let range = if query.first("range") == Some("all") { "all" } else { "week" };
    match leaders(&ctx, range).await {
        Ok(leaders) => Ok(Reply::json(&Tips { range, leaders })?.header(header::CACHE_CONTROL, "public, max-age=120")),
        Err(error) => {
            eprintln!("[api] tips: {error:?}");
            Reply::json(&Tips { range: "week", leaders: Vec::new() })
        }
    }
}

async fn leaders(app: &App, range: &str) -> Result<Vec<Leader>, Fail> {
    let hidden = visible::hidden_from_boards(app).await?;
    // A tip that nobody got is a fee. The inner statement is Node's, so that equal totals come in one order.
    let mut sql = Sql::new(
        r#"select id, total::bigint from (select "recipientId" as id, sum(amount) as total from coin_transaction
            where type = 'TIP' and amount > 0 and "recipientId" is not null"#,
    );
    if !hidden.is_empty() {
        let hidden = sql.arg(hidden.to_vec());
        sql.push(&format!(r#" and "recipientId" <> all({hidden})"#));
    }
    if range == "week" {
        let since = sql.arg(At::now().plus(-7 * DAY));
        sql.push(&format!(r#" and "createdAt" >= {since}"#));
    }
    sql.push(r#" group by "recipientId" order by sum(amount) desc limit 20) t"#);
    let rows = sql.all(&app.db, "coinTransaction.tips").await?;
    let totals =
        rows.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).collect::<Result<Vec<(String, Big)>, Fail>>()?;
    let ids: Vec<String> = totals.iter().map(|(id, _)| id.clone()).collect();
    let people = people::fresh(app, &ids).await?;
    Ok(totals.into_iter().filter_map(|(id, total)| Some(Leader { user: people.get(&id)?.clone(), total })).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_shows_the_same_eight_of_at_least_four_kinds() {
        let item = |n: usize| {
            let json = format!(r#"{{"id":"i{n:02}","kind":"K{}","price":{}}}"#, n % 5, if n == 3 { 0 } else { 5 });
            Any::parse(json.as_bytes()).unwrap()
        };
        let shop: Vec<Any> = (0..40).map(item).collect();
        let day = featured(&shop, "2026-12-30");
        assert_eq!(day.len(), FEATURED);
        assert!(!day.contains(&"i03".to_owned()));
        let reversed: Vec<Any> = shop.iter().rev().cloned().collect();
        assert_eq!(day, featured(&reversed, "2026-12-30"));
        assert_ne!(day, featured(&shop, "2026-12-31"));
        assert_eq!(featured(&shop[..2], "2026-12-30").len(), 2);
    }
}
