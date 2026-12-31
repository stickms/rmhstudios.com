//! The sweeps an admin has run (`lib/admin/sweeps.server.ts`). Starting, undoing and previewing one stay Node's: a run
//! is a job on the queue.

use http::Method;
use serde::Serialize;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At};
use crate::limit::READ;
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::GET, "/api/admin/sweeps", list).for_whom(Who::Admin).limit(READ)]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Sweep {
    id: String,
    subject_id: String,
    subject_name: String,
    admin_id: String,
    admin_name: String,
    from: At,
    to: At,
    include_posts: bool,
    include_replies: bool,
    reason: String,
    with_strike: bool,
    status: String,
    phase: String,
    post_count: i32,
    reply_count: i32,
    removed_count: i32,
    restored_count: i32,
    error: Option<String>,
    created_at: At,
    finished_at: Option<At>,
    undone_at: Option<At>,
    can_undo: bool,
}

#[derive(Serialize)]
struct Sweeps {
    sweeps: Vec<Sweep>,
}

async fn list(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let subject = query.last("subject").map(js::trim);
    if subject.is_some_and(|subject| !(1..=40).contains(&js::len(subject))) {
        return Ok(Reply::error(400, "Invalid query"));
    }
    let mut sql = Sql::new(
        r#"select w.id, w."subjectId", coalesce(s.name, s.handle, s.username, ''), w."adminId",
            coalesce(a.name, a.handle, a.username, ''), w."windowFrom", w."windowTo", w."includePosts",
            w."includeReplies", w.reason, w."withStrike", w.status, w.phase, w."postCount", w."replyCount",
            w."removedCount", w."restoredCount", w.error, w."createdAt", w."finishedAt", w."undoneAt", s."banReason"
            from moderation_sweep w join "user" s on s.id = w."subjectId" join "user" a on a.id = w."adminId"
            where w.status <> 'PREVIEW'"#,
    );
    if let Some(subject) = subject {
        let subject = sql.arg(subject.to_owned());
        sql.push(&format!(r#" and w."subjectId" = {subject}"#));
    }
    sql.push(r#" order by w."createdAt" desc, w.id limit 50"#);
    let mut sweeps = Vec::new();
    for row in sql.all(&ctx.db, "moderationSweep.page").await? {
        let subject_id: String = row.try_get(1)?;
        let status: String = row.try_get(11)?;
        let removed_count: i32 = row.try_get(15)?;
        let banned_for: Option<String> = row.try_get(21)?;
        let deleted = banned_for.as_deref() == Some("account_deleted") || subject_id == "deleted-user";
        sweeps.push(Sweep {
            id: row.try_get(0)?,
            can_undo: (status == "DONE" || status == "FAILED" && removed_count > 0) && !deleted,
            subject_id,
            subject_name: row.try_get(2)?,
            admin_id: row.try_get(3)?,
            admin_name: row.try_get(4)?,
            from: row.try_get(5)?,
            to: row.try_get(6)?,
            include_posts: row.try_get(7)?,
            include_replies: row.try_get(8)?,
            reason: row.try_get(9)?,
            with_strike: row.try_get(10)?,
            status,
            phase: row.try_get(12)?,
            post_count: row.try_get(13)?,
            reply_count: row.try_get(14)?,
            removed_count,
            restored_count: row.try_get(16)?,
            error: row.try_get(17)?,
            created_at: row.try_get(18)?,
            finished_at: row.try_get(19)?,
            undone_at: row.try_get(20)?,
        });
    }
    Reply::json(&Sweeps { sweeps })
}
