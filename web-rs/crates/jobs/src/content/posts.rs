//! `lib/posts-plus/lifecycle.server.ts`, and `softDeletePostAsAuthor` of `lib/trash/trash.server.ts`.

use std::time::Instant;

use serde::Serialize;
use site_api::fail::Fail;
use site_api::js::At;

use crate::Ctx;

const EXPIRY_BATCH: i64 = 100;
const EXPIRY_MAX_BATCHES: usize = 20;
const USERS_PER_RUN: i64 = 100;
const POSTS_PER_BATCH: i64 = 100;
const BATCHES_PER_USER: usize = 5;
const RUN_BUDGET_SECONDS: u64 = 4 * 60;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Gone<'a> {
    id: &'a str,
    deleted_at: At,
    deleted_by_admin: bool,
    content: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Event<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    rmhark_id: &'a str,
    payload: Gone<'a>,
    timestamp: At,
}

/// Into the author's recycle bin. Whether this call was the one that put it there.
pub(super) async fn soft_delete(ctx: &Ctx, user: &str, post: &str) -> Result<bool, Fail> {
    let found = ctx
        .db
        .one("jobs.posts.one", r#"select "userId", "deletedAt" is not null from rmheet where id = $1"#, &[&post])
        .await?;
    let Some(row) = found else { return Ok(false) };
    if row.try_get::<_, String>(0)? != user || row.try_get(1)? {
        return Ok(false);
    }
    let tx = ctx.db.begin().await?;
    let claimed = tx
        .one(
            "jobs.posts.delete",
            r#"update rmheet set "deletedAt" = $3, "deletedBy" = 'author', "pinnedAt" = null, "updatedAt" = $3
               where id = $1 and "userId" = $2 and "deletedAt" is null returning "communityId""#,
            &[&post, &user, &ctx.now],
        )
        .await?;
    // Another delete won: its counters are its own.
    if let Some(row) = claimed {
        let community: Option<String> = row.try_get(0)?;
        tx.all(
            "jobs.posts.untag",
            r#"with gone as (delete from post_hashtag where "rmheetId" = $1 returning "hashtagId")
               update hashtag set "postCount" = "postCount" - 1, "updatedAt" = $2
               where id in (select "hashtagId" from gone)"#,
            &[&post, &ctx.now],
        )
        .await?;
        tx.all(
            "jobs.posts.userCount",
            r#"update "user" set "postCount" = "postCount" - 1, "updatedAt" = $2 where id = $1 and "postCount" > 0"#,
            &[&user, &ctx.now],
        )
        .await?;
        if let Some(community) = community {
            tx.all(
                "jobs.posts.communityCount",
                r#"update community set "postCount" = "postCount" - 1 where id = $1 and "postCount" > 0"#,
                &[&community],
            )
            .await?;
        }
    }
    tx.commit().await?;

    let event = Event {
        kind: "rmhark.deleted",
        rmhark_id: post,
        payload: Gone {
            id: post,
            deleted_at: ctx.now,
            deleted_by_admin: false,
            content: "[This RMHark was deleted by the user]",
        },
        timestamp: ctx.now,
    };
    ctx.app().await?.bus.publish("feed", &format!("post:{post}"), &event).await;
    Ok(true)
}

pub async fn expire(ctx: &Ctx) -> Result<(), Fail> {
    for _ in 0..EXPIRY_MAX_BATCHES {
        let due = ctx
            .db
            .all(
                "jobs.posts.expired",
                r#"select "postId", "userId" from post_lifecycle where "expiresAt" <= $1
                   order by "expiresAt" limit $2"#,
                &[&ctx.now, &EXPIRY_BATCH],
            )
            .await?;
        if due.is_empty() {
            break;
        }
        let mut posts = Vec::new();
        for row in &due {
            let (post, user): (String, String) = (row.try_get(0)?, row.try_get(1)?);
            if let Err(error) = soft_delete(ctx, &user, &post).await {
                eprintln!("[expiry] delete failed: {post} {error:?}");
            }
            posts.push(post);
        }
        ctx.db
            .all(
                "jobs.posts.expiryDone",
                r#"delete from post_lifecycle where "postId" = any($1) and "expiresAt" <= $2"#,
                &[&posts, &ctx.now],
            )
            .await?;
        if (due.len() as i64) < EXPIRY_BATCH {
            break;
        }
    }
    Ok(())
}

pub async fn auto_delete(ctx: &Ctx) -> Result<(), Fail> {
    let started = Instant::now();
    let settings = ctx
        .db
        .all(
            "jobs.posts.autoDelete",
            r#"select "userId", months from post_auto_delete where "lastRunAt" is null or "lastRunAt" < $1
               order by "lastRunAt" asc nulls first limit $2"#,
            &[&ctx.now.plus(-20 * 3_600_000), &USERS_PER_RUN],
        )
        .await?;
    for row in &settings {
        if started.elapsed().as_secs() > RUN_BUDGET_SECONDS || *ctx.stopping.borrow() {
            break;
        }
        let user: String = row.try_get(0)?;
        let months: i32 = row.try_get(1)?;
        let cutoff = ctx.now.plus_months(-i64::from(months));
        let mut drained = true;
        for batch in 0..BATCHES_PER_USER {
            // Never a pinned post, one the owner bookmarked, or one they took back out of the bin.
            let ids = ctx
                .db
                .all(
                    "jobs.posts.autoDeleteDue",
                    r#"select p.id from rmheet p where p."userId" = $1 and p."deletedAt" is null
                         and p."pinnedAt" is null and p."createdAt" < $2
                         and not exists (select 1 from saved_item s
                           where s."userId" = $1 and s."entityType" = 'rmhark' and s."entityId" = p.id)
                         and not exists (select 1 from post_lifecycle l where l."postId" = p.id and l."keepForever")
                       order by p."createdAt" limit $3"#,
                    &[&user, &cutoff, &POSTS_PER_BATCH],
                )
                .await?;
            for id in &ids {
                let id: String = id.try_get(0)?;
                if let Err(error) = soft_delete(ctx, &user, &id).await {
                    eprintln!("[auto-delete] failed: {id} {error:?}");
                }
            }
            if (ids.len() as i64) < POSTS_PER_BATCH {
                break;
            }
            if batch == BATCHES_PER_USER - 1 {
                drained = false;
            }
        }
        ctx.db
            .all(
                "jobs.posts.autoDeleteRan",
                r#"update post_auto_delete set "lastRunAt" = $2, "updatedAt" = $3 where "userId" = $1"#,
                &[&user, &drained.then_some(ctx.now), &ctx.now],
            )
            .await?;
    }
    Ok(())
}
