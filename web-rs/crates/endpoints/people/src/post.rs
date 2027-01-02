//! One post: the post itself, its replies, its earlier texts, and what a link to it says
//! (`lib/feed/api/rmharks.$id.server.ts`, `rmharks.$id.comment.server.ts`, `rmharks.$id.history.server.ts`,
//! `lib/feed/post-head.server.ts`).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use http::{HeaderName, Method};
use serde::Serialize;

use crate::App;
use crate::cursor::Cursor;
use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At};
use crate::limit::READ;
use crate::people::{self, Person};
use crate::posts::{self, Counts, Poll, Post, Quote, Reaction};
use crate::reply::{Json, Reply};
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/rmharks/$id", post).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/rmharks/$id/comment", replies).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/rmharks/$id/history", history).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/feed/post-head/$id", head).for_whom(Who::Unasked),
    ]
}

fn not_found() -> Fail {
    Reply::error(404, "Not found").into()
}

/// The post itself. A deleted one still has its place, without its words.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Whole {
    id: String,
    #[serde(rename = "type")]
    kind: posts::Kind,
    created_at: At,
    content: String,
    edited: bool,
    user: Arc<Person>,
    #[serde(flatten)]
    counts: Counts,
    liked: bool,
    reposted: bool,
    #[serde(flatten)]
    body: Body,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    is_take: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    has_note: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    has_embed: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    has_vibe: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    has_trade: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    series_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    expires_at: Option<At>,
    pinned_reply_id: Option<String>,
    locked: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    unlock_price: Option<i32>,
    deleted_at: Option<At>,
    deleted_by_admin: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    original: Option<Quote>,
}

/// All that a deleted or a locked post keeps to itself.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Body {
    #[serde(skip_serializing_if = "Option::is_none")]
    poll: Option<Poll>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gif_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gif_alt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    is_sensitive: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    content_warning: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    image_urls: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    image_alts: Option<Vec<String>>,
}

async fn post(ctx: Ctx, (): ()) -> Result<Json<Whole>, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let id = ctx.param("id").to_owned();
    // `canViewPost`. That one of the two blocked the other is not asked here, as in Node.
    let found = posts::rows(&ctx, "rmheet.whole", viewer, async |sql| {
        let id = sql.arg(id.clone());
        sql.push(&format!(" and p.id = {id}"));
        visible::audience(sql, "p", viewer);
        visible::community(sql, "p", viewer);
        Ok(())
    });
    let more = r#"select p."pinnedCommentId", exists (select 1 from rmheet_poll l where l."rmheetId" = p.id and l.ranked
            and l."resultJson" is null and coalesce(l."closedAt", l."closesAt") <= $2)
        from rmheet p where p.id = $1"#;
    let args: [&dyn Arg; 2] = [&id, &At::now()];
    let (found, more) = tokio::try_join!(found, ctx.db.one("rmheet.pinned", more, &args))?;
    let post = found.into_iter().next().filter(|post| post.expires_at.is_none_or(|end| end > At::now()));
    let (Some(post), Some(more)) = (post, more) else { return Err(not_found()) };
    let deleted = post.deleted_at.is_some();
    // Whoever reads a ranked poll first after its end has it counted, which is a write that Node knows.
    if more.try_get(1)? && !deleted {
        return Err(Fail::Node);
    }
    let pinned_reply_id = more.try_get(0)?;
    let posts = [post];
    let card = posts::cards(&ctx, &posts, viewer).await?.pop().ok_or_else(not_found)?;
    let [post] = posts;
    let content = match (deleted, post.deleted_by_admin) {
        (false, _) => card.content,
        (true, true) => posts::REMOVED.to_owned(),
        (true, false) => posts::DELETED.to_owned(),
    };
    let body = if deleted || card.locked {
        Body::default()
    } else {
        Body {
            poll: card.poll,
            gif_url: card.gif_url,
            gif_alt: card.gif_alt,
            is_sensitive: Some(card.is_sensitive),
            content_warning: card.content_warning,
            image_urls: card.image_urls,
            image_alts: card.image_alts,
        }
    };
    Ok(Json(Whole {
        id: card.id,
        kind: card.kind,
        created_at: card.created_at,
        content,
        edited: !deleted && post.edited,
        user: card.user,
        counts: card.counts,
        liked: card.liked,
        reposted: card.reposted,
        body,
        is_take: card.is_take,
        has_note: card.has_note,
        has_embed: card.has_embed,
        has_vibe: card.has_vibe,
        has_trade: card.has_trade,
        series_id: card.series_id,
        expires_at: card.expires_at,
        pinned_reply_id,
        locked: !deleted && card.locked,
        unlock_price: post.unlock_price,
        deleted_at: post.deleted_at,
        deleted_by_admin: post.deleted_by_admin,
        original: card.original,
    }))
}

/// `canReadThread`: the post, if the viewer may read what is below it.
async fn thread(ctx: &Ctx, viewer: Option<&str>) -> Result<Option<Post>, Fail> {
    let found = posts::rows(ctx, "rmheet.thread", viewer, async |sql| {
        let id = sql.arg(ctx.param("id").to_owned());
        sql.push(&format!(" and p.id = {id}"));
        visible::posts(ctx, sql, "p", viewer, false).await
    });
    Ok(found.await?.pop())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Node {
    id: String,
    content: String,
    created_at: At,
    updated_at: At,
    rmheet_id: String,
    parent_id: Option<String>,
    user_id: String,
    user: Arc<Person>,
    like_count: i32,
    repost_count: i64,
    view_count: i64,
    reply_count: i32,
    liked: bool,
    reposted: bool,
    deleted_at: Option<At>,
    deleted_by_admin: bool,
    /// The post's author folded it away.
    hidden: bool,
    reactions: Vec<Reaction>,
    replies: Vec<Node>,
    /// Whoever wrote it supports the author, who alone is told.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    supporter: bool,
}

/// Replies on a page, below one parent before the reader asks for the rest, levels and parents in one answer.
const PAGE: usize = 20;
const BELOW_ONE: i64 = 3;
const LEVELS: usize = 6;
const PARENTS: usize = 80;

/// The rows of `rmheet_comment c` that `rest` finds, without what is below them.
async fn nodes(app: &App, viewer: Option<&str>, rest: impl FnOnce(&mut Sql)) -> Result<Vec<Node>, Fail> {
    let mut sql = Sql::new(
        r#"select c.id, c.content, c."createdAt", c."updatedAt", c."rmheetId", c."parentId", c."userId", c."likeCount",
            (select count(*) from rmheet_comment_repost r where r."commentId" = c.id),
            (select count(*) from rmheet_comment_view v where v."commentId" = c.id),
            c."replyCount", c."deletedAt", c."deletedByAdmin", c."hiddenAt" is not null, "#,
    );
    match viewer {
        Some(viewer) => {
            let viewer = sql.arg(viewer.to_owned());
            sql.push(&format!(
                r#"exists (select 1 from rmheet_comment_like l where l."commentId" = c.id and l."userId" = {viewer}),
                exists (select 1 from rmheet_comment_repost r where r."commentId" = c.id and r."userId" = {viewer})"#
            ));
        }
        None => drop(sql.push("false, false")),
    }
    sql.push(" from rmheet_comment c where true");
    rest(&mut sql);
    let rows = sql.all(&app.db, "rmheetComment.nodes").await?;
    let column = |at: usize| rows.iter().map(|row| Ok(row.try_get(at)?)).collect::<Result<Vec<String>, Fail>>();
    let (ids, authors) = (column(0)?, column(6)?);
    let (people, mut reactions) = tokio::try_join!(people::fresh(app, &authors), reactions(app, &ids, viewer))?;
    let node = |row: &tokio_postgres::Row| {
        let (id, user_id): (String, String) = (row.try_get(0)?, row.try_get(6)?);
        let (deleted_at, deleted_by_admin): (Option<At>, bool) = (row.try_get(11)?, row.try_get(12)?);
        let content = match (deleted_at, deleted_by_admin) {
            (None, _) => row.try_get(1)?,
            (Some(_), true) => "[This reply was removed by site moderation]".to_owned(),
            (Some(_), false) => "[This reply was deleted by the user]".to_owned(),
        };
        let user = people.get(&user_id).cloned();
        Ok(Node {
            content,
            created_at: row.try_get(2)?,
            updated_at: row.try_get(3)?,
            rmheet_id: row.try_get(4)?,
            parent_id: row.try_get(5)?,
            user: user.ok_or_else(|| Fail::broke(format_args!("a reply's author {user_id} is not there")))?,
            user_id,
            like_count: row.try_get(7)?,
            repost_count: row.try_get(8)?,
            view_count: row.try_get(9)?,
            reply_count: row.try_get(10)?,
            liked: row.try_get(14)?,
            reposted: row.try_get(15)?,
            deleted_at,
            deleted_by_admin,
            hidden: row.try_get(13)?,
            reactions: reactions.remove(&id).unwrap_or_default(),
            replies: Vec::new(),
            supporter: false,
            id,
        })
    };
    rows.iter().map(node).collect()
}

/// `groupReactions`: each emoji where it first came, the most used first.
async fn reactions(app: &App, ids: &Vec<String>, viewer: Option<&str>) -> Result<HashMap<String, Vec<Reaction>>, Fail> {
    let sql = r#"select "commentId", emoji, "userId" from rmheet_comment_reaction where "commentId" = any($1)"#;
    let mut all: HashMap<String, Vec<Reaction>> = HashMap::new();
    if ids.is_empty() {
        return Ok(all);
    }
    for row in &app.db.all("rmheetCommentReaction.of", sql, &[ids]).await? {
        let (emoji, by): (String, String) = (row.try_get(1)?, row.try_get(2)?);
        let of = all.entry(row.try_get(0)?).or_default();
        let at = of.iter().position(|reaction| reaction.emoji == emoji).unwrap_or_else(|| {
            of.push(Reaction { emoji, count: 0, reacted_by_me: false });
            of.len() - 1
        });
        of[at].count += 1;
        of[at].reacted_by_me |= viewer == Some(&by);
    }
    for reactions in all.values_mut() {
        reactions.sort_by_key(|reaction| std::cmp::Reverse(reaction.count));
    }
    Ok(all)
}

async fn replies(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let cursor = Cursor::of(query.first("cursor"))?;
    let parent = query.first("parentId").filter(|parent| !parent.is_empty());
    let Some(post) = thread(&ctx, viewer).await? else { return Err(not_found()) };
    let page = nodes(&ctx, viewer, |sql| {
        let post = sql.arg(post.id.clone());
        sql.push(&format!(r#" and c."rmheetId" = {post}"#));
        // The newest reply to the post is first, and the oldest reply to a reply.
        let order = match parent {
            Some(parent) => {
                let parent = sql.arg(parent.to_owned());
                sql.push(&format!(r#" and c."parentId" = {parent}"#));
                "asc"
            }
            None => {
                sql.push(r#" and c."parentId" is null"#);
                "desc"
            }
        };
        if let Some(cursor) = &cursor {
            if parent.is_some() { cursor.after(sql, "c") } else { cursor.before(sql, "c") }
        }
        sql.push(&format!(r#" order by c."createdAt" {order}, c.id {order} limit {PAGE}"#));
    });
    let mut page = page.await?;
    let next = page.last().filter(|_| page.len() == PAGE).map(|last| Cursor::write(last.created_at, &last.id));
    if parent.is_none() {
        below(&ctx, viewer, &post.id, &mut page).await?;
    }
    mark(&ctx, viewer, &post, &mut page).await?;
    let reply = Reply::json(&page)?;
    Ok(match next {
        Some(next) => reply.header(HeaderName::from_static("x-next-cursor"), &next),
        None => reply,
    })
}

/// Puts the first replies below each of `page`, below those, and so on. Bounded, however long the thread is.
async fn below(app: &App, viewer: Option<&str>, post: &str, page: &mut [Node]) -> Result<(), Fail> {
    // The levels lie flat until all are read: each with the place of its parent in the one above.
    let mut levels: Vec<Vec<(usize, Node)>> = Vec::new();
    let mut parents: Vec<String> = page.iter().map(|node| node.id.clone()).collect();
    let mut asked = 0;
    while !parents.is_empty() && levels.len() < LEVELS && asked < PARENTS {
        parents.truncate(PARENTS - asked);
        asked += parents.len();
        let first = r#"select id from (select id, row_number() over (
                partition by "parentId" order by "createdAt" asc, id asc) as rn
            from rmheet_comment where "rmheetId" = $1 and "parentId" = any($2)) t where t.rn <= $3"#;
        let args: [&dyn Arg; 3] = [&post, &parents, &BELOW_ONE];
        let ids: Vec<String> = app
            .db
            .all("rmheetComment.first", first, &args)
            .await?
            .iter()
            .map(|row| Ok(row.try_get(0)?))
            .collect::<Result<_, Fail>>()?;
        if ids.is_empty() {
            break;
        }
        let found = nodes(app, viewer, |sql| {
            let ids = sql.arg(ids);
            sql.push(&format!(r#" and c.id = any({ids}) order by c."createdAt" asc, c.id asc"#));
        });
        let place: HashMap<&str, usize> = parents.iter().enumerate().map(|(at, id)| (id.as_str(), at)).collect();
        let mut level: Vec<(usize, Node)> =
            found.await?.into_iter().filter_map(|node| Some((*place.get(node.parent_id.as_deref()?)?, node))).collect();
        level.sort_by_key(|(parent, _)| *parent);
        parents = level.iter().map(|(_, node)| node.id.clone()).collect();
        levels.push(level);
    }
    let mut under: Vec<(usize, Node)> = Vec::new();
    for mut level in levels.into_iter().rev() {
        for (parent, node) in under {
            level[parent].1.replies.push(node);
        }
        under = level;
    }
    for (parent, node) in under {
        page[parent].replies.push(node);
    }
    Ok(())
}

/// `supporterMarksFor`: the author sees who of those that reply supports them, unless they turned that off.
async fn mark(app: &App, viewer: Option<&str>, post: &Post, page: &mut [Node]) -> Result<(), Fail> {
    let Some(author) = viewer.filter(|viewer| *viewer == post.user_id && !page.is_empty()) else { return Ok(()) };
    fn each(nodes: &mut [Node], with: &mut impl FnMut(&mut Node)) {
        for node in nodes {
            with(node);
            each(&mut node.replies, with);
        }
    }
    let mut people = HashSet::new();
    each(page, &mut |node| {
        people.insert(node.user_id.clone());
    });
    people.remove(author);
    let people: Vec<String> = people.into_iter().collect();
    let sql = r#"select "supporterId" from creator_membership
        where "creatorId" = $1 and "supporterId" = any($2) and "expiresAt" > $3
            and not exists (select 1 from user_profile where "userId" = $1 and not "showSupporterMarks")"#;
    let args: [&dyn Arg; 3] = [&author, &people, &At::now()];
    let rows = app.db.all("creatorMembership.marks", sql, &args).await?;
    let marked = rows.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<HashSet<String>, Fail>>()?;
    each(page, &mut |node| node.supporter = marked.contains(&node.user_id));
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct History {
    post_id: String,
    versions: Vec<Version>,
}

#[derive(Serialize)]
struct Version {
    content: String,
    at: At,
}

async fn history(ctx: Ctx, (): ()) -> Result<Json<History>, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let post = thread(&ctx, viewer).await?.filter(|post| post.expires_at.is_none_or(|end| end > At::now()));
    let Some(post) = post else { return Err(Reply::code(404, "POST_NOT_FOUND", "Post not found").into()) };
    // The last version is the text of the post as it is, which costs what the post costs.
    if post.is_locked(viewer) {
        return Err(Reply::code(403, "POST_LOCKED", "This post is locked").into());
    }
    let sql = r#"select e.content, e."createdAt", p."editedAt" from rmheet p left join rmheet_edit e on e."rmheetId" = p.id
        where p.id = $1 order by e."createdAt" asc"#;
    let rows = ctx.db.all("rmheetEdit.ofPost", sql, &[&post.id]).await?;
    let mut versions = Vec::new();
    // An edit keeps the text that it replaced, and when: that is when the next one begins.
    let mut since = None;
    for row in &rows {
        if let (Some(content), Some(until)) = (row.try_get(0)?, row.try_get(1)?) {
            versions.push(Version { content, at: since.unwrap_or(post.created_at) });
            since = Some(until);
        }
    }
    let edited: Option<At> = rows.first().map(|row| row.try_get(2)).transpose()?.flatten();
    versions.push(Version { content: post.content, at: since.or(edited).unwrap_or(post.created_at) });
    Ok(Json(History { post_id: post.id, versions }))
}

#[derive(Serialize)]
struct Headed {
    head: Option<Head>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Head {
    title: String,
    description: String,
    image_alt: String,
    image: String,
    published_time: At,
    handle: Option<String>,
    embeddable: bool,
    indexable: bool,
}

/// `text.slice(0, most)`. JavaScript can cut a character in half, and only it can say what is left then.
fn first(text: &str, most: usize) -> Result<&str, Fail> {
    let head = js::head(text, most);
    if js::len(head) == most { Ok(head) } else { Err(Fail::Node) }
}

/// `loadPostHead`. The same for every reader, and for search engines: only a post that everybody may read, that is free
/// and behind no warning, says its own words here.
async fn head(ctx: Ctx, (): ()) -> Result<Json<Headed>, Fail> {
    let id = ctx.param("id").to_owned();
    let found = posts::rows(&ctx, "rmheet.head", None, async |sql| {
        let id = sql.arg(id.clone());
        sql.push(&format!(" and p.id = {id}"));
        Ok(())
    });
    let Some(post) = found.await?.pop() else { return Ok(Json(Headed { head: None })) };
    let question = r#"select question from rmheet_poll where "rmheetId" = $1"#;
    let args: [&dyn Arg; 1] = [&post.id];
    let authors = [post.user_id.clone()];
    let (question, people) =
        tokio::try_join!(ctx.db.one("rmheetPoll.question", question, &args), people::fresh(&ctx, &authors))?;
    let author = people.get(&post.user_id).ok_or_else(|| Fail::broke("a post's author is not there"))?;
    let name = author.name.as_deref().filter(|name| !name.is_empty()).unwrap_or("Someone");

    let is_free = post.audience == "PUBLIC" && post.unlock_price.unwrap_or(0) == 0 && !post.is_in_private_community();
    let is_open = post.deleted_at.is_none()
        && post.audience == "PUBLIC"
        && post.unlock_price.unwrap_or(0) <= 0
        && !post.is_in_private_community();
    let shows = is_open && !post.is_sensitive;
    let warning = post.content_warning.as_deref().map(js::trim).filter(|why| !why.is_empty() && is_open);
    let filled = |text: &str| !text.is_empty();
    let description = if !shows {
        match warning {
            Some(why) => format!("Content warning: {why}"),
            None => format!("A post by {name} on RMH."),
        }
    } else if filled(&post.content) {
        post.content.clone()
    } else if let Some(row) = &question {
        format!("Poll: {}", row.try_get::<_, String>(0)?)
    } else if post.gif_url.as_deref().is_some_and(filled) {
        "Shared a GIF".to_owned()
    } else {
        "Post on RMH".to_owned()
    };
    let title = if shows && filled(&post.content) {
        let words = &post.content;
        let cut = if js::len(words) > 80 { format!("{}...", first(words, 80)?) } else { words.clone() };
        format!("{name} on RMH: \"{cut}\"")
    } else {
        format!("{name} on RMH")
    };
    let alt = || {
        let of_gif = post.gif_url.as_deref().filter(|url| filled(url)).and(post.gif_alt.as_deref());
        post.image_alts.iter().map(|alt| js::trim(alt)).chain(of_gif.map(js::trim)).find(|alt| filled(alt))
    };
    let image_alt = if !shows {
        format!("A post by {name} on RMH.")
    } else if let Some(alt) = alt() {
        let cut = if js::len(alt) > 200 { format!("{}…", first(alt, 199)?) } else { alt.to_owned() };
        format!("Post by {name} on RMH: {cut}")
    } else {
        match post.image_urls.len() {
            0 => format!("Post by {name} on RMH."),
            1 => format!("Post by {name} on RMH, with 1 attached image."),
            many => format!("Post by {name} on RMH, with {many} attached images."),
        }
    };
    let handle = author.handle.clone();
    let head = Head {
        title,
        description,
        image_alt,
        image: format!("/api/og/post/{}?v={}", js::encode_component(&id), ctx.build.post_card),
        published_time: post.created_at,
        indexable: is_free && handle.as_deref().is_some_and(filled),
        handle,
        embeddable: is_free,
    };
    Ok(Json(Headed { head: Some(head) }))
}
