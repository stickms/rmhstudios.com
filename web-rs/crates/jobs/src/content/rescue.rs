//! `links.dead-link-rescue`: `runLinkRescue` (`lib/posts-plus/link-rescue.server.ts`, its rules in `wayback.ts`).
//! The links are what members typed into posts, so they are asked through `safe_fetch` alone.

use std::time::Duration;

use bytes::Bytes;
use http::{HeaderMap, HeaderValue, Method, header};
use serde_json::Value;
use site_api::fail::Fail;
use site_api::js::{self, At, DAY};
use site_api::safe_fetch::{self, Options, Refused};
use tokio::task::JoinSet;
use url::Url;

use crate::Ctx;

const USER_AGENT: &str = "Mozilla/5.0 (compatible; RMHStudiosLinkCheck/1.0; +https://rmhstudios.com)";
const CHECK_TIMEOUT: Duration = Duration::from_secs(6);
const WAYBACK_TIMEOUT: Duration = Duration::from_secs(8);
const WAYBACK: &str = "https://archive.org/wayback/available?url=";
const RECHECK_OK_MS: i64 = 7 * DAY;
const RECHECK_FAILING_MS: i64 = 3 * DAY;
const PRUNE_AFTER_MS: i64 = 90 * DAY;
/// Consecutive 404 or 410 answers before a link is dead.
const DEAD_AFTER_FAILS: i32 = 2;
const BATCH: i64 = 100;
const CONCURRENCY: usize = 5;
/// What is read of the archive's answer.
const MOST: usize = 1 << 20;

enum Probe {
    Status(u16),
    /// Refused by the guard: it will never be asked.
    Blocked,
    /// Out of reach just now, which says nothing about the page.
    Silent,
}

fn headers(accept: &'static str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(header::USER_AGENT, HeaderValue::from_static(USER_AGENT));
    headers.insert(header::ACCEPT, HeaderValue::from_static(accept));
    headers
}

/// A debug build may be given a place of this machine for `https://fake.test/` and for the archive.
#[cfg(debug_assertions)]
async fn fake(url: &str, method: Method) -> Option<Result<(u16, Bytes), Refused>> {
    let fake = std::env::var("WEB_RS_RESCUE_FAKE").ok()?;
    let path = if let Some(path) = url.strip_prefix("https://fake.test/") {
        path.to_owned()
    } else {
        format!("wayback?url={}", url.strip_prefix(WAYBACK)?)
    };
    let request = http::Request::builder().method(method).uri(format!("{fake}/{path}"));
    let request = request.body(http_body_util::Full::new(Bytes::new())).ok()?;
    Some(
        async {
            let answer = site_api::outbound::send(request, CHECK_TIMEOUT).await.map_err(|_| Refused::TooSlow)?;
            let status = answer.status().as_u16();
            let body = site_api::outbound::read(answer.into_body(), MOST, CHECK_TIMEOUT)
                .await
                .map_err(|_| Refused::TooSlow)?;
            Ok((status, body))
        }
        .await,
    )
}

async fn status_of(url: &str, method: Method) -> Result<u16, Refused> {
    #[cfg(debug_assertions)]
    if let Some(answer) = fake(url, method.clone()).await {
        return answer.map(|(status, _)| status);
    }
    let options = Options {
        method,
        headers: headers("*/*"),
        allow_http: true,
        max_redirects: 4,
        timeout: CHECK_TIMEOUT,
        ..Options::default()
    };
    Ok(safe_fetch::fetch(url, options).await?.status.as_u16())
}

fn ok(status: u16) -> bool {
    (200..400).contains(&status)
}

/// `HEAD` first; anything but a success is confirmed with a `GET` before it counts.
async fn probe(url: &str) -> Probe {
    match status_of(url, Method::HEAD).await {
        Ok(status) if ok(status) => return Probe::Status(status),
        Err(Refused::Ssrf(_)) => return Probe::Blocked,
        _ => {}
    }
    match status_of(url, Method::GET).await {
        Ok(status) => Probe::Status(status),
        Err(Refused::Ssrf(_)) => Probe::Blocked,
        Err(_) => Probe::Silent,
    }
}

/// `parseWaybackResponse`: an available capture that answered 200, on archive.org alone.
fn snapshot(json: &Value) -> Option<(String, String)> {
    let closest = json.get("archived_snapshots")?.get("closest")?;
    let status = closest.get("status")?;
    if closest.get("available")?.as_bool() != Some(true) || !(status == "200" || status.as_u64() == Some(200)) {
        return None;
    }
    let (url, timestamp) = (closest.get("url")?.as_str()?, closest.get("timestamp")?.as_str()?);
    if timestamp.len() != 14 || !timestamp.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut url = Url::parse(url).ok()?;
    let host = url.host_str()?.to_ascii_lowercase();
    if !(host == "archive.org" || host.ends_with(".archive.org")) || !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    url.set_scheme("https").ok()?;
    Some((url.to_string(), timestamp.to_owned()))
}

async fn archived(url: &str) -> Option<(String, String)> {
    let asked = format!("{WAYBACK}{}", js::encode_component(url));
    #[cfg(debug_assertions)]
    if let Some(answer) = fake(&asked, Method::GET).await {
        let (status, body) = answer.ok()?;
        return snapshot(&serde_json::from_slice(&body).ok().filter(|_| (200..300).contains(&status))?);
    }
    let options = Options {
        headers: headers("application/json"),
        allowed_hosts: Some(&["archive.org"]),
        max_redirects: 2,
        timeout: WAYBACK_TIMEOUT,
        ..Options::default()
    };
    let answer = safe_fetch::fetch(&asked, options).await.ok()?;
    if !answer.status.is_success() {
        return None;
    }
    snapshot(&serde_json::from_slice(&answer.bytes(MOST).await.ok()??).ok()?)
}

async fn check_one(ctx: &Ctx, key: &str, url: &str, fails: i32) -> Result<(), Fail> {
    let after = |ms: i64| -> At { ctx.now.plus(ms) };
    let code = match probe(url).await {
        Probe::Blocked => {
            ctx.db
                .all(
                    "jobs.rescue.blocked",
                    r#"update link_check set status = 'blocked', "lastCheckedAt" = $2, "nextCheckAt" = $3
                       where "urlKey" = $1"#,
                    &[&key, &ctx.now, &after(365 * DAY)],
                )
                .await?;
            return Ok(());
        }
        Probe::Status(status) => Some(i32::from(status)),
        Probe::Silent => None,
    };
    if code.is_some_and(|code| (200..400).contains(&code)) {
        // The original is back: the card returns to the live page.
        ctx.db
            .all(
                "jobs.rescue.ok",
                r#"update link_check set status = 'ok', "failCount" = 0, "lastStatusCode" = $4, "lastCheckedAt" = $2,
                     "nextCheckAt" = $3, "archiveUrl" = null, "archiveTimestamp" = null where "urlKey" = $1"#,
                &[&key, &ctx.now, &after(RECHECK_OK_MS), &code],
            )
            .await?;
    } else if !matches!(code, Some(404 | 410)) {
        ctx.db
            .all(
                "jobs.rescue.unknown",
                r#"update link_check set "lastStatusCode" = $4, "lastCheckedAt" = $2, "nextCheckAt" = $3
                   where "urlKey" = $1"#,
                &[&key, &ctx.now, &after(RECHECK_OK_MS), &code],
            )
            .await?;
    } else {
        let fails = fails + 1;
        let (status, next, found) = if fails < DEAD_AFTER_FAILS {
            ("failing", RECHECK_FAILING_MS, None)
        } else {
            match archived(url).await {
                Some(found) => ("archived", RECHECK_OK_MS, Some(found)),
                None => ("dead", RECHECK_OK_MS, None),
            }
        };
        let (archive, stamp) = found.map_or((None, None), |(url, stamp)| (Some(url), Some(stamp)));
        ctx.db
            .all(
                "jobs.rescue.gone",
                r#"update link_check set status = $4, "failCount" = $5, "lastStatusCode" = $6, "lastCheckedAt" = $2,
                     "nextCheckAt" = $3, "archiveUrl" = coalesce($7, "archiveUrl"),
                     "archiveTimestamp" = coalesce($8, "archiveTimestamp") where "urlKey" = $1"#,
                &[&key, &ctx.now, &after(next), &status, &fails, &code, &archive, &stamp],
            )
            .await?;
    }
    Ok(())
}

/// Checks the links that are due, then drops those nobody has seen in 90 days.
pub async fn run(ctx: &Ctx) -> Result<(), Fail> {
    let due = ctx
        .db
        .all(
            "jobs.rescue.due",
            r#"select "urlKey", url, "failCount" from link_check where "nextCheckAt" <= $1 and status <> 'blocked'
               order by "nextCheckAt" limit $2"#,
            &[&ctx.now, &BATCH],
        )
        .await?;
    let mut checks = JoinSet::new();
    for row in due {
        let (key, url, fails): (String, String, i32) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
        if checks.len() == CONCURRENCY {
            checks.join_next().await;
        }
        if *ctx.stopping.borrow() {
            break;
        }
        let ctx = ctx.clone();
        checks.spawn(async move {
            if let Err(error) = check_one(&ctx, &key, &url, fails).await {
                eprintln!("[link-rescue] check failed: {key} {error:?}");
            }
        });
    }
    while checks.join_next().await.is_some() {}
    ctx.db
        .all(
            "jobs.rescue.prune",
            r#"delete from link_check where "urlKey" in
                 (select "urlKey" from link_check where "lastSeenAt" < $1 limit 500)"#,
            &[&ctx.now.plus(-PRUNE_AFTER_MS)],
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_capture_is_taken_from_the_archive_alone() {
        let answer = |url: &str| {
            serde_json::json!({ "archived_snapshots": { "closest":
                { "available": true, "status": "200", "url": url, "timestamp": "20200131093000" } } })
        };
        assert_eq!(
            snapshot(&answer("http://web.archive.org/web/1/x")),
            Some(("https://web.archive.org/web/1/x".to_owned(), "20200131093000".to_owned()))
        );
        assert_eq!(snapshot(&answer("https://archive.org.evil.test/x")), None);
    }
}
