//! `discovery.daily` (`lib/discovery/memories.server.ts`) and `discovery.today` (`today.server.ts`).

use std::collections::HashMap;

use serde::Serialize;
use site_api::fail::Fail;
use site_api::js::{self, At, DAY, Json};
use site_api::notify::{self, Notice, Param, Preview, Type};

use crate::Ctx;

const BATCH: i64 = 500;
const YEARS_BACK: i64 = 8;
const HIT_RETENTION: i64 = 30 * DAY;

fn utc_day(at: At) -> String {
    let (year, month, day) = at.date();
    format!("{year:04}-{month:02}-{day:02}")
}

/// A text on one line, cut to `most` of JavaScript's units.
pub fn snip(text: &str, most: usize) -> String {
    js::head(&js::one_line(text), most).to_owned()
}

/// `previewTextFor`: a post with a content warning says the reason instead of its text.
pub fn preview_text(content: String, warning: Option<&str>) -> String {
    match warning.map(js::trim).filter(|reason| !reason.is_empty()) {
        Some(reason) => format!("Content warning: {reason}"),
        None => content,
    }
}

struct Memory {
    id: String,
    years: i64,
    content: String,
    handle: Option<String>,
}

async fn memories(ctx: &Ctx) -> Result<(), Fail> {
    let today = utc_day(ctx.now);
    let (year, month, day) = ctx.now.date();
    let mut after = String::new();
    loop {
        let batch = ctx
            .db
            .all(
                "jobs.memories.batch",
                r#"select "userId" from memories_opt_in
                   where "userId" > $1 and ("lastDay" is null or "lastDay" <> $2) order by "userId" limit $3"#,
                &[&after, &today, &BATCH],
            )
            .await?;
        let ids: Vec<String> = batch.iter().map(|row| row.try_get(0)).collect::<Result<_, _>>()?;
        let Some(last) = ids.last() else { break };
        after = last.clone();

        let mut best: HashMap<String, Memory> = HashMap::new();
        for years in 1..=YEARS_BACK {
            // None for the 29th of February in a year without one.
            let Some(start) = At::parse(&format!("{:04}-{month:02}-{day:02}", year - years)) else { continue };
            if start.date().1 != month {
                continue;
            }
            let rows = ctx
                .db
                .all(
                    "jobs.memories.year",
                    r#"select distinct on (r."userId") r.id, r."userId", r.content, u.handle
                       from rmheet r join "user" u on u.id = r."userId"
                       where r."userId" = any($1) and r."deletedAt" is null and r.content <> ''
                         and r."createdAt" >= $2 and r."createdAt" < $3
                       order by r."userId", r."likeCount" desc"#,
                    &[&ids, &start, &start.plus(DAY)],
                )
                .await?;
            for row in rows {
                // The most recent year is kept.
                let memory = Memory { id: row.try_get(0)?, years, content: row.try_get(2)?, handle: row.try_get(3)? };
                best.entry(row.try_get(1)?).or_insert(memory);
            }
        }
        // The day is claimed first, and only who was claimed here is told: a retry or a second run says nothing.
        let claimed = ctx
            .db
            .all(
                "jobs.memories.claim",
                r#"update memories_opt_in set "lastDay" = $2
                   where "userId" = any($1) and "lastDay" is distinct from $2 returning "userId""#,
                &[&ids, &today],
            )
            .await?;
        for row in claimed {
            let user: String = row.try_get(0)?;
            let Some(memory) = best.get(&user) else { continue };
            let text = Param::Text(snip(&memory.content, 120));
            let preview = if memory.years == 1 {
                Preview::key("memory-one-year", vec![("text", text)])
            } else {
                Preview::key("memory-years", vec![("years", memory.years.into()), ("text", text)])
            };
            let link = format!("/u/{}/post/{}", memory.handle.as_deref().unwrap_or(&user), memory.id);
            notify::create(
                ctx.app().await?,
                &Notice {
                    entity: Some(("memory", &memory.id)),
                    preview,
                    link: Some(&link),
                    ..Notice::new(&user, Type::System)
                },
            )
            .await;
        }
    }
    Ok(())
}

pub async fn daily(ctx: &Ctx) -> Result<(), Fail> {
    memories(ctx).await?;
    ctx.db
        .all(
            "jobs.alerts.prune",
            r#"delete from keyword_alert_hit where "createdAt" < $1"#,
            &[&ctx.now.plus(-HIT_RETENTION)],
        )
        .await?;
    Ok(())
}

#[derive(Serialize)]
struct Link {
    title: String,
    href: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    meta: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Digest {
    day: String,
    built_at: At,
    top_posts: Vec<Link>,
    new_builds: Vec<Link>,
    new_library: Vec<Link>,
    news: Vec<Link>,
    trending_tags: Vec<Link>,
}

/// Freezes the last 24 hours into the day's row.
pub async fn today(ctx: &Ctx) -> Result<(), Fail> {
    let since = ctx.now.plus(-DAY);
    let mut top_posts = Vec::new();
    // What a stranger may read: public, in no community, with nothing to pay.
    for row in ctx
        .db
        .all(
            "jobs.today.posts",
            r#"select p.id, p.content, p."contentWarning", p."likeCount", u.id, u.handle,
                 coalesce(up."displayName", u.name), coalesce(up."hideCountsOnMine", false)
               from rmheet p join "user" u on u.id = p."userId" left join user_profile up on up."userId" = u.id
               where p.audience = 'PUBLIC' and p."deletedAt" is null and p."communityId" is null
                 and (p."unlockPrice" is null or p."unlockPrice" = 0)
                 and p."createdAt" >= $1 and p."likeCount" > 0 and p.content <> ''
               order by p."likeCount" desc, p."createdAt" desc limit 8"#,
            &[&since],
        )
        .await?
    {
        let (post, author): (String, String) = (row.try_get(0)?, row.try_get(4)?);
        let warning: Option<String> = row.try_get(2)?;
        let likes: i32 = row.try_get(3)?;
        let handle: Option<String> = row.try_get(5)?;
        let name: Option<String> = row.try_get(6)?;
        let name = name.or_else(|| handle.clone()).unwrap_or_default();
        top_posts.push(Link {
            title: snip(&preview_text(row.try_get(1)?, warning.as_deref()), 120),
            href: format!("/u/{}/post/{post}", handle.unwrap_or(author)),
            // An author who hides their counts is listed without the number.
            meta: Some(if row.try_get(7)? { name } else { format!("{name} · {likes}") }),
        });
    }
    let links = async |name: &'static str, sql: &str, since: At, at: &str| -> Result<Vec<Link>, Fail> {
        ctx.db
            .all(name, sql, &[&since])
            .await?
            .iter()
            .map(|row| {
                let slug: String = row.try_get(0)?;
                Ok(Link { title: row.try_get(1)?, href: format!("{at}{slug}"), meta: row.try_get(2)? })
            })
            .collect()
    };
    let digest = Digest {
        day: utc_day(ctx.now),
        built_at: ctx.now,
        top_posts,
        new_builds: links(
            "jobs.today.builds",
            r#"select b.slug, b.title::text, coalesce(up."displayName", u.name, u.handle)
               from user_build b join "user" u on u.id = b."userId" left join user_profile up on up."userId" = u.id
               where b.visibility = 'PUBLIC' and b."publishedAt" >= $1 order by b."publishedAt" desc limit 6"#,
            since,
            "/builds/",
        )
        .await?,
        new_library: links(
            "jobs.today.library",
            r#"select slug, title, null::text from library_document
               where not hidden and "createdAt" >= $1 order by "createdAt" desc limit 5"#,
            since,
            "/library/",
        )
        .await?,
        news: links(
            "jobs.today.news",
            r#"select slug, title, "sourcePublisher" from news_article
               where status = 'PUBLISHED' and "createdAt" >= $1 order by "createdAt" desc limit 5"#,
            ctx.now.plus(-2 * DAY),
            "/news/",
        )
        .await?,
        trending_tags: ctx
            .db
            .all("jobs.today.tags", r#"select tag, "postCount" from hashtag order by "postCount" desc limit 8"#, &[])
            .await?
            .iter()
            .map(|row| {
                let tag: String = row.try_get(0)?;
                let count: i32 = row.try_get(1)?;
                Ok(Link { title: format!("#{tag}"), href: format!("/tag/{tag}"), meta: Some(count.to_string()) })
            })
            .collect::<Result<_, Fail>>()?,
    };
    let bytes = js::stringify(&digest).map_err(Fail::broke)?;
    let payload = Json::parse(&bytes).ok_or_else(|| Fail::broke("the digest is no JSON"))?;
    ctx.db
        .all(
            "jobs.today.store",
            r#"insert into daily_digest_snapshot (day, payload) values ($1, $2)
               on conflict (day) do update set payload = excluded.payload"#,
            &[&digest.day, &payload],
        )
        .await?;
    Ok(())
}
