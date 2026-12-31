//! Counting a reply's view, and removing a reply or a post (`lib/feed/api/rmharks.$id.*.server.ts`).

use http::Method;
use serde::Serialize;

use crate::App;
use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At};
use crate::limit::Limit;
use crate::posts;
use crate::reply::{Json, Reply};
use crate::visible;

const COMMENT_VIEW: Limit = Limit::new("comment-view", 120.0, 60_000);

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/rmharks/$id/comment/$commentId/view", view_comment)
            .for_whom(Who::Anybody)
            .limit(COMMENT_VIEW),
        endpoint(Method::DELETE, "/api/rmharks/$id/comment/$commentId", delete_comment),
        endpoint(Method::DELETE, "/api/rmharks/$id", delete_post),
    ]
}

fn not_found() -> Fail {
    Reply::error(404, "Not found").into()
}

/// `canReadCommentThread`: the same of the post that a reply is under, whatever post the address names.
async fn may_read_under(app: &App, viewer: Option<&str>, comment: &str) -> Result<bool, Fail> {
    let mut sql = Sql::new(r#"select 1 from rmheet_comment c join rmheet p on p.id = c."rmheetId" where c.id = "#);
    let comment = sql.arg(comment.to_owned());
    sql.push(&comment);
    visible::posts(app, &mut sql, "p", viewer, false).await?;
    Ok(sql.one(&app.db, "rmheetComment.mayRead").await?.is_some())
}

#[derive(Serialize)]
struct Done {
    success: bool,
}

/// `hashIp`: keyed by `IP_HASH_SECRET`, else by a key derived from `BETTER_AUTH_SECRET`, as Node's, so that one address
/// is one view whichever server counted it.
fn hash_ip(ip: &str) -> Result<String, Fail> {
    use hmac::{Hmac, KeyInit, Mac};
    use sha2::{Digest, Sha256};

    let mac = |key: &[u8], text: &[u8]| -> Result<Vec<u8>, Fail> {
        let mut mac = Hmac::<Sha256>::new_from_slice(key).map_err(Fail::broke)?;
        mac.update(text);
        Ok(mac.finalize().into_bytes().to_vec())
    };
    let set = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let digest = match set("IP_HASH_SECRET").or_else(|| set("BETTER_AUTH_SECRET")) {
        Some(source) => mac(&mac(source.as_bytes(), b"rmh-ip-hash-v1")?, ip.as_bytes())?,
        None => Sha256::digest(ip.as_bytes()).to_vec(),
    };
    Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

async fn view_comment(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let comment = ctx.param("commentId");
    let ip = hash_ip(&ctx.ip())?;
    if !may_read_under(&ctx, viewer, comment).await? {
        return Err(not_found());
    }
    // A reply that has gone meanwhile finds no row to select, where Node swallows the broken key.
    let sql = r#"insert into rmheet_comment_view (id, "commentId", "userId", "ipHash")
        select $1, c.id, $3, $4 from rmheet_comment c where c.id = $2 on conflict do nothing"#;
    let row = id::cuid();
    let (viewer, hash) = (viewer.map(str::to_owned), js::head(&ip, 16).to_owned());
    let args: [&dyn Arg; 4] = [&row, &comment, &viewer, &hash];
    ctx.db.all("rmheetCommentView.create", sql, &args).await?;
    Ok(Json(Done { success: true }))
}

/// `clearPinnedReplyIf`.
async fn unpin_if(app: &App, post: &str, comment: &str) -> Result<(), Fail> {
    let sql =
        r#"update rmheet set "pinnedCommentId" = null, "updatedAt" = $3 where id = $1 and "pinnedCommentId" = $2"#;
    let args: [&dyn Arg; 3] = [&post, &comment, &At::now()];
    app.db.all("rmheet.unpinReply", sql, &args).await?;
    Ok(())
}

/// `logAdminAction`: what an admin did to another's words. It never fails the request.
async fn audit(app: &App, admin: &str, action: &str, kind: &str, target: &str, detail: &str) {
    let sql = r#"insert into admin_audit_log (id, "adminId", action, "targetType", "targetId", detail)
        values ($1, $2, $3, $4, $5, $6)"#;
    let (row, detail) = (id::cuid(), js::head(detail, 500).to_owned());
    let args: [&dyn Arg; 6] = [&row, &admin, &action, &kind, &target, &detail];
    if let Err(error) = app.db.all("adminAuditLog.create", sql, &args).await {
        eprintln!("[audit] failed to log action: {error:?}");
    }
}

/// Its author, or an admin, which is moderation and is written down.
async fn delete_comment(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let me = ctx.me()?.id.clone();
    let comment = ctx.param("commentId");
    let sql = r#"select "userId", "rmheetId" from rmheet_comment where id = $1"#;
    let Some(row) = ctx.db.one("rmheetComment.byId", sql, &[&comment]).await? else { return Err(not_found()) };
    let (author, post): (String, String) = (row.try_get(0)?, row.try_get(1)?);
    let is_admin = ctx.is_admin();
    if author != me && !is_admin {
        return Err(Reply::error(403, "Forbidden").into());
    }
    let by_admin = is_admin && author != me;
    let sql = if by_admin {
        r#"update rmheet_comment set "deletedAt" = $2, "deletedByAdmin" = $3, "deletedBy" = 'moderator', "updatedAt" = $2
            where id = $1 returning id"#
    } else {
        r#"update rmheet_comment set "deletedAt" = $2, "deletedByAdmin" = $3, "updatedAt" = $2 where id = $1
            returning id"#
    };
    let now = At::now();
    let args: [&dyn Arg; 3] = [&comment, &now, &by_admin];
    if ctx.db.all("rmheetComment.delete", sql, &args).await?.is_empty() {
        return Err(Fail::broke("the reply is gone"));
    }
    unpin_if(&ctx, &post, comment).await?;
    if by_admin {
        let detail = format!("author:{author}");
        audit(&ctx, &me, "rmhark.comment.delete", "RMHarkComment", comment, &detail).await;
    }
    Ok(Json(Done { success: true }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Removed<'a> {
    id: &'a str,
    deleted_at: At,
    deleted_by_admin: bool,
    content: &'a str,
}

/// What `feedEventBus` sends to whoever has the post open.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Event<'a> {
    r#type: &'a str,
    rmhark_id: &'a str,
    payload: Removed<'a>,
    timestamp: At,
}

/// Its author, or an admin. Only the first removal takes it out of the counts and the hashtags.
async fn delete_post(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let me = ctx.me()?.id.clone();
    let post = ctx.param("id");
    let sql = r#"select "userId", "deletedAt", "communityId" from rmheet where id = $1"#;
    let Some(row) = ctx.db.one("rmheet.toDelete", sql, &[&post]).await? else { return Err(not_found()) };
    let (author, was, community): (String, Option<At>, Option<String>) =
        (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
    let is_admin = ctx.is_admin();
    if author != me && !is_admin {
        return Err(Reply::error(403, "Forbidden").into());
    }
    let by_admin = is_admin && author != me;
    let now = At::now();
    let tx = ctx.db.begin().await?;
    // Looked at again under a lock: of two deletions at once only one takes the post out of the counts.
    let sql = r#"select "deletedAt" from rmheet where id = $1 for update"#;
    let was: Option<At> = tx.one("rmheet.lock", sql, &[&post]).await?.map_or(Ok(was), |row| row.try_get(0))?;
    let sql = if by_admin {
        r#"update rmheet set "deletedAt" = $2, "deletedByAdmin" = $3, "pinnedAt" = null, "deletedBy" = 'moderator',
            "updatedAt" = $2 where id = $1 returning id"#
    } else {
        r#"update rmheet set "deletedAt" = $2, "deletedByAdmin" = $3, "pinnedAt" = null, "updatedAt" = $2 where id = $1
            returning id"#
    };
    let args: [&dyn Arg; 3] = [&post, &now, &by_admin];
    if tx.all("rmheet.delete", sql, &args).await?.is_empty() {
        return Err(Fail::broke("the post is gone"));
    }
    if was.is_none() {
        let sql = r#"delete from post_hashtag where "rmheetId" = $1 returning "hashtagId""#;
        let links = tx.all("postHashtag.unlink", sql, &[&post]).await?;
        let tags = links.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<String>, Fail>>()?;
        if !tags.is_empty() {
            let sql = r#"update hashtag set "postCount" = "postCount" - 1, "updatedAt" = $2 where id = any($1)"#;
            let args: [&dyn Arg; 2] = [&tags, &now];
            tx.all("hashtag.uncount", sql, &args).await?;
        }
        let sql = r#"update "user" set "postCount" = "postCount" - 1, "updatedAt" = $2
            where id = $1 and "postCount" > 0"#;
        let args: [&dyn Arg; 2] = [&author, &now];
        tx.all("user.uncountPost", sql, &args).await?;
        if let Some(community) = &community {
            let sql = r#"update community set "postCount" = "postCount" - 1 where id = $1 and "postCount" > 0"#;
            tx.all("community.uncountPost", sql, &[community]).await?;
        }
    }
    tx.commit().await?;
    if by_admin {
        audit(&ctx, &me, "rmhark.delete", "RMHark", post, &format!("author:{author}")).await;
    }
    if let Some(redis) = &ctx.redis {
        let content = if by_admin { posts::REMOVED } else { posts::DELETED };
        let event = Event {
            r#type: "rmhark.deleted",
            rmhark_id: post,
            payload: Removed { id: post, deleted_at: now, deleted_by_admin: by_admin, content },
            timestamp: now,
        };
        redis.publish(&format!("rt:feed:post:{post}"), &js::stringify(&event)?).await;
    }
    Ok(Json(Done { success: true }))
}
