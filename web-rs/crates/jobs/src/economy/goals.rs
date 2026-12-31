//! `lib/economy/community-goal.server.ts`, `sweepCommunityGoals` and `refundGoal`.

use site_api::coins::{self, Kind, Move};
use site_api::fail::Fail;
use site_api::notify::{self, Notice, Preview, Type};

use crate::Ctx;

const REFUND_BATCH: i64 = 200;

pub async fn sweep(ctx: &Ctx) -> Result<(), Fail> {
    let due = ctx
        .db
        .all(
            "jobs.goals.due",
            "select id from community_goal where status = 'OPEN' and deadline <= $1 order by deadline limit 50",
            &[&ctx.now],
        )
        .await?;
    let mut closed = false;
    for row in &due {
        let id: String = row.try_get(0)?;
        let claim = ctx
            .db
            .all(
                "jobs.goals.close",
                "update community_goal set status = 'REFUNDING' where id = $1 and status = 'OPEN' and deadline <= $2 \
                 returning 1",
                &[&id, &ctx.now],
            )
            .await?;
        closed |= !claim.is_empty();
    }
    let refunding = ctx
        .db
        .all(
            "jobs.goals.refunding",
            "select id from community_goal where status = 'REFUNDING' order by deadline limit 25",
            &[],
        )
        .await?;
    for row in &refunding {
        let id: String = row.try_get(0)?;
        // One bad goal does not stall the others; it is tried again next run.
        if let Err(error) = refund(ctx, &id).await {
            eprintln!("[jobs] community-goals: refund failed for goal {id}: {error:?}");
        }
    }
    if closed {
        ctx.app().await?.cache.drop_key("cgoal:list").await;
    }
    Ok(())
}

/// Pays every outstanding pledge back, each in a transaction of its own that claims it first, then marks the goal.
async fn refund(ctx: &Ctx, goal: &str) -> Result<(), Fail> {
    loop {
        let batch = ctx
            .db
            .all(
                "jobs.goals.pledges",
                r#"select id, "userId", coins from community_goal_pledge
                   where "goalId" = $1 and "refundedAt" is null order by id limit $2"#,
                &[&goal, &REFUND_BATCH],
            )
            .await?;
        let mut progressed = false;
        for row in &batch {
            let (pledge, user, amount): (i64, String, i32) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
            let tx = ctx.db.begin().await?;
            let claim = tx
                .all(
                    "jobs.goals.claim",
                    r#"update community_goal_pledge set "refundedAt" = $2 where id = $1 and "refundedAt" is null
                       returning 1"#,
                    &[&pledge, &ctx.now],
                )
                .await?;
            if claim.is_empty() {
                continue;
            }
            let key = format!("cgoal-refund:{pledge}");
            let movement = Move::new(Kind::Gift).note("Community goal refund").about("cgoal", goal).key(&key);
            coins::credit(&tx, &user, i64::from(amount), movement).await?;
            tx.commit().await?;
            progressed = true;
        }
        if (batch.len() as i64) < REFUND_BATCH || !progressed {
            break;
        }
    }
    let marked = ctx
        .db
        .all(
            "jobs.goals.mark",
            r#"update community_goal set status = 'REFUNDED', "refundedAt" = $2
               where id = $1 and status = 'REFUNDING' and not exists
                 (select 1 from community_goal_pledge where "goalId" = $1 and "refundedAt" is null)
               returning 1"#,
            &[&goal, &ctx.now],
        )
        .await?;
    if marked.is_empty() {
        return Ok(());
    }
    let app = ctx.app().await?;
    app.cache.drop_key("cgoal:list").await;
    let pledgers = ctx
        .db
        .all(
            "jobs.goals.pledgers",
            r#"select distinct "userId" from community_goal_pledge where "goalId" = $1 limit 500"#,
            &[&goal],
        )
        .await?;
    for row in &pledgers {
        let user: String = row.try_get(0)?;
        notify::create(
            app,
            &Notice {
                entity: Some(("cgoal", goal)),
                preview: Preview::key("goal-refunded", vec![]),
                link: Some("/wallet?tab=community"),
                ..Notice::new(&user, Type::System)
            },
        )
        .await;
    }
    Ok(())
}
