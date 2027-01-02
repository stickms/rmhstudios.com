//! What a member reads and ends of their own account: the apps signed in with it, their standing with the moderators
//! and what asking for its deletion would pause. Whose it is comes from the session alone.

use http::{Method, header};
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, endpoint};
use crate::fail::Fail;
use crate::js::{At, DAY};
use crate::limit::{READ, WRITE};
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/account/apps", apps).limit(READ),
        endpoint(Method::DELETE, "/api/account/apps/$clientId", end_app).limit(WRITE).banned_too(),
        endpoint(Method::GET, "/api/account/standing", standing).limit(READ.by_member()),
        endpoint(Method::GET, "/api/account/delete/preview", preview).limit(READ),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct App {
    client_id: String,
    name: String,
    since: At,
}

#[derive(Serialize)]
struct Apps {
    apps: Vec<App>,
}

async fn apps(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select "clientId", "createdAt" from oauth_consent where "userId" = $1
        order by "createdAt" desc, id"#;
    let mut apps = Vec::new();
    for row in ctx.db.all("oauthConsent.own", sql, &[&ctx.me()?.id]).await? {
        let client_id: String = row.try_get(0)?;
        let name = ctx.build.oauth_apps.get(&client_id).unwrap_or(&client_id).clone();
        apps.push(App { name, since: row.try_get(1)?, client_id });
    }
    Reply::json(&Apps { apps })
}

#[derive(Serialize)]
struct Ended {
    ok: bool,
}

async fn end_app(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let app = ctx.param("clientId");
    let tx = ctx.db.begin().await?;
    for sql in [
        r#"delete from oauth_access_token where "userId" = $1 and "clientId" = $2"#,
        r#"delete from oauth_refresh_token where "userId" = $1 and "clientId" = $2"#,
        r#"delete from oauth_consent where "userId" = $1 and "clientId" = $2"#,
    ] {
        tx.all("oauthGrants.end", sql, &[me, &app]).await?;
    }
    tx.commit().await?;
    Reply::json(&Ended { ok: true })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Strike {
    id: String,
    reason: String,
    created_at: At,
    expires_at: Option<At>,
    active: bool,
    entity_type: Option<String>,
    entity_id: Option<String>,
    appeal_status: String,
    appeal_text: Option<String>,
    appealed_at: Option<At>,
    appeal_note: Option<String>,
    decided_at: Option<At>,
    can_appeal: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Restriction {
    id: String,
    feature: String,
    reason: String,
    created_at: At,
    expires_at: Option<At>,
    lifted_at: Option<At>,
    active: bool,
}

/// `RESTRICTABLE_FEATURES`.
const FEATURES: [&str; 7] = ["post", "comment", "message", "community", "space", "vibe", "persona"];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Standing {
    level: &'static str,
    active_strikes: usize,
    total_strikes: usize,
    auto_ban_threshold: usize,
    appeal_window_days: i64,
    banned: bool,
    banned_until: Option<At>,
    ban_reason: Option<String>,
    strikes: Vec<Strike>,
    restrictions: Vec<Restriction>,
}

/// Active strikes needed for the automatic ban, and how long one may be appealed.
const AUTO_BAN: usize = 3;
const APPEAL_DAYS: i64 = 30;

async fn standing(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let now = At::now();
    let user = async {
        let sql = r#"select "bannedUntil", "banReason" from "user" where id = $1"#;
        ctx.db.one("user.ban", sql, &[me]).await
    };
    let strikes = async {
        let sql = r#"select id, reason::text, "createdAt", "expiresAt", "entityType"::text, "entityId",
            "appealStatus"::text, "appealText", "appealedAt", "appealNote", "decidedAt", "acknowledgedAt" is null
            from user_strike where "userId" = $1 order by "createdAt" desc, id limit 100"#;
        ctx.db.all("userStrike.standing", sql, &[me]).await
    };
    let restrictions = async {
        let sql = r#"select id, feature, reason, "createdAt", "expiresAt", "liftedAt" from feature_restriction
            where "userId" = $1 order by "createdAt" desc, id limit 100"#;
        ctx.db.all("featureRestriction.own", sql, &[me]).await
    };
    let (user, rows, restricted) = tokio::try_join!(user, strikes, restrictions)?;

    let (until, reason): (Option<At>, Option<String>) = match &user {
        Some(row) => (row.try_get(0)?, row.try_get(1)?),
        None => (None, None),
    };
    let banned = until.is_some_and(|until| until > now);

    let mut strikes = Vec::new();
    let mut unseen: Vec<String> = Vec::new();
    for row in &rows {
        let id: String = row.try_get(0)?;
        let created: At = row.try_get(2)?;
        let expires: Option<At> = row.try_get(3)?;
        let appeal: String = row.try_get(6)?;
        if row.try_get(11)? {
            unseen.push(id.clone());
        }
        strikes.push(Strike {
            reason: row.try_get(1)?,
            created_at: created,
            expires_at: expires,
            active: expires.is_none_or(|at| at > now) && appeal != "OVERTURNED",
            entity_type: row.try_get(4)?,
            entity_id: row.try_get(5)?,
            appeal_text: row.try_get(7)?,
            appealed_at: row.try_get(8)?,
            appeal_note: row.try_get(9)?,
            decided_at: row.try_get(10)?,
            can_appeal: appeal == "NONE" && now.0 - created.0 <= APPEAL_DAYS * DAY,
            appeal_status: appeal,
            id,
        });
    }
    if !unseen.is_empty() {
        let sql = r#"update user_strike set "acknowledgedAt" = $2 where id = any($1)"#;
        // Best effort: a failure here must not blank the page.
        drop(ctx.db.all("userStrike.acknowledge", sql, &[&unseen, &now]).await);
    }

    let mut restrictions = Vec::new();
    for row in &restricted {
        let feature: String = row.try_get(1)?;
        if !FEATURES.contains(&feature.as_str()) {
            continue;
        }
        let expires: Option<At> = row.try_get(4)?;
        let lifted: Option<At> = row.try_get(5)?;
        restrictions.push(Restriction {
            id: row.try_get(0)?,
            reason: row.try_get(2)?,
            created_at: row.try_get(3)?,
            expires_at: expires,
            lifted_at: lifted,
            active: lifted.is_none() && expires.is_none_or(|at| at > now),
            feature,
        });
    }
    restrictions.sort_by_key(|restriction| !restriction.active);

    let active_strikes = strikes.iter().filter(|strike| strike.active).count();
    let level = match active_strikes {
        _ if banned => "RESTRICTED",
        n if n >= AUTO_BAN => "RESTRICTED",
        n if n == AUTO_BAN - 1 => "AT_RISK",
        0 => "GOOD",
        _ => "WARNED",
    };
    let body = Standing {
        level,
        active_strikes,
        total_strikes: strikes.len(),
        auto_ban_threshold: AUTO_BAN,
        appeal_window_days: APPEAL_DAYS,
        banned,
        banned_until: until.filter(|_| banned),
        ban_reason: reason.filter(|_| banned),
        strikes,
        restrictions,
    };
    Ok(Reply::json(&body)?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Membership {
    plan: String,
    period_end: Option<At>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Preview {
    api_keys: i64,
    webhooks: i64,
    scheduled_posts: i64,
    subscriptions: Vec<Membership>,
}

async fn preview(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select
        (select count(*) from developer_api_key where "userId" = $1 and "revokedAt" is null and "suspendedAt" is null),
        (select count(*) from webhook_endpoint where "userId" = $1 and enabled),
        (select count(*) from scheduled_post
            where "userId" = $1 and "publishedId" is null and "scheduledAt" is not null)"#;
    let counts = ctx.db.one("deletion.counts", sql, &[me]).await?.ok_or_else(|| Fail::broke("no counts"))?;
    let sql = r#"select plan, "periodEnd" from "Subscription" where "referenceId" = $1
        and status in ('active', 'trialing', 'past_due')
        and ("cancelAtPeriodEnd" is null or "cancelAtPeriodEnd" = false) order by "periodEnd", id limit 10"#;
    let mut subscriptions = Vec::new();
    for row in ctx.db.all("subscription.live", sql, &[me]).await? {
        subscriptions.push(Membership { plan: row.try_get(0)?, period_end: row.try_get(1)? });
    }
    Reply::json(&Preview {
        api_keys: counts.try_get(0)?,
        webhooks: counts.try_get(1)?,
        scheduled_posts: counts.try_get(2)?,
        subscriptions,
    })
}
