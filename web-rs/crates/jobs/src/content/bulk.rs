//! `bulk.run`: `runBulkOperation` (`lib/bulk/bulk.server.ts`), with the filter of `types.ts`, `unfollowUser`, the
//! soft deletes of `trash.server.ts` and `recordTombstones`.
//!
//! Stricter than Node in one place: a row whose kind or filter cannot be read fails the operation. Node takes such a
//! row for "delete posts" and "no filter".

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Value, json};
use site_api::fail::Fail;
use site_api::js::{At, DAY};
use site_api::notify;

use super::posts::soft_delete;
use crate::Ctx;
use crate::boss::Send;

const LEASE_MS: i64 = 2 * 60 * 1000;
const STALLED_AFTER_MS: i64 = 10 * 60 * 1000;
const CHUNK: i64 = 100;
const MAX_OLDER_THAN_DAYS: i64 = 3650;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Kind {
    DeletePosts,
    DeleteComments,
    Unfollow,
    ClearHistory,
    ClearBookmarks,
    UnlikePosts,
    DeleteReposts,
}

/// `bulkFilterSchema`.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Filter {
    older_than_days: Option<i64>,
    before: Option<String>,
    max_likes: Option<i32>,
    only_replies: Option<bool>,
    tag: Option<String>,
}

/// What a chunk is picked by. A kind that does not heed a field of the filter never looks at it.
struct Match {
    kind: Kind,
    user: String,
    before: Option<At>,
    max_likes: Option<i32>,
    only_replies: bool,
    tag: Option<String>,
}

impl Match {
    fn new(kind: Kind, user: String, filter: Filter, reference: At) -> Result<Match, Fail> {
        let refused = || Fail::broke("the operation's filter is not one that is read");
        let days = filter.older_than_days;
        if days.is_some_and(|d| !(0..=MAX_OLDER_THAN_DAYS).contains(&d)) || filter.max_likes.is_some_and(|n| n < 0) {
            return Err(refused());
        }
        let given = filter.before.as_deref().map(|text| At::parse(text).ok_or_else(refused)).transpose()?;
        // The narrower of the two windows. It is fixed when the operation was made, as the preview counted it.
        let before = days.map(|d| reference.plus(-d * DAY)).into_iter().chain(given).min_by_key(|at| at.0);
        Ok(Match {
            kind,
            user,
            before,
            max_likes: filter.max_likes,
            only_replies: filter.only_replies.unwrap_or(false),
            tag: filter.tag.filter(|tag| !tag.is_empty()).map(|tag| tag.to_lowercase()),
        })
    }

    /// The next rows after `after`, by id: each row's id, and who is followed or which post it is on.
    async fn chunk(&self, ctx: &Ctx, after: &Option<String>) -> Result<Vec<(String, Option<String>)>, Fail> {
        let (user, before) = (&self.user, &self.before);
        macro_rules! sql {
            ($extra:literal, $table:literal, $owner:literal, $time:literal, $more:literal) => {
                concat!(
                    "select id, ",
                    $extra,
                    " from ",
                    $table,
                    r#" t where ""#,
                    $owner,
                    r#"" = $1 and ($2::text is null or id > $2) and ($3::timestamp is null or ""#,
                    $time,
                    r#"" < $3)"#,
                    $more,
                    " order by id limit $4"
                )
            };
        }
        let plain =
            |sql: &'static str| async move { ctx.db.all("jobs.bulk.chunk", sql, &[user, after, before, &CHUNK]).await };
        let rows = match self.kind {
            Kind::DeletePosts => {
                ctx.db
                    .all(
                        "jobs.bulk.posts",
                        sql!(
                            "null::text",
                            "rmheet",
                            "userId",
                            "createdAt",
                            r#" and "deletedAt" is null and ($5::int is null or "likeCount" <= $5)
                                and (not $6 or "threadRootId" is not null)
                                and ($7::text is null or exists (select 1 from post_hashtag p
                                     join hashtag h on h.id = p."hashtagId" where p."rmheetId" = t.id and h.tag = $7))"#
                        ),
                        &[user, after, before, &CHUNK, &self.max_likes, &self.only_replies, &self.tag],
                    )
                    .await
            }
            Kind::DeleteComments => {
                ctx.db
                    .all(
                        "jobs.bulk.comments",
                        sql!(
                            "null::text",
                            "rmheet_comment",
                            "userId",
                            "createdAt",
                            r#" and "deletedAt" is null and ($5::int is null or "likeCount" <= $5)
                                and (not $6 or "parentId" is not null)"#
                        ),
                        &[user, after, before, &CHUNK, &self.max_likes, &self.only_replies],
                    )
                    .await
            }
            Kind::Unfollow => plain(sql!(r#""followingId""#, "follow", "followerId", "createdAt", "")).await,
            Kind::ClearHistory => plain(sql!("null::text", "history_entry", "userId", "updatedAt", "")).await,
            Kind::ClearBookmarks => {
                plain(sql!(r#""entityId""#, "saved_item", "userId", "createdAt", r#" and "entityType" = 'rmhark'"#))
                    .await
            }
            Kind::UnlikePosts => plain(sql!(r#""rmheetId""#, "rmheet_like", "userId", "createdAt", "")).await,
            Kind::DeleteReposts => plain(sql!(r#""rmheetId""#, "rmheet_repost", "userId", "createdAt", "")).await,
        }?;
        rows.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).collect()
    }
}

async fn delete_comment(ctx: &Ctx, user: &str, comment: &str) -> Result<bool, Fail> {
    let found = ctx
        .db
        .one(
            "jobs.bulk.comment",
            r#"update rmheet_comment set "deletedAt" = $3, "deletedBy" = 'author', "updatedAt" = $3
               where id = $1 and "userId" = $2 and "deletedAt" is null returning id"#,
            &[&comment, &user, &ctx.now],
        )
        .await?;
    Ok(found.is_some())
}

/// `unfollowUser`: the edge, both counts and the follow log as one, then what reads them.
async fn unfollow(ctx: &Ctx, follower: &str, followed: &str) -> Result<bool, Fail> {
    if follower == followed {
        return Ok(false);
    }
    let target = ctx.db.one("jobs.bulk.target", r#"select id from "user" where id = $1"#, &[&followed]).await?;
    if target.is_none() {
        return Ok(false);
    }
    let tx = ctx.db.begin().await?;
    let gone = tx
        .one(
            "jobs.bulk.unfollow",
            r#"delete from follow where "followerId" = $1 and "followingId" = $2 returning id"#,
            &[&follower, &followed],
        )
        .await?;
    // Already unfollowed, which Node counts as done.
    if gone.is_none() {
        return Ok(true);
    }
    tx.all(
        "jobs.bulk.followers",
        r#"update "user" set "followerCount" = "followerCount" - 1, "updatedAt" = $2
           where id = $1 and "followerCount" > 0"#,
        &[&followed, &ctx.now],
    )
    .await?;
    tx.all(
        "jobs.bulk.following",
        r#"update "user" set "followingCount" = "followingCount" - 1, "updatedAt" = $2
           where id = $1 and "followingCount" > 0"#,
        &[&follower, &ctx.now],
    )
    .await?;
    tx.all(
        "jobs.bulk.followEvent",
        r#"insert into follow_event ("followerId", "followingId", kind) values ($1, $2, 'unfollow')"#,
        &[&follower, &followed],
    )
    .await?;
    tx.commit().await?;

    let app = ctx.app().await?;
    app.cache.drop_key(&format!("following-ids:{follower}")).await;
    app.cache.drop_key(&format!("leaderboard:friends:{follower}")).await;
    app.cache.drop_tag(&format!("audience:{followed}")).await;
    // The notification of the follow, and the webhook: a failure of either is no failure of the unfollow.
    let notices = ctx
        .db
        .all(
            "jobs.bulk.unnotify",
            r#"delete from notification where "userId" = $1 and "actorId" = $2 and type = 'FOLLOW'
                 and "entityType" = 'user' and "entityId" = $2 and not read returning id"#,
            &[&followed, &follower],
        )
        .await;
    match notices {
        Ok(rows) => notify::adjust_unread(app, followed, -(rows.len() as i64)).await,
        Err(error) => eprintln!("[notifications] failed to remove notification: {error:?}"),
    }
    let job = json!({ "actorId": follower,
        "webhook": { "event": "follow.deleted", "data": { "followingId": followed } } });
    let options = Send { retry_limit: Some(2), retry_delay: Some(10), expire_seconds: Some(300), ..Send::default() };
    if let Err(error) = ctx.queue.send(&ctx.db, "engagement.progression", &job, options).await {
        eprintln!("[jobs] enqueue failed: {error:?}");
    }
    Ok(true)
}

/// The operation as this runner holds it: `beat` is the lease.
struct Run {
    id: String,
    lease: At,
}

/// One chunk of likes or reposts, the posts' counts, their notifications and the progress, as one: all of it only if
/// this runner still holds the lease.
async fn engagement(
    ctx: &Ctx,
    on: &Match,
    run: &Run,
    rows: &[(String, Option<String>)],
    beat: At,
) -> Result<bool, Fail> {
    let like = matches!(on.kind, Kind::UnlikePosts);
    let (delete, count, kind) = if like {
        (
            r#"delete from rmheet_like where id = $1 and "userId" = $2 returning id"#,
            r#"update rmheet set "likeCount" = "likeCount" - $2, "updatedAt" = $3 where id = $1"#,
            "LIKE",
        )
    } else {
        (
            r#"delete from rmheet_repost where id = $1 and "userId" = $2 returning id"#,
            r#"update rmheet set "repostCount" = "repostCount" - $2, "updatedAt" = $3 where id = $1"#,
            "REPOST",
        )
    };
    let tx = ctx.db.begin().await?;
    let mut per_post: BTreeMap<&str, i32> = BTreeMap::new();
    let mut changed = 0i32;
    for (id, post) in rows {
        let gone = tx.all("jobs.bulk.disengage", delete, &[id, &on.user]).await?;
        if let Some(post) = post.as_deref().filter(|_| !gone.is_empty()) {
            changed += 1;
            *per_post.entry(post).or_default() += 1;
        }
    }
    for (post, n) in &per_post {
        tx.all("jobs.bulk.postCount", count, &[post, n, &ctx.now]).await?;
    }
    let posts: Vec<&str> = per_post.keys().copied().collect();
    let told = tx
        .all(
            "jobs.bulk.retract",
            r#"delete from notification where "actorId" = $1 and type::text = $2 and "entityType" = 'rmhark'
                 and "entityId" = any($3) and not read returning "userId""#,
            &[&on.user, &kind, &posts],
        )
        .await?;
    let last = rows.last().map(|(id, _)| id.as_str());
    let progress = tx
        .one(
            "jobs.bulk.progress",
            r#"update bulk_operation set "heartbeatAt" = $3, processed = processed + $4, "cursorId" = $5
               where id = $1 and status = 'RUNNING' and "heartbeatAt" = $2 returning id"#,
            &[&run.id, &run.lease, &beat, &changed, &last],
        )
        .await?;
    // Not committed, so rolled back.
    if progress.is_none() {
        return Ok(false);
    }
    tx.commit().await?;

    let mut per_recipient: BTreeMap<String, i64> = BTreeMap::new();
    for row in told {
        *per_recipient.entry(row.try_get(0)?).or_default() += 1;
    }
    if !per_recipient.is_empty() {
        let app = ctx.app().await?;
        for (recipient, n) in per_recipient {
            notify::adjust_unread(app, &recipient, -n).await;
        }
    }
    Ok(true)
}

/// Applies the operation to one chunk and writes the progress. False: this runner must stop.
async fn process(ctx: &Ctx, on: &Match, run: &Run, rows: &[(String, Option<String>)], beat: At) -> Result<bool, Fail> {
    let ids: Vec<&str> = rows.iter().map(|(id, _)| id.as_str()).collect();
    let changed = match on.kind {
        Kind::UnlikePosts | Kind::DeleteReposts => return engagement(ctx, on, run, rows, beat).await,
        // One at a time: each is a transaction of its own.
        Kind::DeletePosts => {
            let mut done = 0;
            for id in &ids {
                done += i32::from(soft_delete(ctx, &on.user, id).await?);
            }
            done
        }
        Kind::DeleteComments => {
            let mut done = 0;
            for id in &ids {
                done += i32::from(delete_comment(ctx, &on.user, id).await?);
            }
            done
        }
        Kind::Unfollow => {
            let mut done = 0;
            for followed in rows.iter().filter_map(|(_, followed)| followed.as_deref()) {
                done += i32::from(unfollow(ctx, &on.user, followed).await?);
            }
            done
        }
        Kind::ClearHistory => ctx
            .db
            .all(
                "jobs.bulk.history",
                r#"delete from history_entry where "userId" = $1 and id = any($2) returning id"#,
                &[&on.user, &ids],
            )
            .await?
            .len() as i32,
        Kind::ClearBookmarks => {
            let tx = ctx.db.begin().await?;
            let gone = tx
                .all(
                    "jobs.bulk.bookmarks",
                    r#"delete from saved_item where "userId" = $1 and "entityType" = 'rmhark' and id = any($2)
                       returning "entityId""#,
                    &[&on.user, &ids],
                )
                .await?;
            let posts = gone.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<String>, Fail>>()?;
            for post in &posts {
                tx.all(
                    "jobs.bulk.tombstone",
                    r#"insert into sync_tombstone ("userId", kind, "entityId", "deletedAt")
                       values ($1, 'bookmark', $2, $3)"#,
                    &[&on.user, post, &ctx.now],
                )
                .await?;
            }
            tx.commit().await?;
            posts.len() as i32
        }
    };
    // Done and not to be undone, so it is counted even when the operation was cancelled meanwhile.
    let progress = ctx
        .db
        .one(
            "jobs.bulk.count",
            r#"update bulk_operation set "heartbeatAt" = $3, processed = processed + $4, "cursorId" = $5
               where id = $1 and status in ('RUNNING', 'CANCELLED') and "heartbeatAt" = $2 returning status"#,
            &[&run.id, &run.lease, &beat, &changed, &ids.last().copied()],
        )
        .await?;
    Ok(match progress {
        Some(row) => row.try_get::<_, String>(0)? == "RUNNING",
        None => false,
    })
}

/// Walks the match set in chunks. False: stopped, with nothing more to write.
async fn walk(ctx: &Ctx, run: &mut Run, on: &Match, mut after: Option<String>) -> Result<bool, Fail> {
    loop {
        // Told to stop: the lease runs out and the reclaim sweep queues the operation again.
        if *ctx.stopping.borrow() {
            return Ok(false);
        }
        let chunk = on.chunk(ctx, &after).await?;
        let Some((last, _)) = chunk.last() else { return Ok(true) };
        let beat = At::now();
        if !process(ctx, on, run, &chunk, beat).await? {
            // Cancelled, or another runner's. A cancelled run gets its end.
            ctx.db
                .all(
                    "jobs.bulk.ended",
                    r#"update bulk_operation set "finishedAt" = $2
                       where id = $1 and status in ('CANCELLED', 'DONE', 'FAILED') and "finishedAt" is null"#,
                    &[&run.id, &At::now()],
                )
                .await?;
            return Ok(false);
        }
        run.lease = beat;
        after = Some(last.clone());
    }
}

pub async fn run(ctx: &Ctx, data: &Value) -> Result<(), Fail> {
    let Some(id) = data.get("operationId").and_then(Value::as_str) else {
        return Err(Fail::broke("bulk.run was sent without an operationId"));
    };
    let lease = At::now();
    // The lease: a waiting operation, one whose runner fell silent, or one from before there were leases.
    let claimed = ctx
        .db
        .one(
            "jobs.bulk.claim",
            r#"update bulk_operation set status = 'RUNNING', "heartbeatAt" = $2, "claimedAt" = $2
               where id = $1 and (status = 'PENDING'
                 or (status = 'RUNNING' and "heartbeatAt" < $3)
                 or (status = 'RUNNING' and "heartbeatAt" is null and "createdAt" < $4))
               returning kind, "userId", filter::text, "createdAt", "cursorId""#,
            &[&id, &lease, &ctx.now.plus(-LEASE_MS), &ctx.now.plus(-STALLED_AFTER_MS)],
        )
        .await?;
    let Some(row) = claimed else { return Ok(()) };
    let mut run = Run { id: id.to_owned(), lease };
    let (kind, user, filter): (String, String, String) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
    let (made, cursor): (At, Option<String>) = (row.try_get(3)?, row.try_get(4)?);

    let walked = async {
        let unread = |_| Fail::broke("the operation is of a kind or filter that is not read");
        let kind: Kind = serde_json::from_value(Value::String(kind)).map_err(unread)?;
        let filter: Option<Filter> = serde_json::from_str(&filter).map_err(unread)?;
        let on = Match::new(kind, user, filter.unwrap_or_default(), made)?;
        walk(ctx, &mut run, &on, cursor).await
    }
    .await;
    let (status, error) = match walked {
        Ok(false) => return Ok(()),
        Ok(true) => ("DONE", None),
        Err(error) => {
            eprintln!("[bulk] operation {id} failed: {error:?}");
            // The owner reads this in their list of operations: nothing of the inside goes there.
            ("FAILED", Some("The operation could not be finished."))
        }
    };
    ctx.db
        .all(
            "jobs.bulk.finish",
            r#"update bulk_operation set status = $3, error = $4, "finishedAt" = $5
               where id = $1 and status = 'RUNNING' and "heartbeatAt" = $2"#,
            &[&run.id, &run.lease, &status, &error, &At::now()],
        )
        .await?;
    Ok(())
}
