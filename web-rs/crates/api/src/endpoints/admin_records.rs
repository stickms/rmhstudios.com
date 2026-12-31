//! What the admin desk reads of what happened: the audit log (`lib/admin/audit-query.ts`) and the accounts waiting to
//! be erased (`lib/admin/deletions.server.ts`). "Try again now" erases, and stays Node's.

use std::collections::HashMap;
use std::sync::Arc;

use bytes::Bytes;
use http::{HeaderMap, Method, StatusCode, header};
use serde::Serialize;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY};
use crate::limit::READ;
use crate::people::{self, Person};
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/audit-log", audit_log).for_whom(Who::Admin),
        endpoint(Method::GET, "/api/admin/deletions", deletions).for_whom(Who::Admin).limit(READ),
    ]
}

/// `clean`: trimmed, cut, and nothing when that leaves nothing.
fn clean(text: Option<&str>, most: usize) -> Option<String> {
    text.map(|text| js::head(js::trim(text), most).to_owned()).filter(|text| !text.is_empty())
}

/// `parseDay`: the first or the last moment of a `YYYY-MM-DD`. A day past the month's end runs on into the next, as
/// JavaScript's `Date` does, up to the 31st.
fn moment(raw: Option<&str>, end: bool) -> Option<At> {
    let raw = raw?;
    let shaped = raw.len() == 10
        && raw.bytes().enumerate().all(|(at, b)| if at == 4 || at == 7 { b == b'-' } else { b.is_ascii_digit() });
    if !shaped {
        return None;
    }
    let day: i64 = raw.get(8..10)?.parse().ok()?;
    if !(1..=31).contains(&day) {
        return None;
    }
    let first = At::parse(&format!("{}-01T00:00:00.000Z", raw.get(0..7)?))?;
    let at = first.plus((day - 1) * DAY);
    Some(if end { at.plus(DAY - 1) } else { at })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    action: String,
    target_type: Option<String>,
    target_id: Option<String>,
    detail: Option<String>,
    created_at: At,
    admin: Arc<Person>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Log {
    items: Vec<Entry>,
    next_cursor: Option<String>,
}

/// `csvCell`: a formula is made text, and a cell with a comma, a quote or a line break is quoted.
fn cell(value: &str) -> String {
    let mut value = value.to_owned();
    if value.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        value.insert(0, '\'');
    }
    if value.contains(['"', ',', '\n', '\r']) {
        return format!("\"{}\"", value.replace('"', "\"\""));
    }
    value
}

async fn audit_log(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let csv = query.first("format") == Some("csv");
    let cursor = query.first("cursor").filter(|cursor| !cursor.is_empty() && !csv);
    let limit = js::page_size(query.first("limit"), 50, 100);
    let mut sql = Sql::new(
        r#"select a.id, a.action, a."targetType", a."targetId", a.detail, a."createdAt", a."adminId"
            from admin_audit_log a where true"#,
    );
    if let Some(action) = clean(query.first("action"), 64) {
        let action = sql.arg(format!("{action}%"));
        sql.push(&format!(r#" and a.action like {action}"#));
    }
    for (name, column, most) in [("targetType", r#""targetType""#, 32), ("targetId", r#""targetId""#, 64)] {
        if let Some(wanted) = clean(query.first(name), most) {
            let wanted = sql.arg(wanted);
            sql.push(&format!(" and a.{column} = {wanted}"));
        }
    }
    if let Some(from) = moment(query.first("from"), false) {
        let from = sql.arg(from);
        sql.push(&format!(r#" and a."createdAt" >= {from}"#));
    }
    if let Some(to) = moment(query.first("to"), true) {
        let to = sql.arg(to);
        sql.push(&format!(r#" and a."createdAt" <= {to}"#));
    }
    if let Some(cursor) = cursor {
        let cursor = sql.arg(cursor.to_owned());
        let at = format!(r#"(select c."createdAt" from admin_audit_log c where c.id = {cursor})"#);
        sql.push(&format!(r#" and (a."createdAt" < {at} or a."createdAt" = {at} and a.id >= {cursor})"#));
    }
    let take = if csv { 5000 } else { limit + 1 };
    let skip = i32::from(cursor.is_some());
    sql.push(&format!(r#" order by a."createdAt" desc, a.id limit {take} offset {skip}"#));
    let rows = sql.all(&ctx.db, "adminAuditLog.page").await?;
    let mut admins = Vec::new();
    for row in &rows {
        admins.push(row.try_get::<_, String>(6)?);
    }
    admins.sort_unstable();
    admins.dedup();
    let people = people::fresh(&ctx, &admins).await?;
    let mut items = Vec::new();
    for row in &rows {
        let admin: String = row.try_get(6)?;
        items.push(Entry {
            id: row.try_get(0)?,
            action: row.try_get(1)?,
            target_type: row.try_get(2)?,
            target_id: row.try_get(3)?,
            detail: row.try_get(4)?,
            created_at: row.try_get(5)?,
            admin: people.get(&admin).cloned().ok_or_else(|| Fail::broke("an admin is not there"))?,
        });
    }
    if csv {
        let mut lines = vec!["time,admin,action,targetType,targetId,detail".to_owned()];
        for entry in &items {
            let admin = &entry.admin;
            let named = |name: &Option<String>| name.clone().filter(|name| !name.is_empty());
            let name = named(&admin.name).or_else(|| named(&admin.handle)).unwrap_or_else(|| admin.id.clone());
            let time = entry.created_at.to_string();
            let cells = [
                time.as_str(),
                &name,
                &entry.action,
                entry.target_type.as_deref().unwrap_or(""),
                entry.target_id.as_deref().unwrap_or(""),
                entry.detail.as_deref().unwrap_or(""),
            ];
            lines.push(cells.map(cell).join(","));
        }
        let body = Bytes::from(lines.join("\r\n") + "\r\n");
        let reply = Reply { stream: None, status: StatusCode::OK, headers: HeaderMap::new(), body };
        return Ok(reply
            .header(header::CONTENT_TYPE, "text/csv; charset=utf-8")
            .header(header::CONTENT_DISPOSITION, r#"attachment; filename="audit-log.csv""#)
            .header(header::CACHE_CONTROL, "no-store"));
    }
    let more = items.len() as i64 > limit;
    items.truncate(usize::try_from(limit).unwrap_or(0));
    let next_cursor = items.last().filter(|_| more).map(|entry| entry.id.clone());
    Reply::json(&Log { items, next_cursor })
}

#[derive(Clone, Copy, Serialize)]
struct Held {
    keys: i32,
    webhooks: i32,
    subscriptions: i32,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Waiting {
    user_id: String,
    handle: Option<String>,
    requested_at: At,
    due_at: At,
    held: Held,
    billing: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Overdue {
    #[serde(flatten)]
    waiting: Waiting,
    attempts: usize,
    last_error_name: Option<String>,
    last_attempt_at: Option<At>,
    running: bool,
}

#[derive(Serialize)]
struct Finished {
    day: String,
    count: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Deletions {
    waiting: Vec<Waiting>,
    waiting_total: i64,
    overdue: Vec<Overdue>,
    overdue_total: i64,
    finished: Vec<Finished>,
    finished_total: usize,
}

/// `ERASURE_CLAIM_WINDOW_MS` (`lib/account/deletion.server.ts`).
const CLAIM_WINDOW: i64 = 15 * 60 * 1000;

/// Scheduled and not erased yet.
const SCHEDULED: &str =
    r#""deletionScheduledAt" is not null and ("banReason" is null or "banReason" <> 'account_deleted')"#;

fn day_of(at: At) -> String {
    at.to_string().chars().take(10).collect()
}

async fn deletions(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let now = At::now();
    let overdue_before = now.plus(-DAY);
    let finished_since = now.plus(-30 * DAY);
    let sql = format!(
        r#"select count(*) filter (where "deletionScheduledAt" >= $1),
            count(*) filter (where "deletionScheduledAt" < $1) from "user" where {SCHEDULED}"#
    );
    let totals = ctx.db.one("user.deletionCounts", &sql, &[&overdue_before]).await?;
    let totals = totals.ok_or_else(|| Fail::broke("no counts"))?;
    let listed = |than: &str| {
        format!(
            r#"select id, handle, "deletionScheduledAt" from "user" where {SCHEDULED}
                and "deletionScheduledAt" {than} $1 order by "deletionScheduledAt", id limit 200"#
        )
    };
    let waiting_rows = ctx.db.all("user.waiting", &listed(">="), &[&overdue_before]).await?;
    let overdue_rows = ctx.db.all("user.overdue", &listed("<"), &[&overdue_before]).await?;
    let sql = r#"select "finishedAt" from account_erasure_attempt where ok and "finishedAt" >= $1"#;
    let finished_rows = ctx.db.all("accountErasureAttempt.finished", sql, &[&finished_since]).await?;

    let mut ids = Vec::new();
    for row in waiting_rows.iter().chain(&overdue_rows) {
        ids.push(row.try_get::<_, String>(0)?);
    }
    let sql = r#"select "userId", cardinality(coalesce("keyIds", '{}')), cardinality(coalesce("webhookIds", '{}')),
        cardinality(coalesce("subscriptionIds", '{}')), "billingSyncedAt" is not null, "createdAt"
        from deletion_hold where "userId" = any($1)"#;
    let mut holds: HashMap<String, (Held, bool, At)> = HashMap::new();
    for row in ctx.db.all("deletionHold.of", sql, &[&ids]).await? {
        let held = Held { keys: row.try_get(1)?, webhooks: row.try_get(2)?, subscriptions: row.try_get(3)? };
        holds.insert(row.try_get(0)?, (held, row.try_get(4)?, row.try_get(5)?));
    }
    let entry = |row: &tokio_postgres::Row| -> Result<Waiting, Fail> {
        let user_id: String = row.try_get(0)?;
        let due: At = row.try_get(2)?;
        let hold = holds.get(&user_id);
        Ok(Waiting {
            handle: row.try_get(1)?,
            // The hold is written at the request; without one the grace period of thirty days says when.
            requested_at: hold.map_or_else(|| due.plus(-30 * DAY), |(_, _, made)| *made),
            due_at: due,
            held: hold.map_or(Held { keys: 0, webhooks: 0, subscriptions: 0 }, |(held, _, _)| *held),
            billing: match hold {
                Some((held, true, _)) if held.subscriptions > 0 => "stopped",
                Some((_, true, _)) => "none",
                _ => "pending",
            },
            user_id,
        })
    };
    let waiting = waiting_rows.iter().map(entry).collect::<Result<Vec<_>, Fail>>()?;

    let overdue_ids: Vec<String> =
        overdue_rows.iter().map(|row| row.try_get(0)).collect::<Result<_, tokio_postgres::Error>>()?;
    let sql = r#"select "userId", "startedAt", "finishedAt" is null, "errorName" from account_erasure_attempt
        where "userId" = any($1) order by "startedAt" desc, id desc"#;
    let attempts = ctx.db.all("accountErasureAttempt.of", sql, &[&overdue_ids]).await?;
    let mut overdue = Vec::new();
    for row in &overdue_rows {
        let waiting = entry(row)?;
        if now.0 - waiting.due_at.0 <= DAY {
            continue;
        }
        let mut mine = Vec::new();
        for attempt in &attempts {
            if attempt.try_get::<_, &str>(0)? == waiting.user_id {
                mine.push(attempt);
            }
        }
        let last = mine.first();
        let started: Option<At> = last.map(|row| row.try_get(1)).transpose()?;
        let unfinished: bool = last.map(|row| row.try_get(2)).transpose()?.unwrap_or(false);
        overdue.push(Overdue {
            attempts: mine.len(),
            last_error_name: last.map(|row| row.try_get::<_, Option<String>>(3)).transpose()?.flatten(),
            last_attempt_at: started,
            running: unfinished && started.is_some_and(|at| now.0 - at.0 < CLAIM_WINDOW),
            waiting,
        });
    }

    let mut counts: HashMap<String, usize> = HashMap::new();
    for row in &finished_rows {
        *counts.entry(day_of(row.try_get(0)?)).or_default() += 1;
    }
    let finished: Vec<Finished> = (0..30)
        .rev()
        .map(|back| {
            let day = day_of(now.plus(-back * DAY));
            Finished { count: counts.get(&day).copied().unwrap_or(0), day }
        })
        .collect();
    let finished_total = finished.iter().map(|day| day.count).sum();
    Reply::json(&Deletions {
        waiting,
        waiting_total: totals.try_get(0)?,
        overdue,
        overdue_total: totals.try_get(1)?,
        finished,
        finished_total,
    })
}
