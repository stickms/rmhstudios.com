//! `medschools.rmh-publish` (`features/medschools/scrape/run-rmh-publish.ts`): the daily copy of the RMH tracker
//! counts into the figures the public readers see, recorded in `med_source_run`. A failed run is recorded and not
//! retried, as in Node.

use site_api::fail::Fail;
use site_api::{id, js};

use crate::Ctx;

/// `closeStaleRuns`: a RUNNING row is what a killed run left behind.
const CLOSE_STALE: &str = r#"update med_source_run set status = 'FAILED', "finishedAt" = $1, error = 'interrupted'
    where source = 'RMH' and job = 'rmh-publish' and status = 'RUNNING'"#;

const OPEN: &str = r#"insert into med_source_run (id, source, job, trigger, status, "startedAt")
    values ($1, 'RMH', 'rmh-publish', $2::text::"MedRunTrigger", 'RUNNING', $3)"#;

/// `lastRealRunWithin` with `RMH_PUBLISH_MIN_INTERVAL_MS`: a run that was not by hand, ended well and did its work.
const RECENT: &str = r#"select exists (select 1 from med_source_run
    where source = 'RMH' and job = 'rmh-publish' and "startedAt" >= $1 and trigger <> 'MANUAL'
      and status in ('OK', 'PARTIAL')
      and coalesce(stats->>'outcome', '') not in ('paused-peak', 'skipped-min-interval'))"#;

/// The writer of the counts (`share-sync.server.ts`) takes these locks, ascending, before it touches a school's rows.
const LOCK: &str = r#"select pg_advisory_xact_lock(hashtextextended('med-rmh:' || s."schoolId", 0))
    from (select distinct "schoolId" from med_cycle_count where source = 'RMH' order by "schoolId") s"#;

const PUBLISH: &str = r#"with removed as (
      delete from med_cycle_count where source = 'RMH' and count = 0 returning 1
    ), published as (
      update med_cycle_count set "publishedCount" = count, "publishedContributors" = contributors
      where source = 'RMH' and count > 0
        and ("publishedCount" is distinct from count or "publishedContributors" is distinct from contributors)
      returning 1
    )
    select (select count(*) from published), (select count(*) from removed)"#;

const CLOSE: &str = r#"update med_source_run set status = $2::text::"MedRunStatus", "finishedAt" = $3, error = $5,
    stats = jsonb_build_object('outcome', $4::text, 'published', $6::bigint, 'removed', $7::bigint)
    where id = $1"#;

async fn publish(ctx: &Ctx) -> Result<(i64, i64), Fail> {
    let tx = ctx.db.begin().await?;
    tx.all("jobs.medschools.lock", LOCK, &[]).await?;
    let row = tx.one("jobs.medschools.publish", PUBLISH, &[]).await?;
    let row = row.ok_or_else(|| Fail::broke("the snapshot gave no counts"))?;
    let counts = (row.try_get(0)?, row.try_get(1)?);
    tx.commit().await?;
    Ok(counts)
}

pub async fn run(ctx: &Ctx, manual: bool) -> Result<(), Fail> {
    if let Err(error) = ctx.db.all("jobs.medschools.stale", CLOSE_STALE, &[&ctx.now]).await {
        eprintln!("[rmh-jobs] rmh-publish: could not close stale runs: {error:?}");
    }
    let run = id::cuid();
    let trigger = if manual { "MANUAL" } else { "CRON" };
    ctx.db.all("jobs.medschools.open", OPEN, &[&run, &trigger, &ctx.now]).await?;

    // A ledger that cannot be read counts as a recent run: the next cron tick tries again.
    let recent = !manual && {
        let since = ctx.now.plus(-20 * 3_600_000);
        let row = ctx.db.one("jobs.medschools.recent", RECENT, &[&since]).await;
        row.ok().flatten().and_then(|row| row.try_get::<_, bool>(0).ok()).unwrap_or(true)
    };
    let (outcome, result) = if recent { ("skipped-min-interval", Ok((0, 0))) } else { ("ran", publish(ctx).await) };
    let (status, error, (published, removed)) = match result {
        Ok(counts) => ("OK", None, counts),
        Err(error) => {
            eprintln!("[rmh-jobs] rmh-publish: run failed: {error:?}");
            ("FAILED", Some(js::head(&format!("{error:?}"), 150).to_owned()), (0, 0))
        }
    };
    ctx.db
        .all("jobs.medschools.close", CLOSE, &[&run, &status, &ctx.now, &outcome, &error, &published, &removed])
        .await?;
    Ok(())
}
