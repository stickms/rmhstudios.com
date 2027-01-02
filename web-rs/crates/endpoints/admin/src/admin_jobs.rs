//! The background jobs console (`lib/admin/jobs.server.ts`). Reads pg-boss's tables; a retry, a cancel and a delete
//! run the statements of pg-boss 12 itself, with their audit row in the same transaction.

use std::collections::{HashMap, HashSet};

use http::Method;
use serde::Serialize;

use super::admin::record_action;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY, Json as Any};
use crate::limit::{READ, WRITE};
use crate::reply::Reply;
use crate::valid::{No, object, one_of, text};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/jobs", queues).for_whom(Who::Admin).limit(READ),
        endpoint(Method::GET, "/api/admin/jobs/$queue", jobs).for_whom(Who::Admin).limit(READ),
        endpoint(Method::GET, "/api/admin/jobs/$queue/$id", job).for_whom(Who::Admin).limit(READ),
        endpoint(Method::POST, "/api/admin/jobs/$queue/actions", act).for_whom(Who::Admin).limit(WRITE),
    ]
}

/// `PGBOSS_SCHEMA`, which the deployment sets and nobody else. It goes into the statements, so it is a plain name.
fn schema() -> Result<String, Fail> {
    let name = std::env::var("PGBOSS_SCHEMA").ok().filter(|name| !name.is_empty()).unwrap_or_else(|| "pgboss".into());
    let plain =
        name.bytes().enumerate().all(|(at, b)| b.is_ascii_alphabetic() || b == b'_' || (at > 0 && b.is_ascii_digit()));
    if plain { Ok(format!("\"{name}\"")) } else { Err(Fail::broke("PGBOSS_SCHEMA is not a plain identifier")) }
}

/// Node makes the queue's tables when it first needs them; until then the request is its to answer.
fn missing(fail: Fail) -> Fail {
    match &fail {
        Fail::Broke(broke) if matches!(broke.sqlstate.as_deref(), Some("42P01" | "3F000")) => Fail::Node,
        _ => fail,
    }
}

/// `queueNameSchema`.
fn is_queue(name: &str) -> bool {
    (1..=100).contains(&name.len())
        && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._:-".contains(&b))
}

fn is_uuid(id: &str, lower: bool) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(at, b)| match at {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_digit() || (b'a'..=b'f').contains(&b) || (!lower && (b'A'..=b'F').contains(&b)),
        })
}

/// Zod's `uuid()`: the version and the variant are looked at too, save for the two ids of all zeros and all ones.
fn is_zod_uuid(id: &str) -> bool {
    let b = id.as_bytes();
    is_uuid(id, false)
        && (matches!(b[14], b'1'..=b'8') && matches!(b[19], b'8' | b'9' | b'a' | b'b' | b'A' | b'B')
            || id == "00000000-0000-0000-0000-000000000000"
            || id.eq_ignore_ascii_case("ffffffff-ffff-ffff-ffff-ffffffffffff"))
}

async fn has_queue(ctx: &Ctx, schema: &str, queue: &str) -> Result<Option<String>, Fail> {
    let sql = format!("select table_name::text from {schema}.queue where name = $1");
    let row = ctx.db.one("pgboss.queue", &sql, &[&queue]).await.map_err(missing)?;
    row.map(|row| row.try_get(0)).transpose().map_err(Fail::from)
}

// ── The queues ───────────────────────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Queue {
    name: String,
    policy: Option<String>,
    dead_letter: Option<String>,
    ready: i32,
    deferred: i32,
    active: i32,
    failed: i32,
    total: i32,
    newest_failure_at: Option<At>,
    schedules: Vec<Schedule>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Schedule {
    key: String,
    cron: String,
    kind: String,
    timezone: String,
    next_run_at: Option<At>,
}

/// One field of a cron expression: which values it has. None for what only cron-parser reads.
fn field(text: &str, least: u32, most: u32) -> Option<u64> {
    let mut values = 0u64;
    for part in text.split(',') {
        let (range, step) = match part.split_once('/') {
            Some((range, step)) => (range, Some(step.parse::<u32>().ok().filter(|step| *step > 0)?)),
            None => (part, None),
        };
        let number = |text: &str| {
            text.bytes()
                .all(|b| b.is_ascii_digit())
                .then(|| text.parse::<u32>().ok())?
                .filter(|n| (least..=most).contains(n))
        };
        let (from, to) = match range.split_once('-') {
            Some((from, to)) => (number(from)?, number(to)?),
            None if range == "*" => (least, most),
            None => {
                let from = number(range)?;
                (from, if step.is_some() { most } else { from })
            }
        };
        if from > to {
            return None;
        }
        for value in (from..=to).step_by(step.unwrap_or(1) as usize) {
            values |= 1 << value;
        }
    }
    Some(values)
}

/// The next moment after `now` of a five-field expression in UTC. None for one that is Node's to read.
fn next_run(cron: &str, now: At) -> Option<At> {
    let parts: Vec<&str> = cron.split(' ').filter(|part| !part.is_empty()).collect();
    let [minute, hour, day, month, weekday] = parts.as_slice() else { return None };
    let minutes = field(minute, 0, 59)?;
    let hours = field(hour, 0, 23)?;
    let days = field(day, 1, 31)?;
    let months = field(month, 1, 12)?;
    let mut weekdays = field(weekday, 0, 7)?;
    if weekdays & (1 << 7) != 0 {
        weekdays |= 1;
    }
    let (any_day, any_weekday) = (*day == "*", *weekday == "*");
    // A star with a step counts as a restriction in one reader and not in another.
    if !any_day && !any_weekday && (day.contains('*') || weekday.contains('*')) {
        return None;
    }
    let first = now.0.div_euclid(DAY);
    let after = now.0.div_euclid(60_000) * 60_000 + 60_000;
    // Eight years hold every date there is, the 29th of February too.
    for number in first..first + 8 * 366 {
        let (_, month, date) = At(number * DAY).date();
        // 1970-01-01 was a Thursday.
        let week = (number + 4).rem_euclid(7);
        let in_month = months & (1 << month) != 0;
        let (by_date, by_week) = (days & (1 << date) != 0, weekdays & (1 << week) != 0);
        let on = match (any_day, any_weekday) {
            (false, false) => by_date || by_week,
            _ => by_date && by_week,
        };
        if !in_month || !on {
            continue;
        }
        for hour in (0..24).filter(|hour| hours & (1 << hour) != 0) {
            for minute in (0..60).filter(|minute| minutes & (1 << minute) != 0) {
                let at = number * DAY + i64::from(hour * 60 + minute) * 60_000;
                if at >= after {
                    return Some(At(at));
                }
            }
        }
    }
    None
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Leased {
    kind: &'static str,
    running: usize,
    waiting: usize,
    failed_last7_days: i64,
}

async fn leased(ctx: &Ctx, kind: &'static str, table: &str, since: At) -> Result<Leased, Fail> {
    // `attemptedSinceReclaim`: claimed, or heard from, after the last reclaim if there was one.
    let sql = format!(
        r#"select count(*) filter (where ran), count(*) filter (where not ran),
            (select count(*) from {table} where status::text = 'FAILED' and "finishedAt" >= $1)
            from (select coalesce("claimedAt", "heartbeatAt") is not null
                and ("reclaimedAt" is null or coalesce("claimedAt", "heartbeatAt") > "reclaimedAt") as ran
                from {table} where status::text = 'RUNNING' limit 1000) r"#
    );
    let row = ctx.db.one("leased.summary", &sql, &[&since]).await?.ok_or_else(|| Fail::broke("no counts"))?;
    let count = |at: usize| row.try_get::<_, i64>(at);
    Ok(Leased { kind, running: count(0)? as usize, waiting: count(1)? as usize, failed_last7_days: count(2)? })
}

#[derive(Serialize)]
struct Queues {
    queues: Vec<Queue>,
    leased: Vec<Leased>,
}

async fn queues(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let schema = schema()?;
    let now = At::now();
    let sql = format!(
        "select name::text, policy::text, dead_letter::text, ready_count, deferred_count, active_count, failed_count,
            total_count from {schema}.queue order by name"
    );
    let rows = ctx.db.all("pgboss.queues", &sql, &[]).await.map_err(missing)?;
    let sql = format!(
        "select name::text, key::text, kind::text, cron::text, coalesce(timezone, 'UTC')::text from {schema}.schedule
            order by name, key"
    );
    let mut schedules: HashMap<String, Vec<Schedule>> = HashMap::new();
    for row in &ctx.db.all("pgboss.schedules", &sql, &[]).await.map_err(missing)? {
        let kind: String = row.try_get(2)?;
        let cron: String = row.try_get(3)?;
        let timezone: String = row.try_get(4)?;
        let next_run_at = if kind != "cron" {
            None
        } else {
            // Another time zone, seconds or a name of a month: cron-parser reads those.
            if timezone != "UTC" {
                return Err(Fail::Node);
            }
            Some(next_run(&cron, now).ok_or(Fail::Node)?)
        };
        let schedule = Schedule { key: row.try_get(1)?, cron, kind, timezone, next_run_at };
        schedules.entry(row.try_get(0)?).or_default().push(schedule);
    }
    let mut queues = Vec::new();
    let mut failing: Vec<String> = Vec::new();
    for row in &rows {
        let name: String = row.try_get(0)?;
        let failed: i32 = row.try_get(6)?;
        if failed > 0 {
            failing.push(name.clone());
        }
        queues.push(Queue {
            policy: row.try_get(1)?,
            dead_letter: row.try_get(2)?,
            ready: row.try_get(3)?,
            deferred: row.try_get(4)?,
            active: row.try_get(5)?,
            failed,
            total: row.try_get(7)?,
            newest_failure_at: None,
            schedules: schedules.remove(&name).unwrap_or_default(),
            name,
        });
    }
    if !failing.is_empty() {
        let sql = format!(
            "select name::text, max(completed_on) from {schema}.job
                where name = any($1) and state = 'failed'::{schema}.job_state group by name"
        );
        let mut newest: HashMap<String, Option<At>> = HashMap::new();
        for row in &ctx.db.all("pgboss.newestFailures", &sql, &[&failing]).await? {
            newest.insert(row.try_get(0)?, row.try_get(1)?);
        }
        for queue in &mut queues {
            queue.newest_failure_at = newest.get(&queue.name).copied().flatten();
        }
    }
    // Those with failures first, each group by name.
    queues.sort_by(|a, b| (a.failed <= 0, &a.name).cmp(&(b.failed <= 0, &b.name)));
    let since = now.plus(-7 * DAY);
    let (bulk, fanout, sweep) = tokio::try_join!(
        leased(&ctx, "bulk", "bulk_operation", since),
        leased(&ctx, "fanout", "fanout_run", since),
        leased(&ctx, "sweep", "moderation_sweep", since),
    )?;
    Reply::json(&Queues { queues, leased: vec![bulk, fanout, sweep] })
}

// ── A queue's jobs ───────────────────────────────────────────────────────────

/// `JOB_CURSOR`: the moment to the microsecond, an underscore, the id.
fn is_cursor(text: &str) -> bool {
    let shape = "0000-00-00T00:00:00.000000Z_";
    text.len() == shape.len() + 36
        && shape
            .bytes()
            .zip(text.bytes())
            .all(|(wanted, b)| if wanted == b'0' { b.is_ascii_digit() } else { b == wanted })
        && text.bytes().skip(shape.len()).all(|b| b == b'-' || b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

struct Paged {
    state: &'static str,
    after: Option<String>,
}

impl Input for Paged {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let state = given.query.one_of("state", &["failed", "retry", "active", "created"])?.ok_or(Invalid::Query)?;
        match given.query.last("after") {
            Some(after) if !is_cursor(after) => Err(Invalid::Query),
            after => Ok(Paged { state, after: after.map(str::to_owned) }),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: String,
    created_on: At,
    started_on: Option<At>,
    completed_on: Option<At>,
    retry_count: i32,
    retry_limit: i32,
    error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    jobs: Vec<Row>,
    next_cursor: Option<String>,
}

/// `errorFirstLine`.
fn first_line(text: &str) -> Option<String> {
    let line = js::trim(text.split('\n').find(|line| !js::trim(line).is_empty())?);
    Some(match js::len(line) > 240 {
        true => format!("{}…", js::head(line, 239)),
        false => line.to_owned(),
    })
}

fn not_found(what: &str) -> Reply {
    Reply::error(404, what)
}

async fn jobs(ctx: Ctx, asked: Paged) -> Result<Reply, Fail> {
    let queue = ctx.param("queue");
    let schema = schema()?;
    if !is_queue(queue) || has_queue(&ctx, &schema, queue).await?.is_none() {
        return Ok(not_found("Queue not found."));
    }
    let after = asked.after.as_deref().map(|after| (&after[..27], &after[28..]));
    let (key, id) = (after.map(|a| a.0), after.map(|a| a.1));
    let sql = format!(
        r#"select id::text, created_on, started_on, completed_on, retry_count, retry_limit,
            left(coalesce(output->>'message', output #>> '{{}}'), 1000),
            to_char(created_on at time zone 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') || '_' || id::text
            from {schema}.job where name = $1 and state = $2::text::{schema}.job_state
            and ($3::text is null or (created_on, id) < ($3::text::timestamptz, $4::text::uuid))
            order by created_on desc, id desc limit 51"#
    );
    let found = ctx.db.all("pgboss.jobs", &sql, &[&queue, &asked.state, &key, &id]).await?;
    let erred = matches!(asked.state, "failed" | "retry");
    let mut jobs = Vec::new();
    for row in found.iter().take(50) {
        let error: Option<String> = row.try_get(6)?;
        jobs.push(Row {
            id: row.try_get(0)?,
            created_on: row.try_get(1)?,
            started_on: row.try_get(2)?,
            completed_on: row.try_get(3)?,
            retry_count: row.try_get(4)?,
            retry_limit: row.try_get(5)?,
            error: error.filter(|_| erred).and_then(|error| first_line(&error)),
        });
    }
    let next_cursor = if found.len() > 50 { Some(found[49].try_get(7)?) } else { None };
    Reply::json(&Page { jobs, next_cursor })
}

// ── One job ──────────────────────────────────────────────────────────────────

/// `redactSecrets`.
fn redact(value: &Any, depth: u32) -> Any {
    const SECRET: [&str; 12] = [
        "pass",
        "secret",
        "token",
        "authorization",
        "apikey",
        "api-key",
        "api_key",
        "cookie",
        "credential",
        "privatekey",
        "private-key",
        "private_key",
    ];
    if depth > 8 {
        return Any::String("[too deep]".into());
    }
    match value {
        Any::Array(items) => Any::Array(items.iter().map(|item| redact(item, depth + 1)).collect()),
        Any::Object(fields) => Any::Object(
            fields
                .iter()
                .map(|(name, value)| {
                    let lower = name.to_ascii_lowercase();
                    let value = match SECRET.iter().any(|secret| lower.contains(secret)) {
                        true => Any::String("[redacted]".into()),
                        false => redact(value, depth + 1),
                    };
                    (name.clone(), value)
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

/// `JSON.stringify(value, null, 2)`.
fn pretty(value: &Any, inside: usize, out: &mut String) -> Result<(), Fail> {
    let (open, close, items): (char, char, Vec<(Option<&str>, &Any)>) = match value {
        Any::Array(items) => ('[', ']', items.iter().map(|item| (None, item)).collect()),
        Any::Object(fields) => ('{', '}', fields.iter().map(|(name, item)| (Some(name.as_str()), item)).collect()),
        other => {
            out.push_str(&String::from_utf8_lossy(&js::stringify(other)?));
            return Ok(());
        }
    };
    out.push(open);
    let empty = items.is_empty();
    for (at, (name, item)) in items.into_iter().enumerate() {
        out.push_str(if at == 0 { "\n" } else { ",\n" });
        out.push_str(&"  ".repeat(inside + 1));
        if let Some(name) = name {
            out.push_str(&String::from_utf8_lossy(&js::stringify(name)?));
            out.push_str(": ");
        }
        pretty(item, inside + 1, out)?;
    }
    if !empty {
        out.push('\n');
        out.push_str(&"  ".repeat(inside));
    }
    out.push(close);
    Ok(())
}

#[derive(Serialize)]
struct Shown {
    text: String,
    truncated: bool,
}

/// `toJsonField`: secrets taken out, at most 8 KB.
fn shown(value: Option<Any>) -> Result<Option<Shown>, Fail> {
    const MOST: usize = 8192;
    let Some(value) = value.filter(|value| !value.is_null()) else { return Ok(None) };
    let mut text = String::new();
    pretty(&redact(&value, 0), 0, &mut text)?;
    if text.len() <= MOST {
        return Ok(Some(Shown { text, truncated: false }));
    }
    let cut = String::from_utf8_lossy(&text.as_bytes()[..MOST]).trim_end_matches('\u{fffd}').to_owned();
    Ok(Some(Shown { text: cut, truncated: true }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Detail {
    id: String,
    queue: String,
    state: String,
    data: Option<Shown>,
    output: Option<Shown>,
    created_on: At,
    started_on: Option<At>,
    completed_on: Option<At>,
    start_after: Option<At>,
    retry_count: i32,
    retry_limit: i32,
    singleton_key: Option<String>,
    dead_letter: Option<String>,
}

#[derive(Serialize)]
struct One {
    job: Detail,
}

async fn job(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let queue = ctx.param("queue");
    let id = ctx.param("id");
    if !is_queue(queue) || !is_zod_uuid(id) {
        return Ok(not_found("Job not found."));
    }
    let schema = schema()?;
    let Some(table) = has_queue(&ctx, &schema, queue).await? else { return Ok(not_found("Queue not found.")) };
    let sql = format!(
        r#"select id::text, state::text, data, output, created_on, started_on, completed_on, start_after,
            retry_count, retry_limit, singleton_key, dead_letter from {schema}."{table}"
            where name = $1 and id = $2::text::uuid order by created_on, id limit 1"#
    );
    let Some(row) = ctx.db.one("pgboss.job", &sql, &[&queue, &id]).await? else {
        return Ok(not_found("Job not found."));
    };
    Reply::json(&One {
        job: Detail {
            id: row.try_get(0)?,
            queue: queue.to_owned(),
            state: row.try_get(1)?,
            data: shown(row.try_get(2)?)?,
            output: shown(row.try_get(3)?)?,
            created_on: row.try_get(4)?,
            started_on: row.try_get(5)?,
            completed_on: row.try_get(6)?,
            start_after: row.try_get(7)?,
            retry_count: row.try_get(8)?,
            retry_limit: row.try_get(9)?,
            singleton_key: row.try_get(10)?,
            dead_letter: row.try_get(11)?,
        },
    })
}

// ── Retry, cancel, delete ────────────────────────────────────────────────────

struct Action {
    action: &'static str,
    ids: Vec<String>,
}

/// `parseIdList`: at most 100 ids, each once.
fn id_list(text: &str) -> Option<Vec<String>> {
    let ids: Vec<String> = text.split(',').map(|id| js::trim(id).to_lowercase()).collect();
    if ids.len() > 100 || !ids.iter().all(|id| is_uuid(id, true)) {
        return None;
    }
    let mut seen = HashSet::new();
    Some(ids.into_iter().filter(|id| seen.insert(id.clone())).collect())
}

impl Input for Action {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let action = fields.must("action", one_of(&["retry", "cancel", "delete"]))?;
        let ids = id_list(fields.must("ids", text(0..=4000))?).ok_or(No)?;
        Ok(Action { action, ids })
    }
}

#[derive(Serialize)]
struct Acted {
    requested: usize,
    affected: i64,
}

async fn act(ctx: Ctx, Action { action, ids }: Action) -> Result<Reply, Fail> {
    let queue = ctx.param("queue");
    if !is_queue(queue) {
        return Ok(not_found("Queue not found."));
    }
    let schema = schema()?;
    // A write cannot be handed on once its body is read, so without the tables this is the queue's 503.
    let found = match has_queue(&ctx, &schema, queue).await {
        Err(Fail::Node) => return Ok(Reply::error(503, "The job queue is unavailable.")),
        found => found?,
    };
    let Some(table) = found else { return Ok(not_found("Queue not found.")) };
    let me = ctx.me()?.id.clone();
    let count = |rows: Vec<tokio_postgres::Row>| -> Result<i64, Fail> {
        Ok(rows.first().ok_or_else(|| Fail::broke("no count"))?.try_get(0)?)
    };
    let tx = ctx.db.begin().await?;
    let affected = match action {
        "retry" => {
            let sql = format!(
                "with results as (update {schema}.job set state = 'retry', retry_limit = retry_limit + 1,
                    completed_on = null, start_after = greatest(start_after, {schema}.job_now()),
                    keep_until = greatest(start_after, {schema}.job_now())
                        + (extract(epoch from (keep_until - start_after)) * interval '1s')
                    where name = $1 and id = any($2::text[]::uuid[]) and state = 'failed' returning 1)
                    select count(*) from results"
            );
            count(tx.all("pgboss.retry", &sql, &[&queue, &ids]).await?)?
        }
        "cancel" => {
            let sql = format!(
                r#"with results as (update {schema}."{table}" set completed_on = {schema}.job_now(), state = 'cancelled'
                    where name = $1 and id = any($2::text[]::uuid[]) and state < 'completed' returning id)
                    select count(*) from results"#
            );
            count(tx.all("pgboss.cancel", &sql, &[&queue, &ids]).await?)?
        }
        _ => {
            // Only a failed or a cancelled job, held until the transaction ends so that it cannot change under us.
            let sql = format!(
                "select id::text from {schema}.job where name = $1 and id = any($2::text[]::uuid[])
                    and state in ('failed'::{schema}.job_state, 'cancelled'::{schema}.job_state) for update"
            );
            let mut allowed: Vec<String> = Vec::new();
            for row in tx.all("pgboss.lockDeletable", &sql, &[&queue, &ids]).await? {
                allowed.push(row.try_get(0)?);
            }
            if allowed.is_empty() {
                0
            } else {
                let sql = format!(
                    r#"with results as (delete from {schema}."{table}" where name = $1 and id = any($2::text[]::uuid[])
                        returning 1) select count(*) from results"#
                );
                count(tx.all("pgboss.delete", &sql, &[&queue, &allowed]).await?)?
            }
        }
    };
    let target = match ids.len() {
        1 => ids[0].clone(),
        many => format!("{}+{}", ids[0], many - 1),
    };
    let detail = format!("queue={queue} affected={affected}/{} ids={}", ids.len(), ids.join(","));
    record_action(&tx, &me, &format!("jobs.{action}"), "pgboss_job", &target, Some(&detail)).await?;
    tx.commit().await?;
    Reply::json(&Acted { requested: ids.len(), affected })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_run_of_a_schedule() {
        let now = At::parse("2026-02-27T23:59:30.000Z").unwrap();
        let next = |cron| next_run(cron, now).map(|at| at.to_string());
        assert_eq!(next("* * * * *").as_deref(), Some("2026-02-28T00:00:00.000Z"));
        assert_eq!(next("17 3 * * *").as_deref(), Some("2026-02-28T03:17:00.000Z"));
        assert_eq!(next("41 4 * * 0").as_deref(), Some("2026-03-01T04:41:00.000Z"));
        assert_eq!(next("*/15 9-17 1 * 1").as_deref(), Some("2026-03-01T09:00:00.000Z"));
        assert_eq!(next("0 0 */2 * 1"), None);
        assert_eq!(next("0 0 29 2 *").as_deref(), Some("2028-02-29T00:00:00.000Z"));
        assert_eq!(next("0 0 1 JAN *"), None);
    }
}
