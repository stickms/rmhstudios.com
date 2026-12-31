//! The desk's insights (`lib/ops/*.server.ts`): client errors, route views, experiments, targeted notices and cohort
//! retention, and what a member gets of the last three. Recomputing the cohorts runs a statement for minutes, and
//! stays Node's.
//!
//! Node keeps the client errors of the last 20 s in memory and writes them before it lists them. That buffer is its
//! own: a list made here has them when Node's timer has written them.

use std::collections::{BTreeMap, HashSet};

use http::{Method, StatusCode, header};
use serde::ser::{SerializeMap, Serializer};
use serde::{Deserialize, Serialize};

use super::admin::log_action;
use super::saves::is_datetime;
use crate::cache::Keep;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, DAY};
use crate::limit::{READ, WRITE};
use crate::reply::Reply;
use crate::valid::{Fields, No, boolean, integer, object, one_of, text, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    let mut all = vec![
        endpoint(Method::GET, "/api/admin/insights/routes", routes).for_whom(Who::Admin).limit(READ),
        endpoint(Method::GET, "/api/admin/insights/errors", errors).for_whom(Who::Admin).limit(READ),
        endpoint(Method::PATCH, "/api/admin/insights/errors", resolve).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::GET, "/api/admin/insights/experiments", experiments).for_whom(Who::Admin).limit(READ),
        endpoint(Method::POST, "/api/admin/insights/experiments", create_experiment).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::PATCH, "/api/admin/insights/experiments", update_experiment).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::GET, "/api/admin/insights/notices", notices).for_whom(Who::Admin).limit(READ),
        endpoint(Method::POST, "/api/admin/insights/notices", create_notice).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::DELETE, "/api/admin/insights/notices", archive_notice).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::GET, "/api/admin/insights/cohorts", cohorts).for_whom(Who::Admin).limit(READ),
    ];
    all.extend([
        endpoint(Method::GET, "/api/notices/active", active_notice).limit(READ),
        endpoint(Method::POST, "/api/notices/dismiss", dismiss_notice).limit(WRITE),
        endpoint(Method::GET, "/api/experiments", assignments).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/experiments", record_event).limit(WRITE),
    ]);
    all
}

#[derive(Serialize)]
struct Fine {
    ok: bool,
}

fn not_found(error: &str) -> Reply {
    Reply::error(404, error)
}

/// `.optional()` of a string that is trimmed first.
fn optional<'a>(fields: Fields<'a>, name: &str, length: std::ops::RangeInclusive<usize>) -> Result<Option<String>, No> {
    Ok(fields.maybe(name, trimmed(length))?.map(str::to_owned))
}

// --- route views ---------------------------------------------------------------------------------------------------

#[derive(Serialize, Deserialize)]
struct Viewed {
    route: String,
    views: i64,
    known: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RouteViews {
    tracking_since: Option<String>,
    routes: Vec<Viewed>,
}

async fn routes(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let load = async || {
        let since = At::now().plus(-90 * DAY);
        let sql = r#"select route, sum(views)::bigint from route_view_day where day >= $1::timestamp::date
            group by route order by route"#;
        let rows = ctx.db.all("routeViewDay.byRoute", sql, &[&since]).await?;
        let first = ctx.db.one("routeViewDay.first", "select min(day)::text from route_view_day", &[]).await?;
        let mut found = Vec::new();
        for row in &rows {
            found.push((row.try_get::<_, String>(0)?, row.try_get::<_, Option<i64>>(1)?.unwrap_or(0)));
        }
        let known = &ctx.build.known_routes;
        let mut routes: Vec<Viewed> = known
            .iter()
            .map(|route| Viewed {
                route: route.clone(),
                views: found.iter().find(|(name, _)| name == route).map_or(0, |(_, views)| *views),
                known: true,
            })
            .collect();
        routes.extend(
            found
                .iter()
                .filter(|(name, _)| !known.contains(name))
                .map(|(route, views)| Viewed { route: route.clone(), views: *views, known: false }),
        );
        routes.sort_by_key(|viewed| viewed.views);
        let tracking_since = first.map(|row| row.try_get::<_, Option<String>>(0)).transpose()?.flatten();
        Ok::<_, Fail>(RouteViews { tracking_since, routes })
    };
    let views = ctx.cache.get("ops:route-views", Keep::ms(5 * 60_000).here(), load).await?;
    Reply::json(&*views)
}

// --- client errors -------------------------------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ErrorGroup {
    id: String,
    message: String,
    top_frame: String,
    source: String,
    sample_url: String,
    count: i32,
    first_seen_at: At,
    last_seen_at: At,
    first_release: String,
    last_release: String,
    resolved: bool,
    regressed: bool,
}

#[derive(Serialize)]
struct Groups {
    groups: Vec<ErrorGroup>,
}

async fn errors(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select id, message, "topFrame", source, "sampleUrl", count, "firstSeenAt", "lastSeenAt",
        "firstRelease", "lastRelease", "resolvedAt" is not null, "regressedAt" is not null and "resolvedAt" is null
        from client_error_group order by "lastSeenAt" desc, id limit 100"#;
    let mut groups = Vec::new();
    for row in ctx.db.all("clientErrorGroup.latest", sql, &[]).await? {
        groups.push(ErrorGroup {
            id: row.try_get(0)?,
            message: row.try_get(1)?,
            top_frame: row.try_get(2)?,
            source: row.try_get(3)?,
            sample_url: row.try_get(4)?,
            count: row.try_get(5)?,
            first_seen_at: row.try_get(6)?,
            last_seen_at: row.try_get(7)?,
            first_release: row.try_get(8)?,
            last_release: row.try_get(9)?,
            resolved: row.try_get(10)?,
            regressed: row.try_get(11)?,
        });
    }
    Reply::json(&Groups { groups })
}

struct Resolve {
    id: String,
    resolved: bool,
}

impl Input for Resolve {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Resolve { id: fields.must("id", text(1..=40))?.to_owned(), resolved: fields.must("resolved", boolean)? })
    }
}

async fn resolve(ctx: Ctx, asked: Resolve) -> Result<Reply, Fail> {
    let sql = r#"update client_error_group set "resolvedAt" = case when $2 then $3::timestamp end,
        "regressedAt" = case when $2 then null else "regressedAt" end where id = $1 returning id"#;
    let rows = ctx.db.all("clientErrorGroup.resolve", sql, &[&asked.id, &asked.resolved, &At::now()]).await?;
    if rows.is_empty() {
        return Ok(not_found("Not found"));
    }
    Reply::json(&Fine { ok: true })
}

// --- experiments ---------------------------------------------------------------------------------------------------

const RUNNING: &str = "ops:experiments:running";

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Running {
    id: String,
    key: String,
    test_pct: i32,
}

async fn running(ctx: &Ctx) -> Result<std::sync::Arc<Vec<Running>>, Fail> {
    let load = async || {
        let sql = r#"select id, key, "testPct" from experiment where status = 'RUNNING' order by id limit 50"#;
        let rows = ctx.db.all("experiment.running", sql, &[]).await?;
        let rows = rows.iter().map(|row| {
            Ok(Running { id: row.try_get(0)?, key: row.try_get(1)?, test_pct: row.try_get(2)? })
        });
        rows.collect::<Result<Vec<_>, Fail>>()
    };
    ctx.cache.get(RUNNING, Keep::ms(60_000).here(), load).await
}

/// `assignVariant`: FNV-1a of the UTF-16 units, as `charCodeAt` gives them.
fn variant(member: &str, key: &str, test_pct: i32) -> &'static str {
    let mut hash: u32 = 0x811c_9dc5;
    for unit in format!("{key}:{member}").encode_utf16() {
        hash = (hash ^ u32::from(unit)).wrapping_mul(0x0100_0193);
    }
    if i64::from(hash % 100) < i64::from(test_pct) { "test" } else { "control" }
}

/// The members of an object as JavaScript orders them: names that are list indexes first, by their number.
struct Assigned(Vec<(String, &'static str)>);

impl Serialize for Assigned {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let index = |name: &str| name.parse::<u32>().ok().filter(|n| *n < u32::MAX && n.to_string() == name);
        let mut indexed: Vec<_> = self.0.iter().filter_map(|pair| Some((index(&pair.0)?, pair))).collect();
        indexed.sort_by_key(|(n, _)| *n);
        let named = self.0.iter().filter(|pair| index(&pair.0).is_none());
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (name, value) in indexed.into_iter().map(|(_, pair)| pair).chain(named) {
            map.serialize_entry(name, value)?;
        }
        map.end()
    }
}

#[derive(Serialize)]
struct Assignments {
    assignments: Assigned,
}

async fn assignments(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let assigned = match ctx.member() {
        Some(me) => running(&ctx).await?.iter().map(|e| (e.key.clone(), variant(&me.id, &e.key, e.test_pct))).collect(),
        None => Vec::new(),
    };
    let body = Assignments { assignments: Assigned(assigned) };
    Ok(Reply::json(&body)?.header(header::CACHE_CONTROL, "private, no-store"))
}

struct Event {
    key: String,
    event: &'static str,
}

impl Input for Event {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Event {
            key: fields.must("key", text(0..=64))?.to_owned(),
            event: fields.must("event", one_of(&["expose", "convert"]))?,
        })
    }
}

async fn record_event(ctx: Ctx, asked: Event) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let running = running(&ctx).await?;
    if let Some(found) = running.iter().find(|e| e.key == asked.key) {
        if asked.event == "expose" {
            let sql = r#"insert into experiment_exposure ("experimentId", "userId", variant) values ($1, $2, $3)
                on conflict do nothing"#;
            let arm = variant(me, &asked.key, found.test_pct);
            ctx.db.all("experimentExposure.expose", sql, &[&found.id, me, &arm]).await?;
        } else {
            let sql = r#"update experiment_exposure set "convertedAt" = $3
                where "experimentId" = $1 and "userId" = $2 and "convertedAt" is null"#;
            ctx.db.all("experimentExposure.convert", sql, &[&found.id, me, &At::now()]).await?;
        }
    }
    Reply::json(&Fine { ok: true })
}

#[derive(Serialize, Clone, Copy)]
struct Arm {
    exposed: i64,
    converted: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Significance {
    p1: f64,
    p2: f64,
    lift: f64,
    z: f64,
    p_value: f64,
}

/// `significance`: a two-proportion z-test, in the order of operations of the TypeScript. `libm` has the `exp` of
/// fdlibm, which JavaScript uses.
fn significance(control: Arm, test: Arm) -> Option<Significance> {
    if control.exposed < 1 || test.exposed < 1 {
        return None;
    }
    let (c, t) = (control.exposed as f64, test.exposed as f64);
    let p1 = control.converted as f64 / c;
    let p2 = test.converted as f64 / t;
    let pooled = (control.converted + test.converted) as f64 / (control.exposed + test.exposed) as f64;
    let se = (pooled * (1.0 - pooled) * (1.0 / c + 1.0 / t)).sqrt();
    if se == 0.0 {
        return Some(Significance { p1, p2, lift: p2 - p1, z: 0.0, p_value: 1.0 });
    }
    let z = (p2 - p1) / se;
    Some(Significance { p1, p2, lift: p2 - p1, z, p_value: 2.0 * (1.0 - normal_cdf(z.abs())) })
}

fn normal_cdf(x: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.3275911 * (x / std::f64::consts::SQRT_2));
    let a = [0.254829592, -0.284496736, 1.421413741, -1.453152027, 1.061405429];
    let poly = ((((a[4] * t + a[3]) * t + a[2]) * t + a[1]) * t + a[0]) * t;
    let erf = 1.0 - poly * libm::exp(-(x * x) / 2.0);
    0.5 * (1.0 + erf)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Experiment {
    id: String,
    key: String,
    name: String,
    status: String,
    test_pct: i32,
    control: Arm,
    test: Arm,
    result: Option<Significance>,
}

#[derive(Serialize)]
struct Experiments {
    experiments: Vec<Experiment>,
}

async fn experiments(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select id, key, name, status, "testPct" from experiment order by "createdAt" desc, id limit 50"#;
    let rows = ctx.db.all("experiment.list", sql, &[]).await?;
    let ids = rows.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;
    let sql = r#"select "experimentId", variant, count(*), count("convertedAt") from experiment_exposure
        where "experimentId" = any($1) group by "experimentId", variant"#;
    let mut counts = BTreeMap::new();
    for row in ctx.db.all("experimentExposure.counts", sql, &[&ids]).await? {
        let of: (String, String) = (row.try_get(0)?, row.try_get(1)?);
        counts.insert(of, Arm { exposed: row.try_get(2)?, converted: row.try_get(3)? });
    }
    let mut experiments = Vec::new();
    for row in rows {
        let id: String = row.try_get(0)?;
        let arm = |name: &str| {
            counts.get(&(id.clone(), name.to_owned())).copied().unwrap_or(Arm { exposed: 0, converted: 0 })
        };
        let (control, test) = (arm("control"), arm("test"));
        experiments.push(Experiment {
            key: row.try_get(1)?,
            name: row.try_get(2)?,
            status: row.try_get(3)?,
            test_pct: row.try_get(4)?,
            control,
            test,
            result: significance(control, test),
            id,
        });
    }
    Reply::json(&Experiments { experiments })
}

struct NewExperiment {
    key: String,
    name: String,
    test_pct: i32,
}

/// `^[a-z0-9][a-z0-9-]{1,62}$`.
fn is_key(key: &str) -> bool {
    (2..=63).contains(&key.len())
        && !key.starts_with('-')
        && key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

impl Input for NewExperiment {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let key = fields.must("key", trimmed(0..=usize::MAX))?;
        if !is_key(key) {
            return Err(Invalid::Body);
        }
        Ok(NewExperiment {
            key: key.to_owned(),
            name: fields.must("name", trimmed(1..=120))?.to_owned(),
            test_pct: fields.maybe("testPct", integer(1..=100))?.unwrap_or(50) as i32,
        })
    }
}

#[derive(Serialize)]
struct Made {
    id: String,
}

fn made(id: String) -> Result<Reply, Fail> {
    Ok(Reply::json(&Made { id })?.status(StatusCode::CREATED))
}

async fn create_experiment(ctx: Ctx, new: NewExperiment) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let id = id::cuid();
    let sql = r#"insert into experiment (id, key, name, "testPct") values ($1, $2, $3, $4)"#;
    // Node answers every failure of the insert this way.
    if ctx.db.all("experiment.create", sql, &[&id, &new.key, &new.name, &new.test_pct]).await.is_err() {
        return Ok(Reply::error(409, "That key is already taken"));
    }
    log_action(&ctx, me, "experiment.create", "Experiment", &id, Some(&new.key)).await;
    made(id)
}

struct Patch {
    id: String,
    status: Option<&'static str>,
    test_pct: Option<i32>,
}

impl Input for Patch {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Patch {
            id: fields.must("id", text(1..=40))?.to_owned(),
            status: fields.maybe("status", one_of(&["DRAFT", "RUNNING", "STOPPED"]))?,
            test_pct: fields.maybe("testPct", integer(1..=100))?.map(|pct| pct as i32),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Patched {
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    test_pct: Option<i32>,
}

async fn update_experiment(ctx: Ctx, patch: Patch) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let starts = patch.status == Some("RUNNING");
    let guard = if starts || patch.test_pct.is_some() { r#" and status <> 'RUNNING'"# } else { "" };
    let set = r#"update experiment set status = coalesce($2, status), "testPct" = coalesce($3, "testPct")"#;
    let mut changed = false;
    if starts {
        // `startedAt` is stamped on the first start only.
        let sql = format!(r#"{set}, "startedAt" = $4 where id = $1{guard} and "startedAt" is null returning id"#);
        let args = [&patch.id as _, &patch.status as _, &patch.test_pct as _, &At::now() as _];
        changed = !ctx.db.all("experiment.start", &sql, &args).await?.is_empty();
    }
    if !changed {
        let resumed = if starts { r#" and "startedAt" is not null"# } else { "" };
        let sql = format!("{set} where id = $1{guard}{resumed} returning id");
        changed = !ctx.db.all("experiment.update", &sql, &[&patch.id, &patch.status, &patch.test_pct]).await?.is_empty();
    }
    ctx.cache.drop_key(RUNNING).await;
    if !changed {
        return Ok(not_found("Not found, or running"));
    }
    let detail = js::stringify(&Patched { status: patch.status, test_pct: patch.test_pct }).map_err(Fail::broke)?;
    let detail = String::from_utf8(detail).map_err(Fail::broke)?;
    log_action(&ctx, me, "experiment.update", "Experiment", &patch.id, Some(&detail)).await;
    Reply::json(&Fine { ok: true })
}

// --- targeted notices ----------------------------------------------------------------------------------------------

const ACTIVE: &str = "ops:notices:active";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Notice {
    id: String,
    title: String,
    body: String,
    link_url: Option<String>,
    segment: String,
    segment_value: Option<String>,
    ends_at: Option<At>,
    archived: bool,
    created_at: At,
    dismissed: i64,
}

#[derive(Serialize)]
struct Notices {
    notices: Vec<Notice>,
}

async fn notices(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select n.id, n.title, n.body, n."linkUrl", n.segment, n."segmentValue", n."endsAt",
        n."archivedAt" is not null, n."createdAt",
        (select count(*) from targeted_notice_dismissal d where d."noticeId" = n.id)
        from targeted_notice n order by n."createdAt" desc, n.id limit 50"#;
    let mut notices = Vec::new();
    for row in ctx.db.all("targetedNotice.list", sql, &[]).await? {
        notices.push(Notice {
            id: row.try_get(0)?,
            title: row.try_get(1)?,
            body: row.try_get(2)?,
            link_url: row.try_get(3)?,
            segment: row.try_get(4)?,
            segment_value: row.try_get(5)?,
            ends_at: row.try_get(6)?,
            archived: row.try_get(7)?,
            created_at: row.try_get(8)?,
            dismissed: row.try_get(9)?,
        });
    }
    Reply::json(&Notices { notices })
}

struct NewNotice {
    title: String,
    body: String,
    link_url: Option<String>,
    segment: &'static str,
    segment_value: Option<String>,
    ends_at: Option<At>,
}

impl Input for NewNotice {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let link_url = optional(fields, "linkUrl", 0..=300)?;
        // `^(\/(?!\/)|https:\/\/)`: a path of the site, or an https address.
        let ours = |link: &str| (link.starts_with('/') && !link.starts_with("//")) || link.starts_with("https://");
        if link_url.as_deref().is_some_and(|link| !ours(link)) {
            return Err(Invalid::Body);
        }
        let ends_at = fields.maybe("endsAt", |value| {
            value.as_str().filter(|text| is_datetime(text)).and_then(At::parse).ok_or(No)
        })?;
        Ok(NewNotice {
            title: fields.must("title", trimmed(1..=120))?.to_owned(),
            body: fields.must("body", trimmed(1..=500))?.to_owned(),
            link_url,
            segment: fields.must("segment", one_of(&["all", "new", "game", "locale"]))?,
            segment_value: optional(fields, "segmentValue", 1..=64)?,
            ends_at,
        })
    }
}

async fn create_notice(ctx: Ctx, new: NewNotice) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let value = new.segment_value.as_deref();
    // The schema's last word, which needs the site's languages.
    if (new.segment == "game" && value.is_none())
        || (new.segment == "locale" && !ctx.build.locales.iter().any(|known| Some(known.as_str()) == value))
    {
        return Ok(Reply::error(400, "Invalid request body"));
    }
    let id = id::cuid();
    let kept = if matches!(new.segment, "all" | "new") { None } else { value };
    let sql = r#"insert into targeted_notice (id, title, body, "linkUrl", segment, "segmentValue", "endsAt",
        "createdById") values ($1, $2, $3, $4, $5, $6, $7, $8)"#;
    let args = [
        &id as _,
        &new.title as _,
        &new.body as _,
        &new.link_url as _,
        &new.segment as _,
        &kept as _,
        &new.ends_at as _,
        me as _,
    ];
    ctx.db.all("targetedNotice.create", sql, &args).await?;
    ctx.cache.drop_key(ACTIVE).await;
    let detail = match value {
        Some(value) => format!("{}:{value}", new.segment),
        None => new.segment.to_owned(),
    };
    log_action(&ctx, me, "notice.create", "TargetedNotice", &id, Some(&detail)).await;
    made(id)
}

struct Named {
    id: String,
}

impl Input for Named {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Named { id: object(given.body)?.must("id", text(1..=40))?.to_owned() })
    }
}

async fn archive_notice(ctx: Ctx, asked: Named) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"update targeted_notice set "archivedAt" = $2 where id = $1 and "archivedAt" is null returning id"#;
    let rows = ctx.db.all("targetedNotice.archive", sql, &[&asked.id, &At::now()]).await?;
    ctx.cache.drop_key(ACTIVE).await;
    if rows.is_empty() {
        return Ok(not_found("Not found"));
    }
    log_action(&ctx, me, "notice.archive", "TargetedNotice", &asked.id, None).await;
    Reply::json(&Fine { ok: true })
}

async fn dismiss_notice(ctx: Ctx, asked: Named) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = "select id from targeted_notice where id = $1";
    if ctx.db.one("targetedNotice.exists", sql, &[&asked.id]).await?.is_none() {
        return Ok(not_found("Not found"));
    }
    let sql = r#"insert into targeted_notice_dismissal ("noticeId", "userId") values ($1, $2) on conflict do nothing"#;
    ctx.db.all("targetedNoticeDismissal.create", sql, &[&asked.id, me]).await?;
    Reply::json(&Fine { ok: true })
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Live {
    id: String,
    title: String,
    body: String,
    link_url: Option<String>,
    segment: String,
    segment_value: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Shown<'a> {
    id: &'a str,
    title: &'a str,
    body: &'a str,
    link_url: Option<&'a str>,
}

#[derive(Serialize)]
struct Active<'a> {
    notice: Option<Shown<'a>>,
}

struct Locale(Option<String>);

impl Input for Locale {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Locale(given.query.text("locale", 0..=8)?.map(str::to_owned)))
    }
}

async fn active_notice(ctx: Ctx, Locale(locale): Locale) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let load = async || {
        let sql = r#"select id, title, body, "linkUrl", segment, "segmentValue" from targeted_notice
            where "archivedAt" is null and "startsAt" <= $1 and ("endsAt" is null or "endsAt" > $1)
            order by "createdAt" desc, id limit 20"#;
        let rows = ctx.db.all("targetedNotice.active", sql, &[&At::now()]).await?;
        let rows = rows.iter().map(|row| {
            Ok(Live {
                id: row.try_get(0)?,
                title: row.try_get(1)?,
                body: row.try_get(2)?,
                link_url: row.try_get(3)?,
                segment: row.try_get(4)?,
                segment_value: row.try_get(5)?,
            })
        });
        rows.collect::<Result<Vec<_>, Fail>>()
    };
    let notices = ctx.cache.get(ACTIVE, Keep::ms(60_000).here(), load).await?;
    let mut matched = None;
    if !notices.is_empty() {
        let ids: Vec<String> = notices.iter().map(|n| n.id.clone()).collect();
        let sql = r#"select "noticeId" from targeted_notice_dismissal where "userId" = $1 and "noticeId" = any($2)"#;
        let mut dismissed = HashSet::new();
        for row in ctx.db.all("targetedNoticeDismissal.own", sql, &[me, &ids]).await? {
            dismissed.insert(row.try_get::<_, String>(0)?);
        }
        let mut joined: Option<At> = None;
        if notices.iter().any(|n| n.segment == "new") {
            let sql = r#"select "createdAt" from "user" where id = $1"#;
            joined = ctx.db.one("user.joined", sql, &[me]).await?.map(|row| row.try_get(0)).transpose()?;
        }
        for notice in notices.iter() {
            if dismissed.contains(&notice.id) {
                continue;
            }
            if notice.segment == "new" && !joined.is_some_and(|at| At::now().0 - at.0 < 7 * DAY) {
                continue;
            }
            if notice.segment == "locale" && notice.segment_value != locale {
                continue;
            }
            if notice.segment == "game" {
                let game = notice.segment_value.as_deref().unwrap_or("");
                let sql = r#"select exists (select 1 from game_play_status where "userId" = $1 and "gameId" = $2)
                    or exists (select 1 from activity where "userId" = $1 and verb::text = 'PLAYED'
                        and kind::text = 'game' and "entityId" = $2)"#;
                let row = ctx.db.one("gamePlayStatus.played", sql, &[me, &game]).await?;
                if !row.map(|row| row.try_get::<_, bool>(0)).transpose()?.unwrap_or(false) {
                    continue;
                }
            }
            matched = Some(Shown {
                id: &notice.id,
                title: &notice.title,
                body: &notice.body,
                link_url: notice.link_url.as_deref(),
            });
            break;
        }
    }
    Ok(Reply::json(&Active { notice: matched })?.header(header::CACHE_CONTROL, "private, no-store"))
}

// --- cohorts -------------------------------------------------------------------------------------------------------

/// The share of a cohort that was active, by the weeks since it joined.
struct Weeks(BTreeMap<i32, f64>);

impl Serialize for Weeks {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|(week, share)| (week.to_string(), share)))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Cohort {
    cohort_week: String,
    size: i32,
    weeks: Weeks,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Cohorts {
    cohorts: Vec<Cohort>,
    computed_at: Option<At>,
}

async fn cohorts(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select "cohortWeek"::text, "weeksLater", "cohortSize", active, "computedAt" from cohort_retention
        order by "cohortWeek" desc, "weeksLater" limit 169"#;
    let mut cohorts: Vec<Cohort> = Vec::new();
    let mut computed_at: Option<At> = None;
    for row in ctx.db.all("cohortRetention.latest", sql, &[]).await? {
        let week: String = row.try_get(0)?;
        let size: i32 = row.try_get(2)?;
        let active: i32 = row.try_get(3)?;
        if cohorts.last().is_none_or(|last| last.cohort_week != week) {
            cohorts.push(Cohort { cohort_week: week, size, weeks: Weeks(BTreeMap::new()) });
        }
        if let Some(cohort) = cohorts.last_mut() {
            let share = if cohort.size == 0 { 0.0 } else { f64::from(active) / f64::from(size) };
            cohort.weeks.0.insert(row.try_get(1)?, share);
        }
        let at: At = row.try_get(4)?;
        if computed_at.is_none_or(|known| at > known) {
            computed_at = Some(at);
        }
    }
    Reply::json(&Cohorts { cohorts, computed_at })
}
