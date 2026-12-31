//! Who liked or reposted a post or a reply, liking and reposting a reply, folding one away, and what a post's author is
//! told of how it did (`lib/feed/api/rmharks.$id.*.server.ts`). Liking a post itself tells its author and pays out,
//! which Rust cannot yet.

use std::sync::Arc;

use http::Method;
use serde::Serialize;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{At, DAY};
use crate::limit::{Limit, WRITE};
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::valid::{boolean, object};
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/rmharks/$id/like", post_likes).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/rmharks/$id/repost", post_reposts).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/rmharks/$id/comment/$commentId/like", comment_likes).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/rmharks/$id/comment/$commentId/repost", comment_reposts).for_whom(Who::Anybody),
        endpoint(Method::POST, "/api/rmharks/$id/comment/$commentId/like", like_comment).limit(Limit::new(
            "comment-like",
            30.0,
            60_000,
        )),
        endpoint(Method::POST, "/api/rmharks/$id/comment/$commentId/repost", repost_comment).limit(Limit::new(
            "comment-repost",
            20.0,
            60_000,
        )),
        endpoint(Method::POST, "/api/rmharks/$id/comment/$commentId/hide", hide_comment).limit(WRITE),
        endpoint(Method::GET, "/api/rmharks/$id/insights", insights),
    ]
}

fn not_found() -> Fail {
    Reply::error(404, "Not found").into()
}

/// `canReadThread` of the post `id`, or of the post that the comment `id` belongs to, whatever the address says.
async fn readable(ctx: &Ctx, id: &str, is_comment: bool) -> Result<(), Fail> {
    let viewer = ctx.member().map(|member| member.id.as_str());
    let mut sql = Sql::new("select 1 from rmheet p where p.id = ");
    let id = sql.arg(id.to_owned());
    match is_comment {
        true => sql.push(&format!(r#"(select c."rmheetId" from rmheet_comment c where c.id = {id})"#)),
        false => sql.push(&id),
    };
    visible::posts(ctx, &mut sql, "p", viewer, false).await?;
    sql.one(&ctx.db, "rmheet.readable").await?.map(drop).ok_or_else(not_found)
}

#[derive(Serialize)]
struct Liker {
    #[serde(flatten)]
    person: Arc<Person>,
    #[serde(rename = "likedAt", skip_serializing_if = "Option::is_none")]
    liked_at: Option<At>,
    #[serde(rename = "repostedAt", skip_serializing_if = "Option::is_none")]
    reposted_at: Option<At>,
}

/// The last fifty who did it, newest first.
async fn who(
    ctx: &Ctx,
    name: &'static str,
    table: &str,
    column: &str,
    id: &str,
) -> Result<Vec<(Arc<Person>, At)>, Fail> {
    let sql = format!(
        r#"select "userId", "createdAt" from {table} where "{column}" = $1 order by "createdAt" desc, id limit 50"#
    );
    let rows = ctx.db.all(name, &sql, &[&id]).await?;
    let ids: Vec<String> = rows.iter().map(|row| row.try_get(0)).collect::<Result<_, _>>()?;
    let people = people::fresh(ctx, &ids).await?;
    rows.iter()
        .zip(&ids)
        .map(|(row, id)| {
            let person = people.get(id).cloned().ok_or_else(|| Fail::broke("a like without its member"))?;
            Ok((person, row.try_get(1)?))
        })
        .collect()
}

fn liked(found: Vec<(Arc<Person>, At)>) -> Json<Vec<Liker>> {
    let of = |(person, at)| Liker { person, liked_at: Some(at), reposted_at: None };
    Json(found.into_iter().map(of).collect())
}

fn reposted(found: Vec<(Arc<Person>, At)>) -> Json<Vec<Liker>> {
    let of = |(person, at)| Liker { person, liked_at: None, reposted_at: Some(at) };
    Json(found.into_iter().map(of).collect())
}

async fn post_likes(ctx: Ctx, (): ()) -> Result<Json<Vec<Liker>>, Fail> {
    let id = ctx.param("id");
    readable(&ctx, id, false).await?;
    Ok(liked(who(&ctx, "rmheetLike.who", "rmheet_like", "rmheetId", id).await?))
}

async fn post_reposts(ctx: Ctx, (): ()) -> Result<Json<Vec<Liker>>, Fail> {
    let id = ctx.param("id");
    readable(&ctx, id, false).await?;
    Ok(reposted(who(&ctx, "rmheetRepost.who", "rmheet_repost", "rmheetId", id).await?))
}

async fn comment_likes(ctx: Ctx, (): ()) -> Result<Json<Vec<Liker>>, Fail> {
    let id = ctx.param("commentId");
    readable(&ctx, id, true).await?;
    Ok(liked(who(&ctx, "rmheetCommentLike.who", "rmheet_comment_like", "commentId", id).await?))
}

async fn comment_reposts(ctx: Ctx, (): ()) -> Result<Json<Vec<Liker>>, Fail> {
    let id = ctx.param("commentId");
    readable(&ctx, id, true).await?;
    Ok(reposted(who(&ctx, "rmheetCommentRepost.who", "rmheet_comment_repost", "commentId", id).await?))
}

#[derive(Serialize)]
struct Toggled {
    success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    liked: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reposted: Option<bool>,
}

async fn like_comment(ctx: Ctx, (): ()) -> Result<Json<Toggled>, Fail> {
    let (me, comment) = (&ctx.me()?.id, ctx.param("commentId"));
    let sql = r#"select id from rmheet_comment_like where "commentId" = $1 and "userId" = $2"#;
    let existing = ctx.db.one("rmheetCommentLike.mine", sql, &[&comment, me]).await?;
    let liked = existing.is_none();
    // Taking a like back is always allowed, so that an old one can be removed when the post has become private.
    if liked {
        readable(&ctx, comment, true).await?;
    }
    let tx = ctx.db.begin().await?;
    if liked {
        let sql = r#"insert into rmheet_comment_like (id, "commentId", "userId") values ($1, $2, $3) returning id"#;
        tx.one("rmheetCommentLike.create", sql, &[&cuid(), &comment, me]).await?;
        let sql = r#"update rmheet_comment set "likeCount" = "likeCount" + 1, "updatedAt" = $2 where id = $1
            returning id"#;
        tx.one("rmheetComment.liked", sql, &[&comment, &At::now()]).await?;
    } else if let Some(row) = &existing {
        let like: &str = row.try_get(0)?;
        tx.one("rmheetCommentLike.delete", "delete from rmheet_comment_like where id = $1 returning id", &[&like])
            .await?;
        let sql = r#"update rmheet_comment set "likeCount" = "likeCount" - 1, "updatedAt" = $2
            where id = $1 and "likeCount" > 0 returning id"#;
        tx.one("rmheetComment.unliked", sql, &[&comment, &At::now()]).await?;
    }
    tx.commit().await?;
    Ok(Json(Toggled { success: true, liked: Some(liked), reposted: None }))
}

async fn repost_comment(ctx: Ctx, (): ()) -> Result<Json<Toggled>, Fail> {
    let (me, comment) = (&ctx.me()?.id, ctx.param("commentId"));
    let sql = r#"select id from rmheet_comment_repost where "commentId" = $1 and "userId" = $2"#;
    let existing = ctx.db.one("rmheetCommentRepost.mine", sql, &[&comment, me]).await?;
    let reposted = existing.is_none();
    if let Some(row) = &existing {
        let repost: &str = row.try_get(0)?;
        let sql = "delete from rmheet_comment_repost where id = $1 returning id";
        ctx.db.one("rmheetCommentRepost.delete", sql, &[&repost]).await?;
    } else {
        readable(&ctx, comment, true).await?;
        let sql = r#"insert into rmheet_comment_repost (id, "commentId", "userId") values ($1, $2, $3) returning id"#;
        ctx.db.one("rmheetCommentRepost.create", sql, &[&cuid(), &comment, me]).await?;
    }
    Ok(Json(Toggled { success: true, liked: None, reposted: Some(reposted) }))
}

struct Hide(bool);

impl Input for Hide {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Hide(object(given.body)?.must("hidden", boolean)?))
    }
}

#[derive(Serialize)]
struct Hidden {
    hidden: bool,
}

/// The post's author folds a reply away, or brings it back.
async fn hide_comment(ctx: Ctx, Hide(hidden): Hide) -> Result<Json<Hidden>, Fail> {
    let (me, post, comment) = (&ctx.me()?.id, ctx.param("id"), ctx.param("commentId"));
    let sql = r#"select c."rmheetId", p."userId" from rmheet_comment c join rmheet p on p.id = c."rmheetId"
        where c.id = $1"#;
    let row = ctx.db.one("rmheetComment.hideable", sql, &[&comment]).await?;
    let Some(row) = row.filter(|row| row.try_get::<_, &str>(0).is_ok_and(|of| of == post)) else {
        return Err(Reply::error(404, "Reply not found").into());
    };
    if row.try_get::<_, &str>(1)? != me {
        return Err(Reply::error(403, "Only the post author can hide replies").into());
    }
    let now = At::now();
    let sql = r#"update rmheet_comment set "hiddenAt" = $2, "updatedAt" = $3 where id = $1 returning id"#;
    ctx.db.one("rmheetComment.hide", sql, &[&comment, &Some(now).filter(|_| hidden), &now]).await?;
    // A hidden reply cannot stay pinned to the top.
    if hidden {
        let sql = r#"update rmheet set "pinnedCommentId" = null, "updatedAt" = $3
            where id = $1 and "pinnedCommentId" = $2 returning id"#;
        ctx.db.all("rmheet.unpinHidden", sql, &[&post, &comment, &now]).await?;
    }
    Ok(Json(Hidden { hidden }))
}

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

/// The day of a moment, as `2026-01-31`.
fn day(at: At) -> String {
    let (year, month, date) = at.date();
    format!("{year:04}-{month:02}-{date:02}")
}

async fn insights(ctx: Ctx, (): ()) -> Result<Json<Insights>, Fail> {
    let id = ctx.param("id");
    let sql = r#"select "userId", "createdAt", "viewCount", "likeCount", "commentCount", "repostCount", "unlockPrice"
        from rmheet where id = $1"#;
    let row = ctx.db.one("rmheet.insights", sql, &[&id]).await?.ok_or_else(not_found)?;
    if row.try_get::<_, &str>(0)? != ctx.me()?.id {
        return Err(Reply::error(403, "Forbidden").into());
    }
    let (views, likes, comments, reposts): (i32, i32, i32, i32) =
        (row.try_get(2)?, row.try_get(3)?, row.try_get(4)?, row.try_get(5)?);
    let unlock_price: Option<i32> = row.try_get(6)?;
    let is_paid = unlock_price.is_some_and(|price| price != 0);
    let now = At::now();
    let sql = r#"select (select count(*) from saved_item where "entityType" = 'rmhark' and "entityId" = $1),
        (select count(*) from post_unlock where "rmheetId" = $1),
        (select coalesce(sum("pricePaid"), 0)::bigint from post_unlock where "rmheetId" = $1)"#;
    let counted = ctx.db.one("rmheet.counted", sql, &[&id]).await?.ok_or_else(|| Fail::broke("no counts"))?;
    let sql = r#"select "createdAt" from rmheet_like where "rmheetId" = $1 and "createdAt" >= $2"#;
    let recent = ctx.db.all("rmheetLike.recent", sql, &[&id, &now.plus(-7 * DAY)]).await?;
    let recent: Vec<String> = recent.iter().map(|row| row.try_get(0).map(day)).collect::<Result<_, _>>()?;
    let like_trend = (0..7)
        .rev()
        .map(|back| {
            let date = day(now.plus(-back * DAY));
            let count = recent.iter().filter(|of| **of == date).count();
            Day { date, count }
        })
        .collect();
    let engagements = f64::from(likes) + f64::from(comments) + f64::from(reposts);
    Ok(Json(Insights {
        created_at: row.try_get(1)?,
        views,
        likes,
        comments,
        reposts,
        bookmarks: counted.try_get(0)?,
        engagement_rate: if views > 0 { engagements / f64::from(views) } else { 0.0 },
        is_paid,
        unlock_price,
        unlocks: if is_paid { counted.try_get(1)? } else { 0 },
        coins_earned: if is_paid { counted.try_get(2)? } else { 0 },
        like_trend,
    }))
}
