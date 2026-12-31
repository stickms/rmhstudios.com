//! Liking, reposting and bookmarking a post, following a member, and the button on a push notification
//! (`lib/social/engagement.server.ts`, `lib/social/follow-manager.server.ts`, `lib/push/api/push.action.server.ts`).
//! What an action earns goes to the jobs queue as Node's `enqueueProgression` puts it there.

use std::collections::HashSet;

use http::Method;
use serde::Serialize;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At, Json as Any};
use crate::limit::{Limit, WRITE};
use crate::notify::{self, Notice, Preview, Type};
use crate::progress::{self, Progress};
use crate::reply::{Json, Reply};
use crate::valid::{array, object, one_of, text};
use crate::{visible, webhooks};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/rmharks/$id/like", like).limit(Limit::new("rmhark-like", 30.0, 60_000)),
        endpoint(Method::POST, "/api/rmharks/$id/repost", repost).limit(Limit::new("rmhark-repost", 20.0, 60_000)),
        endpoint(Method::POST, "/api/rmharks/$id/bookmark", bookmark).limit(Limit::new(
            "rmhark-bookmark",
            60.0,
            60_000,
        )),
        endpoint(Method::POST, "/api/profile/$id/follow", follow).limit(Limit::new("follow-toggle", 30.0, 60_000)),
        endpoint(Method::POST, "/api/follows/bulk-unfollow", bulk_unfollow).limit(WRITE),
        endpoint(Method::POST, "/api/follows/undo", undo_unfollow).limit(WRITE),
        endpoint(Method::POST, "/api/push/action", push_action).limit(WRITE),
    ]
}

fn refused(status: u16, code: &str, error: &str) -> Fail {
    Reply::code(status, code, error).into()
}

fn not_found() -> Fail {
    Reply::error(404, "Not found").into()
}

fn post_not_found() -> Fail {
    refused(404, "POST_NOT_FOUND", "Post not found")
}

// ─── What an action earns ──────────────────────────────────────────────────

#[derive(Serialize)]
struct Once<'a> {
    kind: &'static str,
    #[serde(rename = "targetId")]
    target_id: &'a str,
}

#[derive(Serialize)]
struct Hook {
    event: &'static str,
    data: serde_json::Value,
}

/// `ProgressionJob`, as the jobs worker reads it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Job<'a> {
    actor_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    achievement: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    xp: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    xp_once: Option<Once<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    quest_key: Option<&'static str>,
    webhook: Hook,
}

/// `boss.send` with `retryLimit: 2, retryDelay: 10, expireInSeconds: 300`. False when there is no queue.
async fn queued(ctx: &Ctx, job: &Job<'_>) -> Result<bool, Fail> {
    let data = Any::parse(&js::stringify(job)?).ok_or_else(|| Fail::broke("no job"))?;
    let schema = std::env::var("PGBOSS_SCHEMA").ok().filter(|name| !name.is_empty());
    let schema = schema.unwrap_or_else(|| "pgboss".to_owned());
    if !schema.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return Err(Fail::broke("PGBOSS_SCHEMA is no name"));
    }
    let sql = format!(
        "insert into {schema}.job (name, data, retry_limit, retry_delay, retry_backoff, retry_delay_max,
           expire_seconds, policy, dead_letter, heartbeat_seconds, deletion_seconds, keep_until)
         select name, $1, 2, 10, retry_backoff, retry_delay_max, 300, policy, dead_letter, heartbeat_seconds,
           deletion_seconds, now() + retention_seconds * interval '1s'
         from {schema}.queue where name = 'engagement.progression' returning 1"
    );
    Ok(!ctx.db.all("jobs.progression", &sql, &[&data]).await?.is_empty())
}

/// `enqueueProgression`: onto the queue, and here and now (`runProgression`) when that cannot be done.
async fn progression(ctx: &Ctx, job: Job<'_>) {
    match queued(ctx, &job).await {
        Ok(true) => return,
        Ok(false) => {}
        Err(error) => eprintln!("[api] jobs: enqueue failed; running inline: {error:?}"),
    }
    if let Some(achievement) = job.achievement {
        progress::grant_achievement(&ctx.app, job.actor_id, achievement).await;
    }
    if let Some(xp) = job.xp {
        let once = job.xp_once.as_ref().map(|once| (once.kind, once.target_id));
        if progress::claim_social_xp(ctx, job.actor_id, once).await {
            progress::award_xp(&ctx.app, job.actor_id, xp).await;
        }
    }
    if let Some(quest) = job.quest_key {
        progress::progress_quests(ctx, job.actor_id, quest, 1).await;
    }
    webhooks::emit(&ctx.app, job.actor_id, job.webhook.event, &job.webhook.data).await;
}

fn job<'a>(actor: &'a str, event: &'static str, data: serde_json::Value) -> Job<'a> {
    Job { actor_id: actor, achievement: None, xp: None, xp_once: None, quest_key: None, webhook: Hook { event, data } }
}

// ─── Posts ─────────────────────────────────────────────────────────────────

/// `canReadThread`, which is also what `viewerVisiblePostWhere` asks of one post.
async fn readable(ctx: &Ctx, post: &str, viewer: &str) -> Result<bool, Fail> {
    let mut sql = Sql::new("select 1 from rmheet p where p.id = ");
    let id = sql.arg(post.to_owned());
    sql.push(&id);
    visible::posts(ctx, &mut sql, "p", Some(viewer), false).await?;
    Ok(sql.one(&ctx.db, "rmheet.readable").await?.is_some())
}

/// What a notification about a post needs of it.
struct Post {
    author: String,
    root: Option<String>,
    content: Option<String>,
    warning: Option<String>,
    handle: Option<String>,
}

impl Post {
    /// `previewTextFor`: the warning's reason in place of the text.
    fn preview(&self) -> Option<String> {
        match self.warning.as_deref().map(js::trim).filter(|why| !why.is_empty()) {
            Some(why) => Some(format!("Content warning: {why}")),
            None => self.content.clone(),
        }
    }
}

async fn post_of(ctx: &Ctx, id: &str) -> Result<Option<Post>, Fail> {
    let sql = r#"select p."userId", p."threadRootId", p.content, p."contentWarning", u.handle
        from rmheet p join "user" u on u.id = p."userId" where p.id = $1"#;
    let Some(row) = ctx.db.one("rmheet.forNotice", sql, &[&id]).await? else { return Ok(None) };
    Ok(Some(Post {
        author: row.try_get(0)?,
        root: row.try_get(1)?,
        content: row.try_get(2)?,
        warning: row.try_get(3)?,
        handle: row.try_get(4)?,
    }))
}

#[derive(Serialize)]
struct Patch<'a> {
    id: &'a str,
    #[serde(rename = "likeCount", skip_serializing_if = "Option::is_none")]
    like_count: Option<i32>,
    #[serde(rename = "repostCount", skip_serializing_if = "Option::is_none")]
    repost_count: Option<i32>,
}

#[derive(Serialize)]
struct Event<'a> {
    r#type: &'static str,
    #[serde(rename = "rmharkId")]
    post: &'a str,
    payload: Patch<'a>,
    timestamp: At,
}

async fn tell_readers(ctx: &Ctx, r#type: &'static str, id: &str, likes: Option<i32>, reposts: Option<i32>) {
    let payload = Patch { id, like_count: likes, repost_count: reposts };
    let event = Event { r#type, post: id, payload, timestamp: At::now() };
    ctx.bus.publish("feed", &format!("post:{id}"), &event).await;
}

/// The rest of a like, once it is known that there is none yet and the post may be read.
async fn add_like(ctx: &Ctx, me: &str, id: &str, post: &Post) -> Result<(), Fail> {
    let tx = ctx.db.begin().await?;
    let sql = r#"insert into rmheet_like (id, "rmheetId", "userId") values ($1, $2, $3) returning 1"#;
    tx.must("rmheetLike.create", sql, &[&cuid(), &id, &me]).await?;
    let sql =
        r#"update rmheet set "likeCount" = "likeCount" + 1, "updatedAt" = $2 where id = $1 returning "likeCount""#;
    let count: i32 = tx.must("rmheet.liked", sql, &[&id, &At::now()]).await?.try_get(0)?;
    tx.commit().await?;
    tell_readers(ctx, "rmhark.liked", id, Some(count), None).await;

    let preview = post.preview();
    let link = format!("/u/{}/post/{id}", post.handle.as_deref().unwrap_or(&post.author));
    let conversation = format!("post:{}", post.root.as_deref().unwrap_or(id));
    notify::create(
        &ctx.app,
        &Notice {
            actor: Some(me),
            entity: Some(("rmhark", id)),
            preview: preview.as_deref().map_or(Preview::None, Preview::Text),
            link: Some(&link),
            dedupe_unread: true,
            conversation: Some(&conversation),
            ..Notice::new(&post.author, Type::Like)
        },
    )
    .await;

    let mut earned = job(me, "like.created", serde_json::json!({ "postId": id }));
    earned.achievement = Some("social.first_like_given");
    // Liking your own post earns nothing.
    if post.author != me {
        earned.xp = Some(5);
        earned.xp_once = Some(Once { kind: "like", target_id: id });
        earned.quest_key = Some("like_given");
    }
    progression(ctx, earned).await;
    Ok(())
}

async fn like_row(ctx: &Ctx, me: &str, id: &str) -> Result<Option<String>, Fail> {
    let sql = r#"select id from rmheet_like where "rmheetId" = $1 and "userId" = $2"#;
    let row = ctx.db.one("rmheetLike.mine", sql, &[&id, &me]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?)
}

#[derive(Serialize)]
struct Liked {
    success: bool,
    liked: bool,
}

async fn like(ctx: Ctx, (): ()) -> Result<Json<Liked>, Fail> {
    let (me, id) = (&ctx.me()?.id, ctx.param("id"));
    let (post, existing) = tokio::try_join!(post_of(&ctx, id), like_row(&ctx, me, id))?;
    let Some(post) = post else { return Err(post_not_found()) };
    let Some(existing) = existing else {
        // Liking needs a readable post; taking a like back is always allowed.
        if !readable(&ctx, id, me).await? {
            return Err(post_not_found());
        }
        add_like(&ctx, me, id, &post).await?;
        return Ok(Json(Liked { success: true, liked: true }));
    };
    let tx = ctx.db.begin().await?;
    tx.must("rmheetLike.delete", "delete from rmheet_like where id = $1 returning 1", &[&existing]).await?;
    let sql =
        r#"update rmheet set "likeCount" = "likeCount" - 1, "updatedAt" = $2 where id = $1 returning "likeCount""#;
    let count: i32 = tx.must("rmheet.unliked", sql, &[&id, &At::now()]).await?.try_get(0)?;
    tx.commit().await?;
    tell_readers(&ctx, "rmhark.unliked", id, Some(count), None).await;
    notify::remove(&ctx.app, &post.author, me, Type::Like, "rmhark", id).await;
    Ok(Json(Liked { success: true, liked: false }))
}

#[derive(Serialize)]
struct Reposted {
    success: bool,
    reposted: bool,
}

async fn repost(ctx: Ctx, (): ()) -> Result<Json<Reposted>, Fail> {
    let (me, id) = (&ctx.me()?.id, ctx.param("id"));
    let sql = r#"select id from rmheet_repost where "rmheetId" = $1 and "userId" = $2"#;
    let existing = ctx.db.one("rmheetRepost.mine", sql, &[&id, me]).await?;
    let existing: Option<String> = existing.map(|row| row.try_get(0)).transpose()?;
    // Reposting shows the post to others, so it must be readable; taking a repost back is always allowed.
    if existing.is_none() && !readable(&ctx, id, me).await? {
        return Err(not_found());
    }
    let tx = ctx.db.begin().await?;
    let step: i32 = match &existing {
        Some(repost) => {
            tx.must("rmheetRepost.delete", "delete from rmheet_repost where id = $1 returning 1", &[repost]).await?;
            -1
        }
        None => {
            let sql = r#"insert into rmheet_repost (id, "rmheetId", "userId") values ($1, $2, $3) returning 1"#;
            tx.must("rmheetRepost.create", sql, &[&cuid(), &id, me]).await?;
            1
        }
    };
    let sql = r#"update rmheet set "repostCount" = "repostCount" + $3, "updatedAt" = $2 where id = $1
        returning "repostCount""#;
    let count: i32 = tx.must("rmheet.reposted", sql, &[&id, &At::now(), &step]).await?.try_get(0)?;
    tx.commit().await?;
    let reposted = existing.is_none();
    let kind = if reposted { "rmhark.reposted" } else { "rmhark.unreposted" };
    tell_readers(&ctx, kind, id, None, Some(count)).await;
    if let Some(post) = post_of(&ctx, id).await? {
        if reposted {
            let preview = post.preview().map(|text| js::head(&text, 140).to_owned()).filter(|text| !text.is_empty());
            let conversation = format!("post:{}", post.root.as_deref().unwrap_or(id));
            notify::create(
                &ctx.app,
                &Notice {
                    actor: Some(me),
                    entity: Some(("rmhark", id)),
                    preview: preview.as_deref().map_or(Preview::None, Preview::Text),
                    dedupe_unread: true,
                    conversation: Some(&conversation),
                    ..Notice::new(&post.author, Type::Repost)
                },
            )
            .await;
        } else {
            notify::remove(&ctx.app, &post.author, me, Type::Repost, "rmhark", id).await;
        }
    }
    Ok(Json(Reposted { success: true, reposted }))
}

#[derive(Serialize)]
struct Bookmarked {
    success: bool,
    bookmarked: bool,
}

async fn bookmark(ctx: Ctx, (): ()) -> Result<Json<Bookmarked>, Fail> {
    let (me, id) = (&ctx.me()?.id, ctx.param("id"));
    let sql = r#"select id from saved_item where "userId" = $1 and "entityType" = 'rmhark' and "entityId" = $2"#;
    let existing = ctx.db.one("savedItem.bookmark", sql, &[me, &id]).await?;
    if let Some(row) = existing {
        let saved: String = row.try_get(0)?;
        let tx = ctx.db.begin().await?;
        let sql = r#"delete from saved_item where id = $1 and "userId" = $2 returning 1"#;
        if !tx.all("savedItem.unbookmark", sql, &[&saved, me]).await?.is_empty() {
            let sql = r#"insert into sync_tombstone ("userId", kind, "entityId", "deletedAt")
                values ($1, 'bookmark', $2, $3)"#;
            tx.all("syncTombstone.create", sql, &[me, &id, &At::now()]).await?;
        }
        tx.commit().await?;
        return Ok(Json(Bookmarked { success: true, bookmarked: false }));
    }
    // Saving needs a readable post.
    if !readable(&ctx, id, me).await? {
        return Err(post_not_found());
    }
    let sql = r#"insert into saved_item (id, "userId", "entityType", "entityId", "folderId")
        values ($1, $2, 'rmhark', $3, null)"#;
    ctx.db.all("savedItem.create", sql, &[&cuid(), me, &id]).await?;
    let mut earned = job(me, "bookmark.created", serde_json::json!({ "postId": id }));
    earned.achievement = Some("social.first_bookmark");
    earned.quest_key = Some("bookmark");
    progression(&ctx, earned).await;
    Ok(Json(Bookmarked { success: true, bookmarked: true }))
}

// ─── Follows ───────────────────────────────────────────────────────────────

enum Followed {
    Done(bool),
    Self_,
    NoSuchMember,
    Blocked,
}

async fn follows(ctx: &Ctx, follower: &str, following: &str) -> Result<bool, Fail> {
    let sql = r#"select 1 from follow where "followerId" = $1 and "followingId" = $2"#;
    Ok(ctx.db.one("follow.edge", sql, &[&follower, &following]).await?.is_some())
}

async fn blocked_pair(ctx: &Ctx, a: &str, b: &str) -> Result<bool, Fail> {
    let sql = r#"select 1 from user_block where ("blockerId" = $1 and "blockedId" = $2)
        or ("blockerId" = $2 and "blockedId" = $1) limit 1"#;
    Ok(!ctx.db.all("userBlock.pair", sql, &[&a, &b]).await?.is_empty())
}

/// The caches that hold the graph.
async fn forget_graph(ctx: &Ctx, follower: &str, following: &str) {
    ctx.cache.drop_tag(&format!("audience:{following}")).await;
    ctx.cache.drop_key(&format!("following-ids:{follower}")).await;
    ctx.cache.drop_key(&format!("leaderboard:friends:{follower}")).await;
}

/// `applyFollow`. `tell` is false for an undo, which tells nobody.
async fn apply_follow(ctx: &Ctx, follower: &str, following: &str, wanted: bool, tell: bool) -> Result<Followed, Fail> {
    if follower == following {
        return Ok(Followed::Self_);
    }
    if ctx.db.one("user.exists", r#"select 1 from "user" where id = $1"#, &[&following]).await?.is_none() {
        return Ok(Followed::NoSuchMember);
    }
    if follows(ctx, follower, following).await? == wanted {
        return Ok(Followed::Done(wanted));
    }
    // Blocking removes the follows both ways; a follow request must not put the edge back.
    if wanted && blocked_pair(ctx, follower, following).await? {
        return Ok(Followed::Blocked);
    }
    let now = At::now();
    let tx = ctx.db.begin().await?;
    let count: i32 = if wanted {
        let sql = r#"insert into follow (id, "followerId", "followingId") values ($1, $2, $3) returning 1"#;
        tx.must("follow.create", sql, &[&cuid(), &follower, &following]).await?;
        let sql = r#"update "user" set "followerCount" = "followerCount" + 1, "updatedAt" = $2 where id = $1
            returning "followerCount""#;
        let count = tx.must("user.followed", sql, &[&following, &now]).await?.try_get(0)?;
        let sql = r#"update "user" set "followingCount" = "followingCount" + 1, "updatedAt" = $2 where id = $1
            returning 1"#;
        tx.must("user.follows", sql, &[&follower, &now]).await?;
        count
    } else {
        let sql = r#"delete from follow where "followerId" = $1 and "followingId" = $2 returning 1"#;
        tx.must("follow.delete", sql, &[&follower, &following]).await?;
        let sql = r#"update "user" set "followerCount" = "followerCount" - 1, "updatedAt" = $2
            where id = $1 and "followerCount" > 0"#;
        tx.all("user.unfollowed", sql, &[&following, &now]).await?;
        let sql = r#"update "user" set "followingCount" = "followingCount" - 1, "updatedAt" = $2
            where id = $1 and "followingCount" > 0"#;
        tx.all("user.unfollows", sql, &[&follower, &now]).await?;
        0
    };
    let kind = if wanted { "follow" } else { "unfollow" };
    let sql = r#"insert into follow_event ("followerId", "followingId", kind) values ($1, $2, $3)"#;
    tx.all("followEvent.create", sql, &[&follower, &following, &kind]).await?;
    tx.commit().await?;
    forget_graph(ctx, follower, following).await;

    if !wanted {
        notify::remove(&ctx.app, following, follower, Type::Follow, "user", follower).await;
        progression(ctx, job(follower, "follow.deleted", serde_json::json!({ "followingId": following }))).await;
        return Ok(Followed::Done(false));
    }
    if tell {
        let handle = ctx.me()?.handle.clone().unwrap_or_else(|| follower.to_owned());
        let link = format!("/u/{handle}");
        notify::create(
            &ctx.app,
            &Notice {
                actor: Some(follower),
                entity: Some(("user", follower)),
                link: Some(&link),
                dedupe_unread: true,
                ..Notice::new(following, Type::Follow)
            },
        )
        .await;
    }
    for achievement in ["social.first_follower", "social.followers_50", "social.followers_500"] {
        progress::progress_achievement(&ctx.app, following, achievement, Progress::To(count)).await;
    }
    let mut earned = job(follower, "follow.created", serde_json::json!({ "followingId": following }));
    earned.xp = Some(5);
    earned.xp_once = Some(Once { kind: "follow", target_id: following });
    earned.quest_key = Some("follow");
    progression(ctx, earned).await;
    Ok(Followed::Done(true))
}

#[derive(Serialize)]
struct FollowState {
    success: bool,
    following: bool,
}

async fn follow(ctx: Ctx, (): ()) -> Result<Json<FollowState>, Fail> {
    let (me, asked) = (&ctx.me()?.id, ctx.param("id"));
    let by_handle = ctx.db.one("user.byHandle", r#"select id from "user" where handle = $1"#, &[&asked]).await?;
    let target: String = match by_handle {
        Some(row) => row.try_get(0)?,
        None => asked.to_owned(),
    };
    let wanted = *me != target && !follows(&ctx, me, &target).await?;
    match apply_follow(&ctx, me, &target, wanted, true).await? {
        Followed::Done(following) => Ok(Json(FollowState { success: true, following })),
        Followed::Self_ => Err(refused(400, "FOLLOW_SELF", "Cannot follow yourself")),
        Followed::NoSuchMember => Err(refused(404, "MESSAGE_USER_NOT_FOUND", "User not found")),
        Followed::Blocked => Err(refused(403, "FOLLOW_BLOCKED", "You cannot follow this member")),
    }
}

struct Ids(Vec<String>);

impl Input for Ids {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let ids = object(given.body)?.must("followingIds", array(1..=200, text(1..=64)))?;
        Ok(Ids(ids.into_iter().map(str::to_owned).collect()))
    }
}

#[derive(Serialize)]
struct Bulk {
    done: usize,
    skipped: usize,
}

async fn bulk_unfollow(ctx: Ctx, Ids(ids): Ids) -> Result<Json<Bulk>, Fail> {
    let me = &ctx.me()?.id;
    let mut seen = HashSet::new();
    let wanted: Vec<String> =
        ids.iter().map(|id| js::trim(id).to_owned()).filter(|id| !id.is_empty() && seen.insert(id.clone())).collect();
    let sql = r#"select "followingId" from follow where "followerId" = $1 and "followingId" = any($2)"#;
    let current = ctx.db.all("follow.current", sql, &[me, &wanted]).await?;
    let current: HashSet<String> = current.iter().map(|row| row.try_get(0)).collect::<Result<_, _>>()?;
    let mut done = 0;
    for following in wanted.iter().filter(|id| current.contains(*id)) {
        if let Followed::Done(false) = apply_follow(&ctx, me, following, false, false).await? {
            done += 1;
        }
    }
    Ok(Json(Bulk { done, skipped: wanted.len() - done }))
}

struct Undo(String);

impl Input for Undo {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Undo(object(given.body)?.must("followingId", text(1..=64))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Undone {
    following: bool,
}

/// Follows again without a new notification, only soon after having unfollowed.
async fn undo_unfollow(ctx: Ctx, Undo(target): Undo) -> Result<Json<Undone>, Fail> {
    let me = &ctx.me()?.id;
    let nothing = || Fail::from(Reply::error(409, "Nothing to undo"));
    let sql = r#"select 1 from follow_event where "followerId" = $1 and "followingId" = $2 and kind = 'unfollow'
        and "createdAt" >= $3 limit 1"#;
    let since = At::now().plus(-10 * 60 * 1000);
    if ctx.db.all("followEvent.recent", sql, &[me, &target, &since]).await?.is_empty() {
        return Err(nothing());
    }
    if blocked_pair(&ctx, me, &target).await? {
        return Err(nothing());
    }
    match apply_follow(&ctx, me, &target, true, false).await? {
        Followed::Done(true) => Ok(Json(Undone { following: true })),
        _ => Err(nothing()),
    }
}

// ─── Push ──────────────────────────────────────────────────────────────────

struct Action {
    nid: String,
    action: &'static str,
}

impl Input for Action {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = object(given.body)?;
        Ok(Action {
            nid: body.must("nid", text(1..=64))?.to_owned(),
            action: body.must("action", one_of(&["like", "follow-back", "mark-read"]))?,
        })
    }
}

#[derive(Serialize)]
struct Acted {
    ok: bool,
}

/// What a button on a push notification does. The target is read from the member's own notification.
async fn push_action(ctx: Ctx, Action { nid, action }: Action) -> Result<Json<Acted>, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select type::text, "entityType", "entityId", read from notification where id = $1 and "userId" = $2"#;
    let row = ctx.db.one("notification.ofPush", sql, &[&nid, me]).await?.ok_or_else(not_found)?;
    let (kind, entity_type): (String, Option<String>) = (row.try_get(0)?, row.try_get(1)?);
    let (entity, read): (Option<String>, bool) = (row.try_get(2)?, row.try_get(3)?);
    let offered = match action {
        "like" => kind == "MENTION" && entity_type.as_deref() == Some("rmhark"),
        "follow-back" => kind == "FOLLOW" && entity_type.as_deref() == Some("user"),
        _ => true,
    };
    if !offered {
        return Err(Reply::error(400, "Action not available").into());
    }
    let entity = entity.filter(|id| !id.is_empty());
    match (action, entity.as_deref()) {
        ("like", Some(id)) => {
            let (post, existing) = tokio::try_join!(post_of(&ctx, id), like_row(&ctx, me, id))?;
            if let Some(post) = post
                && existing.is_none()
                && readable(&ctx, id, me).await?
            {
                add_like(&ctx, me, id, &post).await?;
            }
        }
        ("follow-back", Some(id)) => {
            apply_follow(&ctx, me, id, true, true).await?;
        }
        _ => {}
    }
    if !read {
        let sql = r#"update notification set read = true where id = $1 and "userId" = $2 and not read returning 1"#;
        let marked = ctx.db.all("notification.read", sql, &[&nid, me]).await?.len();
        if marked > 0 {
            notify::adjust_unread(&ctx.app, me, -(marked as i64)).await;
        }
    }
    Ok(Json(Acted { ok: true }))
}
