//! `blog.publish-due`: `createQueuedLogs` (`lib/blog/queued-logs.server.ts`) and `publishDueLogs`
//! (`lib/blog/publication.server.ts`).
//!
//! The queued Logs are `lib/blog/queued-logs.ts`. `queued-logs.json` beside this file is that list as data: the
//! content test holds the two equal, and writes it again with `vitest -u`.

use std::sync::LazyLock;
use std::time::Duration;

use serde::Deserialize;
use site_api::fail::Fail;
use site_api::js::At;
use site_api::{id, outbound};

use crate::Ctx;

const SITE_URL: &str = "https://rmhstudios.com";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Queued {
    slug: String,
    title: String,
    description: String,
    business: String,
    announcement: bool,
    announcement_expires_at: Option<String>,
    publish_at: Option<String>,
    until: String,
    content: String,
}

static QUEUED: LazyLock<Vec<Queued>> =
    LazyLock::new(|| serde_json::from_str(include_str!("queued-logs.json")).expect("queued-logs.json is read"));

fn instant(text: &str) -> Result<At, Fail> {
    At::parse(text).ok_or_else(|| Fail::broke(format_args!("a queued Log has no date in {text}")))
}

/// Makes the queued Logs still in their window that do not exist, as scheduled Logs. An existing slug is left alone.
async fn create_queued(ctx: &Ctx) -> Result<(), Fail> {
    for log in QUEUED.iter() {
        if instant(&log.until)?.0 <= ctx.now.0 {
            continue;
        }
        let publish = log.publish_at.as_deref().map(instant).transpose()?.unwrap_or(ctx.now);
        let expires = log.announcement_expires_at.as_deref().map(instant).transpose()?;
        let tx = ctx.db.begin().await?;
        let created = tx
            .one(
                "jobs.blog.create",
                r#"insert into blog_post (id, slug, title, description, content, tags, date, status, "publishAt",
                     "publishedAt", announcement, business, "announcedAt", "announcementExpiresAt", "updatedAt")
                   values ($1, $2, $3, $4, $5, '{}', '', 'scheduled', $6, null, $7, $8, null, $9, $10)
                   on conflict (slug) do nothing returning id"#,
                &[
                    &id::cuid(),
                    &log.slug,
                    &log.title,
                    &log.description,
                    &log.content,
                    &publish,
                    &log.announcement,
                    &log.business,
                    &expires,
                    &ctx.now,
                ],
            )
            .await?;
        // Another run made it first, or it was there.
        let Some(row) = created else { continue };
        let post: String = row.try_get(0)?;
        tx.all(
            "jobs.blog.revision",
            r#"insert into blog_post_revision ("postId", "authorId", title, description, tags, content)
               values ($1, null, $2, $3, '{}', $4)"#,
            &[&post, &log.title, &log.description, &log.content],
        )
        .await?;
        tx.commit().await?;
    }
    Ok(())
}

/// The paths of what was published now.
async fn publish_due(ctx: &Ctx) -> Result<Vec<String>, Fail> {
    let tx = ctx.db.begin().await?;
    let lock = tx.one("jobs.blog.lock", "select pg_try_advisory_xact_lock(hashtext('blog-publish-due'))", &[]).await?;
    if !lock.map(|row| row.try_get::<_, bool>(0)).transpose()?.unwrap_or(false) {
        return Ok(Vec::new());
    }
    let due = tx
        .all(
            "jobs.blog.due",
            r#"select id, slug, announcement, "newsroomOnly", business from blog_post
               where status = 'scheduled' and "publishAt" <= $1 order by "publishAt", id"#,
            &[&ctx.now],
        )
        .await?;
    let day = ctx.now.to_string()[..10].to_owned();
    let mut paths = Vec::new();
    for row in due {
        let (post, slug): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        let (announce, newsroom_only, business): (bool, bool, String) =
            (row.try_get(2)?, row.try_get(3)?, row.try_get(4)?);
        let claimed = tx
            .one(
                "jobs.blog.publish",
                r#"update blog_post set status = 'published', "publishedAt" = $2, "publishAt" = null,
                     "announcedAt" = case when $3 then $2 else "announcedAt" end, "updatedAt" = $2
                   where id = $1 and status = 'scheduled' and "publishAt" <= $2 returning id"#,
                &[&post, &ctx.now, &announce],
            )
            .await?;
        if claimed.is_none() {
            continue;
        }
        // A Log written without a date goes out under the day it is published.
        tx.all("jobs.blog.date", r#"update blog_post set date = $2 where id = $1 and date = ''"#, &[&post, &day])
            .await?;
        if announce {
            tx.all("jobs.blog.unseen", r#"delete from blog_announcement_seen where "postId" = $1"#, &[&post]).await?;
        }
        paths.push(if newsroom_only && !business.is_empty() {
            format!("/{business}/newsroom/{slug}")
        } else {
            format!("/blog/{slug}")
        });
    }
    tx.commit().await?;
    Ok(paths)
}

/// `invalidateLogCaches`.
async fn drop_caches(ctx: &Ctx) -> Result<(), Fail> {
    let cache = &ctx.app().await?.cache;
    cache.drop_key("sitewide-announcement:current").await;
    cache.drop_tag("home-updates").await;
    cache.drop_key("sidebar:blogPosts").await;
    cache.drop_key("blog:rss").await;
    cache.drop_prefix("feed:announcements:").await;
    Ok(())
}

/// `pingIndexNow`: never worth failing the job over.
async fn ping_index_now(paths: &[String]) {
    let Ok(key) = std::env::var("INDEXNOW_KEY") else { return };
    if key.is_empty() {
        return;
    }
    let endpoint = "https://api.indexnow.org/indexnow".to_owned();
    // A debug build may be given a place of this machine.
    #[cfg(debug_assertions)]
    let endpoint = std::env::var("WEB_RS_INDEXNOW_FAKE").unwrap_or(endpoint);
    let urls: Vec<String> = paths.iter().map(|path| format!("{SITE_URL}{path}")).collect();
    let body = serde_json::json!({
        "host": "rmhstudios.com",
        "key": key,
        "keyLocation": format!("{SITE_URL}/{key}.txt"),
        "urlList": urls,
    });
    match outbound::post_json(&endpoint, "", body.to_string().into_bytes(), Duration::from_secs(5)).await {
        Ok(200..=299) | Err(_) => {}
        Ok(status) => eprintln!("IndexNow: {status} for {} url(s)", urls.len()),
    }
}

pub async fn publish(ctx: &Ctx) -> Result<(), Fail> {
    // A queued Log that cannot be made is logged: scheduled Logs still go out this minute.
    if let Err(error) = create_queued(ctx).await {
        eprintln!("[blog] queued Log creation failed: {error:?}");
    }
    let paths = publish_due(ctx).await?;
    if !paths.is_empty() {
        drop_caches(ctx).await?;
        ping_index_now(&paths).await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_queued_log_has_dates_that_are_read() {
        for log in QUEUED.iter() {
            let dates = [Some(&log.until), log.publish_at.as_ref(), log.announcement_expires_at.as_ref()];
            assert!(dates.into_iter().flatten().all(|text| At::parse(text).is_some()), "{}", log.slug);
        }
    }
}
