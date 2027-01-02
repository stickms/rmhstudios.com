//! The desk's news stories (`lib/reading/stories.server.ts`): listing, writing and taking apart. Linking an article
//! tells the story's followers through the queue, and suggesting one asks the embeddings: both stay Node's.

use http::{Method, StatusCode, header};
use serde::Serialize;
use unicode_normalization::UnicodeNormalization;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At};
use crate::limit::{READ, WRITE};
use crate::reply::Reply;
use crate::valid::{object, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/reading/stories", list).limit(READ),
        endpoint(Method::POST, "/api/admin/reading/stories", create).limit(WRITE),
        endpoint(Method::PATCH, "/api/admin/reading/stories/$id", update).limit(WRITE),
        endpoint(Method::DELETE, "/api/admin/reading/stories/$id", delete).limit(WRITE),
        endpoint(Method::DELETE, "/api/admin/reading/stories/$id/articles", unlink).limit(WRITE),
    ]
    .into_iter()
    .map(|endpoint| endpoint.for_whom(Who::Admin))
    .collect()
}

#[derive(Serialize)]
struct Article {
    slug: String,
    title: String,
    date: String,
}

#[derive(Serialize)]
struct Story {
    id: String,
    slug: String,
    title: String,
    summary: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    articles: Option<Vec<Article>>,
}

#[derive(Serialize)]
struct Stories {
    stories: Vec<Story>,
}

#[derive(Serialize)]
struct Found {
    articles: Vec<Article>,
}

struct Listed(Option<String>);

impl Input for Listed {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Listed(given.query.text("q", 0..=100)?.map(|q| js::trim(q).to_owned())))
    }
}

async fn list(ctx: Ctx, Listed(q): Listed) -> Result<Reply, Fail> {
    if let Some(q) = q {
        let pattern = (!q.is_empty()).then(|| format!("%{q}%"));
        let sql = r#"select slug, title, date from news_article
            where status::text = 'PUBLISHED' and ($1::text is null or title ilike $1) order by date desc, id limit 20"#;
        let mut articles = Vec::new();
        for row in ctx.db.all("newsArticle.search", sql, &[&pattern]).await? {
            articles.push(Article { slug: row.try_get(0)?, title: row.try_get(1)?, date: row.try_get(2)? });
        }
        return Reply::json(&Found { articles });
    }
    let sql = r#"select id, slug, title, summary from news_story order by "updatedAt" desc, id limit 100"#;
    let mut stories = Vec::new();
    for row in ctx.db.all("newsStory.list", sql, &[]).await? {
        stories.push(Story {
            id: row.try_get(0)?,
            slug: row.try_get(1)?,
            title: row.try_get(2)?,
            summary: row.try_get(3)?,
            articles: Some(Vec::new()),
        });
    }
    let ids: Vec<String> = stories.iter().map(|story| story.id.clone()).collect();
    // The first 200 links of each story, its articles by their day.
    let sql = r#"select l."storyId", a.slug, a.title, a.date from
        (select "storyId", "articleSlug", id, row_number() over (partition by "storyId" order by id) as place
            from news_story_article where "storyId" = any($1)) l
        join news_article a on a.slug = l."articleSlug" where l.place <= 200
        order by a.date collate "en-x-icu", l.id"#;
    for row in ctx.db.all("newsStoryArticle.of", sql, &[&ids]).await? {
        let of: String = row.try_get(0)?;
        let found = stories.iter_mut().find(|story| story.id == of).and_then(|story| story.articles.as_mut());
        if let Some(articles) = found {
            articles.push(Article { slug: row.try_get(1)?, title: row.try_get(2)?, date: row.try_get(3)? });
        }
    }
    Ok(Reply::json(&Stories { stories })?.header(header::CACHE_CONTROL, "private, no-store"))
}

/// `storySchema`.
struct Written {
    title: String,
    summary: String,
}

impl Input for Written {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Written {
            title: fields.must("title", trimmed(2..=160))?.to_owned(),
            summary: fields.maybe("summary", trimmed(0..=600))?.unwrap_or("").to_owned(),
        })
    }
}

#[derive(Serialize)]
struct One {
    story: Story,
}

/// `storySlug`: at most 60 letters and digits with single dashes between them.
fn slugged(title: &str) -> String {
    let plain: String = title.to_lowercase().nfkd().collect();
    let words: Vec<&str> = plain
        .split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit()))
        .filter(|word| !word.is_empty())
        .collect();
    let slug = js::head(&words.join("-"), 60).to_owned();
    if slug.is_empty() { "story".to_owned() } else { slug }
}

async fn free_slug(ctx: &Ctx, title: &str) -> Result<String, Fail> {
    let base = slugged(title);
    for i in 0..20 {
        let candidate = if i == 0 { base.clone() } else { format!("{base}-{}", i + 1) };
        if ctx.db.one("newsStory.slug", "select id from news_story where slug = $1", &[&candidate]).await?.is_none() {
            return Ok(candidate);
        }
    }
    // `Date.now().toString(36)`.
    let mut now = At::now().0.max(0);
    let mut digits = Vec::new();
    while now > 0 {
        digits.push(char::from_digit((now % 36) as u32, 36).unwrap_or('0'));
        now /= 36;
    }
    Ok(format!("{base}-{}", digits.into_iter().rev().collect::<String>()))
}

async fn create(ctx: Ctx, new: Written) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let slug = free_slug(&ctx, &new.title).await?;
    let id = id::cuid();
    let sql = r#"insert into news_story (id, slug, title, summary, "createdById", "updatedAt")
        values ($1, $2, $3, $4, $5, $6)"#;
    ctx.db.all("newsStory.create", sql, &[&id, &slug, &new.title, &new.summary, me, &At::now()]).await?;
    let story = Story { id, slug, title: new.title, summary: new.summary, articles: None };
    Ok(Reply::json(&One { story })?.status(StatusCode::CREATED))
}

fn not_found() -> Reply {
    Reply::error(404, "Not found")
}

async fn update(ctx: Ctx, new: Written) -> Result<Reply, Fail> {
    let sql = r#"update news_story set title = $2, summary = $3, "updatedAt" = $4 where id = $1 returning id, slug"#;
    let args = [&ctx.param("id") as _, &new.title as _, &new.summary as _, &At::now() as _];
    let rows = ctx.db.all("newsStory.update", sql, &args).await?;
    let Some(row) = rows.first() else { return Ok(not_found()) };
    let story =
        Story { id: row.try_get(0)?, slug: row.try_get(1)?, title: new.title, summary: new.summary, articles: None };
    Reply::json(&One { story })
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn delete(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = "delete from news_story where id = $1 returning id";
    if ctx.db.all("newsStory.delete", sql, &[&ctx.param("id")]).await?.is_empty() {
        return Ok(not_found());
    }
    Reply::json(&Done { ok: true })
}

struct Linked(String);

impl Input for Linked {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.text("slug", 1..=200)?.map(|slug| Linked(slug.to_owned())).ok_or(Invalid::Query)
    }
}

async fn unlink(ctx: Ctx, Linked(slug): Linked) -> Result<Reply, Fail> {
    let sql = r#"delete from news_story_article where "articleSlug" = $1"#;
    ctx.db.all("newsStoryArticle.unlink", sql, &[&slug]).await?;
    Reply::json(&Done { ok: true })
}
