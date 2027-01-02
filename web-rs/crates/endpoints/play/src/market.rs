//! What members sell each other: cosmetics, cards, products of their own (`lib/listings`).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use http::Method;
use serde::Serialize;

use crate::App;
use crate::catalog::pick;
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, LIVE_LIST, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json as Any};
use crate::limit::Limit;
use crate::people::{self, Person};
use crate::reply::{Json, Reply};

const BROWSE: Limit = Limit::new("market-browse", 60.0, 60_000);

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/market/listings", listings).for_whom(Who::Anybody).limit(BROWSE),
        endpoint(Method::GET, "/api/store/cards", cards).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/store/products", products).for_whom(Who::Unasked).cached(LIVE_LIST),
        endpoint(Method::GET, "/api/storefront/creator/$userid", storefront).for_whom(Who::Anybody),
    ]
}

/// The viewer's id, or nobody's.
fn viewer(ctx: &Ctx) -> Option<&str> {
    ctx.member().map(|user| user.id.as_str())
}

fn person(people: &HashMap<String, Arc<Person>>, id: &str) -> Result<Arc<Person>, Fail> {
    people.get(id).cloned().ok_or_else(|| Fail::broke("a seller is not there"))
}

#[derive(Serialize)]
struct Market {
    listings: Vec<Listing>,
    history: Option<History>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listing {
    id: String,
    item_id: String,
    price_coins: i32,
    status: &'static str,
    created_at: At,
    item: Option<Any>,
    seller: Arc<Person>,
}

async fn listings(ctx: Ctx, query: Query) -> Result<Json<Market>, Fail> {
    let item = query.first("item").filter(|item| !item.is_empty() && js::len(item) <= 64);
    let order = match query.first("sort") {
        Some("price_asc") => r#""priceCoins" asc"#,
        Some("price_desc") => r#""priceCoins" desc"#,
        _ => r#""createdAt" desc"#,
    };
    let history = async {
        match item {
            Some(item) => history(&ctx, item).await.map(Some),
            None => Ok(None),
        }
    };
    let (listings, history) = tokio::try_join!(browse(&ctx, item, order, viewer(&ctx)), history)?;
    Ok(Json(Market { listings, history }))
}

async fn browse(app: &App, item: Option<&str>, order: &str, viewer: Option<&str>) -> Result<Vec<Listing>, Fail> {
    let mut sql = Sql::new(
        r#"select id, "itemId", "priceCoins", status::text, "createdAt", "sellerId" from listing
            where kind = 'COSMETIC' and (status = 'ACTIVE'"#,
    );
    // One that is held for a look at its price is shown to who sells it.
    if let Some(viewer) = viewer {
        let viewer = sql.arg(viewer.to_owned());
        sql.push(&format!(r#" or (status = 'HELD' and "sellerId" = {viewer})"#));
    }
    sql.push(")");
    if let Some(item) = item {
        let item = sql.arg(item.to_owned());
        sql.push(&format!(r#" and "itemId" = {item}"#));
    }
    sql.push(&format!(" order by {order}, id asc limit 60"));
    let rows = sql.all(&app.db, "listing.cosmetics").await?;
    let sellers = rows.iter().map(|row| Ok(row.try_get(5)?)).collect::<Result<Vec<String>, Fail>>()?;
    let people = people::fresh(app, &sellers).await?;
    rows.iter()
        .zip(&sellers)
        .map(|(row, seller)| {
            let item_id: String = row.try_get(1)?;
            let item = app.build.shop.item(&item_id);
            Ok(Listing {
                id: row.try_get(0)?,
                price_coins: row.try_get(2)?,
                status: if row.try_get::<_, &str>(3)? == "HELD" { "HELD" } else { "ACTIVE" },
                created_at: row.try_get(4)?,
                item: item.map(|item| Any::Object(pick(item, &["id", "name", "kind", "rarity", "data"]))),
                seller: person(&people, seller)?,
                item_id,
            })
        })
        .collect()
}

/// What an item was sold for, the oldest of the last thirty first.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct History {
    item_id: String,
    sales: Vec<Sale>,
    count: usize,
    low: Option<i32>,
    high: Option<i32>,
    average: Option<f64>,
    median: Option<f64>,
}

#[derive(Serialize)]
struct Sale {
    price: i32,
    at: At,
}

async fn history(app: &App, item: &str) -> Result<History, Fail> {
    let sql = r#"select "priceCoins", "closedAt" from listing
        where kind = 'COSMETIC' and "itemId" = $1 and status = 'SOLD' order by "closedAt" desc, id asc limit 30"#;
    let rows = app.db.all("listing.sold", sql, &[&item]).await?;
    let sale = |row: &tokio_postgres::Row| {
        Ok(Sale { price: row.try_get(0)?, at: row.try_get::<_, Option<At>>(1)?.unwrap_or_else(At::now) })
    };
    let sales = rows.iter().rev().map(sale).collect::<Result<Vec<_>, Fail>>()?;
    let mut prices: Vec<i32> = sales.iter().map(|sale| sale.price).collect();
    prices.sort_unstable();
    let count = prices.len();
    let sum: i64 = prices.iter().copied().map(i64::from).sum();
    let middle = |at: usize| f64::from(prices[at]);
    Ok(History {
        item_id: item.to_owned(),
        low: prices.first().copied(),
        high: prices.last().copied(),
        average: (count > 0).then(|| (sum as f64 / count as f64 + 0.5).floor()),
        median: (count > 0).then(|| (middle((count - 1) / 2) + middle(count / 2)) / 2.0),
        sales,
        count,
    })
}

#[derive(Serialize)]
struct Groups {
    groups: Vec<Group>,
}

/// The cheapest offer of one card.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    game_id: String,
    title: String,
    hue: f64,
    card_index: i16,
    foil: bool,
    lowest_price: i32,
    count: u32,
    buy_listing_id: String,
    card_title: String,
    #[serde(skip)]
    place: usize,
}

async fn cards(ctx: Ctx, (): ()) -> Result<Json<Groups>, Fail> {
    let sql = r#"select id, "sellerId", "gameId", "cardIndex", foil, "priceCoins" from listing
        where kind = 'CARD' and status = 'ACTIVE'
        order by "priceCoins" asc, "createdAt" asc, id asc limit 500"#;
    let mut groups: Vec<Group> = Vec::new();
    for row in &ctx.db.all("listing.cards", sql, &[]).await? {
        let (game, card, foil): (&str, i16, bool) = (row.try_get(2)?, row.try_get(3)?, row.try_get(4)?);
        let Some(title) = ctx.build.titles.get(game) else { continue };
        if viewer(&ctx) == Some(row.try_get(1)?) {
            continue;
        }
        let known = |group: &&mut Group| group.game_id == game && group.card_index == card && group.foil == foil;
        if let Some(group) = groups.iter_mut().find(known) {
            group.count += 1;
            continue;
        }
        let name = title.cards.get(usize::from(card.rem_euclid(title.cards.len().max(1) as i16).unsigned_abs()));
        groups.push(Group {
            game_id: game.to_owned(),
            title: title.title.clone(),
            hue: title.hue,
            card_index: card,
            foil,
            lowest_price: row.try_get(5)?,
            count: 1,
            buy_listing_id: row.try_get(0)?,
            card_title: name.cloned().unwrap_or_default(),
            place: title.place,
        });
    }
    groups.sort_by_key(|group| (group.place, group.card_index));
    Ok(Json(Groups { groups }))
}

#[derive(Serialize)]
struct Products<T> {
    products: Vec<T>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Product {
    id: String,
    title: String,
    description: Option<String>,
    price_coins: i32,
    sales_count: i32,
    created_at: At,
    seller: Arc<Person>,
}

async fn products(ctx: Ctx, (): ()) -> Result<Json<Products<Product>>, Fail> {
    let sql = r#"select id, coalesce(title, ''), description, "priceCoins", "salesCount", "createdAt", "sellerId"
        from listing where kind = 'PRODUCT' and status = 'ACTIVE' order by "createdAt" desc, id asc limit 40"#;
    let rows = ctx.db.all("listing.products", sql, &[]).await?;
    let sellers = rows.iter().map(|row| Ok(row.try_get(6)?)).collect::<Result<Vec<String>, Fail>>()?;
    let people = people::fresh(&ctx, &sellers).await?;
    let product = |(row, seller): (&tokio_postgres::Row, &String)| {
        Ok(Product {
            id: row.try_get(0)?,
            title: row.try_get(1)?,
            description: row.try_get(2)?,
            price_coins: row.try_get(3)?,
            sales_count: row.try_get(4)?,
            created_at: row.try_get(5)?,
            seller: person(&people, seller)?,
        })
    };
    let products = rows.iter().zip(&sellers).map(product).collect::<Result<_, Fail>>()?;
    Ok(Json(Products { products }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Storefront {
    creator: Arc<Person>,
    is_owner: bool,
    signed_in: bool,
    products: Vec<Offer>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Offer {
    id: String,
    title: String,
    description: Option<String>,
    price: i32,
    active: bool,
    sales_count: i32,
    created_at: At,
    owned: bool,
    /// What one pays for: only its creator and who has bought it get it.
    deliverable: Option<String>,
}

async fn storefront(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (viewer, not_found) = (viewer(&ctx), || Ok(Reply::error(404, "Not found")));
    let sql = r#"select id, "deletionScheduledAt" is not null from "user" where id = $1 or handle = $1 limit 1"#;
    let Some(row) = ctx.db.one("user.byIdOrHandle", sql, &[&ctx.param("userid")]).await? else { return not_found() };
    let (id, is_leaving): (String, bool) = (row.try_get(0)?, row.try_get(1)?);
    let is_owner = viewer == Some(&id);
    if is_leaving && !is_owner {
        // As the row says it now, and not the copy in the reader's cookie.
        let sql = r#"select "isAdmin" from "user" where id = $1"#;
        let row = match viewer {
            Some(viewer) => ctx.db.one("user.isAdmin", sql, &[&viewer]).await?,
            None => None,
        };
        if !row.map_or(Ok(false), |row| row.try_get(0))? {
            return not_found();
        }
    }
    let creator = person(&people::fresh(&ctx, std::slice::from_ref(&id)).await?, &id)?;

    let sql = format!(
        r#"select id, coalesce(title, ''), description, "priceCoins", status = 'ACTIVE', "salesCount", "createdAt",
            deliverable from listing where kind = 'PRODUCT' and "sellerId" = $1{} order by "createdAt" desc"#,
        if is_owner { "" } else { " and status = 'ACTIVE'" }
    );
    let rows = ctx.db.all("listing.ofCreator", &sql, &[&id]).await?;
    let mut owned: HashSet<String> = HashSet::new();
    if let Some(viewer) = viewer.filter(|_| !is_owner) {
        let ids = rows.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<String>, Fail>>()?;
        let sql = r#"select "listingId" from listing_purchase where "buyerId" = $1 and "listingId" = any($2)"#;
        for row in &ctx.db.all("listingPurchase.ofBuyer", sql, &[&viewer, &ids]).await? {
            owned.insert(row.try_get(0)?);
        }
    }
    let offer = |row: &tokio_postgres::Row| {
        let id: String = row.try_get(0)?;
        let owned = owned.contains(&id);
        Ok(Offer {
            id,
            title: row.try_get(1)?,
            description: row.try_get(2)?,
            price: row.try_get(3)?,
            active: row.try_get(4)?,
            sales_count: row.try_get(5)?,
            created_at: row.try_get(6)?,
            owned,
            deliverable: row.try_get::<_, Option<String>>(7)?.filter(|_| is_owner || owned),
        })
    };
    let products = rows.iter().map(offer).collect::<Result<_, Fail>>()?;
    Reply::json(&Storefront { creator, is_owner, signed_in: viewer.is_some(), products })
}
