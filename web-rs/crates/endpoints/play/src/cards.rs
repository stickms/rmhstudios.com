//! Taking back what one put out with trading cards: a listing, a standing bid, an offer of a swap. No coins move in
//! any of them. What buys, sells, swaps or makes cards is Node's (`lib/listings/card.server.ts`, `lib/cards/`).

use http::Method;
use serde::Serialize;

use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::limit::WRITE;
use crate::reply::{Json, Reply};
use crate::valid;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/games/market/cancel", cancel_listing).limit(WRITE),
        endpoint(Method::POST, "/api/games/market/order-cancel", cancel_order).limit(WRITE),
        endpoint(Method::POST, "/api/games/trades/cancel", cancel_trade).limit(WRITE),
    ]
}

/// The one id the body holds, under `NAME`.
struct Id<const NAME: u8>(String);

const LISTING: u8 = 0;
const ORDER: u8 = 1;
const TRADE: u8 = 2;

impl<const NAME: u8> Input for Id<NAME> {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let name = ["listingId", "orderId", "tradeId"][usize::from(NAME)];
        Ok(Id(valid::object(given.body)?.must(name, valid::text(1..=64))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

#[derive(Serialize)]
struct Refusal {
    error: &'static str,
    message: &'static str,
}

/// `MarketError` and `TradeError`, both at 409 here.
fn gone(message: &'static str) -> Result<Fail, Fail> {
    let body = Refusal { error: "NOT_AVAILABLE", message };
    Ok(Reply::json(&body)?.status(http::StatusCode::CONFLICT).into())
}

/// `cancelCard`: closes the listing and gives the card back, both or neither, and only once.
async fn cancel_listing(ctx: Ctx, listing: Id<LISTING>) -> Result<Json<Done>, Fail> {
    let member = ctx.me()?.id.as_str();
    let tx = ctx.db.begin().await?;
    let sql = "select pg_advisory_xact_lock(hashtext($1))::text";
    let lock = format!("cards:{member}");
    tx.all("card.lock", sql, &[&lock]).await?;
    let now = At::now();
    let sql = r#"update listing set status = 'CANCELED', "closedAt" = $3, "updatedAt" = $3
        where id = $1 and "sellerId" = $2 and status = 'ACTIVE' and kind = 'CARD'
        returning "gameId", "cardIndex"::int4, foil"#;
    let args: [&dyn Arg; 3] = [&listing.0, &member, &now];
    let Some(row) = tx.one("listing.close", sql, &args).await? else {
        return Err(gone("That listing can no longer be canceled")?);
    };
    let (game, card, foil): (Option<String>, Option<i32>, bool) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
    let (Some(game), Some(card)) = (game, card) else { return Err(Fail::broke("Listing is not a card listing")) };
    let sql = r#"insert into user_card ("userId", "gameId", "cardIndex", foil, count, "updatedAt")
        values ($1, $2, $3::int4, $4, 1, $5)
        on conflict ("userId", "gameId", "cardIndex", foil)
        do update set count = user_card.count + 1, "updatedAt" = $5"#;
    tx.all("userCard.giveBack", sql, &[&member, &game, &card, &foil, &now]).await?;
    tx.commit().await?;
    Ok(Json(Done { ok: true }))
}

async fn cancel_order(ctx: Ctx, order: Id<ORDER>) -> Result<Json<Done>, Fail> {
    let sql = r#"update card_buy_order set status = 'CANCELED', "closedAt" = $3
        where id = $1 and "buyerId" = $2 and status = 'OPEN' returning 1"#;
    let now = At::now();
    let args: [&dyn Arg; 3] = [&order.0, &ctx.me()?.id, &now];
    if ctx.db.all("cardBuyOrder.cancel", sql, &args).await?.is_empty() {
        return Err(gone("That order can no longer be canceled")?);
    }
    Ok(Json(Done { ok: true }))
}

async fn cancel_trade(ctx: Ctx, trade: Id<TRADE>) -> Result<Json<Done>, Fail> {
    let sql = r#"update card_trade set status = 'CANCELED', "closedAt" = $3
        where id = $1 and status = 'PENDING' and "fromId" = $2 returning 1"#;
    let now = At::now();
    let args: [&dyn Arg; 3] = [&trade.0, &ctx.me()?.id, &now];
    if ctx.db.all("cardTrade.cancel", sql, &args).await?.is_empty() {
        return Err(gone("That offer can no longer be changed")?);
    }
    Ok(Json(Done { ok: true }))
}
