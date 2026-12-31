//! What is said about a build: its comments (`lib/builds/comments.server.ts`, `comments.ts`), its bug reports
//! (`lib/builds/issues.server.ts`, `issues.ts`) and taking back what a member let it do (`grants.server.ts`). Who may
//! read and do what is checked here, against the build's own maker.

use std::collections::HashMap;
use std::sync::Arc;

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json as Any};
use crate::limit::{Limit, READ, WRITE};
use crate::people::{self, Person};
use crate::reply::Reply;
use crate::valid;

const EDITED: Limit = Limit::new("build-issue-edit", 30.0, 3_600_000);
const VOTED: Limit = Limit::new("build-issue-vote", 60.0, 3_600_000);

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/user-builds/$id/comments", comments).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::PUT, "/api/user-builds/$id/comments-lock", lock).limit(WRITE),
        endpoint(Method::PATCH, "/api/user-builds/$id/comments/$commentId", edit_comment).limit(WRITE),
        endpoint(Method::DELETE, "/api/user-builds/$id/comments/$commentId", delete_comment).limit(WRITE),
        endpoint(Method::POST, "/api/user-builds/$id/comments/$commentId/hide", hide_comment).limit(WRITE),
        endpoint(Method::GET, "/api/user-builds/$id/screenshots", screenshots).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/builds/$id/issues", issues).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::PATCH, "/api/builds/$id/issues/$issueId", edit_issue).limit(EDITED),
        endpoint(Method::POST, "/api/builds/$id/issues/$issueId/close", close_issue).limit(WRITE),
        endpoint(Method::POST, "/api/builds/$id/issues/$issueId/hide", hide_issue).limit(WRITE),
        endpoint(Method::PUT, "/api/builds/$id/issues/$issueId/vote", vote).limit(VOTED),
        endpoint(Method::DELETE, "/api/builds/consent", revoke).limit(WRITE),
    ]
}

struct Build {
    id: String,
    maker: String,
    visibility: String,
    is_locked: bool,
}

const BUILD: &str = r#"select id, "userId", visibility::text, "commentsLocked" from user_build"#;

fn build(row: &Row) -> Result<Build, Fail> {
    Ok(Build { id: row.try_get(0)?, maker: row.try_get(1)?, visibility: row.try_get(2)?, is_locked: row.try_get(3)? })
}

async fn build_by_id(ctx: &Ctx, id: &str) -> Result<Option<Build>, Fail> {
    let sql = format!("{BUILD} where id = $1");
    ctx.db.one("userBuild.facts", &sql, &[&id]).await?.map(|row| build(&row)).transpose()
}

/// Whether there is a block between the member and any of `others`, whoever made it.
async fn is_blocked_with(ctx: &Ctx, member: &str, others: &[&str]) -> Result<bool, Fail> {
    let others: Vec<&str> = others.iter().copied().filter(|other| *other != member).collect();
    if others.is_empty() {
        return Ok(false);
    }
    let sql = r#"select 1 from user_block where ("blockerId" = $1 and "blockedId" = any($2))
        or ("blockedId" = $1 and "blockerId" = any($2)) limit 1"#;
    let args: [&dyn Arg; 2] = [&member, &others];
    Ok(ctx.db.one("userBlock.between", sql, &args).await?.is_some())
}

/* ------------------------------ comments ------------------------------ */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Comment {
    id: String,
    content: String,
    created_at: At,
    updated_at: At,
    edited: bool,
    state: &'static str,
    user: Writer,
    can_edit: bool,
    can_delete: bool,
    can_hide: bool,
    can_report: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    reply_count: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    replies: Option<Vec<Comment>>,
}

/// Who wrote it. A deleted comment names nobody.
#[derive(Serialize)]
#[serde(untagged)]
enum Writer {
    Somebody(Arc<Person>),
    Nobody { id: &'static str, name: Option<()>, image: Option<()>, username: Option<()> },
}

struct Said {
    id: String,
    member: String,
    content: String,
    created_at: At,
    updated_at: At,
    edited: bool,
    is_deleted: bool,
    is_hidden: bool,
    parent: Option<String>,
    replies: i64,
}

const SAID: &str = r#"c.id, c."userId", c.content, c."createdAt", c."updatedAt", c."editedAt" is not null,
    c."deletedAt" is not null, c."hiddenAt" is not null, c."parentId",
    (select count(*) from build_comment r where r."parentId" = c.id and r."deletedAt" is null)"#;

fn said(row: &Row) -> Result<Said, Fail> {
    Ok(Said {
        id: row.try_get(0)?,
        member: row.try_get(1)?,
        content: row.try_get(2)?,
        created_at: row.try_get(3)?,
        updated_at: row.try_get(4)?,
        edited: row.try_get(5)?,
        is_deleted: row.try_get(6)?,
        is_hidden: row.try_get(7)?,
        parent: row.try_get(8)?,
        replies: row.try_get(9)?,
    })
}

struct Reader<'a> {
    id: Option<&'a str>,
    is_admin: bool,
    maker: &'a str,
    now: At,
    people: HashMap<String, Arc<Person>>,
}

impl Reader<'_> {
    /// `visibleComment` and `commentRights`. None for one that is not listed.
    fn sees(&self, said: &Said, has_replies: bool) -> Result<Option<Comment>, Fail> {
        let is_author = self.id == Some(said.member.as_str());
        let state = match (said.is_deleted, said.is_hidden) {
            (true, _) if !has_replies => return Ok(None),
            (true, _) => "deleted",
            (_, true) if is_author => "hidden-own",
            (_, true) => "hidden",
            _ => "visible",
        };
        let acts = self.id.filter(|_| !said.is_deleted);
        let user = if said.is_deleted {
            Writer::Nobody { id: "", name: None, image: None, username: None }
        } else {
            let person = self.people.get(&said.member).cloned();
            Writer::Somebody(person.ok_or_else(|| Fail::broke("a comment without its author"))?)
        };
        Ok(Some(Comment {
            id: said.id.clone(),
            content: if said.is_deleted { String::new() } else { said.content.clone() },
            created_at: said.created_at,
            updated_at: said.updated_at,
            edited: said.edited,
            state,
            user,
            can_edit: acts.is_some() && is_author && self.now.0 - said.created_at.0 <= 30 * 60_000,
            can_delete: acts.is_some() && (is_author || self.is_admin),
            can_hide: acts.is_some_and(|id| id == self.maker) && !is_author,
            can_report: acts.is_some() && !is_author,
            reply_count: None,
            replies: None,
        }))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Comments {
    items: Vec<Comment>,
    next_cursor: Option<At>,
    has_more: bool,
    locked: bool,
    can_lock: bool,
    composer: &'static str,
}

/// `composerState`: bans and blocks both read "restricted".
async fn composer(ctx: &Ctx, build: &Build) -> Result<&'static str, Fail> {
    let Some(viewer) = ctx.member() else { return Ok("signed-out") };
    if build.is_locked {
        return Ok("locked");
    }
    let sql = r#"select "bannedUntil" from "user" where id = $1"#;
    let row = ctx.db.one("user.bannedUntil", sql, &[&viewer.id]).await?;
    let banned = row.map(|row| row.try_get::<_, Option<At>>(0)).transpose()?.flatten();
    let is_restricted =
        banned.is_some_and(|until| until > At::now()) || is_blocked_with(ctx, &viewer.id, &[&build.maker]).await?;
    Ok(if is_restricted { "restricted" } else { "open" })
}

async fn comments(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    // A date that only JavaScript reads, or none at all, is Node's to answer.
    let cursor = match query.first("cursor").filter(|cursor| !cursor.is_empty()) {
        Some(cursor) => Some(At::parse(cursor).ok_or(Fail::Node)?),
        None => None,
    };
    let limit = js::page_size(query.first("limit"), 20, 50);
    let viewer = ctx.member().map(|user| user.id.as_str());
    let found = build_by_id(&ctx, ctx.param("id"))
        .await?
        .filter(|build| build.visibility != "PRIVATE" || ctx.is_admin() || viewer == Some(build.maker.as_str()));
    let Some(build) = found else { return Ok(Reply::error(404, "Build not found")) };

    let mut sql = Sql::new(&format!(r#"select {SAID} from build_comment c where c."parentId" is null"#));
    let id = sql.arg(build.id.clone());
    sql.push(&format!(
        r#" and c."buildId" = {id} and (c."deletedAt" is null
            or exists (select 1 from build_comment r where r."parentId" = c.id and r."deletedAt" is null))"#
    ));
    if let Some(cursor) = cursor {
        let cursor = sql.arg(cursor);
        sql.push(&format!(r#" and c."createdAt" < {cursor}"#));
    }
    let most = sql.arg(limit + 1);
    sql.push(&format!(r#" order by c."createdAt" desc, c.id limit {most}"#));
    let mut rows = sql.all(&ctx.db, "buildComment.page").await?.iter().map(said).collect::<Result<Vec<_>, _>>()?;
    let has_more = rows.len() as i64 > limit;
    rows.truncate(limit as usize);

    let tops: Vec<&str> = rows.iter().map(|said| said.id.as_str()).collect();
    let sql = format!(
        r#"select {SAID} from unnest($1::text[]) t(id) cross join lateral (select * from build_comment r
            where r."parentId" = t.id and r."deletedAt" is null order by r."createdAt" limit 5) c
            order by c."createdAt""#
    );
    let replies = ctx.db.all("buildComment.replies", &sql, &[&tops]).await?;
    let replies = replies.iter().map(said).collect::<Result<Vec<_>, _>>()?;
    let writers: Vec<String> = rows.iter().chain(&replies).map(|said| said.member.clone()).collect();
    let reader = Reader {
        id: viewer,
        is_admin: ctx.is_admin(),
        maker: &build.maker,
        now: At::now(),
        people: people::fresh(&ctx, &writers).await?,
    };
    let mut items = Vec::new();
    for said in &rows {
        let Some(mut comment) = reader.sees(said, said.replies > 0)? else { continue };
        let mut under = Vec::new();
        for reply in replies.iter().filter(|reply| reply.parent.as_deref() == Some(said.id.as_str())) {
            under.extend(reader.sees(reply, false)?);
        }
        comment.reply_count = Some(said.replies);
        comment.replies = Some(under);
        items.push(comment);
    }
    Reply::json(&Comments {
        items,
        next_cursor: rows.last().filter(|_| has_more).map(|said| said.created_at),
        has_more,
        locked: build.is_locked,
        can_lock: viewer == Some(build.maker.as_str()),
        composer: composer(&ctx, &build).await?,
    })
}

struct Locked(bool);

impl Input for Locked {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Locked(valid::object(given.body)?.must("locked", valid::boolean)?))
    }
}

async fn lock(ctx: Ctx, Locked(locked): Locked) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    let sql = r#"update user_build set "commentsLocked" = $3, "updatedAt" = $4 where id = $1 and "userId" = $2
        returning id"#;
    if !ctx.db.all("userBuild.lockComments", sql, &[&id, me, &locked, &At::now()]).await?.is_empty() {
        #[derive(Serialize)]
        struct Now {
            locked: bool,
        }
        return Reply::json(&Now { locked });
    }
    Ok(match build_by_id(&ctx, id).await? {
        Some(_) => Reply::error(403, "Forbidden"),
        None => Reply::error(404, "Build not found"),
    })
}

struct Words(String);

impl Input for Words {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Words(valid::object(given.body)?.must("content", valid::trimmed(1..=2000))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Edited {
    comment: EditedComment,
}

#[derive(Serialize)]
struct EditedComment {
    id: String,
    content: String,
    edited: bool,
}

/// Whose a live comment of this build is.
async fn author_of(ctx: &Ctx, build: &str, comment: &str) -> Result<Option<String>, Fail> {
    let sql = r#"select "userId" from build_comment where id = $1 and "buildId" = $2 and "deletedAt" is null limit 1"#;
    let row = ctx.db.one("buildComment.author", sql, &[&comment, &build]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?)
}

/// The author fixes their words within half an hour, as the database counts it.
async fn edit_comment(ctx: Ctx, Words(content): Words) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let (build, comment) = (ctx.param("id"), ctx.param("commentId"));
    let sql = r#"update build_comment set content = $1, "editedAt" = now(), "updatedAt" = now()
        where id = $2 and "buildId" = $3 and "userId" = $4 and "deletedAt" is null
            and "createdAt" > now() - (30 * interval '1 minute') returning id"#;
    if !ctx.db.all("buildComment.edit", sql, &[&content, &comment, &build, me]).await?.is_empty() {
        let comment = EditedComment { id: comment.to_owned(), content, edited: true };
        return Reply::json(&Edited { comment });
    }
    Ok(match author_of(&ctx, build, comment).await? {
        None => Reply::error(404, "Comment not found"),
        Some(author) if author != *me => Reply::error(403, "Forbidden"),
        Some(_) => Reply::error(409, "This comment can no longer be edited"),
    })
}

/// The author, or an admin as moderation. The build's count goes down exactly once.
async fn delete_comment(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let (build, comment) = (ctx.param("id"), ctx.param("commentId"));
    let Some(author) = author_of(&ctx, build, comment).await? else {
        return Ok(Reply::error(404, "Comment not found"));
    };
    let is_author = author == *me;
    if !is_author && !ctx.is_admin() {
        return Ok(Reply::error(403, "Forbidden"));
    }
    let tx = ctx.db.begin().await?;
    let now = At::now();
    let by = if is_author { "author" } else { "moderator" };
    let sql = r#"update build_comment set "deletedAt" = $3, "deletedBy" = $4, "updatedAt" = $3
        where id = $1 and "buildId" = $2 and "deletedAt" is null returning id"#;
    if tx.all("buildComment.delete", sql, &[&comment, &build, &now, &by]).await?.len() == 1 {
        let sql = r#"update user_build set "commentCount" = "commentCount" - 1, "updatedAt" = $2
            where id = $1 and "commentCount" > 0"#;
        tx.all("userBuild.fewerComments", sql, &[&build, &now]).await?;
        if !is_author {
            let detail = format!("author:{author}");
            let sql = r#"insert into admin_audit_log (id, "adminId", action, "targetType", "targetId", detail, "createdAt")
                values ($1, $2, 'build.comment.delete', 'BuildComment', $3, $4, $5)"#;
            let args: [&dyn Arg; 5] = [&id::cuid(), me, &comment, &js::head(&detail, 500), &now];
            tx.all("adminAuditLog.create", sql, &args).await?;
        }
    }
    tx.commit().await?;
    #[derive(Serialize)]
    struct Done {
        success: bool,
    }
    Reply::json(&Done { success: true })
}

struct Hidden(bool);

impl Input for Hidden {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Hidden(valid::object(given.body)?.must("hidden", valid::boolean)?))
    }
}

#[derive(Serialize)]
struct IsHidden {
    hidden: bool,
}

/// The build's maker hides one comment of somebody else, or shows it again.
async fn hide_comment(ctx: Ctx, Hidden(hidden): Hidden) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let (build, comment) = (ctx.param("id"), ctx.param("commentId"));
    let now = At::now();
    let (at, by) = (hidden.then_some(now), hidden.then(|| me.clone()));
    let sql = r#"update build_comment c set "hiddenAt" = $4, "hiddenById" = $5, "updatedAt" = $6
        where c.id = $1 and c."buildId" = $2 and c."deletedAt" is null and c."userId" <> $3
            and exists (select 1 from user_build b where b.id = c."buildId" and b."userId" = $3) returning c.id"#;
    let args: [&dyn Arg; 6] = [&comment, &build, me, &at, &by, &now];
    if ctx.db.all("buildComment.hide", sql, &args).await?.len() == 1 {
        return Reply::json(&IsHidden { hidden });
    }
    Ok(match build_by_id(&ctx, build).await? {
        None => Reply::error(404, "Build not found"),
        Some(found) if found.maker != *me => Reply::error(403, "Forbidden"),
        Some(_) => Reply::error(404, "Comment not found"),
    })
}

/* ------------------------------ screenshots ------------------------------ */

#[derive(Serialize)]
struct Screenshot {
    url: String,
    width: i32,
    height: i32,
    description: String,
}

#[derive(Serialize)]
struct Screenshots {
    items: Vec<Screenshot>,
}

/// A private build's pictures are its maker's alone, and answer like those of no build.
async fn screenshots(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let found = build_by_name(&ctx, ctx.param("id")).await?;
    let Some(build) = found.filter(|build| build.visibility != "PRIVATE" || viewer == Some(build.maker.as_str()))
    else {
        return Ok(no_build());
    };
    let sql = r#"select url, width, height, description from build_screenshot where "buildId" = $1
        order by position, id"#;
    let mut items = Vec::new();
    for row in &ctx.db.all("buildScreenshot.ofBuild", sql, &[&build.id]).await? {
        items.push(Screenshot {
            url: row.try_get(0)?,
            width: row.try_get(1)?,
            height: row.try_get(2)?,
            description: row.try_get(3)?,
        });
    }
    Reply::json(&Screenshots { items })
}

/* ------------------------------ bug reports ------------------------------ */

const STATUSES: [&str; 6] = ["open", "confirmed", "fixed", "wont_fix", "duplicate", "closed"];

fn refused(status: u16, reason: &'static str) -> Result<Reply, Fail> {
    #[derive(Serialize)]
    struct Refusal {
        error: &'static str,
        reason: &'static str,
    }
    let error = match reason {
        "blocked" => "You cannot report issues on this build",
        "banned" => "You cannot report issues right now",
        "not-found" => "Not found",
        "invalid" => "Invalid issue",
        "own" => "You cannot do that to your own issue",
        "closed" => "This issue is closed",
        _ => "You cannot do that",
    };
    let status = http::StatusCode::from_u16(status).map_err(Fail::broke)?;
    Ok(Reply::json(&Refusal { error, reason })?.status(status))
}

/// By id, then slug.
async fn build_by_name(ctx: &Ctx, name: &str) -> Result<Option<Build>, Fail> {
    if let Some(found) = build_by_id(ctx, name).await? {
        return Ok(Some(found));
    }
    let sql = format!("{BUILD} where slug = $1");
    ctx.db.one("userBuild.factsBySlug", &sql, &[&name]).await?.map(|row| build(&row)).transpose()
}

/// `readIssueBuild`. A private one is there for its maker alone.
async fn issue_build(ctx: &Ctx) -> Result<Option<Build>, Fail> {
    let found = build_by_name(ctx, ctx.param("id")).await?;
    let viewer = ctx.member().map(|user| user.id.as_str());
    Ok(found.filter(|build| {
        matches!(build.visibility.as_str(), "PUBLIC" | "UNLISTED")
            || build.visibility == "PRIVATE" && viewer == Some(build.maker.as_str())
    }))
}

fn no_build() -> Reply {
    Reply::code(404, "BUILD_NOT_FOUND", "Build not found")
}

/// `interactionRefusal`.
async fn interaction(ctx: &Ctx, build: &Build, member: &str, also: &[&str]) -> Result<Option<&'static str>, Fail> {
    let sql = r#"select "bannedUntil", "deletionScheduledAt" from "user" where id = $1"#;
    let is_banned = match ctx.db.one("user.standing", sql, &[&member]).await? {
        None => true,
        Some(row) => {
            let until: Option<At> = row.try_get(0)?;
            until.is_some_and(|until| until > At::now()) || row.try_get::<_, Option<At>>(1)?.is_some()
        }
    };
    if is_banned {
        return Ok(Some("banned"));
    }
    let others: Vec<&str> = [build.maker.as_str()].into_iter().chain(also.iter().copied()).collect();
    Ok(is_blocked_with(ctx, member, &others).await?.then_some("blocked"))
}

#[derive(Serialize)]
struct Release {
    id: String,
    version: String,
}

#[derive(Serialize)]
struct Of {
    id: String,
    title: String,
}

#[derive(Serialize)]
struct Reporter {
    id: String,
    name: Option<String>,
    image: Option<String>,
    username: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Rights {
    can_edit: bool,
    can_close: bool,
    can_set_status: bool,
    can_hide: bool,
    can_vote: bool,
    can_report: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Issue {
    id: String,
    title: String,
    body: String,
    steps: Option<String>,
    platform: &'static str,
    status: &'static str,
    version: Option<Release>,
    fixed_in: Option<Release>,
    duplicate_of: Option<Of>,
    wont_fix_reason: Option<String>,
    hidden: bool,
    vote_count: i32,
    voted: bool,
    created_at: At,
    status_changed_at: Option<At>,
    reporter: Reporter,
    rights: Rights,
}

/// The reports as `issue` reads them, for one viewer. All that follows is `where`.
fn issue_select(viewer: Option<&str>) -> Sql {
    let mut sql = Sql::new(
        r#"select i.id, i.title, i.body, i.steps, i.platform, i.status, i."wontFixReason", i."hiddenAt" is not null,
            i."voteCount", i."createdAt", i."statusChangedAt", i."reporterId", coalesce(up."displayName", u.name),
            coalesce(up."customImage", u.image), u.username, v.id, v.version, f.id, f.version, d.id, d.title"#,
    );
    match viewer {
        Some(viewer) => {
            let viewer = sql.arg(viewer.to_owned());
            sql.push(&format!(
                r#", exists (select 1 from build_issue_vote m where m."issueId" = i.id and m."userId" = {viewer})"#
            ));
        }
        None => drop(sql.push(", false")),
    }
    sql.push(
        r#" from build_issue i join "user" u on u.id = i."reporterId" left join user_profile up on up."userId" = u.id
            left join build_version v on v.id = i."versionId" left join build_version f on f.id = i."fixedInId"
            left join build_issue d on d.id = i."duplicateOfId""#,
    );
    sql
}

/// `toView`, with `issueRights`.
fn issue(row: &Row, build: &Build, viewer: Option<&str>) -> Result<Issue, Fail> {
    let status: &str = row.try_get(5)?;
    let status = STATUSES.iter().find(|known| **known == status).copied().unwrap_or("open");
    let platform = match row.try_get::<_, &str>(4)? {
        "phone" => "phone",
        "tablet" => "tablet",
        _ => "desktop",
    };
    let reporter: String = row.try_get(11)?;
    let is_creator = viewer == Some(build.maker.as_str());
    let is_reporter = viewer == Some(reporter.as_str());
    let signed_in = viewer.is_some();
    let release = |at: usize| {
        let id: Option<String> = row.try_get(at)?;
        id.map(|id| Ok::<_, Fail>(Release { id, version: row.try_get(at + 1)? })).transpose()
    };
    let of: Option<String> = row.try_get(19)?;
    Ok(Issue {
        id: row.try_get(0)?,
        title: row.try_get(1)?,
        body: row.try_get(2)?,
        steps: row.try_get(3)?,
        platform,
        status,
        version: release(15)?,
        fixed_in: release(17)?,
        duplicate_of: of.map(|id| Ok::<_, Fail>(Of { id, title: row.try_get(20)? })).transpose()?,
        wont_fix_reason: row.try_get(6)?,
        hidden: row.try_get(7)?,
        vote_count: row.try_get(8)?,
        voted: row.try_get(21)?,
        created_at: row.try_get(9)?,
        status_changed_at: row.try_get(10)?,
        rights: Rights {
            can_edit: is_reporter && status == "open",
            can_close: is_reporter && status == "open",
            can_set_status: is_creator && status != "closed",
            can_hide: is_creator,
            can_vote: signed_in && !is_reporter && matches!(status, "open" | "confirmed"),
            can_report: signed_in && !is_reporter,
        },
        reporter: Reporter {
            id: reporter,
            name: row.try_get(12)?,
            image: row.try_get(13)?,
            username: row.try_get(14)?,
        },
    })
}

/// One report as the viewer may see it: hidden ones are for the maker and the reporter.
async fn load_issue(ctx: &Ctx, build: &Build, id: &str) -> Result<Option<Issue>, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let mut sql = issue_select(viewer);
    let (id, of) = (sql.arg(id.to_owned()), sql.arg(build.id.clone()));
    sql.push(&format!(r#" where i.id = {id} and i."buildId" = {of}"#));
    let Some(row) = sql.one(&ctx.db, "buildIssue.one").await? else { return Ok(None) };
    let found = issue(&row, build, viewer)?;
    let may_see = !found.hidden || viewer.is_some_and(|viewer| viewer == build.maker || viewer == found.reporter.id);
    Ok(may_see.then_some(found))
}

/// A count for each filter of the list.
#[derive(Default, Serialize)]
struct Counts {
    all: i64,
    open: i64,
    confirmed: i64,
    fixed: i64,
    wont_fix: i64,
    duplicate: i64,
    closed: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct List {
    items: Vec<Issue>,
    next_cursor: Option<String>,
    counts: Counts,
    can_report: bool,
    is_creator: bool,
    releases: Vec<Release>,
}

struct Asked {
    status: Option<&'static str>,
    is_popular: bool,
    cursor: Option<String>,
    limit: i64,
}

impl Input for Asked {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        let filters = &["all", "open", "confirmed", "fixed", "wont_fix", "duplicate", "closed"];
        let status = query.one_of("status", filters)?.filter(|status| *status != "all");
        let is_popular = query.one_of("sort", &["newest", "popular"])? == Some("popular");
        let is_plain = |c: char| c.is_ascii_alphanumeric() || ".:~_-".contains(c);
        let cursor = query.text("cursor", 1..=120)?;
        if cursor.is_some_and(|cursor| !cursor.chars().all(is_plain)) {
            return Err(Invalid::Query);
        }
        let limit = query.integer("limit", 1..=30)?.unwrap_or(30);
        Ok(Asked { status, is_popular, cursor: cursor.map(str::to_owned), limit })
    }
}

/// Votes, if they sort, then the moment and the id.
type End<'a> = (Option<i32>, At, &'a str);

/// Where the page before ended. None is read as the start.
fn page_end(cursor: &str, is_popular: bool) -> Result<Option<End<'_>>, Fail> {
    let parts: Vec<&str> = cursor.split('~').collect();
    let (votes, at, id) = match parts[..] {
        [votes, at, id] if is_popular => {
            let votes = js::number(votes);
            if !votes.is_finite() || votes.fract() != 0.0 {
                return Ok(None);
            }
            if votes < f64::from(i32::MIN) || votes > f64::from(i32::MAX) {
                return Err(Fail::Node);
            }
            (Some(votes as i32), at, id)
        }
        [at, id] if !is_popular => (None, at, id),
        _ => return Ok(None),
    };
    if id.is_empty() {
        return Ok(None);
    }
    // Perhaps a date that only JavaScript reads.
    Ok(Some((votes, At::parse(at).ok_or(Fail::Node)?, id)))
}

async fn issues(ctx: Ctx, asked: Asked) -> Result<Reply, Fail> {
    let end = match &asked.cursor {
        Some(cursor) => page_end(cursor, asked.is_popular)?,
        None => None,
    };
    let Some(build) = issue_build(&ctx).await? else { return Ok(no_build()) };
    let viewer = ctx.member().map(|user| user.id.as_str());
    let is_creator = viewer == Some(build.maker.as_str());
    // Everybody but the maker is shown what is not hidden, and their own.
    let seen = |sql: &mut Sql| {
        let of = sql.arg(build.id.clone());
        sql.push(&format!(r#" where i."buildId" = {of}"#));
        match viewer {
            _ if is_creator => {}
            Some(viewer) => {
                let viewer = sql.arg(viewer.to_owned());
                sql.push(&format!(r#" and (i."hiddenAt" is null or i."reporterId" = {viewer})"#));
            }
            None => drop(sql.push(r#" and i."hiddenAt" is null"#)),
        }
    };

    let mut sql = issue_select(viewer);
    seen(&mut sql);
    if let Some(status) = asked.status {
        let status = sql.arg(status.to_owned());
        sql.push(&format!(" and i.status = {status}"));
    }
    if let Some((votes, at, id)) = end {
        let (at, id) = (sql.arg(at), sql.arg(id.to_owned()));
        let older = format!(r#"i."createdAt" < {at} or (i."createdAt" = {at} and i.id < {id})"#);
        match votes {
            Some(votes) => {
                let votes = sql.arg(votes);
                sql.push(&format!(r#" and (i."voteCount" < {votes} or (i."voteCount" = {votes} and ({older})))"#));
            }
            None => drop(sql.push(&format!(" and ({older})"))),
        }
    }
    let by_votes = if asked.is_popular { r#"i."voteCount" desc, "# } else { "" };
    let most = sql.arg(asked.limit + 1);
    sql.push(&format!(r#" order by {by_votes}i."createdAt" desc, i.id desc limit {most}"#));
    let rows = sql.all(&ctx.db, "buildIssue.page").await?;
    let mut items = rows.iter().map(|row| issue(row, &build, viewer)).collect::<Result<Vec<_>, _>>()?;
    let has_more = items.len() as i64 > asked.limit;
    items.truncate(asked.limit as usize);

    let mut sql = Sql::new("select i.status, count(*) from build_issue i");
    seen(&mut sql);
    sql.push(" group by i.status");
    let mut counts = Counts::default();
    for row in &sql.all(&ctx.db, "buildIssue.counts").await? {
        let count: i64 = row.try_get(1)?;
        let of = match row.try_get::<_, &str>(0)? {
            "open" => Some(&mut counts.open),
            "confirmed" => Some(&mut counts.confirmed),
            "fixed" => Some(&mut counts.fixed),
            "wont_fix" => Some(&mut counts.wont_fix),
            "duplicate" => Some(&mut counts.duplicate),
            "closed" => Some(&mut counts.closed),
            _ => None,
        };
        if let Some(of) = of {
            *of = count;
        }
        counts.all += count;
    }
    let mut releases = Vec::new();
    if asked.cursor.is_none() {
        let sql = r#"select id, version from build_version where "buildId" = $1 order by "createdAt" desc, id desc
            limit 50"#;
        for row in &ctx.db.all("buildVersion.ofBuild", sql, &[&build.id]).await? {
            releases.push(Release { id: row.try_get(0)?, version: row.try_get(1)? });
        }
    }
    let can_report = match viewer {
        Some(viewer) => interaction(&ctx, &build, viewer, &[]).await?.is_none(),
        None => false,
    };
    let next_cursor = items.last().filter(|_| has_more).map(|last| {
        let newest = format!("{}~{}", last.created_at, last.id);
        if asked.is_popular { format!("{}~{newest}", last.vote_count) } else { newest }
    });
    Reply::json(&List { items, next_cursor, counts, can_report, is_creator, releases })
}

#[derive(Serialize)]
struct One {
    issue: Issue,
}

async fn shown(ctx: &Ctx, build: &Build, id: &str) -> Result<Reply, Fail> {
    match load_issue(ctx, build, id).await? {
        Some(issue) => Reply::json(&One { issue }),
        None => refused(404, "not-found"),
    }
}

/// Why a reporter's change matched nothing: not theirs, gone, or no longer open.
async fn why_not(ctx: &Ctx, build: &Build, id: &str, me: &str) -> Result<Reply, Fail> {
    let sql =
        r#"select "reporterId", "hiddenAt" is not null from build_issue where id = $1 and "buildId" = $2 limit 1"#;
    let Some(row) = ctx.db.one("buildIssue.whose", sql, &[&id, &build.id]).await? else {
        return refused(404, "not-found");
    };
    if row.try_get::<_, String>(0)? != me {
        // What the viewer may not see answers like a missing one.
        return if row.try_get(1)? && me != build.maker {
            refused(404, "not-found")
        } else {
            refused(403, "forbidden")
        };
    }
    refused(409, "closed")
}

#[derive(Default)]
struct Patch {
    title: Option<String>,
    body: Option<String>,
    steps: Option<String>,
    version: Option<String>,
    platform: Option<&'static str>,
}

impl Input for Patch {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let patch = Patch {
            title: fields.maybe("title", valid::trimmed(1..=120))?.map(str::to_owned),
            body: fields.maybe("body", valid::trimmed(1..=4000))?.map(str::to_owned),
            steps: fields.maybe("steps", valid::trimmed(0..=2000))?.map(str::to_owned),
            version: fields.maybe("versionId", valid::text(1..=64))?.map(str::to_owned),
            platform: fields.maybe("platform", valid::one_of(&["desktop", "phone", "tablet"]))?,
        };
        let is_empty = patch.title.is_none()
            && patch.body.is_none()
            && patch.steps.is_none()
            && patch.version.is_none()
            && patch.platform.is_none();
        if is_empty { Err(Invalid::Body) } else { Ok(patch) }
    }
}

/// The reporter fixes their report while it is open.
async fn edit_issue(ctx: Ctx, patch: Patch) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some(build) = issue_build(&ctx).await? else { return Ok(no_build()) };
    let id = ctx.param("issueId");
    if let Some(reason) = interaction(&ctx, &build, me, &[]).await? {
        return refused(403, reason);
    }
    if let Some(version) = &patch.version {
        let sql = r#"select 1 from build_version where id = $1 and "buildId" = $2 limit 1"#;
        if ctx.db.one("buildVersion.ofBuildById", sql, &[version, &build.id]).await?.is_none() {
            return refused(400, "invalid");
        }
    }
    let has_steps = patch.steps.is_some();
    let steps = patch.steps.filter(|steps| !steps.is_empty());
    let sql = r#"update build_issue set title = coalesce($4, title), body = coalesce($5, body),
        steps = case when $6 then $7 else steps end, platform = coalesce($8, platform),
        "versionId" = coalesce($9, "versionId"), "updatedAt" = $10
        where id = $1 and "buildId" = $2 and "reporterId" = $3 and status = 'open' returning id"#;
    let now = At::now();
    let args: [&dyn Arg; 10] =
        [&id, &build.id, me, &patch.title, &patch.body, &has_steps, &steps, &patch.platform, &patch.version, &now];
    if ctx.db.all("buildIssue.edit", sql, &args).await?.len() != 1 {
        return why_not(&ctx, &build, id, me).await;
    }
    shown(&ctx, &build, id).await
}

async fn close_issue(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some(build) = issue_build(&ctx).await? else { return Ok(no_build()) };
    let id = ctx.param("issueId");
    let sql = r#"update build_issue set status = 'closed', "statusChangedAt" = $4, "updatedAt" = $4
        where id = $1 and "buildId" = $2 and "reporterId" = $3 and status = 'open' returning id"#;
    if ctx.db.all("buildIssue.close", sql, &[&id, &build.id, me, &At::now()]).await?.len() != 1 {
        return why_not(&ctx, &build, id, me).await;
    }
    shown(&ctx, &build, id).await
}

/// The maker hides a report: then only they and its reporter see it.
async fn hide_issue(ctx: Ctx, Hidden(hidden): Hidden) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some(build) = issue_build(&ctx).await? else { return Ok(no_build()) };
    if *me != build.maker {
        return refused(403, "forbidden");
    }
    let now = At::now();
    let at = hidden.then_some(now);
    let sql = r#"update build_issue set "hiddenAt" = $3, "updatedAt" = $4 where id = $1 and "buildId" = $2
        returning id"#;
    if ctx.db.all("buildIssue.hide", sql, &[&ctx.param("issueId"), &build.id, &at, &now]).await?.len() != 1 {
        return refused(404, "not-found");
    }
    Reply::json(&IsHidden { hidden })
}

struct Voted(bool);

impl Input for Voted {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Voted(valid::object(given.body)?.must("voted", valid::boolean)?))
    }
}

/// "I see this too", once per member per report.
async fn vote(ctx: Ctx, Voted(voted): Voted) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some(build) = issue_build(&ctx).await? else { return Ok(no_build()) };
    let id = ctx.param("issueId");
    let Some(found) = load_issue(&ctx, &build, id).await? else { return refused(404, "not-found") };
    let now = At::now();
    if voted {
        if found.reporter.id == *me {
            return refused(403, "own");
        }
        if let Some(reason) = interaction(&ctx, &build, me, &[&found.reporter.id]).await? {
            return refused(403, reason);
        }
        if !matches!(found.status, "open" | "confirmed") {
            return refused(409, "closed");
        }
        let tx = ctx.db.begin().await?;
        let sql = r#"insert into build_issue_vote ("issueId", "userId", "createdAt") values ($1, $2, $3)
            on conflict do nothing returning "issueId""#;
        if tx.all("buildIssueVote.create", sql, &[&id, me, &now]).await?.len() == 1 {
            let sql = r#"update build_issue set "voteCount" = "voteCount" + 1, "updatedAt" = $2 where id = $1"#;
            tx.all("buildIssue.seen", sql, &[&id, &now]).await?;
        }
        tx.commit().await?;
    } else {
        let tx = ctx.db.begin().await?;
        let sql = r#"delete from build_issue_vote where "issueId" = $1 and "userId" = $2 returning "issueId""#;
        if tx.all("buildIssueVote.delete", sql, &[&id, me]).await?.len() == 1 {
            let sql = r#"update build_issue set "voteCount" = "voteCount" - 1, "updatedAt" = $2
                where id = $1 and "voteCount" > 0"#;
            tx.all("buildIssue.unseen", sql, &[&id, &now]).await?;
        }
        tx.commit().await?;
    }
    let sql = r#"select "voteCount" from build_issue where id = $1"#;
    let row = ctx.db.one("buildIssue.votes", sql, &[&id]).await?;
    let vote_count = row.map_or(Ok(0), |row| row.try_get(0))?;
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Count {
        voted: bool,
        vote_count: i32,
    }
    Reply::json(&Count { voted, vote_count })
}

/* ------------------------------ consent ------------------------------ */

struct Version(String);

impl Input for Version {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Version(valid::object(given.body)?.must("versionId", valid::text(1..=40))?.to_owned()))
    }
}

/// Takes back all a member gave one version of a build.
async fn revoke(ctx: Ctx, Version(version): Version) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"update build_grant set "revokedAt" = $3, capabilities = $4
        where "userId" = $1 and "versionId" = $2 and "revokedAt" is null returning id"#;
    let nothing = Any::Array(Vec::new());
    let found = ctx.db.all("buildGrant.revoke", sql, &[me, &version, &At::now(), &nothing]).await?;
    #[derive(Serialize)]
    struct Revoked {
        revoked: bool,
    }
    Reply::json(&Revoked { revoked: !found.is_empty() })
}
