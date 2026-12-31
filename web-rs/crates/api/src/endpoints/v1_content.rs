//! The developer API's reads of posts, members, follows, news, the devlog and builds (`app/routes/api/v1`,
//! `lib/api/serializers.server.ts`).

use std::collections::{HashMap, HashSet};

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::{Arg, Sql};
use crate::developer::{Dev, scope, v1};
use crate::endpoint::Endpoint;
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::reply::Reply;
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        v1(Method::GET, "/api/v1/feed", scope("read:feed").cost(2), feed),
        v1(Method::GET, "/api/v1/posts", scope("read:posts"), own_posts),
        v1(Method::GET, "/api/v1/me/bookmarks", scope("read:bookmarks"), bookmarks),
        v1(Method::DELETE, "/api/v1/posts/$id/bookmark", scope("write:bookmarks").idempotent(), unbookmark),
        v1(Method::GET, "/api/v1/me/followers", scope("read:profile"), my_followers),
        v1(Method::GET, "/api/v1/me/following", scope("read:profile"), my_following),
        v1(Method::GET, "/api/v1/users/$handle", scope("read:users"), user),
        v1(Method::GET, "/api/v1/users/$handle/followers", scope("read:users"), followers),
        v1(Method::GET, "/api/v1/users/$handle/following", scope("read:users"), following),
        v1(Method::GET, "/api/v1/users/$handle/posts", scope("read:users"), user_posts),
        v1(Method::GET, "/api/v1/news", scope("read:content"), news),
        v1(Method::GET, "/api/v1/news/$slug", scope("read:content"), article),
        v1(Method::GET, "/api/v1/blog", scope("read:content"), blog),
        v1(Method::GET, "/api/v1/blog/$slug", scope("read:content"), log),
        v1(Method::GET, "/api/v1/builds", scope("read:builds"), builds),
        v1(Method::GET, "/api/v1/builds/$slug", scope("read:builds"), build),
    ]
}

/// `parsePage`: `?limit=` within its bounds and `?cursor=`.
struct Page {
    limit: i64,
    cursor: Option<String>,
}

fn page_of(dev: &Dev) -> Page {
    let (usual, most) = (20.0, 50.0);
    let asked = dev.query().first("limit").filter(|limit| !limit.is_empty()).map_or(Some(usual), js::parse_int);
    let limit = asked.filter(|limit| limit.is_finite() && *limit > 0.0).unwrap_or(usual).min(most);
    let cursor = dev.query().first("cursor").filter(|cursor| !cursor.is_empty()).map(str::to_owned);
    Page { limit: limit as i64, cursor }
}

impl Page {
    /// `new Date(cursor)`. One that is no date fails the query in Node, which is a 500.
    fn before(&self) -> Result<Option<At>, Fail> {
        self.cursor.as_deref().map(|text| At::parse(text).ok_or_else(|| Fail::broke("no date"))).transpose()
    }

    fn full(&self, rows: usize) -> bool {
        rows as i64 == self.limit
    }
}

/// `{ data, nextCursor }`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Paged<T> {
    data: Vec<T>,
    next_cursor: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct Author {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

/// An author as `resolveUser` has them, of `"user" u left join user_profile up`.
pub(crate) const AUTHOR: &str = r#"u.id as author_id, coalesce(up."displayName", u.name) as author_name, u.handle,
    coalesce(up."customImage", u.image) as author_image, coalesce(up."hideCountsOnMine", false) as hides_counts"#;
const AUTHORED: &str = r#""user" u left join user_profile up on up."userId" = u.id"#;

pub(crate) fn author(row: &Row) -> Result<Author, Fail> {
    Ok(Author {
        id: row.try_get("author_id")?,
        name: row.try_get("author_name")?,
        handle: row.try_get("handle")?,
        image: row.try_get("author_image")?,
    })
}

#[derive(Serialize)]
pub(crate) struct Metrics {
    likes: Option<i32>,
    comments: Option<i32>,
    reposts: Option<i32>,
    views: Option<i32>,
}

/// What `serializeOwnPost` and `serializePublicPost` share.
pub(crate) const POST: &str = r#"p.id as post_id, p.content, coalesce(p."imageUrls", '{}') as urls,
    coalesce(p."imageAlts", '{}') as alts, p."gifUrl", p."gifAlt", p."isSensitive", p."contentWarning",
    p."pinnedCommentId", p."createdAt" as created, p."likeCount", p."commentCount", p."repostCount", p."viewCount""#;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Post {
    pub(crate) id: String,
    content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    audience: Option<String>,
    image_urls: Vec<String>,
    image_alts: Vec<String>,
    gif_url: Option<String>,
    gif_alt: Option<String>,
    sensitive: bool,
    content_warning: Option<String>,
    pinned_reply_id: Option<String>,
    /// Only where the route looked it up: then `null` for a post that is not pinned.
    #[serde(skip_serializing_if = "Option::is_none")]
    pinned_order: Option<Option<u32>>,
    created_at: At,
    #[serde(skip_serializing_if = "Option::is_none")]
    author: Option<Author>,
    metrics: Metrics,
}

/// A post of a row with `POST`, its numbers withheld when `hidden`.
fn post(row: &Row, hidden: bool) -> Result<Post, Fail> {
    let count = |name: &str| -> Result<Option<i32>, Fail> {
        let count: i32 = row.try_get(name)?;
        Ok((!hidden).then_some(count))
    };
    Ok(Post {
        id: row.try_get("post_id")?,
        content: row.try_get("content")?,
        audience: None,
        image_urls: row.try_get("urls")?,
        image_alts: row.try_get("alts")?,
        gif_url: row.try_get("gifUrl")?,
        gif_alt: row.try_get("gifAlt")?,
        sensitive: row.try_get::<_, Option<bool>>("isSensitive")?.unwrap_or(false),
        content_warning: row.try_get("contentWarning")?,
        pinned_reply_id: row.try_get("pinnedCommentId")?,
        pinned_order: None,
        created_at: row.try_get("created")?,
        author: None,
        metrics: Metrics {
            likes: count("likeCount")?,
            comments: count("commentCount")?,
            reposts: count("repostCount")?,
            views: count("viewCount")?,
        },
    })
}

/// `serializePublicPost`: of a row with `POST` and `AUTHOR`.
pub(crate) fn public_post(row: &Row, viewer: &str) -> Result<Post, Fail> {
    let author = author(row)?;
    let hidden = row.try_get::<_, bool>("hides_counts")? && author.id != viewer;
    Ok(Post { author: Some(author), ..post(row, hidden)? })
}

pub(crate) fn public_from() -> String {
    format!(
        r#"select {POST}, {AUTHOR} from rmheet p join "user" u on u.id = p."userId"
        left join user_profile up on up."userId" = u.id where p."deletedAt" is null"#
    )
}

/// The newest `limit` of them, before the cursor.
fn newest(sql: &mut Sql, column: &str, id: &str, page: &Page) -> Result<(), Fail> {
    if let Some(before) = page.before()? {
        let before = sql.arg(before);
        sql.push(&format!(" and {column} < {before}"));
    }
    let limit = sql.arg(page.limit);
    sql.push(&format!(" order by {column} desc, {id} asc limit {limit}"));
    Ok(())
}

/// The cursor of a full page: when its last row was made.
fn next(page: &Page, rows: &[Row], column: &str) -> Result<Option<String>, Fail> {
    match rows.last() {
        Some(last) if page.full(rows.len()) => Ok(last.try_get::<_, Option<At>>(column)?.map(|at| at.to_string())),
        _ => Ok(None),
    }
}

async fn feed(dev: Dev) -> Result<Reply, Fail> {
    let page = page_of(&dev);
    let mut sql = Sql::new(&public_from());
    sql.push(r#" and p.audience = 'PUBLIC' and p."unlockPrice" is null and p."communityId" is null"#);
    newest(&mut sql, r#"p."createdAt""#, "p.id", &page)?;
    let rows = sql.all(&dev.db, "v1.feed").await?;
    let data = rows.iter().map(|row| public_post(row, &dev.user_id)).collect::<Result<_, _>>()?;
    dev.json(&Paged { data, next_cursor: next(&page, &rows, "created")? })
}

/// `pinnedOrderFor`: each pinned post's place among its author's live pins.
async fn pinned_order(dev: &Dev, ids: &[String]) -> Result<HashMap<String, u32>, Fail> {
    let mut order = HashMap::new();
    if ids.is_empty() {
        return Ok(order);
    }
    let sql = r#"select id, "userId" from rmheet where "pinnedAt" is not null and "deletedAt" is null
        and ("expiresAt" is null or "expiresAt" > $2) and "userId" in
        (select "userId" from rmheet where id = any($1) and "pinnedAt" is not null and "deletedAt" is null)
        order by "pinnedAt" asc, id asc"#;
    let args: [&dyn Arg; 2] = [&ids, &At::now()];
    let mut seen: HashMap<String, u32> = HashMap::new();
    for row in dev.db.all("v1.posts.pins", sql, &args).await? {
        let place = seen.entry(row.try_get(1)?).or_default();
        *place += 1;
        order.insert(row.try_get(0)?, *place);
    }
    Ok(order)
}

async fn own_posts(dev: Dev) -> Result<Reply, Fail> {
    let page = page_of(&dev);
    let mut sql = Sql::new(&format!(r#"select {POST}, p.audience::text as audience from rmheet p"#));
    let me = sql.arg(dev.user_id.clone());
    sql.push(&format!(r#" where p."userId" = {me} and p."deletedAt" is null"#));
    newest(&mut sql, r#"p."createdAt""#, "p.id", &page)?;
    let rows = sql.all(&dev.db, "v1.posts.own").await?;
    let mut data = rows
        .iter()
        .map(|row| Ok(Post { audience: Some(row.try_get("audience")?), ..post(row, false)? }))
        .collect::<Result<Vec<_>, Fail>>()?;
    let ids: Vec<String> = data.iter().map(|post| post.id.clone()).collect();
    let order = pinned_order(&dev, &ids).await?;
    for post in &mut data {
        post.pinned_order = Some(order.get(&post.id).copied());
    }
    dev.json(&Paged { data, next_cursor: next(&page, &rows, "created")? })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bookmarked {
    #[serde(flatten)]
    post: Post,
    bookmarked_at: At,
}

/// `sinceParam`: absent when blank, else an instant of at most 40 characters.
fn since(text: Option<&str>) -> Result<Option<At>, &'static str> {
    let Some(text) = text.filter(|text| !text.is_empty()) else { return Ok(None) };
    if js::points(text) > 40 {
        return Err("Too big: expected string to have <=40 characters");
    }
    At::parse(text).map(Some).ok_or("Not an ISO 8601 date and time.")
}

async fn bookmarks(dev: Dev) -> Result<Reply, Fail> {
    let page = page_of(&dev);
    let since = match since(dev.query().first("since")) {
        Ok(since) => since,
        Err(why) => return Ok(dev.error_as("invalid_request", why, 400)),
    };
    let mut sql = Sql::new(r#"select "createdAt", "entityId" from saved_item"#);
    let me = sql.arg(dev.user_id.clone());
    sql.push(&format!(r#" where "userId" = {me} and "entityType" = 'rmhark'"#));
    if let Some(since) = since {
        let since = sql.arg(since);
        sql.push(&format!(r#" and "createdAt" > {since}"#));
    }
    newest(&mut sql, r#""createdAt""#, "id", &page)?;
    let saved = sql.all(&dev.db, "v1.bookmarks.saved").await?;
    let ids = saved.iter().map(|row| row.try_get(1)).collect::<Result<Vec<String>, _>>()?;

    // A bookmark is no right to read: the post must still be the caller's to see, and a priced one paid for.
    let mut posts: HashMap<String, Post> = HashMap::new();
    if !ids.is_empty() {
        let mut sql = Sql::new(&public_from());
        let (ids, me) = (sql.arg(ids.clone()), sql.arg(dev.user_id.clone()));
        sql.push(&format!(
            r#" and p.id = any({ids}) and not (coalesce(p."unlockPrice", 0) > 0 and p."userId" <> {me}
            and not exists (select 1 from post_unlock k where k."rmheetId" = p.id and k."userId" = {me}))"#
        ));
        visible::posts(&dev, &mut sql, "p", Some(&dev.user_id), false).await?;
        for row in sql.all(&dev.db, "v1.bookmarks.posts").await? {
            let post = public_post(&row, &dev.user_id)?;
            posts.insert(post.id.clone(), post);
        }
    }
    let mut data = Vec::new();
    for (row, id) in saved.iter().zip(&ids) {
        if let Some(post) = posts.remove(id) {
            data.push(Bookmarked { post, bookmarked_at: row.try_get(0)? });
        }
    }
    dev.json(&Paged { data, next_cursor: next(&page, &saved, "createdAt")? })
}

/// A page of the follow edges at one end, newest first (`followCursorWhere`, `FOLLOW_ORDER_BY`). `of` is whose edges,
/// `other` which end is shown.
async fn edges(
    dev: &Dev,
    of: &str,
    other: &str,
    owner: &str,
    page: &Page,
) -> Result<(Vec<Author>, Option<String>), Fail> {
    let mut sql = Sql::new(&format!(
        r#"select f.id as edge_id, f."createdAt" as made, {AUTHOR} from follow f
        join "user" u on u.id = f."{other}" left join user_profile up on up."userId" = u.id"#
    ));
    let owner = sql.arg(owner.to_owned());
    sql.push(&format!(r#" where f."{of}" = {owner}"#));
    // `parseFollowCursor`: `<iso>_<id>`, the bare time still taken, and no filter for what is no date.
    if let Some(cursor) = &page.cursor {
        let (iso, id) = cursor.split_once('_').map_or((cursor.as_str(), None), |(iso, id)| (iso, Some(id)));
        if let Some(made) = At::parse(iso) {
            let made = sql.arg(made);
            match id.filter(|id| !id.is_empty()) {
                Some(id) => {
                    let id = sql.arg(id.to_owned());
                    sql.push(&format!(r#" and (f."createdAt" < {made} or (f."createdAt" = {made} and f.id < {id}))"#));
                }
                None => {
                    sql.push(&format!(r#" and f."createdAt" < {made}"#));
                }
            }
        }
    }
    let limit = sql.arg(page.limit);
    sql.push(&format!(r#" order by f."createdAt" desc, f.id desc limit {limit}"#));
    let rows = sql.all(&dev.db, "v1.follows").await?;
    let next = match rows.last() {
        Some(last) if page.full(rows.len()) => {
            let (id, made): (String, At) = (last.try_get("edge_id")?, last.try_get("made")?);
            Some(format!("{made}_{id}"))
        }
        _ => None,
    };
    Ok((rows.iter().map(author).collect::<Result<_, _>>()?, next))
}

async fn my_followers(dev: Dev) -> Result<Reply, Fail> {
    let (data, next_cursor) = edges(&dev, "followingId", "followerId", &dev.user_id, &page_of(&dev)).await?;
    dev.json(&Paged { data, next_cursor })
}

async fn my_following(dev: Dev) -> Result<Reply, Fail> {
    let (data, next_cursor) = edges(&dev, "followerId", "followingId", &dev.user_id, &page_of(&dev)).await?;
    dev.json(&Paged { data, next_cursor })
}

/// The member a handle names, unless they are gone, banned or leaving (`isHiddenAccount`): then nobody.
async fn visible_member(dev: &Dev) -> Result<Option<String>, Fail> {
    let handle = dev.param("handle");
    let handle = handle.strip_prefix('@').unwrap_or(handle);
    let sql = r#"select id, "banReason", "bannedUntil", "deletionScheduledAt" from "user" where handle = $1"#;
    let Some(row) = dev.db.one("v1.users.byHandle", sql, &[&handle]).await? else { return Ok(None) };
    let id: String = row.try_get(0)?;
    let reason: Option<&str> = row.try_get(1)?;
    let gone = reason == Some("account_deleted")
        || id == "deleted-user"
        || row.try_get::<_, Option<At>>(3)?.is_some()
        || row.try_get::<_, Option<At>>(2)?.is_some_and(|until| until > At::now());
    Ok((!gone).then_some(id))
}

/// Whether a block stands between the key's owner and `member`, either way.
async fn blocked(dev: &Dev, member: &str) -> Result<bool, Fail> {
    Ok(member != dev.user_id && visible::blocked(dev, Some(&dev.user_id)).await?.iter().any(|id| id == member))
}

fn no_such_user(dev: &Dev) -> Reply {
    dev.error_as("not_found", "User not found.", 404)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    bio: Option<String>,
    location: Option<String>,
    website: Option<String>,
    created_at: At,
    stats: ProfileStats,
}

#[derive(Serialize)]
struct ProfileStats {
    followers: i64,
    following: i64,
    posts: i64,
    level: f64,
}

async fn count(dev: &Dev, name: &'static str, sql: &str, of: &str) -> Result<i64, Fail> {
    Ok(match dev.db.one(name, sql, &[&of]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    })
}

async fn user(dev: Dev) -> Result<Reply, Fail> {
    let Some(id) = visible_member(&dev).await? else { return Ok(no_such_user(&dev)) };
    if blocked(&dev, &id).await? {
        return Ok(no_such_user(&dev));
    }
    let sql = format!(
        r#"select {AUTHOR}, u."createdAt" as made, up.bio, up.location, up.website, coalesce(up.xp, 0) as xp
        from {AUTHORED} where u.id = $1"#
    );
    let Some(row) = dev.db.one("v1.users.profile", &sql, &[&id]).await? else { return Ok(no_such_user(&dev)) };
    let (followers, following, posts) = tokio::try_join!(
        count(&dev, "v1.users.followers", r#"select count(*) from follow where "followingId" = $1"#, &id),
        count(&dev, "v1.users.following", r#"select count(*) from follow where "followerId" = $1"#, &id),
        count(
            &dev,
            "v1.users.posts",
            r#"select count(*) from rmheet where "userId" = $1 and "deletedAt" is null and audience = 'PUBLIC'"#,
            &id
        ),
    )?;
    let Author { id, name, handle, image } = author(&row)?;
    let xp: i32 = row.try_get("xp")?;
    let level = if xp <= 0 { 0.0 } else { (f64::from(xp) / 100.0).sqrt().floor() };
    dev.json(&Profile {
        id,
        name,
        handle,
        image,
        bio: row.try_get("bio")?,
        location: row.try_get("location")?,
        website: row.try_get("website")?,
        created_at: row.try_get("made")?,
        stats: ProfileStats { followers, following, posts, level },
    })
}

/// `canSeeFollowLists`, for a key's owner: a setting nobody knows lets nobody but the member and admins in.
async fn sees_lists(dev: &Dev, owner: &str) -> Result<bool, Fail> {
    let viewer = dev.user_id.as_str();
    if viewer == owner {
        return Ok(true);
    }
    let sql = r#"select "followListVisibility"::text from user_profile where "userId" = $1"#;
    let row = dev.db.one("v1.follows.visibility", sql, &[&owner]).await?;
    let setting: Option<String> = row.map(|row| row.try_get(0)).transpose()?.flatten();
    let setting = setting.as_deref().unwrap_or("everyone");
    if setting == "everyone" {
        return Ok(true);
    }
    let sql = r#"select coalesce((select "isAdmin" from "user" where id = $1), false),
        exists (select 1 from follow where "followerId" = $1 and "followingId" = $2)
        and exists (select 1 from follow where "followerId" = $2 and "followingId" = $1)"#;
    let args: [&dyn Arg; 2] = [&viewer, &owner];
    let Some(row) = dev.db.one("v1.follows.may", sql, &args).await? else { return Ok(false) };
    Ok(row.try_get(0)? || (setting == "mutuals" && row.try_get(1)?))
}

/// Another member's followers or those they follow, without whom a block stands between.
async fn list_of(dev: Dev, of: &str, other: &str) -> Result<Reply, Fail> {
    let Some(owner) = visible_member(&dev).await? else { return Ok(no_such_user(&dev)) };
    if !sees_lists(&dev, &owner).await? {
        return Ok(dev.error_as("list_private", "This member keeps this list private.", 403));
    }
    let (all, next_cursor) = edges(&dev, of, other, &owner, &page_of(&dev)).await?;
    let ids: Vec<String> = all.iter().map(|author| author.id.clone()).collect();
    let mut hidden = HashSet::new();
    if !ids.is_empty() {
        let sql = r#"select "blockerId", "blockedId" from user_block
            where ("blockerId" = $1 and "blockedId" = any($2)) or ("blockerId" = any($2) and "blockedId" = $1)"#;
        let args: [&dyn Arg; 2] = [&dev.user_id, &ids];
        for row in dev.db.all("v1.follows.blocked", sql, &args).await? {
            let (blocker, blocked): (String, String) = (row.try_get(0)?, row.try_get(1)?);
            hidden.insert(if blocker == dev.user_id { blocked } else { blocker });
        }
    }
    // The cursor is of the page as read: a dropped account does not end the pages early.
    let data = all.into_iter().filter(|author| !hidden.contains(&author.id)).collect();
    dev.json(&Paged { data, next_cursor })
}

async fn followers(dev: Dev) -> Result<Reply, Fail> {
    list_of(dev, "followingId", "followerId").await
}

async fn following(dev: Dev) -> Result<Reply, Fail> {
    list_of(dev, "followerId", "followingId").await
}

async fn user_posts(dev: Dev) -> Result<Reply, Fail> {
    let Some(id) = visible_member(&dev).await? else { return Ok(no_such_user(&dev)) };
    if blocked(&dev, &id).await? {
        return Ok(no_such_user(&dev));
    }
    let page = page_of(&dev);
    let mut sql = Sql::new(&public_from());
    let owner = sql.arg(id.clone());
    sql.push(&format!(r#" and p."userId" = {owner} and p.audience = 'PUBLIC' and p."communityId" is null"#));
    // A priced post is for its author and for whoever unlocked it.
    if id != dev.user_id {
        let me = sql.arg(dev.user_id.clone());
        sql.push(&format!(
            r#" and (p."unlockPrice" is null or p."unlockPrice" <= 0
            or exists (select 1 from post_unlock k where k."rmheetId" = p.id and k."userId" = {me}))"#
        ));
    }
    newest(&mut sql, r#"p."createdAt""#, "p.id", &page)?;
    let rows = sql.all(&dev.db, "v1.users.ownPosts").await?;
    let data = rows.iter().map(|row| public_post(row, &dev.user_id)).collect::<Result<_, _>>()?;
    dev.json(&Paged { data, next_cursor: next(&page, &rows, "created")? })
}

#[derive(Serialize)]
struct Headline {
    slug: String,
    title: String,
    description: String,
    date: String,
    category: String,
    tags: Vec<String>,
    featured: bool,
    image: Option<String>,
}

fn headline(row: &Row) -> Result<Headline, Fail> {
    Ok(Headline {
        slug: row.try_get("slug")?,
        title: row.try_get("title")?,
        description: row.try_get("description")?,
        date: row.try_get("date")?,
        category: row.try_get("category")?,
        tags: row.try_get("tags")?,
        featured: row.try_get("featured")?,
        image: row.try_get("image")?,
    })
}

const HEADLINE: &str = r#"slug, title, description, date, category, coalesce(tags, '{}') as tags, featured, image"#;

async fn news(dev: Dev) -> Result<Reply, Fail> {
    let page = page_of(&dev);
    let mut sql =
        Sql::new(&format!(r#"select {HEADLINE}, "createdAt" from news_article where status::text = 'PUBLISHED'"#));
    if let Some(category) = dev.query().first("category").filter(|category| !category.is_empty()) {
        let category = sql.arg(category.to_owned());
        sql.push(&format!(" and category = {category}"));
    }
    newest(&mut sql, r#""createdAt""#, "id", &page)?;
    let rows = sql.all(&dev.db, "v1.news").await?;
    let data = rows.iter().map(headline).collect::<Result<_, _>>()?;
    dev.json(&Paged { data, next_cursor: next(&page, &rows, "createdAt")? })
}

#[derive(Serialize)]
struct Article {
    slug: String,
    title: String,
    description: String,
    date: String,
    category: String,
    tags: Vec<String>,
    featured: bool,
    content: String,
    image: Option<String>,
    source: Source,
}

#[derive(Serialize)]
struct Source {
    title: String,
    url: String,
    publisher: String,
    date: Option<String>,
}

async fn article(dev: Dev) -> Result<Reply, Fail> {
    let sql = format!(
        r#"select {HEADLINE}, content, status::text as status, "sourceTitle", "sourceUrl", "sourcePublisher",
        "sourceDate" from news_article where slug = $1"#
    );
    let row = dev.db.one("v1.news.article", &sql, &[&dev.param("slug")]).await?;
    let Some(row) = row else { return Ok(dev.error_as("not_found", "News article not found.", 404)) };
    if row.try_get::<_, &str>("status")? != "PUBLISHED" {
        return Ok(dev.error_as("not_found", "News article not found.", 404));
    }
    let Headline { slug, title, description, date, category, tags, featured, image } = headline(&row)?;
    let source = Source {
        title: row.try_get("sourceTitle")?,
        url: row.try_get("sourceUrl")?,
        publisher: row.try_get("sourcePublisher")?,
        date: row.try_get("sourceDate")?,
    };
    let content = row.try_get("content")?;
    dev.json(&Article { slug, title, description, date, category, tags, featured, content, image, source })
}

#[derive(Serialize)]
struct LogLine {
    slug: String,
    title: String,
    description: String,
    date: String,
    tags: Vec<String>,
    image: Option<String>,
}

/// `publishedLogWhere`: what the public reads, and no business newsroom's own.
const PUBLISHED: &str = r#"status = 'published' and "newsroomOnly" = false and "publishedAt" <= "#;
const LOG: &str = r#"slug, title, description, date, coalesce(tags, '{}') as tags, image"#;

fn log_line(row: &Row) -> Result<LogLine, Fail> {
    Ok(LogLine {
        slug: row.try_get("slug")?,
        title: row.try_get("title")?,
        description: row.try_get("description")?,
        date: row.try_get("date")?,
        tags: row.try_get("tags")?,
        image: row.try_get("image")?,
    })
}

async fn blog(dev: Dev) -> Result<Reply, Fail> {
    let page = page_of(&dev);
    let mut sql = Sql::new(&format!(r#"select {LOG}, "publishedAt" from blog_post where {PUBLISHED}"#));
    let now = sql.arg(At::now());
    sql.push(&now);
    newest(&mut sql, r#""publishedAt""#, "id", &page)?;
    let rows = sql.all(&dev.db, "v1.blog").await?;
    let data = rows.iter().map(log_line).collect::<Result<_, _>>()?;
    dev.json(&Paged { data, next_cursor: next(&page, &rows, "publishedAt")? })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Log {
    slug: String,
    title: String,
    description: String,
    date: String,
    tags: Vec<String>,
    image: Option<String>,
    content: String,
    created_at: At,
    updated_at: At,
}

async fn log(dev: Dev) -> Result<Reply, Fail> {
    let sql = format!(
        r#"select {LOG}, content, "createdAt", "updatedAt" from blog_post where slug = $1 and {PUBLISHED}$2 limit 1"#
    );
    let slug = dev.param("slug").to_owned();
    let args: [&dyn Arg; 2] = [&slug, &At::now()];
    let Some(row) = dev.db.one("v1.blog.post", &sql, &args).await? else {
        return Ok(dev.error_as("not_found", "Blog post not found.", 404));
    };
    let LogLine { slug, title, description, date, tags, image } = log_line(&row)?;
    let (content, created_at, updated_at) =
        (row.try_get("content")?, row.try_get("createdAt")?, row.try_get("updatedAt")?);
    dev.json(&Log { slug, title, description, date, tags, image, content, created_at, updated_at })
}

#[derive(Serialize)]
struct Category {
    slug: String,
    name: String,
}

#[derive(Serialize)]
struct Counted {
    likes: i32,
    comments: i32,
    views: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    slug: String,
    title: String,
    description: Option<String>,
    thumbnail_url: Option<String>,
    author: Author,
    technologies: Json,
    tags: Vec<String>,
    category: Option<Category>,
    price: Option<i32>,
    metrics: Counted,
    published_at: Option<At>,
}

const BUILD: &str = r#"b.id as build_id, b."userId" as owner, b.slug, b.title, b.description, b."thumbnailUrl",
    b.technologies, b.price, b."likeCount", b."commentCount", b."viewCount", b."publishedAt" as published,
    c.slug as category_slug, c.name as category_name,
    array(select t.name::text from build_tag t where t."buildId" = b.id) as tag_names"#;
const BUILT: &str = r#"user_build b join "user" u on u.id = b."userId" left join user_profile up
    on up."userId" = u.id left join build_category c on c.id = b."categoryId""#;

fn category(row: &Row) -> Result<Option<Category>, Fail> {
    let slug: Option<String> = row.try_get("category_slug")?;
    let name: Option<String> = row.try_get("category_name")?;
    Ok(slug.zip(name).map(|(slug, name)| Category { slug, name }))
}

fn counted(row: &Row) -> Result<Counted, Fail> {
    Ok(Counted {
        likes: row.try_get("likeCount")?,
        comments: row.try_get("commentCount")?,
        views: row.try_get("viewCount")?,
    })
}

fn technologies(row: &Row) -> Result<Json, Fail> {
    Ok(row.try_get::<_, Option<Json>>("technologies")?.unwrap_or_default())
}

async fn builds(dev: Dev) -> Result<Reply, Fail> {
    let page = page_of(&dev);
    let mut sql = Sql::new(&format!(
        r#"select {BUILD}, {AUTHOR} from {BUILT} where b.visibility::text = 'PUBLIC' and b."publishedAt" is not null"#
    ));
    if let Some(category) = dev.query().first("category").filter(|category| !category.is_empty()) {
        let category = sql.arg(category.to_owned());
        sql.push(&format!(" and c.slug = {category}"));
    }
    newest(&mut sql, r#"b."publishedAt""#, "b.id", &page)?;
    let rows = sql.all(&dev.db, "v1.builds").await?;
    let data = rows
        .iter()
        .map(|row| {
            Ok(Listed {
                slug: row.try_get("slug")?,
                title: row.try_get("title")?,
                description: row.try_get("description")?,
                thumbnail_url: row.try_get("thumbnailUrl")?,
                author: author(row)?,
                technologies: technologies(row)?,
                tags: row.try_get("tag_names")?,
                category: category(row)?,
                price: row.try_get("price")?,
                metrics: counted(row)?,
                published_at: row.try_get("published")?,
            })
        })
        .collect::<Result<_, Fail>>()?;
    dev.json(&Paged { data, next_cursor: next(&page, &rows, "published")? })
}

#[derive(Serialize)]
struct Screenshot {
    url: String,
    width: i32,
    height: i32,
    description: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Version {
    version: String,
    changelog: Option<String>,
    created_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Release {
    version: String,
    changelog: Option<String>,
    commit_hash: Option<String>,
    created_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Build {
    slug: String,
    title: String,
    description: Option<String>,
    readme: Option<String>,
    repo_url: Option<String>,
    demo_url: Option<String>,
    locked: bool,
    unlocked: bool,
    thumbnail_url: Option<String>,
    thumbnail_alt: Option<String>,
    screenshots: Vec<Screenshot>,
    author: Author,
    technologies: Json,
    tags: Vec<String>,
    category: Option<Category>,
    price: Option<i32>,
    metrics: Counted,
    versions: Vec<Version>,
    releases: Vec<Release>,
    created_at: At,
    published_at: Option<At>,
}

async fn build(dev: Dev) -> Result<Reply, Fail> {
    let sql = format!(
        r#"select {BUILD}, {AUTHOR}, b.readme, b."repoUrl", b."demoUrl", b."thumbnailAlt",
        b.visibility::text as visibility, b."createdAt" as made from {BUILT} where b.slug = $1"#
    );
    let slug = dev.param("slug").to_owned();
    let missing = || dev.error_as("not_found", "Build not found.", 404);
    let Some(row) = dev.db.one("v1.builds.one", &sql, &[&slug]).await? else { return Ok(missing()) };
    if row.try_get::<_, &str>("visibility")? != "PUBLIC" {
        return Ok(missing());
    }
    let (id, owner): (String, String) = (row.try_get("build_id")?, row.try_get("owner")?);
    // A paid build's readme, repo and demo are what an unlock buys.
    let price: Option<i32> = row.try_get("price")?;
    let mut locked = price.unwrap_or(0) > 0 && owner != dev.user_id;
    if locked {
        let sql = r#"select id from build_unlock where "userId" = $1 and "buildId" = $2"#;
        let args: [&dyn Arg; 2] = [&dev.user_id, &id];
        locked = dev.db.one("v1.builds.unlock", sql, &args).await?.is_none();
    }
    let shots = r#"select url, width, height, description from build_screenshot where "buildId" = $1
        order by position asc, id asc"#;
    let versions = r#"select version, changelog, "commitHash", "createdAt" from build_version where "buildId" = $1
        order by "createdAt" desc, id desc limit 20"#;
    let args: [&dyn Arg; 1] = [&id];
    let (shots, versions) = tokio::try_join!(
        dev.db.all("v1.builds.screenshots", shots, &args),
        dev.db.all("v1.builds.versions", versions, &args),
    )?;
    let screenshots = shots
        .iter()
        .map(|row| {
            Ok(Screenshot {
                url: row.try_get(0)?,
                width: row.try_get(1)?,
                height: row.try_get(2)?,
                description: row.try_get(3)?,
            })
        })
        .collect::<Result<_, Fail>>()?;
    let releases = versions
        .iter()
        .map(|row| {
            Ok(Release {
                version: row.try_get(0)?,
                changelog: row.try_get(1)?,
                commit_hash: row.try_get(2)?,
                created_at: row.try_get(3)?,
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    let open = |name: &str| -> Result<Option<String>, Fail> { Ok(if locked { None } else { row.try_get(name)? }) };
    dev.json(&Build {
        slug: row.try_get("slug")?,
        title: row.try_get("title")?,
        description: row.try_get("description")?,
        readme: open("readme")?,
        repo_url: open("repoUrl")?,
        demo_url: open("demoUrl")?,
        locked,
        unlocked: !locked,
        thumbnail_url: row.try_get("thumbnailUrl")?,
        thumbnail_alt: row.try_get("thumbnailAlt")?,
        screenshots,
        author: author(&row)?,
        technologies: technologies(&row)?,
        tags: row.try_get("tag_names")?,
        category: category(&row)?,
        price,
        metrics: counted(&row)?,
        versions: releases
            .iter()
            .map(|release| Version {
                version: release.version.clone(),
                changelog: release.changelog.clone(),
                created_at: release.created_at,
            })
            .collect(),
        releases,
        created_at: row.try_get("made")?,
        published_at: row.try_get("published")?,
    })
}

#[derive(Serialize)]
struct Saved {
    bookmarked: bool,
}

/// `setBookmark(userId, postId, false)`: the save and, with it, a tombstone for whoever syncs. A bookmark that is not
/// there is left as it is. Adding one stays Node's: it queues progress and webhooks.
async fn unbookmark(dev: Dev) -> Result<Reply, Fail> {
    let post = dev.param("id").to_owned();
    let sql = r#"select id from saved_item where "userId" = $1 and "entityType" = 'rmhark' and "entityId" = $2"#;
    let args: [&dyn Arg; 2] = [&dev.user_id, &post];
    if let Some(row) = dev.db.one("v1.bookmarks.find", sql, &args).await? {
        let id: String = row.try_get(0)?;
        let tx = dev.db.begin().await?;
        let delete = r#"delete from saved_item where id = $1 and "userId" = $2 returning id"#;
        let gone = tx.all("v1.bookmarks.delete", delete, &[&id, &dev.user_id]).await?;
        if !gone.is_empty() {
            let insert = r#"insert into sync_tombstone ("userId", kind, "entityId", "deletedAt")
                values ($1, 'bookmark', $2, $3)"#;
            let args: [&dyn Arg; 3] = [&dev.user_id, &post, &At::now()];
            tx.all("v1.bookmarks.tombstone", insert, &args).await?;
        }
        tx.commit().await?;
    }
    dev.json(&Saved { bookmarked: false })
}
