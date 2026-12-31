//! The discussion under a sitewide announcement (`lib/blog/blog-comments.server.ts`). Writing a comment is Node's,
//! which has a model look at it.

use std::collections::HashMap;
use std::sync::Arc;

use http::{Method, header};
use serde::Serialize;

use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Who, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::limit::{READ, WRITE};
use crate::people::{self, Person};
use crate::reply::Reply;
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/blog/$slug/comments", comments).for_whom(Who::Anybody).limit(READ).not_micro(),
        endpoint(Method::DELETE, "/api/blog/comments/$id", remove).limit(WRITE),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Comment {
    id: String,
    content: String,
    created_at: At,
    user: Arc<Person>,
    can_delete: bool,
}

#[derive(Serialize)]
struct Comments {
    comments: Vec<Comment>,
    total: i64,
}

/// The comments of a post that a viewer may see: not deleted, by nobody they have hidden and nobody who is banned.
const SEEN: &str = r#"from blog_comment c join "user" u on u.id = c."userId"
    where c."postId" = $1 and c."deletedAt" is null and not (c."userId" = any($2))
        and (u."bannedUntil" is null or u."bannedUntil" <= $3)"#;

async fn comments(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    // Only a published announcement has a discussion.
    let sql = r#"select id from blog_post where slug = $1 and announcement and status::text = 'published'
        and "publishedAt" <= $2 and not "newsroomOnly" limit 1"#;
    let Some(row) = ctx.db.one("blogPost.announcement", sql, &[&ctx.param("slug"), &At::now()]).await? else {
        return Ok(Reply::error(404, "Not found"));
    };
    let post: String = row.try_get(0)?;
    let viewer = ctx.member().map(|user| user.id.as_str());
    let hidden = visible::hidden(&ctx, viewer).await;
    let now = At::now();
    let page =
        format!(r#"select c.id, c.content, c."createdAt", c."userId" {SEEN} order by c."createdAt", c.id limit 200"#);
    let count = format!("select count(*) {SEEN}");
    let args: [&dyn Arg; 3] = [&post, &hidden, &now];
    let (rows, total) = tokio::try_join!(
        ctx.db.all("blogComment.page", &page, &args),
        ctx.db.one("blogComment.count", &count, &args),
    )?;
    let writers = rows.iter().map(|row| Ok(row.try_get(3)?)).collect::<Result<Vec<String>, Fail>>()?;
    let people: HashMap<_, _> = people::fresh(&ctx, &writers).await?;
    let comments = rows
        .iter()
        .zip(&writers)
        .map(|(row, writer)| {
            Ok(Comment {
                id: row.try_get(0)?,
                content: row.try_get(1)?,
                created_at: row.try_get(2)?,
                user: people.get(writer).cloned().ok_or_else(|| Fail::broke("a comment without its author"))?,
                can_delete: viewer.is_some_and(|viewer| ctx.is_admin() || viewer == writer),
            })
        })
        .collect::<Result<_, Fail>>()?;
    let total = total.map_or(Ok(0), |row| row.try_get(0))?;
    Ok(Reply::json(&Comments { comments, total })?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

/// By the author or an admin. A stranger is told the same as for a comment that is not there.
async fn remove(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"update blog_comment set "deletedAt" = $4, "updatedAt" = $4
        where id = $1 and "deletedAt" is null and ($3 or "userId" = $2) returning id"#;
    let now = At::now();
    let args: [&dyn Arg; 4] = [&ctx.param("id"), me, &ctx.is_admin(), &now];
    if ctx.db.all("blogComment.delete", sql, &args).await?.is_empty() {
        return Ok(Reply::error(404, "Not found"));
    }
    Reply::json(&Done { ok: true })
}
