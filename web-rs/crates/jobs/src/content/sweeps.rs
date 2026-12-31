//! `moderation.sweep`: `runSweep` (`lib/admin/sweeps.server.ts`) with what it calls of `moderateContent`
//! (`lib/moderation/content.server.ts`, posts and replies only), `issueStrike` and `overturnStrike`
//! (`strikes.server.ts`).
//!
//! Stricter than Node in two places: a job that names no sweep is an error, and a post is locked while it is removed
//! or restored, so its counters move once whatever the author does at the same time.

use std::sync::Arc;
use std::time::Instant;

use serde::Serialize;
use serde_json::Value;
use site_api::fail::Fail;
use site_api::js::{self, At, DAY};
use site_api::notify::{self, Notice, Param, Preview, Type};
use site_api::{App, id};

use crate::Ctx;

const LEASE_MS: i64 = 2 * 60 * 1000;
const BATCH: i64 = 100;
const NOTICE_GROUP_MS: i64 = 60 * 60 * 1000;
const AUTO_BAN_THRESHOLD: i64 = 3;
const AUTO_BAN_MS: i64 = 7 * DAY;
const AUTO_BAN_REASON: &str = "Reached 3 strikes";
const DELETED_ACCOUNT: &str = "Account deleted by user";
const ACCOUNT_STATUS: &str = "/settings/account-status";
const REMOVED_POST: &str = "[This post was removed by site moderation]";

const POST: &str = "rmhark";
const COMMENT: &str = "comment";

/// The job's moment, moving with the clock: a long run's heartbeats must.
struct Clock(At, Instant);

impl Clock {
    fn now(&self) -> At {
        self.0.plus(self.1.elapsed().as_millis() as i64)
    }
}

struct Sweep {
    id: String,
    subject: String,
    admin: String,
    from: At,
    to: At,
    posts: bool,
    replies: bool,
    reason: String,
    with_strike: bool,
    strike: Option<String>,
    phase: String,
    removed: i32,
    undone_by: Option<String>,
    cursor: Option<(String, At, String)>,
}

struct Run<'a> {
    ctx: &'a Ctx,
    app: &'a Arc<App>,
    clock: Clock,
    row: Sweep,
    /// The heartbeat this runner holds. None once another runner has it.
    lease: At,
}

pub async fn run(ctx: &Ctx, data: &Value) -> Result<(), Fail> {
    let sweep = data.get("sweepId").and_then(Value::as_str).ok_or_else(|| Fail::broke("no sweepId"))?;
    // Before anything is claimed: a process that cannot send the notices leaves the sweep for one that can.
    let app = ctx.app().await?;
    let clock = Clock(ctx.now, Instant::now());
    let beat = clock.now();
    let claimed = ctx
        .db
        .one(
            "jobs.sweep.claim",
            r#"update moderation_sweep set "heartbeatAt" = $2, "claimedAt" = $2
               where id = $1 and status = 'RUNNING' and ("heartbeatAt" is null or "heartbeatAt" < $3) returning id"#,
            &[&sweep, &beat, &ctx.now.plus(-LEASE_MS)],
        )
        .await?;
    if claimed.is_none() {
        return Ok(());
    }
    let Some(row) = load(ctx, sweep).await? else { return Ok(()) };
    let mut run = Run { ctx, app, clock, row, lease: beat };
    if let Err(error) = run.go().await {
        eprintln!("[sweeps] sweep {sweep} failed: {error:?}");
        if let Err(error) = run.mark_failed(&format!("{error:?}")).await {
            eprintln!("[sweeps] sweep {sweep} could not be marked failed: {error:?}");
        }
    }
    Ok(())
}

async fn load(ctx: &Ctx, sweep: &str) -> Result<Option<Sweep>, Fail> {
    let Some(row) = ctx
        .db
        .one(
            "jobs.sweep.load",
            r#"select id, "subjectId", "adminId", "windowFrom", "windowTo", "includePosts", "includeReplies", reason,
                 "withStrike", "strikeId", phase, "removedCount", "undoneById", "cursorType", "cursorAt", "cursorId"
               from moderation_sweep where id = $1"#,
            &[&sweep],
        )
        .await?
    else {
        return Ok(None);
    };
    let cursor: (Option<String>, Option<At>, Option<String>) = (row.try_get(13)?, row.try_get(14)?, row.try_get(15)?);
    Ok(Some(Sweep {
        id: row.try_get(0)?,
        subject: row.try_get(1)?,
        admin: row.try_get(2)?,
        from: row.try_get(3)?,
        to: row.try_get(4)?,
        posts: row.try_get(5)?,
        replies: row.try_get(6)?,
        reason: row.try_get(7)?,
        with_strike: row.try_get(8)?,
        strike: row.try_get(9)?,
        phase: row.try_get(10)?,
        removed: row.try_get(11)?,
        undone_by: row.try_get(12)?,
        cursor: match cursor {
            (Some(kind), Some(at), Some(id)) => Some((kind, at, id)),
            _ => None,
        },
    }))
}

struct State {
    deleted_at: Option<At>,
    deleted_by: Option<String>,
}

fn table(kind: &str) -> &'static str {
    if kind == POST { "rmheet" } else { "rmheet_comment" }
}

/// A moderator's removal made at or after `since`: the one a sweep may record and undo.
fn ours(state: &Option<State>, since: At) -> Option<At> {
    let state = state.as_ref()?;
    state.deleted_at.filter(|at| state.deleted_by.as_deref() == Some("moderator") && at.0 >= since.0)
}

impl Run<'_> {
    async fn go(&mut self) -> Result<(), Fail> {
        self.settle_pending().await?;
        if self.row.phase == "undo" {
            return self.undo().await;
        }
        loop {
            let batch = self.next_batch().await?;
            if batch.is_empty() {
                break;
            }
            if !self.remove_batch(&batch).await? {
                return Ok(());
            }
        }
        self.finish_removal().await
    }

    async fn state(&self, kind: &str, item: &str) -> Result<Option<State>, Fail> {
        let sql = format!(r#"select "deletedAt", "deletedBy" from {} where id = $1"#, table(kind));
        let row = self.ctx.db.one("jobs.sweep.state", &sql, &[&item]).await?;
        row.map(|row| Ok(State { deleted_at: row.try_get(0)?, deleted_by: row.try_get(1)? })).transpose()
    }

    async fn confirm(&self, kind: &str, item: &str, at: At) -> Result<(), Fail> {
        self.ctx
            .db
            .all(
                "jobs.sweep.confirm",
                r#"update moderation_sweep_item set "removedAt" = $4, undone = null
                   where "sweepId" = $1 and "entityType" = $2 and "entityId" = $3 and undone = 'pending'"#,
                &[&self.row.id, &kind, &item, &at],
            )
            .await?;
        Ok(())
    }

    async fn drop_pending(&self, kind: &str, item: &str) -> Result<(), Fail> {
        self.ctx
            .db
            .all(
                "jobs.sweep.drop",
                r#"delete from moderation_sweep_item
                   where "sweepId" = $1 and "entityType" = $2 and "entityId" = $3 and undone = 'pending'"#,
                &[&self.row.id, &kind, &item],
            )
            .await?;
        Ok(())
    }

    /// The items a dead runner left `pending`.
    async fn settle_pending(&self) -> Result<(), Fail> {
        let pending = self
            .ctx
            .db
            .all(
                "jobs.sweep.pending",
                r#"select "entityType", "entityId", "removedAt" from moderation_sweep_item
                   where "sweepId" = $1 and undone = 'pending'"#,
                &[&self.row.id],
            )
            .await?;
        for row in &pending {
            let (kind, item, at): (String, String, At) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
            let state = self.state(&kind, &item).await?;
            // A sweep writes no per-item audit row, a moderator's own removal does.
            let theirs = self
                .ctx
                .db
                .one(
                    "jobs.sweep.theirs",
                    r#"select id from admin_audit_log where action = 'content.remove' and "targetType" = $1
                       and "targetId" = $2 and "createdAt" >= $3 limit 1"#,
                    &[&kind, &item, &at],
                )
                .await?;
            match ours(&state, at) {
                Some(deleted) if theirs.is_none() => self.confirm(&kind, &item, deleted).await?,
                _ => self.drop_pending(&kind, &item).await?,
            }
        }
        Ok(())
    }

    async fn next_batch(&self) -> Result<Vec<(&'static str, String, At)>, Fail> {
        let kinds: Vec<&'static str> =
            [(POST, self.row.posts), (COMMENT, self.row.replies)].iter().filter(|k| k.1).map(|k| k.0).collect();
        let cursor = self.row.cursor.as_ref();
        let start = cursor.and_then(|c| kinds.iter().position(|kind| *kind == c.0)).unwrap_or(0);
        for (index, kind) in kinds.iter().enumerate().skip(start) {
            let after = cursor.filter(|_| index == start);
            let (at, last) = (after.map(|c| c.1), after.map(|c| c.2.as_str()));
            let sql = format!(
                r#"select id, "createdAt" from {} where "userId" = $1 and "createdAt" >= $2 and "createdAt" <= $3
                     and "deletedAt" is null
                     and ($4::timestamp is null or "createdAt" > $4 or ("createdAt" = $4 and id > $5))
                   order by "createdAt", id limit $6"#,
                table(kind)
            );
            let rows = self
                .ctx
                .db
                .all("jobs.sweep.batch", &sql, &[&self.row.subject, &self.row.from, &self.row.to, &at, &last, &BATCH])
                .await?;
            if !rows.is_empty() {
                return rows.iter().map(|row| Ok((*kind, row.try_get(0)?, row.try_get(1)?))).collect();
            }
        }
        Ok(Vec::new())
    }

    /// Removes a post or a reply. False when there is nothing to remove it from (`ModerationError`).
    async fn remove(&self, kind: &str, item: &str) -> Result<bool, Fail> {
        let now = self.clock.now();
        let tx = self.ctx.db.begin().await?;
        let sql = format!(
            r#"select "userId", "deletedAt" is not null, "deletedByAdmin" from {} where id = $1 for update"#,
            table(kind)
        );
        let Some(row) = tx.one("jobs.sweep.target", &sql, &[&item]).await? else { return Ok(false) };
        let owner: String = row.try_get(0)?;
        let gone: bool = row.try_get(1)?;
        if gone && row.try_get(2)? {
            return Ok(false);
        }
        if kind == POST {
            let community = tx
                .one(
                    "jobs.sweep.removePost",
                    r#"update rmheet set "deletedAt" = coalesce("deletedAt", $2), "deletedByAdmin" = true,
                         "deletedBy" = 'moderator', "pinnedAt" = null, "updatedAt" = $2
                       where id = $1 returning "communityId""#,
                    &[&item, &now],
                )
                .await?;
            if !gone {
                tx.all(
                    "jobs.sweep.untag",
                    r#"with gone as (delete from post_hashtag where "rmheetId" = $1 returning "hashtagId")
                       update hashtag set "postCount" = "postCount" - 1, "updatedAt" = $2
                       where id in (select "hashtagId" from gone)"#,
                    &[&item, &now],
                )
                .await?;
                tx.all(
                    "jobs.sweep.userCount",
                    r#"update "user" set "postCount" = "postCount" - 1, "updatedAt" = $2
                       where id = $1 and "postCount" > 0"#,
                    &[&owner, &now],
                )
                .await?;
                if let Some(community) = community.map(|row| row.try_get::<_, Option<String>>(0)).transpose()?.flatten()
                {
                    tx.all(
                        "jobs.sweep.communityCount",
                        r#"update community set "postCount" = "postCount" - 1 where id = $1 and "postCount" > 0"#,
                        &[&community],
                    )
                    .await?;
                }
            }
        } else {
            tx.all(
                "jobs.sweep.removeComment",
                r#"update rmheet_comment set "deletedByAdmin" = true, "deletedBy" = 'moderator',
                     "deletedAt" = coalesce("deletedAt", $2), "updatedAt" = $2 where id = $1"#,
                &[&item, &now],
            )
            .await?;
            tx.all(
                "jobs.sweep.unpin",
                r#"update rmheet set "pinnedCommentId" = null, "updatedAt" = $2 where "pinnedCommentId" = $1"#,
                &[&item, &now],
            )
            .await?;
        }
        tx.commit().await?;
        Ok(true)
    }

    /// Removes one batch. False when the lease was lost.
    async fn remove_batch(&mut self, batch: &[(&'static str, String, At)]) -> Result<bool, Fail> {
        let mut removed_posts = Vec::new();
        for (kind, item, _) in batch {
            // Deleted by its author or a moderator since the batch was read: never swept.
            if self.state(kind, item).await?.is_none_or(|state| state.deleted_at.is_some()) {
                continue;
            }
            let before = self.clock.now();
            self.ctx
                .db
                .all(
                    "jobs.sweep.item",
                    r#"insert into moderation_sweep_item ("sweepId", "entityType", "entityId", "removedAt", undone)
                       values ($1, $2, $3, $4, 'pending') on conflict do nothing"#,
                    &[&self.row.id, kind, item, &before],
                )
                .await?;
            if !self.remove(kind, item).await? {
                self.drop_pending(kind, item).await?;
                continue;
            }
            match ours(&self.state(kind, item).await?, before) {
                Some(at) => {
                    self.confirm(kind, item, at).await?;
                    if *kind == POST {
                        removed_posts.push(item.as_str());
                    }
                }
                None => self.drop_pending(kind, item).await?,
            }
        }
        let Some(last) = batch.last() else { return Ok(true) };
        let beat = self.clock.now();
        let kept = self
            .ctx
            .db
            .one(
                "jobs.sweep.beat",
                r#"update moderation_sweep set "heartbeatAt" = $3, "cursorType" = $4, "cursorAt" = $5, "cursorId" = $6,
                     "removedCount" = (select count(*)::int from moderation_sweep_item i
                                       where i."sweepId" = $1 and i.undone is null)
                   where id = $1 and status = 'RUNNING' and phase = 'remove' and "heartbeatAt" = $2 returning id"#,
                &[&self.row.id, &self.lease, &beat, &last.0, &last.2, &last.1],
            )
            .await?;
        if kept.is_none() {
            return Ok(false);
        }
        self.lease = beat;
        self.row.cursor = Some((last.0.to_owned(), last.2, last.1.clone()));
        for post in removed_posts {
            let event = Event {
                kind: "rmhark.deleted",
                rmhark_id: post,
                payload: Gone { id: post, deleted_at: beat, deleted_by_admin: true, content: REMOVED_POST },
                timestamp: beat,
            };
            self.app.bus.publish("feed", &format!("post:{post}"), &event).await;
        }
        Ok(true)
    }

    async fn count(&self, undone: &str) -> Result<i32, Fail> {
        let sql = format!(r#"select count(*)::int from moderation_sweep_item where "sweepId" = $1 and ({undone})"#);
        let row = self.ctx.db.one("jobs.sweep.count", &sql, &[&self.row.id]).await?;
        Ok(row.ok_or_else(|| Fail::broke("no count"))?.try_get(0)?)
    }

    /// DONE and the one audit row together, then the strike and the one notice.
    async fn finish_removal(&self) -> Result<(), Fail> {
        let removed = self.count("undone is null").await?;
        let now = self.clock.now();
        let row = &self.row;
        let tx = self.ctx.db.begin().await?;
        let done = tx
            .one(
                "jobs.sweep.done",
                r#"update moderation_sweep set status = 'DONE', "finishedAt" = $3, "removedCount" = $4
                   where id = $1 and status = 'RUNNING' and phase = 'remove' and "heartbeatAt" = $2 returning id"#,
                &[&row.id, &self.lease, &now, &removed],
            )
            .await?;
        if done.is_none() {
            return Ok(());
        }
        let detail = format!("sweep {}: {removed} removed ({} to {}) — {}", row.id, row.from, row.to, row.reason);
        tx.all("jobs.sweep.audit", AUDIT, &[&id::cuid(), &row.admin, &"sweep.remove", &row.subject, &cut(&detail)])
            .await?;
        tx.commit().await?;
        if removed == 0 {
            return Ok(());
        }
        if row.with_strike {
            let strike = self.issue_strike().await?;
            self.ctx
                .db
                .all(
                    "jobs.sweep.struck",
                    r#"update moderation_sweep set "strikeId" = $2 where id = $1"#,
                    &[&row.id, &strike],
                )
                .await?;
        }
        self.removal_notice(i64::from(removed), row.with_strike).await
    }

    /// `logAdminAction`: it never fails its caller.
    async fn log(&self, admin: &str, action: &str, detail: &str) {
        let args: site_api::db::Args<'_> = &[&id::cuid(), &admin, &action, &self.row.subject, &cut(detail)];
        if let Err(error) = self.ctx.db.all("jobs.sweep.log", AUDIT, args).await {
            eprintln!("[audit] failed to log action: {error:?}");
        }
    }

    async fn active_strikes(&self) -> Result<i64, Fail> {
        let row = self
            .ctx
            .db
            .one(
                "jobs.sweep.strikes",
                r#"select count(*) from user_strike where "userId" = $1 and "appealStatus" <> 'OVERTURNED'
                   and ("expiresAt" is null or "expiresAt" > $2)"#,
                &[&self.row.subject, &self.clock.now()],
            )
            .await?;
        Ok(row.ok_or_else(|| Fail::broke("no count"))?.try_get(0)?)
    }

    /// The strike, and the three-strike ban, which only ever extends.
    async fn issue_strike(&self) -> Result<String, Fail> {
        let row = &self.row;
        let strike = id::cuid();
        self.ctx
            .db
            .all(
                "jobs.sweep.strike",
                r#"insert into user_strike (id, "userId", "adminId", reason, "entityType", "entityId")
                   values ($1, $2, $3, $4, 'moderation-sweep', $5)"#,
                &[&strike, &row.subject, &row.admin, &row.reason, &row.id],
            )
            .await?;
        self.log(&row.admin, "user.strike", &row.reason).await;
        if self.active_strikes().await? >= AUTO_BAN_THRESHOLD {
            let now = self.clock.now();
            let banned = self
                .ctx
                .db
                .one(
                    "jobs.sweep.ban",
                    r#"update "user" set "bannedUntil" = $2, "banReason" = $3, "updatedAt" = $5
                       where id = $1 and ("bannedUntil" is null or "bannedUntil" < $2)
                         and ("banReason" is null or "banReason" <> $4) returning id"#,
                    &[&row.subject, &now.plus(AUTO_BAN_MS), &AUTO_BAN_REASON, &DELETED_ACCOUNT, &now],
                )
                .await?;
            if banned.is_some() {
                let signed_out = self
                    .ctx
                    .db
                    .all("jobs.sweep.signOut", r#"delete from session where "userId" = $1"#, &[&row.subject])
                    .await;
                if let Err(error) = signed_out {
                    eprintln!("[moderation] sessions not deleted: {error:?}");
                }
                self.drop_boards().await;
                self.log(&row.admin, "user.autoban", "3 strikes").await;
            }
        }
        Ok(strike)
    }

    /// `dropLearnerBoardCaches`.
    async fn drop_boards(&self) {
        let now = self.clock.now();
        for at in [now, now.plus(-DAY)] {
            let (year, month, day) = at.date();
            let key = format!("rmhmusic:board:{year:04}-{month:02}-{day:02}");
            if let Some(redis) = &self.app.redis {
                redis.incr_by(&format!("{key}:gen"), 1, std::time::Duration::from_millis(3 * DAY as u64)).await;
            }
            self.app.cache.drop_key(&key).await;
        }
        self.app.cache.drop_key(&format!("rmhmusic:friends:{}", self.row.subject)).await;
    }

    /// `overturnStrike`.
    async fn overturn(&self, strike: &str, admin: &str) -> Result<(), Fail> {
        let note = format!("Sweep {} was undone", self.row.id);
        let now = self.clock.now();
        let voided = self
            .ctx
            .db
            .one(
                "jobs.sweep.overturn",
                r#"update user_strike set "appealStatus" = 'OVERTURNED', "appealNote" = $2, "appealAdminId" = $3,
                     "decidedAt" = $4 where id = $1 and "appealStatus" <> 'OVERTURNED' returning "userId""#,
                &[&strike, &note, &admin, &now],
            )
            .await?;
        if voided.is_none() || self.active_strikes().await? >= AUTO_BAN_THRESHOLD {
            return Ok(());
        }
        let lifted = self
            .ctx
            .db
            .one(
                "jobs.sweep.unban",
                r#"update "user" set "bannedUntil" = null, "banReason" = null, "updatedAt" = $3
                   where id = $1 and "banReason" = $2 and "bannedUntil" > $3 returning id"#,
                &[&self.row.subject, &AUTO_BAN_REASON, &now],
            )
            .await?;
        if lifted.is_some() {
            self.drop_boards().await;
        }
        Ok(())
    }

    /// One notice per run; a second sweep inside an hour folds into the first while it is unread.
    async fn removal_notice(&self, count: i64, struck: bool) -> Result<(), Fail> {
        let row = &self.row;
        let now = self.clock.now();
        let unread = self
            .ctx
            .db
            .one(
                "jobs.sweep.unread",
                r#"select id, preview from notification where "userId" = $1 and type = 'SYSTEM'
                   and "entityType" = 'moderation-sweep' and not read and "createdAt" >= $2
                   order by "createdAt" desc limit 1"#,
                &[&row.subject, &now.plus(-NOTICE_GROUP_MS)],
            )
            .await?;
        if let Some(unread) = unread {
            let (notice, preview): (String, Option<String>) = (unread.try_get(0)?, unread.try_get(1)?);
            let previous = js::parse_int(preview.as_deref().unwrap_or("")).unwrap_or(0.0) as i64;
            let text = removal_text(previous + count, &row.reason, struck);
            self.ctx
                .db
                .all(
                    "jobs.sweep.fold",
                    r#"update notification set "entityId" = $2, preview = $3, "createdAt" = $4 where id = $1"#,
                    &[&notice, &row.id, &js::head(&text, 280), &now],
                )
                .await?;
            return Ok(());
        }
        let text = removal_text(count, &row.reason, struck);
        let group = format!("moderation-sweep:{}", row.subject);
        notify::create(
            self.app,
            &Notice {
                entity: Some(("moderation-sweep", &row.id)),
                link: Some(ACCOUNT_STATUS),
                group_key: Some(&group),
                preview: Preview::Text(&text),
                ..Notice::new(&row.subject, Type::System)
            },
        )
        .await;
        Ok(())
    }

    /// Puts back a post or a reply moderation removed. Nothing happens to one it did not.
    async fn restore(&self, kind: &str, item: &str, removed_at: At) -> Result<bool, Fail> {
        let now = self.clock.now();
        let tx = self.ctx.db.begin().await?;
        // `canUndoItem`, under the lock: only an item still in the state this sweep left it.
        let sql = format!(
            r#"select 1 from {} where id = $1 and "deletedAt" = $2 and "deletedBy" = 'moderator' and "deletedByAdmin"
               for update"#,
            table(kind)
        );
        if tx.one("jobs.sweep.restorable", &sql, &[&item, &removed_at]).await?.is_none() {
            return Ok(false);
        }
        if kind != POST {
            tx.all(
                "jobs.sweep.restoreComment",
                r#"update rmheet_comment set "deletedAt" = null, "deletedByAdmin" = false, "deletedBy" = null,
                     "updatedAt" = $2 where id = $1"#,
                &[&item, &now],
            )
            .await?;
            tx.commit().await?;
            return Ok(true);
        }
        let row = tx
            .one(
                "jobs.sweep.restorePost",
                r#"update rmheet set "deletedAt" = null, "deletedByAdmin" = false, "deletedBy" = null, "updatedAt" = $2
                   where id = $1 returning "userId", "communityId", content, "createdAt""#,
                &[&item, &now],
            )
            .await?
            .ok_or_else(|| Fail::broke("the post is gone"))?;
        let owner: String = row.try_get(0)?;
        let community: Option<String> = row.try_get(1)?;
        let content: String = row.try_get(2)?;
        let created: At = row.try_get(3)?;
        let tags = hashtags(&content);
        if !tags.is_empty() {
            for tag in &tags {
                tx.all(
                    "jobs.sweep.tag",
                    r#"insert into hashtag (id, tag, "updatedAt") values ($1, $2, $3) on conflict (tag) do nothing"#,
                    &[&id::cuid(), tag, &now],
                )
                .await?;
            }
            let found = tx.all("jobs.sweep.tagIds", "select id from hashtag where tag = any($1)", &[&tags]).await?;
            for found in &found {
                let tag: String = found.try_get(0)?;
                // Only a tag newly linked counts.
                let linked = tx
                    .one(
                        "jobs.sweep.link",
                        r#"insert into post_hashtag (id, "hashtagId", "rmheetId", "createdAt") values ($1, $2, $3, $4)
                           on conflict do nothing returning id"#,
                        &[&id::cuid(), &tag, &item, &created],
                    )
                    .await?;
                if linked.is_some() {
                    tx.all(
                        "jobs.sweep.tagCount",
                        r#"update hashtag set "postCount" = "postCount" + 1, "updatedAt" = $2 where id = $1"#,
                        &[&tag, &now],
                    )
                    .await?;
                }
            }
        }
        tx.all(
            "jobs.sweep.userBack",
            r#"update "user" set "postCount" = "postCount" + 1, "updatedAt" = $2 where id = $1"#,
            &[&owner, &now],
        )
        .await?;
        if let Some(community) = community {
            tx.all(
                "jobs.sweep.communityBack",
                r#"update community set "postCount" = "postCount" + 1 where id = $1"#,
                &[&community],
            )
            .await?;
        }
        tx.commit().await?;
        Ok(true)
    }

    async fn undo(&mut self) -> Result<(), Fail> {
        let admin = self.row.undone_by.clone().unwrap_or_else(|| self.row.admin.clone());
        loop {
            let items = self
                .ctx
                .db
                .all(
                    "jobs.sweep.toRestore",
                    r#"select "entityType", "entityId", "removedAt" from moderation_sweep_item
                       where "sweepId" = $1 and undone is null order by "entityType", "entityId" limit $2"#,
                    &[&self.row.id, &BATCH],
                )
                .await?;
            if items.is_empty() {
                break;
            }
            for row in &items {
                let (kind, item, at): (String, String, At) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
                let outcome = if self.restore(&kind, &item, at).await? { "restored" } else { "skipped" };
                self.ctx
                    .db
                    .all(
                        "jobs.sweep.outcome",
                        r#"update moderation_sweep_item set undone = $4
                           where "sweepId" = $1 and "entityType" = $2 and "entityId" = $3 and undone is null"#,
                        &[&self.row.id, &kind, &item, &outcome],
                    )
                    .await?;
            }
            let beat = self.clock.now();
            let restored = self.count("undone = 'restored'").await?;
            let kept = self
                .ctx
                .db
                .one(
                    "jobs.sweep.undoBeat",
                    r#"update moderation_sweep set "heartbeatAt" = $3, "restoredCount" = $4
                       where id = $1 and status = 'RUNNING' and phase = 'undo' and "heartbeatAt" = $2 returning id"#,
                    &[&self.row.id, &self.lease, &beat, &restored],
                )
                .await?;
            if kept.is_none() {
                return Ok(());
            }
            self.lease = beat;
        }
        self.finish_undo(&admin).await
    }

    async fn finish_undo(&self, admin: &str) -> Result<(), Fail> {
        let restored = self.count("undone = 'restored'").await?;
        let now = self.clock.now();
        let row = &self.row;
        let tx = self.ctx.db.begin().await?;
        let done = tx
            .one(
                "jobs.sweep.undone",
                r#"update moderation_sweep set status = 'UNDONE', "undoneAt" = $3, "restoredCount" = $4
                   where id = $1 and status = 'RUNNING' and phase = 'undo' and "heartbeatAt" = $2 returning id"#,
                &[&row.id, &self.lease, &now, &restored],
            )
            .await?;
        if done.is_none() {
            return Ok(());
        }
        let detail = format!("sweep {}: {restored} restored", row.id);
        tx.all("jobs.sweep.audit", AUDIT, &[&id::cuid(), &admin, &"sweep.undo", &row.subject, &cut(&detail)]).await?;
        tx.commit().await?;
        if let Some(strike) = &row.strike {
            self.overturn(strike, admin).await?;
        }
        if restored > 0 {
            let preview = if restored == 1 {
                Preview::key("sweep-restored-one", Vec::new())
            } else {
                Preview::key("sweep-restored", vec![("count", Param::Number(f64::from(restored)))])
            };
            notify::create(
                self.app,
                &Notice {
                    entity: Some(("moderation-sweep-undone", &row.id)),
                    link: Some(ACCOUNT_STATUS),
                    preview,
                    ..Notice::new(&row.subject, Type::System)
                },
            )
            .await;
        }
        Ok(())
    }

    async fn mark_failed(&self, message: &str) -> Result<(), Fail> {
        let row = &self.row;
        // An undo that fails keeps the count of the removal it was undoing.
        let removed =
            if row.phase == "undo" { row.removed } else { self.count("undone is null or undone = 'pending'").await? };
        let tx = self.ctx.db.begin().await?;
        let failed = tx
            .one(
                "jobs.sweep.failed",
                r#"update moderation_sweep set status = 'FAILED', error = $3, "finishedAt" = $4, "removedCount" = $5
                   where id = $1 and status = 'RUNNING' and "heartbeatAt" = $2 returning id"#,
                &[&row.id, &self.lease, &js::head(message, 300), &self.clock.now(), &removed],
            )
            .await?;
        if failed.is_none() {
            return Ok(());
        }
        let admin = if row.phase == "undo" { row.undone_by.as_ref().unwrap_or(&row.admin) } else { &row.admin };
        let detail = format!("sweep {} ({}) stopped: {message}", row.id, row.phase);
        tx.all("jobs.sweep.audit", AUDIT, &[&id::cuid(), admin, &"sweep.failed", &row.subject, &cut(&detail)]).await?;
        tx.commit().await?;
        Ok(())
    }
}

const AUDIT: &str = r#"insert into admin_audit_log (id, "adminId", action, "targetType", "targetId", detail)
    values ($1, $2, $3, 'user', $4, $5)"#;

fn cut(detail: &str) -> &str {
    js::head(detail, 500)
}

fn removal_text(count: i64, reason: &str, strike: bool) -> String {
    let noun = if count == 1 { "post or reply was" } else { "posts and replies were" };
    let note = if strike {
        " A strike was added to your account; you can review or appeal it in Settings → Account status."
    } else {
        ""
    };
    let text = format!("{count} {noun} removed by site moderation. Reason: {reason}.{note}");
    js::head(&text, 1000).to_owned()
}

/// `extractHashtags`: the first ten distinct tags, lowercased, none of them a bare number.
fn hashtags(content: &str) -> Vec<String> {
    let tagged = |c: char| c == '_' || js::is_letter(c) || js::is_number(c);
    let mut out: Vec<String> = Vec::new();
    let mut rest = content;
    while let Some(start) = rest.find('#') {
        rest = &rest[start + 1..];
        let end = rest.char_indices().take(64).take_while(|(_, c)| tagged(*c)).map(|(i, c)| i + c.len_utf8()).last();
        let Some(end) = end else { continue };
        let tag = rest[..end].to_lowercase();
        rest = &rest[end..];
        if tag.bytes().all(|b| b.is_ascii_digit()) || out.contains(&tag) {
            continue;
        }
        out.push(tag);
        if out.len() >= 10 {
            break;
        }
    }
    out
}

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

#[cfg(test)]
mod tests {
    use super::hashtags;

    #[test]
    fn tags_are_read_as_the_site_reads_them() {
        assert_eq!(hashtags("#Rust#rust #2024 # ##Ünï_1 x#a-b"), ["rust", "ünï_1", "a"]);
    }
}
