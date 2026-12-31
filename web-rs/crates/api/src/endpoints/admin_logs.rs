//! The desk's Logs (`lib/admin/api/admin.blog.server.ts`, `lib/blog/publication.ts`): the list, one in any state, and a
//! save with its change of state, its announcement and its saved version.

use std::time::Duration;

use bytes::Bytes;
use http::{Method, Request, header};
use http_body_util::Full;
use serde::Serialize;

use super::admin::log_action;
use super::saves::is_datetime;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, DAY, Json};
use crate::limit::{READ, WRITE};
use crate::reply::Reply;
use crate::valid::{No, array, boolean, object, one_of, text};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/blog", logs).limit(READ),
        endpoint(Method::POST, "/api/admin/blog", save).limit(WRITE.by_member()).most_body(8 * 1024 * 1024),
    ]
    .into_iter()
    .map(|endpoint| endpoint.for_whom(Who::Admin))
    .collect()
}

/// `invalidateLogCaches`.
pub(super) async fn drop_log_caches(ctx: &Ctx) {
    ctx.cache.drop_key("sitewide-announcement:current").await;
    ctx.cache.drop_tag("home-updates").await;
    ctx.cache.drop_key("sidebar:blogPosts").await;
    ctx.cache.drop_key("blog:rss").await;
    ctx.cache.drop_prefix("feed:announcements:").await;
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    slug: String,
    title: String,
    date: String,
    status: &'static str,
    publish_at: Option<At>,
    published_at: Option<At>,
    announcement: bool,
    business: String,
    newsroom_only: bool,
}

#[derive(Serialize)]
struct List {
    posts: Vec<Listed>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Log {
    id: String,
    slug: String,
    title: String,
    date: String,
    description: String,
    image: Option<String>,
    tags: Vec<String>,
    content: String,
    announcement: bool,
    business: String,
    announced_at: Option<At>,
    announcement_expires_at: Option<At>,
    announcement_emailed_at: Option<At>,
    announcement_no_email: bool,
    announcement_post_id: Option<String>,
    newsroom_only: bool,
    status: String,
    publish_at: Option<At>,
    published_at: Option<At>,
    updated_by_id: Option<String>,
    created_at: At,
    updated_at: At,
}

#[derive(Serialize)]
struct One {
    post: Log,
}

fn unkept<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

async fn logs(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let Some(slug) = query.first("slug") else {
        let sql = r#"select slug, title, date, status::text, "publishAt", "publishedAt", announcement, business,
            "newsroomOnly" from blog_post order by "createdAt" desc, id desc"#;
        let mut posts = Vec::new();
        for row in ctx.db.all("blogPost.admin", sql, &[]).await? {
            let status = match row.try_get::<_, &str>(3)? {
                "scheduled" => "scheduled",
                "draft" => "draft",
                _ => "published",
            };
            posts.push(Listed {
                slug: row.try_get(0)?,
                title: row.try_get(1)?,
                date: row.try_get(2)?,
                status,
                publish_at: row.try_get(4)?,
                published_at: row.try_get(5)?,
                announcement: row.try_get(6)?,
                business: row.try_get(7)?,
                newsroom_only: row.try_get(8)?,
            });
        }
        return unkept(&List { posts });
    };
    let sql = r#"select id, slug, title, date, description, image, coalesce(tags, '{}'), content, announcement,
        business, "announcedAt", "announcementExpiresAt", "announcementEmailedAt", "announcementNoEmail",
        "announcementPostId", "newsroomOnly", status::text, "publishAt", "publishedAt", "updatedById", "createdAt",
        "updatedAt" from blog_post where slug = $1"#;
    let Some(row) = ctx.db.one("blogPost.forAdmin", sql, &[&slug.to_owned()]).await? else {
        return Ok(Reply::error(404, "Post not found"));
    };
    unkept(&One {
        post: Log {
            id: row.try_get(0)?,
            slug: row.try_get(1)?,
            title: row.try_get(2)?,
            date: row.try_get(3)?,
            description: row.try_get(4)?,
            image: row.try_get(5)?,
            tags: row.try_get(6)?,
            content: row.try_get(7)?,
            announcement: row.try_get(8)?,
            business: row.try_get(9)?,
            announced_at: row.try_get(10)?,
            announcement_expires_at: row.try_get(11)?,
            announcement_emailed_at: row.try_get(12)?,
            announcement_no_email: row.try_get(13)?,
            announcement_post_id: row.try_get(14)?,
            newsroom_only: row.try_get(15)?,
            status: row.try_get(16)?,
            publish_at: row.try_get(17)?,
            published_at: row.try_get(18)?,
            updated_by_id: row.try_get(19)?,
            created_at: row.try_get(20)?,
            updated_at: row.try_get(21)?,
        },
    })
}

/// `z.string().datetime({ offset: true })`, with seconds.
fn moment(value: &Json) -> Result<At, No> {
    let text = value.as_str().ok_or(No)?;
    let local = text.strip_suffix('Z').or_else(|| {
        let (local, offset) = text.split_at_checked(text.len().checked_sub(6)?)?;
        let shaped = offset.bytes().enumerate().all(|(i, b)| match i {
            0 => b == b'+' || b == b'-',
            3 => b == b':',
            _ => b.is_ascii_digit(),
        });
        shaped.then_some(local)
    });
    let local = local.ok_or(No)?;
    if !is_datetime(&format!("{local}Z")) {
        return Err(No);
    }
    At::parse(text).ok_or(No)
}

struct Save {
    title: String,
    slug: String,
    description: String,
    image: Option<String>,
    date: String,
    tags: Vec<String>,
    content: String,
    is_edit: bool,
    status: &'static str,
    publish_at: Option<At>,
    newsroom_only: bool,
    announcement: bool,
    business: Option<String>,
    expires_at: Option<At>,
}

impl Input for Save {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let slug = fields.must("slug", text(1..=200))?;
        if !slug.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') {
            return Err(Invalid::Body);
        }
        let tags = fields.maybe("tags", |value| match value.as_str() {
            Some(one) if js::points(one) <= 100 => {
                Ok(if js::trim(one).is_empty() { Vec::new() } else { vec![one.to_owned()] })
            }
            Some(_) => Err(No),
            None => Ok(array(0..=50, text(0..=100))(value)?.into_iter().map(str::to_owned).collect()),
        })?;
        let empty = |value: &Json| value.is_null() || value.as_str() == Some("");
        Ok(Save {
            title: fields.must("title", text(1..=300))?.to_owned(),
            slug: slug.to_owned(),
            description: fields.must("description", text(1..=10_000))?.to_owned(),
            image: fields.get("image").filter(|v| !v.is_null()).map(text(0..=2048)).transpose()?.map(str::to_owned),
            date: fields.must("date", text(0..=50))?.to_owned(),
            tags: tags.unwrap_or_default(),
            content: fields.must("content", text(1..=2_000_000))?.to_owned(),
            is_edit: fields.maybe("isEdit", boolean)?.unwrap_or(false),
            status: fields.maybe("status", one_of(&["draft", "scheduled", "published"]))?.unwrap_or("published"),
            publish_at: fields.get("publishAt").filter(|v| !v.is_null()).map(moment).transpose()?,
            newsroom_only: fields.maybe("newsroomOnly", boolean)?.unwrap_or(false),
            announcement: fields.maybe("announcement", boolean)?.unwrap_or(false),
            business: fields.maybe("business", |v| v.as_str().map(str::to_owned).ok_or(No))?,
            expires_at: fields.get("announcementExpiresAt").filter(|v| !empty(v)).map(moment).transpose()?,
        })
    }
}

struct Before {
    id: String,
    announcement: bool,
    announced_at: Option<At>,
    status: String,
    published_at: Option<At>,
    title: String,
    description: String,
    tags: Vec<String>,
    content: String,
}

#[derive(Serialize)]
struct Saved<'a> {
    success: bool,
    slug: &'a str,
    status: &'static str,
}

async fn save(ctx: Ctx, body: Save) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let now = At::now();
    // The business is one of the build's.
    let business = body.business.clone().unwrap_or_else(|| "rmh-studios".to_owned());
    if !ctx.build.businesses.contains(&business) {
        return Ok(Reply::error(400, "Invalid input"));
    }
    if body.newsroom_only {
        if business != "rmh-pmc" {
            return Ok(Reply::error(400, "Only an RMH PMC post can be newsroom only"));
        }
        if body.announcement {
            return Ok(Reply::error(400, "A newsroom-only post cannot be a sitewide announcement"));
        }
    }
    let before = if body.is_edit {
        let sql = r#"select id, announcement, "announcedAt", status::text, "publishedAt", title, description,
            coalesce(tags, '{}'), content from blog_post where slug = $1"#;
        let Some(row) = ctx.db.one("blogPost.before", sql, &[&body.slug]).await? else {
            return Ok(Reply::error(404, "Post not found"));
        };
        Some(Before {
            id: row.try_get(0)?,
            announcement: row.try_get(1)?,
            announced_at: row.try_get(2)?,
            status: row.try_get(3)?,
            published_at: row.try_get(4)?,
            title: row.try_get(5)?,
            description: row.try_get(6)?,
            tags: row.try_get(7)?,
            content: row.try_get(8)?,
        })
    } else {
        None
    };

    // `resolveTransition`.
    let was_live = before.as_ref().is_some_and(|b| b.status != "draft" && b.status != "scheduled");
    let (publish_at, published_at, became) = match body.status {
        "draft" => (None, None, false),
        "scheduled" => {
            let refused = |message| Ok(Reply::error(400, message));
            if was_live {
                return refused("A live Log cannot be scheduled; unpublish it first");
            }
            let Some(at) = body.publish_at else { return refused("Pick a date and time to schedule it") };
            if at.0 < now.0 + 5 * 60_000 {
                return refused("Schedule at least 5 minutes ahead");
            }
            if at.0 > now.0 + 366 * DAY {
                return refused("Schedule within the next year");
            }
            (Some(at), None, false)
        }
        _ => {
            let kept = before.as_ref().filter(|_| was_live).and_then(|b| b.published_at);
            (None, Some(kept.unwrap_or(now)), !was_live)
        }
    };

    // `applyAnnouncementFields`. A Log that goes live announced is announced from that moment.
    let was_on = before.as_ref().is_some_and(|b| b.announcement);
    let announced_now = body.announcement && !was_on;
    let had = if announced_now { Some(now) } else { before.as_ref().and_then(|b| b.announced_at) };
    let goes_live = became && body.announcement;
    let announced_at = if goes_live || (body.announcement && had.is_none()) { Some(now) } else { had };
    let reannounced = announced_now || goes_live;

    let date = if !body.date.is_empty() {
        body.date.clone()
    } else if body.status == "published" {
        let (y, m, d) = now.date();
        format!("{y:04}-{m:02}-{d:02}")
    } else {
        String::new()
    };
    let image = body.image.clone().filter(|image| !image.is_empty());
    let changed = before.as_ref().is_none_or(|b| {
        b.title != body.title || b.description != body.description || b.content != body.content || b.tags != body.tags
    });

    let tx = ctx.db.begin().await?;
    let post = before.as_ref().map_or_else(id::cuid, |b| b.id.clone());
    let sql = if before.is_some() {
        r#"update blog_post set title = $3, description = $4, image = $5, tags = $6, content = $7, "newsroomOnly" = $8,
            date = $9, status = $10, "publishAt" = $11, "publishedAt" = $12, "updatedById" = $13, announcement = $14,
            business = $15, "announcedAt" = $16, "announcementExpiresAt" = $17, "updatedAt" = $18
            where slug = $2 and $1::text is not null returning id"#
    } else {
        r#"insert into blog_post (id, slug, title, description, image, tags, content, "newsroomOnly", date, status,
            "publishAt", "publishedAt", "updatedById", announcement, business, "announcedAt", "announcementExpiresAt",
            "updatedAt") values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18)
            returning id"#
    };
    let args: [&dyn crate::db::Arg; 18] = [
        &post,
        &body.slug,
        &body.title,
        &body.description,
        &image,
        &body.tags,
        &body.content,
        &body.newsroom_only,
        &date,
        &body.status,
        &publish_at,
        &published_at,
        &me,
        &body.announcement,
        &business,
        &announced_at,
        &body.expires_at,
        &now,
    ];
    if let Err(error) = tx.all("blogPost.save", sql, &args).await {
        return if error.is_unique_violation() {
            Ok(Reply::error(409, "A post with this slug already exists"))
        } else {
            Err(error)
        };
    }
    if before.is_some() && reannounced {
        let sql = r#"delete from blog_announcement_seen where "postId" = $1"#;
        tx.all("blogAnnouncementSeen.forget", sql, &[&post]).await?;
    }
    if changed {
        // `saveRevision`: fifty are kept.
        let sql = r#"insert into blog_post_revision ("postId", "authorId", title, description, tags, content)
            values ($1, $2, $3, $4, $5, $6)"#;
        let args: [&dyn crate::db::Arg; 6] = [&post, &me, &body.title, &body.description, &body.tags, &body.content];
        tx.all("blogPostRevision.create", sql, &args).await?;
        let sql = r#"delete from blog_post_revision where id in (select id from blog_post_revision where "postId" = $1
            order by id desc offset 50)"#;
        tx.all("blogPostRevision.prune", sql, &[&post]).await?;
    }
    tx.commit().await?;
    drop_log_caches(&ctx).await;

    let action = if body.is_edit { "blog.edit" } else { "blog.create" };
    let detail = format!("{} ({})", body.title, body.status);
    log_action(&ctx, &me, action, "BlogPost", &body.slug, Some(&detail)).await;
    if body.status == "published" {
        let path = if body.newsroom_only {
            format!("/{business}/newsroom/{}", body.slug)
        } else {
            format!("/blog/{}", body.slug)
        };
        ping_index_now(path);
    }
    Reply::json(&Saved { success: true, slug: &body.slug, status: body.status })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Ping<'a> {
    host: &'a str,
    key: &'a str,
    key_location: String,
    url_list: [String; 1],
}

/// `pingIndexNow`: on its way by itself, and whatever becomes of it is not the save's business.
fn ping_index_now(path: String) {
    let Some(key) = std::env::var("INDEXNOW_KEY").ok().filter(|key| !key.is_empty()) else { return };
    tokio::spawn(async move {
        let ping = Ping {
            host: "rmhstudios.com",
            key: &key,
            key_location: format!("https://rmhstudios.com/{key}.txt"),
            url_list: [format!("https://rmhstudios.com{path}")],
        };
        let Ok(body) = js::stringify(&ping) else { return };
        let request = Request::post("https://api.indexnow.org/indexnow")
            .header("content-type", "application/json; charset=utf-8")
            .body(Full::new(Bytes::from(body)));
        let Ok(request) = request else { return };
        match crate::outbound::send(request, Duration::from_secs(5)).await {
            Ok(answer) if !answer.status().is_success() => eprintln!("IndexNow: {} for 1 url(s)", answer.status()),
            _ => {}
        }
    });
}
