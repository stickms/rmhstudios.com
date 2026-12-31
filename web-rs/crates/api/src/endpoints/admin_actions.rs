//! What an admin does to an account that tells its owner: a strike (`lib/moderation/strikes.server.ts`), a timeout and
//! its lifting (`restrictions.server.ts`), the answer to a removal review and turning a webhook off or on again.

use http::Method;
use serde::Serialize;

use super::admin::{log_action, record_action};
use super::admin_webhooks;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, DAY};
use crate::limit::WRITE;
use crate::notify::{self, Notice, Preview, Type};
use crate::reply::Reply;
use crate::valid::{No, integer, object, one_of, text, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/admin/users/$id/strike", strike)
            .for_whom(Who::Admin)
            .limit(WRITE.by_member())
            .empty_body(),
        endpoint(Method::POST, "/api/admin/users/$id/restrictions", restrict)
            .for_whom(Who::Admin)
            .limit(WRITE.by_member()),
        endpoint(Method::DELETE, "/api/admin/restrictions/$id", unrestrict)
            .for_whom(Who::Admin)
            .limit(WRITE.by_member()),
        endpoint(Method::POST, "/api/admin/removal-reviews/$id", decide).for_whom(Who::Admin).limit(WRITE.by_member()),
        endpoint(Method::PATCH, "/api/admin/webhooks/$id", webhook).for_whom(Who::Admin).limit(WRITE),
    ]
}

const ACCOUNT_STATUS: &str = "/settings/account-status";

struct NewStrike {
    reason: String,
    days: Option<i64>,
    entity_type: Option<String>,
    entity_id: Option<String>,
}

impl Input for NewStrike {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = object(given.body)?;
        Ok(NewStrike {
            reason: body.must("reason", text(1..=500))?.to_owned(),
            days: body.maybe("expiresDays", integer(1..=365))?,
            entity_type: body.maybe("entityType", text(0..=32))?.map(str::to_owned),
            entity_id: body.maybe("entityId", text(0..=64))?.map(str::to_owned),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Struck {
    success: bool,
    active_strikes: i64,
    auto_banned: bool,
}

/// `dropLearnerBoardCaches`: today's and yesterday's boards of RMH Music, and the member's friends.
pub(crate) async fn drop_boards(ctx: &Ctx, member: &str) {
    let now = At::now();
    for at in [now, now.plus(-DAY)] {
        let date: String = at.to_string().chars().take(10).collect();
        let key = format!("rmhmusic:board:{date}");
        if let Some(redis) = &ctx.redis {
            redis.incr_by(&format!("{key}:gen"), 1, std::time::Duration::from_millis(3 * DAY as u64)).await;
        }
        ctx.cache.drop_key(&key).await;
    }
    ctx.cache.drop_key(&format!("rmhmusic:friends:{member}")).await;
}

/// `issueStrike` without its notice: the row, the audit, and the week's ban of a third active strike.
pub(super) async fn issue_strike(
    ctx: &Ctx,
    admin: &str,
    user: &str,
    reason: &str,
    days: Option<i64>,
    entity_type: Option<&str>,
    entity_id: Option<&str>,
) -> Result<(String, i64, bool), Fail> {
    let strike = id::cuid();
    let expires = days.map(|days| At::now().plus(days * DAY));
    let sql = r#"insert into user_strike (id, "userId", "adminId", reason, "expiresAt", "entityType", "entityId")
        values ($1, $2, $3, $4, $5, $6, $7)"#;
    let args: [&dyn crate::db::Arg; 7] = [&strike, &user, &admin, &reason, &expires, &entity_type, &entity_id];
    ctx.db.all("userStrike.create", sql, &args).await?;
    log_action(ctx, admin, "user.strike", "user", user, Some(reason)).await;
    let now = At::now();
    let sql = r#"select count(*) from user_strike where "userId" = $1 and "appealStatus"::text <> 'OVERTURNED'
        and ("expiresAt" is null or "expiresAt" > $2)"#;
    let counted = ctx.db.one("userStrike.active", sql, &[&user, &now]).await?;
    let active: i64 = counted.ok_or_else(|| Fail::broke("no count"))?.try_get(0)?;
    let mut auto_banned = false;
    if active >= 3 {
        let now = At::now();
        let until = now.plus(7 * DAY);
        // Only ever longer, and never over a deleted account's mark.
        let sql = r#"update "user" set "bannedUntil" = $2, "banReason" = 'Reached 3 strikes', "updatedAt" = $3
            where id = $1 and ("bannedUntil" is null or "bannedUntil" < $2)
            and ("banReason" is null or "banReason" <> 'account_deleted') returning 1"#;
        if !ctx.db.all("user.autoban", sql, &[&user, &until, &now]).await?.is_empty() {
            let sql = r#"delete from session where "userId" = $1"#;
            if ctx.db.all("session.ofUser", sql, &[&user]).await.is_err() {
                crate::metrics::error("autoban", "the sessions stayed", None);
            }
            drop_boards(ctx, user).await;
            log_action(ctx, admin, "user.autoban", "user", user, Some("3 strikes")).await;
            auto_banned = true;
        }
    }
    Ok((strike, active, auto_banned))
}

/// `issueStrike`: the third active strike bans for a week.
async fn strike(ctx: Ctx, new: NewStrike) -> Result<Reply, Fail> {
    let admin = ctx.me()?.id.clone();
    let user = ctx.param("id");
    let sql = r#"select "banReason" from "user" where id = $1"#;
    let Some(target) = ctx.db.one("user.banReason", sql, &[&user]).await? else {
        return Ok(Reply::error(404, "User not found"));
    };
    let ban_reason: Option<String> = target.try_get(0)?;
    if ban_reason.as_deref() == Some("account_deleted") || user == "deleted-user" {
        return Ok(Reply::error(409, "This account has been deleted"));
    }
    let (strike, active, auto_banned) =
        issue_strike(&ctx, &admin, user, &new.reason, new.days, new.entity_type.as_deref(), new.entity_id.as_deref())
            .await?;
    let notice = Notice {
        entity: Some(("strike", &strike)),
        link: Some(ACCOUNT_STATUS),
        preview: Preview::key("strike-warning", vec![("reason", new.reason.as_str().into())]),
        ..Notice::new(user, Type::System)
    };
    notify::create(&ctx.app, &notice).await;
    Reply::json(&Struck { success: true, active_strikes: active, auto_banned })
}

const FEATURES: [&str; 7] = ["post", "comment", "message", "community", "space", "vibe", "persona"];

/// `FEATURE_LABELS`.
fn label(feature: &str) -> Option<&'static str> {
    const LABELS: [&str; 7] = [
        "Posting",
        "Replying",
        "Messages and chats",
        "Creating communities",
        "Hosting spaces",
        "Building vibes",
        "Creating personas",
    ];
    FEATURES.iter().position(|known| *known == feature).map(|at| LABELS[at])
}

struct Timeout {
    feature: &'static str,
    reason: String,
    days: Option<i64>,
}

impl Input for Timeout {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        // `invalid` answers with the first thing Zod found, in its words.
        let said = |text: &str| Invalid::Saying(Box::new(Reply::error(400, text)));
        let Some(body) = given.body.as_object() else {
            return Err(said(&zod_type("object", Some(given.body))));
        };
        let field = |name: &str| body.iter().find(|(known, _)| known == name).map(|(_, value)| value);
        let feature = field("feature").and_then(|value| one_of(&FEATURES)(value).ok()).ok_or_else(|| {
            said(
                "Invalid option: expected one of \"post\"|\"comment\"|\"message\"|\"community\"|\"space\"|\"vibe\"|\"persona\"",
            )
        })?;
        let reason = match field("reason") {
            Some(value) if value.as_str().is_some() => {
                let reason = js::trim(value.as_str().unwrap_or_default());
                match js::points(reason) {
                    0 => return Err(said("A reason is required")),
                    1..=500 => reason.to_owned(),
                    _ => return Err(said("Too big: expected string to have <=500 characters")),
                }
            }
            other => return Err(said(&zod_type("string", other))),
        };
        let days = match field("durationDays") {
            Some(value) if value.is_null() => None,
            Some(value) => match value.as_f64() {
                None => return Err(said(&zod_type("number", Some(value)))),
                Some(n) if !n.is_finite() => return Err(said(&zod_type("number", Some(value)))),
                Some(n) if n.fract() != 0.0 => return Err(said("Invalid input: expected int, received number")),
                Some(n) if n < 1.0 => return Err(said("Too small: expected number to be >=1")),
                Some(n) if n > 3650.0 => return Err(said("Too big: expected number to be <=3650")),
                Some(n) => Some(n as i64),
            },
            None => return Err(said(&zod_type("number", None))),
        };
        Ok(Timeout { feature, reason, days })
    }
}

fn zod_type(wanted: &str, got: Option<&js::Json>) -> String {
    let got = match got {
        None => "undefined",
        Some(js::Json::Null) => "null",
        Some(js::Json::Bool(_)) => "boolean",
        Some(js::Json::Number(n)) if n.is_finite() => "number",
        Some(js::Json::Number(_)) => "Infinity",
        Some(js::Json::String(_)) => "string",
        Some(js::Json::Array(_)) => "array",
        Some(js::Json::Object(_)) => "object",
    };
    format!("Invalid input: expected {wanted}, received {got}")
}

/// `toView`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Restriction {
    id: String,
    feature: &'static str,
    reason: String,
    created_at: At,
    expires_at: Option<At>,
    lifted_at: Option<At>,
    active: bool,
}

#[derive(Serialize)]
struct Restricted {
    success: bool,
    restriction: Restriction,
}

/// `restrictFeature`: the row, the audit and the notice, with no look at who it is.
pub(super) async fn restrict_feature(
    ctx: &Ctx,
    admin: &str,
    user: &str,
    feature: &str,
    reason: &str,
    days: Option<i64>,
) -> Result<(String, At, Option<At>), Fail> {
    let row = id::cuid();
    let expires = days.map(|days| At::now().plus(days * DAY));
    let sql = r#"insert into feature_restriction (id, "userId", "adminId", feature, reason, "expiresAt")
        values ($1, $2, $3, $4, $5, $6) returning "createdAt""#;
    let args: [&dyn crate::db::Arg; 6] = [&row, &user, &admin, &feature, &reason, &expires];
    let made = ctx.db.one("featureRestriction.create", sql, &args).await?;
    let created_at: At = made.ok_or_else(|| Fail::broke("no row"))?.try_get(0)?;
    ctx.cache.drop_key(&format!("feature-restrictions:{user}")).await;
    let span = days.map_or_else(|| "permanent".to_owned(), |days| days.to_string());
    let detail = format!("{} {span} — {}", feature, reason);
    log_action(ctx, admin, "user.restrict", "user", user, Some(&detail)).await;
    let label = label(feature).unwrap_or_default();
    let ends = expires.map(|at| at.to_string());
    let preview = match &ends {
        Some(ends) => Preview::key(
            "restriction-until",
            vec![("label", label.into()), ("endsAt", ends.as_str().into()), ("reason", reason.into())],
        ),
        None => Preview::key("restriction-permanent", vec![("label", label.into()), ("reason", reason.into())]),
    };
    let notice = Notice {
        entity: Some(("moderation", &row)),
        link: Some(ACCOUNT_STATUS),
        preview,
        ..Notice::new(user, Type::System)
    };
    notify::create(&ctx.app, &notice).await;
    Ok((row, created_at, expires))
}

async fn restrict(ctx: Ctx, new: Timeout) -> Result<Reply, Fail> {
    let admin = ctx.me()?.id.clone();
    let user = ctx.param("id");
    if user == admin {
        return Ok(Reply::error(400, "You cannot restrict yourself"));
    }
    let sql = r#"select "isAdmin", "banReason" from "user" where id = $1"#;
    let Some(target) = ctx.db.one("user.restrictTarget", sql, &[&user]).await? else {
        return Ok(Reply::error(404, "User not found"));
    };
    let ban_reason: Option<String> = target.try_get(1)?;
    if ban_reason.as_deref() == Some("account_deleted") || user == "deleted-user" {
        return Ok(Reply::error(409, "This account has been deleted"));
    }
    if target.try_get::<_, bool>(0)? {
        return Ok(Reply::error(400, "Cannot restrict an admin"));
    }
    let (row, created_at, expires) = restrict_feature(&ctx, &admin, user, new.feature, &new.reason, new.days).await?;
    let active = expires.is_none_or(|until| until > At::now());
    Reply::json(&Restricted {
        success: true,
        restriction: Restriction {
            id: row,
            feature: new.feature,
            reason: new.reason,
            created_at,
            expires_at: expires,
            lifted_at: None,
            active,
        },
    })
}

#[derive(Serialize)]
struct Lifted {
    success: bool,
    lifted: bool,
}

async fn unrestrict(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let admin = ctx.me()?.id.clone();
    let restriction = ctx.param("id");
    let sql = r#"select "userId", feature from feature_restriction where id = $1"#;
    let Some(row) = ctx.db.one("featureRestriction.byId", sql, &[&restriction]).await? else {
        return Ok(Reply::error(404, "Not found"));
    };
    let user: String = row.try_get(0)?;
    let feature: String = row.try_get(1)?;
    let now = At::now();
    let sql = r#"update feature_restriction set "liftedAt" = $2, "liftedById" = $3
        where id = $1 and "liftedAt" is null returning 1"#;
    let done = !ctx.db.all("featureRestriction.lift", sql, &[&restriction, &now, &admin]).await?.is_empty();
    ctx.cache.drop_key(&format!("feature-restrictions:{user}")).await;
    if done {
        log_action(&ctx, &admin, "user.unrestrict", "user", &user, Some(&feature)).await;
        if let Some(label) = label(&feature) {
            let lower = label.to_lowercase();
            let notice = Notice {
                entity: Some(("moderation", restriction)),
                link: Some(ACCOUNT_STATUS),
                preview: Preview::key("restriction-lifted", vec![("label", lower.as_str().into())]),
                ..Notice::new(&user, Type::System)
            };
            notify::create(&ctx.app, &notice).await;
        }
    }
    Reply::json(&Lifted { success: true, lifted: done })
}

struct Decision(&'static str);

impl Input for Decision {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Decision(object(given.body)?.must("action", one_of(&["uphold", "restore"]))?))
    }
}

/// `restoreRemovedItem`: the table of each kind that can come back, and whether it keeps `updatedAt`.
fn restorable(kind: &str) -> Option<(&'static str, bool)> {
    Some(match kind {
        "study-deck" => ("flashcard_deck", true),
        "persona" => ("ai_persona", true),
        "home-listing" => ("home_listing", true),
        "rmhbox-pack" => ("rmhbox_pack", false),
        "game-review" => ("game_review", true),
        "game-guide" => ("game_guide", true),
        "achievement-tip" => ("achievement_tip", false),
        "tf2-hud" => ("tf2_hud", true),
        "tf2-loadout" => ("tf2_loadout", true),
        "versecraft-seed" => ("versecraft_seed_listing", false),
        "deadlock-build" => ("deadlock_build", true),
        _ => return None,
    })
}

#[derive(Serialize)]
struct Decided {
    success: bool,
    outcome: &'static str,
}

async fn decide(ctx: Ctx, Decision(action): Decision) -> Result<Reply, Fail> {
    let admin = ctx.me()?.id.clone();
    let removal = ctx.param("id");
    let not_found = || Reply::code(404, "NOT_FOUND", "That doesn't exist (or was removed)");
    let conflict = || Reply::code(409, "CONFLICT", "Someone else changed this first");
    let sql = r#"select "authorId", "entityType", "entityId", reversible, "reviewRequestedAt" is not null,
        "reviewDecidedAt" is not null from content_removal where id = $1"#;
    let Some(row) = ctx.db.one("contentRemoval.byId", sql, &[&removal]).await? else { return Ok(not_found()) };
    let author: String = row.try_get(0)?;
    let kind: String = row.try_get(1)?;
    let entity: String = row.try_get(2)?;
    if !row.try_get::<_, bool>(4)? {
        return Ok(not_found());
    }
    if row.try_get::<_, bool>(5)? {
        return Ok(conflict());
    }
    let restoring = action == "restore";
    if restoring && !row.try_get::<_, bool>(3)? {
        return Ok(Reply::code(400, "INVALID_INPUT", "Check the form and try again"));
    }
    let outcome = if restoring { "restored" } else { "upheld" };
    let now = At::now();
    let tx = ctx.db.begin().await?;
    let sql = r#"update content_removal set "reviewDecidedAt" = $2, "reviewOutcome" = $3, "reviewedById" = $4
        where id = $1 and "reviewRequestedAt" is not null and "reviewDecidedAt" is null returning 1"#;
    if tx.all("contentRemoval.decide", sql, &[&removal, &now, &outcome, &admin]).await?.is_empty() {
        return Ok(conflict());
    }
    if let Some((table, stamped)) = restorable(&kind).filter(|_| restoring) {
        let set = match (kind.as_str(), stamped) {
            ("rmhbox-pack", _) => r#""moderatedAt" = null, "autoHiddenAt" = null"#,
            _ => r#""moderatedAt" = null"#,
        };
        if stamped {
            let sql =
                format!(r#"update {table} set {set}, "updatedAt" = $2 where id = $1 and "moderatedAt" is not null"#);
            tx.all("contentRemoval.restore", &sql, &[&entity, &now]).await?;
        } else {
            let sql = format!(r#"update {table} set {set} where id = $1 and "moderatedAt" is not null"#);
            tx.all("contentRemoval.restore", &sql, &[&entity]).await?;
        }
    }
    record_action(
        &tx,
        &admin,
        &format!("removal-review.{action}"),
        &kind,
        &entity,
        Some(&format!("removal {removal}")),
    )
    .await?;
    tx.commit().await?;
    if restoring && kind == "game-review" {
        let sql = r#"select "gameId" from game_review where id = $1"#;
        if let Some(row) = ctx.db.one("gameReview.game", sql, &[&entity]).await? {
            let game: String = row.try_get(0)?;
            ctx.cache.drop_key(&format!("game-rating:{game}")).await;
        }
    }
    let key = if restoring { "removal-review-restored" } else { "removal-review-upheld" };
    let notice = Notice {
        entity: Some(("moderation", removal)),
        link: Some(ACCOUNT_STATUS),
        preview: Preview::key(key, vec![("kind", kind.as_str().into())]),
        ..Notice::new(&author, Type::System)
    };
    notify::create(&ctx.app, &notice).await;
    Reply::json(&Decided { success: true, outcome })
}

/// `{ disable: { reason } | null }`.
struct Switch(Option<String>);

impl Input for Switch {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let disable = object(given.body)?.get("disable").ok_or(No)?;
        if disable.is_null() {
            return Ok(Switch(None));
        }
        Ok(Switch(Some(object(disable)?.must("reason", trimmed(3..=300))?.to_owned())))
    }
}

#[derive(Serialize)]
struct Changed {
    webhook: admin_webhooks::Hook,
}

async fn webhook(ctx: Ctx, Switch(reason): Switch) -> Result<Reply, Fail> {
    let admin = ctx.me()?.id.clone();
    let hook = ctx.param("id");
    let now = At::now();
    let missing = || Ok(Reply::error(404, "Webhook not found"));
    let tx = ctx.db.begin().await?;
    let sql = r#"select "userId", url from webhook_endpoint where id = $1"#;
    let Some(found) = tx.one("webhookEndpoint.owner", sql, &[&hook]).await? else { return missing() };
    let owner: String = found.try_get(0)?;
    let url: String = found.try_get(1)?;
    let shown = admin_webhooks::redact_url(&url).unwrap_or_else(|| "webhook".to_owned());
    if let Some(reason) = &reason {
        let sql = r#"update webhook_endpoint set "adminDisabledAt" = $2, "adminDisabledReason" = $3,
            "adminDisabledById" = $4, enabled = false, "updatedAt" = $2 where id = $1 and "adminDisabledAt" is null
            returning 1"#;
        if tx.all("webhookEndpoint.disable", sql, &[&hook, &now, reason, &admin]).await?.is_empty() {
            return Ok(Reply::error(409, "This webhook is already turned off by an admin."));
        }
        let sql = r#"update webhook_delivery set status = 'FAILED', error = 'endpoint disabled by an admin'
            where "endpointId" = $1 and status = 'PENDING'"#;
        tx.all("webhookDelivery.cancel", sql, &[&hook]).await?;
        let detail = format!("{shown}: {reason}");
        record_action(&tx, &admin, "webhook.admin_disable", "webhook_endpoint", hook, Some(&detail)).await?;
    } else {
        let sql = r#"update webhook_endpoint set "adminDisabledAt" = null, "adminDisabledReason" = null,
            "adminDisabledById" = null, "updatedAt" = $2 where id = $1 and "adminDisabledAt" is not null returning 1"#;
        if tx.all("webhookEndpoint.lift", sql, &[&hook, &now]).await?.is_empty() {
            return Ok(Reply::error(409, "This webhook is not turned off by an admin."));
        }
        record_action(&tx, &admin, "webhook.admin_lift", "webhook_endpoint", hook, Some(&shown)).await?;
    }
    tx.commit().await?;
    if let Some(reason) = &reason {
        let host = admin_webhooks::host_of(&url);
        let notice = Notice {
            entity: Some(("webhook-admin-disabled", hook)),
            link: Some("/developer/webhooks"),
            preview: Preview::key(
                "webhook-admin-disabled",
                vec![("host", host.as_str().into()), ("reason", reason.as_str().into())],
            ),
            ..Notice::new(&owner, Type::System)
        };
        notify::create(&ctx.app, &notice).await;
    }
    let sql = format!("{} where w.id = $1", admin_webhooks::SELECT);
    let rows = ctx.db.all("webhookEndpoint.one", &sql, &[&hook]).await?;
    match admin_webhooks::hooks(&ctx, &rows).await?.pop() {
        Some(webhook) => Reply::json(&Changed { webhook }),
        None => missing(),
    }
}
