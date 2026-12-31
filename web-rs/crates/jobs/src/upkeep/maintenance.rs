//! `platform.maintenance` (`runMaintenance` in `lib/jobs/maintenance.server.ts`): six steps, each on its own, so that
//! one that fails is said and the rest still run. The job itself succeeds.

use site_api::coins::{self, Kind, Move};
use site_api::fail::Fail;
use site_api::js::{At, DAY};

use crate::Ctx;

/// `IDEMPOTENCY_TTL_MS`, `OUTBOX_RETENTION_MS`, `SHARE_SWEEP_AFTER_MS`.
const IDEMPOTENCY_MS: i64 = DAY;
const OUTBOX_MS: i64 = 7 * DAY;
const SHARE_MS: i64 = 30 * DAY;
/// `revertExpiredPileOnGuards` and `refundExpiredPools`: how many one run takes, and `REFUND_BATCH`.
const GUARDS: i64 = 200;
const POOLS: i64 = 50;
const CONTRIBUTIONS: i64 = 200;

pub async fn run(ctx: &Ctx) -> Result<(), Fail> {
    said("idempotency sweep", idempotency(ctx).await);
    said("outbox sweep", outbox(ctx).await);
    said("pile-on revert", guards(ctx).await);
    said("pool refund sweep", pools(ctx).await);
    said("music share sweep", shares(ctx).await);
    said("app token sweep", tokens(ctx).await);
    Ok(())
}

fn said(step: &str, done: Result<(), Fail>) {
    if let Err(error) = done {
        eprintln!("[jobs] maintenance: {step} failed: {error:?}");
    }
}

async fn delete(ctx: &Ctx, name: &'static str, sql: &str, before: At) -> Result<(), Fail> {
    ctx.db.all(name, sql, &[&before]).await?;
    Ok(())
}

async fn idempotency(ctx: &Ctx) -> Result<(), Fail> {
    let sql = r#"delete from site_idempotency_key where "createdAt" < $1"#;
    delete(ctx, "jobs.maintenance.keys", sql, ctx.now.plus(-IDEMPOTENCY_MS)).await
}

async fn outbox(ctx: &Ctx) -> Result<(), Fail> {
    let sql = r#"delete from outbox_event where "deliveredAt" is not null and "deliveredAt" < $1"#;
    delete(ctx, "jobs.maintenance.outbox", sql, ctx.now.plus(-OUTBOX_MS)).await
}

async fn shares(ctx: &Ctx) -> Result<(), Fail> {
    let sql = r#"delete from music_share where "expiresAt" < $1"#;
    delete(ctx, "jobs.maintenance.shares", sql, ctx.now.plus(-SHARE_MS)).await
}

/// A refresh token takes its access tokens with it.
async fn tokens(ctx: &Ctx) -> Result<(), Fail> {
    let access = r#"delete from oauth_access_token where "expiresAt" < $1"#;
    delete(ctx, "jobs.maintenance.access", access, ctx.now).await?;
    let refresh = r#"delete from oauth_refresh_token where "expiresAt" < $1"#;
    delete(ctx, "jobs.maintenance.refresh", refresh, ctx.now).await
}

/// Each guard is claimed (ACTIVE to REVERTED) before the post's control is put back, so it is put back once. One that
/// fails is left for the next run.
async fn guards(ctx: &Ctx) -> Result<(), Fail> {
    let due = ctx
        .db
        .all(
            "jobs.maintenance.guards",
            r#"select "postId", "previousControl"::text from pile_on_guard
               where status = 'ACTIVE' and "expiresAt" <= $1 limit $2"#,
            &[&ctx.now, &GUARDS],
        )
        .await?;
    for row in &due {
        let (post, previous): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        let _ = revert(ctx, &post, &previous).await;
    }
    Ok(())
}

async fn revert(ctx: &Ctx, post: &str, previous: &str) -> Result<(), Fail> {
    let tx = ctx.db.begin().await?;
    let claimed = tx
        .all(
            "jobs.maintenance.claimGuard",
            r#"update pile_on_guard set status = 'REVERTED' where "postId" = $1 and status = 'ACTIVE' returning 1"#,
            &[&post],
        )
        .await?;
    if claimed.is_empty() {
        return Ok(());
    }
    tx.all(
        "jobs.maintenance.control",
        r#"update rmheet set "replyControl" = $2::text::"RMHarkReplyControl", "updatedAt" = $3
           where id = $1 and "replyControl" = 'FOLLOWING'"#,
        &[&post, &previous, &ctx.now],
    )
    .await?;
    tx.commit().await
}

/// Pools that expired short of their goal give their contributors' coins back (`lib/commerce/pools.server.ts`).
async fn pools(ctx: &Ctx) -> Result<(), Fail> {
    let due = ctx
        .db
        .all(
            "jobs.maintenance.pools",
            r#"select id from pool where "expiresAt" <= $1 and "settledAt" is null and "refundedAt" is null
               order by "expiresAt" limit $2"#,
            &[&ctx.now, &POOLS],
        )
        .await?;
    for row in &due {
        let pool: String = row.try_get(0)?;
        // One bad pool does not stop the others; it stays unmarked and is tried again.
        if let Err(error) = refund(ctx, &pool).await {
            eprintln!("[jobs] maintenance: pool refund failed for {pool}: {error:?}");
        }
    }
    Ok(())
}

/// Each contribution is claimed and paid in a transaction of its own, under the ledger key of its id. The pool is
/// marked only once nothing is owing.
async fn refund(ctx: &Ctx, pool: &str) -> Result<(), Fail> {
    loop {
        let batch = ctx
            .db
            .all(
                "jobs.maintenance.contributions",
                r#"select id, "userId", coins from pool_contribution
                   where "poolId" = $1 and "refundedAt" is null order by id limit $2"#,
                &[&pool, &CONTRIBUTIONS],
            )
            .await?;
        for row in &batch {
            let (id, user, amount): (i64, String, i32) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
            let tx = ctx.db.begin().await?;
            let claim = tx
                .all(
                    "jobs.maintenance.claimContribution",
                    r#"update pool_contribution set "refundedAt" = $2 where id = $1 and "refundedAt" is null
                       returning 1"#,
                    &[&id, &ctx.now],
                )
                .await?;
            if claim.is_empty() {
                continue;
            }
            let key = format!("pool-refund:{id}");
            let movement = Move::new(Kind::Gift).note("Pool refund — goal not met").about("pool", pool).key(&key);
            coins::credit(&tx, &user, i64::from(amount), movement).await?;
            tx.commit().await?;
        }
        if (batch.len() as i64) < CONTRIBUTIONS {
            break;
        }
    }
    ctx.db
        .all(
            "jobs.maintenance.markPool",
            r#"update pool set "refundedAt" = $2, raised = 0
               where id = $1 and "settledAt" is null and "refundedAt" is null and not exists
                 (select 1 from pool_contribution where "poolId" = $1 and "refundedAt" is null)"#,
            &[&pool, &ctx.now],
        )
        .await?;
    Ok(())
}
