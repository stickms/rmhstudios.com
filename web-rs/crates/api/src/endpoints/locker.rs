//! Wearing what one owns, saved looks and the search of the catalogue (`lib/shop/api/shop.equip.server.ts`,
//! `lib/shop/loadouts.server.ts`, `lib/shop/search.server.ts`). Buying stays with Node: a first purchase unlocks an
//! achievement, which pays coins, notifies and calls webhooks.

use http::{Method, StatusCode, header};
use serde::Serialize;

use crate::cache::display_key;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json as Any};
use crate::limit::{READ, WRITE};
use crate::reply::Reply;
use crate::valid;

/// `LOADOUT_MAX_PRESETS`.
const MOST_LOADOUTS: i64 = 10;
/// `LIMIT` of the search.
const MOST_FOUND: usize = 12;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/shop/equip", equip).empty_body(),
        endpoint(Method::GET, "/api/shop/search", search).limit(READ),
        endpoint(Method::POST, "/api/shop/loadouts", save).limit(WRITE),
        endpoint(Method::DELETE, "/api/shop/loadouts/$id", delete).limit(WRITE),
        endpoint(Method::POST, "/api/shop/loadouts/$id/apply", apply).limit(WRITE),
    ]
}

/// `equipShopItem`'s body.
struct Wear {
    item_id: String,
    equipped: bool,
}

impl Input for Wear {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        Ok(Wear {
            item_id: fields.must("itemId", valid::text(1..=64))?.to_owned(),
            equipped: fields.must("equipped", valid::boolean)?,
        })
    }
}

#[derive(Serialize)]
struct Worn {
    success: bool,
    equipped: bool,
}

async fn equip(ctx: Ctx, wear: Wear) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some(item) = ctx.build.shop.item(&wear.item_id) else { return Ok(Reply::error(404, "Item not found")) };
    let text = |field: &str| item.get(field).and_then(Any::as_str).unwrap_or_default();
    let (item_id, kind) = (text("id"), text("kind"));
    let sql = r#"select id from user_inventory where "userId" = $1 and "itemId" = $2"#;
    if ctx.db.one("userInventory.ofItem", sql, &[me, &item_id]).await?.is_none() {
        return Ok(Reply::error(403, "You do not own this item"));
    }
    let set = r#"update user_inventory set equipped = $3 where "userId" = $1 and "itemId" = $2 returning 1"#;
    let gone = || Fail::broke("the item is gone");
    if wear.equipped {
        // Only one item of a kind is worn.
        let tx = ctx.db.begin().await?;
        let sql = r#"update user_inventory set equipped = false
            where "userId" = $1 and kind = $2::text::"ShopItemKind" and equipped = true"#;
        tx.all("userInventory.unwearKind", sql, &[me, &kind]).await?;
        if tx.all("userInventory.wear", set, &[me, &item_id, &true]).await?.is_empty() {
            return Err(gone());
        }
        tx.commit().await?;
    } else if ctx.db.all("userInventory.unwear", set, &[me, &item_id, &false]).await?.is_empty() {
        return Err(gone());
    }
    ctx.cache.drop_key(&display_key(me)).await;
    Reply::json(&Worn { success: true, equipped: wear.equipped })
}

#[derive(Serialize)]
struct Found {
    items: Vec<Any>,
}

struct Search {
    text: String,
    mode: &'static str,
}

impl Input for Search {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let text = given.query.text("q", 0..=60)?.unwrap_or_default().to_owned();
        let mode = given.query.one_of("mode", &["any", "tradable", "giftable"])?.unwrap_or("any");
        Ok(Search { text, mode })
    }
}

async fn search(ctx: Ctx, asked: Search) -> Result<Reply, Fail> {
    let wanted = js::trim(&asked.text).to_lowercase();
    let mut items = Vec::new();
    if js::len(&wanted) >= 2 {
        for item in &ctx.build.shop.items {
            let text = |field: &str| item.get(field).and_then(Any::as_str).unwrap_or_default();
            let gated = item.get("requiresTier").is_some_and(|tier| !tier.is_null());
            // `isTradable` (`lib/market/tradable.ts`).
            let tradable = !gated && matches!(text("kind"), "NAME_COLOR" | "AVATAR_FRAME" | "BADGE" | "POST_FLAIR");
            let free = item.get("price").and_then(Any::as_f64).is_some_and(|price| price <= 0.0);
            if (asked.mode == "tradable" && !tradable) || (asked.mode == "giftable" && (gated || free)) {
                continue;
            }
            if !text("name").to_lowercase().contains(&wanted) && !text("id").to_lowercase().contains(&wanted) {
                continue;
            }
            items.push(Any::Object(crate::catalog::pick(item, &["id", "name", "kind", "rarity", "price"])));
            if items.len() >= MOST_FOUND {
                break;
            }
        }
    }
    Ok(Reply::json(&Found { items })?.header(header::CACHE_CONTROL, "private, max-age=60"))
}

/// `saveLoadoutSchema`.
struct Name(String);

impl Input for Name {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Name(valid::object(given.body)?.must("name", valid::trimmed(1..=40))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Saved {
    id: String,
}

async fn save(ctx: Ctx, Name(name): Name) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select "itemId" from user_inventory where "userId" = $1 and equipped = true order by id asc limit 16"#;
    let rows = ctx.db.all("userInventory.worn", sql, &[me]).await?;
    let items = rows.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<String>, Fail>>()?;
    if items.is_empty() {
        return Ok(Reply::error(400, "NOTHING_EQUIPPED"));
    }
    let saved = |id: String| Ok(Reply::json(&Saved { id })?.status(StatusCode::CREATED));
    let sql = r#"select id from loadout_preset where "userId" = $1 and name = $2"#;
    if let Some(row) = ctx.db.one("loadoutPreset.byName", sql, &[me, &name]).await? {
        let id: String = row.try_get(0)?;
        let sql = r#"update loadout_preset set "itemIds" = $2, "updatedAt" = $3 where id = $1 returning 1"#;
        if ctx.db.all("loadoutPreset.update", sql, &[&id, &items, &At::now()]).await?.is_empty() {
            return Err(Fail::broke("the preset is gone"));
        }
        return saved(id);
    }
    let sql = r#"select count(*) from loadout_preset where "userId" = $1"#;
    let count = ctx.db.one("loadoutPreset.count", sql, &[me]).await?;
    if count.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? >= MOST_LOADOUTS {
        return Ok(Reply::error(400, "TOO_MANY"));
    }
    // Two taps on Save: the second meets the first's row and is an update.
    let sql = r#"insert into loadout_preset (id, "userId", name, "itemIds", "updatedAt") values ($1, $2, $3, $4, $5)
        on conflict ("userId", name) do update set "itemIds" = $4, "updatedAt" = $5 returning id"#;
    let args: [&dyn crate::db::Arg; 5] = [&id::cuid(), me, &name, &items, &At::now()];
    let row = ctx.db.one("loadoutPreset.create", sql, &args).await?;
    saved(row.ok_or_else(|| Fail::broke("no preset"))?.try_get(0)?)
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn delete(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"delete from loadout_preset where id = $1 and "userId" = $2 returning 1"#;
    if ctx.db.all("loadoutPreset.delete", sql, &[&ctx.param("id"), &ctx.me()?.id]).await?.is_empty() {
        return Ok(Reply::error(404, "NOT_FOUND"));
    }
    Reply::json(&Done { ok: true })
}

#[derive(Serialize)]
struct Applied {
    ok: bool,
    equipped: usize,
    skipped: usize,
}

async fn apply(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select coalesce("itemIds", '{}') from loadout_preset where id = $1 and "userId" = $2 limit 1"#;
    let Some(row) = ctx.db.one("loadoutPreset.ofMember", sql, &[&ctx.param("id"), me]).await? else {
        return Ok(Reply::error(404, "NOT_FOUND"));
    };
    let items: Vec<String> = row.try_get(0)?;
    let tx = ctx.db.begin().await?;
    let sql = r#"select "itemId" from user_inventory where "userId" = $1 and "itemId" = any($2)"#;
    let rows = tx.all("userInventory.ofPreset", sql, &[me, &items]).await?;
    let owned = rows.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<String>, Fail>>()?;
    if owned.is_empty() {
        return Ok(Reply::error(400, "NOTHING_OWNED"));
    }
    let sql = r#"update user_inventory set equipped = false where "userId" = $1 and equipped = true"#;
    tx.all("userInventory.unwear", sql, &[me]).await?;
    let sql = r#"update user_inventory set equipped = true where "userId" = $1 and "itemId" = any($2)"#;
    tx.all("userInventory.wearPreset", sql, &[me, &owned]).await?;
    tx.commit().await?;
    ctx.cache.drop_key(&display_key(me)).await;
    let skipped = items.len().saturating_sub(owned.len());
    Reply::json(&Applied { ok: true, equipped: owned.len(), skipped })
}
