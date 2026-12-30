//! What is done to a post and its replies that pays nothing and tells nobody: who liked or reposted, the likes, reposts,
//! views, hiding and removing of replies, the pinned reply, removing a post and what its author reads of its numbers
//! (`lib/feed/api/rmharks.$id.*.server.ts`, `conversation-controls.server.ts`, `hidden-replies.server.ts`).
//!
//! A like, a repost, a reply and a bookmark of a post are Node's: they send Web Push or queue experience and quests.

use http::Method;
use serde::Serialize;

use crate::App;
use crate::db::{Arg, Sql, Tx};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, DAY};
use crate::limit::{Limit, WRITE};
use crate::people::{self, Person};
use crate::posts;
use crate::reply::{Json, Reply};
use crate::valid::{boolean, object, text};
use crate::visible;

const COMMENT_LIKE: Limit = Limit::new("comment-like", 30.0, 60_000);
const COMMENT_REPOST: Limit = Limit::new("comment-repost", 20.0, 60_000);
const COMMENT_VIEW: Limit = Limit::new("comment-view", 120.0, 60_000);

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/rmharks/$id/like", likers).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/rmharks/$id/repost", reposters).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/rmharks/$id/comment/$commentId/like", comment_likers).for_whom(Who::Anybody),
        endpoint(Method::POST, "/api/rmharks/$id/comment/$commentId/like", like_comment).limit(COMMENT_LIKE),
        endpoint(Method::GET, "/api/rmharks/$id/comment/$commentId/repost", comment_reposters).for_whom(Who::Anybody),
        endpoint(Method::POST, "/api/rmharks/$id/comment/$commentId/repost", repost_comment).limit(COMMENT_REPOST),
        endpoint(Method::POST, "/api/rmharks/$id/comment/$commentId/view", view_comment)
            .for_whom(Who::Anybody)
            .limit(COMMENT_VIEW),
        endpoint(Method::POST, "/api/rmharks/$id/comment/$commentId/hide", hide_comment).limit(WRITE),
        endpoint(Method::DELETE, "/api/rmharks/$id/comment/$commentId", delete_comment),
        endpoint(Method::PUT, "/api/rmharks/$id/pin-reply", pin_reply).limit(WRITE),
        endpoint(Method::DELETE, "/api/rmharks/$id/pin-reply", unpin_reply).limit(WRITE),
        endpoint(Method::DELETE, "/api/rmharks/$id", delete_post),
        endpoint(Method::GET, "/api/rmharks/$id/insights", insights),
    ]
}

fn not_found() -> Fail {
    Reply::error(404, "Not found").into()
}

/// `canReadPostThread`: the post is there and not removed, its audience and community let the viewer in, and neither of
/// the two has blocked the other.
async fn may_read(app: &App, viewer: Option<&str>, post: &str) -> Result<bool, Fail> {
    let mut sql = Sql::new("select 1 from rmheet p where p.id = ");
    let post = sql.arg(post.to_owned());
    sql.push(&post);
    visible::posts(app, &mut sql, "p", viewer, false).await?;
    Ok(sql.one(&app.db, "rmheet.mayRead").await?.is_some())
}

/// `canReadCommentThread`: the same of the post that a reply is under, whatever post the address names.
async fn may_read_under(app: &App, viewer: Option<&str>, comment: &str) -> Result<bool, Fail> {
    let mut sql = Sql::new(r#"select 1 from rmheet_comment c join rmheet p on p.id = c."rmheetId" where c.id = "#);
    let comment = sql.arg(comment.to_owned());
    sql.push(&comment);
    visible::posts(app, &mut sql, "p", viewer, false).await?;
    Ok(sql.one(&app.db, "rmheetComment.mayRead").await?.is_some())
}

/* ── Who liked and reposted ─────────────────────────────────────────────── */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Member {
    #[serde(flatten)]
    person: Person,
    #[serde(skip_serializing_if = "Option::is_none")]
    liked_at: Option<At>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reposted_at: Option<At>,
}

/// The last fifty rows of `table` for what `column` names, with their members.
async fn who(ctx: &Ctx, table: &str, column: &str, of: &str, liked: bool) -> Result<Json<Vec<Member>>, Fail> {
    let sql = format!(
        r#"select {}, l."createdAt" from {table} l join {} on u.id = l."userId"
            where l."{column}" = $1 order by l."createdAt" desc, l.id limit 50"#,
        people::COLUMNS,
        people::FROM
    );
    let rows = ctx.db.all("rmheet.who", &sql, &[&of]).await?;
    let all = rows.iter().map(|row| {
        let at: At = row.try_get(people::WIDTH)?;
        Ok(Member {
            person: Person::read(ctx, row, 0)?,
            liked_at: liked.then_some(at),
            reposted_at: (!liked).then_some(at),
        })
    });
    Ok(Json(all.collect::<Result<_, Fail>>()?))
}

async fn of_post(ctx: Ctx, table: &str, liked: bool) -> Result<Json<Vec<Member>>, Fail> {
    let (viewer, id) = (ctx.member().map(|user| user.id.as_str()), ctx.param("id"));
    if !may_read(&ctx, viewer, id).await? {
        return Err(not_found());
    }
    who(&ctx, table, "rmheetId", id, liked).await
}

async fn of_comment(ctx: Ctx, table: &str, liked: bool) -> Result<Json<Vec<Member>>, Fail> {
    let (viewer, id) = (ctx.member().map(|user| user.id.as_str()), ctx.param("commentId"));
    if !may_read_under(&ctx, viewer, id).await? {
        return Err(not_found());
    }
    who(&ctx, table, "commentId", id, liked).await
}

async fn likers(ctx: Ctx, (): ()) -> Result<Json<Vec<Member>>, Fail> {
    of_post(ctx, "rmheet_like", true).await
}

async fn reposters(ctx: Ctx, (): ()) -> Result<Json<Vec<Member>>, Fail> {
    of_post(ctx, "rmheet_repost", false).await
}

async fn comment_likers(ctx: Ctx, (): ()) -> Result<Json<Vec<Member>>, Fail> {
    of_comment(ctx, "rmheet_comment_like", true).await
}

async fn comment_reposters(ctx: Ctx, (): ()) -> Result<Json<Vec<Member>>, Fail> {
    of_comment(ctx, "rmheet_comment_repost", false).await
}

/* ── A reply's likes, reposts and views ─────────────────────────────────── */

#[derive(Serialize)]
struct Liked {
    success: bool,
    liked: bool,
}

#[derive(Serialize)]
struct Reposted {
    success: bool,
    reposted: bool,
}

#[derive(Serialize)]
struct Done {
    success: bool,
}

/// The row of `table` that this member has for this reply.
async fn own_row(ctx: &Ctx, table: &str, comment: &str, me: &str) -> Result<Option<String>, Fail> {
    let sql = format!(r#"select id from {table} where "commentId" = $1 and "userId" = $2"#);
    let args: [&dyn Arg; 2] = [&comment, &me];
    ctx.db.one("rmheetComment.own", &sql, &args).await?.map(|row| Ok(row.try_get(0)?)).transpose()
}

/// Deleting a row that is gone already fails in Node, and so here.
async fn remove(tx: &Tx, table: &str, row: &str) -> Result<(), Fail> {
    let sql = format!("delete from {table} where id = $1 returning id");
    let gone = tx.all("rmheetComment.undo", &sql, &[&row]).await?;
    if gone.is_empty() { Err(Fail::broke("the row to delete is gone")) } else { Ok(()) }
}

async fn like_comment(ctx: Ctx, (): ()) -> Result<Json<Liked>, Fail> {
    let me = ctx.me()?.id.clone();
    let comment = ctx.param("commentId").to_owned();
    if let Some(row) = own_row(&ctx, "rmheet_comment_like", &comment, &me).await? {
        // Taking one's own like back is always allowed.
        let tx = ctx.db.begin().await?;
        remove(&tx, "rmheet_comment_like", &row).await?;
        let less = r#"update rmheet_comment set "likeCount" = "likeCount" - 1, "updatedAt" = $2
            where id = $1 and "likeCount" > 0"#;
        let args: [&dyn Arg; 2] = [&comment, &At::now()];
        tx.all("rmheetComment.unlike", less, &args).await?;
        tx.commit().await?;
        return Ok(Json(Liked { success: true, liked: false }));
    }
    if !may_read_under(&ctx, Some(&me), &comment).await? {
        return Err(not_found());
    }
    let tx = ctx.db.begin().await?;
    let sql = r#"insert into rmheet_comment_like (id, "commentId", "userId") values ($1, $2, $3)"#;
    let row = id::cuid();
    let args: [&dyn Arg; 3] = [&row, &comment, &me];
    tx.all("rmheetCommentLike.create", sql, &args).await?;
    let more =
        r#"update rmheet_comment set "likeCount" = "likeCount" + 1, "updatedAt" = $2 where id = $1 returning id"#;
    let args: [&dyn Arg; 2] = [&comment, &At::now()];
    tx.all("rmheetComment.like", more, &args).await?;
    tx.commit().await?;
    Ok(Json(Liked { success: true, liked: true }))
}

async fn repost_comment(ctx: Ctx, (): ()) -> Result<Json<Reposted>, Fail> {
    let me = ctx.me()?.id.clone();
    let comment = ctx.param("commentId").to_owned();
    if let Some(row) = own_row(&ctx, "rmheet_comment_repost", &comment, &me).await? {
        let sql = "delete from rmheet_comment_repost where id = $1 returning id";
        if ctx.db.all("rmheetCommentRepost.delete", sql, &[&row]).await?.is_empty() {
            return Err(Fail::broke("the row to delete is gone"));
        }
        return Ok(Json(Reposted { success: true, reposted: false }));
    }
    if !may_read_under(&ctx, Some(&me), &comment).await? {
        return Err(not_found());
    }
    let sql = r#"insert into rmheet_comment_repost (id, "commentId", "userId") values ($1, $2, $3)"#;
    let row = id::cuid();
    let args: [&dyn Arg; 3] = [&row, &comment, &me];
    ctx.db.all("rmheetCommentRepost.create", sql, &args).await?;
    Ok(Json(Reposted { success: true, reposted: true }))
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

/* ── Hiding, removing and pinning a reply ───────────────────────────────── */

struct Hidden {
    hidden: bool,
}

impl Input for Hidden {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Hidden { hidden: object(given.body)?.must("hidden", boolean)? })
    }
}

#[derive(Serialize)]
struct NowHidden {
    hidden: bool,
}

/// `clearPinnedReplyIf`.
async fn unpin_if(app: &App, post: &str, comment: &str) -> Result<(), Fail> {
    let sql =
        r#"update rmheet set "pinnedCommentId" = null, "updatedAt" = $3 where id = $1 and "pinnedCommentId" = $2"#;
    let args: [&dyn Arg; 3] = [&post, &comment, &At::now()];
    app.db.all("rmheet.unpinReply", sql, &args).await?;
    Ok(())
}

/// Only the author of the post that the reply is under.
async fn hide_comment(ctx: Ctx, asked: Hidden) -> Result<Json<NowHidden>, Fail> {
    let me = &ctx.me()?.id;
    let (post, comment) = (ctx.param("id"), ctx.param("commentId"));
    let sql = r#"select c."rmheetId", p."userId" from rmheet_comment c join rmheet p on p.id = c."rmheetId"
        where c.id = $1"#;
    let row = ctx.db.one("rmheetComment.ofPost", sql, &[&comment]).await?;
    let found = row.map(|row| Ok::<_, Fail>((row.try_get::<_, String>(0)?, row.try_get::<_, String>(1)?)));
    let Some((_, author)) = found.transpose()?.filter(|(under, _)| under == post) else {
        return Err(Reply::error(404, "Reply not found").into());
    };
    if author != *me {
        return Err(Reply::error(403, "Only the post author can hide replies").into());
    }
    let sql = r#"update rmheet_comment set "hiddenAt" = $2, "updatedAt" = $3 where id = $1 returning id"#;
    let now = At::now();
    let args: [&dyn Arg; 3] = [&comment, &asked.hidden.then_some(now), &now];
    if ctx.db.all("rmheetComment.hide", sql, &args).await?.is_empty() {
        return Err(Fail::broke("the reply is gone"));
    }
    if asked.hidden {
        unpin_if(&ctx, post, comment).await?;
    }
    Ok(Json(NowHidden { hidden: asked.hidden }))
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

struct Pin {
    comment: String,
}

impl Input for Pin {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Pin { comment: object(given.body)?.must("commentId", text(1..=64))?.to_owned() })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Pinned {
    pinned_reply_id: Option<String>,
}

/// The post, which only its author pins and unpins on.
async fn own_post(ctx: &Ctx, refusal: &str) -> Result<(), Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select "userId", "deletedAt" from rmheet where id = $1"#;
    let row = ctx.db.one("rmheet.owner", sql, &[&ctx.param("id")]).await?;
    let found = row.map(|row| Ok::<_, Fail>((row.try_get::<_, String>(0)?, row.try_get::<_, Option<At>>(1)?)));
    let Some((author, None)) = found.transpose()? else { return Err(Reply::error(404, "Post not found").into()) };
    if author != *me {
        return Err(Reply::error(403, refusal).into());
    }
    Ok(())
}

async fn set_pinned(ctx: &Ctx, comment: Option<String>) -> Result<Json<Pinned>, Fail> {
    let sql = r#"update rmheet set "pinnedCommentId" = $2, "updatedAt" = $3 where id = $1 returning id"#;
    let (post, now) = (ctx.param("id"), At::now());
    let args: [&dyn Arg; 3] = [&post, &comment, &now];
    if ctx.db.all("rmheet.pinReply", sql, &args).await?.is_empty() {
        return Err(Fail::broke("the post is gone"));
    }
    Ok(Json(Pinned { pinned_reply_id: comment }))
}

async fn pin_reply(ctx: Ctx, asked: Pin) -> Result<Json<Pinned>, Fail> {
    own_post(&ctx, "Only the post author can pin a reply").await?;
    let sql = r#"select "rmheetId", "parentId", "hiddenAt" is not null or "deletedAt" is not null
        from rmheet_comment where id = $1"#;
    let row = ctx.db.one("rmheetComment.toPin", sql, &[&asked.comment]).await?;
    let found = row.map(|row| {
        Ok::<_, Fail>((row.try_get::<_, String>(0)?, row.try_get::<_, Option<String>>(1)?, row.try_get::<_, bool>(2)?))
    });
    let Some((_, parent, gone)) = found.transpose()?.filter(|(post, ..)| post == ctx.param("id")) else {
        return Err(Reply::error(404, "Reply not found").into());
    };
    if gone {
        return Err(Reply::error(409, "A hidden or deleted reply cannot be pinned").into());
    }
    if parent.is_some_and(|parent| !parent.is_empty()) {
        return Err(Reply::error(422, "Only a direct reply to the post can be pinned").into());
    }
    set_pinned(&ctx, Some(asked.comment)).await
}

async fn unpin_reply(ctx: Ctx, (): ()) -> Result<Json<Pinned>, Fail> {
    own_post(&ctx, "Only the post author can unpin a reply").await?;
    set_pinned(&ctx, None).await
}

/* ── Removing a post ────────────────────────────────────────────────────── */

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

/* ── A post's numbers, for its author ───────────────────────────────────── */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Insights {
    created_at: At,
    views: i32,
    likes: i32,
    comments: i32,
    reposts: i32,
    bookmarks: i64,
    engagement_rate: f64,
    is_paid: bool,
    unlock_price: Option<i32>,
    unlocks: i64,
    coins_earned: i64,
    like_trend: Vec<Day>,
}

#[derive(Serialize)]
struct Day {
    date: String,
    count: usize,
}

fn day(at: At) -> String {
    let (year, month, day) = at.date();
    format!("{year:04}-{month:02}-{day:02}")
}

async fn insights(ctx: Ctx, (): ()) -> Result<Json<Insights>, Fail> {
    let me = &ctx.me()?.id;
    let post = ctx.param("id");
    let sql = r#"select "userId", "createdAt", "viewCount", "likeCount", "commentCount", "repostCount", "unlockPrice"
        from rmheet where id = $1"#;
    let Some(row) = ctx.db.one("rmheet.insights", sql, &[&post]).await? else { return Err(not_found()) };
    if row.try_get::<_, String>(0)? != *me {
        return Err(Reply::error(403, "Forbidden").into());
    }
    let unlock_price: Option<i32> = row.try_get(6)?;
    let paid = unlock_price.is_some_and(|price| price != 0);
    let now = At::now();
    let since = now.plus(-7 * DAY);
    let saved = r#"select count(*) from saved_item where "entityType" = 'rmhark' and "entityId" = $1"#;
    let unlocked = r#"select count(*), coalesce(sum("pricePaid"), 0)::bigint from post_unlock where "rmheetId" = $1"#;
    let recent = r#"select "createdAt" from rmheet_like where "rmheetId" = $1 and "createdAt" >= $2"#;
    let (one, two): ([&dyn Arg; 1], [&dyn Arg; 2]) = ([&post], [&post, &since]);
    let (saved, unlocked, recent) = tokio::try_join!(
        ctx.db.one("savedItem.ofPost", saved, &one),
        async {
            match paid {
                true => ctx.db.one("postUnlock.total", unlocked, &one).await,
                false => Ok(None),
            }
        },
        ctx.db.all("rmheetLike.recent", recent, &two),
    )?;
    let days = recent.iter().map(|row| Ok(day(row.try_get(0)?))).collect::<Result<Vec<String>, Fail>>()?;
    let like_trend = (0..7).rev().map(|back| {
        let date = day(now.plus(-back * DAY));
        let count = days.iter().filter(|day| **day == date).count();
        Day { date, count }
    });
    let [views, likes, comments, reposts] = [2, 3, 4, 5].map(|at| row.try_get::<_, i32>(at));
    let (views, likes, comments, reposts) = (views?, likes?, comments?, reposts?);
    let engaged = f64::from(likes) + f64::from(comments) + f64::from(reposts);
    let (unlocks, coins_earned) = match &unlocked {
        Some(row) => (row.try_get(0)?, row.try_get(1)?),
        None => (0, 0),
    };
    Ok(Json(Insights {
        created_at: row.try_get(1)?,
        views,
        likes,
        comments,
        reposts,
        bookmarks: saved.map(|row| row.try_get(0)).transpose()?.unwrap_or(0),
        engagement_rate: if views > 0 { engaged / f64::from(views) } else { 0.0 },
        is_paid: paid,
        unlock_price,
        unlocks,
        coins_earned,
        like_trend: like_trend.collect(),
    }))
}
