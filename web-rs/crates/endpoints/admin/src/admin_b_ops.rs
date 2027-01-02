//! The on-call alarms of the desk (`lib/oncall`), read from the watchdog and acted on there, and the articles that
//! might belong to a news story (`suggestForStory` of `lib/reading/stories.server.ts`). Running a remediation and
//! linking an article go through the job queue, and stay Node's.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use bytes::Bytes;
use hmac::{Hmac, KeyInit, Mac};
use http::{Method, Request, header};
use http_body_util::Full;
use serde::Serialize;
use sha2::Sha256;

use super::admin::log_action;
use crate::cache::Keep;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json as Any};
use crate::limit::{READ, WRITE};
use crate::outbound;
use crate::reply::Reply;
use crate::valid::{No, object, one_of, text};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/oncall", overview).limit(READ),
        endpoint(Method::POST, "/api/admin/oncall/alarm", act).limit(WRITE.by_member()),
        endpoint(Method::GET, "/api/admin/reading/stories/$id/suggest", suggest).limit(READ),
    ]
    .into_iter()
    .map(|endpoint| endpoint.for_whom(Who::Admin))
    .collect()
}

const PATIENCE: Duration = Duration::from_secs(10);
const OVERVIEW: &str = "oncall:overview";

fn setting(name: &str) -> String {
    std::env::var(name).unwrap_or_default()
}

/// `oncallClient`.
struct Watchdog {
    base: String,
    secret: String,
}

impl Watchdog {
    fn from_env() -> Option<Watchdog> {
        let base = js::trim(&setting("ONCALL_URL")).trim_end_matches('/').to_owned();
        let secret = setting("ONCALL_SIGNING_SECRET");
        let web = base.starts_with("http://") || base.starts_with("https://");
        (web && js::len(&secret) >= 32).then_some(Watchdog { base, secret })
    }

    /// One signed request; the answer's JSON. Anything but a 2xx is a failure.
    async fn ask(&self, method: Method, path: &str, body: Option<String>) -> Result<Any, Fail> {
        let ts = (At::now().0 / 1000).to_string();
        let nonce = id::hex::<16>();
        let signature = sign(&self.secret, &ts, &nonce, method.as_str(), path, body.as_deref().unwrap_or(""))?;
        let mut request = Request::builder()
            .method(method)
            .uri(format!("{}{path}", self.base))
            .header(header::USER_AGENT, "rmh-oncall-client/1")
            .header("x-oncall-timestamp", ts)
            .header("x-oncall-nonce", nonce)
            .header("x-oncall-signature", signature);
        if body.is_some() {
            request = request.header(header::CONTENT_TYPE, "application/json");
        }
        let request = request.body(Full::new(Bytes::from(body.unwrap_or_default()))).map_err(Fail::broke)?;
        let answer = async {
            let response = outbound::send(request, PATIENCE).await?;
            if !response.status().is_success() {
                return Err(Fail::broke(format!("oncall {path}: HTTP {}", response.status().as_u16())));
            }
            outbound::read(response.into_body(), 4 << 20, PATIENCE).await
        };
        let body = tokio::time::timeout(PATIENCE, answer).await.map_err(Fail::broke)??;
        Any::parse(&body).ok_or_else(|| Fail::broke(format!("oncall {path}: no JSON")))
    }
}

/// `signOncall`.
fn sign(secret: &str, ts: &str, nonce: &str, method: &str, path: &str, body: &str) -> Result<String, Fail> {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).map_err(Fail::broke)?;
    mac.update(format!("v1:{ts}:{nonce}:{method}:{path}:{body}").as_bytes());
    let hex: String = mac.finalize().into_bytes().iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(format!("v1={hex}"))
}

#[derive(Serialize)]
struct Availability {
    available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'static str>,
}

#[derive(Serialize)]
struct Remediations {
    #[serde(rename = "deploy.rerun")]
    deploy: Availability,
    #[serde(rename = "outbox.requeue-dead")]
    outbox: Availability,
    #[serde(rename = "jobs.retry-failed")]
    jobs: Availability,
}

fn availability() -> Remediations {
    let yes = || Availability { available: true, reason: None };
    let deploy = if js::trim(&setting("ONCALL_GITHUB_TOKEN")).is_empty() {
        let reason = "Set ONCALL_GITHUB_TOKEN (a token with Actions: write) on the web container.";
        Availability { available: false, reason: Some(reason) }
    } else {
        yes()
    };
    Remediations { deploy, outbox: yes(), jobs: yes() }
}

#[derive(Serialize)]
struct Overview {
    ok: bool,
    remediations: Remediations,
    now: Any,
    alarms: Any,
    heartbeats: Any,
}

#[derive(Serialize)]
struct Refused {
    ok: bool,
    error: Any,
}

fn refused(error: &str) -> Refused {
    Refused { ok: false, error: Any::String(error.to_owned()) }
}

async fn overview(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let fresh = |reply: Reply| reply.header(header::CACHE_CONTROL, "no-store");
    let Some(watchdog) = Watchdog::from_env() else {
        return Ok(fresh(Reply::json(&refused("not_configured"))?));
    };
    let load = async || watchdog.ask(Method::GET, "/v1/alarms", None).await;
    let seen = match ctx.cache.get(OVERVIEW, Keep::ms(10_000), load).await {
        Ok(seen) if !seen.is_null() => seen,
        other => {
            if let Err(error) = other {
                eprintln!("[oncall] watchdog unreachable: {error:?}");
            }
            return Ok(fresh(Reply::json(&refused("unreachable"))?));
        }
    };
    // `??`: what is not there, or null.
    let field = |name: &str| seen.get(name).filter(|value| !value.is_null()).cloned();
    Ok(fresh(Reply::json(&Overview {
        ok: true,
        remediations: availability(),
        now: field("now").unwrap_or_else(|| Any::Number(At::now().0 as f64)),
        alarms: field("alarms").unwrap_or_else(|| Any::Array(Vec::new())),
        heartbeats: field("heartbeats").unwrap_or_else(|| Any::Array(Vec::new())),
    })?))
}

struct Click {
    key: String,
    action: &'static str,
}

/// `^[A-Za-z0-9][A-Za-z0-9_.:-]{0,79}$`.
fn is_alarm_key(key: &str) -> bool {
    (1..=80).contains(&key.len())
        && key.starts_with(|c: char| c.is_ascii_alphanumeric())
        && key.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.:-".contains(&b))
}

impl Input for Click {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let read = || -> Result<Click, No> {
            let fields = object(given.body)?;
            let key = fields.must("key", text(0..=80))?;
            if !is_alarm_key(key) {
                return Err(No);
            }
            Ok(Click { key: key.to_owned(), action: fields.must("action", one_of(&["ack", "escalate", "resolve"]))? })
        };
        read().map_err(|No| Invalid::Body)
    }
}

#[derive(Serialize)]
struct Sent<'a> {
    by: &'a str,
    name: &'a str,
}

#[derive(Serialize)]
struct Did {
    ok: bool,
    message: &'static str,
}

async fn act(ctx: Ctx, Click { key, action }: Click) -> Result<Reply, Fail> {
    let Some(watchdog) = Watchdog::from_env() else {
        return Reply::json(&refused("The watchdog is not configured."));
    };
    let me = ctx.me()?;
    let sent = Sent { by: &me.id, name: me.name.as_deref().unwrap_or("an admin") };
    let body = String::from_utf8(js::stringify(&sent).map_err(Fail::broke)?).map_err(Fail::broke)?;
    // `encodeURIComponent`: of what a key may hold, only the colon is written otherwise.
    let path = format!("/v1/alarms/{}/{action}", key.replace(':', "%3A"));
    let answer = match watchdog.ask(Method::POST, &path, Some(body)).await {
        Ok(answer) if !answer.is_null() => answer,
        other => {
            eprintln!("[oncall] alarm action failed: {:?}", other.err());
            return Reply::json(&refused("The watchdog did not answer. Use the buttons in Discord."));
        }
    };
    // The page is drawn again straight away: it must not be answered from the 10 s cache.
    ctx.cache.drop_key(OVERVIEW).await;
    let done = match answer.get("ok") {
        Some(Any::Bool(ok)) => *ok,
        Some(Any::Number(n)) => *n != 0.0,
        Some(Any::String(s)) => !s.is_empty(),
        Some(Any::Array(_) | Any::Object(_)) => true,
        Some(Any::Null) | None => false,
    };
    if !done {
        let error = answer.get("error").filter(|error| !error.is_null()).cloned();
        let error = error.unwrap_or_else(|| Any::String("The watchdog refused.".to_owned()));
        return Reply::json(&Refused { ok: false, error });
    }
    log_action(&ctx, &me.id, &format!("oncall.{action}"), "oncall_alarm", &key, None).await;
    let message = match action {
        "ack" => "Acknowledged. Re-pages stop.",
        "escalate" => "Escalated to Sev1. Everyone is paged.",
        _ => "Resolved.",
    };
    Reply::json(&Did { ok: true, message })
}

#[derive(Serialize)]
struct Suggestion {
    slug: String,
    title: String,
    date: String,
    reason: &'static str,
    overlap: Vec<String>,
}

#[derive(Serialize)]
struct Suggestions {
    suggestions: Vec<Suggestion>,
}

/// `similarTo('news', id, 6)`; a failure finds nothing, as Node's `catch` does.
async fn similar(ctx: &Ctx, article: &str) -> Vec<(String, f64)> {
    let sql = r#"select e."entityId", (e."vector" <=> src."vector")::float8 as distance from embedding e
        join embedding src on src.kind = 'news' and src."entityId" = $1
        where e.kind = 'news' and e."entityId" <> $1 and e.model = src.model
        order by e."vector" <=> src."vector" limit 6"#;
    let Ok(rows) = ctx.read.all("embedding.similar", sql, &[&article]).await else { return Vec::new() };
    rows.iter().filter_map(|row| Some((row.try_get(0).ok()?, row.try_get(1).ok()?))).collect()
}

async fn suggest(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let story = ctx.param("id");
    let sql = r#"select "articleSlug" from news_story_article where "storyId" = $1 order by id limit 50"#;
    let mut members: Vec<String> = Vec::new();
    for row in &ctx.db.all("newsStoryArticle.ofStory", sql, &[&story]).await? {
        members.push(row.try_get(0)?);
    }
    if members.is_empty() {
        return Reply::json(&Suggestions { suggestions: Vec::new() });
    }
    let sql = "select id, tags from news_article where slug = any($1)";
    let (mut ids, mut tags) = (Vec::<String>::new(), Vec::<String>::new());
    let mut seen = HashSet::new();
    for row in &ctx.db.all("newsArticle.ofStory", sql, &[&members]).await? {
        ids.push(row.try_get(0)?);
        for tag in row.try_get::<_, Option<Vec<String>>>(1)?.unwrap_or_default() {
            if seen.insert(tag.clone()) {
                tags.push(tag);
            }
        }
    }
    let sql = r#"select "articleSlug" from news_story_article order by id limit 5000"#;
    let mut claimed = HashSet::new();
    for row in &ctx.db.all("newsStoryArticle.claimed", sql, &[]).await? {
        claimed.insert(row.try_get::<_, String>(0)?);
    }
    let mut out: Vec<Suggestion> = Vec::new();
    let mut listed: HashMap<String, ()> = HashMap::new();
    if !tags.is_empty() {
        let sql = r#"select slug, title, date, tags from news_article where status = 'PUBLISHED' and tags && $1
            order by date desc, id limit 60"#;
        for row in &ctx.db.all("newsArticle.byTag", sql, &[&tags]).await? {
            let slug: String = row.try_get(0)?;
            if claimed.contains(&slug) {
                continue;
            }
            let own = row.try_get::<_, Option<Vec<String>>>(3)?.unwrap_or_default();
            let overlap = own.into_iter().filter(|tag| seen.contains(tag)).collect();
            out.push(Suggestion { slug, title: row.try_get(1)?, date: row.try_get(2)?, reason: "tags", overlap });
        }
        // A stable sort, so equal overlaps stay newest first.
        out.sort_by_key(|one| std::cmp::Reverse(one.overlap.len()));
        out.truncate(8);
        listed.extend(out.iter().map(|one| (one.slug.clone(), ())));
    }
    // `isEmbeddingStoreReady`: a key is set and the table is there.
    if !setting("EMBEDDING_API_KEY").is_empty() {
        let sql = "select to_regclass('public.embedding') is not null";
        let ready = ctx.db.one("embedding.ready", sql, &[]).await;
        if matches!(ready, Ok(Some(row)) if row.try_get::<_, bool>(0).unwrap_or(false)) {
            let mut near: Vec<String> = Vec::new();
            for article in ids.iter().take(3) {
                for (entity, distance) in similar(&ctx, article).await {
                    if distance < 0.35 && !near.contains(&entity) {
                        near.push(entity);
                    }
                }
            }
            if !near.is_empty() {
                let sql = r#"select slug, title, date from news_article where id = any($1) and status = 'PUBLISHED'
                    order by id limit 10"#;
                for row in &ctx.db.all("newsArticle.similar", sql, &[&near]).await? {
                    let slug: String = row.try_get(0)?;
                    if !claimed.contains(&slug) && !listed.contains_key(&slug) {
                        listed.insert(slug.clone(), ());
                        out.push(Suggestion {
                            slug,
                            title: row.try_get(1)?,
                            date: row.try_get(2)?,
                            reason: "similar",
                            overlap: Vec::new(),
                        });
                    }
                }
            }
        }
    }
    out.truncate(12);
    Reply::json(&Suggestions { suggestions: out })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_to_the_watchdog_is_signed_as_it_checks() {
        assert!(is_alarm_key("A07:rmhbox") && !is_alarm_key(":a") && !is_alarm_key("a/b") && !is_alarm_key(""));
        let signed = sign("secret", "1", "n", "GET", "/v1/alarms", "").unwrap();
        assert!(signed.starts_with("v1=") && signed.len() == 67);
    }
}
