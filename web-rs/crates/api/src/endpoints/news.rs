//! RMH News and its stories (`lib/news.ts`, `lib/news-wire`, `lib/reading/stories.server.ts`).

use http::Method;
use serde::{Deserialize, Serialize};
use tokio_postgres::Row;

use super::reading::{Term, glossary};
use crate::cache::Keep;
use crate::db::{Arg, Sql};
use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, LIVE_LIST, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Cut};
use crate::limit::{READ, WRITE};
use crate::reply::{Json, Reply};

pub(super) const CATEGORIES: [&str; 12] = [
    "World",
    "Politics",
    "Business",
    "Technology",
    "AI",
    "Science",
    "Space",
    "Health",
    "Climate",
    "Gaming",
    "Entertainment",
    "Sports",
];
const PAGE_SIZE: i64 = 30;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/release-notes", release_notes)
            .for_whom(Who::Unasked)
            .limit(READ)
            .cached(Cached::public(60).shared(300).stale(600))
            .not_micro(),
        endpoint(Method::GET, "/api/news/stories/$slug/follow", story_followed).limit(READ),
        endpoint(Method::PUT, "/api/news/stories/$slug/follow", follow_story).limit(WRITE),
        endpoint(Method::DELETE, "/api/news/stories/$slug/follow", unfollow_story).limit(WRITE),
        endpoint(Method::GET, "/api/news/front", front).for_whom(Who::Unasked).limit(READ).cached(LIVE_LIST),
        endpoint(Method::GET, "/api/news/article/$slug", article).for_whom(Who::Anybody).limit(READ).not_micro(),
        endpoint(Method::GET, "/api/news/stories", stories).for_whom(Who::Unasked).limit(READ).cached(LIVE_LIST),
        endpoint(Method::GET, "/api/news/stories/$slug", story).for_whom(Who::Unasked).limit(READ).cached(LIVE_LIST),
        endpoint(Method::GET, "/api/news/discussion", discussed).for_whom(Who::Anybody).limit(READ).not_micro(),
    ]
}

struct Search {
    category: Option<&'static str>,
    q: Option<String>,
    page: i64,
}

impl Input for Search {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Search {
            category: given.query.one_of("category", &CATEGORIES)?,
            q: given.query.trimmed("q", 0..=100)?.filter(|q| !q.is_empty()).map(str::to_owned),
            page: given.query.integer("page", 1..=50)?.unwrap_or(1),
        })
    }
}

/// A headline, as the front page draws it.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Headline {
    slug: String,
    title: String,
    description: String,
    category: String,
    image: Option<String>,
    source_publisher: String,
    published_at: At,
}

impl Headline {
    fn read(row: &Row) -> Result<Headline, Fail> {
        Ok(Headline {
            slug: row.try_get(0)?,
            title: row.try_get(1)?,
            description: row.try_get(2)?,
            category: row.try_get(3)?,
            image: row.try_get(4)?,
            source_publisher: row.try_get(5)?,
            published_at: row.try_get(6)?,
        })
    }
}

#[derive(Serialize, Deserialize)]
struct Found {
    items: Vec<Headline>,
    total: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Front {
    #[serde(flatten)]
    found: std::sync::Arc<Found>,
    page: i64,
    page_size: i64,
}

async fn front(ctx: Ctx, search: Search) -> Result<Json<Front>, Fail> {
    let found = if search.q.is_some() {
        // Any words make a key, and each is asked for once.
        find(&ctx, &search).await?.into()
    } else {
        let key = format!("news:front:{}:{}", search.category.unwrap_or("all"), search.page);
        // An ingest drops the tag.
        ctx.cache.get(&key, Keep::ms(60_000).tagged(&["news-front"]), async || find(&ctx, &search).await).await?
    };
    Ok(Json(Front { found, page: search.page, page_size: PAGE_SIZE }))
}

async fn find(ctx: &Ctx, search: &Search) -> Result<Found, Fail> {
    let filter = |select: &str| {
        let mut sql = Sql::new(select);
        sql.push(r#" from news_article where status = 'PUBLISHED'"#);
        if let Some(category) = search.category {
            let category = sql.arg(category);
            sql.push(&format!(" and category = {category}"));
        }
        let words = search.q.as_deref().unwrap_or_default().split(js::is_space).filter(|word| !word.is_empty());
        for word in words.take(6) {
            let word = sql.arg(format!("%{word}%"));
            sql.push(&format!(
                r#" and (title ilike {word} or description ilike {word} or "sourcePublisher" ilike {word})"#
            ));
        }
        sql
    };
    let mut items = filter(r#"select slug, title, description, category, image, "sourcePublisher", "publishedAt""#);
    let (most, skip) = (items.arg(PAGE_SIZE), items.arg((search.page - 1) * PAGE_SIZE));
    items.push(&format!(r#" order by "publishedAt" desc, id desc limit {most} offset {skip}"#));
    let count = filter("select count(*)");
    let (items, count) =
        tokio::try_join!(items.all(&ctx.read, "newsArticle.front"), count.one(&ctx.read, "newsArticle.count"),)?;
    let items = items.iter().map(Headline::read).collect::<Result<_, Fail>>()?;
    let total = count.ok_or_else(|| Fail::broke("nothing was counted"))?.try_get(0)?;
    Ok(Found { items, total })
}

/// What an article's page draws (`NewsArticlePage`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Article {
    origin: String,
    /// The story and the words it explains. Empty for an article off the wire.
    content: String,
    glossary: Vec<Term>,
    source_title: String,
    date: String,
    title: String,
    description: String,
    category: String,
    image: Option<String>,
    source_url: String,
    source_publisher: String,
    published_at: At,
    summary: Option<Summary>,
    story: Option<Part>,
    related: Vec<Headline>,
    discussion: Discussion,
}

/// The story an article is part of.
#[derive(Serialize)]
struct Part {
    slug: String,
    title: String,
    count: i64,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Discussion {
    post_id: Option<String>,
    post_href: Option<String>,
    comment_count: i32,
    repost_count: i32,
    like_count: i32,
    reposted: bool,
    closed: bool,
}

#[derive(Serialize)]
pub(super) struct Summary {
    tldr: Cut,
    points: Vec<Cut>,
}

impl Summary {
    /// `parseStoredSummary`. None for text that is no summary, and for `''`, which says there was nothing to sum up.
    pub(super) fn read(stored: &str) -> Result<Option<Summary>, Fail> {
        // Half a character, `\ud83d`, goes out of Node as it came.
        if stored.contains("\\ud") {
            return Err(Fail::Node);
        }
        let Some(stored) = js::Json::parse(stored.as_bytes()) else { return Ok(None) };
        let (tldr, points) = (stored.get("tldr"), stored.get("points"));
        let (Some(tldr), Some(points)) = (tldr.and_then(js::Json::as_str), points.and_then(js::Json::as_array)) else {
            return Ok(None);
        };
        let tldr = js::one_line(tldr);
        let points: Vec<String> = points.iter().filter_map(js::Json::as_str).map(js::one_line).collect();
        let points: Vec<&String> = points.iter().filter(|point| !point.is_empty()).take(6).collect();
        if tldr.is_empty() || points.is_empty() {
            return Ok(None);
        }
        let points = points.into_iter().map(|point| Cut::at(point, 320)).collect::<Result<_, _>>()?;
        Ok(Some(Summary { tldr: Cut::at(&tldr, 360)?, points }))
    }
}

/// A published article. One that is not is an admin's to look at, and nobody else hears that it is there.
async fn article(ctx: Ctx, (): ()) -> Result<Json<Article>, Fail> {
    let slug = ctx.param("slug");
    let sql = r#"select title, description, category, image, "sourceUrl", "sourcePublisher", "publishedAt", summary, "postId",
            origin::text, content, "sourceTitle", date
        from news_article where slug = $1 and (status = 'PUBLISHED' or $2)"#;
    let row = ctx.db.one("newsArticle.page", sql, &[&slug, &ctx.is_admin()]).await?;
    let row = row.ok_or_else(|| Reply::error(404, "Not found"))?;
    let (category, summary): (String, Option<String>) = (row.try_get(2)?, row.try_get(7)?);
    let part = r#"select s.slug, s.title, (select count(*) from news_story_article o where o."storyId" = s.id)
        from news_story_article l join news_story s on s.id = l."storyId" where l."articleSlug" = $1"#;
    let related = r#"select slug, title, description, category, image, "sourcePublisher", "publishedAt" from news_article
        where status = 'PUBLISHED' and category = $1 and slug <> $2 order by "publishedAt" desc, id desc limit 5"#;
    let origin: String = row.try_get(9)?;
    let is_written = origin != "WIRE";
    let glossary = async { if is_written { glossary(&ctx).await } else { Ok(Vec::new()) } };
    let args: [&dyn Arg; 2] = [&category, &slug];
    let (part, related, discussion, glossary) = tokio::try_join!(
        ctx.db.one("newsStory.ofArticle", part, &args[1..]),
        ctx.read.all("newsArticle.related", related, &args),
        discussion(&ctx, row.try_get(8)?),
        glossary,
    )?;
    let part =
        part.map(|row| Ok::<_, Fail>(Part { slug: row.try_get(0)?, title: row.try_get(1)?, count: row.try_get(2)? }));
    Ok(Json(Article {
        origin,
        content: if is_written { row.try_get(10)? } else { String::new() },
        glossary,
        source_title: row.try_get(11)?,
        date: row.try_get(12)?,
        title: row.try_get(0)?,
        description: row.try_get(1)?,
        category,
        image: row.try_get(3)?,
        source_url: row.try_get(4)?,
        source_publisher: row.try_get(5)?,
        published_at: row.try_get(6)?,
        summary: Summary::read(summary.as_deref().unwrap_or_default())?,
        story: part.transpose()?,
        related: related.iter().map(Headline::read).collect::<Result<_, _>>()?,
        discussion,
    }))
}

/// What is said about an article is said under a post. `post` is that post, if somebody has said something.
pub(super) async fn discussion(ctx: &Ctx, post: Option<String>) -> Result<Discussion, Fail> {
    let Some(post) = post.filter(|post| !post.is_empty()) else { return Ok(Discussion::default()) };
    let sql = r#"select u.handle, p."commentCount", p."repostCount", p."likeCount",
            exists (select 1 from rmheet_repost r where r."rmheetId" = p.id and r."userId" = $2)
        from rmheet p join "user" u on u.id = p."userId" where p.id = $1 and p."deletedAt" is null"#;
    let viewer = ctx.member().map(|user| user.id.clone());
    let Some(row) = ctx.db.one("rmheet.discussion", sql, &[&post, &viewer]).await? else {
        return Ok(Discussion { closed: true, ..Discussion::default() });
    };
    let handle = row.try_get::<_, Option<String>>(0)?.filter(|handle| !handle.is_empty());
    Ok(Discussion {
        post_href: Some(format!("/u/{}/post/{post}", handle.as_deref().unwrap_or("rmh-news"))),
        post_id: Some(post),
        comment_count: row.try_get(1)?,
        repost_count: row.try_get(2)?,
        like_count: row.try_get(3)?,
        reposted: row.try_get(4)?,
        closed: false,
    })
}

const STORIES: i64 = 30;

/// Where a page of stories ends: the day of the last one's newest article, and its slug.
struct After(Option<(String, String)>);

impl Input for After {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let Some(cursor) = given.query.last("cursor") else { return Ok(After(None)) };
        let (day, slug) = cursor.split_once('|').ok_or(Invalid::Query)?;
        let is_day = day.len() == 10
            && day.bytes().enumerate().all(|(at, b)| if matches!(at, 4 | 7) { b == b'-' } else { b.is_ascii_digit() });
        let is_slug = (1..=200).contains(&slug.len())
            && slug.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
        if is_day && is_slug { Ok(After(Some((day.to_owned(), slug.to_owned())))) } else { Err(Invalid::Query) }
    }
}

#[derive(Serialize)]
struct Story {
    slug: String,
    title: String,
    summary: String,
    count: i64,
    latest: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Stories {
    stories: Vec<Story>,
    next_cursor: Option<String>,
}

/// The stories with an article that is published, the newest article first.
async fn stories(ctx: Ctx, After(after): After) -> Result<Json<Stories>, Fail> {
    let mut sql = Sql::new(
        r#"with links as (select "storyId", "articleSlug" from news_story_article order by id limit 5000),
        listed as (select s.slug, s.title, s.summary, count(*) as articles, max(a.date collate "C") as latest
            from links l join news_article a on a.slug = l."articleSlug" and a.status = 'PUBLISHED'
            join news_story s on s.id = l."storyId" group by s.id)
        select slug, title, summary, articles, latest from listed"#,
    );
    if let Some((day, slug)) = after {
        let (day, slug) = (sql.arg(day), sql.arg(slug));
        sql.push(&format!(
            r#" where latest collate "en-x-icu" < {day} or (latest = {day} and slug collate "en-x-icu" > {slug})"#
        ));
    }
    let most = sql.arg(STORIES + 1);
    sql.push(&format!(r#" order by latest collate "en-x-icu" desc, slug collate "en-x-icu" limit {most}"#));
    let rows = sql.all(&ctx.db, "newsStory.list").await?;
    let mut stories = rows
        .iter()
        .map(|row| {
            Ok(Story {
                slug: row.try_get(0)?,
                title: row.try_get(1)?,
                summary: row.try_get(2)?,
                count: row.try_get(3)?,
                latest: row.try_get(4)?,
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    let has_more = stories.len() as i64 > STORIES;
    stories.truncate(STORIES as usize);
    let next_cursor = stories.last().filter(|_| has_more).map(|last| format!("{}|{}", last.latest, last.slug));
    Ok(Json(Stories { stories, next_cursor }))
}

#[derive(Serialize)]
struct StoryPage {
    slug: String,
    title: String,
    summary: String,
    articles: Vec<StoryArticle>,
    /// The picture it is shared with.
    card: String,
}

#[derive(Serialize)]
struct StoryArticle {
    slug: String,
    title: String,
    date: String,
    description: String,
    category: String,
    image: Option<String>,
}

/// One story and its published articles, the oldest first.
async fn story(ctx: Ctx, (): ()) -> Result<Json<StoryPage>, Fail> {
    let slug = ctx.param("slug");
    let sql = "select id, slug, title, summary from news_story where slug = $1";
    let row = ctx.db.one("newsStory.page", sql, &[&slug]).await?;
    let row = row.ok_or_else(|| Reply::error(404, "Not found"))?;
    let sql = r#"select slug, title, date, description, category, image from news_article
        where status = 'PUBLISHED'
            and slug in (select "articleSlug" from news_story_article where "storyId" = $1 order by id limit 200)
        order by date collate "en-x-icu", title collate "en-x-icu""#;
    let articles = ctx.db.all("newsArticle.ofStory", sql, &[&row.try_get::<_, String>(0)?]).await?;
    let articles = articles.iter().map(|row| {
        Ok(StoryArticle {
            slug: row.try_get(0)?,
            title: row.try_get(1)?,
            date: row.try_get(2)?,
            description: row.try_get(3)?,
            category: row.try_get(4)?,
            image: row.try_get(5)?,
        })
    });
    Ok(Json(StoryPage {
        slug: row.try_get(1)?,
        title: row.try_get(2)?,
        summary: row.try_get(3)?,
        articles: articles.collect::<Result<_, Fail>>()?,
        card: format!("/api/og/story/{}?v={}", js::encode_component(slug), ctx.build.story_card),
    }))
}

#[derive(Serialize)]
struct Notes {
    notes: Vec<Note>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Note {
    id: String,
    version: String,
    title: String,
    body: String,
    published_at: Option<crate::js::At>,
    created_at: crate::js::At,
}

async fn release_notes(ctx: Ctx, (): ()) -> Result<Json<Notes>, Fail> {
    let sql = r#"select id, version, title, body, "publishedAt", "createdAt" from release_note
        where "publishedAt" is not null order by "publishedAt" desc, id limit 50"#;
    let rows = ctx.db.all("releaseNote.published", sql, &[]).await?;
    let note = |row: &tokio_postgres::Row| {
        Ok::<_, Fail>(Note {
            id: row.try_get(0)?,
            version: row.try_get(1)?,
            title: row.try_get(2)?,
            body: row.try_get(3)?,
            published_at: row.try_get(4)?,
            created_at: row.try_get(5)?,
        })
    };
    Ok(Json(Notes { notes: rows.iter().map(note).collect::<Result<_, _>>()? }))
}

#[derive(Serialize)]
struct StoryFollow {
    following: bool,
}

/// By the story's own follow, or by the older subscription to it.
async fn story_followed(ctx: Ctx, (): ()) -> Result<Json<StoryFollow>, Fail> {
    let sql = r#"select exists (select 1 from news_story_follow f join news_story s on s.id = f."storyId"
            where f."userId" = $1 and s.slug = $2)
        or exists (select 1 from reading_subscription where "userId" = $1 and kind = 'news_story' and target = $2)"#;
    let row = ctx.db.one("newsStoryFollow.has", sql, &[&ctx.me()?.id, &ctx.param("slug")]).await?;
    Ok(Json(StoryFollow { following: row.map_or(Ok(false), |row| row.try_get(0))? }))
}

/// `NEWS_STORY_FOLLOW_LIMIT`.
const MOST_STORIES: i64 = 200;

#[derive(Serialize)]
struct StoryLimit {
    error: &'static str,
    code: &'static str,
    max: i64,
}

async fn follow_story(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = "select id from news_story where slug = $1";
    let Some(story) = ctx.db.one("newsStory.bySlug", sql, &[&ctx.param("slug")]).await? else {
        return Ok(Reply::code(404, "NOT_FOUND", "That doesn't exist (or was removed)"));
    };
    let story: String = story.try_get(0)?;
    let tx = ctx.db.begin().await?;
    let lock = "select pg_advisory_xact_lock(hashtext($1))::text";
    tx.all("newsStoryFollow.lock", lock, &[&format!("news-story-follows:{me}")]).await?;
    let sql = r#"select 1 from news_story_follow where "storyId" = $1 and "userId" = $2"#;
    if tx.one("newsStoryFollow.one", sql, &[&story, me]).await?.is_none() {
        let sql = r#"select count(*) from news_story_follow where "userId" = $1"#;
        let count = tx.one("newsStoryFollow.count", sql, &[me]).await?;
        if count.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? >= MOST_STORIES {
            let body = StoryLimit {
                error: "You can follow up to 200 stories. Unfollow one first",
                code: "NEWS_STORY_FOLLOW_LIMIT",
                max: MOST_STORIES,
            };
            return Ok(Reply::json(&body)?.status(http::StatusCode::CONFLICT));
        }
        let sql = r#"insert into news_story_follow ("storyId", "userId") values ($1, $2) returning "storyId""#;
        tx.must("newsStoryFollow.create", sql, &[&story, me]).await?;
    }
    tx.commit().await?;
    Reply::json(&StoryFollow { following: true })
}

/// The follow and the older subscription are one switch to the member, so both go.
async fn unfollow_story(ctx: Ctx, (): ()) -> Result<Json<StoryFollow>, Fail> {
    let (me, slug) = (&ctx.me()?.id, ctx.param("slug"));
    let sql = r#"delete from news_story_follow f using news_story s
        where s.id = f."storyId" and f."userId" = $1 and s.slug = $2 returning f."storyId""#;
    ctx.db.all("newsStoryFollow.delete", sql, &[me, &slug]).await?;
    let sql = r#"delete from reading_subscription where "userId" = $1 and kind = 'news_story' and target = $2
        returning id"#;
    ctx.db.all("readingSubscription.deleteStory", sql, &[me, &slug]).await?;
    Ok(Json(StoryFollow { following: false }))
}

struct About(String);

impl Input for About {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(About(given.query.text("slug", 1..=200)?.ok_or(Invalid::Query)?.to_owned()))
    }
}

/// An article's comments and reposts. Making the post they hang under is Node's.
async fn discussed(ctx: Ctx, About(slug): About) -> Result<Reply, Fail> {
    let sql = r#"select "postId" from news_article where slug = $1 and status::text = 'PUBLISHED'"#;
    let Some(row) = ctx.db.one("newsArticle.postId", sql, &[&slug]).await? else {
        return Ok(Reply::error(404, "Not found"));
    };
    Reply::json(&discussion(&ctx, row.try_get(0)?).await?)
}
