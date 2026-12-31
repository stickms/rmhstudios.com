//! The desk's bots and developers' keys: the bot worker's settings (`lib/rmhark-ai/bot-settings.server.ts`), the
//! trader bots (`lib/exchange-bots/admin.server.ts`) and the ranked list of API keys (`lib/admin/api-keys.server.ts`).
//! A suspension and its lifting are told to the key's owner.

use std::collections::HashMap;

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use super::admin::{log_action, record_action};
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY};
use crate::limit::{READ, WRITE};
use crate::notify::{self, Notice, Preview, Type};
use crate::reply::Reply;
use crate::valid::{No, boolean, integer, object, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/api-keys", keys).limit(READ),
        endpoint(Method::PATCH, "/api/admin/api-keys/$id", change_key).limit(WRITE),
        endpoint(Method::GET, "/api/admin/bots", bots).limit(READ),
        endpoint(Method::PUT, "/api/admin/bots", save_bots).limit(WRITE),
        endpoint(Method::GET, "/api/admin/bots/traders", traders).limit(READ),
        endpoint(Method::PUT, "/api/admin/bots/traders", save_traders).limit(WRITE),
    ]
    .into_iter()
    .map(|endpoint| endpoint.for_whom(Who::Admin))
    .collect()
}

// --- API keys ------------------------------------------------------------------------------------------------------

const PAGE: usize = 50;

#[derive(Debug, PartialEq)]
enum Cursor {
    Ranked(i64),
    Idle(Option<String>),
}

/// `decodeCursor`.
fn cursor(raw: Option<&str>) -> Option<Cursor> {
    let Some(raw) = raw.filter(|raw| !raw.is_empty()) else { return Some(Cursor::Ranked(0)) };
    if raw.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
        return None;
    }
    if let Some(offset) = raw.strip_prefix("r:") {
        let digits = (1..=6).contains(&offset.len()) && offset.bytes().all(|b| b.is_ascii_digit());
        return digits.then(|| offset.parse().ok().map(Cursor::Ranked)).flatten();
    }
    let after = raw.strip_prefix("i:")?;
    let is_id = after.len() <= 64 && after.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b));
    is_id.then(|| Cursor::Idle((!after.is_empty()).then(|| after.to_owned())))
}

struct Filters {
    status: Option<&'static str>,
    high: bool,
    owner: Option<String>,
    cursor: Option<String>,
}

impl Input for Filters {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        let owner = query.trimmed("owner", 0..=40)?;
        if let Some(owner) = owner {
            let rest = owner.strip_prefix('@').unwrap_or(owner);
            if !rest.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b)) {
                return Err(Invalid::Query);
            }
        }
        Ok(Filters {
            status: query.one_of("status", &["active", "suspended", "expired"])?,
            high: query.one_of("errors", &["high"])?.is_some(),
            owner: owner.map(|o| o.strip_prefix('@').unwrap_or(o).to_owned()).filter(|o| !o.is_empty()),
            cursor: query.text("cursor", 0..=80)?.map(str::to_owned),
        })
    }
}

/// `baseWhere`, of the key `k`.
fn narrow(sql: &mut Sql, filters: &Filters, now: At) {
    sql.push(r#" k."revokedAt" is null"#);
    match filters.status {
        Some("suspended") => _ = sql.push(r#" and k."suspendedAt" is not null"#),
        Some("active") => {
            let now = sql.arg(now);
            sql.push(&format!(r#" and k."suspendedAt" is null and (k."expiresAt" is null or k."expiresAt" > {now})"#));
        }
        Some(_) => {
            let now = sql.arg(now);
            sql.push(&format!(r#" and k."suspendedAt" is null and k."expiresAt" <= {now}"#));
        }
        None => {}
    }
    if let Some(owner) = &filters.owner {
        let owner = sql.arg(owner.clone());
        sql.push(&format!(
            r#" and exists (select 1 from "user" u where u.id = k."userId" and u.handle ilike {owner})"#
        ));
    }
}

/// `pageIds`: the keys that were used, by their units, then the others, oldest first.
async fn page(
    ctx: &Ctx,
    filters: &Filters,
    days: &[String],
    from: Cursor,
) -> Result<(Vec<String>, Option<String>), Fail> {
    let now = At::now();
    let mut ids: Vec<String> = Vec::new();
    let mut after = None;
    match from {
        Cursor::Ranked(offset) => {
            let mut sql = Sql::new(
                r#"select d."keyId" from api_usage_daily d join developer_api_key k on k.id = d."keyId" where d.day = any("#,
            );
            let days = sql.arg(days.to_vec());
            sql.push(&days).push(") and");
            narrow(&mut sql, filters, now);
            sql.push(&format!(
                r#" group by d."keyId" order by sum(d.units) desc, d."keyId" offset {offset} limit {}"#,
                PAGE + 1
            ));
            let rows = sql.all(&ctx.db, "apiUsage.ranked").await?;
            for row in rows.iter().take(PAGE) {
                ids.push(row.try_get(0)?);
            }
            if rows.len() > PAGE {
                return Ok((ids, Some(format!("r:{}", offset + PAGE as i64))));
            }
        }
        Cursor::Idle(id) => after = id,
    }
    let room = PAGE - ids.len();
    let mut sql = Sql::new("select k.id from developer_api_key k where");
    narrow(&mut sql, filters, now);
    let days = sql.arg(days.to_vec());
    sql.push(&format!(
        r#" and not exists (select 1 from api_usage_daily d where d."keyId" = k.id and d.day = any({days}))"#
    ));
    if let Some(after) = &after {
        let after = sql.arg(after.clone());
        sql.push(&format!(" and k.id > {after}"));
    }
    sql.push(&format!(" order by k.id limit {}", room + 1));
    let idle = sql.all(&ctx.db, "apiKey.idle").await?;
    let mut taken = Vec::new();
    for row in idle.iter().take(room) {
        taken.push(row.try_get::<_, String>(0)?);
    }
    let next = (idle.len() > room).then(|| format!("i:{}", taken.last().cloned().or(after).unwrap_or_default()));
    ids.append(&mut taken);
    Ok((ids, next))
}

#[derive(Serialize, Clone, Copy, Default)]
#[serde(rename_all = "camelCase")]
struct Usage {
    requests: i64,
    units: i64,
    client_errors: i64,
    server_errors: i64,
}

#[derive(Serialize)]
struct Owner {
    id: String,
    handle: Option<String>,
    name: Option<String>,
}

#[derive(Serialize, Clone, Copy, Default)]
struct Hooks {
    total: i64,
    disabled: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Key {
    id: String,
    name: String,
    prefix: String,
    last_four: Option<String>,
    test_mode: bool,
    owner: Owner,
    scopes: Vec<String>,
    allowed_cidr_count: i32,
    created_at: At,
    last_used_at: Option<At>,
    expires_at: Option<At>,
    status: &'static str,
    suspended_at: Option<At>,
    suspend_reason: Option<String>,
    rate_limit_per_minute: Option<i32>,
    admin_rate_limit_per_minute: Option<i32>,
    today: Usage,
    week: Usage,
    refusals: i64,
    webhooks: Hooks,
}

/// `rowsForKeys`.
async fn rows(ctx: &Ctx, ids: &[String], days: &[String], dashed: &[String]) -> Result<Vec<Key>, Fail> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let now = At::now();
    let ids = ids.to_vec();
    let sql = r#"select k.id, k.name, k.prefix, k."lastFour", k."testMode", u.id, u.handle, u.name,
        coalesce(k.scopes, '{}'), coalesce(cardinality(k."allowedCidrs"), 0), k."createdAt", k."lastUsedAt",
        k."expiresAt", k."suspendedAt", k."suspendReason", k."rateLimitPerMinute", k."adminRateLimitPerMinute"
        from developer_api_key k join "user" u on u.id = k."userId" where k.id = any($1)"#;
    let keys = ctx.db.all("apiKey.rows", sql, &[&ids]).await?;
    let owners = keys.iter().map(|row| row.try_get(5)).collect::<Result<Vec<String>, _>>()?;
    let days_asked = days.to_vec();
    let dashed_asked = dashed.to_vec();
    let usage = r#"select "keyId", day, coalesce(sum(requests), 0)::int8, coalesce(sum(units), 0)::int8,
        coalesce(sum("clientErrors"), 0)::int8, coalesce(sum("serverErrors"), 0)::int8
        from api_usage_daily where "keyId" = any($1) and day = any($2) group by "keyId", day"#;
    let refusals = r#"select "keyId", coalesce(sum(count), 0)::int8 from api_key_refusal_daily
        where "keyId" = any($1) and day = any($2) group by "keyId""#;
    let hooks = r#"select "userId", enabled, count(*) from webhook_endpoint
        where "userId" = any($1) and (enabled or "failureCount" > 0) group by "userId", enabled"#;
    let used_of: [&dyn crate::db::Arg; 2] = [&ids, &days_asked];
    let refused_of: [&dyn crate::db::Arg; 2] = [&ids, &dashed_asked];
    let owned: [&dyn crate::db::Arg; 1] = [&owners];
    let (usage, refusals, hooks) = tokio::try_join!(
        ctx.db.all("apiUsage.days", usage, &used_of),
        ctx.db.all("apiRefusal.days", refusals, &refused_of),
        ctx.db.all("webhook.health", hooks, &owned),
    )?;
    let mut used = HashMap::<String, (Usage, Usage)>::new();
    for row in &usage {
        let (today, week) = used.entry(row.try_get(0)?).or_default();
        let day: String = row.try_get(1)?;
        let one = Usage {
            requests: row.try_get(2)?,
            units: row.try_get(3)?,
            client_errors: row.try_get(4)?,
            server_errors: row.try_get(5)?,
        };
        add(week, one);
        if days.first() == Some(&day) {
            add(today, one);
        }
    }
    let mut refused = HashMap::<String, i64>::new();
    for row in &refusals {
        refused.insert(row.try_get(0)?, row.try_get(1)?);
    }
    let mut hooked = HashMap::<String, Hooks>::new();
    for row in &hooks {
        let owner = hooked.entry(row.try_get(0)?).or_default();
        let count: i64 = row.try_get(2)?;
        owner.total += count;
        if !row.try_get::<_, bool>(1)? {
            owner.disabled += count;
        }
    }
    let mut by_id = HashMap::<String, &Row>::new();
    for row in &keys {
        by_id.insert(row.try_get(0)?, row);
    }
    let mut out = Vec::new();
    for id in &ids {
        let Some(row) = by_id.get(id) else { continue };
        let owner: String = row.try_get(5)?;
        let expires: Option<At> = row.try_get(12)?;
        let suspended: Option<At> = row.try_get(13)?;
        let status = match (suspended, expires) {
            (Some(_), _) => "suspended",
            (None, Some(at)) if at.0 <= now.0 => "expired",
            _ => "active",
        };
        let (today, week) = used.get(id).copied().unwrap_or_default();
        out.push(Key {
            id: id.clone(),
            name: row.try_get(1)?,
            prefix: row.try_get(2)?,
            last_four: row.try_get(3)?,
            test_mode: row.try_get(4)?,
            webhooks: hooked.get(&owner).copied().unwrap_or_default(),
            owner: Owner { id: owner, handle: row.try_get(6)?, name: row.try_get(7)? },
            scopes: row.try_get(8)?,
            allowed_cidr_count: row.try_get(9)?,
            created_at: row.try_get(10)?,
            last_used_at: row.try_get(11)?,
            expires_at: expires,
            status,
            suspended_at: suspended,
            suspend_reason: row.try_get(14)?,
            rate_limit_per_minute: row.try_get(15)?,
            admin_rate_limit_per_minute: row.try_get(16)?,
            today,
            week,
            refusals: refused.get(id).copied().unwrap_or(0),
        });
    }
    Ok(out)
}

fn add(to: &mut Usage, one: Usage) {
    to.requests += one.requests;
    to.units += one.units;
    to.client_errors += one.client_errors;
    to.server_errors += one.server_errors;
}

struct Change {
    /// Some(None) lifts.
    suspend: Option<Option<String>>,
    cap: Option<Option<i32>>,
}

impl Input for Change {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let suspend = fields.nullable("suspend", |value| object(value)?.must("reason", trimmed(10..=500)))?;
        let cap = fields.nullable("adminRateLimitPerMinute", integer(1..=600))?;
        if suspend.is_none() && cap.is_none() {
            return Err(Invalid::Body);
        }
        Ok(Change {
            suspend: suspend.map(|reason| reason.map(str::to_owned)),
            cap: cap.map(|cap| cap.map(|cap| cap as i32)),
        })
    }
}

/// The days of the window, newest first, dashed and compact.
fn window() -> (Vec<String>, Vec<String>) {
    let now = At::now();
    let mut dashed = Vec::new();
    for i in 0..7 {
        let (y, m, d) = now.plus(-i * DAY).date();
        dashed.push(format!("{y:04}-{m:02}-{d:02}"));
    }
    let compact = dashed.iter().map(|day| day.replace('-', "")).collect();
    (compact, dashed)
}

#[derive(Serialize)]
struct Changed {
    key: Key,
}

/// `changeApiKey`: a suspension and a lift are compare-and-set, so two admins cannot both win.
async fn change_key(ctx: Ctx, Change { suspend, cap }: Change) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    // The deletion hold's own text, which restoring a cancelled deletion would lift.
    if let Some(Some(reason)) = &suspend
        && reason.to_lowercase() == "account deletion requested"
    {
        return Ok(Reply::code(400, "API_KEY_REASON_RESERVED", "That reason is reserved; write another one"));
    }
    let id = ctx.param("id").to_owned();
    let gone = || Ok(Reply::error(404, "Key not found"));

    let tx = ctx.db.begin().await?;
    let sql = r#"select "userId", name, prefix, "lastFour", "revokedAt", "adminRateLimitPerMinute"
        from developer_api_key where id = $1"#;
    let Some(row) = tx.one("developerApiKey.byId", sql, &[&id]).await? else { return gone() };
    if row.try_get::<_, Option<At>>(4)?.is_some() {
        return gone();
    }
    let (owner, name, prefix): (String, String, String) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
    let label = format!("{prefix}\u{2026}{}", row.try_get::<_, Option<String>>(3)?.unwrap_or_default());
    let had: Option<i32> = row.try_get(5)?;
    let mut owed = None;
    match &suspend {
        Some(Some(reason)) => {
            let sql = r#"update developer_api_key set "suspendedAt" = $2, "suspendReason" = $3
                where id = $1 and "revokedAt" is null and "suspendedAt" is null returning id"#;
            if tx.all("developerApiKey.suspend", sql, &[&id, &At::now(), reason]).await?.is_empty() {
                return Ok(Reply::error(409, "This key is already suspended."));
            }
            let detail = format!("{label}: {reason}");
            record_action(&tx, &me, "api_key.suspend", "developer_api_key", &id, Some(&detail)).await?;
            let params = vec![("name", name.as_str().into()), ("reason", reason.as_str().into())];
            owed = Some(("api-key-suspended", params));
        }
        Some(None) => {
            let sql = r#"update developer_api_key set "suspendedAt" = null, "suspendReason" = null
                where id = $1 and "suspendedAt" is not null returning id"#;
            if tx.all("developerApiKey.lift", sql, &[&id]).await?.is_empty() {
                return Ok(Reply::error(409, "This key is not suspended."));
            }
            record_action(&tx, &me, "api_key.lift_suspension", "developer_api_key", &id, Some(&label)).await?;
            owed = Some(("api-key-restored", vec![("name", name.as_str().into())]));
        }
        None => {}
    }
    if let Some(cap) = cap
        && cap != had
    {
        let sql = r#"update developer_api_key set "adminRateLimitPerMinute" = $2 where id = $1"#;
        tx.all("developerApiKey.cap", sql, &[&id, &cap]).await?;
        let said = |cap: Option<i32>| cap.map_or_else(|| "none".to_owned(), |cap| cap.to_string());
        let detail = format!("{label}: {} -> {} a minute", said(had), said(cap));
        record_action(&tx, &me, "api_key.set_cap", "developer_api_key", &id, Some(&detail)).await?;
    }
    tx.commit().await?;

    if let Some((entity, params)) = owed {
        let notice = Notice {
            entity: Some((entity, &id)),
            preview: Preview::key(entity, params),
            link: Some("/developer"),
            ..Notice::new(&owner, Type::System)
        };
        notify::create(&ctx.app, &notice).await;
    }
    let (compact, dashed) = window();
    match rows(&ctx, std::slice::from_ref(&id), &compact, &dashed).await?.pop() {
        Some(key) => Reply::json(&Changed { key }),
        None => gone(),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Keys {
    keys: Vec<Key>,
    next_cursor: Option<String>,
}

async fn keys(ctx: Ctx, filters: Filters) -> Result<Reply, Fail> {
    let Some(from) = cursor(filters.cursor.as_deref()) else { return Ok(Reply::error(400, "Invalid cursor")) };
    let (compact, dashed) = window();
    let (ids, next_cursor) = page(&ctx, &filters, &compact, from).await?;
    let mut keys = rows(&ctx, &ids, &compact, &dashed).await?;
    if filters.high {
        let rate = |errors: i64, requests: i64| {
            if requests > 0 && errors > 0 { (errors as f64 / requests as f64).min(1.0) } else { 0.0 }
        };
        keys.retain(|key| {
            rate(key.week.client_errors, key.week.requests) > 0.2
                || rate(key.week.server_errors, key.week.requests) > 0.2
        });
    }
    Reply::json(&Keys { keys, next_cursor })
}

// --- the bot worker's settings -------------------------------------------------------------------------------------

#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
struct Knobs {
    target_bot_count: i32,
    create_batch: i32,
    create_interval_min: i32,
    post_rate_multiplier: f64,
    max_posts_per_tick: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    #[serde(flatten)]
    knobs: Knobs,
    saved: bool,
    updated_at: Option<At>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Estimate {
    demand_per_day: f64,
    capacity_per_day: f64,
    expected_per_day: f64,
    capped: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    total_bots: usize,
    #[serde(rename = "botsCreated24h")]
    bots_created: i64,
    habit_mix: js::Json,
    #[serde(rename = "botPosts24h")]
    posts_day: i64,
    #[serde(rename = "botPosts7d")]
    posts_week: i64,
    bot_posts_total: i64,
    #[serde(rename = "humanPosts24h")]
    human_posts: i64,
    #[serde(rename = "botComments24h")]
    comments: i64,
    #[serde(rename = "botDms24h")]
    dms: i64,
    last_bot_post_at: Option<At>,
    base_per_day: i64,
    estimate: Estimate,
    minted_per_hour: f64,
    tick_minutes: i32,
}

#[derive(Serialize)]
struct Bots {
    settings: Settings,
    stats: Stats,
}

async fn settings(ctx: &Ctx) -> Result<Settings, Fail> {
    let sql = r#"select "targetBotCount", "createBatch", "createIntervalMin", "postRateMultiplier",
        "maxPostsPerTick", "updatedAt" from bot_worker_settings where id = 'default'"#;
    Ok(match ctx.db.one("botWorkerSettings.get", sql, &[]).await? {
        Some(row) => Settings {
            knobs: Knobs {
                target_bot_count: row.try_get(0)?,
                create_batch: row.try_get(1)?,
                create_interval_min: row.try_get(2)?,
                post_rate_multiplier: row.try_get(3)?,
                max_posts_per_tick: row.try_get(4)?,
            },
            saved: true,
            updated_at: Some(row.try_get(5)?),
        },
        None => Settings {
            knobs: Knobs {
                target_bot_count: 20,
                create_batch: 6,
                create_interval_min: 120,
                post_rate_multiplier: 1.0,
                max_posts_per_tick: 5,
            },
            saved: false,
            updated_at: None,
        },
    })
}

/// `habitPostsPerDay`, and the habit of that rate.
fn habit(persona: Option<&str>) -> (i64, &'static str) {
    let text = persona.unwrap_or("");
    let lower = text.split('\n').find(|line| line.starts_with("ACTIVITY:")).unwrap_or(text).to_lowercase();
    let says = |words: &[&str]| words.iter().any(|w| lower.contains(w));
    if says(&["very online", "frequently"]) {
        (9, "chatty")
    } else if says(&["rare poster", "only chimes in"]) {
        (2, "lurker")
    } else if says(&["flurry", "goes quiet"]) {
        (6, "bursty")
    } else {
        (5, "steady")
    }
}

async fn activity(ctx: &Ctx, knobs: Knobs) -> Result<Stats, Fail> {
    let now = At::now();
    let (day, week) = (now.plus(-DAY), now.plus(-7 * DAY));
    let bots = r#"select "botPersona", "botLastPostAt" from "user" where "isBot" = true"#;
    let counts = r#"select
        (select count(*) from "user" where "isBot" = true and "createdAt" >= $1),
        (select count(*) from rmheet p join "user" u on u.id = p."userId"
            where p."deletedAt" is null and u."isBot" = true and p."createdAt" >= $1),
        (select count(*) from rmheet p join "user" u on u.id = p."userId"
            where p."deletedAt" is null and u."isBot" = true and p."createdAt" >= $2),
        (select count(*) from rmheet p join "user" u on u.id = p."userId"
            where p."deletedAt" is null and u."isBot" = true),
        (select count(*) from rmheet p join "user" u on u.id = p."userId"
            where p."deletedAt" is null and u."isBot" = false and p."createdAt" >= $1),
        (select count(*) from rmheet_comment c join "user" u on u.id = c."userId"
            where c."deletedAt" is null and u."isBot" = true and c."createdAt" >= $1),
        (select count(*) from chat_message m join "user" u on u.id = m."senderId" join chat h on h.id = m."chatId"
            where u."isBot" = true and h.kind::text = 'dm' and m."createdAt" >= $1)"#;
    let since: [&dyn crate::db::Arg; 2] = [&day, &week];
    let (bots, counts) =
        tokio::try_join!(ctx.read.all("user.bots", bots, &[]), ctx.read.one("botActivity.counts", counts, &since),)?;
    let counts = counts.ok_or_else(|| Fail::broke("no counts"))?;
    let mut base = 0;
    let mut mix: Vec<(&str, i64)> = Vec::new();
    let mut last: Option<At> = None;
    for row in &bots {
        let (rate, id) = habit(row.try_get::<_, Option<&str>>(0)?);
        base += rate;
        match mix.iter_mut().find(|(known, _)| *known == id) {
            Some((_, n)) => *n += 1,
            None => mix.push((id, 1)),
        }
        if let Some(at) = row.try_get::<_, Option<At>>(1)?
            && last.is_none_or(|known| at.0 > known.0)
        {
            last = Some(at);
        }
    }
    let demand = base as f64 * knobs.post_rate_multiplier;
    let capacity = f64::from(knobs.max_posts_per_tick) * 288.0;
    Ok(Stats {
        total_bots: bots.len(),
        bots_created: counts.try_get(0)?,
        habit_mix: js::Json::Object(
            mix.into_iter().map(|(id, n)| (id.to_owned(), js::Json::Number(n as f64))).collect(),
        ),
        posts_day: counts.try_get(1)?,
        posts_week: counts.try_get(2)?,
        bot_posts_total: counts.try_get(3)?,
        human_posts: counts.try_get(4)?,
        comments: counts.try_get(5)?,
        dms: counts.try_get(6)?,
        last_bot_post_at: last,
        base_per_day: base,
        estimate: Estimate {
            demand_per_day: demand,
            capacity_per_day: capacity,
            expected_per_day: demand.min(capacity),
            capped: demand > capacity * 0.8,
        },
        minted_per_hour: f64::from(knobs.create_batch) * (60.0 / f64::from(knobs.create_interval_min)),
        tick_minutes: 5,
    })
}

async fn said(ctx: &Ctx) -> Result<Reply, Fail> {
    let settings = settings(ctx).await?;
    let stats = activity(ctx, settings.knobs).await?;
    Reply::json(&Bots { settings, stats })
}

async fn bots(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    said(&ctx).await
}

impl Input for Knobs {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let multiplier = |value: &js::Json| value.as_f64().filter(|n| (0.0..=10.0).contains(n)).ok_or(No);
        Ok(Knobs {
            target_bot_count: fields.must("targetBotCount", integer(0..=1000))? as i32,
            create_batch: fields.must("createBatch", integer(1..=50))? as i32,
            create_interval_min: fields.must("createIntervalMin", integer(5..=1440))? as i32,
            post_rate_multiplier: fields.must("postRateMultiplier", multiplier)?,
            max_posts_per_tick: fields.must("maxPostsPerTick", integer(1..=60))? as i32,
        })
    }
}

fn written<T: Serialize>(value: &T) -> Result<String, Fail> {
    String::from_utf8(js::stringify(value).map_err(Fail::broke)?).map_err(Fail::broke)
}

async fn save_bots(ctx: Ctx, knobs: Knobs) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let sql = r#"insert into bot_worker_settings (id, "targetBotCount", "createBatch", "createIntervalMin",
        "postRateMultiplier", "maxPostsPerTick", "updatedById", "updatedAt")
        values ('default', $1, $2, $3, $4, $5, $6, $7) on conflict (id) do update set
        "targetBotCount" = excluded."targetBotCount", "createBatch" = excluded."createBatch",
        "createIntervalMin" = excluded."createIntervalMin", "postRateMultiplier" = excluded."postRateMultiplier",
        "maxPostsPerTick" = excluded."maxPostsPerTick", "updatedById" = excluded."updatedById",
        "updatedAt" = excluded."updatedAt""#;
    let args = [
        &knobs.target_bot_count as _,
        &knobs.create_batch as _,
        &knobs.create_interval_min as _,
        &knobs.post_rate_multiplier as _,
        &knobs.max_posts_per_tick as _,
        &me as _,
        &At::now() as _,
    ];
    ctx.db.all("botWorkerSettings.upsert", sql, &args).await?;
    let detail = written(&knobs)?;
    log_action(&ctx, &me, "bot-settings.update", "bot_worker_settings", "default", Some(&detail)).await;
    said(&ctx).await
}

// --- the trader bots -----------------------------------------------------------------------------------------------

/// The numbers of the settings: their names, columns, bounds and what they are while nobody has saved.
const KNOBS: [(&str, &str, i64, i64, i32); 11] = [
    ("sharePct", "traderSharePct", 0, 100, 35),
    ("personas", "traderPersonas", 0, 20, 5),
    ("posters", "traderPosters", 0, 10, 3),
    ("tierSloppyPct", "traderTierSloppyPct", 0, 100, 50),
    ("tierAveragePct", "traderTierAveragePct", 0, 100, 35),
    ("tierSkilledPct", "traderTierSkilledPct", 0, 100, 15),
    ("botOrdersPerMin", "traderBotOrdersPerMin", 1, 30, 4),
    ("maxOpenOrders", "traderMaxOpenOrders", 1, 20, 6),
    ("maxPositionPct", "traderMaxPositionPct", 1, 100, 25),
    ("globalOrdersPerMin", "traderGlobalOrdersPerMin", 1, 600, 120),
    ("llmCallsPerDay", "traderLlmCallsPerDay", 0, 2000, 0),
];

struct Trading {
    enabled: bool,
    numbers: [i32; 11],
}

impl Trading {
    fn json(&self) -> js::Json {
        let mut fields = vec![("enabled".to_owned(), js::Json::Bool(self.enabled))];
        for (knob, value) in KNOBS.iter().zip(self.numbers) {
            fields.push((knob.0.to_owned(), js::Json::Number(f64::from(value))));
        }
        js::Json::Object(fields)
    }

    fn mixed(&self) -> bool {
        self.numbers[3] + self.numbers[4] + self.numbers[5] == 100
    }
}

impl Input for Trading {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let mut numbers = [0; 11];
        for (place, (name, _, least, most, _)) in numbers.iter_mut().zip(KNOBS) {
            *place = fields.must(name, integer(least..=most))? as i32;
        }
        let read = Trading { enabled: fields.must("enabled", boolean)?, numbers };
        if !read.mixed() {
            return Err(Invalid::Body);
        }
        Ok(read)
    }
}

/// `loadSettings`: a row edited by hand is forced into bounds.
async fn trading(ctx: &Ctx) -> Result<Trading, Fail> {
    let columns: Vec<String> = KNOBS.iter().map(|knob| format!(r#""{}""#, knob.1)).collect();
    let sql =
        format!(r#"select "tradersEnabled", {} from bot_worker_settings where id = 'default'"#, columns.join(", "));
    let Some(row) = ctx.db.one("botWorkerSettings.traders", &sql, &[]).await? else {
        return Ok(Trading { enabled: false, numbers: KNOBS.map(|knob| knob.4) });
    };
    let mut numbers = [0; 11];
    for (at, (place, knob)) in numbers.iter_mut().zip(KNOBS).enumerate() {
        *place = row.try_get::<_, i32>(at + 1)?.clamp(knob.2 as i32, knob.3 as i32);
    }
    let mut read = Trading { enabled: row.try_get(0)?, numbers };
    if !read.mixed() {
        for at in 3..6 {
            read.numbers[at] = KNOBS[at].4;
        }
    }
    Ok(read)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Trader {
    bot_id: String,
    name: Option<String>,
    handle: Option<String>,
    tier: String,
    liquidity: bool,
    poster: bool,
    persona: bool,
    strategy_kind: Option<String>,
    equity: Option<String>,
    pnl: Option<String>,
    orders_today: i32,
    strategy_at: Option<At>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Traders {
    settings: js::Json,
    planned_traders: i64,
    pool_size: i64,
    llm_budget: i64,
    llm_calls_today: i32,
    traders: Vec<Trader>,
}

async fn trader_desk(ctx: &Ctx) -> Result<Reply, Fail> {
    let (y, m, d) = At::now().date();
    let day = format!("{y:04}-{m:02}-{d:02}");
    let rows = r#"select t."botId", u.name, u.handle, t.tier, t.liquidity, t.poster, t.persona, t."strategyKind",
        t.equity, t."ordersDay", t."ordersToday", t."strategyAt"
        from exchange_bot_trader t join "user" u on u.id = t."botId" order by t."createdAt""#;
    let calls = r#"select "traderLlmDay", "traderLlmCalls" from bot_worker_settings where id = 'default'"#;
    let pool = r#"select count(*) from "user" where "isBot" = true"#;
    let (settings, pool, rows, calls) = tokio::try_join!(
        trading(ctx),
        ctx.read.one("user.countBots", pool, &[]),
        ctx.read.all("exchangeBotTrader.list", rows, &[]),
        ctx.db.one("botWorkerSettings.llmCalls", calls, &[]),
    )?;
    let pool: i64 = pool.ok_or_else(|| Fail::broke("no count"))?.try_get(0)?;
    let mut llm_calls_today = 0;
    if let Some(row) = calls
        && row.try_get::<_, Option<&str>>(0)? == Some(day.as_str())
    {
        llm_calls_today = row.try_get(1)?;
    }
    let mut traders = Vec::with_capacity(rows.len());
    for row in &rows {
        let equity: Option<String> = row.try_get(8)?;
        let orders_day: Option<&str> = row.try_get(9)?;
        traders.push(Trader {
            bot_id: row.try_get(0)?,
            name: row.try_get(1)?,
            handle: row.try_get(2)?,
            tier: row.try_get(3)?,
            liquidity: row.try_get(4)?,
            poster: row.try_get(5)?,
            persona: row.try_get(6)?,
            strategy_kind: row.try_get(7)?,
            pnl: equity.as_deref().map(|equity| {
                let pnl = js::number(equity) - 100_000.0;
                if pnl.is_nan() { "NaN".to_owned() } else { format!("{pnl:.2}") }
            }),
            equity,
            orders_today: if orders_day == Some(day.as_str()) { row.try_get(10)? } else { 0 },
            strategy_at: row.try_get(11)?,
        });
    }
    let personas = traders.iter().filter(|trader| trader.persona).count() as i64;
    let shared = f64::from(settings.numbers[0]) / 100.0 * (pool - personas).max(0) as f64;
    let planned = (shared + 0.5).floor() as i64 + i64::from(settings.numbers[1]);
    let cap = i64::from(settings.numbers[10]);
    Reply::json(&Traders {
        settings: settings.json(),
        planned_traders: planned,
        pool_size: pool,
        llm_budget: if cap > 0 { cap } else { 2 * planned },
        llm_calls_today,
        traders,
    })
}

async fn traders(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    trader_desk(&ctx).await
}

async fn save_traders(ctx: Ctx, saved: Trading) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let mut sql = Sql::new(r#"insert into bot_worker_settings (id, "tradersEnabled""#);
    for knob in KNOBS {
        sql.push(&format!(r#", "{}""#, knob.1));
    }
    let enabled = sql.arg(saved.enabled);
    let mut values = vec![enabled];
    for value in saved.numbers {
        values.push(sql.arg(value));
    }
    values.push(sql.arg(me.clone()));
    values.push(sql.arg(At::now()));
    sql.push(r#", "updatedById", "updatedAt") values ('default', "#).push(&values.join(", "));
    sql.push(r#") on conflict (id) do update set "tradersEnabled" = excluded."tradersEnabled""#);
    for knob in KNOBS {
        sql.push(&format!(r#", "{0}" = excluded."{0}""#, knob.1));
    }
    sql.push(r#", "updatedById" = excluded."updatedById", "updatedAt" = excluded."updatedAt""#);
    sql.all(&ctx.db, "botWorkerSettings.saveTraders").await?;
    let detail = written(&saved.json())?;
    log_action(&ctx, &me, "bot-traders.update", "bot_worker_settings", "default", Some(&detail)).await;
    trader_desk(&ctx).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cursor_is_ours_or_none() {
        assert_eq!(cursor(None), Some(Cursor::Ranked(0)));
        assert_eq!(cursor(Some("r:50")), Some(Cursor::Ranked(50)));
        assert_eq!(cursor(Some("i:")), Some(Cursor::Idle(None)));
        assert_eq!(cursor(Some("i:a_1")), Some(Cursor::Idle(Some("a_1".to_owned()))));
        for wrong in ["r:", "r:1234567", "r:-1", "x:1", "i:é"] {
            assert_eq!(cursor(Some(wrong)), None, "{wrong}");
        }
    }
}
