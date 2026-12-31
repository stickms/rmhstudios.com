//! What an admin changes of an account: a handle, the verified and admin marks (`lib/admin/api/admin.users.server.ts`,
//! `lib/handles/history.server.ts`), and securing an account that somebody else may have got into
//! (`lib/admin/secure-account.server.ts`).

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use http::{Method, header};
use serde::Serialize;

use super::admin::{log_action, record_action};
use crate::cache::display_key;
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json as Any};
use crate::limit::{Limit, WRITE};
use crate::mail::{self, Delivery, Mail};
use crate::notify::{self, Category, Notice, Preview, Type};
use crate::reply::Reply;
use crate::valid;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::PATCH, "/api/admin/users", update).for_whom(Who::Admin).limit(WRITE.by_member()),
        endpoint(Method::POST, "/api/admin/users/$id/secure", secure).for_whom(Who::Admin).limit(Limit::new(
            "admin-secure",
            10.0,
            60_000,
        )),
    ]
}

/// `RESERVED_HANDLES` (`lib/handle.ts`).
const RESERVED_HANDLES: [&str; 33] = [
    "admin",
    "api",
    "auth",
    "login",
    "signup",
    "register",
    "settings",
    "profile",
    "post",
    "messages",
    "notifications",
    "search",
    "explore",
    "help",
    "about",
    "terms",
    "privacy",
    "support",
    "feedback",
    "rmh",
    "rmhstudios",
    "mod",
    "moderator",
    "system",
    "null",
    "undefined",
    "home",
    "feed",
    "builds",
    "games",
    "blog",
    "research",
    "news",
];

const RECLAIM_BLOCK: i64 = 30 * js::DAY;

/// `handleSchema`: `^[a-z][a-z0-9_]{2,19}$`, and not reserved.
fn is_handle(text: &str) -> bool {
    (3..=20).contains(&text.len())
        && text.starts_with(|c: char| c.is_ascii_lowercase())
        && text.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        && !RESERVED_HANDLES.contains(&text)
}

/// `adminUserUpdateSchema`.
struct Change {
    user: String,
    verified: Option<bool>,
    admin: Option<bool>,
    handle: Option<String>,
}

impl Input for Change {
    const BODY: bool = true;

    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let user = fields.must("userId", valid::text(1..=128))?.to_owned();
        let verified = fields.maybe("isVerified", valid::boolean)?;
        let admin = fields.maybe("isAdmin", valid::boolean)?;
        let handle = fields.maybe("handle", |value| value.as_str().filter(|text| is_handle(text)).ok_or(valid::No))?;
        if verified.is_none() && admin.is_none() && handle.is_none() {
            return Err(Invalid::Body);
        }
        Ok(Change { user, verified, admin, handle: handle.map(str::to_owned) })
    }
}

/// `new Response(text, { status })`.
fn said(status: u16, text: &'static str) -> Reply {
    let mut reply = Reply::empty(status).header(header::CONTENT_TYPE, "text/plain;charset=UTF-8");
    reply.body = text.into();
    reply
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Updated {
    id: String,
    name: Option<String>,
    username: Option<String>,
    handle: Option<String>,
    is_verified: bool,
    is_admin: bool,
}

/// `changeHandle` as an admin: no cooldown, and everything else.
async fn change_handle(ctx: &Ctx, member: &str, next: &str) -> Result<(), Fail> {
    let sql = r#"select handle from "user" where id = $1"#;
    let Some(row) = ctx.db.one("user.handle", sql, &[&member]).await? else {
        return Err(Reply::error(404, "Account not found").into());
    };
    let previous: Option<String> = row.try_get(0)?;
    if previous.as_deref() == Some(next) {
        return Ok(());
    }
    // A name somebody else released is still theirs for a while, from an admin too.
    let now = At::now();
    let sql = r#"select "userId", "createdAt" from handle_change where "oldHandle" = $1
        order by "createdAt" desc, id limit 10"#;
    if let Some(latest) = ctx.db.all("handleChange.releases", sql, &[&next]).await?.first() {
        let (owner, at): (String, At) = (latest.try_get(0)?, latest.try_get(1)?);
        if owner != member && now.0 - at.0 < RECLAIM_BLOCK {
            return Err(Reply::error(409, "That handle was released recently and is not available yet").into());
        }
    }
    let taken = || Fail::from(Reply::error(409, "This handle is already taken"));
    let renamed = async {
        let tx = ctx.db.begin().await?;
        let sql = r#"select id from "user" where handle = $1"#;
        if let Some(holder) = tx.one("user.byHandle", sql, &[&next]).await?
            && holder.try_get::<_, String>(0)? != member
        {
            return Err(taken());
        }
        let sql = r#"update "user" set handle = $2, "handleChangedAt" = $3, "updatedAt" = $3 where id = $1
            returning id"#;
        tx.must("user.setHandle", sql, &[&member, &next, &now]).await?;
        // A first handle releases no name.
        if let Some(previous) = previous.as_deref().filter(|previous| !previous.is_empty()) {
            let sql = r#"insert into handle_change (id, "userId", "oldHandle", "newHandle") values ($1, $2, $3, $4)"#;
            tx.all("handleChange.create", sql, &[&id::cuid(), &member, &previous, &next]).await?;
        }
        tx.commit().await
    };
    match renamed.await {
        Err(fail) if fail.is_unique_violation() => return Err(taken()),
        other => other?,
    }
    if let Some(previous) = previous.filter(|previous| !previous.is_empty()) {
        let detail = Any::Object(vec![
            ("oldHandle".to_owned(), Any::String(previous)),
            ("newHandle".to_owned(), Any::String(next.to_owned())),
        ]);
        let sql = r#"insert into security_event ("userId", kind, detail) values ($1, 'handle_changed', $2)"#;
        if let Err(fail) = ctx.db.all("securityEvent.create", sql, &[&member, &detail]).await {
            eprintln!("[api] security log: {fail:?}");
        }
    }
    ctx.cache.drop_key(&display_key(member)).await;
    ctx.cache.drop_key(&format!("{{profile-miss}}:{next}")).await;
    Ok(())
}

async fn update(ctx: Ctx, change: Change) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let user = change.user.as_str();
    if user == me && change.admin == Some(false) {
        return Ok(said(400, "Cannot remove admin privileges from yourself"));
    }
    let sql = r#"select "isAdmin" from "user" where id = $1"#;
    let Some(target) = ctx.db.one("user.isAdmin", sql, &[&user]).await? else {
        return Ok(Reply::error(404, "User not found"));
    };
    if let Some(handle) = &change.handle {
        if target.try_get::<_, bool>(0)? && user != me {
            return Ok(said(403, "Cannot change another admin's handle"));
        }
        change_handle(&ctx, user, handle).await?;
    }
    let mut changed = Vec::new();
    let mut sql = Sql::new(r#"update "user" set "updatedAt" = "#);
    let now = sql.arg(At::now());
    sql.push(&now);
    for (column, value) in [("isVerified", change.verified), ("isAdmin", change.admin)] {
        let Some(value) = value else { continue };
        let value = sql.arg(value);
        sql.push(&format!(r#", "{column}" = {value}"#));
        changed.push(column);
    }
    const RETURNED: &str = r#"id, name, username, handle, "isVerified", "isAdmin""#;
    let row = if changed.is_empty() {
        let sql = format!(r#"select {RETURNED} from "user" where id = $1"#);
        ctx.db.one("user.updated", &sql, &[&user]).await?
    } else {
        let member = sql.arg(user.to_owned());
        sql.push(&format!(" where id = {member} returning {RETURNED}"));
        sql.one(&ctx.db, "user.update").await?
    };
    let row = row.ok_or_else(|| Fail::broke("no row of the member"))?;
    if change.handle.is_some() {
        changed.push("handle");
    }
    log_action(&ctx, &me, "user.update", "User", user, Some(&changed.join(","))).await;
    Reply::json(&Updated {
        id: row.try_get(0)?,
        name: row.try_get(1)?,
        username: row.try_get(2)?,
        handle: row.try_get(3)?,
        is_verified: row.try_get(4)?,
        is_admin: row.try_get(5)?,
    })
}

/// `SECURE_GROUPS`, each with what the member is told of it (`changedList`).
const GROUPS: [(&str, &str); 4] = [
    ("sessions", "signed out of every device"),
    ("tokens", "API keys and RMH Code sign-ins revoked"),
    ("webhooks", "webhooks disabled with new secrets"),
    ("calendar", "calendar link replaced"),
];
const GROUP_NAMES: [&str; 4] = ["sessions", "tokens", "webhooks", "calendar"];

/// `secureAccountBody`.
struct Secure {
    groups: Vec<&'static str>,
    reason: String,
}

impl Input for Secure {
    const BODY: bool = true;

    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let asked = fields.must("groups", valid::array(1..=GROUP_NAMES.len(), valid::one_of(&GROUP_NAMES)))?;
        let mut groups: Vec<&'static str> = Vec::new();
        for group in asked {
            if !groups.contains(&group) {
                groups.push(group);
            }
        }
        let reason = fields.must("reason", valid::trimmed(1..=500))?.to_owned();
        Ok(Secure { groups, reason })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Secured {
    at: At,
    groups: Vec<&'static str>,
    sessions: usize,
    api_keys: usize,
    rmh_code_tokens: usize,
    webhooks: usize,
    calendar_rotated: bool,
}

async fn secure(ctx: Ctx, asked: Secure) -> Result<Reply, Fail> {
    let actor = ctx.me()?.id.clone();
    let member = ctx.param("id").to_owned();
    if member == actor {
        return Ok(Reply::error(400, "Use your own settings to secure your account"));
    }
    let sql = r#"select "isAdmin", "banReason" from "user" where id = $1"#;
    let Some(target) = ctx.db.one("user.secureTarget", sql, &[&member]).await? else {
        return Ok(Reply::error(404, "User not found"));
    };
    let banned_for: Option<String> = target.try_get(1)?;
    if banned_for.as_deref() == Some("account_deleted") || member == "deleted-user" {
        return Ok(Reply::error(409, "This account has been deleted"));
    }
    if target.try_get::<_, bool>(0)? {
        return Ok(Reply::error(403, "Cannot secure an admin account"));
    }
    let has = |group: &str| asked.groups.contains(&group);
    let now = At::now();
    let mut done = Secured {
        at: now,
        groups: asked.groups.clone(),
        sessions: 0,
        api_keys: 0,
        rmh_code_tokens: 0,
        webhooks: 0,
        calendar_rotated: false,
    };

    let tx = ctx.db.begin().await?;
    if has("sessions") {
        let sql = r#"delete from session where "userId" = $1 returning id"#;
        done.sessions = tx.all("session.ofUser", sql, &[&member]).await?.len();
        // A pending password reset would let its holder back in.
        tx.all("verification.ofUser", "delete from verification where value = $1", &[&member]).await?;
        let sql = r#"delete from push_subscription where "userId" = $1"#;
        tx.all("pushSubscription.ofUser", sql, &[&member]).await?;
        for table in ["oauth_access_token", "oauth_refresh_token", "oauth_consent"] {
            let sql = format!(r#"delete from {table} where "userId" = $1"#);
            tx.all("oauth.endGrants", &sql, &[&member]).await?;
        }
    }
    if has("tokens") {
        let sql = r#"update developer_api_key set "revokedAt" = $2 where "userId" = $1 and "revokedAt" is null
            returning id"#;
        done.api_keys = tx.all("developerApiKey.revoke", sql, &[&member, &now]).await?.len();
        let sql = r#"update rmhcode_token set "revokedAt" = $2 where "userId" = $1 and "revokedAt" is null
            returning id"#;
        done.rmh_code_tokens = tx.all("rmhCodeToken.revoke", sql, &[&member, &now]).await?.len();
    }
    if has("webhooks") {
        // Every endpoint gets a fresh secret; only those that were on count as revoked.
        let sql = r#"select id, enabled from webhook_endpoint where "userId" = $1"#;
        for endpoint in tx.all("webhookEndpoint.ofUser", sql, &[&member]).await? {
            let (hook, enabled): (String, bool) = (endpoint.try_get(0)?, endpoint.try_get(1)?);
            let sql = r#"update webhook_endpoint set enabled = false, secret = $2, "previousSecret" = null,
                "previousSecretExpiresAt" = null, "updatedAt" = $3 where id = $1 returning id"#;
            tx.must("webhookEndpoint.disable", sql, &[&hook, &crate::webhooks::secret()?, &now]).await?;
            done.webhooks += usize::from(enabled);
        }
    }
    if has("calendar") {
        let mut bytes = [0u8; 24];
        getrandom::fill(&mut bytes).map_err(Fail::broke)?;
        let token = URL_SAFE_NO_PAD.encode(bytes);
        let sql = r#"update calendar_feed set token = $2, "rotatedAt" = $3 where "userId" = $1 returning id"#;
        done.calendar_rotated = !tx.all("calendarFeed.rotate", sql, &[&member, &token, &now]).await?.is_empty();
    }
    record_action(&tx, &actor, "user.secure_account", "user", &member, Some(&asked.reason)).await?;
    let sql = r#"insert into moderator_note (id, "subjectId", "authorId", body, "updatedAt")
        values ($1, $2, $3, $4, $5)"#;
    let body = format!("Secured account: {}", asked.reason);
    tx.all("moderatorNote.create", sql, &[&id::cuid(), &member, &actor, &body, &now]).await?;
    let sql = r#"insert into security_event ("userId", kind) values ($1, 'account_secured_by_admin')"#;
    tx.all("securityEvent.create", sql, &[&member]).await?;
    tx.commit().await?;

    // What was done stands whether or not the member can be told.
    if let Err(fail) = tell(&ctx, &member, &done).await {
        eprintln!("[api] secure account: notice failed: {fail:?}");
    }
    Reply::json(&done)
}

const PREVIEW: &str = "Staff signed your account out everywhere and revoked its keys.";
const SUBJECT: &str = "Your RMH Studios account was secured";
const CTA: &str = "Review your sign-in methods";
const PAGE: &str = "/settings/security";

/// `notifyMember`. The admin's reason is never in it.
async fn tell(ctx: &Ctx, member: &str, done: &Secured) -> Result<(), Fail> {
    let entity = format!("secured:{}", done.at);
    let notice = Notice {
        category: Some(Category::System),
        entity: Some(("account_secured", &entity)),
        preview: Preview::Text(PREVIEW),
        link: Some(PAGE),
        ..Notice::new(member, Type::System)
    };
    notify::dispatch(&ctx.app, &notice, true).await;
    let sql = r#"select email from "user" where id = $1"#;
    let Some(row) = ctx.db.one("user.email", sql, &[&member]).await? else { return Ok(()) };
    let email: Option<String> = row.try_get(0)?;
    let Some(email) = email.filter(|email| !email.is_empty()) else { return Ok(()) };
    // `canEmail`: a preference that cannot be read does not silence a security notice.
    let sql = r#"select "emailSecurity" from notification_preference where "userId" = $1"#;
    let wanted = match ctx.db.one("notificationPreference.email", sql, &[&member]).await {
        Ok(Some(row)) => row.try_get::<_, Option<bool>>(0)?.unwrap_or(true),
        _ => true,
    };
    if !wanted {
        return Ok(());
    }
    let changed: Vec<&str> =
        GROUPS.iter().filter(|(name, _)| done.groups.contains(name)).map(|(_, said)| *said).collect();
    let body = format!(
        "RMH Studios staff secured your account after a report that it may have been accessed by someone else. \
         What changed: {}. Change your password and remove any passkeys or linked sign-in accounts you do not \
         recognise.",
        changed.join(", ")
    );
    let link = format!("https://rmhstudios.com{PAGE}");
    let html = format!(
        r#"<div style="font-family:system-ui,sans-serif;max-width:520px;margin:0 auto;padding:24px;color:#111"><h1 style="font-size:20px;margin:0 0 12px">{SUBJECT}</h1><p style="line-height:1.5">{body}</p><p><a href="{link}">{CTA}</a></p></div>"#
    );
    let text = format!("{SUBJECT}\n\n{body}\n\n{CTA}: {link}");
    let dedupe = format!("security:secured-by-admin:{}", done.at);
    let mail = Mail { to: &email, subject: SUBJECT, html: &html, text: Some(&text), ..Mail::default() };
    mail::send_once(&ctx.app, member, Delivery::Security, &dedupe, &mail).await;
    Ok(())
}
