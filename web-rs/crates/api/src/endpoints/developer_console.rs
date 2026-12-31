//! A member's own keys and webhooks, as the developer console has them (`lib/developer`): every statement names the
//! member, so another's key is as missing as one that never was. A test event and a redelivery call another site and
//! stay Node's.

use std::collections::HashMap;

use base64::Engine;
use http::{Method, StatusCode, header};
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::{Arg, Sql};
use crate::developer::{address, hash_key};
use crate::developer_input::whole;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, endpoint};
use crate::endpoints::v1_webhooks::{events_of, new_secret, wrong_address};
use crate::entitle::{self, Tier};
use crate::fail::Fail;
use crate::js::{self, At, DAY, Json};
use crate::limit::{Limit, READ};
use crate::reply::{Json as Said, Reply};
use crate::valid;

const KEYS: Limit = Limit::new("mutation:developer/keys/:id", 30.0, 60_000).by_member();
const WEBHOOKS: Limit = Limit::new("mutation:developer/webhooks/:id", 30.0, 60_000).by_member();
const MOST_KEYS: i64 = 10;
const MOST_WEBHOOKS: i64 = 10;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/developer/keys", keys),
        endpoint(Method::POST, "/api/developer/keys", create_key).empty_body(),
        endpoint(Method::PATCH, "/api/developer/keys/$id", change_key).limit(KEYS).empty_body(),
        endpoint(Method::DELETE, "/api/developer/keys/$id", revoke_key).limit(KEYS),
        endpoint(Method::GET, "/api/developer/keys/$id/usage", usage),
        endpoint(Method::GET, "/api/developer/webhooks", webhooks).limit(READ),
        endpoint(Method::POST, "/api/developer/webhooks", register)
            .limit(Limit::new("mutation:developer/webhooks", 30.0, 60_000).by_member()),
        endpoint(Method::PATCH, "/api/developer/webhooks/$id", edit).limit(WEBHOOKS),
        endpoint(Method::GET, "/api/developer/webhooks/$id", webhook).limit(READ),
        endpoint(Method::DELETE, "/api/developer/webhooks/$id", delete_webhook).limit(WEBHOOKS),
        endpoint(Method::POST, "/api/developer/webhooks/$id/rotate", rotate)
            .limit(Limit::new("mutation:developer/webhooks/:id/rotate", 30.0, 60_000).by_member()),
    ]
}

fn refused(status: u16, error: &str) -> Fail {
    Reply::error(status, error).into()
}

/// `tierMinuteLimit`.
fn minute_limit(ctx: &Ctx, tier: Tier) -> i64 {
    let name = match tier {
        Tier::Free => "free",
        Tier::Starter => "starter",
        Tier::Pro => "pro",
        Tier::Enterprise => "enterprise",
    };
    ctx.build.developer.minute_limits.get(name).map_or(120, |most| *most as i64)
}

/// A new secret of `bytes` random bytes, as `randomBytes(n).toString('base64url')`.
fn secret<const N: usize>() -> Result<String, Fail> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).map_err(Fail::broke)?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes))
}

// ─── Keys ────────────────────────────────────────────────────────────────

/// What Zod says a value is that is none of what was asked for.
fn kind(value: Option<&Json>) -> &'static str {
    match value {
        None => "undefined",
        Some(Json::Null) => "null",
        Some(Json::Bool(_)) => "boolean",
        Some(Json::Number(n)) if n.is_infinite() => "Infinity",
        Some(Json::Number(_)) => "number",
        Some(Json::String(_)) => "string",
        Some(Json::Array(_)) => "array",
        Some(Json::Object(_)) => "object",
    }
}

fn expected(what: &str, value: Option<&Json>) -> String {
    format!("Invalid input: expected {what}, received {}", kind(value))
}

/// `z.number().int().min(least).max(most)`.
fn integer(value: &Json, least: i64, most: i64) -> Result<i64, String> {
    let number = value.as_f64().filter(|n| n.is_finite()).ok_or_else(|| expected("number", Some(value)))?;
    let text = js::stringify(&number).map(|text| String::from_utf8_lossy(&text).into_owned()).unwrap_or_default();
    let checked = whole(Some(&text), least, most)?;
    checked.ok_or_else(|| expected("number", Some(value)))
}

/// What `createKeyBody` and `patchKeyBody` hold in common, read in their order.
struct Asked {
    name: Option<String>,
    scopes: Option<Vec<String>>,
    /// The inner `None` for `null`.
    days: Option<Option<i64>>,
    /// `testMode` of a new key, `rotate` of one that is changed.
    flag: bool,
    cidrs: Option<Vec<String>>,
    per_minute: Option<Option<i64>>,
}

fn asked(body: &Json, creating: bool) -> Result<Asked, String> {
    let Some(fields) = body.as_object() else { return Err(expected("object", Some(body))) };
    let field = |name: &str| fields.iter().find(|(known, _)| known == name).map(|(_, value)| value);
    let name = match field("name") {
        None if !creating => None,
        value => {
            let name = value.and_then(Json::as_str).ok_or_else(|| expected("string", value))?;
            crate::developer_input::text(Some(name), 1, 100)?;
            Some(name.to_owned())
        }
    };
    let texts = |value: &Json, longest: Option<usize>| -> Result<Vec<String>, String> {
        let list = value.as_array().ok_or_else(|| expected("array", Some(value)))?;
        let mut all = Vec::new();
        for item in list {
            let text = item.as_str().ok_or_else(|| expected("string", Some(item)))?;
            if let Some(longest) = longest {
                crate::developer_input::text(Some(text), 0, longest)?;
            }
            all.push(text.to_owned());
        }
        Ok(all)
    };
    let scopes = field("scopes").map(|value| texts(value, None)).transpose()?;
    let number = |name: &str, most: i64, nullable: bool| -> Result<Option<Option<i64>>, String> {
        match field(name) {
            None => Ok(None),
            Some(Json::Null) if nullable => Ok(Some(None)),
            Some(value) => Ok(Some(Some(integer(value, 1, most)?))),
        }
    };
    let days = number("expiresInDays", 365, !creating)?;
    let flag_name = if creating { "testMode" } else { "rotate" };
    let flag = match field(flag_name) {
        None => false,
        Some(value) => value.as_bool().ok_or_else(|| expected("boolean", Some(value)))?,
    };
    let cidrs = match field("allowedCidrs") {
        None => None,
        Some(value) => {
            let lines = texts(value, Some(64))?;
            if lines.len() > 100 {
                return Err("Too big: expected array to have <=100 items".to_owned());
            }
            let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
            Some(address::list(&lines)?)
        }
    };
    let per_minute = number("rateLimitPerMinute", 100_000, true)?;
    Ok(Asked { name, scopes, days, flag, cidrs, per_minute })
}

struct Create(Asked);
struct Change(Asked);

/// `verboseValidationErrors`: the first thing wrong is said.
fn saying(why: String) -> Invalid {
    Invalid::Saying(Box::new(Reply::error(400, &why)))
}

impl Input for Create {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        asked(given.body, true).map(Create).map_err(saying)
    }
}

impl Input for Change {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        asked(given.body, false).map(Change).map_err(saying)
    }
}

/// `normalizeScopes`: the known ones, each once.
fn scopes_of(ctx: &Ctx, asked: &[String]) -> Vec<String> {
    let known = |id: &str| {
        matches!(id, "*" | "read:*" | "write:*" | "manage:*")
            || ctx.build.developer.all_scopes.iter().any(|scope| scope == id)
    };
    let mut kept: Vec<String> = Vec::new();
    for raw in asked {
        let id = js::trim(raw);
        if known(id) && !kept.iter().any(|one| one == id) {
            kept.push(id.to_owned());
        }
    }
    kept
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct KeyShown {
    id: String,
    name: String,
    prefix: String,
    last_four: Option<String>,
    scopes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    test_mode: Option<bool>,
    expires_at: Option<At>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_used_at: Option<Option<At>>,
    created_at: At,
    allowed_cidrs: Vec<String>,
    rate_limit_per_minute: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    suspended_at: Option<Option<At>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    suspend_reason: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    refusals: Option<Refusals>,
    /// The secret itself, once, when it has just been made.
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<String>,
}

#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
struct Refusals {
    count: i64,
    last_prefix: Option<String>,
}

const KEY: &str = r#"id, name, prefix, "lastFour", scopes, "expiresAt", "lastUsedAt", "createdAt",
    coalesce("allowedCidrs", '{}'), "rateLimitPerMinute""#;

fn key_of(row: &Row) -> Result<KeyShown, Fail> {
    Ok(KeyShown {
        id: row.try_get(0)?,
        name: row.try_get(1)?,
        prefix: row.try_get(2)?,
        last_four: row.try_get(3)?,
        scopes: row.try_get(4)?,
        test_mode: None,
        expires_at: row.try_get(5)?,
        last_used_at: Some(row.try_get(6)?),
        created_at: row.try_get(7)?,
        allowed_cidrs: row.try_get(8)?,
        rate_limit_per_minute: row.try_get(9)?,
        suspended_at: None,
        suspend_reason: None,
        refusals: None,
        key: None,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct KeyList {
    keys: Vec<KeyShown>,
    max_rate_limit_per_minute: i64,
    has_api_access: bool,
    tier: Tier,
    available_scopes: Vec<String>,
}

async fn keys(ctx: Ctx, (): ()) -> Result<Said<KeyList>, Fail> {
    let member = ctx.me()?.id.clone();
    let sql = format!(
        r#"select {KEY}, "testMode", "suspendedAt", "suspendReason" from developer_api_key
        where "userId" = $1 and "revokedAt" is null order by "createdAt" desc, id asc"#
    );
    let args: [&dyn Arg; 1] = [&member];
    let (tier, rows) =
        tokio::try_join!(entitle::tier(&ctx.app, &member), ctx.db.all("developerApiKey.list", &sql, &args))?;
    let mut keys = rows
        .iter()
        .map(|row| {
            Ok(KeyShown {
                test_mode: Some(row.try_get(10)?),
                suspended_at: Some(row.try_get(11)?),
                suspend_reason: Some(row.try_get(12)?),
                ..key_of(row)?
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    // `getKeyRefusalSummaries`: the last seven days of each key that restricts its addresses.
    let restricted: Vec<String> =
        keys.iter().filter(|key| !key.allowed_cidrs.is_empty()).map(|key| key.id.clone()).collect();
    let mut refusals: HashMap<String, Refusals> = HashMap::new();
    if !restricted.is_empty() {
        let since = At::now().plus(-6 * DAY).to_string()[..10].to_owned();
        let sql = r#"select "keyId", count, "lastPrefix" from api_key_refusal_daily
            where "keyId" = any($1) and day >= $2 order by day desc, "keyId" asc"#;
        let args: [&dyn Arg; 2] = [&restricted, &since];
        for row in ctx.db.all("apiKeyRefusalDaily.summaries", sql, &args).await? {
            let summary = refusals.entry(row.try_get(0)?).or_default();
            summary.count += i64::from(row.try_get::<_, i32>(1)?);
            if summary.last_prefix.is_none() {
                summary.last_prefix = row.try_get(2)?;
            }
        }
    }
    for key in &mut keys {
        key.refusals = Some(refusals.get(&key.id).cloned().unwrap_or_default());
    }
    Ok(Said(KeyList {
        keys,
        max_rate_limit_per_minute: minute_limit(&ctx, tier),
        has_api_access: tier >= Tier::Starter,
        tier,
        available_scopes: ctx.build.developer.all_scopes.clone(),
    }))
}

fn too_many_a_minute(most: i64) -> Fail {
    refused(400, &format!("Requests per minute can be at most {most} on your plan."))
}

async fn create_key(ctx: Ctx, Create(asked): Create) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    let tier = entitle::tier(&ctx.app, &member).await?;
    if tier < Tier::Starter {
        return Err(refused(403, "A Pro subscription or higher is required to use the developer API."));
    }
    let most = minute_limit(&ctx, tier);
    let per_minute = asked.per_minute.flatten();
    if per_minute.is_some_and(|asked| asked > most) {
        return Err(too_many_a_minute(most));
    }
    let made = Limit::new("apikey-create", 10.0, 60_000);
    if ctx.limiter.check_here(&made, &ctx.ip()).is_some() {
        return Err(refused(429, "Too many requests"));
    }
    let sql = r#"select count(*) from developer_api_key where "userId" = $1 and "revokedAt" is null"#;
    let count: i64 = match ctx.db.one("developerApiKey.count", sql, &[&member]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    if count >= MOST_KEYS {
        return Err(refused(400, "You can have at most 10 active keys."));
    }
    let scopes = match &asked.scopes {
        Some(asked) => scopes_of(&ctx, asked),
        None => ctx.build.developer.default_scopes.clone(),
    };
    let expires = asked.days.flatten().map(|days| At::now().plus(days * DAY));
    let test = asked.flag;
    let plain = format!("{}{}", if test { "rmh_test_" } else { "rmh_live_" }, secret::<24>()?);
    let (prefix, last_four) = (plain[..14].to_owned(), plain[plain.len() - 4..].to_owned());
    let name = js::trim(asked.name.as_deref().unwrap_or_default()).to_owned();
    let per_minute = per_minute.map(|n| n as i32);
    let sql = format!(
        r#"insert into developer_api_key (id, "userId", name, prefix, "hashedKey", "lastFour", scopes, "expiresAt",
        "testMode", "allowedCidrs", "rateLimitPerMinute") values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
        returning {KEY}"#
    );
    let (id, hashed, cidrs) = (crate::id::cuid(), hash_key(&plain), asked.cidrs.unwrap_or_default());
    let args: [&dyn Arg; 11] =
        [&id, &member, &name, &prefix, &hashed, &last_four, &scopes, &expires, &test, &cidrs, &per_minute];
    let row = ctx.db.one("developerApiKey.create", &sql, &args).await?.ok_or_else(|| Fail::broke("no key"))?;
    let key = KeyShown { last_used_at: None, key: Some(plain), ..key_of(&row)? };
    Ok(Reply::json(&key)?.status(StatusCode::CREATED))
}

/// The key's row, if it is the member's: whether it is revoked.
async fn own_key(ctx: &Ctx, id: &str) -> Result<bool, Fail> {
    let sql = r#"select "userId", "revokedAt" from developer_api_key where id = $1"#;
    let row = ctx.db.one("developerApiKey.own", sql, &[&id]).await?;
    match row {
        Some(row) if row.try_get::<_, &str>(0)? == ctx.me()?.id => Ok(row.try_get::<_, Option<At>>(1)?.is_some()),
        _ => Err(refused(404, "Not found")),
    }
}

async fn change_key(ctx: Ctx, Change(asked): Change) -> Result<Said<KeyShown>, Fail> {
    let id = ctx.param("id").to_owned();
    if own_key(&ctx, &id).await? {
        return Err(refused(400, "Key has been revoked"));
    }
    let member = ctx.me()?.id.clone();
    if let Some(Some(per_minute)) = asked.per_minute {
        let most = minute_limit(&ctx, entitle::tier(&ctx.app, &member).await?);
        if per_minute > most {
            return Err(too_many_a_minute(most));
        }
    }
    let mut sql = Sql::new("update developer_api_key set id = id");
    if let Some(cidrs) = asked.cidrs {
        let cidrs = sql.arg(cidrs);
        sql.push(&format!(r#", "allowedCidrs" = {cidrs}"#));
    }
    if let Some(per_minute) = asked.per_minute {
        let per_minute = sql.arg(per_minute.map(|n| n as i32));
        sql.push(&format!(r#", "rateLimitPerMinute" = {per_minute}"#));
    }
    if let Some(name) = &asked.name {
        let name = sql.arg(js::trim(name).to_owned());
        sql.push(&format!(", name = {name}"));
    }
    if let Some(scopes) = &asked.scopes {
        let scopes = sql.arg(scopes_of(&ctx, scopes));
        sql.push(&format!(", scopes = {scopes}"));
    }
    if let Some(days) = asked.days {
        let expires = sql.arg(days.map(|days| At::now().plus(days * DAY)));
        sql.push(&format!(r#", "expiresAt" = {expires}"#));
    }
    // A new secret: the old one stops at once.
    let mut plain = None;
    if asked.flag {
        let new = format!("rmh_live_{}", secret::<24>()?);
        let hashed = sql.arg(hash_key(&new));
        let prefix = sql.arg(new[..14].to_owned());
        let last_four = sql.arg(new[new.len() - 4..].to_owned());
        sql.push(&format!(r#", "hashedKey" = {hashed}, prefix = {prefix}, "lastFour" = {last_four}"#));
        plain = Some(new);
    }
    let (at, of) = (sql.arg(id), sql.arg(member));
    sql.push(&format!(r#" where id = {at} and "userId" = {of} returning {KEY}"#));
    let row = sql.one(&ctx.db, "developerApiKey.update").await?.ok_or_else(|| refused(404, "Not found"))?;
    Ok(Said(KeyShown { key: plain, ..key_of(&row)? }))
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

async fn revoke_key(ctx: Ctx, (): ()) -> Result<Said<Success>, Fail> {
    let id = ctx.param("id").to_owned();
    if !own_key(&ctx, &id).await? {
        let sql = r#"update developer_api_key set "revokedAt" = $3 where id = $1 and "userId" = $2"#;
        let args: [&dyn Arg; 3] = [&id, &ctx.me()?.id, &At::now()];
        ctx.db.all("developerApiKey.revoke", sql, &args).await?;
    }
    Ok(Said(Success { success: true }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Day {
    date: String,
    requests: i64,
    units: i64,
    client_errors: i64,
    server_errors: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Totals {
    requests: i64,
    units: i64,
    client_errors: i64,
    server_errors: i64,
}

#[derive(Serialize)]
struct Named {
    id: String,
    name: String,
}

#[derive(Serialize)]
struct UsageShown {
    key: Named,
    days: i64,
    usage: Vec<Day>,
    totals: Totals,
}

async fn usage(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    if let Some(limited) = ctx.limiter.check_here(&READ, &format!("u:{member}")) {
        return Ok(limited);
    }
    let id = ctx.param("id").to_owned();
    let sql = r#"select id, name from developer_api_key where id = $1 and "userId" = $2"#;
    let args: [&dyn Arg; 2] = [&id, &member];
    let row = ctx.db.one("developerApiKey.named", sql, &args).await?;
    let Some(row) = row else { return Err(refused(404, "Key not found")) };
    let key = Named { id: row.try_get(0)?, name: row.try_get(1)? };
    // `Number(null)` is 0, which is one day.
    let asked = query.first("days").map_or(0.0, js::number);
    let days = if asked.is_finite() { asked.trunc().clamp(1.0, 90.0) as i64 } else { 30 };
    let start = At::now().plus(-(days - 1) * DAY);
    let day = |n: i64| start.plus(n * DAY).to_string()[..10].to_owned();
    let sql = r#"select day, requests, units, "clientErrors", "serverErrors" from api_usage_daily
        where "keyId" = $1 and day >= $2 order by day asc"#;
    let from = day(0).replace('-', "");
    let args: [&dyn Arg; 2] = [&key.id, &from];
    let mut counted: HashMap<String, [i64; 4]> = HashMap::new();
    for row in ctx.db.all("apiUsageDaily.ofKey", sql, &args).await? {
        let n = |at: usize| row.try_get::<_, i32>(at).map(i64::from);
        counted.insert(row.try_get(0)?, [n(1)?, n(2)?, n(3)?, n(4)?]);
    }
    let usage: Vec<Day> = (0..days)
        .map(|n| {
            let date = day(n);
            let [requests, units, client_errors, server_errors] =
                counted.get(&date.replace('-', "")).copied().unwrap_or_default();
            Day { date, requests, units, client_errors, server_errors }
        })
        .collect();
    let sum = |of: fn(&Day) -> i64| usage.iter().map(of).sum();
    let totals = Totals {
        requests: sum(|d| d.requests),
        units: sum(|d| d.units),
        client_errors: sum(|d| d.client_errors),
        server_errors: sum(|d| d.server_errors),
    };
    let reply = Reply::json(&UsageShown { key, days, usage, totals })?;
    Ok(reply.header(header::CACHE_CONTROL, "private, no-store"))
}

// ─── Webhooks ────────────────────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Hook {
    id: String,
    url: String,
    description: Option<String>,
    events: Vec<String>,
    enabled: bool,
    failure_count: i32,
    last_delivery_at: Option<At>,
    created_at: At,
    health: &'static str,
    disabled_reason: Option<String>,
    previous_secret_expires_at: Option<At>,
    admin_disabled: Option<AdminDisabled>,
}

#[derive(Serialize)]
struct AdminDisabled {
    at: At,
    reason: String,
}

const HOOK: &str = r#"id, url, description, events, enabled, "failureCount", "lastDeliveryAt", "createdAt",
    "previousSecretExpiresAt", "adminDisabledAt", "adminDisabledReason""#;

/// `serializeEndpoints`: the rows with the health of each one's last 20 deliveries, and why those that are off are.
async fn shown(ctx: &Ctx, rows: &[Row]) -> Result<Vec<Hook>, Fail> {
    let ids = rows.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;
    let mut counts: HashMap<String, (i64, i64)> = HashMap::new();
    let mut reasons: HashMap<String, String> = HashMap::new();
    if !ids.is_empty() {
        let sql = r#"select "endpointId", count(*) filter (where status::text = 'DELIVERED'),
            count(*) filter (where status::text = 'FAILED')
            from (select "endpointId", status,
                row_number() over (partition by "endpointId" order by "createdAt" desc, id desc) as rn
                from webhook_delivery where "endpointId" = any($1)) ranked
            where rn <= 20 group by "endpointId""#;
        for row in ctx.db.all("webhookDelivery.health", sql, &[&ids]).await? {
            counts.insert(row.try_get(0)?, (row.try_get(1)?, row.try_get(2)?));
        }
        let off = rows
            .iter()
            .filter(|row| !row.get::<_, bool>(4))
            .map(|row| row.try_get(0))
            .collect::<Result<Vec<String>, _>>()?;
        if !off.is_empty() {
            let sql = r#"select distinct on ("endpointId") "endpointId", error from webhook_delivery
                where "endpointId" = any($1) and error is not null
                order by "endpointId", "createdAt" desc, id desc"#;
            for row in ctx.db.all("webhookDelivery.reasons", sql, &[&off]).await? {
                reasons.insert(row.try_get(0)?, row.try_get(1)?);
            }
        }
    }
    let now = At::now();
    rows.iter()
        .map(|row| {
            let id: String = row.try_get(0)?;
            let enabled: bool = row.try_get(4)?;
            let (delivered, failed) = counts.get(&id).copied().unwrap_or_default();
            // `webhookHealth`.
            let health = match (delivered + failed, failed) {
                (0, _) => "idle",
                (_, 0) => "healthy",
                (settled, failed) if failed * 2 >= settled => "failing",
                _ => "degraded",
            };
            let overlap: Option<At> = row.try_get(8)?;
            let admin = match row.try_get::<_, Option<At>>(9)? {
                Some(at) => {
                    Some(AdminDisabled { at, reason: row.try_get::<_, Option<String>>(10)?.unwrap_or_default() })
                }
                None => None,
            };
            Ok(Hook {
                url: row.try_get(1)?,
                description: row.try_get(2)?,
                events: row.try_get(3)?,
                enabled,
                failure_count: row.try_get(5)?,
                last_delivery_at: row.try_get(6)?,
                created_at: row.try_get(7)?,
                health,
                disabled_reason: reasons.get(&id).filter(|reason| !enabled && !reason.is_empty()).cloned(),
                previous_secret_expires_at: overlap.filter(|until| *until > now),
                admin_disabled: admin,
                id,
            })
        })
        .collect()
}

#[derive(Serialize)]
struct Hooks {
    endpoints: Vec<Hook>,
    max: i64,
}

async fn webhooks(ctx: Ctx, (): ()) -> Result<Said<Hooks>, Fail> {
    let sql = format!(r#"select {HOOK} from webhook_endpoint where "userId" = $1 order by "createdAt" desc, id desc"#);
    let rows = ctx.db.all("webhookEndpoint.list", &sql, &[&ctx.me()?.id]).await?;
    Ok(Said(Hooks { endpoints: shown(&ctx, &rows).await?, max: MOST_WEBHOOKS }))
}

fn no_webhook() -> Fail {
    refused(404, "Webhook not found")
}

/// `readEndpoint`.
async fn own_webhook(ctx: &Ctx, id: &str) -> Result<Hook, Fail> {
    let sql = format!(r#"select {HOOK} from webhook_endpoint where id = $1 and "userId" = $2"#);
    let args: [&dyn Arg; 2] = [&id, &ctx.me()?.id];
    let rows = ctx.db.all("webhookEndpoint.one", &sql, &args).await?;
    shown(ctx, &rows).await?.pop().ok_or_else(no_webhook)
}

/// `deliveriesQuery`.
struct Deliveries {
    status: Option<&'static str>,
    event: Option<String>,
    /// `<createdAt in ms>_<id>`.
    cursor: Option<(At, String)>,
}

impl Input for Deliveries {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let wrong = |_| Invalid::Query;
        let status = given.query.last("status");
        let status =
            crate::developer_input::one_of(status, &["all", "delivered", "pending", "failed"]).map_err(wrong)?;
        let event = given.query.last("event");
        crate::developer_input::text(event, 0, 64).map_err(wrong)?;
        let cursor = match given.query.last("cursor") {
            None => None,
            Some(text) => Some(
                text.split_once('_')
                    .filter(|(ms, id)| {
                        (1..=16).contains(&ms.len())
                            && ms.bytes().all(|b| b.is_ascii_digit())
                            && (1..=32).contains(&id.len())
                            && id.bytes().all(|b| b.is_ascii_alphanumeric())
                    })
                    .and_then(|(ms, id)| Some((At(ms.parse().ok()?), id.to_owned())))
                    .ok_or(Invalid::Query)?,
            ),
        };
        Ok(Deliveries { status, event: event.map(str::to_owned), cursor })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Delivery {
    id: String,
    event: String,
    status: String,
    attempts: i32,
    response_status: Option<i32>,
    duration_ms: Option<i32>,
    error: Option<String>,
    created_at: At,
    delivered_at: Option<At>,
    redelivery_of_id: Option<String>,
    payload: Json,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HookPage {
    endpoint: Hook,
    deliveries: Vec<Delivery>,
    next_cursor: Option<String>,
}

async fn webhook(ctx: Ctx, asked: Deliveries) -> Result<Said<HookPage>, Fail> {
    let id = ctx.param("id").to_owned();
    let endpoint = own_webhook(&ctx, &id).await?;
    let mut sql = Sql::new(
        r#"select id, event, status::text, attempts, "responseStatus", "durationMs", error, "createdAt",
        "deliveredAt", "redeliveryOfId", payload from webhook_delivery"#,
    );
    let of = sql.arg(id);
    sql.push(&format!(r#" where "endpointId" = {of}"#));
    if let Some(status) = asked.status.filter(|status| *status != "all") {
        let status = sql.arg(status.to_ascii_uppercase());
        sql.push(&format!(" and status::text = {status}"));
    }
    if let Some(event) = asked.event.filter(|event| !event.is_empty()) {
        let event = sql.arg(event);
        sql.push(&format!(" and event = {event}"));
    }
    if let Some((at, after)) = asked.cursor {
        let (at, after) = (sql.arg(at), sql.arg(after));
        sql.push(&format!(r#" and ("createdAt" < {at} or ("createdAt" = {at} and id < {after}))"#));
    }
    sql.push(r#" order by "createdAt" desc, id desc limit 26"#);
    let mut rows = sql.all(&ctx.db, "webhookDelivery.page").await?;
    let more = rows.len() > 25;
    rows.truncate(25);
    let deliveries = rows
        .iter()
        .map(|row| {
            Ok(Delivery {
                id: row.try_get(0)?,
                event: row.try_get(1)?,
                status: row.try_get(2)?,
                attempts: row.try_get(3)?,
                response_status: row.try_get(4)?,
                duration_ms: row.try_get(5)?,
                error: row.try_get(6)?,
                created_at: row.try_get(7)?,
                delivered_at: row.try_get(8)?,
                redelivery_of_id: row.try_get(9)?,
                payload: row.try_get(10)?,
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    let next_cursor = deliveries.last().filter(|_| more).map(|last| format!("{}_{}", last.created_at.0, last.id));
    Ok(Said(HookPage { endpoint, deliveries, next_cursor }))
}

async fn delete_webhook(ctx: Ctx, (): ()) -> Result<Said<Success>, Fail> {
    let id = ctx.param("id").to_owned();
    let sql = r#"delete from webhook_endpoint where id = $1 and "userId" = $2 returning id"#;
    let args: [&dyn Arg; 2] = [&id, &ctx.me()?.id];
    if ctx.db.all("webhookEndpoint.delete", sql, &args).await?.is_empty() {
        return Err(no_webhook());
    }
    Ok(Said(Success { success: true }))
}

#[derive(Serialize)]
struct Rotated {
    endpoint: Hook,
    secret: String,
}

/// The old secret keeps signing for a day. The change holds only if the secret is still the one that was read.
async fn rotate(ctx: Ctx, (): ()) -> Result<Said<Rotated>, Fail> {
    let (id, member) = (ctx.param("id").to_owned(), ctx.me()?.id.clone());
    let sql = r#"select secret from webhook_endpoint where id = $1 and "userId" = $2"#;
    let args: [&dyn Arg; 2] = [&id, &member];
    let Some(row) = ctx.db.one("webhookEndpoint.secret", sql, &args).await? else { return Err(no_webhook()) };
    let current: String = row.try_get(0)?;
    let new = new_secret()?;
    let now = At::now();
    let sql = r#"update webhook_endpoint set secret = $4, "previousSecret" = $3, "previousSecretExpiresAt" = $5,
        "updatedAt" = $6 where id = $1 and "userId" = $2 and secret = $3 returning id"#;
    let until = now.plus(DAY);
    let args: [&dyn Arg; 6] = [&id, &member, &current, &new, &until, &now];
    if ctx.db.all("webhookEndpoint.rotate", sql, &args).await?.is_empty() {
        return Err(refused(409, "The secret changed while rotating. Try again."));
    }
    let endpoint = own_webhook(&ctx, &id).await?;
    Ok(Said(Rotated { endpoint, secret: new }))
}

/// `createWebhookBody` and `patchWebhookBody`: texts trimmed, then their lengths.
struct Saved {
    url: Option<String>,
    events: Option<Vec<String>>,
    /// The inner `None` for `null`.
    description: Option<Option<String>>,
    enabled: Option<bool>,
}

fn saved(body: &Json, creating: bool) -> Result<Saved, valid::No> {
    let fields = valid::object(body)?;
    let url = fields.maybe("url", |value| Ok(valid::trimmed(1..=2048)(value)?.to_owned()))?;
    let events = fields.maybe("events", |value| {
        let list = value.as_array().filter(|list| (1..=32).contains(&list.len())).ok_or(valid::No)?;
        list.iter().map(|item| Ok(valid::text(0..=64)(item)?.to_owned())).collect::<Result<Vec<_>, valid::No>>()
    })?;
    let description = |value: &Json| Ok(valid::trimmed(0..=200)(value)?.to_owned());
    let description = if creating {
        fields.maybe("description", description)?.map(Some)
    } else {
        fields.nullable("description", description)?
    };
    let enabled = if creating { None } else { fields.maybe("enabled", valid::boolean)? };
    if creating && (url.is_none() || events.is_none()) {
        return Err(valid::No);
    }
    Ok(Saved { url, events, description, enabled })
}

struct Register(Saved);
struct Edit(Saved);

impl Input for Register {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Register(saved(given.body, true)?))
    }
}

impl Input for Edit {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Edit(saved(given.body, false)?))
    }
}

async fn register(ctx: Ctx, Register(new): Register) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    let url = new.url.unwrap_or_default();
    if let Some(why) = wrong_address(&url) {
        return Err(refused(400, why));
    }
    let events = events_of(&ctx.build.developer.webhook_events, &new.events.unwrap_or_default());
    if events.is_empty() {
        return Err(refused(400, "Pick at least one event."));
    }
    let sql = r#"select count(*) from webhook_endpoint where "userId" = $1"#;
    let count = ctx.db.one("webhookEndpoint.count", sql, &[&member]).await?;
    if count.map(|row| row.try_get::<_, i64>(0)).transpose()?.unwrap_or(0) >= MOST_WEBHOOKS {
        return Err(refused(400, "You can register at most 10 webhook endpoints."));
    }
    let secret = new_secret()?;
    let description = new.description.flatten().filter(|text| !text.is_empty());
    let sql = r#"insert into webhook_endpoint (id, "userId", url, events, description, secret, "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $7)"#;
    let (id, now) = (crate::id::cuid(), At::now());
    let args: [&dyn Arg; 7] = [&id, &member, &url, &events, &description, &secret, &now];
    ctx.db.all("webhookEndpoint.create", sql, &args).await?;
    let endpoint = own_webhook(&ctx, &id).await?;
    Ok(Reply::json(&Rotated { endpoint, secret })?.status(StatusCode::CREATED))
}

#[derive(Serialize)]
struct Edited {
    endpoint: Hook,
}

#[derive(Serialize)]
struct Held {
    error: &'static str,
    code: &'static str,
    reason: String,
}

async fn edit(ctx: Ctx, Edit(new): Edit) -> Result<Reply, Fail> {
    let (id, member) = (ctx.param("id").to_owned(), ctx.me()?.id.clone());
    let mut sql = Sql::new("update webhook_endpoint set");
    let now = sql.arg(At::now());
    sql.push(&format!(r#" "updatedAt" = {now}"#));
    if let Some(url) = new.url {
        if let Some(why) = wrong_address(&url) {
            return Err(refused(400, why));
        }
        let url = sql.arg(url);
        sql.push(&format!(", url = {url}"));
    }
    if let Some(events) = new.events {
        let events = events_of(&ctx.build.developer.webhook_events, &events);
        if events.is_empty() {
            return Err(refused(400, "Pick at least one event."));
        }
        let events = sql.arg(events);
        sql.push(&format!(", events = {events}"));
    }
    if let Some(description) = new.description {
        let description = sql.arg(description.filter(|text| !text.is_empty()));
        sql.push(&format!(", description = {description}"));
    }
    if let Some(enabled) = new.enabled {
        let value = sql.arg(enabled);
        sql.push(&format!(", enabled = {value}"));
        if enabled {
            sql.push(r#", "failureCount" = 0"#);
        }
    }
    let (at, of) = (sql.arg(id.clone()), sql.arg(member.clone()));
    sql.push(&format!(r#" where id = {at} and "userId" = {of}"#));
    // What an admin switched off stays off: the condition is in the write.
    if new.enabled == Some(true) {
        sql.push(r#" and "adminDisabledAt" is null"#);
    }
    sql.push(" returning id");
    if sql.all(&ctx.db, "webhookEndpoint.update").await?.is_empty() {
        let sql = r#"select "adminDisabledReason" from webhook_endpoint
            where id = $1 and "userId" = $2 and "adminDisabledAt" is not null"#;
        let args: [&dyn Arg; 2] = [&id, &member];
        let Some(row) = ctx.db.one("webhookEndpoint.held", sql, &args).await? else { return Err(no_webhook()) };
        let held = Held {
            error: "An admin turned this webhook off. It stays off until they lift it.",
            code: "admin_disabled",
            reason: row.try_get::<_, Option<String>>(0)?.unwrap_or_default(),
        };
        return Ok(Reply::json(&held)?.status(StatusCode::CONFLICT));
    }
    Reply::json(&Edited { endpoint: own_webhook(&ctx, &id).await? })
}
