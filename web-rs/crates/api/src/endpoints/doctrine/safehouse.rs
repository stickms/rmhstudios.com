//! The Safehouse and its controlled disclosures, each at the reader's tier, and the admin's disclosures and tiers.

use http::{Method, header};
use serde::Serialize;

use super::{Counts, INSIDER, OPERATOR, audit, body, caught, is_admin, scalar, tier, truthy, xp};
use crate::endpoint::{Ctx, Endpoint, Query, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At, Json as Any};
use crate::limit::Limit;
use crate::reply::Reply;

const CONTENT: Limit = Limit::new("doctrine-safehouse", 20.0, 60_000);
const DISCLOSURES: Limit = Limit::new("doctrine-disclosures", 20.0, 60_000);
const DISCLOSE: Limit = Limit::new("doctrine-admin-disclosure", 10.0, 60_000);
const TIERS: Limit = Limit::new("doctrine-admin-tier", 10.0, 60_000);
const MOST_BODY: usize = 4_000_000;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/doctrine/safehouse/content", content).limit(CONTENT),
        endpoint(Method::GET, "/api/doctrine/safehouse/disclosures", disclosures).limit(DISCLOSURES),
        endpoint(Method::POST, "/api/doctrine/admin/disclosures", disclose)
            .limit(DISCLOSE)
            .most_body(MOST_BODY)
            .own_body(),
        endpoint(Method::PATCH, "/api/doctrine/admin/disclosures", transition)
            .limit(DISCLOSE)
            .most_body(MOST_BODY)
            .own_body(),
        endpoint(Method::POST, "/api/doctrine/admin/tiers", set_tier).limit(TIERS).most_body(MOST_BODY).own_body(),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Feed {
    items: Vec<Item>,
    next_cursor: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    title: String,
    body: String,
    min_tier: String,
    media_urls: Vec<String>,
    published_at: Option<At>,
    reactions: Counts,
    divisiveness: f64,
}

/// The reactions to each of these, by the column that names them.
async fn reacted(ctx: &Ctx, column: &str, ids: &[String]) -> Result<Vec<(String, String)>, Fail> {
    let sql = format!(r#"select "{column}", reaction::text from doctrine_reaction where "{column}" = any($1)"#);
    let rows = ctx.db.all("doctrineReaction.of", &sql, &[&ids]).await?;
    rows.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).collect()
}

fn counted(reactions: &[(String, String)], id: &str) -> Counts {
    Counts::of(reactions.iter().filter(|(of, _)| of == id).map(|(_, reaction)| reaction.as_str()))
}

async fn content(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let user = ctx.me()?.id.clone();
    let done = async {
        let tier = tier(&ctx, &user).await?;
        let cursor = query.first("cursor").filter(|cursor| !cursor.is_empty());
        let limit = js::page_size(query.first("limit"), 20, 50);
        let tiers: Vec<&str> = if tier >= OPERATOR {
            vec!["PUBLIC", "INSIDER", "OPERATOR"]
        } else if tier >= INSIDER {
            vec!["PUBLIC", "INSIDER"]
        } else {
            vec!["PUBLIC"]
        };
        let mut sql = crate::db::Sql::new(
            r#"select id, type::text, title, body, "minTier", coalesce("mediaUrls", '{}'), "publishedAt"
                from doctrine_safehouse_content c where "publishedAt" is not null and "minTier" = any("#,
        );
        let tiers: Vec<String> = tiers.into_iter().map(str::to_owned).collect();
        let tiers = sql.arg(tiers);
        sql.push(&format!("{tiers})"));
        if let Some(cursor) = cursor {
            // The query builder's cursor: the place of that row, whatever it is, and `skip: 1` behind it.
            let id = sql.arg(cursor.to_owned());
            sql.push(&format!(
                r#" and exists (select 1 from doctrine_safehouse_content k where k.id = {id} and (
                    c."publishedAt" < k."publishedAt" or (k."publishedAt" is null and c."publishedAt" is not null)
                    or (c."publishedAt" is not distinct from k."publishedAt" and c.id >= k.id)))"#
            ));
        }
        let take = sql.arg(limit + 1);
        let skip = sql.arg(i64::from(cursor.is_some()));
        sql.push(&format!(r#" order by "publishedAt" desc, id asc limit {take} offset {skip}"#));
        let mut rows = sql.all(&ctx.db, "doctrineSafehouseContent.page").await?;
        let limit = usize::try_from(limit).unwrap_or(0);
        let more = rows.len() > limit;
        rows.truncate(limit);
        let ids = rows.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;
        let reactions = reacted(&ctx, "safehouseId", &ids).await?;
        let items = rows
            .iter()
            .zip(&ids)
            .map(|(row, id)| {
                let counts = counted(&reactions, id);
                Ok(Item {
                    id: id.clone(),
                    kind: row.try_get(1)?,
                    title: row.try_get(2)?,
                    body: row.try_get(3)?,
                    min_tier: row.try_get(4)?,
                    media_urls: row.try_get(5)?,
                    published_at: row.try_get(6)?,
                    divisiveness: counts.divisiveness(),
                    reactions: counts,
                })
            })
            .collect::<Result<Vec<_>, Fail>>()?;
        if !ids.is_empty() {
            let mut log = crate::db::Sql::new(
                r#"insert into doctrine_access_log (id, "userId", "contentId", "viewedAt") values "#,
            );
            let (member, now) = (log.arg(user.clone()), log.arg(At::now()));
            for (place, id) in ids.iter().enumerate() {
                let (row, content) = (log.arg(cuid()), log.arg(id.clone()));
                let comma = if place == 0 { "" } else { ", " };
                log.push(&format!("{comma}({row}, {member}, {content}, {now})"));
            }
            log.push(" on conflict do nothing");
            log.all(&ctx.db, "doctrineAccessLog.create").await?;
        }
        let next_cursor = items.last().filter(|_| more).map(|item| item.id.clone());
        Reply::json(&Feed { items, next_cursor })
    };
    caught("GET /api/doctrine/safehouse/content", done.await)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Disclosed {
    id: String,
    codename: String,
    public_title: String,
    content: Option<String>,
    narrative: Option<String>,
    status: String,
    teased_at: Option<At>,
    disclosed_at: Option<At>,
    media_urls: Vec<String>,
    reactions: Counts,
    divisiveness: f64,
}

async fn disclosures(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let user = ctx.me()?.id.clone();
    let done = async {
        let tier = tier(&ctx, &user).await?;
        let (key, statuses): (&str, &str) = if tier >= OPERATOR {
            ("OPERATOR", "'CLASSIFIED', 'TEASED', 'DISCLOSED', 'ARCHIVED'")
        } else if tier >= INSIDER {
            ("INSIDER", "'TEASED', 'DISCLOSED', 'ARCHIVED'")
        } else {
            ("PUBLIC", "'DISCLOSED', 'ARCHIVED'")
        };
        let load = async || {
            let sql = format!(
                r#"select id, codename, "publicTitle", content, narrative, status::text, "teasedAt", "disclosedAt",
                    coalesce("mediaUrls", '{{}}') from doctrine_disclosure
                    where status in ({statuses}) order by "createdAt" desc"#
            );
            let rows = ctx.db.all("doctrineDisclosure.forTier", &sql, &[]).await?;
            let ids = rows.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;
            let reactions = reacted(&ctx, "disclosureId", &ids).await?;
            let items = rows
                .iter()
                .zip(&ids)
                .map(|(row, id)| {
                    let counts = counted(&reactions, id);
                    let status: String = row.try_get(5)?;
                    let (redacted, teased) = (status == "CLASSIFIED", status == "TEASED");
                    let codename: String = row.try_get(1)?;
                    Ok(Disclosed {
                        id: id.clone(),
                        public_title: if redacted {
                            "[REDACTED]".to_owned()
                        } else if teased {
                            codename.clone()
                        } else {
                            row.try_get(2)?
                        },
                        content: if redacted || teased { None } else { Some(row.try_get(3)?) },
                        narrative: if redacted { None } else { Some(row.try_get(4)?) },
                        teased_at: row.try_get(6)?,
                        disclosed_at: row.try_get(7)?,
                        media_urls: if redacted || teased { Vec::new() } else { row.try_get(8)? },
                        divisiveness: counts.divisiveness(),
                        reactions: counts,
                        codename,
                        status,
                    })
                })
                .collect::<Result<Vec<_>, Fail>>()?;
            String::from_utf8(js::stringify(&items)?).map_err(Fail::broke)
        };
        let body = ctx.cache.get(&format!("doctrine:disclosures:rust:{key}"), xp::here(60_000), load).await?;
        Ok(Reply {
            stream: None,
            status: http::StatusCode::OK,
            headers: http::HeaderMap::new(),
            body: (*body).clone().into(),
        }
        .header(header::CONTENT_TYPE, "application/json"))
    };
    caught("GET /api/doctrine/safehouse/disclosures", done.await)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Disclosure {
    id: String,
    codename: String,
    public_title: String,
    content: String,
    narrative: String,
    min_tier_teaser: String,
    status: String,
    scheduled_at: Option<At>,
    teased_at: Option<At>,
    disclosed_at: Option<At>,
    media_urls: Vec<Option<String>>,
    created_at: At,
    updated_at: At,
}

const RETURNING: &str = r#"returning id, codename, "publicTitle", content, narrative, "minTierTeaser", status::text,
    "scheduledAt", "teasedAt", "disclosedAt", coalesce("mediaUrls", '{}'), "createdAt", "updatedAt""#;

fn disclosure(row: &tokio_postgres::Row) -> Result<Disclosure, Fail> {
    Ok(Disclosure {
        id: row.try_get(0)?,
        codename: row.try_get(1)?,
        public_title: row.try_get(2)?,
        content: row.try_get(3)?,
        narrative: row.try_get(4)?,
        min_tier_teaser: row.try_get(5)?,
        status: row.try_get(6)?,
        scheduled_at: row.try_get(7)?,
        teased_at: row.try_get(8)?,
        disclosed_at: row.try_get(9)?,
        media_urls: row.try_get(10)?,
        created_at: row.try_get(11)?,
        updated_at: row.try_get(12)?,
    })
}

#[derive(Serialize)]
struct Made {
    success: bool,
    disclosure: Disclosure,
}

async fn disclose(ctx: Ctx, given: Any) -> Result<Reply, Fail> {
    let user = ctx.me()?.id.clone();
    let done = async {
        let (admin, tier) = tokio::try_join!(is_admin(&ctx, &user), tier(&ctx, &user))?;
        if !admin && tier < OPERATOR {
            return Ok(Reply::error(403, "Admin or Operator access required"));
        }
        let given = body(&given)?;
        let needed = ["codename", "publicTitle", "content", "narrative"];
        if !needed.iter().all(|name| truthy(given.get(name))) {
            return Ok(Reply::error(400, "codename, publicTitle, content, and narrative are required"));
        }
        let text = |name: &str| scalar(given.get(name).unwrap_or(&Any::Null));
        let (codename, title) = (text("codename")?, text("publicTitle")?);
        let (content, narrative) = (text("content")?, text("narrative")?);
        let teaser = match given.get("minTierTeaser") {
            None | Some(Any::Null) => "OPERATOR".to_owned(),
            Some(value) => scalar(value)?,
        };
        let at = given.get("scheduledAt").filter(|at| truthy(Some(at)));
        let scheduled = match at {
            None => None,
            // Dates in other spellings than these are refused, where JavaScript reads more.
            Some(Any::String(text)) => Some(At::parse(text).ok_or_else(|| Fail::broke("no date"))?),
            Some(Any::Number(ms)) if ms.abs() <= 8.64e15 => Some(At(*ms as i64)),
            Some(_) => return Err(Fail::broke("no date")),
        };
        let media = match given.get("mediaUrls") {
            None | Some(Any::Null) => Any::Array(Vec::new()),
            Some(Any::Array(urls)) => Any::Array(urls.clone()),
            Some(_) => return Err(Fail::broke("no list")),
        };
        let sql = format!(
            r#"insert into doctrine_disclosure (id, codename, "publicTitle", content, narrative, "minTierTeaser",
                "scheduledAt", "mediaUrls", "createdAt", "updatedAt")
                values ($1, $2, $3, $4, $5, $6, $7, array(select jsonb_array_elements_text($8)), $9, $9) {RETURNING}"#
        );
        let (id, now) = (cuid(), At::now());
        let row = ctx
            .db
            .one(
                "doctrineDisclosure.create",
                &sql,
                &[&id, &codename, &title, &content, &narrative, &teaser, &scheduled, &media, &now],
            )
            .await?;
        let made = disclosure(&row.ok_or_else(|| Fail::broke("no disclosure"))?)?;
        audit(&ctx, &user, "doctrine.disclosure.create", "DoctrineDisclosure", &made.id, &codename).await;
        Reply::json(&Made { success: true, disclosure: made })
    };
    caught("POST /api/doctrine/admin/disclosures", done.await)
}

async fn transition(ctx: Ctx, given: Any) -> Result<Reply, Fail> {
    let user = ctx.me()?.id.clone();
    let done = async {
        if !is_admin(&ctx, &user).await? {
            return Ok(Reply::error(403, "Admin access required"));
        }
        let given = body(&given)?;
        let status = given
            .get("status")
            .and_then(Any::as_str)
            .filter(|status| ["CLASSIFIED", "TEASED", "DISCLOSED", "ARCHIVED"].contains(status));
        let Some(status) = status.filter(|_| truthy(given.get("id"))) else {
            return Ok(Reply::error(400, "id and valid status are required"));
        };
        let id = scalar(given.get("id").unwrap_or(&Any::Null))?;
        let sql = format!(
            r#"update doctrine_disclosure set status = $2::text::"DoctrineDisclosureStatus",
                "teasedAt" = case when $2 = 'TEASED' then $3 else "teasedAt" end,
                "disclosedAt" = case when $2 = 'DISCLOSED' then $3 else "disclosedAt" end, "updatedAt" = $3
                where id = $1 {RETURNING}"#
        );
        let now = At::now();
        let row = ctx.db.one("doctrineDisclosure.transition", &sql, &[&id, &status, &now]).await?;
        let changed = disclosure(&row.ok_or_else(|| Fail::broke("no such disclosure"))?)?;
        ctx.cache.drop_prefix("doctrine:disclosure").await;
        ctx.cache.drop_prefix("doctrine:disclosures").await;
        audit(&ctx, &user, "doctrine.disclosure.transition", "DoctrineDisclosure", &id, status).await;
        Reply::json(&Made { success: true, disclosure: changed })
    };
    caught("PATCH /api/doctrine/admin/disclosures", done.await)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Tiered<'a> {
    success: bool,
    user_id: &'a str,
    tier: &'a str,
    tier_name: &'static str,
}

async fn set_tier(ctx: Ctx, given: Any) -> Result<Reply, Fail> {
    let admin = ctx.me()?.id.clone();
    let done = async {
        if !is_admin(&ctx, &admin).await? {
            return Ok(Reply::error(403, "Admin access required"));
        }
        let given = body(&given)?;
        let Some(user) = given.get("userId").and_then(Any::as_str).filter(|user| !user.is_empty()) else {
            return Ok(Reply::error(400, "userId is required"));
        };
        let (tier, name) = match given.get("tier").and_then(Any::as_str) {
            Some(tier @ "PUBLIC") => (tier, "Civilian"),
            Some(tier @ "INSIDER") => (tier, "Asset"),
            Some(tier @ "OPERATOR") => (tier, "Operator"),
            _ => return Ok(Reply::error(400, "Invalid tier. Must be one of: PUBLIC, INSIDER, OPERATOR")),
        };
        let sql = r#"update "user" set "doctrineTier" = $2, "doctrineTierChangedAt" = $3, "updatedAt" = $3
            where id = $1 returning id"#;
        let now = At::now();
        if ctx.db.all("user.doctrineTier", sql, &[&user, &tier, &now]).await?.is_empty() {
            return Err(Fail::broke("no such member"));
        }
        ctx.cache.drop_key(&format!("doctrine:tier:{user}")).await;
        audit(&ctx, &admin, "doctrine.tier.set", "User", user, tier).await;
        Reply::json(&Tiered { success: true, user_id: user, tier, tier_name: name })
    };
    caught("POST /api/doctrine/admin/tiers", done.await)
}
