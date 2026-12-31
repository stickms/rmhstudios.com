//! Mail through Resend (`lib/email/send.server.ts`), and the delivery log that keeps one message from reaching a member
//! twice (`sendOnce` in `lib/email/deliveries.server.ts`). Sending never fails what it tells of. What a mail says is the
//! caller's.

use std::collections::BTreeMap;
use std::time::Duration;

use bytes::Bytes;
use http::Request;
use http_body_util::{BodyExt, Full};
use serde::Serialize;

use crate::App;
use crate::fail::Fail;
use crate::js::{self, At};

const DEFAULT_FROM: &str = "RMH Studios <noreply@rmhstudios.com>";
/// What Resend takes in one batch.
pub const BATCH_LIMIT: usize = 100;

#[derive(Clone, Debug, Default)]
pub struct Mail<'a> {
    pub to: &'a str,
    pub subject: &'a str,
    /// Inline styles only: mail clients drop style sheets.
    pub html: &'a str,
    pub text: Option<&'a str>,
    /// Such as `List-Unsubscribe`.
    pub headers: Option<&'a BTreeMap<String, String>>,
}

#[derive(Serialize)]
struct Message<'a> {
    from: &'a str,
    to: [&'a str; 1],
    subject: &'a str,
    html: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    headers: Option<&'a BTreeMap<String, String>>,
}

/// A stand-in address of a provider that shares none. Mail to it would bounce to nowhere.
fn placeholder(to: &str) -> bool {
    js::trim(to).to_lowercase().ends_with(".placeholder.invalid")
}

fn set(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

fn service() -> String {
    // A fake on this machine, in a debug build alone.
    #[cfg(debug_assertions)]
    if let Some(fake) = set("WEB_RS_MAIL_FAKE").filter(|fake| fake.starts_with("http://127.0.0.1:")) {
        return fake;
    }
    "https://api.resend.com".to_owned()
}

fn message<'a>(from: &'a str, mail: &Mail<'a>) -> Message<'a> {
    Message {
        from,
        to: [mail.to],
        subject: mail.subject,
        html: mail.html,
        text: mail.text.filter(|text| !text.is_empty()),
        headers: mail.headers,
    }
}

async fn post<T: Serialize>(path: &str, key: &str, body: &T, patience: Duration) -> Result<(), String> {
    let request = Request::post(format!("{}{path}", service()))
        .header("authorization", format!("Bearer {key}"))
        .header("content-type", "application/json")
        .body(Full::new(Bytes::from(js::stringify(body).map_err(|e| e.to_string())?)))
        .map_err(|e| e.to_string())?;
    let response = crate::outbound::send(request, patience).await.map_err(|fail| format!("{fail:?}"))?;
    let status = response.status();
    if status.is_success() {
        return Ok(());
    }
    // Resend says why in the body: without it a refused mail is a number.
    let reason = tokio::time::timeout(patience, response.into_body().collect()).await;
    let reason = reason.ok().and_then(Result::ok).map(|body| body.to_bytes()).unwrap_or_default();
    let reason = js::Json::parse(&reason);
    let part = |name: &str| reason.as_ref().and_then(|r| r.get(name)).and_then(js::Json::as_str);
    let why: Vec<&str> = [part("name"), part("message")].into_iter().flatten().collect();
    Err(format!("Resend HTTP {} {}", status.as_u16(), js::head(&why.join(": "), 300)))
}

/// `sendEmail`. True when the message was accepted, or only logged where no `RESEND_API_KEY` is set.
pub async fn send(mail: &Mail<'_>) -> bool {
    if placeholder(mail.to) {
        return false;
    }
    let Some(key) = set("RESEND_API_KEY") else {
        eprintln!("[api] email (dev, not sent) subject={:?}", mail.subject);
        return true;
    };
    let from = set("EMAIL_FROM").or_else(|| set("RESEND_FROM_EMAIL")).unwrap_or_else(|| DEFAULT_FROM.to_owned());
    post("/emails", &key, &message(&from, mail), Duration::from_secs(10))
        .await
        .inspect_err(|why| eprintln!("[api] email: {why}"))
        .is_ok()
}

/// `sendEmailBatch`: at most `BATCH_LIMIT`, one answer for each in order.
pub async fn send_batch(mails: &[Mail<'_>]) -> Vec<bool> {
    let mut results = vec![false; mails.len()];
    let routable: Vec<usize> = (0..mails.len()).filter(|i| !placeholder(mails[*i].to)).collect();
    if routable.is_empty() || mails.len() > BATCH_LIMIT {
        return results;
    }
    if let Some(key) = set("RESEND_API_KEY") {
        let from = set("EMAIL_FROM").or_else(|| set("RESEND_FROM_EMAIL")).unwrap_or_else(|| DEFAULT_FROM.to_owned());
        let body: Vec<Message<'_>> = routable.iter().map(|i| message(&from, &mails[*i])).collect();
        if let Err(why) = post("/emails/batch", &key, &body, Duration::from_secs(30)).await {
            eprintln!("[api] email batch: {why}");
            return results;
        }
    }
    for i in routable {
        results[i] = true;
    }
    results
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    Campaign,
    Service,
    Security,
    Digest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sent {
    Sent,
    Duplicate,
    Throttled,
    Failed,
}

async fn once(app: &App, user: &str, kind: Delivery, dedupe: &str, mail: &Mail<'_>) -> Result<Sent, Fail> {
    if kind == Delivery::Security {
        // Each alert is of its own event, but a burst of them is not a burst of mail.
        let since = At::now().plus(-3_600_000);
        let recent = app
            .db
            .all(
                "emailDelivery.recent",
                r#"select 1 from email_delivery where "userId" = $1 and kind = 'security' and "createdAt" > $2"#,
                &[&user, &since],
            )
            .await?;
        if recent.len() >= 5 {
            return Ok(Sent::Throttled);
        }
    }
    let name = match kind {
        Delivery::Campaign => "campaign",
        Delivery::Service => "service",
        Delivery::Security => "security",
        Delivery::Digest => "digest",
    };
    let claimed = app
        .db
        .all(
            "emailDelivery.claim",
            r#"insert into email_delivery ("userId", kind, "dedupeKey", "campaignId") values ($1, $2, $3, null)
               on conflict ("userId", "dedupeKey") do nothing returning "userId""#,
            &[&user, &name, &dedupe],
        )
        .await?;
    if claimed.is_empty() {
        return Ok(Sent::Duplicate);
    }
    if send(mail).await {
        return Ok(Sent::Sent);
    }
    // Not received, so not recorded as received.
    let release = r#"delete from email_delivery where "userId" = $1 and "dedupeKey" = $2"#;
    app.db.all("emailDelivery.release", release, &[&user, &dedupe]).await?;
    Ok(Sent::Failed)
}

/// `sendOnce`: at most once per member and `dedupe`. For mail the member did not ask for in that moment.
pub async fn send_once(app: &App, user: &str, kind: Delivery, dedupe: &str, mail: &Mail<'_>) -> Sent {
    once(app, user, kind, dedupe, mail).await.unwrap_or_else(|error| {
        eprintln!("[api] email: sendOnce failed: {error:?}");
        Sent::Failed
    })
}
