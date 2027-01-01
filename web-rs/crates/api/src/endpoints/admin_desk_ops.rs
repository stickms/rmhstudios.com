//! Small tools of the admin desk: a held listing, a secret gift draw looked into again, the media sweep's last runs,
//! and the alarm rules with their charts. The watchdog, the sweeps themselves and the cohort recount are Node's.

use std::collections::{HashMap, HashSet};

use http::{Method, header};
use serde::Serialize;

use crate::PlainChart;
use crate::cache::Keep;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, DAY, Json as Any};
use crate::limit::{READ, WRITE};
use crate::reply::{Json, Reply};
use crate::valid::{No, object, one_of};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/admin/market/$id", resolve_listing).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::GET, "/api/admin/gift-exchanges/$id/verify", verify_draw).for_whom(Who::Admin).limit(READ),
        endpoint(Method::GET, "/api/admin/media-sweep", sweep_runs).for_whom(Who::Admin).limit(READ),
        endpoint(Method::GET, "/api/admin/oncall-rules", alarm_rules).for_whom(Who::Admin).limit(READ),
        endpoint(Method::PATCH, "/api/admin/oncall-rules", set_rule).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::GET, "/api/admin/oncall-series", alarm_series).for_whom(Who::Admin).limit(READ),
    ]
}

/// `logAdminAction` for an action whose target or detail may be nothing. Best effort.
pub(crate) async fn audit(
    ctx: &Ctx,
    admin: &str,
    action: &str,
    kind: &str,
    target: Option<&str>,
    detail: Option<&str>,
) {
    let sql = r#"insert into admin_audit_log (id, "adminId", action, "targetType", "targetId", detail)
        values ($1, $2, $3, $4, $5, $6)"#;
    let row = id::cuid();
    let action = js::head(action, 64);
    let detail = detail.map(|detail| js::head(detail, 500));
    if let Err(fail) = ctx.db.all("adminAuditLog.create", sql, &[&row, &admin, &action, &kind, &target, &detail]).await
    {
        let why = match fail {
            Fail::Broke(broke) => broke.why.clone(),
            _ => "refused".to_owned(),
        };
        crate::metrics::error("audit", &why, None);
    }
}

// ── A held listing ───────────────────────────────────────────────────────────

struct Resolve(&'static str);

impl Input for Resolve {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Resolve(object(given.body)?.must("action", one_of(&["release", "cancel"]))?))
    }
}

#[derive(Serialize)]
struct Resolved {
    ok: bool,
    status: &'static str,
}

/// `resolveHeldListing`: the status is claimed from `HELD` in one statement, so of a seller's cancel and two admins
/// one wins. No coins and no items move: a held buy took neither.
async fn resolve_listing(ctx: Ctx, Resolve(action): Resolve) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    let now = At::now();
    let release = action == "release";
    let sql = if release {
        r#"update listing set status = 'ACTIVE', "reviewedAt" = $2, "updatedAt" = $2
            where id = $1 and kind = 'COSMETIC' and status = 'HELD' returning id"#
    } else {
        r#"update listing set status = 'CANCELED', "closedAt" = $2, "updatedAt" = $2
            where id = $1 and kind = 'COSMETIC' and status = 'HELD' returning id"#
    };
    if ctx.db.all("listing.resolveHeld", sql, &[&id, &now]).await?.is_empty() {
        return Ok(Reply::code(409, "NOT_AVAILABLE", "That listing is no longer under review"));
    }
    let me = ctx.me()?.id.clone();
    let done = if release { "market.held.release" } else { "market.held.cancel" };
    audit(&ctx, &me, done, "market_listing", Some(id), None).await;
    Reply::json(&Resolved { ok: true, status: if release { "ACTIVE" } else { "CANCELED" } })
}

// ── A secret gift draw, run again ────────────────────────────────────────────

/// `mulberry32`.
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let a = self.0;
        let mut t = (a ^ (a >> 15)).wrapping_mul(a | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }

    fn shuffled(&mut self, count: usize) -> Vec<usize> {
        let mut order: Vec<usize> = (0..count).collect();
        for i in (1..count).rev() {
            let j = (self.next() * (i + 1) as f64).floor() as usize;
            order.swap(i, j);
        }
        order
    }
}

const STEPS: u32 = 200_000;

/// The members by their places in the list, and who must not be drawn by whom.
struct Draw {
    banned: HashSet<(usize, usize)>,
    order: Vec<usize>,
    steps: u32,
}

impl Draw {
    fn allowed(&self, giver: usize, recipient: usize) -> bool {
        giver != recipient && !self.banned.contains(&(giver, recipient))
    }

    fn cycle(&mut self, path: &mut Vec<usize>, used: &mut [bool]) -> bool {
        self.steps += 1;
        if self.steps > STEPS {
            return false;
        }
        let last = path[path.len() - 1];
        if path.len() == self.order.len() {
            return self.allowed(last, path[0]);
        }
        for at in 0..self.order.len() {
            let next = self.order[at];
            if used[next] || !self.allowed(last, next) {
                continue;
            }
            path.push(next);
            used[next] = true;
            if self.cycle(path, used) {
                return true;
            }
            path.pop();
            used[next] = false;
        }
        false
    }

    fn any(&mut self, i: usize, to: &[usize], taken: &mut [bool], out: &mut [usize]) -> bool {
        self.steps += 1;
        if self.steps > STEPS {
            return false;
        }
        if i == self.order.len() {
            return true;
        }
        let giver = self.order[i];
        for &recipient in to {
            if taken[recipient] || !self.allowed(giver, recipient) {
                continue;
            }
            out[giver] = recipient;
            taken[recipient] = true;
            if self.any(i + 1, to, taken, out) {
                return true;
            }
            taken[recipient] = false;
        }
        false
    }
}

/// `drawExchange` for members who are all different: each one's recipient, and whether it is one circle.
fn draw(count: usize, banned: HashSet<(usize, usize)>, seed: u32) -> Option<(Vec<usize>, bool)> {
    if count < 2 {
        return None;
    }
    let mut rng = Rng(seed);
    let mut draw = Draw { banned, order: rng.shuffled(count), steps: 0 };
    let mut path = vec![draw.order[0]];
    let mut used = vec![false; count];
    used[path[0]] = true;
    let mut out = vec![0; count];
    if draw.cycle(&mut path, &mut used) {
        for (i, &giver) in path.iter().enumerate() {
            out[giver] = path[(i + 1) % path.len()];
        }
        return Some((out, true));
    }
    // The second shuffle takes up where the first left off, and is of the members as they came.
    let to = rng.shuffled(count);
    draw.steps = 0;
    draw.any(0, &to, &mut vec![false; count], &mut out).then_some((out, false))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Verified {
    matches: bool,
    single_cycle: Option<bool>,
}

async fn verify_draw(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    let sql = "select kind, status, seed from gift_exchange where id = $1";
    let exchange = ctx.db.one("giftExchange.byId", sql, &[&id]).await?;
    let not_drawn = || Reply::error(404, "Not drawn");
    let Some(exchange) = exchange else { return Ok(not_drawn()) };
    let kind: String = exchange.try_get(0)?;
    let seed: Option<i32> = exchange.try_get(2)?;
    let (Some(seed), "DRAWN") = (seed, exchange.try_get::<_, &str>(1)?) else { return Ok(not_drawn()) };
    // A mixtape exchange only draws members who curated something.
    let sql = r#"select "userId", coalesce("excludeIds", '{}'),
        coalesce(jsonb_typeof(tracks) = 'array' and tracks <> '[]'::jsonb, false)
        from gift_exchange_member where "exchangeId" = $1 limit 100"#;
    let mut members: Vec<(String, Vec<String>)> = Vec::new();
    for row in &ctx.db.all("giftExchangeMember.forDraw", sql, &[&id]).await? {
        if kind != "MIXTAPE" || row.try_get::<_, bool>(2)? {
            members.push((row.try_get(0)?, row.try_get(1)?));
        }
    }
    // `ids.sort()`: by UTF-16 units.
    let mut ids: Vec<&str> = members.iter().map(|(user, _)| user.as_str()).collect();
    ids.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let places: HashMap<&str, usize> = ids.iter().enumerate().map(|(at, id)| (*id, at)).collect();
    let mut banned = HashSet::new();
    for (user, excluded) in &members {
        for other in excluded {
            if let (Some(&a), Some(&b)) = (places.get(user.as_str()), places.get(other.as_str())) {
                banned.extend([(a, b), (b, a)]);
            }
        }
    }
    let Some((recipients, single)) = draw(ids.len(), banned, seed as u32) else {
        return Reply::json(&Verified { matches: false, single_cycle: None });
    };
    let sql = r#"select "userId", "recipientId" from gift_exchange_member
        where "exchangeId" = $1 and "recipientId" is not null"#;
    let stored = ctx.db.all("giftExchangeMember.drawn", sql, &[&id]).await?;
    let mut matches = stored.len() == ids.len();
    for row in &stored {
        let (giver, recipient): (&str, &str) = (row.try_get(0)?, row.try_get(1)?);
        matches &= places.get(giver).is_some_and(|&at| ids[recipients[at]] == recipient);
    }
    Reply::json(&Verified { matches, single_cycle: Some(single) })
}

// ── The media sweep's last runs ──────────────────────────────────────────────

#[derive(Serialize)]
struct Sweeps {
    enabled: bool,
    runs: Vec<Run>,
}

#[derive(Serialize)]
struct Run {
    id: String,
    kind: &'static str,
    at: At,
    targets: f64,
    deleted: f64,
    failed: f64,
    capped: bool,
}

async fn sweep_runs(ctx: Ctx, (): ()) -> Result<Json<Sweeps>, Fail> {
    // `isFeatureEnabled` for nobody in particular: on for all, or off. A flag that cannot be read is off.
    let sql = r#"select enabled and "rolloutPercent" >= 100 from feature_flag where key = 'media-sweep'"#;
    let enabled = match ctx.db.one("featureFlag.mediaSweep", sql, &[]).await {
        Ok(Some(row)) => row.try_get(0)?,
        _ => false,
    };
    let sql = r#"select id, action, "createdAt", detail from admin_audit_log where "targetType" = 'media-sweep'
        and action in ('media_sweep_run', 'media_clip_sweep_run') order by "createdAt" desc, id limit 5"#;
    let mut runs = Vec::new();
    for row in &ctx.db.all("adminAuditLog.sweepRuns", sql, &[]).await? {
        let kind = if row.try_get::<_, &str>(1)? == "media_sweep_run" { "media" } else { "clips" };
        let detail: Option<String> = row.try_get(3)?;
        // A detail cut at 500 characters is still a run; its counts read as 0.
        let parsed = detail.and_then(|detail| Any::parse(detail.as_bytes())).unwrap_or_default();
        let count = |name: &str| {
            parsed.get(name).and_then(Any::as_f64).filter(|n| n.is_finite() && *n >= 0.0).map_or(0.0, f64::floor)
        };
        runs.push(Run {
            id: row.try_get(0)?,
            kind,
            at: row.try_get(2)?,
            targets: count("targets"),
            deleted: count("deleted"),
            failed: count("failed"),
            capped: parsed.get("capped").and_then(Any::as_bool) == Some(true),
        });
    }
    Ok(Json(Sweeps { enabled, runs }))
}

// ── Alarm rules (`lib/ops/alarm-rules.ts`), which come with the build ────────

struct Rule<'a> {
    fields: &'a [(String, Any)],
    key: String,
    id: &'a str,
    title: &'a str,
    metric: &'a str,
    dim: &'a str,
    stat: &'a str,
    unit: &'a str,
    code_threshold: f64,
    threshold: f64,
    for_minutes: f64,
    min_count: Option<f64>,
    overridden: bool,
    muted: bool,
}

/// `ruleKey`.
fn rule_key(rule: &Any) -> Option<String> {
    let text = |name: &str| rule.get(name).and_then(Any::as_str);
    let minutes = rule.get("forMinutes").and_then(Any::as_f64)?;
    Some(format!("{}|{}|{}|{}|{minutes}m", text("id")?, text("metric")?, text("dim")?, text("stat")?))
}

/// `effectiveRules(await loadOverrides())`.
async fn effective<'a>(ctx: &Ctx, alarms: &'a [Any]) -> Result<Vec<Rule<'a>>, Fail> {
    let sql = "select key, threshold, muted from ops_alarm_override";
    let mut overrides: HashMap<String, (Option<f64>, bool)> = HashMap::new();
    for row in &ctx.db.all("opsAlarmOverride.all", sql, &[]).await? {
        overrides.insert(row.try_get(0)?, (row.try_get(1)?, row.try_get(2)?));
    }
    let rule = |rule: &'a Any| -> Option<Rule<'a>> {
        let fields = rule.as_object()?;
        let text = |name: &str| rule.get(name).and_then(Any::as_str);
        let number = |name: &str| rule.get(name).and_then(Any::as_f64);
        let key = rule_key(rule)?;
        let found = overrides.get(&key).copied();
        let code_threshold = number("threshold")?;
        Some(Rule {
            fields,
            id: text("id")?,
            title: text("title")?,
            metric: text("metric")?,
            dim: text("dim")?,
            stat: text("stat")?,
            unit: text("unit")?,
            code_threshold,
            threshold: found.and_then(|(threshold, _)| threshold).unwrap_or(code_threshold),
            for_minutes: number("forMinutes")?,
            min_count: number("minCount"),
            overridden: found.is_some_and(|(threshold, muted)| threshold.is_some() || muted),
            muted: found.is_some_and(|(_, muted)| muted),
            key,
        })
    };
    alarms
        .iter()
        .map(|alarm| rule(alarm).ok_or_else(|| Fail::broke("an alarm rule of the build is not whole")))
        .collect()
}

/// A minute of `ops_metric_minute`.
struct Minute {
    at: i64,
    metric: String,
    dim: String,
    count: i32,
    stats: [Option<f64>; 4],
}

impl Minute {
    fn stat(&self, name: &str) -> Option<f64> {
        self.stats[match name {
            "p50" => 0,
            "p95" => 1,
            "p99" => 2,
            _ => 3,
        }]
    }
}

async fn minutes(ctx: &Ctx, metrics: Vec<&str>, since: At) -> Result<Vec<Minute>, Fail> {
    let sql = r#"select at, metric, dim, count, p50, p95, p99, value from ops_metric_minute
        where metric = any($1) and at >= $2"#;
    let mut minutes = Vec::new();
    for row in &ctx.db.all("opsMetricMinute.since", sql, &[&metrics, &since]).await? {
        minutes.push(Minute {
            at: row.try_get::<_, At>(0)?.0,
            metric: row.try_get(1)?,
            dim: row.try_get(2)?,
            count: row.try_get(3)?,
            stats: [row.try_get(4)?, row.try_get(5)?, row.try_get(6)?, row.try_get(7)?],
        });
    }
    Ok(minutes)
}

/// `Math.round(x * 100) / 100`.
fn cents(x: f64) -> f64 {
    (x * 100.0 + 0.5).floor() / 100.0
}

fn entry(name: &str, value: Any) -> (String, Any) {
    (name.to_owned(), value)
}

fn words(text: &str) -> Any {
    Any::String(text.to_owned())
}

/// `evaluateRules` for one rule: every dimension it has, with its window's value.
fn evaluate(rule: &Rule<'_>, rows: &[Minute], now: i64) -> Vec<Any> {
    let since = now as f64 - rule.for_minutes * 60_000.0;
    let window: Vec<&Minute> = rows
        .iter()
        .filter(|row| row.metric == rule.metric && row.at as f64 >= since && (rule.dim == "*" || row.dim == rule.dim))
        .collect();
    let mut dims: Vec<&str> = Vec::new();
    if rule.dim == "*" {
        for row in &window {
            if !dims.contains(&row.dim.as_str()) {
                dims.push(&row.dim);
            }
        }
    } else {
        dims.push(rule.dim);
    }
    let found = |dim: &str| {
        let mine: Vec<(f64, f64)> = window
            .iter()
            .filter(|row| row.dim == dim)
            .filter_map(|row| row.stat(rule.stat).map(|value| (value, f64::from(row.count))))
            .collect();
        let samples: f64 = mine.iter().map(|(_, count)| count).sum();
        let current = (!mine.is_empty()).then(|| {
            cents(if samples > 0.0 {
                mine.iter().map(|(value, count)| value * count).sum::<f64>() / samples
            } else {
                mine.iter().map(|(value, _)| value).sum::<f64>() / mine.len() as f64
            })
        });
        let enough = rule.min_count.is_none_or(|least| samples >= least);
        Any::Object(vec![
            entry("dim", words(dim)),
            entry("current", current.map_or(Any::Null, Any::Number)),
            entry("samples", Any::Number(samples)),
            entry("active", Any::Bool(!rule.muted && enough && current.is_some_and(|v| v > rule.threshold))),
        ])
    };
    dims.iter().map(|dim| found(dim)).collect()
}

#[derive(Serialize)]
struct Rules {
    rules: Vec<Any>,
}

async fn alarm_rules(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let alarms = &ctx.build.alarms;
    let rules = effective(&ctx, alarms).await?;
    let now = At::now();
    let longest = rules.iter().fold(0.0, |most: f64, rule| most.max(rule.for_minutes));
    let metrics = rules.iter().map(|rule| rule.metric).collect();
    let rows = minutes(&ctx, metrics, now.plus(-(longest as i64) * 60_000)).await?;
    let mut shown = Vec::new();
    for rule in &rules {
        let mut fields = rule.fields.to_vec();
        for (name, value) in &mut fields {
            if name == "threshold" {
                *value = Any::Number(rule.threshold);
            }
        }
        // The evaluations are those of every rule with this key.
        let same = rules.iter().filter(|other| other.key == rule.key);
        fields.extend([
            entry("key", words(&rule.key)),
            entry("codeThreshold", Any::Number(rule.code_threshold)),
            entry("overridden", Any::Bool(rule.overridden)),
            entry("muted", Any::Bool(rule.muted)),
            entry("evaluations", Any::Array(same.flat_map(|other| evaluate(other, &rows, now.0)).collect())),
        ]);
        shown.push(Any::Object(fields));
    }
    Ok(Reply::json(&Rules { rules: shown })?.header(header::CACHE_CONTROL, "no-store"))
}

struct Change {
    key: String,
    threshold: Option<f64>,
    muted: bool,
}

impl Input for Change {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let key = fields.must("key", crate::valid::text(0..=160))?.to_owned();
        let threshold = fields.must("threshold", |value| match value {
            Any::Null => Ok(None),
            value => value.as_f64().filter(|n| (0.0..=1e9).contains(n)).map(Some).ok_or(No),
        })?;
        Ok(Change { key, threshold, muted: fields.must("muted", crate::valid::boolean)? })
    }
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn set_rule(ctx: Ctx, change: Change) -> Result<Reply, Fail> {
    if !ctx.build.alarms.iter().any(|rule| rule_key(rule).as_deref() == Some(change.key.as_str())) {
        return Ok(Reply::error(404, "unknown_rule"));
    }
    let me = ctx.me()?.id.clone();
    let key = change.key.as_str();
    if change.threshold.is_none() && !change.muted {
        ctx.db.all("opsAlarmOverride.delete", "delete from ops_alarm_override where key = $1", &[&key]).await?;
        audit(&ctx, &me, "oncall.rule.reset", "alarm_rule", Some(key), None).await;
    } else {
        let sql = r#"insert into ops_alarm_override (key, threshold, muted, "updatedBy", "updatedAt")
            values ($1, $2, $3, $4, $5) on conflict (key) do update set threshold = excluded.threshold,
            muted = excluded.muted, "updatedBy" = excluded."updatedBy", "updatedAt" = excluded."updatedAt""#;
        let now = At::now();
        ctx.db.all("opsAlarmOverride.upsert", sql, &[&key, &change.threshold, &change.muted, &me, &now]).await?;
        let detail = Any::Object(vec![
            entry("threshold", change.threshold.map_or(Any::Null, Any::Number)),
            entry("muted", Any::Bool(change.muted)),
        ]);
        let detail = String::from_utf8_lossy(&js::stringify(&detail)?).into_owned();
        audit(&ctx, &me, "oncall.rule.override", "alarm_rule", Some(key), Some(&detail)).await;
    }
    Reply::json(&Done { ok: true })
}

// ── Their charts (`lib/ops/series.ts`) ───────────────────────────────────────

struct Range(&'static str);

impl Input for Range {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Range(given.query.one_of("range", &["1h", "24h", "7d"])?.unwrap_or("24h")))
    }
}

/// How far back a range goes and the longest bucket it has.
fn span(range: &str) -> (i64, i64) {
    match range {
        "1h" => (60 * 60_000, 60_000),
        "7d" => (7 * DAY, 2 * 60 * 60_000),
        _ => (DAY, 15 * 60_000),
    }
}

/// `bucketFor`.
fn bucket(range: &str, rows: &[Minute], now: i64) -> i64 {
    let (ms, longest) = span(range);
    let oldest = rows.iter().map(|row| row.at).filter(|at| *at >= now - ms).fold(now, i64::min);
    let history = now - oldest;
    let mut best = 60_000;
    for minutes in [1, 5, 15, 30, 60, 120] {
        let step = minutes * 60_000;
        if step > longest {
            break;
        }
        if history >= 12 * step {
            best = step;
        }
    }
    best
}

/// What a chart draws, and the rules whose thresholds stand on it.
struct Chart<'a> {
    metric: &'a str,
    dim: &'a str,
    stat: &'a str,
    unit: &'a str,
    title: &'a str,
    rules: Vec<&'a Rule<'a>>,
}

/// `buildSeries`: one chart for each metric, dimension and statistic among the rules, then those without a rule.
fn series(rules: &[Rule<'_>], plain: &[PlainChart], rows: &[Minute], range: &str, now: i64) -> Any {
    let (ms, _) = span(range);
    let size = bucket(range, rows, now);
    let start = (now - ms).div_euclid(size) * size;
    let mut charts: Vec<(String, Chart<'_>)> = Vec::new();
    for rule in rules {
        let key = format!("{}|{}|{}", rule.metric, rule.dim, rule.stat);
        match charts.iter_mut().find(|(known, _)| *known == key) {
            Some((_, chart)) => chart.rules.push(rule),
            None => {
                let Rule { metric, dim, stat, unit, title, .. } = *rule;
                charts.push((key, Chart { metric, dim, stat, unit, title, rules: vec![rule] }));
            }
        }
    }
    charts.extend(plain.iter().map(|PlainChart { metric, title, unit }| {
        let chart = Chart { metric, dim: "", stat: "value", unit, title, rules: Vec::new() };
        (format!("{metric}||value"), chart)
    }));
    let chart = |(key, first): (String, Chart<'_>)| {
        let same = &first.rules;
        // By bucket, then by dimension: the sum and the weight.
        let mut buckets: std::collections::BTreeMap<i64, Vec<(&str, f64, f64)>> = Default::default();
        for row in rows {
            if row.metric != first.metric || (first.dim != "*" && row.dim != first.dim) || row.at < start {
                continue;
            }
            let Some(value) = row.stat(first.stat) else { continue };
            let dims = buckets.entry(row.at.div_euclid(size) * size).or_default();
            let weight = if row.count > 0 { f64::from(row.count) } else { 1.0 };
            match dims.iter_mut().find(|(dim, _, _)| *dim == row.dim) {
                Some((_, sum, total)) => {
                    *sum += value * weight;
                    *total += weight;
                }
                None => dims.push((&row.dim, value * weight, weight)),
            }
        }
        let points = buckets.iter().map(|(at, dims)| {
            let worst = dims.iter().map(|(_, sum, total)| sum / total).fold(f64::NEG_INFINITY, f64::max);
            Any::Object(vec![entry("t", Any::Number(*at as f64)), entry("v", Any::Number(cents(worst)))])
        });
        let title = match same.len() {
            0 | 1 => first.title,
            _ => first
                .title
                .strip_suffix(" spiking")
                .or_else(|| first.title.strip_suffix(" high"))
                .unwrap_or(first.title),
        };
        let thresholds = same.iter().map(|rule| {
            Any::Object(vec![
                entry("value", Any::Number(rule.threshold)),
                entry("label", words(&format!("{} · {} min", rule.id, rule.for_minutes))),
                entry("muted", Any::Bool(rule.muted)),
            ])
        });
        Any::Object(vec![
            entry("key", words(&key)),
            entry("metric", words(first.metric)),
            entry("dim", words(first.dim)),
            entry("stat", words(first.stat)),
            entry("unit", words(first.unit)),
            entry("title", words(title)),
            entry("worstOf", Any::Bool(first.dim == "*")),
            entry("thresholds", Any::Array(thresholds.collect())),
            entry("points", Any::Array(points.collect())),
        ])
    };
    Any::Array(charts.into_iter().map(chart).collect())
}

#[derive(Serialize)]
struct Charts<'a> {
    range: &'static str,
    series: &'a Any,
    deploys: &'a Any,
}

async fn alarm_series(ctx: Ctx, Range(range): Range) -> Result<Reply, Fail> {
    let (ms, _) = span(range);
    let key = format!("oncall:series:{range}");
    let charts = ctx.cache.get(&key, Keep::ms(30_000), async || {
        let now = At::now();
        let rules = effective(&ctx, &ctx.build.alarms).await?;
        let plain = &ctx.build.plain_charts;
        let metrics = rules.iter().map(|rule| rule.metric).chain(plain.iter().map(|chart| &*chart.metric)).collect();
        let rows = minutes(&ctx, metrics, now.plus(-ms)).await?;
        Ok(series(&rules, plain, &rows, range, now.0))
    });
    let charts = charts.await?;
    let key = format!("oncall:deploys:{range}");
    let deploys = ctx.cache.get(&key, Keep::ms(30_000), async || {
        let since = At::now().plus(-ms);
        let sql = "select at, sha, status from ops_deploy_event where at >= $1 order by at, id limit 200";
        let mut deploys = Vec::new();
        for row in &ctx.db.all("opsDeployEvent.since", sql, &[&since]).await? {
            deploys.push(Any::Object(vec![
                entry("at", Any::Number(row.try_get::<_, At>(0)?.0 as f64)),
                entry("sha", Any::String(row.try_get(1)?)),
                entry("status", Any::String(row.try_get(2)?)),
            ]));
        }
        Ok(Any::Array(deploys))
    });
    let deploys = deploys.await?;
    let body = Charts { range, series: &charts, deploys: &deploys };
    Ok(Reply::json(&body)?.header(header::CACHE_CONTROL, "no-store"))
}
