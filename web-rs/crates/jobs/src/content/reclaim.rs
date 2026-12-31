//! `bulk.reclaim` and `moderation.sweep-reclaim`: `reclaimStalledOperations`, `reclaimStalledSweeps` and the rule
//! they share, `lib/jobs/lease.ts`. The runs themselves (`bulk.run`, `moderation.sweep`) are queued here and taken
//! by whoever has those queues.

use serde_json::json;
use site_api::fail::Fail;
use site_api::js::{At, DAY};

use crate::Ctx;
use crate::boss::Send;

const LEASE_MS: i64 = 2 * 60 * 1000;
const STALLED_AFTER_MS: i64 = 10 * 60 * 1000;
const MAX_RECLAIMS: i32 = 5;
const NO_WORKER_AFTER_MS: i64 = DAY;
const TAKE: i64 = 20;
const NO_WORKER: &str = "No worker picked this up for a day";

struct Row {
    id: String,
    reclaims: i32,
    claimed: Option<At>,
    reclaimed: Option<At>,
    heartbeat: Option<At>,
    queued: At,
}

#[derive(Debug, PartialEq)]
enum Verdict {
    Requeue,
    Count,
    Fail { no_worker: bool },
}

/// `reclaimDecision`, for a row whose lease the query has already found run out.
fn decide(row: &Row, now: At) -> Verdict {
    let attempted = row.claimed.or(row.heartbeat).is_some_and(|claimed| row.reclaimed.is_none_or(|r| claimed.0 > r.0));
    if attempted {
        return if row.reclaims >= MAX_RECLAIMS { Verdict::Fail { no_worker: false } } else { Verdict::Count };
    }
    let since = row.claimed.into_iter().chain(row.heartbeat).map(|at| at.0).max().unwrap_or(row.queued.0);
    if now.0 - since >= NO_WORKER_AFTER_MS { Verdict::Fail { no_worker: true } } else { Verdict::Requeue }
}

/// What differs between the two tables.
struct Kind {
    table: &'static str,
    /// The column a run with no heartbeat is dated by.
    queued: &'static str,
    queue: &'static str,
    field: &'static str,
    prefix: &'static str,
    /// The error of a run whose runner died too often.
    repeated: &'static str,
}

const BULK: Kind = Kind {
    table: "bulk_operation",
    queued: r#""createdAt""#,
    queue: "bulk.run",
    field: "operationId",
    prefix: "bulk-run",
    repeated: "Stopped after repeated restarts",
};

const SWEEP: Kind = Kind {
    table: "moderation_sweep",
    queued: r#""queuedAt""#,
    queue: "moderation.sweep",
    field: "sweepId",
    prefix: "sweep-run",
    repeated: "Stopped after the worker restarted repeatedly.",
};

/// The row is still as it was read, and its lease still run out: two passes never count one attempt twice.
fn seen(kind: &Kind) -> String {
    format!(
        r#"id = $1 and reclaims = $2 and "claimedAt" is not distinct from $3 and "reclaimedAt" is not distinct from $4
           and status = 'RUNNING' and ("heartbeatAt" < $5 or ("heartbeatAt" is null and {} < $6))"#,
        kind.queued
    )
}

async fn reclaim(ctx: &Ctx, kind: &Kind) -> Result<(), Fail> {
    let (expired, stalled) = (ctx.now.plus(-LEASE_MS), ctx.now.plus(-STALLED_AFTER_MS));
    let sql = format!(
        r#"select id, reclaims, "claimedAt", "reclaimedAt", "heartbeatAt", coalesce({queued}, "createdAt")
           from {table}
           where status = 'RUNNING' and ("heartbeatAt" < $1 or ("heartbeatAt" is null and {queued} < $2))
           order by "createdAt" limit $3"#,
        queued = kind.queued,
        table = kind.table,
    );
    let mut requeue = Vec::new();
    for found in ctx.db.all("jobs.reclaim.expired", &sql, &[&expired, &stalled, &TAKE]).await? {
        let row = Row {
            id: found.try_get(0)?,
            reclaims: found.try_get(1)?,
            claimed: found.try_get(2)?,
            reclaimed: found.try_get(3)?,
            heartbeat: found.try_get(4)?,
            queued: found.try_get(5)?,
        };
        match decide(&row, ctx.now) {
            Verdict::Requeue => requeue.push(row.id),
            Verdict::Count => {
                let sql = format!(
                    r#"update {} set reclaims = reclaims + 1, "reclaimedAt" = $7 where {} returning id"#,
                    kind.table,
                    seen(kind)
                );
                let args: site_api::db::Args<'_> =
                    &[&row.id, &row.reclaims, &row.claimed, &row.reclaimed, &expired, &stalled, &ctx.now];
                if ctx.db.one("jobs.reclaim.count", &sql, args).await?.is_some() {
                    requeue.push(row.id);
                }
            }
            Verdict::Fail { no_worker } => fail(ctx, kind, &row, no_worker, expired, stalled).await?,
        }
    }
    for id in requeue {
        let key = format!("{}:{id}", kind.prefix);
        let options = Send {
            singleton_key: Some(&key),
            retry_limit: Some(3),
            retry_delay: Some(30),
            expire_seconds: Some(60 * 60),
            ..Send::default()
        };
        ctx.queue.send(&ctx.db, kind.queue, &json!({ kind.field: id }), options).await?;
    }
    Ok(())
}

async fn fail(ctx: &Ctx, kind: &Kind, row: &Row, no_worker: bool, expired: At, stalled: At) -> Result<(), Fail> {
    let error = if no_worker { NO_WORKER } else { kind.repeated };
    // A sweep says how many it had removed. An undo keeps the count of the removal it was undoing.
    let removed = if kind.table == SWEEP.table {
        r#", "removedCount" = case when phase = 'undo' then "removedCount" else
             (select count(*)::int from moderation_sweep_item i
              where i."sweepId" = moderation_sweep.id and (i.undone is null or i.undone = 'pending')) end"#
    } else {
        ""
    };
    let sql = format!(
        r#"update {} set status = 'FAILED', error = $7, "finishedAt" = $8{removed} where {}"#,
        kind.table,
        seen(kind)
    );
    ctx.db
        .all(
            "jobs.reclaim.fail",
            &sql,
            &[&row.id, &row.reclaims, &row.claimed, &row.reclaimed, &expired, &stalled, &error, &ctx.now],
        )
        .await?;
    Ok(())
}

pub async fn bulk(ctx: &Ctx) -> Result<(), Fail> {
    reclaim(ctx, &BULK).await
}

pub async fn sweeps(ctx: &Ctx) -> Result<(), Fail> {
    reclaim(ctx, &SWEEP).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_attempt_that_started_is_counted() {
        let row = |claimed: Option<i64>, reclaimed: Option<i64>, reclaims| Row {
            id: String::new(),
            reclaims,
            claimed: claimed.map(At),
            reclaimed: reclaimed.map(At),
            heartbeat: None,
            queued: At(0),
        };
        let now = At(1000);
        assert_eq!(decide(&row(Some(10), None, 0), now), Verdict::Count);
        assert_eq!(decide(&row(Some(10), Some(20), 5), now), Verdict::Requeue);
        assert_eq!(decide(&row(Some(30), Some(20), 5), now), Verdict::Fail { no_worker: false });
        assert_eq!(decide(&row(None, None, 0), At(DAY)), Verdict::Fail { no_worker: true });
    }
}
