//! The streams of events (`app/routes/api/*/stream.ts`): what Node's sends, Rust's sends, and both hear the same
//! channels, so a reader may be on either.

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::Duration;

use http::{Method, header};
use serde::Serialize;

use crate::chats;
use crate::endpoint::{Ctx, Endpoint, Query, Who, endpoint};
use crate::endpoints::timeline::follows;
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::limit::Limit;
use crate::reply::Reply;
use crate::stream::{self, Events};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/feed/stream", feed).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/messages/stream", messages),
        endpoint(Method::GET, "/api/group-chats/$id/stream", group),
        endpoint(Method::GET, "/api/canvas/stream", canvas).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/kaikai-debt/stream", debt).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/medschools/live/stream", medschools).for_whom(Who::Unasked),
    ]
}

/// `checkRateLimit` as the streams use it: its own words, and only `Retry-After`.
async fn too_many(ctx: &Ctx, name: &'static str, most: f64, who: &str) -> Option<Reply> {
    let refused = ctx.limiter.check(&Limit::new(name, most, 60_000), who).await?;
    let wait = refused.headers.get(header::RETRY_AFTER).and_then(|value| value.to_str().ok()).unwrap_or("60");
    let mut reply =
        Reply::empty(429).header(header::CONTENT_TYPE, "text/plain;charset=UTF-8").header(header::RETRY_AFTER, wait);
    reply.body = "Too Many Connections".into();
    Some(reply)
}

/// The member's id, or their address.
fn identity(ctx: &Ctx) -> String {
    ctx.member().map_or_else(|| format!("ip:{}", ctx.ip()), |user| user.id.clone())
}

fn text(value: &Json) -> String {
    js::stringify(value).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default()
}

fn word<'a>(value: &'a Json, key: &str) -> &'a str {
    value.get(key).and_then(Json::as_str).unwrap_or_default()
}

/// Sends a comment every `every`, for as long as `hear` is not done.
async fn with_heartbeat(events: Events, every: Duration, words: &'static str, hear: impl Future<Output = ()>) {
    let beat = async {
        loop {
            tokio::time::sleep(every).await;
            events.comment(words);
        }
    };
    tokio::select! { () = beat => {}, () = hear => {} }
}

/// A post that is new, with what says whose list it belongs in (`serializeWithDelivery`).
fn delivered(mut event: Json, followed: bool, own: bool) -> String {
    let delivery = Json::Object(vec![("followed".into(), Json::Bool(followed)), ("own".into(), Json::Bool(own))]);
    if let Json::Object(fields) = &mut event {
        match fields.iter_mut().find(|(name, _)| name == "delivery") {
            Some((_, value)) => *value = delivery,
            None => fields.push(("delivery".into(), delivery)),
        }
    }
    text(&event)
}

async fn feed(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone());
    let most = if viewer.is_some() { 30.0 } else { 15.0 };
    if let Some(refused) = too_many(&ctx, "feed:stream", most, &identity(&ctx)).await {
        return Ok(refused);
    }
    // Best effort: without it the reader's Following only learns of new posts on its next read.
    let following: HashSet<String> = match &viewer {
        Some(viewer) => follows(&ctx, viewer).await.unwrap_or_default().into_iter().collect(),
        None => HashSet::new(),
    };
    let app = ctx.app.clone();
    Ok(stream::open(&ctx, Some(stream::about_half_an_hour()), |events| async move {
        let mut created = app.bus.subscribe("feed", "created").await;
        let mut own = match &viewer {
            Some(viewer) => Some(app.bus.subscribe("feed", &format!("user:{viewer}")).await),
            None => None,
        };
        events.event("connected", r#"{"ok":true}"#);
        let mut ping = tokio::time::interval(Duration::from_secs(20));
        ping.tick().await;
        loop {
            let (message, mine) = tokio::select! {
                message = created.next() => (message, false),
                message = async { match own.as_mut() { Some(own) => own.next().await, None => std::future::pending().await } } => (message, true),
                _ = ping.tick() => {
                    events.event("ping", &format!(r#"{{"t":{}}}"#, At::now().0));
                    continue;
                }
            };
            let Some(message) = message else { break };
            let Some(event) = Json::parse(&message) else { continue };
            let kind = word(&event, "type").to_owned();
            let data = if !mine {
                let author = event.get("authorId").and_then(Json::as_str);
                let followed = author.is_some_and(|author| following.contains(author));
                let is_own = author.is_some() && author == viewer.as_deref();
                delivered(event, followed, is_own)
            } else if kind == "rmhark.created" {
                delivered(event, false, true)
            } else {
                text(&event)
            };
            events.event(&kind, &data);
        }
    }))
}

/// How many direct messages `member` has not read, kept for a minute under Node's key (`dm:unread:`).
async fn unread(app: &crate::App, member: &str) -> Result<i64, Fail> {
    let key = format!("dm:unread:{member}");
    if let Some(redis) = &app.redis
        && let Some(kept) = redis.get(&key).await
        && let Some(Json::Number(count)) = Json::parse(&kept)
        && count >= 0.0
    {
        return Ok(count as i64);
    }
    let mut sql = crate::db::Sql::new(
        r#"select count(*) from chat_message n join chat c on c.id = n."chatId" where n."senderId" <> "#,
    );
    let me = sql.arg(member.to_owned());
    let now = sql.arg(At::now());
    sql.push(&format!(
        r#"{me} and n.read = false and {} and c.kind = 'dm'
        and exists (select 1 from chat_member im where im."chatId" = c.id and im."userId" = {me})"#,
        chats::live("n", &now)
    ));
    let count: i64 = sql.one(&app.db, "chat.unread").await?.map_or(0, |row| row.get(0));
    if let Some(redis) = &app.redis {
        redis.set(&key, count.to_string().as_bytes(), Duration::from_secs(60)).await;
    }
    Ok(count)
}

async fn messages(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let app = ctx.app.clone();
    Ok(stream::open(&ctx, Some(stream::about_half_an_hour()), |events| async move {
        // Before the count, so that nothing that comes between is missed.
        let mut heard = app.bus.subscribe("msg", &me).await;
        let count = async || {
            let count = unread(&app, &me).await.unwrap_or(0);
            events.event("unread", &format!(r#"{{"count":{count}}}"#));
        };
        count().await;
        let hear = async {
            while let Some(message) = heard.next().await {
                let Some(event) = Json::parse(&message) else { continue };
                let send = |name: &str, field: &str| {
                    if let Some(value) = event.get(field) {
                        events.event(name, &text(value));
                    }
                };
                match word(&event, "type") {
                    "typing" => send("typing", "typing"),
                    kind @ ("message-edited" | "message-deleted") => send(kind, "mutation"),
                    "chat-update" => send("chat-update", "update"),
                    "message-reaction" => {
                        let fields = ["conversationId", "messageId", "reactions"];
                        let fields =
                            fields.iter().filter_map(|name| Some(((*name).to_owned(), event.get(name)?.clone())));
                        events.event("message-reaction", &text(&Json::Object(fields.collect())));
                    }
                    kind => {
                        if kind == "new-message" {
                            send("new-message", "message");
                        }
                        count().await;
                    }
                }
            }
        };
        with_heartbeat(events.clone(), Duration::from_secs(30), "heartbeat", hear).await;
    }))
}

async fn group(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let id = ctx.param("id").to_owned();
    // Listens before it asks, so that a removal between the two is heard.
    let mut heard = ctx.bus.subscribe("group", &id).await;
    let sql = r#"select 1 from chat_member m join chat c on c.id = m."chatId"
        where m."chatId" = $1 and m."userId" = $2 and c.kind = 'group' limit 1"#;
    if ctx.db.one("chat.member", sql, &[&id, &me]).await?.is_none() {
        return Ok(Reply::error(404, "Not found"));
    }
    Ok(stream::open(&ctx, Some(Duration::from_secs(5 * 60)), |events| async move {
        events.event("open", r#"{"ok":true}"#);
        let hear = async {
            while let Some(message) = heard.next().await {
                let Some(event) = Json::parse(&message) else { continue };
                match word(&event, "type") {
                    "reaction" => {
                        events.event("reaction", &text(&event));
                    }
                    "chat-update" => {
                        let Some(update) = event.get("update") else { continue };
                        events.event("chat-update", &text(update));
                        // Whoever is removed stops hearing the group at once.
                        if word(update, "op") == "group"
                            && word(update, "change") == "removed"
                            && word(update, "userId") == me
                        {
                            break;
                        }
                    }
                    _ => {
                        events.event("message", &text(&event));
                    }
                }
            }
        };
        with_heartbeat(events.clone(), Duration::from_secs(30), "heartbeat", hear).await;
    }))
}

async fn canvas(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let id = query.last("id").filter(|id| (1..=40).contains(&js::points(id)));
    let Some(id) = id.map(str::to_owned) else { return Ok(Reply::error(400, "Invalid query")) };
    if let Some(refused) = too_many(&ctx, "canvas:stream", 20.0, &identity(&ctx)).await {
        return Ok(refused);
    }
    let app = ctx.app.clone();
    Ok(stream::open(&ctx, None, |events| async move {
        let mut heard = app.bus.subscribe("canvas", &id).await;
        events.event("connected", "{}");
        let hear = async {
            while let Some(message) = heard.next().await {
                if let Some(batch) = Json::parse(&message) {
                    events.event("pixels", &text(&batch));
                }
            }
        };
        with_heartbeat(events.clone(), Duration::from_secs(20), "ping", hear).await;
    }))
}

async fn debt(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let most = if ctx.member().is_some() { 30.0 } else { 15.0 };
    if let Some(refused) = too_many(&ctx, "kaikai-debt:stream", most, &identity(&ctx)).await {
        return Ok(refused);
    }
    let app = ctx.app.clone();
    Ok(stream::open(&ctx, None, |events| async move {
        let mut heard = app.bus.subscribe("kaikai-debt", "global").await;
        events.event("connected", r#"{"ok":true}"#);
        let hear = async {
            while let Some(message) = heard.next().await {
                if let Some(event) = Json::parse(&message) {
                    events.event(word(&event, "type"), &text(&event));
                }
            }
        };
        with_heartbeat(events.clone(), Duration::from_secs(20), "ping", hear).await;
    }))
}

/// Open streams of `/api/medschools/live/stream`, by address, in this process.
static OPEN: LazyLock<Mutex<(usize, HashMap<String, usize>)>> = LazyLock::new(Mutex::default);
const MOST_OPEN: usize = 2_000;
const MOST_PER_ADDRESS: usize = 32;

/// One of the places, given back when it is dropped.
struct Place(String);

impl Place {
    fn take(address: String) -> Result<Place, Reply> {
        let mut open = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
        let (status, wait, words) = if open.0 >= MOST_OPEN {
            (503, "120", "Too many live connections")
        } else if open.1.get(&address).copied().unwrap_or(0) >= MOST_PER_ADDRESS {
            (429, "60", "Too many live connections from this address")
        } else {
            open.0 += 1;
            *open.1.entry(address.clone()).or_default() += 1;
            return Ok(Place(address));
        };
        let mut reply = Reply::empty(status)
            .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
            .header(header::CACHE_CONTROL, "no-store")
            .header(header::RETRY_AFTER, wait);
        reply.body = words.into();
        Err(reply)
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut open = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
        open.0 = open.0.saturating_sub(1);
        if let Some(mine) = open.1.get_mut(&self.0) {
            *mine -= 1;
            if *mine == 0 {
                open.1.remove(&self.0);
            }
        }
    }
}

#[derive(Serialize)]
struct Nothing {}

async fn medschools(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let place = match Place::take(ctx.ip()) {
        Ok(place) => place,
        Err(refused) => return Ok(refused),
    };
    let app = ctx.app.clone();
    let reply = stream::open(&ctx, Some(stream::about_half_an_hour()), |events| async move {
        let _place = place;
        let mut heard = app.bus.subscribe("medschools", "live").await;
        events.raw("retry: 15000\n: connected\n\n");
        let hear = async {
            while heard.next().await.is_some() {
                events.json("new", &Nothing {});
            }
        };
        with_heartbeat(events.clone(), Duration::from_secs(25), "ping", hear).await;
    });
    Ok(reply
        .header(header::CONTENT_TYPE, "text/event-stream; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-store, no-transform"))
}
