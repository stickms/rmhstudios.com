//! `lib/moderation/content.server.ts`: an admin removes, edits or restores a post, a reply, a community, a space, a
//! vibe or a persona, the owner is told why, and a strike and a timeout can go along.

use http::Method;
use serde::Serialize;

use super::admin::log_action;
use super::admin_actions::{issue_strike, restrict_feature};
use crate::bus;
use crate::db::Tx;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json as Any};
use crate::limit::WRITE;
use crate::notify::{self, Notice, Preview, Type};
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/admin/moderation/content", moderate).for_whom(Who::Admin).limit(WRITE.by_member()),
    ]
}

const TYPES: [&str; 6] = ["rmhark", "comment", "community", "space", "vibe", "persona"];
const ACTIONS: [&str; 3] = ["remove", "edit", "restore"];
const FEATURES: [&str; 7] = ["post", "comment", "message", "community", "space", "vibe", "persona"];
const REMOVED_POST_TEXT: &str = "[This post was removed by site moderation]";

/// `moderateContentBody`, which answers with the first thing Zod finds wrong.
struct Asked {
    kind: &'static str,
    id: String,
    action: &'static str,
    reason: String,
    fields: Option<Vec<(String, String)>>,
    /// `expiresDays` of the strike, if one goes along.
    strike: Option<Option<i64>>,
    /// The feature and the days of the timeout, if one goes along.
    restrict: Option<(&'static str, Option<i64>)>,
}

fn got(value: Option<&Any>) -> &'static str {
    match value {
        None => "undefined",
        Some(Any::Null) => "null",
        Some(Any::Bool(_)) => "boolean",
        Some(Any::Number(_)) => "number",
        Some(Any::String(_)) => "string",
        Some(Any::Array(_)) => "array",
        Some(Any::Object(_)) => "object",
    }
}

fn expected(wanted: &str, value: Option<&Any>) -> String {
    format!("Invalid input: expected {wanted}, received {}", got(value))
}

fn choice(value: Option<&Any>, names: &'static [&'static str]) -> Result<&'static str, String> {
    let found = value.and_then(Any::as_str).and_then(|text| names.iter().find(|name| **name == text));
    found.copied().ok_or_else(|| {
        let names: Vec<String> = names.iter().map(|name| format!("\"{name}\"")).collect();
        format!("Invalid option: expected one of {}", names.join("|"))
    })
}

fn bounded(text: &str, least: usize, most: usize, small: Option<&str>) -> Result<String, String> {
    if js::len(text) < least {
        let said = format!("Too small: expected string to have >={least} characters");
        return Err(small.map_or(said, str::to_owned));
    }
    if js::len(text) > most {
        return Err(format!("Too big: expected string to have <={most} characters"));
    }
    Ok(text.to_owned())
}

fn string(value: Option<&Any>) -> Result<&str, String> {
    value.and_then(Any::as_str).ok_or_else(|| expected("string", value))
}

fn whole(value: Option<&Any>, most: i64) -> Result<i64, String> {
    let number = value.and_then(Any::as_f64).ok_or_else(|| expected("number", value))?;
    if !number.is_finite() {
        return Err(expected("number", value));
    }
    if number.fract() != 0.0 {
        return Err("Invalid input: expected int, received number".to_owned());
    }
    if number < 1.0 {
        return Err("Too small: expected number to be >=1".to_owned());
    }
    if number > most as f64 {
        return Err(format!("Too big: expected number to be <={most}"));
    }
    Ok(number as i64)
}

fn part(value: &Any) -> Result<&Any, String> {
    match value {
        Any::Object(_) => Ok(value),
        other => Err(expected("object", Some(other))),
    }
}

fn read(body: &Any) -> Result<Asked, String> {
    let body = part(body)?;
    let kind = choice(body.get("entityType"), &TYPES)?;
    let id = bounded(string(body.get("entityId"))?, 1, 64, None)?;
    let action = choice(body.get("action"), &ACTIONS)?;
    let reason = bounded(js::trim(string(body.get("reason"))?), 1, 500, Some("A reason is required"))?;
    let fields = match body.get("fields") {
        None => None,
        Some(Any::Object(fields)) => {
            let mut read = Vec::new();
            for (name, value) in fields {
                read.push((name.clone(), bounded(string(Some(value))?, 0, 5000, None)?));
            }
            Some(read)
        }
        other => return Err(expected("record", other)),
    };
    let strike = match body.get("strike") {
        None => None,
        Some(value) => Some(part(value)?.get("expiresDays").map(|days| whole(Some(days), 365)).transpose()?),
    };
    let restrict = match body.get("restrict") {
        None => None,
        Some(value) => {
            let value = part(value)?;
            let feature = choice(value.get("feature"), &FEATURES)?;
            let days = match value.get("durationDays") {
                Some(Any::Null) => None,
                days => Some(whole(days, 3650)?),
            };
            Some((feature, days))
        }
    };
    Ok(Asked { kind, id, action, reason, fields, strike, restrict })
}

impl Input for Asked {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        read(given.body).map_err(|message| Invalid::Saying(Box::new(Reply::error(400, &message))))
    }
}

// ── What it is about ─────────────────────────────────────────────────────────

struct Target {
    owner: Option<String>,
    /// A short name for the notice.
    label: String,
    removed: bool,
}

/// `snippet`: white space collapsed, 60 characters at most.
fn snippet(text: &str) -> String {
    let flat = js::one_line(text);
    if js::len(&flat) > 60 { format!("{}…", js::head(&flat, 59)) } else { flat }
}

async fn target(ctx: &Ctx, kind: &str, id: &str) -> Result<Option<Target>, Fail> {
    let sql = match kind {
        "rmhark" => {
            r#"select "userId", content, "deletedAt" is not null and "deletedByAdmin" from rmheet where id = $1"#
        }
        "comment" => {
            r#"select "userId", content, "deletedAt" is not null and "deletedByAdmin" from rmheet_comment where id = $1"#
        }
        "community" => r#"select "createdById", name, false from community where id = $1"#,
        // An untitled room is a private call, and no space.
        "space" => r#"select "hostId", title, false from group_call where id = $1 and title is not null"#,
        "vibe" => {
            r#"select "ownerId", coalesce(nullif(title, ''), prompt), coalesce(status::text = 'removed', false)
                from vibe_page where id = $1"#
        }
        _ => r#"select "ownerId", name, false from ai_persona where id = $1"#,
    };
    let Some(row) = ctx.db.one("moderation.target", sql, &[&id]).await? else { return Ok(None) };
    let text: Option<String> = row.try_get(1)?;
    let text = text.unwrap_or_default();
    let label = match kind {
        "rmhark" | "comment" | "vibe" => snippet(&text),
        _ => text,
    };
    Ok(Some(Target { owner: row.try_get(0)?, label, removed: row.try_get(2)? }))
}

fn refused(status: u16, message: &str) -> Fail {
    Reply::error(status, message).into()
}

// ── Hashtags (`lib/tags-extract.server.ts`) ──────────────────────────────────

/// `extractHashtags`: at most ten, lower case, none that is a number alone.
fn hashtags(content: &str) -> Vec<String> {
    let part = |c: char| js::is_letter(c) || js::is_number(c) || c == '_';
    let mut tags: Vec<String> = Vec::new();
    let mut rest = content;
    while let Some(at) = rest.find('#') {
        rest = &rest[at + 1..];
        let end = rest.char_indices().take(64).take_while(|(_, c)| part(*c)).map(|(at, c)| at + c.len_utf8()).last();
        let Some(end) = end else { continue };
        let tag = rest[..end].to_lowercase();
        rest = &rest[end..];
        if tag.bytes().all(|b| b.is_ascii_digit()) || tags.contains(&tag) {
            continue;
        }
        tags.push(tag);
        if tags.len() >= 10 {
            break;
        }
    }
    tags
}

async fn unlink(tx: &Tx, posts: &[String]) -> Result<(), Fail> {
    let sql = r#"with gone as (delete from post_hashtag where "rmheetId" = any($1) returning "hashtagId"),
        counted as (select "hashtagId", count(*)::int as n from gone group by 1)
        update hashtag h set "postCount" = h."postCount" - c.n, "updatedAt" = $2 from counted c
        where h.id = c."hashtagId""#;
    tx.all("hashtag.unlink", sql, &[&posts, &At::now()]).await?;
    Ok(())
}

async fn link(tx: &Tx, post: &str, content: &str, created: At) -> Result<(), Fail> {
    let tags = hashtags(content);
    if tags.is_empty() {
        return Ok(());
    }
    let now = At::now();
    for tag in &tags {
        let sql = r#"insert into hashtag (id, tag, "updatedAt") values ($1, $2, $3) on conflict do nothing"#;
        tx.all("hashtag.create", sql, &[&id::cuid(), tag, &now]).await?;
    }
    let sql = r#"select id from hashtag h where tag = any($1) and not exists
        (select 1 from post_hashtag l where l."rmheetId" = $2 and l."hashtagId" = h.id)"#;
    for row in tx.all("hashtag.unlinked", sql, &[&tags, &post]).await? {
        let tag: String = row.try_get(0)?;
        let sql = r#"insert into post_hashtag (id, "hashtagId", "rmheetId", "createdAt") values ($1, $2, $3, $4)
            on conflict do nothing"#;
        tx.all("postHashtag.create", sql, &[&id::cuid(), &tag, &post, &created]).await?;
        let sql = r#"update hashtag set "postCount" = "postCount" + 1, "updatedAt" = $2 where id = $1"#;
        tx.all("hashtag.count", sql, &[&tag, &now]).await?;
    }
    Ok(())
}

// ── Feed events ──────────────────────────────────────────────────────────────

async fn tell_feed(ctx: &Ctx, kind: &str, post: &str, payload: Vec<(&str, Any)>, at: At) {
    let entry = |name: &str, value: Any| (name.to_owned(), value);
    let event = Any::Object(vec![
        entry("type", Any::String(kind.to_owned())),
        entry("rmharkId", Any::String(post.to_owned())),
        entry("payload", Any::Object(payload.into_iter().map(|(name, value)| entry(name, value)).collect())),
        entry("timestamp", Any::String(at.to_string())),
    ]);
    bus::publish(&ctx.app, "feed", &format!("post:{post}"), &event).await;
}

// ── Remove ───────────────────────────────────────────────────────────────────

async fn remove_post(ctx: &Ctx, post: &str) -> Result<(), Fail> {
    let now = At::now();
    let tx = ctx.db.begin().await?;
    // Read under a lock, so that of two removals at once only one takes the post off the counts.
    let sql = r#"select "userId", "deletedAt", "communityId" from rmheet where id = $1 for update"#;
    let Some(row) = tx.one("rmhark.forRemoval", sql, &[&post]).await? else { return Ok(()) };
    let author: String = row.try_get(0)?;
    let deleted: Option<At> = row.try_get(1)?;
    let community: Option<String> = row.try_get(2)?;
    let sql = r#"update rmheet set "deletedAt" = $2, "deletedByAdmin" = true, "deletedBy" = 'moderator',
        "pinnedAt" = null, "updatedAt" = $3 where id = $1"#;
    let since = deleted.unwrap_or(now);
    tx.all("rmhark.remove", sql, &[&post, &since, &now]).await?;
    if deleted.is_none() {
        unlink(&tx, &[post.to_owned()]).await?;
        let sql =
            r#"update "user" set "postCount" = "postCount" - 1, "updatedAt" = $2 where id = $1 and "postCount" > 0"#;
        tx.all("user.postCount", sql, &[&author, &now]).await?;
        if let Some(community) = community {
            let sql = r#"update community set "postCount" = "postCount" - 1 where id = $1 and "postCount" > 0"#;
            tx.all("community.postCount", sql, &[&community]).await?;
        }
    }
    tx.commit().await?;
    let payload = vec![
        ("id", Any::String(post.to_owned())),
        ("deletedAt", Any::String(since.to_string())),
        ("deletedByAdmin", Any::Bool(true)),
        ("content", Any::String(REMOVED_POST_TEXT.to_owned())),
    ];
    tell_feed(ctx, "rmhark.deleted", post, payload, now).await;
    Ok(())
}

/// The posts go down with their community: the relation would set them loose into the open feed.
async fn remove_community(ctx: &Ctx, community: &str) -> Result<(), Fail> {
    let now = At::now();
    let tx = ctx.db.begin().await?;
    let sql = r#"update rmheet set "deletedAt" = $2, "deletedByAdmin" = true, "deletedBy" = 'moderator',
        "pinnedAt" = null, "updatedAt" = $2 where "communityId" = $1 and "deletedAt" is null returning id, "userId""#;
    let rows = tx.all("community.removePosts", sql, &[&community, &now]).await?;
    let mut posts: Vec<String> = Vec::new();
    let mut authors: Vec<String> = Vec::new();
    for row in &rows {
        posts.push(row.try_get(0)?);
        authors.push(row.try_get(1)?);
    }
    unlink(&tx, &posts).await?;
    let sql = r#"with gone as (select id, count(*)::int as n from unnest($1::text[]) a(id) group by 1)
        update "user" u set "postCount" = u."postCount" - g.n, "updatedAt" = $2 from gone g
        where u.id = g.id and u."postCount" >= g.n"#;
    tx.all("user.postCounts", sql, &[&authors, &now]).await?;
    if tx.all("community.delete", "delete from community where id = $1 returning id", &[&community]).await?.is_empty() {
        return Err(Fail::broke("the community went while it was being removed"));
    }
    tx.commit().await
}

async fn remove(ctx: &Ctx, kind: &str, id: &str) -> Result<(), Fail> {
    match kind {
        "rmhark" => remove_post(ctx, id).await?,
        "comment" => {
            let now = At::now();
            let sql = r#"update rmheet_comment set "deletedByAdmin" = true, "deletedBy" = 'moderator', "updatedAt" = $2
                where id = $1"#;
            ctx.db.all("rmharkComment.remove", sql, &[&id, &now]).await?;
            let sql = r#"update rmheet_comment set "deletedAt" = $2, "updatedAt" = $2
                where id = $1 and "deletedAt" is null"#;
            ctx.db.all("rmharkComment.deletedAt", sql, &[&id, &now]).await?;
            let sql = r#"update rmheet set "pinnedCommentId" = null, "updatedAt" = $2 where "pinnedCommentId" = $1"#;
            ctx.db.all("rmhark.unpin", sql, &[&id, &now]).await?;
        }
        "community" => remove_community(ctx, id).await?,
        "space" => {
            let sql = r#"delete from group_call where id = $1 and title is not null returning "hostId", status::text"#;
            if let Some(space) = ctx.db.one("groupCall.delete", sql, &[&id]).await?
                && space.try_get::<_, &str>(1)? == "ACTIVE"
                && let Some(redis) = &ctx.redis
            {
                let host: &str = space.try_get(0)?;
                redis.delete(&format!("presence:activity:{host}")).await;
            }
        }
        // Soft: the page and its history stay for an appeal.
        "vibe" => {
            let sql = r#"update vibe_page set status = 'removed', "updatedAt" = $2 where id = $1 returning id"#;
            if ctx.db.all("vibePage.remove", sql, &[&id, &At::now()]).await?.is_empty() {
                return Err(Fail::broke("the vibe went while it was being removed"));
            }
        }
        _ => {
            let sql = "delete from ai_persona where id = $1 returning id";
            if ctx.db.all("aiPersona.delete", sql, &[&id]).await?.is_empty() {
                return Err(Fail::broke("the persona went while it was being removed"));
            }
        }
    }
    Ok(())
}

// ── Restore ──────────────────────────────────────────────────────────────────

async fn restore(ctx: &Ctx, kind: &str, id: &str) -> Result<(), Fail> {
    let now = At::now();
    match kind {
        "rmhark" => {
            let tx = ctx.db.begin().await?;
            let sql = r#"select "userId", "deletedAt" is not null and "deletedByAdmin", "communityId", content,
                "createdAt" from rmheet where id = $1 for update"#;
            let row = tx.one("rmhark.forRestore", sql, &[&id]).await?;
            let removed = row.as_ref().map(|row| row.try_get::<_, bool>(1)).transpose()?.unwrap_or(false);
            let Some(row) = row.filter(|_| removed) else {
                return Err(refused(409, "This post was not removed by moderation"));
            };
            let sql = r#"update rmheet set "deletedAt" = null, "deletedByAdmin" = false, "deletedBy" = null,
                "updatedAt" = $2 where id = $1"#;
            tx.all("rmhark.restore", sql, &[&id, &now]).await?;
            link(&tx, id, row.try_get(3)?, row.try_get(4)?).await?;
            let author: String = row.try_get(0)?;
            let sql = r#"update "user" set "postCount" = "postCount" + 1, "updatedAt" = $2 where id = $1"#;
            tx.all("user.postCount", sql, &[&author, &now]).await?;
            if let Some(community) = row.try_get::<_, Option<String>>(2)? {
                let sql = r#"update community set "postCount" = "postCount" + 1 where id = $1"#;
                tx.all("community.postCount", sql, &[&community]).await?;
            }
            tx.commit().await?;
        }
        "comment" => {
            let sql = r#"update rmheet_comment set "deletedAt" = null, "deletedByAdmin" = false, "deletedBy" = null,
                "updatedAt" = $2 where id = $1 and "deletedByAdmin" returning id"#;
            if ctx.db.all("rmharkComment.restore", sql, &[&id, &now]).await?.is_empty() {
                return Err(refused(409, "This reply was not removed by moderation"));
            }
        }
        _ => {
            let sql = r#"update vibe_page set status = 'ready', "updatedAt" = $2 where id = $1 and status = 'removed'
                returning id"#;
            if ctx.db.all("vibePage.restore", sql, &[&id, &now]).await?.is_empty() {
                return Err(refused(409, "This vibe was not removed by moderation"));
            }
        }
    }
    Ok(())
}

// ── Edit ─────────────────────────────────────────────────────────────────────

/// `EDITABLE_FIELDS`: the key, its label, its longest, and whether it may be emptied.
fn editable(kind: &str) -> &'static [(&'static str, &'static str, usize, bool)] {
    match kind {
        "rmhark" => &[("content", "Text", 5000, false)],
        "comment" => &[("content", "Text", 2000, false)],
        "community" => &[("name", "Name", 60, false), ("description", "Description", 500, true)],
        "space" => &[("title", "Title", 120, false)],
        "vibe" => &[("title", "Title", 200, false), ("description", "Description", 500, true)],
        _ => &[("name", "Name", 40, false), ("tagline", "Tagline", 120, true)],
    }
}

async fn edit(ctx: &Ctx, kind: &str, id: &str, raw: &[(String, String)]) -> Result<(), Fail> {
    let mut kept: Vec<(&str, Option<String>)> = Vec::new();
    for &(key, label, most, optional) in editable(kind) {
        let Some((_, value)) = raw.iter().find(|(name, _)| name == key) else { continue };
        let value = js::trim(value);
        if value.is_empty() && !optional {
            return Err(refused(400, &format!("{label} cannot be empty")));
        }
        if js::len(value) > most {
            return Err(refused(400, &format!("{label} is longer than {most} characters")));
        }
        kept.push((key, (!value.is_empty()).then(|| value.to_owned())));
    }
    if kept.is_empty() {
        return Err(refused(400, "Nothing to change"));
    }
    let now = At::now();
    let value = |key: &str| kept.iter().find(|(name, _)| *name == key).map(|(_, value)| value.clone());
    let went = || Fail::broke("the thing went while it was being changed");
    match kind {
        "rmhark" => {
            let tx = ctx.db.begin().await?;
            let sql = r#"select content, "unlockPrice" from rmheet where id = $1 for update"#;
            let Some(post) = tx.one("rmhark.forEdit", sql, &[&id]).await? else { return Ok(()) };
            let Some(Some(content)) = value("content") else { return Ok(()) };
            let before: String = post.try_get(0)?;
            let price: Option<i32> = post.try_get(1)?;
            let sql = r#"insert into rmheet_edit (id, "rmheetId", content) values ($1, $2, $3)"#;
            tx.all("rmharkEdit.create", sql, &[&id::cuid(), &id, &before]).await?;
            let sql = r#"update rmheet set content = $2, "editedAt" = $3, "updatedAt" = $3 where id = $1"#;
            tx.all("rmhark.edit", sql, &[&id, &content, &now]).await?;
            tx.commit().await?;
            let mut payload = vec![("id", Any::String(id.to_owned()))];
            match price.filter(|price| *price > 0) {
                Some(price) => payload.extend([
                    ("content", Any::String(String::new())),
                    ("locked", Any::Bool(true)),
                    ("unlockPrice", Any::Number(f64::from(price))),
                ]),
                None => payload.push(("content", Any::String(content))),
            }
            payload.push(("edited", Any::Bool(true)));
            tell_feed(ctx, "rmhark.edited", id, payload, now).await;
        }
        "comment" => {
            let Some(Some(content)) = value("content") else { return Ok(()) };
            let sql = r#"update rmheet_comment set content = $2, "updatedAt" = $3 where id = $1 returning id"#;
            if ctx.db.all("rmharkComment.edit", sql, &[&id, &content, &now]).await?.is_empty() {
                return Err(went());
            }
        }
        "space" => {
            let Some(Some(title)) = value("title") else { return Ok(()) };
            let sql = "update group_call set title = $2 where id = $1 and title is not null";
            ctx.db.all("groupCall.edit", sql, &[&id, &title]).await?;
        }
        _ => {
            // The name or title is set when it is there; the other also to nothing.
            let (table, name, other, touched) = match kind {
                "community" => ("community", "name", "description", false),
                "vibe" => ("vibe_page", "title", "description", true),
                _ => ("ai_persona", "name", "tagline", true),
            };
            let new_name = value(name).flatten();
            let new_other = value(other);
            let set_other = new_other.is_some();
            let new_other = new_other.flatten();
            let stamp = if touched { r#", "updatedAt" = $5"# } else { "" };
            let sql = format!(
                "update {table} set {name} = coalesce($2, {name}),
                    {other} = case when $3 then $4 else {other} end{stamp} where id = $1 returning id"
            );
            let mut args: Vec<&dyn crate::db::Arg> = vec![&id, &new_name, &set_other, &new_other];
            if touched {
                args.push(&now);
            }
            if ctx.db.all("moderation.edit", &sql, &args).await?.is_empty() {
                return Err(went());
            }
        }
    }
    Ok(())
}

// ── The one way in ───────────────────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Strikes {
    active_strikes: i64,
    auto_banned: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Moderated {
    success: bool,
    action: &'static str,
    owner_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    strike: Option<Strikes>,
    #[serde(skip_serializing_if = "Option::is_none")]
    restriction_id: Option<String>,
}

async fn moderate(ctx: Ctx, asked: Asked) -> Result<Reply, Fail> {
    let admin = ctx.me()?.id.clone();
    let (kind, id, action) = (asked.kind, asked.id.as_str(), asked.action);
    let Some(target) = target(&ctx, kind, id).await? else { return Ok(Reply::error(404, "Content not found")) };
    if action == "restore" && !matches!(kind, "rmhark" | "comment" | "vibe") {
        return Ok(Reply::error(400, "This kind of content cannot be restored"));
    }
    if action == "remove" && target.removed {
        return Ok(Reply::error(409, "This has already been removed"));
    }
    match action {
        "remove" => remove(&ctx, kind, id).await?,
        "edit" => edit(&ctx, kind, id, asked.fields.as_deref().unwrap_or_default()).await?,
        _ => restore(&ctx, kind, id).await?,
    }
    let owner = target.owner.filter(|owner| !owner.is_empty());
    let by = owner.as_ref().map_or_else(String::new, |owner| format!("owner:{owner} — "));
    let detail = format!("{by}{}", asked.reason);
    log_action(&ctx, &admin, &format!("content.{action}"), kind, id, Some(&detail)).await;
    let mut strike = None;
    let mut restriction_id = None;
    // A restore is a reversal: it never carries a penalty.
    if let Some(owner) = owner.as_deref().filter(|_| action != "restore") {
        if let Some(days) = asked.strike {
            let (_, active_strikes, auto_banned) =
                issue_strike(&ctx, &admin, owner, &asked.reason, days, Some(kind), Some(id)).await?;
            strike = Some(Strikes { active_strikes, auto_banned });
        }
        if let Some((feature, days)) = asked.restrict {
            restriction_id = Some(restrict_feature(&ctx, &admin, owner, feature, &asked.reason, days).await?.0);
        }
    }
    if let Some(owner) = owner.as_deref().filter(|owner| *owner != admin) {
        let noun = match kind {
            "rmhark" => "post",
            "comment" => "reply",
            other => other,
        };
        let named = if target.label.is_empty() { String::new() } else { format!(" “{}”", target.label) };
        let key = match (action, strike.is_some()) {
            ("restore", _) => "moderation-restored",
            ("remove", true) => "moderation-removed-strike",
            ("remove", false) => "moderation-removed",
            (_, true) => "moderation-edited-strike",
            (_, false) => "moderation-edited",
        };
        let mut params = vec![("noun", noun.into()), ("named", named.as_str().into())];
        if action != "restore" {
            params.push(("reason", asked.reason.as_str().into()));
        }
        let notice = Notice {
            entity: Some(("moderation", id)),
            link: Some("/settings/account-status"),
            preview: Preview::key(key, params),
            ..Notice::new(owner, Type::System)
        };
        notify::create(&ctx.app, &notice).await;
    }
    Reply::json(&Moderated { success: true, action, owner_id: owner, strike, restriction_id })
}

#[cfg(test)]
mod tests {
    use super::hashtags;

    #[test]
    fn the_tags_of_a_post() {
        assert_eq!(hashtags("#Ab #a ##cd é#ü #12 #ab #x_1!"), ["ab", "a", "cd", "ü", "x_1"]);
        assert_eq!(hashtags(&format!("#{}", "x".repeat(70))), ["x".repeat(64)]);
    }
}
