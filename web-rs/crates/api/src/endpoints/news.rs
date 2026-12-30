//! RMH News (`lib/news.ts`, `lib/news-wire`).

use http::Method;
use serde::{Deserialize, Serialize};

use crate::cache::Keep;
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, LIVE_LIST, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At};
use crate::limit::READ;
use crate::reply::Json;

const CATEGORIES: [&str; 12] = [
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
    vec![endpoint(Method::GET, "/api/news/front", front).for_whom(Who::Unasked).limit(READ).cached(LIVE_LIST)]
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
    let items = items
        .iter()
        .map(|row| {
            Ok(Headline {
                slug: row.try_get(0)?,
                title: row.try_get(1)?,
                description: row.try_get(2)?,
                category: row.try_get(3)?,
                image: row.try_get(4)?,
                source_publisher: row.try_get(5)?,
                published_at: row.try_get(6)?,
            })
        })
        .collect::<Result<_, Fail>>()?;
    let total = count.ok_or_else(|| Fail::broke("nothing was counted"))?.try_get(0)?;
    Ok(Found { items, total })
}
