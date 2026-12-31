//! Reading a game guide and its history (`getGuide`, `lib/games/guide-history.server.ts`). Every write asks about
//! restrictions, tells a game's followers or keeps revisions, and stays with Node.

use http::Method;
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Who, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::limit::READ;
use crate::reply::{Json, Reply};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/guides/$id", guide).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/guides/$id/revisions", revisions).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/guides/$id/revisions/$revisionId", revision).for_whom(Who::Anybody).limit(READ),
    ]
}

fn not_found() -> Fail {
    Reply::error(404, "Not found").into()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Guide {
    id: String,
    game_id: String,
    author_id: String,
    title: String,
    body: String,
    published: bool,
    removed: bool,
    updated_at: At,
    is_author: bool,
    author: Author,
}

#[derive(Serialize)]
struct Author {
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

async fn guide(ctx: Ctx, (): ()) -> Result<Json<Guide>, Fail> {
    let sql = r#"select g.id, g."gameId", g."authorId", g.title, g.body, g.published, g."moderatedAt" is not null,
        g."updatedAt", coalesce(up."displayName", u.name), u.handle, coalesce(up."customImage", u.image)
        from game_guide g join "user" u on u.id = g."authorId" left join user_profile up on up."userId" = u.id
        where g.id = $1"#;
    let row = ctx.db.one("gameGuide.one", sql, &[&ctx.param("id")]).await?.ok_or_else(not_found)?;
    let author_id: String = row.try_get(2)?;
    let is_author = ctx.member().is_some_and(|user| user.id == author_id);
    let (published, removed): (bool, bool) = (row.try_get(5)?, row.try_get(6)?);
    // A draft, and a guide a moderator removed, are gone to everybody but the author.
    if (!published || removed) && !is_author {
        return Err(not_found());
    }
    Ok(Json(Guide {
        id: row.try_get(0)?,
        game_id: row.try_get(1)?,
        author_id,
        title: row.try_get(3)?,
        body: row.try_get(4)?,
        published,
        removed,
        updated_at: row.try_get(7)?,
        is_author,
        author: Author { name: row.try_get(8)?, handle: row.try_get(9)?, image: row.try_get(10)? },
    }))
}

/// The guide whose history the viewer may read, and whether they wrote it: the author and admins alone.
async fn readable(ctx: &Ctx) -> Result<bool, Fail> {
    let Some(user) = ctx.member() else { return Err(not_found()) };
    let sql = r#"select "authorId" from game_guide where id = $1"#;
    let row = ctx.db.one("gameGuide.author", sql, &[&ctx.param("id")]).await?.ok_or_else(not_found)?;
    let is_author = row.try_get::<_, String>(0)? == user.id;
    if !is_author && !ctx.is_admin() {
        return Err(not_found());
    }
    Ok(is_author)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct History {
    revisions: Vec<Row>,
    current_length: i32,
    can_restore: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: String,
    note: Option<String>,
    created_at: At,
    length: i32,
    delta: i32,
}

async fn revisions(ctx: Ctx, (): ()) -> Result<Json<History>, Fail> {
    let can_restore = readable(&ctx).await?;
    let id = ctx.param("id");
    let sql = r#"select id, note, "createdAt", char_length(body)::int from game_guide_revision
        where "guideId" = $1 order by "createdAt" desc, id desc"#;
    let rows = ctx.db.all("gameGuideRevision.list", sql, &[&id]).await?;
    let sql = r#"select char_length(body)::int from game_guide where id = $1"#;
    let current = ctx.db.one("gameGuide.length", sql, &[&id]).await?;
    let current_length: i32 = current.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
    // The text an edit made is the next newer revision's, or the current text for the newest edit.
    let mut after = current_length;
    let mut revisions = Vec::with_capacity(rows.len());
    for row in &rows {
        let length: i32 = row.try_get(3)?;
        let (id, note, created_at) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
        revisions.push(Row { id, note, created_at, length, delta: after - length });
        after = length;
    }
    Ok(Json(History { revisions, current_length, can_restore }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Revision {
    id: String,
    note: Option<String>,
    created_at: At,
    body: String,
}

async fn revision(ctx: Ctx, (): ()) -> Result<Json<Revision>, Fail> {
    readable(&ctx).await?;
    let sql = r#"select id, note, "createdAt", body from game_guide_revision where id = $1 and "guideId" = $2 limit 1"#;
    let args: [&dyn crate::db::Arg; 2] = [&ctx.param("revisionId"), &ctx.param("id")];
    let row = ctx.db.one("gameGuideRevision.one", sql, &args).await?.ok_or_else(not_found)?;
    let (id, note, created_at, body) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?, row.try_get(3)?);
    Ok(Json(Revision { id, note, created_at, body }))
}
