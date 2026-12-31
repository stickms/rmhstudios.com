//! What a member wishes for, as others see it (`lib/wishlist/wishlist.server.ts`).

use http::Method;
use serde::Serialize;

use crate::endpoint::{Cached, Ctx, Endpoint, Who, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::people;
use crate::reply::Reply;

/// Short, and not micro-cached: a list made private must stop being served at once.
const SHOWN: Cached = Cached::public(30).shared(60).stale(300);

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::GET, "/api/users/$id/wishlist", wishlist).for_whom(Who::Unasked).cached(SHOWN).not_micro()]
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

#[derive(Serialize)]
struct Wishes {
    items: Vec<Wish>,
}

async fn wishlist(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let member = ctx.param("id");
    let sql = r#"select "wishlistPublic" from user_profile where "userId" = $1"#;
    let public = ctx.db.one("userProfile.wishlistPublic", sql, &[&member]).await?;
    if public.map(|row| row.try_get::<_, bool>(0)).transpose()? == Some(false) {
        return Ok(Reply::error(404, "Not found"));
    }
    let sql = r#"select id, "entityType"::text, "entityId", "targetPrice", "createdAt" from wishlist_entry
        where "userId" = $1 order by "createdAt" desc"#;
    let rows = ctx.db.all("wishlistEntry.ofMember", sql, &[&member]).await?;
    let mut creators = Vec::new();
    for row in &rows {
        if row.try_get::<_, &str>(1)? == "creator_builds" {
            creators.push(row.try_get::<_, String>(2)?);
        }
    }
    let creators = people::fresh(&ctx, &creators).await?;
    let mut items = Vec::new();
    for row in &rows {
        let (kind, entity): (String, String) = (row.try_get(1)?, row.try_get(2)?);
        let (title, href) = match kind.as_str() {
            "creator_builds" => {
                let name = creators
                    .get(&entity)
                    .map(|person| person.name.as_deref().or(person.handle.as_deref()).unwrap_or("Creator"));
                let title = match name.filter(|name| !name.is_empty()) {
                    Some(name) => format!("Builds by {name}"),
                    None => "Creator builds".to_owned(),
                };
                (title, Some(format!("/u/{entity}")))
            }
            "shop_item" | "market_cosmetic" => {
                let tab = if kind == "shop_item" { "shop" } else { "market" };
                let title = ctx.build.shop.text(&entity, "name").unwrap_or(&entity).to_owned();
                (title, Some(format!("/store?tab={tab}")))
            }
            _ => (entity.clone(), None),
        };
        items.push(Wish {
            id: row.try_get(0)?,
            entity_type: kind,
            entity_id: entity,
            target_price: row.try_get(3)?,
            created_at: row.try_get(4)?,
            title,
            href,
        });
    }
    Reply::json(&Wishes { items })
}
