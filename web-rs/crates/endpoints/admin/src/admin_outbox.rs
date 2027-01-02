//! The events waiting to be delivered (`lib/admin/outbox-admin.server.ts`): each topic's counts, its dead and pending
//! events, and requeueing or discarding dead ones. An event's payload is shown with its secrets taken out.

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use super::admin::record_action;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Cut, DAY, Json};
use crate::limit::{READ, WRITE};
use crate::reply::Reply;
use crate::valid::{boolean, object, one_of, text};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/outbox", summary).limit(READ),
        endpoint(Method::GET, "/api/admin/outbox/events", events).limit(READ),
        endpoint(Method::GET, "/api/admin/outbox/events/$id", event).limit(READ),
        endpoint(Method::POST, "/api/admin/outbox/actions", act).limit(WRITE),
    ]
    .into_iter()
    .map(|endpoint| endpoint.for_whom(Who::Admin))
    .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Topic {
    topic: String,
    pending_due: i64,
    scheduled: i64,
    dead: i64,
    #[serde(rename = "delivered24h")]
    delivered: i64,
    oldest_pending_at: Option<At>,
}

#[derive(Serialize)]
struct Summary {
    topics: Vec<Topic>,
    now: At,
}

async fn summary(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let now = At::now();
    let sql = r#"select topic,
        count(*) filter (where "deliveredAt" is null and "deadAt" is null),
        min("createdAt") filter (where "deliveredAt" is null and "deadAt" is null),
        count(*) filter (where "deliveredAt" is null and "deadAt" is null and "nextAttempt" <= $1),
        count(*) filter (where "deliveredAt" is null and "deadAt" is not null),
        count(*) filter (where "deliveredAt" >= $2)
        from outbox_event where "deliveredAt" is null or "deliveredAt" >= $2 group by topic"#;
    let mut topics = Vec::new();
    for row in ctx.db.all("outboxEvent.summary", sql, &[&now, &now.plus(-DAY)]).await? {
        let pending: i64 = row.try_get(1)?;
        let due: i64 = row.try_get(3)?;
        topics.push(Topic {
            topic: row.try_get(0)?,
            pending_due: due,
            scheduled: pending - due,
            dead: row.try_get(4)?,
            delivered: row.try_get(5)?,
            oldest_pending_at: row.try_get(2)?,
        });
    }
    // Those with dead events first, most first, then by name.
    topics.sort_by(|a, b| b.dead.cmp(&a.dead).then_with(|| a.topic.cmp(&b.topic)));
    Reply::json(&Summary { topics, now })
}

/// `errorFirstLine` of a text: its first line that says anything, at most 240 units.
fn first_line(error: Option<String>) -> Result<Option<Cut>, Fail> {
    let line = error.as_deref().and_then(|text| {
        text.split('\n').map(|line| line.strip_suffix('\r').unwrap_or(line)).find(|line| !js::trim(line).is_empty())
    });
    line.map(|line| Cut::dotted(js::trim(line), 240, 239)).transpose().map_err(Fail::broke)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    id: String,
    created_at: At,
    attempts: i32,
    next_attempt: At,
    dead_at: Option<At>,
    error: Option<Cut>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Events {
    events: Vec<Event>,
    next_cursor: Option<String>,
}

/// `parseEventId`: up to 19 digits that a `bigint` holds.
fn event_id(raw: &str) -> Option<i64> {
    is_digits(raw).then(|| raw.parse().ok()).flatten()
}

fn is_digits(raw: &str) -> bool {
    (1..=19).contains(&raw.len()) && raw.bytes().all(|b| b.is_ascii_digit())
}

/// `TOPIC_PATTERN`.
fn is_topic(topic: &str) -> bool {
    (1..=80).contains(&topic.len())
        && topic.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._:-".contains(&b))
}

struct Listed {
    topic: String,
    state: &'static str,
    after: Option<i64>,
}

impl Input for Listed {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        let topic = query.last("topic").filter(|topic| is_topic(topic)).ok_or(Invalid::Query)?;
        let state = query.one_of("state", &["dead", "pending"])?.ok_or(Invalid::Query)?;
        let after = query.last("after");
        if after.is_some_and(|after| !is_digits(after)) {
            return Err(Invalid::Query);
        }
        Ok(Listed { topic: topic.to_owned(), state, after: after.and_then(event_id) })
    }
}

const PAGE: usize = 50;

fn listed(row: &Row) -> Result<Event, Fail> {
    Ok(Event {
        id: row.try_get::<_, i64>(0)?.to_string(),
        created_at: row.try_get(1)?,
        attempts: row.try_get(2)?,
        next_attempt: row.try_get(3)?,
        dead_at: row.try_get(4)?,
        error: first_line(row.try_get(5)?)?,
    })
}

async fn events(ctx: Ctx, asked: Listed) -> Result<Reply, Fail> {
    let sql = r#"select id, "createdAt", attempts, "nextAttempt", "deadAt", "lastError" from outbox_event
        where topic = $1 and "deliveredAt" is null and ("deadAt" is not null) = $2
        and ($3::bigint is null or id < $3) order by id desc limit 51"#;
    let dead = asked.state == "dead";
    let rows = ctx.db.all("outboxEvent.page", sql, &[&asked.topic, &dead, &asked.after]).await?;
    let events = rows.iter().take(PAGE).map(listed).collect::<Result<Vec<_>, _>>()?;
    let next_cursor = events.last().filter(|_| rows.len() > PAGE).map(|event| event.id.clone());
    Reply::json(&Events { events, next_cursor })
}

/// `SECRET_KEY`: a key that looks like it holds a secret.
fn is_secret(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    ["pass", "secret", "token", "authorization", "cookie", "credential"].iter().any(|part| key.contains(part))
        || ["apikey", "api-key", "api_key", "privatekey", "private-key", "private_key"]
            .iter()
            .any(|part| key.contains(part))
}

/// `JSON.stringify(redactSecrets(value), null, 2)`.
fn pretty(value: &Json, depth: usize, out: &mut String) -> Result<(), Fail> {
    let inside = "  ".repeat(depth + 1);
    let close = "  ".repeat(depth);
    let scalar = |value: &dyn Fn() -> Result<Vec<u8>, serde_json::Error>| {
        String::from_utf8(value().map_err(Fail::broke)?).map_err(Fail::broke)
    };
    match value {
        _ if depth > 8 => out.push_str(r#""[too deep]""#),
        Json::Null => out.push_str("null"),
        Json::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
        Json::Number(number) if !number.is_finite() => out.push_str("null"),
        Json::Number(number) => out.push_str(&scalar(&|| js::stringify(number))?),
        Json::String(text) => out.push_str(&scalar(&|| js::stringify(text))?),
        Json::Array(items) if items.is_empty() => out.push_str("[]"),
        Json::Object(fields) if fields.is_empty() => out.push_str("{}"),
        Json::Array(items) => {
            for (at, item) in items.iter().enumerate() {
                out.push_str(if at == 0 { "[\n" } else { ",\n" });
                out.push_str(&inside);
                pretty(item, depth + 1, out)?;
            }
            out.push('\n');
            out.push_str(&close);
            out.push(']');
        }
        Json::Object(fields) => {
            for (at, (key, item)) in fields.iter().enumerate() {
                out.push_str(if at == 0 { "{\n" } else { ",\n" });
                out.push_str(&inside);
                out.push_str(&scalar(&|| js::stringify(key))?);
                out.push_str(": ");
                if is_secret(key) {
                    out.push_str(r#""[redacted]""#);
                } else {
                    pretty(item, depth + 1, out)?;
                }
            }
            out.push('\n');
            out.push_str(&close);
            out.push('}');
        }
    }
    Ok(())
}

#[derive(Serialize)]
struct Payload {
    text: String,
    truncated: bool,
}

/// `toJsonField`: formatted and cut to 8 KB.
fn payload(value: &Json) -> Result<Payload, Fail> {
    let mut text = String::new();
    if value.is_null() {
        text.push_str("null");
    } else {
        pretty(value, 0, &mut text)?;
    }
    const MOST: usize = 8192;
    if text.len() <= MOST {
        return Ok(Payload { text, truncated: false });
    }
    let cut = String::from_utf8_lossy(&text.as_bytes()[..MOST]).trim_end_matches('\u{fffd}').to_owned();
    Ok(Payload { text: cut, truncated: true })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Detail {
    id: String,
    topic: String,
    created_at: At,
    attempts: i32,
    next_attempt: At,
    dead_at: Option<At>,
    delivered_at: Option<At>,
    error: Option<Cut>,
    last_error: Option<String>,
    payload: Payload,
}

#[derive(Serialize)]
struct One {
    event: Detail,
}

async fn event(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let gone = || Ok(Reply::error(404, "Event not found."));
    let Some(id) = event_id(ctx.param("id")) else { return gone() };
    let sql = r#"select topic, "createdAt", attempts, "nextAttempt", "deadAt", "deliveredAt", "lastError", payload::text
        from outbox_event where id = $1"#;
    let Some(row) = ctx.db.one("outboxEvent.byId", sql, &[&id]).await? else { return gone() };
    let last_error: Option<String> = row.try_get(6)?;
    let stored: String = row.try_get(7)?;
    let stored = Json::parse(stored.as_bytes()).ok_or_else(|| Fail::broke("a payload nobody can read"))?;
    Reply::json(&One {
        event: Detail {
            id: id.to_string(),
            topic: row.try_get(0)?,
            created_at: row.try_get(1)?,
            attempts: row.try_get(2)?,
            next_attempt: row.try_get(3)?,
            dead_at: row.try_get(4)?,
            delivered_at: row.try_get(5)?,
            error: first_line(last_error.clone())?,
            last_error,
            payload: payload(&stored)?,
        },
    })
}

enum Target {
    Ids(Vec<i64>),
    /// Every dead event of a topic.
    Topic(String),
}

struct Action {
    action: &'static str,
    target: Target,
}

/// `parseEventIds`: up to 100 of them between commas, each once.
fn event_ids(list: &str) -> Option<Vec<i64>> {
    let parts: Vec<&str> = list.split(',').map(js::trim).collect();
    if parts.len() > 100 {
        return None;
    }
    let mut ids = Vec::new();
    for part in parts {
        let id = event_id(part)?;
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    Some(ids)
}

impl Input for Action {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let action = fields.must("action", one_of(&["requeue", "discard"]))?;
        let ids = fields.maybe("ids", text(0..=2200))?;
        let topic = fields.maybe("topic", text(0..=80))?;
        if topic.is_some_and(|topic| !is_topic(topic)) {
            return Err(Invalid::Body);
        }
        let all = fields.maybe("allDead", boolean)? == Some(true);
        let target = match (ids, all, topic) {
            (Some(ids), false, None) => Target::Ids(event_ids(ids).ok_or(Invalid::Body)?),
            (None, true, Some(topic)) if action == "requeue" => Target::Topic(topic.to_owned()),
            _ => return Err(Invalid::Body),
        };
        Ok(Action { action, target })
    }
}

#[derive(Serialize)]
struct Acted {
    requested: usize,
    affected: usize,
}

async fn act(ctx: Ctx, asked: Action) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let tx = ctx.db.begin().await?;
    let ids = match &asked.target {
        Target::Ids(ids) => ids.clone(),
        Target::Topic(topic) => {
            let sql = r#"select id from outbox_event where topic = $1 and "deliveredAt" is null and "deadAt" is not null
                order by id limit 500"#;
            let rows = tx.all("outboxEvent.dead", sql, &[topic]).await?;
            rows.iter().map(|row| row.try_get(0)).collect::<Result<_, _>>()?
        }
    };
    let affected = if ids.is_empty() {
        0
    } else if asked.action == "requeue" {
        let sql = r#"update outbox_event set "deadAt" = null, attempts = 0, "nextAttempt" = $2
            where id = any($1) and "deadAt" is not null and "deliveredAt" is null returning id"#;
        tx.all("outboxEvent.requeue", sql, &[&ids, &At::now()]).await?.len()
    } else {
        let sql = r#"delete from outbox_event
            where id = any($1) and "deadAt" is not null and "deliveredAt" is null returning id"#;
        tx.all("outboxEvent.discard", sql, &[&ids]).await?.len()
    };
    let first = ids.first().map(i64::to_string).unwrap_or_default();
    let (target, detail) = match &asked.target {
        Target::Topic(topic) => {
            let target = js::head(&format!("topic:{topic}"), 64).to_owned();
            (target, format!("topic={topic} affected={affected}/{}", ids.len()))
        }
        Target::Ids(_) => {
            let target = if ids.len() == 1 { first } else { format!("{first}+{}", ids.len().wrapping_sub(1)) };
            let all = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
            (target, format!("affected={affected}/{} ids={all}", ids.len()))
        }
    };
    let action = format!("outbox.{}", asked.action);
    record_action(&tx, me, &action, "outbox_event", &target, Some(&detail)).await?;
    tx.commit().await?;
    Reply::json(&Acted { requested: ids.len(), affected })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_taken_out_and_the_rest_is_formatted() {
        let value = Json::parse(br#"{"a":[1.50,{"apiKey":"x","n":null}],"e":[],"o":{}}"#).unwrap();
        let shown = payload(&value).unwrap();
        let expected = "{\n  \"a\": [\n    1.5,\n    {\n      \"apiKey\": \"[redacted]\",\n      \"n\": null\n    }\n  ],\n  \"e\": [],\n  \"o\": {}\n}";
        assert_eq!((shown.text.as_str(), shown.truncated), (expected, false));
    }
}
