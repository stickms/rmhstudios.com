//! Game guides and their history (`lib/games/meta.server.ts`, `lib/games/guide-history.server.ts`). Publishing one is
//! Node's, which queues the news of it for the game's followers.

use http::Method;
use serde::Serialize;

use crate::App;
use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::At;
use crate::limit::{Limit, READ};
use crate::people;
use crate::reply::Reply;
use crate::restrictions;
use crate::valid;

const CREATE: Limit = Limit::new("guides", 10.0, 3_600_000).by_member();
const EDIT: Limit = Limit::new("guides", 30.0, 60_000);
const DELETE: Limit = Limit::new("mutation:guides/:id", 30.0, 60_000).by_member();
const MOST_REVISIONS: i64 = 50;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/guides", create).limit(CREATE),
        endpoint(Method::GET, "/api/guides/$id", one).for_whom(Who::Anybody),
        endpoint(Method::PUT, "/api/guides/$id", edit).limit(EDIT),
        endpoint(Method::DELETE, "/api/guides/$id", remove).limit(DELETE),
        endpoint(Method::GET, "/api/guides/$id/revisions", history).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/guides/$id/revisions/$revisionId", revision).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/guides/$id/revisions/$revisionId/restore", restore)
            .for_whom(Who::Anybody)
            .limit(EDIT),
    ]
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

fn done() -> Result<Reply, Fail> {
    Reply::json(&Done { ok: true })
}

/// A moderator removed it, so it stays as it is.
fn removed_by_moderator() -> Reply {
    let text = "A moderator removed this, so it cannot be changed or deleted";
    Reply::code(409, "GAME_CONTENT_REMOVED_BY_MODERATOR", text)
}

/// `guideCreateSchema`.
struct New {
    game: String,
    title: String,
    body: String,
}

impl Input for New {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = valid::object(given.body)?;
        Ok(New {
            game: body.must("gameId", valid::text(1..=40))?.to_owned(),
            title: body.must("title", valid::trimmed(3..=120))?.to_owned(),
            body: body.must("body", valid::trimmed(1..=40_000))?.to_owned(),
        })
    }
}

async fn create(ctx: Ctx, new: New) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    if let Some(refused) = restrictions::refusal(&ctx, me, "comment").await? {
        return Ok(refused);
    }
    if !ctx.build.games.contains_key(&new.game) {
        return Ok(Reply::error(400, "UNKNOWN_GAME"));
    }
    let guide = id::cuid();
    let sql = r#"insert into game_guide (id, "authorId", "gameId", title, body, "updatedAt")
        values ($1, $2, $3, $4, $5, $6)"#;
    let now = At::now();
    let args: [&dyn Arg; 6] = [&guide, me, &new.game, &new.title, &new.body, &now];
    ctx.db.all("gameGuide.create", sql, &args).await?;

    #[derive(Serialize)]
    struct Made {
        id: String,
    }
    Reply::json(&Made { id: guide })
}

#[derive(Serialize)]
struct Author {
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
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

async fn one(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|member| member.id.as_str());
    let sql = r#"select id, "gameId", "authorId", title, body, published, "moderatedAt" is not null, "updatedAt"
        from game_guide where id = $1"#;
    let not_found = || Reply::error(404, "Not found");
    let Some(row) = ctx.db.one("gameGuide.one", sql, &[&ctx.param("id")]).await? else { return Ok(not_found()) };
    let author: String = row.try_get(2)?;
    let (published, removed): (bool, bool) = (row.try_get(5)?, row.try_get(6)?);
    let is_author = viewer == Some(author.as_str());
    // A draft, or one a moderator removed, is gone to everyone but its author.
    if (!published || removed) && !is_author {
        return Ok(not_found());
    }
    let people = people::fresh(&ctx, std::slice::from_ref(&author)).await?;
    let person = people.get(&author).ok_or_else(|| Fail::broke("a guide's author is not there"))?;
    Reply::json(&Guide {
        id: row.try_get(0)?,
        game_id: row.try_get(1)?,
        title: row.try_get(3)?,
        body: row.try_get(4)?,
        published,
        removed,
        updated_at: row.try_get(7)?,
        is_author,
        author: Author { name: person.name.clone(), handle: person.handle.clone(), image: person.image.clone() },
        author_id: author,
    })
}

/// What `updateGuide` refuses.
enum Refused {
    Missing,
    NotTheirs,
    Removed,
}

struct Change {
    title: Option<String>,
    body: Option<String>,
    note: Option<String>,
}

/// `updateGuide`: a changed body keeps the one before it, fifty at most.
async fn update(app: &App, author: &str, guide: &str, change: &Change) -> Result<Option<Refused>, Fail> {
    let sql = r#"select "authorId", body, "moderatedAt" is not null from game_guide where id = $1"#;
    let Some(row) = app.db.one("gameGuide.forEdit", sql, &[&guide]).await? else {
        return Ok(Some(Refused::Missing));
    };
    if row.try_get::<_, &str>(0)? != author {
        return Ok(Some(Refused::NotTheirs));
    }
    if row.try_get(2)? {
        return Ok(Some(Refused::Removed));
    }
    let before: String = row.try_get(1)?;
    let tx = app.db.begin().await?;
    if change.body.as_ref().is_some_and(|body| *body != before) {
        let sql = r#"insert into game_guide_revision (id, "guideId", body, note) values ($1, $2, $3, $4)"#;
        tx.all("gameGuideRevision.create", sql, &[&id::cuid(), &guide, &before, &change.note]).await?;
        let sql = r#"delete from game_guide_revision where id in (select id from game_guide_revision
            where "guideId" = $1 order by "createdAt" desc, id desc offset $2)"#;
        tx.all("gameGuideRevision.trim", sql, &[&guide, &MOST_REVISIONS]).await?;
    }
    if change.title.is_some() || change.body.is_some() {
        let sql = r#"update game_guide set title = coalesce($2, title), body = coalesce($3, body), "updatedAt" = $4
            where id = $1"#;
        tx.all("gameGuide.update", sql, &[&guide, &change.title, &change.body, &At::now()]).await?;
    }
    tx.commit().await?;
    Ok(None)
}

/// `guideUpdateSchema`.
impl Input for Change {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = valid::object(given.body)?;
        Ok(Change {
            title: body.maybe("title", valid::trimmed(3..=120))?.map(str::to_owned),
            body: body.maybe("body", valid::trimmed(1..=40_000))?.map(str::to_owned),
            note: body.maybe("note", valid::trimmed(0..=120))?.map(str::to_owned),
        })
    }
}

async fn edit(ctx: Ctx, change: Change) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    if let Some(refused) = restrictions::refusal(&ctx, me, "comment").await? {
        return Ok(refused);
    }
    match update(&ctx, me, ctx.param("id"), &change).await? {
        None => done(),
        Some(Refused::Removed) => Ok(removed_by_moderator()),
        Some(Refused::NotTheirs) => Ok(Reply::error(403, "FORBIDDEN")),
        Some(Refused::Missing) => Ok(Reply::error(404, "NOT_FOUND")),
    }
}

async fn remove(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let guide = ctx.param("id");
    let sql = r#"delete from game_guide where id = $1 and "authorId" = $2 and "moderatedAt" is null returning 1"#;
    if !ctx.db.all("gameGuide.delete", sql, &[&guide, me]).await?.is_empty() {
        return done();
    }
    let sql = r#"select 1 from game_guide where id = $1 and "authorId" = $2 and "moderatedAt" is not null limit 1"#;
    if ctx.db.one("gameGuide.removed", sql, &[&guide, me]).await?.is_some() {
        return Ok(removed_by_moderator());
    }
    Ok(Reply::error(404, "NOT_FOUND"))
}

/// The guide as its history's readers, its author and admins, have it (`readableGuide`).
struct Readable {
    author: String,
    created_at: At,
}

async fn readable(ctx: &Ctx, guide: &str) -> Result<Option<Readable>, Fail> {
    let Some(viewer) = ctx.member() else { return Ok(None) };
    let sql = r#"select "authorId", "createdAt" from game_guide where id = $1"#;
    let Some(row) = ctx.db.one("gameGuide.readable", sql, &[&guide]).await? else { return Ok(None) };
    let found = Readable { author: row.try_get(0)?, created_at: row.try_get(1)? };
    Ok((found.author == viewer.id || ctx.is_admin()).then_some(found))
}

fn not_found() -> Reply {
    Reply::error(404, "Not found")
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

async fn history(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let guide = ctx.param("id");
    let Some(found) = readable(&ctx, guide).await? else { return Ok(not_found()) };
    let rows = r#"select id, note, "createdAt", char_length(body)::int from game_guide_revision
        where "guideId" = $1 order by "createdAt" desc, id desc"#;
    let current = "select char_length(body)::int from game_guide where id = $1";
    let args: [&dyn Arg; 1] = [&guide];
    let (rows, current) = tokio::try_join!(
        ctx.db.all("gameGuideRevision.list", rows, &args),
        ctx.db.one("gameGuide.length", current, &args),
    )?;
    let current_length: i32 = current.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
    // What an edit made is the next newer revision's body, or for the newest the text as it is.
    let mut after = current_length;
    let mut revisions = Vec::with_capacity(rows.len());
    for row in &rows {
        let length: i32 = row.try_get(3)?;
        revisions.push(Row {
            id: row.try_get(0)?,
            note: row.try_get(1)?,
            created_at: row.try_get(2)?,
            length,
            delta: after - length,
        });
        after = length;
    }

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct History {
        revisions: Vec<Row>,
        current_length: i32,
        can_restore: bool,
    }
    let can_restore = ctx.member().is_some_and(|viewer| viewer.id == found.author);
    Reply::json(&History { revisions, current_length, can_restore })
}

async fn revision(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let guide = ctx.param("id");
    if readable(&ctx, guide).await?.is_none() {
        return Ok(not_found());
    }
    let sql = r#"select id, note, "createdAt", body from game_guide_revision where id = $1 and "guideId" = $2"#;
    let found = ctx.db.one("gameGuideRevision.one", sql, &[&ctx.param("revisionId"), &guide]).await?;
    let Some(row) = found else { return Ok(not_found()) };

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Revision {
        id: String,
        note: Option<String>,
        created_at: At,
        body: String,
    }
    Reply::json(&Revision {
        id: row.try_get(0)?,
        note: row.try_get(1)?,
        created_at: row.try_get(2)?,
        body: row.try_get(3)?,
    })
}

async fn restore(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let guide = ctx.param("id");
    let Some(found) = readable(&ctx, guide).await? else { return Ok(not_found()) };
    let forbidden = || Reply::error(403, "Forbidden");
    let me = &ctx.me()?.id;
    if found.author != *me {
        return Ok(forbidden());
    }
    let sql = r#"select body, "createdAt" from game_guide_revision where id = $1 and "guideId" = $2"#;
    let chosen = ctx.db.one("gameGuideRevision.chosen", sql, &[&ctx.param("revisionId"), &guide]).await?;
    let Some(row) = chosen else { return Ok(not_found()) };
    let (body, made): (String, At) = (row.try_get(0)?, row.try_get(1)?);
    // It became current when the edit before the one that replaced it was made, or when the guide began.
    let sql = r#"select "createdAt" from game_guide_revision where "guideId" = $1 and "createdAt" < $2
        order by "createdAt" desc limit 1"#;
    let older = ctx.db.one("gameGuideRevision.older", sql, &[&guide, &made]).await?;
    let since = older.map(|row| row.try_get(0)).transpose()?.unwrap_or(found.created_at);
    let note = format!("Restored the version of {}", &since.to_string()[..10]);
    match update(&ctx, me, guide, &Change { title: None, body: Some(body), note: Some(note) }).await? {
        None => done(),
        Some(Refused::Removed) => Ok(removed_by_moderator()),
        Some(Refused::NotTheirs) => Ok(forbidden()),
        Some(Refused::Missing) => Ok(not_found()),
    }
}
