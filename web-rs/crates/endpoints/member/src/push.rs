//! A browser's push subscription (`lib/push`). The button pressed on a notification (`/api/push/action`) likes and
//! follows as the site does everywhere, and stays Node's.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use http::{Method, header};
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At, Json as Any};
use crate::limit::Limit;
use crate::reply::{Json, Reply};
use crate::valid::{No, object, text};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/push/public-key", public_key).for_whom(Who::Unasked),
        endpoint(Method::POST, "/api/push/subscribe", subscribe).limit(Limit::new("push-subscribe", 10.0, 60_000)),
        // Turning notifications off stays open to a banned member.
        endpoint(Method::DELETE, "/api/push/subscribe", unsubscribe).banned_too(),
    ]
}

fn set(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

/// The public key, where `web-push` would take the three settings (`pushConfigured`).
fn configured() -> Option<String> {
    let key = |name: &str, length: usize| {
        set(name).filter(|key| URL_SAFE_NO_PAD.decode(key).is_ok_and(|bytes| bytes.len() == length))
    };
    let subject = set("VAPID_SUBJECT").unwrap_or_else(|| "mailto:admin@rmhstudios.com".to_owned());
    let subject = url::Url::parse(&subject).ok()?;
    let usable = ["https", "mailto"].contains(&subject.scheme());
    key("VAPID_PRIVATE_KEY", 32).filter(|_| usable).and(key("VAPID_PUBLIC_KEY", 65))
}

#[derive(Serialize)]
struct PublicKey {
    key: String,
}

async fn public_key(_: Ctx, (): ()) -> Result<Reply, Fail> {
    match configured() {
        Some(key) => Ok(Reply::json(&PublicKey { key })?.header(header::CACHE_CONTROL, "public, max-age=3600")),
        None => Ok(Reply::error(404, "Push not configured")),
    }
}

/// `z.string().url().max(1024)`: what is kept is the text trimmed, without tabs and line ends.
fn address(value: &Any) -> Result<String, No> {
    let trimmed = js::trim(value.as_str().ok_or(No)?);
    url::Url::parse(trimmed).map_err(|_| No)?;
    let kept: String = trimmed.chars().filter(|c| !matches!(c, '\t' | '\n' | '\r')).collect();
    if js::points(&kept) <= 1024 { Ok(kept) } else { Err(No) }
}

/// Only a browser's own push service: the server connects to whatever this names (`lib/push/push-endpoint.ts`).
fn is_push_service(endpoint: &str) -> bool {
    let Ok(url) = url::Url::parse(endpoint) else { return false };
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some_and(|p| !p.is_empty())
    {
        return false;
    }
    let host = url.host_str().unwrap_or_default().to_lowercase();
    ["fcm.googleapis.com", "updates.push.services.mozilla.com", "web.push.apple.com"].contains(&host.as_str())
        || [".push.services.mozilla.com", ".notify.windows.com", ".push.apple.com"]
            .iter()
            .any(|suffix| host.ends_with(suffix))
}

struct Subscription {
    endpoint: String,
    p256dh: String,
    auth: String,
}

impl Input for Subscription {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let read = || -> Result<Subscription, No> {
            let fields = object(given.body)?;
            let endpoint = fields.must("endpoint", address)?;
            let keys = object(fields.get("keys").ok_or(No)?)?;
            let subscription = Subscription {
                p256dh: keys.must("p256dh", text(1..=512))?.to_owned(),
                auth: keys.must("auth", text(1..=512))?.to_owned(),
                endpoint,
            };
            if is_push_service(&subscription.endpoint) { Ok(subscription) } else { Err(No) }
        };
        read().map_err(|_| Invalid::Saying(Box::new(Reply::error(400, "Invalid subscription"))))
    }
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

/// How many one account may hold: every notification goes to all of them.
const MOST: i64 = 10;

async fn subscribe(ctx: Ctx, new: Subscription) -> Result<Json<Success>, Fail> {
    let me = &ctx.me()?.id;
    let agent = ctx.header("user-agent").map(|agent| js::head(&agent, 255).to_owned());
    let tx = ctx.db.begin().await?;
    let sql = r#"insert into push_subscription (id, "userId", endpoint, p256dh, auth, "userAgent", "createdAt")
        values ($1, $2, $3, $4, $5, $6, $7)
        on conflict (endpoint) do update set "userId" = $2, p256dh = $4, auth = $5"#;
    let (id, now) = (cuid(), At::now());
    tx.all("pushSubscription.upsert", sql, &[&id, me, &new.endpoint, &new.p256dh, &new.auth, &agent, &now]).await?;
    // This one and the newest others stay.
    let sql = r#"select id from push_subscription where "userId" = $1 and endpoint <> $2
        order by "createdAt" desc, id offset $3"#;
    let mut over: Vec<String> = Vec::new();
    for row in &tx.all("pushSubscription.overflow", sql, &[me, &new.endpoint, &(MOST - 1)]).await? {
        over.push(row.try_get(0)?);
    }
    if !over.is_empty() {
        tx.all("pushSubscription.prune", "delete from push_subscription where id = any($1)", &[&over]).await?;
    }
    tx.commit().await?;
    Ok(Json(Success { success: true }))
}

struct Unsubscribe(String);

impl Input for Unsubscribe {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Unsubscribe(object(given.body)?.must("endpoint", address)?))
    }
}

async fn unsubscribe(ctx: Ctx, Unsubscribe(endpoint): Unsubscribe) -> Result<Json<Success>, Fail> {
    let sql = r#"delete from push_subscription where endpoint = $1 and "userId" = $2"#;
    ctx.db.all("pushSubscription.remove", sql, &[&endpoint, &ctx.me()?.id]).await?;
    Ok(Json(Success { success: true }))
}
