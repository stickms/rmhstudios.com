//! Banning and unbanning (`admin.users.$id.ban.server.ts`), and a member's appeal of a strike.

use std::sync::LazyLock;

use http::Method;
use serde::Serialize;

use super::admin::log_action;
use super::admin_actions::drop_boards;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY, Json};
use crate::limit::{Limit, Limiter, WRITE};
use crate::notify::{self, Notice, Preview, Type};
use crate::reply::Reply;
use crate::valid::{boolean, integer, object, text};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/admin/users/$id/ban", ban)
            .for_whom(Who::Admin)
            .limit(WRITE.by_member())
            .empty_body(),
        endpoint(Method::POST, "/api/account/strikes/$id/appeal", appeal)
            .banned_too()
            // Node's handler reads the body itself, after its limit, with no bound of its own.
            .most_body(16 << 20),
    ]
}

struct Ban {
    unban: bool,
    reason: Option<String>,
    days: Option<i64>,
}

impl Input for Ban {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = object(given.body)?;
        Ok(Ban {
            unban: body.maybe("unban", boolean)?.unwrap_or(false),
            reason: body.maybe("reason", text(0..=500))?.map(str::to_owned),
            days: body.nullable("durationDays", integer(1..=3650))?.flatten(),
        })
    }
}

#[derive(Serialize)]
struct Banned {
    success: bool,
    banned: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    until: Option<At>,
}

/// 9999-12-31, which is as good as for ever.
const FOR_EVER: i64 = 253_402_214_400_000;

async fn ban(ctx: Ctx, asked: Ban) -> Result<Reply, Fail> {
    let admin = ctx.me()?.id.clone();
    let user = ctx.param("id");
    if user == admin {
        return Ok(Reply::error(400, "You cannot ban yourself"));
    }
    let sql = r#"select "isAdmin", "banReason" from "user" where id = $1"#;
    let Some(target) = ctx.db.one("user.banTarget", sql, &[&user]).await? else {
        return Ok(Reply::error(404, "User not found"));
    };
    let gone = || Ok(Reply::error(409, "This account has been deleted"));
    let reason: Option<String> = target.try_get(1)?;
    if reason.as_deref() == Some("account_deleted") || user == "deleted-user" {
        return gone();
    }
    if target.try_get::<_, bool>(0)? {
        return Ok(Reply::error(400, "Cannot ban an admin"));
    }
    let now = At::now();
    let until = (!asked.unban).then(|| asked.days.map_or(At(FOR_EVER), |days| now.plus(days * DAY)));
    let reason = if asked.unban { None } else { asked.reason.clone() };
    let sql = r#"update "user" set "bannedUntil" = $2, "banReason" = $3, "updatedAt" = $4 where id = $1
        and ("banReason" is null or "banReason" <> 'account_deleted') returning 1"#;
    if ctx.db.all("user.ban", sql, &[&user, &until, &reason, &now]).await?.is_empty() {
        return gone();
    }
    let Some(until) = until else {
        drop_boards(&ctx, user).await;
        log_action(&ctx, &admin, "user.unban", "user", user, None).await;
        return Reply::json(&Banned { success: true, banned: false, until: None });
    };
    // Each is tried whatever became of the one before, as Node catches them.
    if ctx.db.all("session.ofUser", r#"delete from session where "userId" = $1"#, &[&user]).await.is_err() {
        crate::metrics::error("ban", "the sessions stayed", None);
    }
    if end_grants(&ctx, user).await.is_err() {
        crate::metrics::error("ban", "could not end app sign-ins", None);
    }
    drop_boards(&ctx, user).await;
    let days = asked.days.map_or_else(|| "permanent".to_owned(), |days| days.to_string());
    let detail = format!("{days} — {}", asked.reason.as_deref().unwrap_or(""));
    let detail = js::head(&detail, 500);
    log_action(&ctx, &admin, "user.ban", "user", user, Some(detail)).await;
    Reply::json(&Banned { success: true, banned: true, until: Some(until) })
}

/// `endAllGrants`: every sign-in to an app, at once.
async fn end_grants(ctx: &Ctx, user: &str) -> Result<(), Fail> {
    let tx = ctx.db.begin().await?;
    for table in ["oauth_access_token", "oauth_refresh_token", "oauth_consent"] {
        let sql = format!(r#"delete from {table} where "userId" = $1"#);
        tx.all("oauth.endGrants", &sql, &[&user]).await?;
    }
    tx.commit().await
}

/// The text of the appeal. The handler reads it itself, after its own limit.
struct Appeal(Json);

impl Input for Appeal {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Appeal(given.body.clone()))
    }
}

/// Node's `withRateLimit` counts in the process's own memory.
static APPEALS: LazyLock<Limiter> =
    LazyLock::new(|| Limiter::new(None, std::env::var("RATE_LIMIT_MULTIPLIER").ok().as_deref()));

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Appealed {
    success: bool,
    appeal_status: &'static str,
}

async fn appeal(ctx: Ctx, Appeal(body): Appeal) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let strike = ctx.param("id");
    let often = Limit::new("appeal", 5.0, 60 * 60 * 1000);
    if let Some(refused) = APPEALS.check(&often, &format!("u:{me}")).await {
        return Ok(refused);
    }
    let words = object(&body)
        .ok()
        .and_then(|body| body.get("text"))
        .and_then(Json::as_str)
        .map(js::trim)
        .filter(|words| (20..=2000).contains(&js::points(words)));
    let Some(words) = words else {
        return Ok(Reply::error(400, "Your appeal must be between 20 and 2000 characters."));
    };
    let sql = r#"select "createdAt", "appealStatus"::text from user_strike where id = $1 and "userId" = $2"#;
    let Some(row) = ctx.db.one("userStrike.mine", sql, &[&strike, &me]).await? else {
        return Ok(Reply::error(404, "Strike not found"));
    };
    let again = || Ok(Reply::error(409, "This strike has already been appealed."));
    if row.try_get::<_, String>(1)? != "NONE" {
        return again();
    }
    let now = At::now();
    if now.0 - row.try_get::<_, At>(0)?.0 > 30 * DAY {
        return Ok(Reply::error(409, "Appeals close 30 days after a strike is issued."));
    }
    let sql = r#"update user_strike set "appealStatus" = 'PENDING', "appealText" = $3, "appealedAt" = $4
        where id = $1 and "userId" = $2 and "appealStatus" = 'NONE' returning 1"#;
    if ctx.db.all("userStrike.appeal", sql, &[&strike, &me, &words, &now]).await?.is_empty() {
        return again();
    }
    // `notifyAdminsOfReview`. A failure is logged by `create` and the appeal stands.
    match ctx.db.all("user.admins", r#"select id from "user" where "isAdmin""#, &[]).await {
        Ok(admins) => {
            for admin in admins {
                let admin: String = admin.try_get(0)?;
                let notice = Notice {
                    entity: Some(("admin-review", "appeals")),
                    preview: Preview::key("admin-review-appeal", Vec::new()),
                    link: Some("/admin/appeals"),
                    dedupe_unread: true,
                    ..Notice::new(&admin, Type::System)
                };
                notify::create(&ctx.app, &notice).await;
            }
        }
        Err(_) => crate::metrics::error("admin-review", "failed to notify admins", None),
    }
    Reply::json(&Appealed { success: true, appeal_status: "PENDING" })
}
