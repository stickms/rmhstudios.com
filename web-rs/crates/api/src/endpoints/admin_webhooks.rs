//! The webhooks of all members as the admin desk reads them (`lib/admin/webhooks.server.ts`). Turning one off tells
//! its owner, which needs notifications, so `PATCH` stays Node's.

use std::collections::HashMap;

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY};
use crate::limit::READ;
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/webhooks", list).for_whom(Who::Admin).limit(READ),
        endpoint(Method::GET, "/api/admin/webhooks/$id", detail).for_whom(Who::Admin).limit(READ),
    ]
}

const PAGE: usize = 50;
const AUTO_DISABLE_FAILURES: i32 = 20;

pub(super) const SELECT: &str = r#"select w.id, w.url, coalesce(w.events, '{}')::text[], w.enabled, w."failureCount",
    w."lastDeliveryAt", w."createdAt", w."adminDisabledAt", w."adminDisabledReason", u.id, u.handle, u.name
    from webhook_endpoint w join "user" u on u.id = w."userId""#;

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
struct Figures {
    deliveries: i64,
    failed: i64,
    failure_rate: Option<f64>,
    median_ms: Option<f64>,
}

#[derive(Serialize)]
struct Owner {
    id: String,
    handle: Option<String>,
    name: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Hook {
    id: String,
    owner: Owner,
    url: String,
    host: String,
    events: Vec<String>,
    status: &'static str,
    failure_count: i32,
    last_delivery_at: Option<At>,
    created_at: At,
    figures: Figures,
    admin_disabled_at: Option<At>,
    admin_disabled_reason: Option<String>,
}

struct Parts {
    scheme: String,
    host: String,
    path: String,
    tail: String,
}

/// The host of a webhook as written, or nothing when it is no address.
pub(super) fn host_of(url: &str) -> String {
    parse(url).map(|parts| parts.host).unwrap_or_default()
}

/// `parse`: `^(https?):\/\/([^/?#]*)([^?#]*)(.*)$`.
fn parse(url: &str) -> Option<Parts> {
    let url = js::trim(url);
    let (scheme, rest) = url.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, rest) = rest.split_at(end);
    let host = authority.rsplit('@').next().unwrap_or("").to_lowercase();
    if host.is_empty() {
        return None;
    }
    let end = rest.find(['?', '#']).unwrap_or(rest.len());
    let (path, tail) = rest.split_at(end);
    Some(Parts { scheme, host, path: path.to_owned(), tail: tail.to_owned() })
}

/// `looksLikeToken`.
fn looks_like_token(segment: &str) -> bool {
    let text = js::decode_component(segment).unwrap_or_else(|| segment.to_owned());
    let plain = text.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.~+=-".contains(&b));
    plain
        && (text.len() >= 32
            || text.len() >= 16
                && text.bytes().any(|b| b.is_ascii_digit())
                && text.bytes().any(|b| b.is_ascii_alphabetic()))
}

/// `redactWebhookUrl`.
pub(super) fn redact_url(url: &str) -> Option<String> {
    let parts = parse(url)?;
    let segments: Vec<&str> = parts.path.split('/').filter(|segment| !segment.is_empty()).collect();
    let first = segments.first().copied();
    let masked = first.is_some_and(looks_like_token);
    // `^https?:\/\/[^/?#]*@`
    let userinfo = js::trim(url)
        .split_once("://")
        .is_some_and(|(_, rest)| rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())].contains('@'));
    let cut = masked || segments.len() > 1 || !parts.tail.is_empty() || userinfo;
    let shown = match first {
        None => String::new(),
        Some(_) if masked => "/".to_owned(),
        Some(first) => format!("/{first}"),
    };
    Some(format!("{}://{}{shown}{}", parts.scheme, parts.host, if cut { "…" } else { "" }))
}

fn same(a: char, b: char) -> bool {
    a == b || a.to_lowercase().eq(b.to_lowercase()) || a.to_uppercase().eq(b.to_uppercase())
}

/// How many bytes of `text` the piece takes up at its start, whatever the case.
fn starts(text: &str, piece: &str) -> Option<usize> {
    let mut given = text.chars();
    let mut length = 0;
    for wanted in piece.chars() {
        let found = given.next().filter(|found| same(*found, wanted))?;
        length += found.len_utf8();
    }
    Some(length)
}

/// `text.replace(piece, …)` with the flags `gi`.
fn replace_piece(text: &str, piece: &str, with: impl Fn(&str) -> &'static str) -> String {
    let mut out = String::new();
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        if let Some(length) = starts(rest, piece) {
            out.push_str(with(&rest[..length]));
            at += length;
        } else if let Some(c) = rest.chars().next() {
            out.push(c);
            at += c.len_utf8();
        }
    }
    out
}

/// `URL_IN_TEXT`.
fn replace_urls(text: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        let scheme = starts(rest, "https://").or_else(|| starts(rest, "http://"));
        if let Some(scheme) = scheme {
            let tail = &rest[scheme..];
            let end = tail.find(|c: char| js::is_space(c) || "\"'<>)]".contains(c)).unwrap_or(tail.len());
            if end > 0 {
                let url = &rest[..scheme + end];
                out.push_str(&redact_url(url).unwrap_or_else(|| REDACTED.to_owned()));
                at += url.len();
                continue;
            }
        }
        let Some(c) = rest.chars().next() else { break };
        out.push(c);
        at += c.len_utf8();
    }
    out
}

const REDACTED: &str = "[redacted]";

fn word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// `\b`, before the byte at `at`.
fn boundary(text: &[u8], at: usize) -> bool {
    let before = at > 0 && word(text[at - 1]);
    let after = at < text.len() && word(text[at]);
    before != after
}

/// `\b(Bearer|Basic|Token)\s+[A-Za-z0-9._~+/=-]{6,}`, all and in any case.
fn replace_credentials(text: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        let named = ["Bearer", "Basic", "Token"].iter().find_map(|name| starts(rest, name));
        if let Some(named) = named.filter(|_| boundary(text.as_bytes(), at)) {
            let after = &rest[named..];
            let value = after.trim_start_matches(js::is_space);
            let spaces = after.len() - value.len();
            let length = value.bytes().take_while(|b| b.is_ascii_alphanumeric() || b"._~+/=-".contains(b)).count();
            if spaces > 0 && length >= 6 {
                out.push_str(&rest[..named]);
                out.push(' ');
                out.push_str(REDACTED);
                at += named + spaces + length;
                continue;
            }
        }
        let Some(c) = rest.chars().next() else { break };
        out.push(c);
        at += c.len_utf8();
    }
    out
}

/// `\b(?=[A-Za-z0-9_-]*\d)[A-Za-z0-9_-]{32,}\b`, all.
fn replace_runs(text: &str) -> String {
    let bytes = text.as_bytes();
    let opaque = |b: &u8| word(*b) || *b == b'-';
    let mut out = String::new();
    let mut kept = 0;
    let mut at = 0;
    while at < bytes.len() {
        if boundary(bytes, at) {
            let end = at + bytes[at..].iter().take_while(|b| opaque(b)).count();
            if end - at >= 32 && bytes[at..end].iter().any(u8::is_ascii_digit) {
                if let Some(last) = (at + 32..=end).rev().find(|last| boundary(bytes, *last)) {
                    out.push_str(&text[kept..at]);
                    out.push_str(REDACTED);
                    kept = last;
                    at = last;
                    continue;
                }
            }
        }
        at += 1;
    }
    out.push_str(&text[kept..]);
    out
}

/// `adminErrorText`: the endpoint's URL taken out of what the receiver said, then cut.
fn error_text(text: &str, url: &str) -> String {
    let mut pieces: Vec<String> = vec![js::trim(url).to_owned()];
    if let Some(parts) = parse(url) {
        let bare = parts.tail.strip_prefix(['?', '#']).unwrap_or(&parts.tail);
        pieces.push(format!("{}{}", parts.path, parts.tail));
        pieces.push(parts.path.clone());
        pieces.push(parts.tail.clone());
        pieces.push(bare.to_owned());
        pieces.extend(parts.path.split('/').filter(|piece| js::len(piece) >= 8).map(str::to_owned));
        for pair in bare.split(['&', '#']) {
            let value = pair.split_once('=').map_or(pair, |(_, value)| value);
            if js::len(value) >= 6 {
                pieces.push(value.to_owned());
            }
        }
    }
    let mut usable: Vec<String> = Vec::new();
    for piece in pieces {
        if js::len(&piece) >= 3 && !piece.chars().all(|c| "/?#".contains(c)) && !usable.contains(&piece) {
            usable.push(piece);
        }
    }
    usable.sort_by_key(|piece| std::cmp::Reverse(js::len(piece)));
    let mut out = text.to_owned();
    for piece in &usable {
        out =
            replace_piece(&out, piece, |found| if starts(found, "http").is_some() { "\u{0}U\u{0}" } else { REDACTED });
    }
    let own = redact_url(url).unwrap_or_else(|| REDACTED.to_owned());
    out = out.replace("\u{0}U\u{0}", &own);
    let out = replace_runs(&replace_credentials(&replace_urls(&out)));
    js::head(&out, 200).to_owned()
}

async fn figures(ctx: &Ctx, ids: &[String]) -> Result<HashMap<String, Figures>, Fail> {
    let mut out = HashMap::new();
    if ids.is_empty() {
        return Ok(out);
    }
    let since = At::now().plus(-DAY);
    let sql = r#"select "endpointId", count(*), count(*) filter (where status::text = 'DELIVERED'),
        count(*) filter (where status::text = 'FAILED'),
        percentile_cont(0.5) within group (order by "durationMs") filter (where "durationMs" is not null)
        from webhook_delivery where "endpointId" = any($1) and "createdAt" >= $2 group by "endpointId""#;
    for row in ctx.db.all("webhookDelivery.figures", sql, &[&ids, &since]).await? {
        let delivered: i64 = row.try_get(2)?;
        let failed: i64 = row.try_get(3)?;
        let median: Option<f64> = row.try_get(4)?;
        let settled = delivered + failed;
        let figures = Figures {
            deliveries: row.try_get(1)?,
            failed,
            failure_rate: (settled > 0).then(|| failed as f64 / settled as f64),
            median_ms: median.map(|median| (median + 0.5).floor()),
        };
        out.insert(row.try_get(0)?, figures);
    }
    Ok(out)
}

pub(super) async fn hooks(ctx: &Ctx, rows: &[Row]) -> Result<Vec<Hook>, Fail> {
    let ids = rows.iter().map(|row| row.try_get::<_, String>(0)).collect::<Result<Vec<_>, _>>()?;
    let mut figures = figures(ctx, &ids).await?;
    let none = Figures { deliveries: 0, failed: 0, failure_rate: None, median_ms: None };
    let mut out = Vec::new();
    for row in rows {
        let id: String = row.try_get(0)?;
        let url: String = row.try_get(1)?;
        let enabled: bool = row.try_get(3)?;
        let failure_count: i32 = row.try_get(4)?;
        let disabled_at: Option<At> = row.try_get(7)?;
        let status = if disabled_at.is_some() {
            "admin_disabled"
        } else if !enabled {
            if failure_count >= AUTO_DISABLE_FAILURES { "auto_disabled" } else { "disabled" }
        } else if failure_count > 0 {
            "failing"
        } else {
            "active"
        };
        out.push(Hook {
            figures: figures.remove(&id).unwrap_or(none),
            owner: Owner { id: row.try_get(9)?, handle: row.try_get(10)?, name: row.try_get(11)? },
            url: redact_url(&url).unwrap_or_default(),
            host: parse(&url).map(|parts| parts.host).unwrap_or_default(),
            events: row.try_get(2)?,
            status,
            failure_count,
            last_delivery_at: row.try_get(5)?,
            created_at: row.try_get(6)?,
            admin_disabled_at: disabled_at,
            admin_disabled_reason: row.try_get(8)?,
            id,
        });
    }
    Ok(out)
}

/// `^\d{1,16}_[A-Za-z0-9]{1,32}$`.
fn cursor_of(text: &str) -> Option<(At, String)> {
    let (ms, id) = text.split_once('_')?;
    let shaped = (1..=16).contains(&ms.len())
        && ms.bytes().all(|b| b.is_ascii_digit())
        && (1..=32).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_alphanumeric());
    shaped.then_some(())?;
    Some((At(ms.parse().ok()?), id.to_owned()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    webhooks: Vec<Hook>,
    next_cursor: Option<String>,
}

struct Filters {
    filter: Option<String>,
    owner: Option<String>,
    host: Option<String>,
    cursor: Option<(At, String)>,
}

impl Input for Filters {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        let filter = query.one_of("filter", &["failing", "auto_disabled", "admin_disabled", "all"])?;
        let owner = query.trimmed("owner", 0..=40)?;
        if owner.is_some_and(|owner| {
            let bare = owner.strip_prefix('@').unwrap_or(owner);
            !bare.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
        }) {
            return Err(Invalid::Query);
        }
        let host = query.trimmed("host", 0..=253)?;
        if host.is_some_and(|host| host.chars().any(|c| js::is_space(c) || "/?#@:".contains(c))) {
            return Err(Invalid::Query);
        }
        let cursor = match query.last("cursor") {
            None => None,
            Some(cursor) => Some(cursor_of(cursor).ok_or(Invalid::Query)?),
        };
        Ok(Filters {
            filter: filter.map(str::to_owned),
            owner: owner.map(str::to_owned),
            host: host.map(str::to_owned),
            cursor,
        })
    }
}

async fn list(ctx: Ctx, Filters { filter, owner, host, cursor }: Filters) -> Result<Reply, Fail> {
    let mut sql = Sql::new(SELECT);
    sql.push(" where true");
    match filter.as_deref() {
        Some("failing") => {
            sql.push(r#" and w."failureCount" > 0"#);
        }
        Some("auto_disabled") => {
            sql.push(&format!(
                r#" and w.enabled = false and w."failureCount" >= {AUTO_DISABLE_FAILURES}
                    and w."adminDisabledAt" is null"#
            ));
        }
        Some("admin_disabled") => {
            sql.push(r#" and w."adminDisabledAt" is not null"#);
        }
        _ => {}
    }
    if let Some(handle) =
        owner.as_deref().map(|owner| owner.strip_prefix('@').unwrap_or(owner)).filter(|h| !h.is_empty())
    {
        let handle = sql.arg(handle.to_owned());
        sql.push(&format!(" and u.handle ilike {handle}"));
    }
    if let Some(host) = host.as_deref().map(str::to_lowercase).filter(|host| !host.is_empty()) {
        if host.contains('\\') {
            sql.push(" and false");
        } else {
            let prefix = format!("https://{host}");
            let exact = sql.arg(prefix.clone());
            let mut any = vec![format!("w.url ilike {exact}")];
            for end in ["/", "?", "#"] {
                let starting = sql.arg(format!("{prefix}{end}%"));
                any.push(format!("w.url ilike {starting}"));
            }
            let port = sql.arg(format!("{prefix}:%"));
            any.push(format!("(w.url ilike {port} and not w.url like '%@%')"));
            sql.push(&format!(" and ({})", any.join(" or ")));
        }
    }
    if let Some((at, id)) = cursor {
        let at = sql.arg(at);
        let id = sql.arg(id);
        sql.push(&format!(r#" and (w."createdAt" < {at} or w."createdAt" = {at} and w.id < {id})"#));
    }
    sql.push(&format!(r#" order by w."createdAt" desc, w.id desc limit {}"#, PAGE + 1));
    let mut rows = sql.all(&ctx.db, "webhookEndpoint.page").await?;
    let more = rows.len() > PAGE;
    rows.truncate(PAGE);
    let webhooks = hooks(&ctx, &rows).await?;
    let next_cursor = webhooks.last().filter(|_| more).map(|last| format!("{}_{}", last.created_at.0, last.id));
    Reply::json(&Page { webhooks, next_cursor })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Delivery {
    id: String,
    event: String,
    status: String,
    response_status: Option<i32>,
    duration_ms: Option<i32>,
    error: Option<String>,
    created_at: At,
}

#[derive(Serialize)]
struct Detail {
    webhook: Hook,
    deliveries: Vec<Delivery>,
}

async fn detail(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    let rows = ctx.db.all("webhookEndpoint.one", &format!("{SELECT} where w.id = $1"), &[&id]).await?;
    let Some(row) = rows.first() else { return Ok(Reply::error(404, "Webhook not found")) };
    let url: String = row.try_get(1)?;
    let Some(webhook) = hooks(&ctx, &rows).await?.pop() else {
        return Ok(Reply::error(404, "Webhook not found"));
    };
    let sql = r#"select id, event::text, status::text, "responseStatus", "durationMs", error, "createdAt"
        from webhook_delivery where "endpointId" = $1 order by "createdAt" desc, id desc limit 50"#;
    let mut deliveries = Vec::new();
    for row in ctx.db.all("webhookDelivery.recent", sql, &[&id]).await? {
        let error: Option<String> = row.try_get(5)?;
        deliveries.push(Delivery {
            id: row.try_get(0)?,
            event: row.try_get(1)?,
            status: row.try_get(2)?,
            response_status: row.try_get(3)?,
            duration_ms: row.try_get(4)?,
            error: error.map(|error| error_text(&error, &url)),
            created_at: row.try_get(6)?,
        });
    }
    Reply::json(&Detail { webhook, deliveries })
}
