//! Outgoing webhooks (`lib/webhooks/emit.server.ts` and `signature.ts`): a row for each delivery, a signed `POST` to the
//! member's endpoint through `safe_fetch`, and the next attempt's time when it fails. The retries (`deliver_due`) are the jobs
//! workers', Node's or `rmh-jobs`, from the same rows. An event never fails what it tells of.

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use futures_util::StreamExt;
use hmac::{Hmac, KeyInit, Mac};
use http::{HeaderMap, HeaderName, HeaderValue, Method};
use serde::Serialize;
use sha2::Sha256;

use crate::App;
use crate::db::Db;
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json};
use crate::safe_fetch::{self, Refused};

const MOST_ATTEMPTS: i32 = 6;
const DISABLED_AFTER: i32 = 20;
const PATIENCE: Duration = Duration::from_secs(10);
/// The wait after each attempt, the first one being 1.
const BACKOFF: [i64; 6] = [0, 60_000, 5 * 60_000, 30 * 60_000, 2 * 3_600_000, 6 * 3_600_000];
/// How long a claimed attempt owns its delivery, so the retries do not send it meanwhile.
const LEASE: i64 = 60_000;

/// `generateWebhookSecret`.
pub fn secret() -> Result<String, Fail> {
    use base64::Engine;
    let mut bytes = [0u8; 24];
    getrandom::fill(&mut bytes).map_err(Fail::broke)?;
    Ok(format!("whsec_{}", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)))
}

/// `signWebhookPayload`: hex of the HMAC over `{timestamp}.{body}`.
pub fn sign(secret: &str, timestamp: i64, body: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("any length is a key");
    mac.update(format!("{timestamp}.").as_bytes());
    mac.update(body);
    mac.finalize().into_bytes().iter().map(|byte| format!("{byte:02x}")).collect()
}

/// `validateWebhookUrl`: what is wrong with an address a member registers, in Node's words. It resolves nothing:
/// `safe_fetch` decides again at every delivery.
pub fn url_error(raw: &str) -> Option<&'static str> {
    let Ok(url) = url::Url::parse(raw) else { return Some("url must be a valid absolute URL.") };
    if url.scheme() != "https" {
        return Some("url must use https.");
    }
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    let second = || host.split('.').nth(1).and_then(|part| part.parse::<u8>().ok());
    let local = matches!(host.as_str(), "localhost" | "0.0.0.0" | "::1")
        || host.ends_with(".local")
        || ["127.", "10.", "192.168.", "169.254."].iter().any(|start| host.starts_with(start))
        || (host.starts_with("172.")
            && host.split('.').count() > 2
            && second().is_some_and(|n| (16..=31).contains(&n)));
    local.then_some("url must not point at a private or local address.")
}

struct Endpoint {
    id: String,
    url: String,
    secret: String,
    failures: i32,
    previous: Option<(String, At)>,
}

/// The status, or why there is none.
async fn post(url: &str, headers: HeaderMap, body: Bytes) -> Result<u16, String> {
    // A receiver on this machine, in a debug build alone.
    #[cfg(debug_assertions)]
    if url.starts_with("http://127.0.0.1:") && std::env::var_os("WEB_RS_WEBHOOK_FAKE").is_some() {
        let mut request = http::Request::post(url).body(http_body_util::Full::new(body)).map_err(|e| e.to_string())?;
        *request.headers_mut() = headers;
        let answer = crate::outbound::send(request, PATIENCE).await.map_err(|fail| format!("{fail:?}"))?;
        return Ok(answer.status().as_u16());
    }
    let options = safe_fetch::Options {
        method: Method::POST,
        headers,
        body,
        timeout: PATIENCE,
        ..safe_fetch::Options::default()
    };
    match safe_fetch::fetch(url, options).await {
        Ok(answer) => Ok(answer.status.as_u16()),
        Err(Refused::Ssrf(why)) => Err(format!("blocked destination: {why}")),
        Err(error) => Err(error.to_string()),
    }
}

/// One attempt, and what came of it. Exactly one of those who try the same attempt claims it and sends.
async fn attempt(db: &Db, delivery: &str, event: &str, body: Bytes, endpoint: &Endpoint, number: i32) {
    let claimed = db
        .all(
            "webhookDelivery.claim",
            r#"update webhook_delivery set attempts = $2, "nextAttemptAt" = $3
               where id = $1 and status = 'PENDING' and attempts = $2 - 1 returning 1"#,
            &[&delivery, &number, &At::now().plus(LEASE)],
        )
        .await;
    match claimed {
        Ok(rows) if !rows.is_empty() => {}
        Ok(_) => return,
        Err(error) => return eprintln!("[api] webhooks: claim failed: {error:?}"),
    }

    let now = At::now();
    let timestamp = now.0 / 1000;
    let mut signature = format!("t={timestamp},v1={}", sign(&endpoint.secret, timestamp, &body));
    if let Some((previous, until)) = &endpoint.previous
        && until.0 > now.0
    {
        signature.push_str(&format!(",v1={}", sign(previous, timestamp, &body)));
    }
    let mut headers = HeaderMap::new();
    for (name, value) in [
        ("content-type", "application/json"),
        ("user-agent", "RMHStudios-Webhooks/1.0"),
        ("x-rmh-event", event),
        ("x-rmh-delivery", delivery),
        ("x-rmh-timestamp", &timestamp.to_string()),
        ("x-rmh-signature", &signature),
    ] {
        if let Ok(value) = HeaderValue::from_str(value) {
            headers.insert(HeaderName::from_static(name), value);
        }
    }
    let outcome = post(&endpoint.url, headers, body).await;
    let took = i32::try_from(At::now().0 - now.0).unwrap_or(i32::MAX);

    let written = match outcome {
        Ok(status @ 200..=299) => delivered(db, delivery, &endpoint.id, number, i32::from(status), took).await,
        outcome => {
            let status = outcome.as_ref().ok().map(|status| i32::from(*status));
            let why = match outcome {
                Ok(status) => format!("HTTP {status}"),
                Err(why) => js::head(&why, 500).to_owned(),
            };
            failed(db, delivery, endpoint, number, status, &why, took).await
        }
    };
    if let Err(error) = written {
        eprintln!("[api] webhooks: the outcome was not written: {error:?}");
    }
}

async fn delivered(db: &Db, delivery: &str, endpoint: &str, number: i32, status: i32, took: i32) -> Result<(), Fail> {
    let tx = db.begin().await?;
    let now = At::now();
    tx.all(
        "webhookDelivery.delivered",
        r#"update webhook_delivery set status = 'DELIVERED', "responseStatus" = $3, "deliveredAt" = $4, error = null,
             "durationMs" = $5 where id = $1 and status = 'PENDING' and attempts = $2"#,
        &[&delivery, &number, &status, &now, &took],
    )
    .await?;
    tx.all(
        "webhookEndpoint.delivered",
        r#"update webhook_endpoint set "failureCount" = 0, "lastDeliveryAt" = $2, "updatedAt" = $2 where id = $1"#,
        &[&endpoint, &now],
    )
    .await?;
    tx.commit().await
}

async fn failed(
    db: &Db,
    delivery: &str,
    endpoint: &Endpoint,
    number: i32,
    status: Option<i32>,
    why: &str,
    took: i32,
) -> Result<(), Fail> {
    let wait = BACKOFF[usize::try_from(number).unwrap_or(0).min(BACKOFF.len() - 1)];
    let state = if number >= MOST_ATTEMPTS { "FAILED" } else { "PENDING" };
    db.all(
        "webhookDelivery.failed",
        r#"update webhook_delivery set status = $3::text::"WebhookDeliveryStatus", "responseStatus" = $4,
                 "durationMs" = $5, error = $6, "nextAttemptAt" = $7
               where id = $1 and status = 'PENDING' and attempts = $2"#,
        &[&delivery, &number, &state, &status, &took, &why, &At::now().plus(wait)],
    )
    .await?;
    let failures = endpoint.failures + 1;
    db.all(
        "webhookEndpoint.failed",
        r#"update webhook_endpoint set "failureCount" = $2, "lastDeliveryAt" = $3, "updatedAt" = $3,
                 enabled = enabled and $2 < $4 where id = $1"#,
        &[&endpoint.id, &failures, &At::now(), &DISABLED_AFTER],
    )
    .await?;
    Ok(())
}

/// What is stored and sent: `{ event, created, data }`, with the delivery's id before it on the wire.
#[derive(Serialize)]
struct Payload<'a, T: Serialize + ?Sized> {
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<&'a str>,
    event: &'a str,
    created: At,
    data: &'a T,
}

/// Records a delivery and gives its id and the bytes to send.
async fn create<T: Serialize + ?Sized>(
    app: &App,
    endpoint: &str,
    event: &str,
    created: At,
    data: &T,
    redelivery_of: Option<&str>,
) -> Result<(String, Bytes), Fail> {
    let stored = js::stringify(&Payload { id: None, event, created, data })?;
    let stored = Json::parse(&stored).ok_or_else(|| Fail::broke("no payload"))?;
    let delivery = id::cuid();
    app.db
        .all(
            "webhookDelivery.create",
            r#"insert into webhook_delivery (id, "endpointId", event, payload, status, attempts, "nextAttemptAt", "redeliveryOfId")
               values ($1, $2, $3, $4, 'PENDING', 0, $5, $6)"#,
            &[&delivery, &endpoint, &event, &stored, &At::now().plus(LEASE), &redelivery_of],
        )
        .await?;
    let body = js::stringify(&Payload { id: Some(&delivery), event, created, data })?;
    Ok((delivery, body.into()))
}

const SENDING: &str = r#"id, url, secret, "failureCount", "previousSecret", "previousSecretExpiresAt""#;

fn read(row: &tokio_postgres::Row) -> Result<Endpoint, Fail> {
    read_from(row, 0)
}

/// The columns of `SENDING`, the first of which is column `at`.
fn read_from(row: &tokio_postgres::Row, at: usize) -> Result<Endpoint, Fail> {
    let previous: Option<String> = row.try_get(at + 4)?;
    let until: Option<At> = row.try_get(at + 5)?;
    Ok(Endpoint {
        id: row.try_get(at)?,
        url: row.try_get(at + 1)?,
        secret: row.try_get(at + 2)?,
        failures: row.try_get(at + 3)?,
        previous: previous.filter(|secret| !secret.is_empty()).zip(until),
    })
}

/// `emitWebhookEvent`: to every endpoint of `user` that asked for `event`. Call it after `commit`.
pub async fn emit<T: Serialize + ?Sized>(app: &Arc<App>, user: &str, event: &str, data: &T) {
    let work = async {
        let sql = format!(
            r#"select {SENDING} from webhook_endpoint where "userId" = $1 and enabled and "adminDisabledAt" is null
               and ('*' = any(events) or $2 = any(events))"#
        );
        let rows = app.db.all("webhookEndpoint.forEvent", &sql, &[&user, &event]).await?;
        let created = At::now();
        for row in &rows {
            let endpoint = read(row)?;
            let (delivery, body) = create(app, &endpoint.id, event, created, data, None).await?;
            // The first attempt is not waited for.
            let (app, event) = (app.clone(), event.to_owned());
            crate::beside(async move { attempt(&app.db, &delivery, &event, body, &endpoint, 1).await });
        }
        Ok::<_, Fail>(())
    };
    if let Err(error) = work.await {
        eprintln!("[api] webhooks: emit failed: {error:?}");
    }
}

/// `deliverToEndpoint`: the console's test ping and redelivery, which heed neither the event list nor the owner's off
/// switch, and are waited for. None when there is no such endpoint, or an admin switched it off. **The caller checks
/// whose it is.**
pub async fn deliver_to<T: Serialize + ?Sized>(
    app: &App,
    endpoint: &str,
    event: &str,
    data: &T,
    redelivery_of: Option<&str>,
) -> Result<Option<String>, Fail> {
    let sql = format!(r#"select {SENDING} from webhook_endpoint where id = $1 and "adminDisabledAt" is null"#);
    let Some(row) = app.db.one("webhookEndpoint.byId", &sql, &[&endpoint]).await? else { return Ok(None) };
    let endpoint = read(&row)?;
    let (delivery, body) = create(app, &endpoint.id, event, At::now(), data, redelivery_of).await?;
    attempt(&app.db, &delivery, event, body, &endpoint, 1).await;
    Ok(Some(delivery))
}

/// A delivery to try: its id, event and body, the endpoint, and the number of the attempt.
type Due = (String, String, Bytes, Endpoint, i32);

/// Distinct endpoints drained at once. Each one's own deliveries go one after another.
const AT_ONCE: usize = 6;

/// `deliverDuePending`: the retries that are due by `now`, oldest first.
pub async fn deliver_due(db: &Db, most: i64, now: At) -> Result<(), Fail> {
    let sql = r#"select d.id, d.event, d.payload, d.attempts, e.enabled and e."adminDisabledAt" is null,
                   e.id, e.url, e.secret, e."failureCount", e."previousSecret", e."previousSecretExpiresAt"
                 from webhook_delivery d join webhook_endpoint e on e.id = d."endpointId"
                 where d.status = 'PENDING' and d."nextAttemptAt" <= $1
                 order by d."nextAttemptAt", d.id limit $2"#;
    let rows = db.all("webhookDelivery.due", sql, &[&now, &most]).await?;
    let mut off = Vec::new();
    // By endpoint, in the order each is first seen.
    let mut groups: Vec<Vec<Due>> = Vec::new();
    for row in &rows {
        let id: String = row.try_get(0)?;
        if !row.try_get::<_, bool>(4)? {
            off.push(id);
            continue;
        }
        let payload: Json = row.try_get(2)?;
        let endpoint = read_from(row, 5)?;
        let number = row.try_get::<_, i32>(3)? + 1;
        let due = (id, row.try_get(1)?, Bytes::from(js::stringify(&payload)?), endpoint, number);
        match groups.iter_mut().find(|group| group[0].3.id == due.3.id) {
            Some(group) => group.push(due),
            None => groups.push(vec![due]),
        }
    }
    if !off.is_empty() {
        let sql = "update webhook_delivery set status = 'FAILED', error = 'endpoint disabled' \
                   where id = any($1) and status = 'PENDING'";
        if let Err(error) = db.all("webhookDelivery.off", sql, &[&off]).await {
            eprintln!("[api] webhooks: {error:?}");
        }
    }
    let sends = groups.into_iter().map(|group| async move {
        for (delivery, event, body, endpoint, number) in group {
            attempt(db, &delivery, &event, body, &endpoint, number).await;
        }
    });
    futures_util::stream::iter(sends).buffer_unordered(AT_ONCE).collect::<()>().await;
    Ok(())
}
