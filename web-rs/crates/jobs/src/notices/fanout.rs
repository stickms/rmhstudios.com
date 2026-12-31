//! Durable fan-outs (`lib/fanout/run.server.ts`, `queue.server.ts`, `lib/jobs/lease.ts`): the `fanout_run` row is the
//! authority on who may send, a batch is told before its progress is written, and a resumed run skips who was told.

use std::collections::HashSet;

use serde_json::{Value, json};
use site_api::db::Db;
use site_api::fail::Fail;
use site_api::id;
use site_api::js::{self, At};

use crate::Ctx;
use crate::boss::Send as Options;

const LEASE_MS: i64 = 120_000;
const MAX_RECLAIMS: i32 = 5;

/// One batch of the audience, already filtered by the fan-out's own rules.
#[derive(Default)]
pub struct Batch {
    pub recipients: Vec<String>,
    /// Members whose unread alert is reworded instead of a new one (post alerts).
    pub collapse: Vec<String>,
    pub last_id: Option<String>,
    pub scanned: i32,
    pub done: bool,
}

impl Batch {
    pub fn nobody() -> Batch {
        Batch { done: true, ..Batch::default() }
    }
}

pub struct Run<'a> {
    pub kind: &'static str,
    pub subject: &'a str,
    /// The notification a delivery writes, as "already told" looks for it.
    pub entity_type: &'a str,
    pub link: &'a str,
}

pub trait Fanout {
    /// Reads and filters the next batch strictly after `cursor`. `scanned` is what earlier batches read.
    async fn step(&mut self, cursor: Option<&str>, scanned: i32) -> Result<Batch, Fail>;
    async fn send(&mut self, recipients: &[String], collapse: &[String]) -> Result<(), Fail>;
}

/// `runFanout`. A run held by a live runner, done or failed: nothing is done.
pub async fn run(ctx: &Ctx, run: &Run<'_>, spec: &mut impl Fanout) -> Result<(), Fail> {
    let db = &ctx.db;
    let beat = At::now();
    let created = db
        .all(
            "jobs.fanoutCreate",
            r#"insert into fanout_run (id, kind, "subjectId", status, "heartbeatAt", "claimedAt", "startedAt")
               values ($1, $2, $3, 'RUNNING', $4, $4, $5) on conflict do nothing returning 1"#,
            &[&id::cuid(), &run.kind, &run.subject, &beat, &ctx.now],
        )
        .await?;
    let resumed = created.is_empty();
    if resumed {
        let claimed = db
            .all(
                "jobs.fanoutClaim",
                r#"update fanout_run set "heartbeatAt" = $3, "claimedAt" = $3 where kind = $1 and "subjectId" = $2
                     and status = 'RUNNING' and "heartbeatAt" < $4 returning 1"#,
                &[&run.kind, &run.subject, &beat, &At(ctx.now.0 - LEASE_MS)],
            )
            .await?;
        if claimed.is_empty() {
            return Ok(());
        }
    }
    let row = db
        .one(
            "jobs.fanoutRead",
            r#"select id, cursor, scanned, "startedAt" from fanout_run where kind = $1 and "subjectId" = $2"#,
            &[&run.kind, &run.subject],
        )
        .await?;
    let Some(row) = row else { return Ok(()) };
    let id: String = row.try_get(0)?;
    let mut lease = beat;
    let result =
        batches(db, run, spec, &id, &mut lease, row.try_get(1)?, row.try_get(2)?, resumed, row.try_get(3)?).await;
    match result {
        // Somebody else holds the lease now.
        Ok(false) => Ok(()),
        Ok(true) => {
            db.all(
                "jobs.fanoutDone",
                r#"update fanout_run set status = 'DONE', "finishedAt" = $3
                   where id = $1 and status = 'RUNNING' and "heartbeatAt" = $2"#,
                &[&id, &lease, &At::now()],
            )
            .await?;
            Ok(())
        }
        Err(error) => {
            // The lease goes back, so that the job's retry resumes at once.
            let _ = db
                .all(
                    "jobs.fanoutRelease",
                    r#"update fanout_run set "heartbeatAt" = $3 where id = $1 and status = 'RUNNING' and "heartbeatAt" = $2"#,
                    &[&id, &lease, &At(0)],
                )
                .await;
            Err(error)
        }
    }
}

/// True when the audience is exhausted, false when the lease was lost.
async fn batches(
    db: &Db,
    run: &Run<'_>,
    spec: &mut impl Fanout,
    id: &str,
    lease: &mut At,
    mut cursor: Option<String>,
    mut scanned: i32,
    resumed: bool,
    started: At,
) -> Result<bool, Fail> {
    let mut first = true;
    loop {
        let Batch { mut recipients, mut collapse, last_id, scanned: read, done } =
            spec.step(cursor.as_deref(), scanned).await?;
        let mut skipped = 0;
        if first && resumed {
            // The earlier runner may have sent this batch before it died.
            let before = recipients.len() + collapse.len();
            let ids: Vec<String> = recipients.iter().chain(&collapse).cloned().collect();
            let told: HashSet<String> = db
                .all(
                    "jobs.fanoutTold",
                    r#"select "userId" from notification where "userId" = any($1) and type = 'SYSTEM'
                         and "createdAt" >= $2 and "entityType" = $3 and link = $4"#,
                    &[&ids, &started, &run.entity_type, &run.link],
                )
                .await?
                .iter()
                .map(|row| row.try_get(0))
                .collect::<Result<_, _>>()?;
            recipients.retain(|id| !told.contains(id));
            collapse.retain(|id| !told.contains(id));
            skipped = before - recipients.len() - collapse.len();
        }
        first = false;
        if !recipients.is_empty() || !collapse.is_empty() {
            spec.send(&recipients, &collapse).await?;
        }
        let beat = At::now();
        let next = last_id.or(cursor);
        let progress = db
            .all(
                "jobs.fanoutProgress",
                r#"update fanout_run set "heartbeatAt" = $3, cursor = $4, sent = sent + $5, collapsed = collapsed + $6,
                     scanned = scanned + $7 where id = $1 and status = 'RUNNING' and "heartbeatAt" = $2 returning 1"#,
                &[&id, &*lease, &beat, &next, &((recipients.len() + skipped) as i32), &(collapse.len() as i32), &read],
            )
            .await?;
        if progress.is_empty() {
            return Ok(false);
        }
        *lease = beat;
        cursor = next;
        scanned += read;
        if done {
            return Ok(true);
        }
    }
}

/// `reclaimDecision`, without the lease: the query has already asked for expired ones.
#[derive(Debug, PartialEq)]
enum Verdict {
    Requeue,
    Count,
    Fail,
}

fn decide(
    claimed: Option<At>,
    reclaimed: Option<At>,
    heartbeat: Option<At>,
    started: At,
    reclaims: i32,
    now: At,
) -> Verdict {
    let attempted = claimed.or(heartbeat).is_some_and(|c| reclaimed.is_none_or(|r| c.0 > r.0));
    if attempted {
        return if reclaims >= MAX_RECLAIMS { Verdict::Fail } else { Verdict::Count };
    }
    let waiting = claimed.iter().chain(&heartbeat).map(|at| at.0).max().unwrap_or(started.0);
    if now.0 - waiting >= js::DAY { Verdict::Fail } else { Verdict::Requeue }
}

/// The queue, data and singleton key that run a reclaimed fan-out again (`reclaimJob`).
fn job_of(kind: &str, subject: &str) -> (&'static str, Value, String) {
    match kind {
        "tube-party" => ("rmhtube.party-fanout", json!({ "roomId": subject }), format!("tube-party:{subject}")),
        "news-story-article" => {
            let (story, article) = subject
                .split_once(':')
                .filter(|(story, article)| !story.is_empty() && !article.is_empty())
                .unwrap_or((subject, ""));
            (
                "news.story-article-fanout",
                json!({ "storyId": story, "articleSlug": article }),
                format!("news-story-article:{story}:{article}"),
            )
        }
        "post-alert" => ("communities.post-alerts", json!({ "postId": subject }), format!("post:{subject}")),
        _ => ("events.update-fanout", json!({ "updateId": subject }), format!("event-update:{subject}")),
    }
}

/// `reclaimStalledFanouts` and the cron that sends what it returns.
pub async fn reclaim(ctx: &Ctx) -> Result<(), Fail> {
    let (db, now) = (&ctx.db, ctx.now);
    let cutoff = At(now.0 - LEASE_MS);
    let rows = db
        .all(
            "jobs.fanoutStalled",
            r#"select id, kind, "subjectId", reclaims, "claimedAt", "reclaimedAt", "heartbeatAt", "startedAt"
               from fanout_run where status = 'RUNNING' and "heartbeatAt" < $1 order by "startedAt" asc limit 50"#,
            &[&cutoff],
        )
        .await?;
    let mut requeue = Vec::new();
    for row in rows {
        let id: String = row.try_get(0)?;
        let (kind, subject): (String, String) = (row.try_get(1)?, row.try_get(2)?);
        let reclaims: i32 = row.try_get(3)?;
        let (claimed, reclaimed): (Option<At>, Option<At>) = (row.try_get(4)?, row.try_get(5)?);
        let verdict = decide(claimed, reclaimed, row.try_get(6)?, row.try_get(7)?, reclaims, now);
        if verdict == Verdict::Requeue {
            requeue.push((kind, subject));
            continue;
        }
        // A compare-and-set on what was read, so that two sweeps never count one run twice.
        let set = if verdict == Verdict::Fail {
            r#"status = 'FAILED', "finishedAt" = $6"#
        } else {
            r#"reclaims = reclaims + 1, "reclaimedAt" = $6"#
        };
        let changed = db
            .all(
                if verdict == Verdict::Fail { "jobs.fanoutFail" } else { "jobs.fanoutCount" },
                &format!(
                    r#"update fanout_run set {set} where id = $1 and reclaims = $2
                         and "claimedAt" is not distinct from $3 and "reclaimedAt" is not distinct from $4
                         and status = 'RUNNING' and "heartbeatAt" < $5 returning 1"#
                ),
                &[&id, &reclaims, &claimed, &reclaimed, &cutoff, &now],
            )
            .await?;
        if changed.is_empty() {
            continue;
        }
        if verdict == Verdict::Fail {
            eprintln!("[fanout] {kind} {subject} stopped");
        } else {
            requeue.push((kind, subject));
        }
    }
    for (kind, subject) in requeue {
        let (queue, data, key) = job_of(&kind, &subject);
        let options =
            Options { singleton_key: Some(&key), retry_limit: Some(3), retry_delay: Some(60), ..Options::default() };
        ctx.queue.send(db, queue, &data, options).await?;
    }
    Ok(())
}
