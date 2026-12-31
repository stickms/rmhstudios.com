//! `news.feed-pick`: `runFeedPick` (`lib/news-wire/feed-pick.server.ts`), the policy of `feed-pick.ts` and
//! `ensureDiscussionPost` (`discussion.server.ts`).

use site_api::fail::Fail;
use site_api::id;
use site_api::js::{self, At, DAY};

use crate::Ctx;

const PER_DAY: f64 = 4.0;
const MIN_GAP_HOURS: i64 = 3;
const MAX_AGE_HOURS: i64 = 12;
const HOUR: i64 = 3_600_000;
const CANDIDATES: i64 = 300;
const NEWS_USER: &str = "rmh-news";
const NEWS_HANDLE: &str = "rmhnews";
const NEWS_BIO: &str = "Headlines from public news feeds, with a place to talk about them. rmhstudios.com/news";

/// `NEWS_FEED_PICKS_PER_DAY`, read as `Number` reads it. 0 turns the picks off.
fn per_day() -> i64 {
    let raw = std::env::var("NEWS_FEED_PICKS_PER_DAY").ok().map_or(f64::NAN, |raw| js::number(&raw));
    if raw.is_finite() && raw >= 0.0 { raw.floor().min(12.0) as i64 } else { PER_DAY as i64 }
}

struct Candidate {
    id: String,
    slug: String,
    category: String,
    publisher: String,
    published: At,
    image: bool,
    opened: bool,
    engagement: i64,
}

fn score(c: &Candidate, recent: &[(String, String)], now: At) -> f64 {
    let age = ((now.0 - c.published.0) as f64 / HOUR as f64).max(0.0);
    let mut score = (1.0 + c.engagement as f64).log2() * 3.0 + if c.opened { 2.0 } else { 0.0 };
    score += (MAX_AGE_HOURS as f64 - age).max(0.0) / 4.0;
    if c.image {
        score += 1.0;
    }
    if recent.iter().any(|r| r.0 == c.category) {
        score -= 3.0;
    }
    if recent.iter().any(|r| r.1 == c.publisher) {
        score -= 1.0;
    }
    score
}

pub async fn run(ctx: &Ctx) -> Result<(), Fail> {
    let per_day = per_day();
    if per_day <= 0 {
        return Ok(());
    }
    let now = ctx.now;
    let rows = ctx
        .db
        .all(
            "jobs.pick.recent",
            r#"select "featuredAt", category, "sourcePublisher" from news_article where "featuredAt" is not null
               order by "featuredAt" desc limit $1"#,
            &[&per_day.max(3)],
        )
        .await?;
    let mut recent = Vec::new();
    let (mut in_day, mut latest) = (0, 0);
    for row in &rows {
        let at: At = row.try_get(0)?;
        if at.0 > now.0 - DAY {
            in_day += 1;
        }
        latest = latest.max(at.0);
        if recent.len() < 3 {
            recent.push((row.try_get(1)?, row.try_get(2)?));
        }
    }
    if in_day >= per_day || now.0 - latest < MIN_GAP_HOURS * HOUR {
        return Ok(());
    }

    // A story whose discussion the moderators removed is not featured.
    let found = ctx
        .db
        .all(
            "jobs.pick.candidates",
            r#"with fresh as (
                 select id, slug, category, "sourcePublisher", "publishedAt", image, summary, "postId"
                 from news_article where status = 'PUBLISHED' and "featuredAt" is null and "publishedAt" >= $1
                 order by "publishedAt" desc limit $2)
               select f.id, f.slug, f.category, f."sourcePublisher", f."publishedAt",
                 coalesce(f.image, '') <> '', coalesce(f.summary, '') <> '',
                 coalesce(p."commentCount" * 3 + p."repostCount" * 4 + p."likeCount", 0)::bigint
               from fresh f left join rmheet p on p.id = f."postId" and p."deletedAt" is null
               where coalesce(f."postId", '') = '' or p.id is not null"#,
            &[&now.plus(-MAX_AGE_HOURS * HOUR), &CANDIDATES],
        )
        .await?;
    let mut best: Option<(Candidate, f64)> = None;
    for row in &found {
        let c = Candidate {
            id: row.try_get(0)?,
            slug: row.try_get(1)?,
            category: row.try_get(2)?,
            publisher: row.try_get(3)?,
            published: row.try_get(4)?,
            image: row.try_get(5)?,
            opened: row.try_get(6)?,
            engagement: row.try_get(7)?,
        };
        let score = score(&c, &recent, now);
        // Ties go to the newer one, then the lower id.
        let better = best.as_ref().is_none_or(|(b, high)| {
            score > *high
                || (score == *high
                    && (c.published.0 > b.published.0
                        || (c.published.0 == b.published.0 && js::compare_ids(&c.id, &b.id).is_lt())))
        });
        if better {
            best = Some((c, score));
        }
    }
    let Some((pick, _)) = best else { return Ok(()) };

    // Claimed first, so two runs never feature two stories in one slot.
    let claimed = ctx
        .db
        .one(
            "jobs.pick.claim",
            r#"update news_article set "featuredAt" = $2, featured = true, "updatedAt" = $2
               where id = $1 and "featuredAt" is null returning title, status::text, "postId""#,
            &[&pick.id, &now],
        )
        .await?;
    let Some(claimed) = claimed else { return Ok(()) };
    let title: String = claimed.try_get(0)?;
    if claimed.try_get::<_, String>(1)? != "PUBLISHED" {
        return Ok(());
    }
    let existing: Option<String> = claimed.try_get(2)?;
    let user = news_user(ctx).await?;
    let post = match existing.filter(|post| !post.is_empty()) {
        Some(post) => Some(post),
        None => make_post(ctx, &pick, &title, &user).await?,
    };
    let Some(post) = post else { return Ok(()) };
    let open =
        ctx.db.one("jobs.pick.open", r#"select 1 from rmheet where id = $1 and "deletedAt" is null"#, &[&post]).await?;
    if open.is_none() {
        return Ok(());
    }

    // Already reposted by a run that died after it: the story is in the feed either way.
    let tx = ctx.db.begin().await?;
    let reposted = tx
        .one(
            "jobs.pick.repost",
            r#"insert into rmheet_repost (id, "rmheetId", "userId", "createdAt") values ($1, $2, $3, $4)
               on conflict do nothing returning id"#,
            &[&id::cuid(), &post, &user, &now],
        )
        .await?;
    if reposted.is_some() {
        tx.all(
            "jobs.pick.count",
            r#"update rmheet set "repostCount" = "repostCount" + 1, "updatedAt" = $2 where id = $1"#,
            &[&post, &now],
        )
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// The article's discussion post, or the one another request linked first.
async fn make_post(ctx: &Ctx, pick: &Candidate, title: &str, user: &str) -> Result<Option<String>, Fail> {
    let post = id::cuid();
    let content = format!("{title}\n\nhttps://rmhstudios.com/news/{}", pick.slug);
    ctx.db
        .all(
            "jobs.pick.post",
            r#"insert into rmheet (id, "userId", content, kind, audience, "updatedAt")
               values ($1, $2, $3, 'news', 'PUBLIC', $4)"#,
            &[&post, &user, &content, &ctx.now],
        )
        .await?;
    let linked = ctx
        .db
        .one(
            "jobs.pick.link",
            r#"update news_article set "postId" = $2, "updatedAt" = $3 where id = $1 and "postId" is null
               returning id"#,
            &[&pick.id, &post, &ctx.now],
        )
        .await?;
    if linked.is_some() {
        return Ok(Some(post));
    }
    ctx.db.all("jobs.pick.drop", "delete from rmheet where id = $1", &[&post]).await?;
    let winner =
        ctx.db.one("jobs.pick.winner", r#"select "postId" from news_article where id = $1"#, &[&pick.id]).await?;
    Ok(winner.map(|row| row.try_get(0)).transpose()?.flatten())
}

/// The RMH News account, made on first use. A person who already holds the handle keeps it.
async fn news_user(ctx: &Ctx) -> Result<String, Fail> {
    let found = r#"select id from "user" where id = $1"#;
    if ctx.db.one("jobs.pick.user", found, &[&NEWS_USER]).await?.is_some() {
        return Ok(NEWS_USER.to_owned());
    }
    let tx = ctx.db.begin().await?;
    let made = tx
        .one(
            "jobs.pick.makeUser",
            r#"insert into "user" (id, name, handle, "isVerified", "updatedAt")
               select $1, 'RMH News', case when exists (select 1 from "user" where handle = $2) then null else $2 end,
                 true, $3
               on conflict do nothing returning id"#,
            &[&NEWS_USER, &NEWS_HANDLE, &ctx.now],
        )
        .await?;
    if made.is_some() {
        tx.all(
            "jobs.pick.profile",
            r#"insert into user_profile (id, "userId", bio, "updatedAt") values ($1, $2, $3, $4)"#,
            &[&id::cuid(), &NEWS_USER, &NEWS_BIO, &ctx.now],
        )
        .await?;
    }
    tx.commit().await?;
    // Another process made it first, or it could not be made.
    if made.is_none() && ctx.db.one("jobs.pick.user", found, &[&NEWS_USER]).await?.is_none() {
        return Err(Fail::broke("the RMH News account could not be made"));
    }
    Ok(NEWS_USER.to_owned())
}
