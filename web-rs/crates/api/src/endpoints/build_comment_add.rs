//! Commenting on a build (`createComment` of `lib/builds/comments.server.ts`), and telling those who watch it
//! (`notifyWatchers` of `lib/discovery/watch.server.ts`).

use std::collections::HashSet;
use std::sync::Arc;

use http::{Method, StatusCode};
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At};
use crate::limit::Limit;
use crate::notify::{self, Notice, Preview, Type};
use crate::people::{self, Person};
use crate::reply::Reply;
use crate::restrictions;
use crate::valid::{object, text};

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::POST, "/api/user-builds/$id/comments", add).limit(Limit::new("build-comment", 30.0, 60_000))]
}

struct New {
    content: String,
    parent: Option<String>,
}

impl Input for New {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = object(given.body)?;
        let content = body.must("content", text(1..=2000))?.to_owned();
        let parent = body.maybe("parentId", text(0..=usize::MAX))?.map(str::to_owned);
        Ok(New { content, parent })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Comment {
    id: String,
    content: String,
    created_at: At,
    updated_at: At,
    edited: bool,
    state: &'static str,
    user: Arc<Person>,
    parent_id: Option<String>,
    can_edit: bool,
    can_delete: bool,
    can_hide: bool,
    can_report: bool,
}

fn refused(status: u16, error: &str) -> Fail {
    Reply::error(status, error).into()
}

/// A block, whoever of the two made it.
async fn blocked_pair(ctx: &Ctx, a: &str, b: &str) -> Result<bool, Fail> {
    if a == b {
        return Ok(false);
    }
    let sql = r#"select 1 from user_block where ("blockerId" = $1 and "blockedId" = $2)
        or ("blockerId" = $2 and "blockedId" = $1) limit 1"#;
    Ok(!ctx.db.all("userBlock.pair", sql, &[&a, &b]).await?.is_empty())
}

async fn add(ctx: Ctx, new: New) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    restrictions::check(&ctx, me, "comment").await?;
    let asked = ctx.param("id");
    let sql = r#"select id, "userId", visibility::text, "commentsLocked", slug, title from user_build where id = $1"#;
    let row = ctx.db.one("userBuild.forComment", sql, &[&asked]).await?;
    let missing = || refused(404, "Build not found");
    let row = row.ok_or_else(missing)?;
    if row.try_get::<_, String>(2)? == "PRIVATE" {
        return Err(missing());
    }
    let (build, owner): (String, String) = (row.try_get(0)?, row.try_get(1)?);
    let (slug, title): (String, String) = (row.try_get(4)?, row.try_get(5)?);

    let locked = || refused(403, "Comments are closed");
    let restricted = || refused(403, "You cannot comment here");
    if row.try_get(3)? {
        return Err(locked());
    }
    let sql = r#"select "bannedUntil" from "user" where id = $1"#;
    let banned = ctx.db.one("user.banned", sql, &[me]).await?;
    let banned: Option<At> = banned.map(|row| row.try_get(0)).transpose()?.flatten();
    if banned.is_some_and(|until| until > At::now()) || blocked_pair(&ctx, me, &owner).await? {
        return Err(restricted());
    }
    if let Some(parent) = new.parent.as_ref().filter(|id| !id.is_empty()) {
        let sql = r#"select "userId" from build_comment where id = $1 and "buildId" = $2 and "deletedAt" is null"#;
        let row = ctx.db.one("buildComment.parent", sql, &[parent, &build]).await?;
        let row = row.ok_or_else(|| refused(404, "Parent comment not found"))?;
        if blocked_pair(&ctx, me, row.try_get(0)?).await? {
            return Err(restricted());
        }
    }

    let content = js::trim(&new.content).to_owned();
    let tx = ctx.db.begin().await?;
    let sql = r#"select "commentsLocked" from user_build where id = $1"#;
    let fresh = tx.one("userBuild.locked", sql, &[&build]).await?;
    if fresh.map(|row| row.try_get::<_, bool>(0)).transpose()?.unwrap_or(true) {
        return Err(locked());
    }
    let (id, now) = (cuid(), At::now());
    let sql = r#"insert into build_comment (id, "buildId", "userId", content, "parentId", "updatedAt")
        values ($1, $2, $3, $4, $5, $6) returning "createdAt""#;
    let created = tx.must("buildComment.create", sql, &[&id, &build, me, &content, &new.parent, &now]).await?;
    let created: At = created.try_get(0)?;
    let sql = r#"update user_build set "commentCount" = "commentCount" + 1, "updatedAt" = $2 where id = $1
        returning 1"#;
    tx.must("userBuild.commented", sql, &[&build, &now]).await?;
    tx.commit().await?;

    let user = people::fresh(&ctx, std::slice::from_ref(me)).await?.remove(me);
    let user = user.ok_or_else(|| Fail::broke("a comment without its member"))?;
    // A watcher who is not told is no reason to say the comment failed.
    if let Err(error) = tell_watchers(&ctx, &build, me, me == &owner, &title, &slug, &content).await {
        eprintln!("[api] watch: build comment: {error:?}");
    }
    let comment = Comment {
        id,
        content,
        created_at: created,
        updated_at: now,
        edited: false,
        state: "visible",
        user,
        parent_id: new.parent,
        can_edit: true,
        can_delete: true,
        can_hide: false,
        can_report: false,
    };
    Ok(Reply::json(&comment)?.status(StatusCode::CREATED))
}

/// The preview's words: every run of white space one space, and the first 120.
fn snippet(text: &str) -> String {
    let words: Vec<&str> = text.split(js::is_space).filter(|word| !word.is_empty()).collect();
    js::head(&words.join(" "), 120).to_owned()
}

async fn tell_watchers(
    ctx: &Ctx,
    build: &str,
    actor: &str,
    important: bool,
    title: &str,
    slug: &str,
    content: &str,
) -> Result<(), Fail> {
    let sql = r#"select "userId", level from watch where kind = 'build' and "targetId" = $1 and "userId" <> $2
        limit 500"#;
    let rows = ctx.db.all("watch.ofTarget", sql, &[&build, &actor]).await?;
    let mut seen = HashSet::new();
    let mut ids: Vec<String> = Vec::new();
    for row in &rows {
        let (user, level): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        if (level == "all" || (important && level == "important")) && seen.insert(user.clone()) {
            ids.push(user);
        }
    }
    if ids.is_empty() {
        return Ok(());
    }
    let blocks = r#"select "blockerId", "blockedId" from user_block
        where ("blockerId" = any($1) and "blockedId" = $2) or ("blockerId" = $2 and "blockedId" = any($1))"#;
    let mutes = r#"select "muterId" from user_mute
        where "muterId" = any($1) and "mutedId" = $2 and ("expiresAt" is null or "expiresAt" > $3)"#;
    let mut skip = HashSet::new();
    for row in ctx.db.all("userBlock.ofWatchers", blocks, &[&ids, &actor]).await? {
        skip.insert(row.try_get::<_, String>(0)?);
        skip.insert(row.try_get::<_, String>(1)?);
    }
    for row in ctx.db.all("userMute.ofWatchers", mutes, &[&ids, &actor, &At::now()]).await? {
        skip.insert(row.try_get::<_, String>(0)?);
    }
    let preview = format!("{title}: {}", snippet(content));
    let link = format!("/builds/{slug}");
    for user in ids.iter().filter(|id| !skip.contains(*id)) {
        notify::create(
            &ctx.app,
            &Notice {
                actor: Some(actor),
                entity: Some(("watch-build", build)),
                preview: Preview::Text(&preview),
                link: Some(&link),
                dedupe_unread: true,
                ..Notice::new(user, Type::System)
            },
        )
        .await;
    }
    Ok(())
}
