//! A member's small doors: the flags that are on for them (`lib/flags`), whom they have blocked, the pile-on guard
//! (`lib/safety/pile-on.server.ts`) and the free month (`promo.free-month.server.ts`).

use std::sync::LazyLock;

use http::{Method, header};
use serde::ser::SerializeMap;
use serde::{Deserialize, Serialize, Serializer};
use sha2::{Digest, Sha256};

use crate::cache::Keep;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::entitle::{self, Tier};
use crate::fail::Fail;
use crate::id;
use crate::js::{At, DAY};
use crate::limit::{Limit, Limiter, READ, WRITE};
use crate::reply::Reply;
use crate::valid::{object, one_of, text};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/flags", flags).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/moderation/block", blocked),
        endpoint(Method::GET, "/api/safety/pile-on", guard).limit(READ),
        endpoint(Method::POST, "/api/safety/pile-on", change_guard).limit(WRITE),
        endpoint(Method::GET, "/api/promo/free-month", offer).for_whom(Who::Anybody),
        endpoint(Method::POST, "/api/promo/free-month", claim),
    ]
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Flag {
    key: String,
    enabled: bool,
    percent: i32,
    allow: Vec<String>,
    deny: Vec<String>,
}

/// `explainFlag`: whether it is on for this reader.
fn on(flag: &Flag, member: Option<&str>) -> bool {
    if !flag.enabled {
        return false;
    }
    if let Some(member) = member {
        if flag.deny.iter().any(|denied| denied == member) {
            return false;
        }
        if flag.allow.iter().any(|allowed| allowed == member) {
            return true;
        }
    }
    let percent = flag.percent.clamp(0, 100);
    if percent >= 100 {
        return true;
    }
    member.is_some_and(|member| {
        let digest = Sha256::digest(format!("{}:{member}", flag.key).as_bytes());
        let bucket = u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]) % 100;
        (bucket as i64) < i64::from(percent)
    })
}

struct Flags(Vec<(String, bool)>);

impl Serialize for Flags {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (name, value) in &self.0 {
            map.serialize_entry(name, value)?;
        }
        map.end()
    }
}

#[derive(Serialize)]
struct Evaluated {
    flags: Flags,
}

async fn flags(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let load = async || {
        let sql = r#"select key, enabled, "rolloutPercent", coalesce("allowUserIds", '{}')::text[],
            coalesce("denyUserIds", '{}')::text[] from feature_flag"#;
        let rows = ctx.db.all("featureFlag.all", sql, &[]).await?;
        rows.iter()
            .map(|row| {
                Ok(Flag {
                    key: row.try_get(0)?,
                    enabled: row.try_get(1)?,
                    percent: row.try_get(2)?,
                    allow: row.try_get(3)?,
                    deny: row.try_get(4)?,
                })
            })
            .collect::<Result<Vec<_>, Fail>>()
    };
    // Node keeps them for 15 seconds in each process.
    let kept = ctx.cache.get("web-rs:feature-flags", Keep::ms(15_000).here(), load).await?;
    let member = ctx.member().map(|user| user.id.as_str());
    let flags = Flags(kept.iter().map(|flag| (flag.key.clone(), on(flag, member))).collect());
    Ok(Reply::json(&Evaluated { flags })?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize)]
struct Blocked {
    blocked: Vec<String>,
}

async fn blocked(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let sql = r#"select "blockedId" from user_block where "blockerId" = $1 order by "createdAt" desc"#;
    let rows = ctx.db.all("userBlock.mine", sql, &[&me]).await?;
    let blocked = rows.iter().map(|row| row.try_get(0)).collect::<Result<_, _>>()?;
    Reply::json(&Blocked { blocked })
}

struct Guard {
    author: String,
    previous: String,
    status: String,
    expires_at: Option<At>,
}

/// `getGuard`: the guard of a post, if it is the reader's.
async fn guard_of(ctx: &Ctx, post: &str, member: &str) -> Result<Option<Guard>, Fail> {
    let sql = r#"select "authorId", "previousControl"::text, status, "expiresAt" from pile_on_guard
        where "postId" = $1"#;
    let Some(row) = ctx.db.one("pileOnGuard.byPost", sql, &[&post]).await? else { return Ok(None) };
    let guard = Guard {
        author: row.try_get(0)?,
        previous: row.try_get(1)?,
        status: row.try_get(2)?,
        expires_at: row.try_get(3)?,
    };
    Ok(Some(guard).filter(|guard| guard.author == member))
}

struct Post(String);

impl Input for Post {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Post(given.query.text("post", 1..=40)?.ok_or(Invalid::Query)?.to_owned()))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Standing<'a> {
    status: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    expires_at: Option<Option<At>>,
}

async fn guard(ctx: Ctx, Post(post): Post) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let Some(guard) = guard_of(&ctx, &post, &me).await? else { return Ok(Reply::error(404, "Not found")) };
    Reply::json(&Standing { status: &guard.status, expires_at: Some(guard.expires_at) })
}

struct Change {
    post: String,
    action: &'static str,
}

impl Input for Change {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = object(given.body)?;
        Ok(Change {
            post: body.must("postId", text(1..=40))?.to_owned(),
            action: body.must("action", one_of(&["accept", "dismiss", "undo"]))?,
        })
    }
}

async fn change_guard(ctx: Ctx, Change { post, action }: Change) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let guard = guard_of(&ctx, &post, &me).await?;
    if action == "accept" {
        let nothing = || Ok(Reply::error(409, "Nothing to accept"));
        if guard.is_none_or(|guard| guard.status != "OFFERED") {
            return nothing();
        }
        let expires_at = At::now().plus(DAY);
        let tx = ctx.db.begin().await?;
        let sql = r#"update pile_on_guard set status = 'ACTIVE', "expiresAt" = $2
            where "postId" = $1 and status = 'OFFERED' returning 1"#;
        if tx.all("pileOnGuard.accept", sql, &[&post, &expires_at]).await?.is_empty() {
            return nothing();
        }
        let sql = r#"update rmheet set "replyControl" = 'FOLLOWING', "updatedAt" = $2 where id = $1 returning 1"#;
        let now = At::now();
        if tx.all("rMHark.limit", sql, &[&post, &now]).await?.is_empty() {
            return Err(Fail::broke("the post is not there"));
        }
        tx.commit().await?;
        return Reply::json(&Standing { status: "ACTIVE", expires_at: Some(Some(expires_at)) });
    }
    let nothing = || Ok(Reply::error(409, "Nothing to change"));
    let wanted = if action == "dismiss" { "OFFERED" } else { "ACTIVE" };
    let Some(guard) = guard.filter(|guard| guard.status == wanted) else { return nothing() };
    if action == "dismiss" {
        let sql = r#"update pile_on_guard set status = 'DISMISSED' where "postId" = $1 and status = 'OFFERED'
            returning 1"#;
        if ctx.db.all("pileOnGuard.dismiss", sql, &[&post]).await?.is_empty() {
            return nothing();
        }
        return Reply::json(&Standing { status: "DISMISSED", expires_at: None });
    }
    let tx = ctx.db.begin().await?;
    let sql = r#"update pile_on_guard set status = 'REVERTED' where "postId" = $1 and status = 'ACTIVE' returning 1"#;
    if tx.all("pileOnGuard.revert", sql, &[&post]).await?.is_empty() {
        return nothing();
    }
    let sql = r#"update rmheet set "replyControl" = $2::text::"RMHarkReplyControl", "updatedAt" = $3
        where id = $1 and "replyControl" = 'FOLLOWING'"#;
    let now = At::now();
    tx.all("rMHark.unlimit", sql, &[&post, &guard.previous, &now]).await?;
    tx.commit().await?;
    Reply::json(&Standing { status: "REVERTED", expires_at: None })
}

/// Node's `rateLimit` inside this handler counts in the process's own memory.
static OFTEN: LazyLock<Limiter> =
    LazyLock::new(|| Limiter::new(None, std::env::var("RATE_LIMIT_MULTIPLIER").ok().as_deref()));

const PROMO: &str = "free_month_pro_2026";

#[derive(Serialize)]
struct Offer {
    eligible: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    tier: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    months: Option<u8>,
}

async fn offer(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let Some(user) = ctx.member() else {
        return Reply::json(&Offer { eligible: false, tier: None, months: None });
    };
    let sql = r#"select id from promo_claim where "userId" = $1 and promo = $2"#;
    let claimed = ctx.db.one("promoClaim.mine", sql, &[&user.id, &PROMO]).await?.is_some();
    let free = entitle::tier(&ctx, &user.id).await? == Tier::Free;
    Reply::json(&Offer { eligible: free && !claimed, tier: Some("pro"), months: Some(1) })
}

#[derive(Serialize)]
struct Claimed {
    success: bool,
    tier: &'static str,
    months: u8,
}

async fn claim(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let often = Limit::new("promo-claim", 10.0, 60_000);
    if OFTEN.check(&often, &crate::client_ip::limited(&ctx.ip())).await.is_some() {
        return Ok(Reply::error(429, "Too many requests"));
    }
    if entitle::tier(&ctx, &me).await? != Tier::Free {
        return Ok(Reply::error(400, "You already have an active membership."));
    }
    let expires_at = At::now().plus(30 * DAY);
    let tx = ctx.db.begin().await?;
    let sql = r#"insert into promo_claim (id, "userId", promo) values ($1, $2, $3)"#;
    match tx.all("promoClaim.create", sql, &[&id::cuid(), &me, &PROMO]).await {
        Ok(_) => {}
        Err(fail) if fail.is_unique_violation() => {
            return Ok(Reply::error(409, "You have already claimed this offer."));
        }
        Err(fail) => return Err(fail),
    }
    let sql = r#"insert into gift_membership (id, "userId", "gifterId", tier, "expiresAt")
        values ($1, $2, null, 'pro', $3)"#;
    tx.all("giftMembership.create", sql, &[&id::cuid(), &me, &expires_at]).await?;
    tx.commit().await?;
    ctx.cache.drop_key(&format!("entitlements:tier:{me}")).await;
    Reply::json(&Claimed { success: true, tier: "pro", months: 1 })
}
