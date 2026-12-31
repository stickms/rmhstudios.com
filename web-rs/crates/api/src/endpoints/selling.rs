//! A creator's own products, the wishlist, and taking back a listing (`lib/storefront/api/`,
//! `lib/wishlist/wishlist.server.ts`, `lib/listings/cosmetic.server.ts`). Making a product, buying one, listing and
//! buying on the market stay with Node: each tells somebody, or unlocks an achievement.

use http::Method;
use serde::Serialize;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json as Any};
use crate::limit::Limit;
use crate::reply::Reply;
use crate::valid;

const WISH: Limit = Limit::new("wishlist", 60.0, 60_000);
const CANCEL: Limit = Limit::new("market-cancel", 20.0, 60_000);

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::PATCH, "/api/storefront/products/$id", update).empty_body(),
        endpoint(Method::DELETE, "/api/storefront/products/$id", delete),
        endpoint(Method::POST, "/api/wishlist", wish).limit(WISH),
        endpoint(Method::DELETE, "/api/wishlist", unwish).limit(WISH),
        endpoint(Method::DELETE, "/api/market/listings/$id", cancel).limit(CANCEL),
    ]
}

/// `patchSchema`, refusing with Zod's first message (`verboseValidationErrors`).
struct Patch {
    title: Option<String>,
    /// The outer None leaves it, the inner one empties it.
    description: Option<Option<String>>,
    price: Option<i32>,
    deliverable: Option<Option<String>>,
    active: Option<bool>,
}

/// What Zod calls a value.
fn kind(value: &Any) -> &'static str {
    match value {
        Any::Null => "null",
        Any::Bool(_) => "boolean",
        Any::Number(number) if number.is_finite() => "number",
        Any::Number(number) if *number > 0.0 => "Infinity",
        Any::Number(_) => "-Infinity",
        Any::String(_) => "string",
        Any::Array(_) => "array",
        Any::Object(_) => "object",
    }
}

fn expected(wanted: &str, value: &Any) -> String {
    format!("Invalid input: expected {wanted}, received {}", kind(value))
}

fn string(value: &Any, least: usize, most: usize) -> Result<&str, String> {
    let text = value.as_str().ok_or_else(|| expected("string", value))?;
    if js::len(text) < least {
        return Err(format!("Too small: expected string to have >={least} characters"));
    }
    if js::len(text) > most {
        return Err(format!("Too big: expected string to have <={most} characters"));
    }
    Ok(text)
}

/// `z.number().int().min(1).max(1_000_000)`.
fn coins(value: &Any) -> Result<i32, String> {
    let Any::Number(number) = value else { return Err(expected("number", value)) };
    let safe = js::MAX_SAFE_INTEGER;
    if !number.is_finite() {
        return Err(expected("number", value));
    }
    if number.fract() != 0.0 {
        return Err("Invalid input: expected int, received number".to_owned());
    }
    if *number > safe as f64 {
        return Err(format!("Too big: expected int to be <={safe}"));
    }
    if *number < -(safe as f64) {
        return Err(format!("Too small: expected int to be >=-{safe}"));
    }
    if *number < 1.0 {
        return Err("Too small: expected number to be >=1".to_owned());
    }
    if *number > 1_000_000.0 {
        return Err("Too big: expected number to be <=1000000".to_owned());
    }
    Ok(*number as i32)
}

impl Patch {
    fn of(body: &Any) -> Result<Patch, String> {
        if body.as_object().is_none() {
            return Err(expected("object", body));
        }
        let nullable = |name: &str, most: usize| match body.get(name) {
            None => Ok(None),
            Some(Any::Null) => Ok(Some(None)),
            // `?.trim() || null`.
            Some(value) => {
                string(value, 0, most).map(|text| Some(Some(js::trim(text).to_owned()).filter(|text| !text.is_empty())))
            }
        };
        let title = body.get("title").map(|value| string(value, 2, 80)).transpose()?;
        let description = nullable("description", 500)?;
        let price = body.get("price").map(coins).transpose()?;
        let deliverable = nullable("deliverable", 2000)?;
        let active =
            body.get("active").map(|value| value.as_bool().ok_or_else(|| expected("boolean", value))).transpose()?;
        Ok(Patch { title: title.map(|title| js::trim(title).to_owned()), description, price, deliverable, active })
    }
}

impl Input for Patch {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Patch::of(given.body).map_err(|message| Invalid::Saying(Box::new(Reply::error(400, &message))))
    }
}

/// `toProductRow`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Product {
    id: String,
    creator_id: String,
    title: String,
    description: Option<String>,
    price: i32,
    deliverable: Option<String>,
    active: bool,
    sales_count: i32,
    created_at: At,
    updated_at: At,
}

const PRODUCT: &str = r#"id, "sellerId", coalesce(title, ''), description, "priceCoins", deliverable,
    status = 'ACTIVE', "salesCount", "createdAt", "updatedAt""#;

/// Whether this product is there and the reader's.
async fn mine(ctx: &Ctx) -> Result<bool, Fail> {
    let sql = r#"select "sellerId" from listing where id = $1 and kind = 'PRODUCT'"#;
    let row = ctx.db.one("listing.creator", sql, &[&ctx.param("id")]).await?;
    Ok(row.map(|row| row.try_get::<_, String>(0)).transpose()?.as_deref() == Some(ctx.me()?.id.as_str()))
}

async fn update(ctx: Ctx, patch: Patch) -> Result<Reply, Fail> {
    if !mine(&ctx).await? {
        return Ok(Reply::error(404, "Not found"));
    }
    let mut sql = Sql::new("update listing set ");
    let mut sets = Vec::new();
    if let Some(title) = patch.title {
        sets.push(format!("title = {}", sql.arg(title)));
    }
    if let Some(description) = patch.description {
        sets.push(format!("description = {}", sql.arg(description)));
    }
    if let Some(price) = patch.price {
        sets.push(format!(r#""priceCoins" = {}"#, sql.arg(price)));
    }
    if let Some(deliverable) = patch.deliverable {
        sets.push(format!("deliverable = {}", sql.arg(deliverable)));
    }
    if let Some(active) = patch.active {
        let status = if active { "ACTIVE" } else { "CANCELED" };
        sets.push(format!(r#"status = {}::text::"ListingStatus""#, sql.arg(status)));
    }
    // With nothing to change, nothing is written, not even the moment.
    if sets.is_empty() {
        sql = Sql::new(&format!("select {PRODUCT} from listing"));
        let id = sql.arg(ctx.param("id").to_owned());
        sql.push(&format!(" where id = {id} and kind = 'PRODUCT'"));
    } else {
        sets.push(format!(r#""updatedAt" = {}"#, sql.arg(At::now())));
        sql.push(&sets.join(", "));
        let id = sql.arg(ctx.param("id").to_owned());
        sql.push(&format!(" where id = {id} and kind = 'PRODUCT' returning {PRODUCT}"));
    }
    let row = sql.one(&ctx.db, "listing.update").await?.ok_or_else(|| Fail::broke("the product is gone"))?;
    Reply::json(&Product {
        id: row.try_get(0)?,
        creator_id: row.try_get(1)?,
        title: row.try_get(2)?,
        description: row.try_get(3)?,
        price: row.try_get(4)?,
        deliverable: row.try_get(5)?,
        active: row.try_get(6)?,
        sales_count: row.try_get(7)?,
        created_at: row.try_get(8)?,
        updated_at: row.try_get(9)?,
    })
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

async fn delete(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    if !mine(&ctx).await? {
        return Ok(Reply::error(404, "Not found"));
    }
    let sql = r#"delete from listing where id = $1 and kind = 'PRODUCT' returning 1"#;
    if ctx.db.all("listing.delete", sql, &[&ctx.param("id")]).await?.is_empty() {
        return Err(Fail::broke("the product is gone"));
    }
    Reply::json(&Success { success: true })
}

/// `wishlistEntrySchema`.
struct Entry {
    kind: &'static str,
    entity: String,
    /// The outer None leaves what is kept.
    target: Option<Option<i64>>,
}

impl Input for Entry {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        Ok(Entry {
            kind: fields.must("entityType", valid::one_of(&["shop_item", "market_cosmetic", "creator_builds"]))?,
            entity: fields.must("entityId", valid::text(1..=64))?.to_owned(),
            target: fields.nullable("targetPrice", valid::integer(0..=1_000_000))?,
        })
    }
}

#[derive(Serialize)]
struct Wished {
    wished: bool,
}

async fn wish(ctx: Ctx, entry: Entry) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let target = entry.target.flatten().and_then(|price| i32::try_from(price).ok());
    let conflict = if entry.target.is_some() { r#"do update set "targetPrice" = $5"# } else { "do nothing" };
    let sql = format!(
        r#"insert into wishlist_entry (id, "userId", "entityType", "entityId", "targetPrice")
            values ($1, $2, $3, $4, $5) on conflict ("userId", "entityType", "entityId") {conflict}"#
    );
    ctx.db.all("wishlistEntry.add", &sql, &[&id::cuid(), me, &entry.kind, &entry.entity, &target]).await?;
    Reply::json(&Wished { wished: true })
}

async fn unwish(ctx: Ctx, entry: Entry) -> Result<Reply, Fail> {
    let sql = r#"delete from wishlist_entry where "userId" = $1 and "entityType" = $2 and "entityId" = $3"#;
    ctx.db.all("wishlistEntry.remove", sql, &[&ctx.me()?.id, &entry.kind, &entry.entity]).await?;
    Reply::json(&Wished { wished: false })
}

#[derive(Serialize)]
struct Refusal {
    error: &'static str,
    code: &'static str,
}

/// The listing is the escrow: closing it gives the item back, once.
async fn cancel(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"update listing set status = 'CANCELED', "closedAt" = $3, "updatedAt" = $3
        where id = $1 and "sellerId" = $2 and status in ('ACTIVE', 'HELD') and kind = 'COSMETIC' returning 1"#;
    let args: [&dyn crate::db::Arg; 3] = [&ctx.param("id"), &ctx.me()?.id, &At::now()];
    if ctx.db.all("listing.cancel", sql, &args).await?.is_empty() {
        let body = Refusal { error: "That listing can no longer be canceled", code: "NOT_AVAILABLE" };
        return Ok(Reply::json(&body)?.status(http::StatusCode::CONFLICT));
    }
    Reply::json(&Success { success: true })
}
