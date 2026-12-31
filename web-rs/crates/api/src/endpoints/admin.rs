//! The admin desk (`lib/admin`, `lib/moderation`): small queues and tools. Every endpoint is for admins, which
//! `endpoint::answer` checks before anything else. What Node writes to the audit log is written here too.

use std::collections::HashMap;
use std::sync::Arc;

use http::{Method, StatusCode};
use serde::Serialize;
use tokio_postgres::Row;

use crate::catalog::pick;
use crate::db::Tx;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json as Any};
use crate::limit::{READ, WRITE};
use crate::notify::{self, Notice, Preview, Type};
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::valid::{No, object, one_of, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/review-counts", review_counts).for_whom(Who::Admin),
        endpoint(Method::GET, "/api/admin/users/$id/owned-communities", owned_communities)
            .for_whom(Who::Admin)
            .limit(READ),
        endpoint(Method::GET, "/api/admin/market", held_listings).for_whom(Who::Admin),
        endpoint(Method::GET, "/api/admin/redemptions", redemptions).for_whom(Who::Admin),
        endpoint(Method::GET, "/api/admin/mod-macros", macros).for_whom(Who::Admin).limit(READ),
        endpoint(Method::POST, "/api/admin/mod-macros", add_macro).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::DELETE, "/api/admin/mod-macros", remove_macro).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::GET, "/api/admin/link-rules", link_rules).for_whom(Who::Admin).limit(READ),
        endpoint(Method::POST, "/api/admin/link-rules", add_link_rule).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::DELETE, "/api/admin/link-rules", remove_link_rule).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::GET, "/api/admin/emoji-packs", emoji_packs).for_whom(Who::Admin),
        endpoint(Method::POST, "/api/admin/emoji-packs/$id", decide_pack).for_whom(Who::Admin).limit(WRITE.by_member()),
        endpoint(Method::GET, "/api/admin/reports/claims", claims).for_whom(Who::Admin).limit(READ),
        endpoint(Method::POST, "/api/admin/qotd", add_prompt).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::DELETE, "/api/admin/qotd/$id", remove_prompt).for_whom(Who::Admin).limit(WRITE),
    ]
}

/// `logAdminAction` and `recordAdminActionIn`: the row of `admin_audit_log`.
const AUDIT: &str = r#"insert into admin_audit_log (id, "adminId", action, "targetType", "targetId", detail)
    values ($1, $2, $3, $4, $5, $6)"#;

/// Best effort, as `logAdminAction` is: a row that cannot be written is logged and the action stands.
pub(crate) async fn log_action(ctx: &Ctx, admin: &str, action: &str, kind: &str, target: &str, detail: Option<&str>) {
    let row = audit_row(admin, action, kind, target, detail);
    let [id, admin, action, kind, target] = &row.0;
    let written = ctx.db.all("adminAuditLog.create", AUDIT, &[id, admin, action, kind, target, &row.1]).await;
    if let Err(fail) = written {
        let why = match fail {
            Fail::Broke(broke) => broke.why.clone(),
            _ => "refused".to_owned(),
        };
        crate::metrics::error("audit", &why, None);
    }
}

/// Inside the action's own transaction: a row that cannot be written takes the action with it.
#[allow(dead_code, reason = "for the endpoints of the admin desk that are still to come")]
pub(crate) async fn record_action(
    tx: &Tx,
    admin: &str,
    action: &str,
    kind: &str,
    target: &str,
    detail: Option<&str>,
) -> Result<(), Fail> {
    let row = audit_row(admin, action, kind, target, detail);
    let [id, admin, action, kind, target] = &row.0;
    tx.all("adminAuditLog.create", AUDIT, &[id, admin, action, kind, target, &row.1]).await?;
    Ok(())
}

fn audit_row(
    admin: &str,
    action: &str,
    kind: &str,
    target: &str,
    detail: Option<&str>,
) -> ([String; 5], Option<String>) {
    (
        [id::cuid(), admin.to_owned(), js::head(action, 64).to_owned(), kind.to_owned(), target.to_owned()],
        detail.map(|detail| js::head(detail, 500).to_owned()),
    )
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReviewCounts {
    reports: i64,
    redemptions: i64,
    appeals: i64,
    emoji_packs: i64,
    market: i64,
    total: i64,
}

async fn review_counts(ctx: Ctx, (): ()) -> Result<Json<ReviewCounts>, Fail> {
    let sql = r#"select
        (select count(*) from content_report where status = 'PENDING'),
        (select count(*) from redemption_request where status = 'PENDING'),
        (select count(*) from user_strike where "appealStatus" = 'PENDING'),
        (select count(*) from emoji_pack where status = 'PENDING' and "itemCount" > 0 and visibility <> 'private'),
        (select count(*) from listing where kind = 'COSMETIC' and status = 'HELD')"#;
    let row = ctx.db.one("admin.reviewCounts", sql, &[]).await?.ok_or_else(|| Fail::broke("no counts"))?;
    let at = |n: usize| row.try_get::<_, i64>(n);
    let (reports, redemptions, appeals, emoji_packs, market) = (at(0)?, at(1)?, at(2)?, at(3)?, at(4)?);
    Ok(Json(ReviewCounts {
        reports,
        redemptions,
        appeals,
        emoji_packs,
        market,
        total: reports + redemptions + appeals + emoji_packs + market,
    }))
}

#[derive(Serialize)]
struct Owned {
    communities: Vec<OwnedCommunity>,
}

#[derive(Serialize)]
struct OwnedCommunity {
    id: String,
    slug: String,
    name: String,
    orphan: Option<&'static str>,
    moderators: Vec<Chip>,
}

/// `userChipSelect`.
#[derive(Serialize)]
struct Chip {
    id: String,
    handle: Option<String>,
    name: Option<String>,
    image: Option<String>,
}

async fn owned_communities(ctx: Ctx, (): ()) -> Result<Json<Owned>, Fail> {
    let owner = ctx.param("id");
    let sql = r#"select "bannedUntil", "banReason" from "user" where id = $1"#;
    let Some(row) = ctx.db.one("user.banFacts", sql, &[&owner]).await? else {
        return Ok(Json(Owned { communities: Vec::new() }));
    };
    let banned_until: Option<At> = row.try_get(0)?;
    let reason: Option<String> = row.try_get(1)?;
    let now = At::now();
    // `orphanReason`: a deletion tombstone, or a ban in force.
    let orphan = if reason.as_deref() == Some("account_deleted") || owner == "deleted-user" {
        Some("deleted")
    } else {
        banned_until.filter(|until| *until > now).map(|_| "banned")
    };
    let sql = r#"select id, slug, name from community where "createdById" = $1
        order by "createdAt", id limit 50"#;
    let rows = ctx.db.all("community.ownedBy", sql, &[&owner]).await?;
    let mut communities = Vec::new();
    for row in &rows {
        let id: String = row.try_get(0)?;
        let mut moderators = Vec::new();
        if orphan.is_some() {
            let sql = r#"select u.id, u.handle, u.name, u.image from community_member m
                join "user" u on u.id = m."userId" where m."communityId" = $1 and m.role = 'MOD'
                and (u."bannedUntil" is null or u."bannedUntil" <= $2) order by m."joinedAt", m.id limit 100"#;
            for row in ctx.db.all("communityMember.candidates", sql, &[&id, &now]).await? {
                moderators.push(Chip {
                    id: row.try_get(0)?,
                    handle: row.try_get(1)?,
                    name: row.try_get(2)?,
                    image: row.try_get(3)?,
                });
            }
        }
        communities.push(OwnedCommunity { slug: row.try_get(1)?, name: row.try_get(2)?, orphan, moderators, id });
    }
    Ok(Json(Owned { communities }))
}

#[derive(Serialize)]
struct Held {
    listings: Vec<HeldListing>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HeldListing {
    id: String,
    item_id: String,
    price_coins: i32,
    created_at: At,
    item: Option<Any>,
    seller: Arc<Person>,
    median_coins: Option<f64>,
    recent_sales: usize,
}

/// `median` (`lib/market/tradable`).
fn median(mut values: Vec<i32>) -> Option<f64> {
    values.sort_unstable();
    let mid = values.len() / 2;
    let here = f64::from(*values.get(mid)?);
    Some(match values.len() % 2 {
        0 => (f64::from(values[mid - 1]) + here) / 2.0,
        _ => here,
    })
}

async fn held_listings(ctx: Ctx, (): ()) -> Result<Json<Held>, Fail> {
    let sql = r#"select id, "itemId", "inventoryId", "priceCoins", "createdAt", "sellerId" from listing
        where kind = 'COSMETIC' and status = 'HELD' order by "createdAt", id limit 100"#;
    let rows = ctx.db.all("listing.held", sql, &[]).await?;
    let mut sellers = Vec::new();
    for row in &rows {
        sellers.push(row.try_get::<_, String>(5)?);
    }
    let people = people::fresh(&ctx, &sellers).await?;
    let since = At::now().plus(-30 * js::DAY);
    let mut samples: HashMap<String, Vec<i32>> = HashMap::new();
    let mut listings = Vec::new();
    for (row, seller) in rows.iter().zip(&sellers) {
        let item_id: Option<String> = row.try_get(1)?;
        let inventory: Option<String> = row.try_get(2)?;
        let (Some(item_id), Some(_)) = (item_id, inventory) else {
            return Err(Fail::broke("Listing is not a cosmetic listing"));
        };
        if !samples.contains_key(&item_id) {
            let sql = r#"select "priceCoins" from listing where kind = 'COSMETIC' and "itemId" = $1 and status = 'SOLD'
                and "closedAt" >= $2 order by "closedAt" desc, id limit 500"#;
            let sold = ctx.db.all("listing.sold", sql, &[&item_id, &since]).await?;
            let prices = sold.iter().map(|row| row.try_get(0)).collect::<Result<Vec<i32>, _>>()?;
            samples.insert(item_id.clone(), prices);
        }
        let prices = samples.get(&item_id).cloned().unwrap_or_default();
        let item = ctx.build.shop.item(&item_id);
        listings.push(HeldListing {
            id: row.try_get(0)?,
            price_coins: row.try_get(3)?,
            created_at: row.try_get(4)?,
            item: item.map(|item| Any::Object(pick(item, &["id", "name", "kind", "rarity"]))),
            seller: people.get(seller).cloned().ok_or_else(|| Fail::broke("a seller is not there"))?,
            recent_sales: prices.len(),
            median_coins: median(prices),
            item_id,
        });
    }
    Ok(Json(Held { listings }))
}

#[derive(Serialize)]
struct Redemptions {
    requests: Vec<Redemption>,
}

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
    user: Requester,
}

#[derive(Serialize)]
struct Requester {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

fn redemption(row: &Row) -> Result<Redemption, Fail> {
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
        user: Requester { id: row.try_get(15)?, name: row.try_get(16)?, handle: row.try_get(17)? },
    })
}

async fn redemptions(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select r.id, r."userId", r.kind::text, r."amountCoins", r."tierGranted", r."monthsGranted",
        r."fiatValueCents", r.note, r.status::text, r."reviewedById", r."reviewNote", r."externalRef", r."createdAt",
        r."reviewedAt", r."fulfilledAt", u.id, u.name, u.handle
        from redemption_request r join "user" u on u.id = r."userId"
        where r.status = 'PENDING' order by r."createdAt", r.id limit 30"#;
    // Node catches what goes wrong here and answers it, so it is an answer and no exception.
    let read = async {
        let rows = ctx.db.all("redemptionRequest.pending", sql, &[]).await?;
        rows.iter().map(redemption).collect::<Result<Vec<_>, Fail>>()
    };
    match read.await {
        Ok(requests) => Reply::json(&Redemptions { requests }),
        Err(_) => Ok(Reply::error(500, "Internal Server Error")),
    }
}

#[derive(Serialize)]
struct Items<T> {
    items: Vec<T>,
}

#[derive(Serialize)]
struct Macro {
    id: String,
    title: String,
    body: String,
}

async fn macros(ctx: Ctx, (): ()) -> Result<Json<Items<Macro>>, Fail> {
    let sql = r#"select id, title, body from mod_macro where "communityId" is null
        order by "createdAt" desc, id limit 50"#;
    let rows = ctx.db.all("modMacro.site", sql, &[]).await?;
    let items = rows.iter().map(|row| Ok(Macro { id: row.try_get(0)?, title: row.try_get(1)?, body: row.try_get(2)? }));
    Ok(Json(Items { items: items.collect::<Result<_, Fail>>()? }))
}

struct NewMacro {
    title: String,
    body: String,
}

impl Input for NewMacro {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(NewMacro {
            title: fields.must("title", trimmed(1..=80))?.to_owned(),
            body: fields.must("body", trimmed(1..=1000))?.to_owned(),
        })
    }
}

async fn add_macro(ctx: Ctx, new: NewMacro) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select count(*) from mod_macro where "communityId" is null"#;
    let row = ctx.db.one("modMacro.count", sql, &[]).await?;
    if row.map(|row| row.try_get::<_, i64>(0)).transpose()?.unwrap_or(0) >= 50 {
        return Ok(Reply::error(409, "Macro limit reached"));
    }
    let id = id::cuid();
    let sql = r#"insert into mod_macro (id, "communityId", "createdById", title, body) values ($1, null, $2, $3, $4)"#;
    ctx.db.all("modMacro.create", sql, &[&id, me, &new.title, &new.body]).await?;
    log_action(&ctx, me, "macro.create", "macro", &id, None).await;
    let made = Macro { id, title: new.title, body: new.body };
    Ok(Reply::json(&made)?.status(StatusCode::CREATED))
}

/// `z.object({ id: z.string().min(1).max(40) })` of a query.
struct MacroId(String);

impl Input for MacroId {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.text("id", 1..=40)?.map(|id| MacroId(id.to_owned())).ok_or(Invalid::Query)
    }
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

fn success(done: bool) -> Result<Reply, Fail> {
    let status = if done { StatusCode::OK } else { StatusCode::NOT_FOUND };
    Ok(Reply::json(&Success { success: done })?.status(status))
}

async fn remove_macro(ctx: Ctx, MacroId(id): MacroId) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"delete from mod_macro where id = $1 and "communityId" is null returning id"#;
    let done = !ctx.db.all("modMacro.delete", sql, &[&id]).await?.is_empty();
    if done {
        log_action(&ctx, me, "macro.delete", "macro", &id, None).await;
    }
    success(done)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LinkRule {
    domain: String,
    kind: String,
    note: Option<String>,
    added_by_id: String,
    created_at: At,
}

async fn link_rules(ctx: Ctx, (): ()) -> Result<Json<Items<LinkRule>>, Fail> {
    let sql = r#"select domain, kind, note, "addedById", "createdAt" from link_domain_rule
        order by "createdAt" desc, domain limit 500"#;
    let rows = ctx.db.all("linkDomainRule.all", sql, &[]).await?;
    let items = rows.iter().map(|row| {
        Ok(LinkRule {
            domain: row.try_get(0)?,
            kind: row.try_get(1)?,
            note: row.try_get(2)?,
            added_by_id: row.try_get(3)?,
            created_at: row.try_get(4)?,
        })
    });
    Ok(Json(Items { items: items.collect::<Result<_, Fail>>()? }))
}

struct NewRule {
    domain: String,
    kind: &'static str,
    note: Option<String>,
}

impl Input for NewRule {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(NewRule {
            domain: fields.must("domain", trimmed(3..=255))?.to_owned(),
            kind: fields.must("kind", one_of(&["DENY", "ALLOW"]))?,
            note: fields.maybe("note", trimmed(0..=200))?.filter(|note| !note.is_empty()).map(str::to_owned),
        })
    }
}

/// `normalizeHost` (`lib/safety/link-risk.ts`).
fn normalize_host(input: &str) -> Option<String> {
    let lower = js::trim(input).to_lowercase();
    let host = lower.strip_prefix("www.").unwrap_or(&lower);
    let host = host.strip_suffix('.').unwrap_or(host);
    if let Some(inside) = host.strip_prefix('[').and_then(|host| host.strip_suffix(']')) {
        let is_v6 = (2..=45).contains(&inside.len())
            && inside.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f' | b':' | b'.'));
        if is_v6 {
            return Some(host.to_owned());
        }
    }
    let edge = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_';
    let bytes = host.as_bytes();
    let whole = bytes.len() <= 253
        && bytes.first().is_some_and(|b| edge(*b))
        && bytes.last().is_some_and(|b| edge(*b))
        && bytes.iter().all(|b| edge(*b) || *b == b'.' || *b == b'-');
    (whole && host.contains('.')).then(|| host.to_owned())
}

async fn add_link_rule(ctx: Ctx, new: NewRule) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some(domain) = normalize_host(&new.domain) else {
        return Ok(Reply::error(400, "Enter a bare domain like example.com"));
    };
    let sql = r#"insert into link_domain_rule (domain, kind, note, "addedById") values ($1, $2, $3, $4)
        on conflict (domain) do update set kind = excluded.kind, note = excluded.note, "addedById" = excluded."addedById""#;
    ctx.db.all("linkDomainRule.upsert", sql, &[&domain, &new.kind, &new.note, me]).await?;
    ctx.cache.drop_prefix("linkrisk:").await;
    let action = format!("linkrule.{}", new.kind.to_lowercase());
    log_action(&ctx, me, &action, "domain", js::head(&new.domain, 64), None).await;
    Ok(Reply::json(&Success { success: true })?.status(StatusCode::CREATED))
}

struct Domain(String);

impl Input for Domain {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.text("domain", 3..=255)?.map(|domain| Domain(domain.to_owned())).ok_or(Invalid::Query)
    }
}

async fn remove_link_rule(ctx: Ctx, Domain(domain): Domain) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = "delete from link_domain_rule where domain = $1 returning domain";
    let done = !ctx.db.all("linkDomainRule.delete", sql, &[&domain]).await?.is_empty();
    ctx.cache.drop_prefix("linkrisk:").await;
    if done {
        log_action(&ctx, me, "linkrule.delete", "domain", js::head(&domain, 64), None).await;
    }
    success(done)
}

#[derive(Serialize)]
struct Packs {
    packs: Vec<Pack>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Pack {
    id: String,
    slug: String,
    name: String,
    description: Option<String>,
    kind: String,
    visibility: String,
    item_count: i32,
    created_at: At,
    updated_at: At,
    owner: Arc<Person>,
    items: Vec<PackItem>,
}

#[derive(Serialize)]
struct PackItem {
    id: String,
    name: String,
    kind: String,
    url: String,
    alt: String,
    animated: bool,
}

async fn emoji_packs(ctx: Ctx, (): ()) -> Result<Json<Packs>, Fail> {
    let sql = r#"select id, slug, name, description, kind, visibility, "itemCount", "createdAt", "updatedAt", "ownerId"
        from emoji_pack where status = 'PENDING' and "itemCount" > 0 and visibility <> 'private'
        order by "updatedAt", id limit 50"#;
    let rows = ctx.db.all("emojiPack.pending", sql, &[]).await?;
    let mut ids = Vec::new();
    let mut owners = Vec::new();
    for row in &rows {
        ids.push(row.try_get::<_, String>(0)?);
        owners.push(row.try_get::<_, String>(9)?);
    }
    let people = people::fresh(&ctx, &owners).await?;
    let sql = r#"select "packId", id, name, kind, url, alt, animated from (
            select *, row_number() over (partition by "packId" order by position, id) as n
            from emoji_pack_item where "packId" = any($1)) i
        where n <= 24 order by "packId", position, id"#;
    let mut items: HashMap<String, Vec<PackItem>> = HashMap::new();
    for row in ctx.db.all("emojiPackItem.preview", sql, &[&ids]).await? {
        items.entry(row.try_get(0)?).or_default().push(PackItem {
            id: row.try_get(1)?,
            name: row.try_get(2)?,
            kind: row.try_get(3)?,
            url: row.try_get(4)?,
            alt: row.try_get(5)?,
            animated: row.try_get(6)?,
        });
    }
    let mut packs = Vec::new();
    for ((row, id), owner) in rows.iter().zip(ids).zip(owners) {
        packs.push(Pack {
            slug: row.try_get(1)?,
            name: row.try_get(2)?,
            description: row.try_get(3)?,
            kind: row.try_get(4)?,
            visibility: row.try_get(5)?,
            item_count: row.try_get(6)?,
            created_at: row.try_get(7)?,
            updated_at: row.try_get(8)?,
            owner: people.get(&owner).cloned().ok_or_else(|| Fail::broke("an owner is not there"))?,
            items: items.remove(&id).unwrap_or_default(),
            id,
        });
    }
    Ok(Json(Packs { packs }))
}

struct Account(String);

impl Input for Account {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.text("userId", 1..=64)?.map(|id| Account(id.to_owned())).ok_or(Invalid::Query)
    }
}

#[derive(Serialize)]
struct Hosts {
    hosts: Vec<Host>,
}

#[derive(Serialize)]
struct Host {
    host: String,
    verified: bool,
    others: Vec<Claimant>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Claimant {
    user_id: String,
    handle: Option<String>,
    name: Option<String>,
    verified: bool,
}

/// `linkHost` of `https://` and the stored host, as `accountsClaimingHost` asks.
fn claimed_host(host: &str) -> Option<String> {
    let address = if host.contains("://") { host.to_owned() } else { format!("https://{host}") };
    let parsed = url::Url::parse(&address).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let lower = parsed.host_str()?.to_lowercase();
    let host = lower.strip_prefix("www.").unwrap_or(&lower);
    Some(js::head(host, 255).to_owned()).filter(|host| !host.is_empty())
}

async fn claims(ctx: Ctx, Account(account): Account) -> Result<Json<Hosts>, Fail> {
    let sql = r#"select host, "verifiedAt" is not null from profile_link where "userId" = $1 and host is not null
        order by "verifiedAt" desc nulls last, "createdAt", id limit 50"#;
    let mut own: Vec<(String, bool)> = Vec::new();
    for row in ctx.db.all("profileLink.own", sql, &[&account]).await? {
        let (host, verified): (String, bool) = (row.try_get(0)?, row.try_get(1)?);
        if host.is_empty() {
            continue;
        }
        match own.iter_mut().find(|(known, _)| *known == host) {
            Some((_, known)) => *known |= verified,
            None => own.push((host, verified)),
        }
    }
    own.truncate(10);
    let sql = r#"select l."userId", u.handle, u.name, l."verifiedAt" is not null from profile_link l
        join "user" u on u.id = l."userId" where l.host = $1
        order by l."verifiedAt" desc nulls last, l."createdAt", l.id limit 11"#;
    let mut hosts = Vec::new();
    for (host, verified) in own {
        let mut others: Vec<Claimant> = Vec::new();
        if let Some(normal) = claimed_host(&host) {
            for row in ctx.db.all("profileLink.claiming", sql, &[&normal]).await? {
                let user_id: String = row.try_get(0)?;
                if user_id == account || others.iter().any(|other| other.user_id == user_id) || others.len() == 10 {
                    continue;
                }
                others.push(Claimant {
                    user_id,
                    handle: row.try_get(1)?,
                    name: row.try_get(2)?,
                    verified: row.try_get(3)?,
                });
            }
        }
        hosts.push(Host { host, verified, others });
    }
    Ok(Json(Hosts { hosts }))
}

struct NewPrompt {
    text: String,
    day: Option<String>,
}

/// `^\d{4}-\d{2}-\d{2}$`.
fn day_shaped(day: &str) -> bool {
    day.len() == 10
        && day.bytes().enumerate().all(|(at, b)| if at == 4 || at == 7 { b == b'-' } else { b.is_ascii_digit() })
}

impl Input for NewPrompt {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let day = fields.maybe("dayKey", |day| day.as_str().filter(|day| day_shaped(day)).ok_or(No))?;
        Ok(NewPrompt { text: fields.must("text", trimmed(8..=280))?.to_owned(), day: day.map(str::to_owned) })
    }
}

/// `isValidDayKey`: a day that the calendar has.
fn real_day(day: &str) -> bool {
    let part = |range: std::ops::Range<usize>| day.get(range).and_then(|part| part.parse::<u32>().ok());
    let (Some(year), Some(month), Some(date)) = (part(0..4), part(5..7), part(8..10)) else { return false };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    (1..=days).contains(&date)
}

fn today() -> String {
    At::now().to_string().chars().take(10).collect()
}

#[derive(Serialize)]
struct Made {
    id: String,
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn add_prompt(ctx: Ctx, new: NewPrompt) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let taken = || Reply::error(409, "That day already has a prompt");
    if let Some(day) = &new.day {
        if !real_day(day) {
            return Ok(Reply::error(400, "Invalid date"));
        }
        if *day < today() {
            return Ok(Reply::error(400, "Pick today or a future day"));
        }
        let sql = r#"select id from qotd_prompt where "dayKey" = $1"#;
        if ctx.db.one("qotdPrompt.byDay", sql, &[day]).await?.is_some() {
            return Ok(taken());
        }
    }
    let sql = r#"select count(*) from qotd_prompt where "dayKey" is null"#;
    let row = ctx.db.one("qotdPrompt.queued", sql, &[]).await?;
    if row.map(|row| row.try_get::<_, i64>(0)).transpose()?.unwrap_or(0) >= 365 {
        return Ok(Reply::error(400, "The queue is full"));
    }
    let id = id::cuid();
    let sql = r#"insert into qotd_prompt (id, text, "dayKey", "createdById") values ($1, $2, $3, $4)
        on conflict ("dayKey") do nothing returning id"#;
    if ctx.db.one("qotdPrompt.create", sql, &[&id, &new.text, &new.day, me]).await?.is_none() {
        return Ok(taken());
    }
    ctx.cache.drop_prefix("qotd:").await;
    Ok(Reply::json(&Made { id })?.status(StatusCode::CREATED))
}

async fn remove_prompt(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    let sql = r#"select "dayKey" from qotd_prompt where id = $1"#;
    let Some(row) = ctx.db.one("qotdPrompt.byId", sql, &[&id]).await? else {
        return Ok(Reply::error(404, "Not found"));
    };
    let day: Option<String> = row.try_get(0)?;
    if day.is_some_and(|day| !day.is_empty() && day <= today()) {
        return Ok(Reply::error(409, "That prompt has already run"));
    }
    let sql = "delete from qotd_prompt where id = $1 returning id";
    if ctx.db.all("qotdPrompt.delete", sql, &[&id]).await?.is_empty() {
        return Err(Fail::broke("a prompt that was there is gone"));
    }
    ctx.cache.drop_prefix("qotd:").await;
    Reply::json(&Done { ok: true })
}

struct PackDecision {
    approve: bool,
    reason: Option<String>,
    version: Option<At>,
}

impl Input for PackDecision {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = crate::valid::object(given.body)?;
        let approve = fields.must("action", crate::valid::one_of(&["approve", "remove"]))? == "approve";
        let reason = fields.maybe("reason", crate::valid::trimmed(0..=500))?.map(str::to_owned);
        let version = fields.maybe("version", |value| {
            let text = value.as_str().filter(|text| super::saves::is_datetime(text));
            text.and_then(At::parse).ok_or(crate::valid::No)
        })?;
        Ok(PackDecision { approve, reason, version })
    }
}

#[derive(serde::Serialize)]
struct Passed {
    ok: bool,
    status: &'static str,
}

#[derive(serde::Serialize)]
struct Passed409 {
    error: &'static str,
    status: String,
}

/// `moderatePack`: a compare-and-set, so a decision that lost a race changes nothing.
async fn decide_pack(ctx: Ctx, PackDecision { approve, reason, version }: PackDecision) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let named = ctx.param("id").to_owned();
    let sql = r#"select id, slug, name, "ownerId", status::text from emoji_pack where id = $1 or slug = $1 limit 1"#;
    let Some(pack) = ctx.db.one("emojiPack.byIdOrSlug", sql, &[&named]).await? else {
        return Ok(Reply::error(404, "Pack not found."));
    };
    let (id, slug, name, owner): (String, String, String, String) =
        (pack.try_get(0)?, pack.try_get(1)?, pack.try_get(2)?, pack.try_get(3)?);
    let next = if approve { "APPROVED" } else { "REMOVED" };
    let mut sql = crate::db::Sql::new(r#"update emoji_pack set "updatedAt" = "#);
    let now = sql.arg(At::now());
    let which = sql.arg(id.clone());
    let state = if approve { r#"status = 'PENDING' and "itemCount" > 0"# } else { "status in ('PENDING', 'APPROVED')" };
    sql.push(&format!("{now}, status = '{next}' where id = {which} and {state}"));
    if let Some(version) = version {
        let version = sql.arg(version);
        sql.push(&format!(r#" and "updatedAt" = {version}"#));
    }
    sql.push(" returning id");
    if sql.all(&ctx.db, "emojiPack.moderate").await?.is_empty() {
        let sql = "select status::text from emoji_pack where id = $1";
        let current = ctx.db.one("emojiPack.status", sql, &[&id]).await?;
        let status = match current {
            Some(row) => row.try_get(0)?,
            None => pack.try_get(4)?,
        };
        let error = "This pack was already decided or changed since it was loaded.";
        return Ok(Reply::json(&Passed409 { error, status })?.status(http::StatusCode::CONFLICT));
    }
    let note = reason.filter(|reason| !reason.is_empty());
    let detail = note.as_ref().map_or_else(|| slug.clone(), |note| format!("{slug}: {note}"));
    let action = if approve { "emoji-pack.approve" } else { "emoji-pack.remove" };
    log_action(&ctx, &me, action, "emoji-pack", &id, Some(&detail)).await;
    let preview = match (approve, &note) {
        (true, _) => Preview::key("emoji-pack-approved", vec![("pack", name.into())]),
        (false, Some(note)) => {
            Preview::key("emoji-pack-removed-note", vec![("pack", name.into()), ("note", note.as_str().into())])
        }
        (false, None) => Preview::key("emoji-pack-removed", vec![("pack", name.into())]),
    };
    let notice = Notice {
        entity: Some(("emoji-pack", &id)),
        preview,
        link: Some("/emoji-packs"),
        ..Notice::new(&owner, Type::System)
    };
    notify::create(&ctx.app, &notice).await;
    Reply::json(&Passed { ok: true, status: next })
}
