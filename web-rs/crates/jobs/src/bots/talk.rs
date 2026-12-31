//! What the bots write: the post, reply, DM and fill ticks, and the queue of what was written ahead
//! (`bot-worker.server.ts`, `bot-queue.server.ts`).

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use http::{Method, Request, header};
use http_body_util::Full;
use serde::Serialize;
use site_api::fail::Fail;
use site_api::js::{self, At};
use site_api::{id, llm, outbound};

use super::config::{self, DAY, HOUR};
use super::headlines::{self, Headline};
use super::persona::{TABLES, clean, prompt_persona};
use super::{Bots, limited};

/// A bot, as the ticks that write read it.
pub struct Bot {
    id: String,
    persona: String,
    last: Option<At>,
}

struct Announcement {
    id: String,
    title: String,
    description: String,
    slug: String,
    business: String,
    announced: At,
    content: String,
}

impl Announcement {
    /// What a discussion's prompt reads as "the post".
    fn text(&self) -> String {
        let body = js::head(js::trim(&self.content), 1500);
        let parts = [self.title.as_str(), &self.description, body];
        parts.into_iter().filter(|part| !js::trim(part).is_empty()).collect::<Vec<_>>().join("\n\n")
    }
}

#[derive(Default)]
struct Reacted {
    /// How many bots wrote about each headline, this tick's included.
    counts: HashMap<String, i64>,
    /// `(bot, news, item)` of every reaction the tick's bots have made.
    by: HashSet<(String, bool, String)>,
}

/// What a post tick knows of the things bots react to.
struct Reactions {
    announcement: Option<Announcement>,
    headlines: Vec<Headline>,
    made: Mutex<Reacted>,
}

impl Reactions {
    fn made(&self) -> std::sync::MutexGuard<'_, Reacted> {
        self.made.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn open(&self, bot: &str) -> Vec<&Headline> {
        let made = self.made();
        self.headlines.iter().filter(|h| !made.by.contains(&(bot.to_owned(), true, h.key.clone()))).collect()
    }
}

/// A comment written ahead, with the answers under it.
struct Queued {
    bot: String,
    content: String,
    delay: i32,
    replies: Vec<Queued>,
}

struct Fill<'a> {
    left: i64,
    bots: &'a [Bot],
    mean: f64,
}

struct Comment {
    id: String,
    user: String,
    bot: bool,
    handle: String,
    content: String,
}

/// The bot-to-bot threads and the DMs' recent lines are bounded as in the TypeScript.
const RELEASE_BATCH: i64 = 50;
const DISCUSSION_CONTEXT: i64 = 60;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Typing<'a> {
    conversation_id: &'a str,
    sender_id: &'a str,
    is_typing: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Message<'a> {
    id: &'a str,
    conversation_id: &'a str,
    content: &'a str,
    sender_id: &'a str,
    read: bool,
    created_at: At,
}

/// Where the web server is, for the live push of a message (`internalApiBase`).
fn internal_base() -> String {
    let set = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    if let Some(base) = set("INTERNAL_API_URL") {
        return base.trim_end_matches('/').to_owned();
    }
    set("BETTER_AUTH_URL")
        .and_then(|url| url::Url::parse(&url).ok())
        .filter(|url| url.has_host())
        .map_or_else(|| "http://127.0.0.1:7005".to_owned(), |url| url.origin().ascii_serialization())
}

/// Best effort: the message is already kept.
async fn notify(path: &str, body: &impl Serialize) {
    let Ok(secret) = std::env::var("INTERNAL_API_SECRET") else { return };
    if secret.is_empty() {
        return;
    }
    let sent = async {
        let request = Request::builder()
            .method(Method::POST)
            .uri(format!("{}{path}", internal_base()))
            .header(header::CONTENT_TYPE, "application/json")
            .header("x-internal-secret", secret)
            .body(Full::new(Bytes::from(js::stringify(body)?)))
            .map_err(Fail::broke)?;
        outbound::send(request, Duration::from_secs(5)).await
    };
    if let Err(why) = sent.await {
        eprintln!("[bots] notify failed: {path}: {why:?}");
    }
}

impl Bots<'_> {
    async fn touch(&self, bot: &str) {
        let done = self
            .ctx
            .db
            .all(
                "jobs.bots.touch",
                r#"update "user" set "botLastPostAt" = $2, "updatedAt" = $2 where id = $1"#,
                &[&bot, &self.ctx.now],
            )
            .await;
        if let Err(why) = done {
            eprintln!("[bots] touch failed: {why:?}");
        }
    }

    /// The bots, all of them or all but one.
    async fn bots(&self, except: &str) -> Result<Vec<Bot>, Fail> {
        let rows = self
            .ctx
            .db
            .all(
                "jobs.bots.load",
                r#"select id, coalesce("botPersona", ''), "botLastPostAt" from "user"
                   where "isBot" and ($1 = '' or id <> $1)"#,
                &[&except],
            )
            .await?;
        rows.iter()
            .map(|row| Ok(Bot { id: row.try_get(0)?, persona: row.try_get(1)?, last: row.try_get(2)? }))
            .collect()
    }

    async fn persona_of(&self, bot: &str) -> String {
        let row = self
            .ctx
            .db
            .one("jobs.bots.persona", r#"select "botPersona" from "user" where id = $1 and "isBot""#, &[&bot])
            .await;
        row.ok().flatten().and_then(|row| row.try_get::<_, Option<String>>(0).ok().flatten()).unwrap_or_default()
    }

    async fn insert_post(&self, bot: &str, content: &str, images: &[String]) -> Result<String, Fail> {
        let post = id::cuid();
        self.ctx
            .db
            .all(
                "jobs.bots.post",
                r#"insert into rmheet (id, "userId", content, "imageUrls", "updatedAt") values ($1, $2, $3, $4, $5)"#,
                &[&post, &bot, &content, &images, &self.ctx.now],
            )
            .await?;
        Ok(post)
    }

    /// A reply under a post, and its count.
    async fn insert_comment(&self, post: &str, bot: &str, content: &str, parent: Option<&str>) -> Result<(), Fail> {
        let tx = self.ctx.db.begin().await?;
        tx.all(
            "jobs.bots.comment",
            r#"insert into rmheet_comment (id, "rmheetId", "userId", content, "parentId", "updatedAt")
               values ($1, $2, $3, $4, $5, $6)"#,
            &[&id::cuid(), &post, &bot, &content, &parent, &self.ctx.now],
        )
        .await?;
        tx.all(
            "jobs.bots.comment.count",
            r#"update rmheet set "commentCount" = "commentCount" + 1, "updatedAt" = $2 where id = $1"#,
            &[&post, &self.ctx.now],
        )
        .await?;
        tx.commit().await
    }

    /// The live announcement, or none, also on any error.
    async fn announcement(&self) -> Option<Announcement> {
        let rows = self
            .ctx
            .db
            .all(
                "jobs.bots.announcement",
                r#"select id, title, description, slug, business, "announcedAt", content, "announcementExpiresAt"
                   from blog_post where announcement and "announcedAt" is not null and status = 'published'
                     and "publishedAt" <= $1 and not "newsroomOnly"
                   order by "announcedAt" desc limit 10"#,
                &[&self.ctx.now],
            )
            .await
            .ok()?;
        rows.iter().find_map(|row| {
            let announced: At = row.try_get(5).ok()?;
            let expires: Option<At> = row.try_get(7).ok()?;
            (expires.unwrap_or(announced.plus(30 * DAY)).0 > self.ctx.now.0).then_some(())?;
            Some(Announcement {
                id: row.try_get(0).ok()?,
                title: row.try_get(1).ok()?,
                description: row.try_get(2).ok()?,
                slug: row.try_get(3).ok()?,
                business: row.try_get(4).ok()?,
                announced,
                content: row.try_get(6).ok()?,
            })
        })
    }

    async fn scripted(&self, posts: &[String]) -> HashSet<String> {
        let rows = self
            .ctx
            .db
            .all(
                "jobs.bots.scripted",
                r#"select "publishedPostId" from bot_queued_post p where "publishedPostId" = any($1)
                   and exists (select 1 from bot_queued_comment c where c."queuedPostId" = p.id)"#,
                &[&posts],
            )
            .await
            .unwrap_or_default();
        rows.iter().filter_map(|row| row.try_get(0).ok()).collect()
    }

    // ─── posts ──────────────────────────────────────────────────────────────

    /// What the tick's bots can react to, or None: then each posts as usual.
    async fn reactions(&self, due: &[&Bot]) -> Option<Reactions> {
        if !self.cfg.reactions || due.is_empty() {
            return None;
        }
        let (announcement, mut headlines) = tokio::join!(self.announcement(), headlines::fresh(self.ctx.now));
        headlines.retain(|h| config::headline_weight(config::age_hours(self.ctx.now, h.published), 0.0) > 0.0);
        let news: Vec<String> = headlines.iter().map(|h| h.key.clone()).collect();
        let mut keys = news.clone();
        keys.extend(announcement.as_ref().map(|a| a.id.clone()));
        let mut made = Reacted::default();
        if !keys.is_empty() {
            let ids: Vec<&str> = due.iter().map(|b| b.id.as_str()).collect();
            let read = async {
                let counts = self
                    .ctx
                    .db
                    .all(
                        "jobs.bots.reaction.counts",
                        r#"select "refKey", count(*) from bot_reaction where kind = 'news' and "refKey" = any($1)
                           group by "refKey""#,
                        &[&news],
                    )
                    .await?;
                let mine = self
                    .ctx
                    .db
                    .all(
                        "jobs.bots.reaction.mine",
                        r#"select "botId", kind, "refKey" from bot_reaction
                           where "botId" = any($1) and "refKey" = any($2)"#,
                        &[&ids, &keys],
                    )
                    .await?;
                for row in &counts {
                    made.counts.insert(row.try_get(0)?, row.try_get(1)?);
                }
                for row in &mine {
                    let kind: String = row.try_get(1)?;
                    if kind == "news" || kind == "announcement" {
                        made.by.insert((row.try_get(0)?, kind == "news", row.try_get(2)?));
                    }
                }
                Ok::<_, Fail>(())
            };
            if let Err(why) = read.await {
                eprintln!("[bots] reaction context failed: {why:?}");
                return None;
            }
        }
        Some(Reactions { announcement, headlines, made: Mutex::new(made) })
    }

    /// Which kind a bot writes: None for its usual post, else whether it is news.
    fn kind(&self, ctx: &Reactions, bot: &str) -> Option<bool> {
        let age = ctx.announcement.as_ref().map(|a| config::age_hours(self.ctx.now, a.announced));
        let (announcement, news) = config::kinds(age, ctx.headlines.len());
        let usual = 1.0 - announcement - news;
        let announcement = match &ctx.announcement {
            Some(a) if !ctx.made().by.contains(&(bot.to_owned(), false, a.id.clone())) => announcement,
            _ => 0.0,
        };
        let news = if ctx.open(bot).is_empty() { 0.0 } else { news };
        let total = announcement + news + usual;
        let (announcement, news) = if total <= 0.0 { (0.0, 0.0) } else { (announcement / total, news / total) };
        let u = self.rng.next();
        if u < announcement {
            Some(false)
        } else if u < announcement + news {
            Some(true)
        } else {
            None
        }
    }

    /// One reaction post. False when there turned out to be nothing to react to.
    async fn react(&self, b: &Bot, ctx: &Reactions, news: bool) -> Result<bool, Fail> {
        let (key, title, summary, source, mut link) = if news {
            let open = ctx.open(&b.id);
            let weights: Vec<f64> = {
                let made = ctx.made();
                open.iter()
                    .map(|h| {
                        let count = made.counts.get(&h.key).copied().unwrap_or(0) as f64;
                        config::headline_weight(config::age_hours(self.ctx.now, h.published), count)
                    })
                    .collect()
            };
            let Some(i) = config::pick_weighted(&weights, self.rng.next()) else { return Ok(false) };
            let h = open[i];
            (h.key.clone(), h.title.clone(), h.summary.clone(), h.source.clone(), h.url.clone())
        } else {
            let Some(a) = &ctx.announcement else { return Ok(false) };
            let business = TABLES.businesses.iter().find(|x| x.id == a.business).unwrap_or(&TABLES.businesses[0]);
            let link = format!("https://rmhstudios.com/blog/{}", a.slug);
            (a.id.clone(), a.title.clone(), a.description.clone(), business.name.clone(), link)
        };
        // Claimed before the first wait, so that the tick's other bots see it.
        let claim = (b.id.clone(), news, key.clone());
        let bump = |by: i64| {
            if news {
                *ctx.made().counts.entry(key.clone()).or_default() += by;
            }
        };
        ctx.made().by.insert(claim.clone());
        bump(1);
        let done = async {
            let persona = prompt_persona(&b.persona, &b.id);
            let text = self.reaction_text(&persona, news, &title, &summary, &source).await?;
            if js::trim(&text).is_empty() {
                return Ok(false);
            }
            // The article itself, not the feed's redirect, so that the post unfurls.
            if news {
                link = headlines::article(&link).await;
            }
            // A headline always carries its link, outside the limit; an announcement's is a coin toss, within it.
            let include = news || self.rng.next() < config::REACTION_LINK_PROB;
            let content = with_link(&text, &link, include, news);
            let post = self.insert_post(&b.id, &content, &[]).await?;
            let kind = if news { "news" } else { "announcement" };
            let recorded = self
                .ctx
                .db
                .all(
                    "jobs.bots.reaction",
                    r#"insert into bot_reaction ("botId", kind, "refKey", "postId") values ($1, $2, $3, $4)"#,
                    &[&b.id, &kind, &key, &post],
                )
                .await;
            if let Err(why) = recorded {
                eprintln!("[bots] reaction record failed: {why:?}");
            }
            self.touch(&b.id).await;
            Ok::<_, Fail>(true)
        }
        .await;
        if !matches!(done, Ok(true)) {
            ctx.made().by.remove(&claim);
            bump(-1);
        }
        done.map(|_| true)
    }

    /// The bot's oldest post written ahead, if it has one.
    async fn post_queued(&self, bot: &str) -> Result<bool, Fail> {
        let at = self.ctx.now;
        let claimed = self
            .ctx
            .db
            .one(
                "jobs.bots.claim",
                r#"update bot_queued_post set "publishedAt" = $2 where id = (
                     select id from bot_queued_post
                     where "botId" = $1 and "publishedAt" is null and "expiresAt" > $2
                     order by "createdAt", id limit 1 for update skip locked)
                   returning id, content, "imagePrompt""#,
                &[&bot, &at],
            )
            .await;
        let row = match claimed {
            Ok(Some(row)) => row,
            Ok(None) => return Ok(false),
            Err(why) => {
                eprintln!("[bots] queue claim failed: {why:?}");
                return Ok(false);
            }
        };
        let (queued, content): (i64, String) = (row.try_get(0)?, row.try_get(1)?);
        let prompt: Option<String> = row.try_get(2)?;
        let mut images = Vec::new();
        if let Some(prompt) = prompt.as_deref().filter(|p| !p.is_empty())
            && llm::images_configured()
        {
            images.extend(self.post_image(&content, bot, Some(prompt)).await);
        }
        let post = match self.insert_post(bot, &content, &images).await {
            Ok(post) => post,
            Err(why) => {
                // Given back, so that it is not lost.
                let _ = self
                    .ctx
                    .db
                    .all(
                        "jobs.bots.unclaim",
                        r#"update bot_queued_post set "publishedAt" = null
                           where id = $1 and "publishedPostId" is null"#,
                        &[&queued],
                    )
                    .await;
                return Err(why);
            }
        };
        let marked = async {
            let tx = self.ctx.db.begin().await?;
            tx.all(
                "jobs.bots.published",
                r#"update bot_queued_post set "publishedPostId" = $2, "publishedAt" = $3 where id = $1"#,
                &[&queued, &post, &at],
            )
            .await?;
            tx.all(
                "jobs.bots.published.comments",
                r#"update bot_queued_comment set "publishAt" = $2::timestamp + ("delayMs" * interval '1 millisecond')
                   where "queuedPostId" = $1 and "parentId" is null and "discardedAt" is null"#,
                &[&queued, &at],
            )
            .await?;
            tx.commit().await
        };
        if let Err(why) = marked.await {
            eprintln!("[bots] queue mark failed: {why:?}");
        }
        self.touch(bot).await;
        Ok(true)
    }

    async fn post_as(&self, b: &Bot, ctx: Option<&Reactions>) -> Result<(), Fail> {
        if let Some(ctx) = ctx
            && let Some(news) = self.kind(ctx, &b.id)
            && self.react(b, ctx, news).await?
        {
            return Ok(());
        }
        if self.post_queued(&b.id).await? {
            return Ok(());
        }
        let content = self.post_text(&prompt_persona(&b.persona, &b.id)).await?;
        if js::trim(&content).is_empty() {
            return Ok(());
        }
        // Now and then a picture. A failed one never holds the post back.
        let mut images = Vec::new();
        if llm::images_configured() && self.rng.next() < self.cfg.image_prob {
            images.extend(self.post_image(&content, &b.id, None).await);
        }
        self.insert_post(&b.id, &content, &images).await?;
        self.touch(&b.id).await;
        Ok(())
    }

    async fn post_one(&self, b: &Bot, ctx: Option<&Reactions>) {
        if let Err(why) = self.post_as(b, ctx).await {
            eprintln!("[bots] post failed: {}: {why:?}", b.id);
        }
    }

    pub async fn post_tick(&self) -> Result<(), Fail> {
        let s = self.settings().await;
        if s.multiplier <= 0.0 {
            return Ok(());
        }
        let bots = self.bots("").await?;
        if bots.is_empty() {
            return Ok(());
        }
        let tick = config::effective_tick(self.cfg.post_tick);
        let due: Vec<&Bot> = bots
            .iter()
            .filter(|b| {
                let draw = self.rng.next();
                config::should_post(&b.persona, b.last, s.multiplier, tick, self.ctx.now, draw)
            })
            .collect();
        let mut due = self.rng.shuffled(due);
        due.truncate(usize::try_from(s.max_posts).unwrap_or(0));
        let ctx = self.reactions(&due).await;
        let tasks = due.into_iter().map(|b| self.post_one(b, ctx.as_ref())).collect();
        limited(self.cfg.concurrency, tasks).await;
        Ok(())
    }

    // ─── replies ────────────────────────────────────────────────────────────

    /// Publishes the comments written ahead that are due. No model is asked.
    async fn release(&self) -> Result<(), Fail> {
        if self.settings().await.multiplier <= 0.0 {
            return Ok(());
        }
        let at = self.ctx.now;
        let rows = self
            .ctx
            .db
            .all(
                "jobs.bots.due",
                r#"select c.id, c."botId", c.content, p."publishedPostId", parent."publishedCommentId",
                     c."parentId" is not null
                   from bot_queued_comment c join bot_queued_post p on p.id = c."queuedPostId"
                   left join bot_queued_comment parent on parent.id = c."parentId"
                   where c."publishAt" <= $1 and c."publishedCommentId" is null and c."discardedAt" is null
                   order by c."publishAt", c.id limit $2"#,
                &[&at, &RELEASE_BATCH],
            )
            .await?;
        for row in &rows {
            let (comment, bot, content): (i64, String, String) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
            let Some(post) = row.try_get::<_, Option<String>>(3)? else { continue };
            let (parent, reply): (Option<String>, bool) = (row.try_get(4)?, row.try_get(5)?);
            let done = self.release_one(comment, &bot, &content, &post, parent.as_deref(), reply).await;
            if let Err(why) = done {
                eprintln!("[bots] queue release failed: {comment}: {why:?}");
            }
        }
        Ok(())
    }

    async fn release_one(
        &self,
        comment: i64,
        bot: &str,
        content: &str,
        post: &str,
        parent: Option<&str>,
        reply: bool,
    ) -> Result<(), Fail> {
        let (db, at) = (&self.ctx.db, self.ctx.now);
        let live = db
            .one("jobs.bots.live", r#"select 1 from rmheet where id = $1 and "deletedAt" is null"#, &[&post])
            .await?
            .is_some();
        // A reply under a comment a person has answered was written without seeing them.
        let mut joined = false;
        if reply {
            joined = match parent {
                None => true,
                Some(parent) => db
                    .one(
                        "jobs.bots.human",
                        r#"select 1 from rmheet_comment c join "user" u on u.id = c."userId"
                           where c."parentId" = $1 and not u."isBot" limit 1"#,
                        &[&parent],
                    )
                    .await?
                    .is_some(),
            };
        }
        if !live || joined {
            db.all(
                "jobs.bots.discard",
                r#"with recursive sub as (
                     select id from bot_queued_comment where id = $1
                     union all
                     select c.id from bot_queued_comment c join sub on c."parentId" = sub.id
                   )
                   update bot_queued_comment set "discardedAt" = $2
                   where id in (select id from sub) and "publishedCommentId" is null"#,
                &[&comment, &at],
            )
            .await?;
            return Ok(());
        }
        let published = id::cuid();
        let tx = db.begin().await?;
        // The row is taken first, so that two runs at once never publish it twice (stricter than Node).
        let taken = tx
            .all(
                "jobs.bots.release.take",
                r#"update bot_queued_comment set "publishedCommentId" = $2
                   where id = $1 and "publishedCommentId" is null and "discardedAt" is null returning 1"#,
                &[&comment, &published],
            )
            .await?;
        if taken.is_empty() {
            return Ok(());
        }
        tx.all(
            "jobs.bots.release.comment",
            r#"insert into rmheet_comment (id, "rmheetId", "userId", content, "parentId", "updatedAt")
               values ($1, $2, $3, $4, $5, $6)"#,
            &[&published, &post, &bot, &content, &parent, &at],
        )
        .await?;
        tx.all(
            "jobs.bots.release.count",
            r#"update rmheet set "commentCount" = "commentCount" + 1, "updatedAt" = $2 where id = $1"#,
            &[&post, &at],
        )
        .await?;
        tx.all(
            "jobs.bots.release.replies",
            r#"update bot_queued_comment set "publishAt" = $2::timestamp + ("delayMs" * interval '1 millisecond')
               where "parentId" = $1 and "discardedAt" is null"#,
            &[&comment, &at],
        )
        .await?;
        tx.all(
            "jobs.bots.release.touch",
            r#"update "user" set "botLastPostAt" = $2, "updatedAt" = $2 where id = $1"#,
            &[&bot, &at],
        )
        .await?;
        tx.commit().await
    }

    /// One reply from `bot` to a comment. Whether one was made.
    async fn reply_to(&self, bot: &str, comment: &str, post: &str) -> Result<bool, Fail> {
        let db = &self.ctx.db;
        // Up the chain. A removed reply is only what the thread shows of it; a removed target gets no answer.
        let mut thread = Vec::new();
        let mut current = Some(comment.to_owned());
        let mut found = String::new();
        for depth in 0..self.cfg.max_depth + 2 {
            let Some(at) = current.take() else { break };
            let row = db
                .one(
                    "jobs.bots.chain",
                    r#"select content, "parentId", "rmheetId", "deletedAt" is not null, "deletedByAdmin"
                       from rmheet_comment where id = $1"#,
                    &[&at],
                )
                .await?;
            let Some(row) = row else { break };
            let (deleted, by_admin): (bool, bool) = (row.try_get(3)?, row.try_get(4)?);
            if deleted && depth == 0 {
                return Ok(false);
            }
            thread.insert(
                0,
                match (deleted, by_admin) {
                    (false, _) => row.try_get(0)?,
                    (true, true) => "[This reply was removed by site moderation]".to_owned(),
                    (true, false) => "[This reply was deleted by the user]".to_owned(),
                },
            );
            found = row.try_get(2)?;
            current = row.try_get(1)?;
        }
        if found.is_empty() {
            return Ok(false);
        }
        let row = db
            .one(
                "jobs.bots.thread.post",
                r#"select p.content, case when o."deletedAt" is null then o.content end from rmheet p
                   left join rmheet o on o.id = p."originalId" where p.id = $1 and p."deletedAt" is null"#,
                &[&found],
            )
            .await?;
        let Some(row) = row else { return Ok(false) };
        if thread.len() as i64 >= self.cfg.max_depth {
            return Ok(false);
        }
        let (content, quoted): (String, Option<String>) = (row.try_get(0)?, row.try_get(1)?);
        let persona = prompt_persona(&self.persona_of(bot).await, bot);
        let said = self.reply_text(&persona, &content, &quoted.unwrap_or_default(), &thread).await?;
        if js::trim(&said).is_empty() {
            return Ok(false);
        }
        self.insert_comment(post, bot, &said, Some(comment)).await?;
        self.touch(bot).await;
        Ok(true)
    }

    /// Bots answer comments aimed at them: people readily, bots rarely.
    async fn answer_comments(&self) -> Result<(), Fail> {
        struct Aimed {
            id: String,
            post: String,
            target: String,
            by_bot: bool,
        }
        let since = self.ctx.now.plus(-config::REPLY_LOOKBACK);
        let rows = self
            .ctx
            .db
            .all(
                "jobs.bots.comments",
                r#"select c.id, c."userId", c."parentId" is not null, c."rmheetId", u."isBot", p."userId",
                     p."deletedAt" is not null, pu."isBot", pc."userId", pcu."isBot"
                   from rmheet_comment c
                   join "user" u on u.id = c."userId"
                   join rmheet p on p.id = c."rmheetId"
                   join "user" pu on pu.id = p."userId"
                   left join rmheet_comment pc on pc.id = c."parentId"
                   left join "user" pcu on pcu.id = pc."userId"
                   where c."createdAt" >= $1 and c."deletedAt" is null
                   order by c."createdAt" desc limit 80"#,
                &[&since],
            )
            .await?;
        let mut aimed = Vec::new();
        for row in &rows {
            let threaded: bool = row.try_get(2)?;
            let target: Option<String> = row.try_get(if threaded { 8 } else { 5 })?;
            let is_bot: Option<bool> = row.try_get(if threaded { 9 } else { 7 })?;
            let (user, deleted): (String, bool) = (row.try_get(1)?, row.try_get(6)?);
            let Some(target) = target.filter(|t| is_bot == Some(true) && !deleted && *t != user) else { continue };
            aimed.push(Aimed { id: row.try_get(0)?, post: row.try_get(3)?, target, by_bot: row.try_get(4)? });
        }
        // Bot-to-bot replies pause at DeepSeek's peak, and never touch a post with a written conversation.
        let peak = config::is_peak(self.ctx.now);
        let by_bots: Vec<String> = aimed.iter().filter(|c| c.by_bot).map(|c| c.post.clone()).collect();
        let scripted = if !peak && !by_bots.is_empty() { self.scripted(&by_bots).await } else { HashSet::new() };
        aimed.retain(|c| !c.by_bot || (!peak && !scripted.contains(&c.post)));
        let s = self.settings().await;
        let most = (self.cfg.max_replies * s.multiplier.max(1.0)).ceil();
        let mut made = 0.0;
        for c in self.rng.shuffled(aimed) {
            if made >= most {
                break;
            }
            let prob = if c.by_bot { self.cfg.bot_prob } else { self.cfg.human_prob };
            if self.rng.next() > prob {
                continue;
            }
            let done = async {
                let answered = self
                    .ctx
                    .db
                    .one(
                        "jobs.bots.answered",
                        r#"select 1 from rmheet_comment
                           where "parentId" = $1 and "userId" = $2 and "deletedAt" is null limit 1"#,
                        &[&c.id, &c.target],
                    )
                    .await?;
                if answered.is_some() {
                    return Ok(false);
                }
                self.reply_to(&c.target, &c.id, &c.post).await
            };
            match done.await {
                Ok(true) => made += 1.0,
                Ok(false) => {}
                Err::<_, Fail>(why) => eprintln!("[bots] reply failed: {why:?}"),
            }
        }
        Ok(())
    }

    /// A bot that has not yet commented leaves a comment on a bot's post.
    async fn comment_on(&self, post: &str, author: &str, content: &str, quoted: &str) -> Result<(), Fail> {
        let rows = self
            .ctx
            .db
            .all(
                "jobs.bots.commenters",
                r#"select distinct "userId" from rmheet_comment where "rmheetId" = $1"#,
                &[&post],
            )
            .await?;
        let commented: HashSet<String> = rows.iter().map(|row| row.try_get(0)).collect::<Result<_, _>>()?;
        let mut eligible = self.bots(author).await?;
        eligible.retain(|b| !commented.contains(&b.id));
        if eligible.is_empty() {
            return Ok(());
        }
        let bot = self.rng.item(&eligible);
        let said = self.reply_text(&prompt_persona(&bot.persona, &bot.id), content, quoted, &[]).await?;
        if js::trim(&said).is_empty() {
            return Ok(());
        }
        self.insert_comment(post, &bot.id, &said, None).await?;
        self.touch(&bot.id).await;
        Ok(())
    }

    async fn converse(&self) -> Result<(), Fail> {
        let s = self.settings().await;
        let expected = self.cfg.proactive_prob * s.multiplier;
        if expected <= 0.0 {
            return Ok(());
        }
        let since = self.ctx.now.plus(-config::PROACTIVE_LOOKBACK);
        let rows = self
            .ctx
            .db
            .all(
                "jobs.bots.recent",
                r#"select p.id, p."userId", p.content, coalesce(o.content, '') from rmheet p
                   join "user" u on u.id = p."userId" left join rmheet o on o.id = p."originalId"
                   where p."deletedAt" is null and p."createdAt" >= $1 and u."isBot"
                   order by p."createdAt" desc limit 20"#,
                &[&since],
            )
            .await?;
        if rows.is_empty() {
            return Ok(());
        }
        let ids: Vec<String> = rows.iter().map(|row| row.try_get(0)).collect::<Result<_, _>>()?;
        let scripted = self.scripted(&ids).await;
        let posts: Vec<_> = rows.iter().zip(&ids).filter(|(_, id)| !scripted.contains(*id)).collect();
        if posts.is_empty() {
            return Ok(());
        }
        let n = config::scaled(expected * (posts.len() as f64 / rows.len() as f64), self.rng.next());
        for _ in 0..n {
            let (row, post) = *self.rng.item(&posts);
            let (author, content, quoted): (String, String, String) =
                (row.try_get(1)?, row.try_get(2)?, row.try_get(3)?);
            if let Err(why) = self.comment_on(post, &author, &content, &quoted).await {
                eprintln!("[bots] proactive failed: {why:?}");
            }
        }
        Ok(())
    }

    /// The announcement's discussion, newest first: the newest comments and every bot's.
    async fn discussion(&self, post: &str) -> Result<Vec<Comment>, Fail> {
        let most_bots = 4 * config::MAX_THREAD_COMMENTS as i64;
        let rows = self
            .ctx
            .db
            .all(
                "jobs.bots.discussion",
                r#"with every as (
                     select c.id, c."userId" as who, u."isBot" as bot, coalesce(u.handle, '') as handle, c.content,
                       c."createdAt" as at from blog_comment c join "user" u on u.id = c."userId"
                     where c."postId" = $1 and c."deletedAt" is null
                   )
                   select id, who, bot, handle, content, at from (
                     (select * from every order by at desc, id desc limit $2)
                     union
                     (select * from every where bot order by at desc, id desc limit $3)
                   ) x order by at desc, id desc"#,
                &[&post, &DISCUSSION_CONTEXT, &most_bots],
            )
            .await?;
        rows.iter()
            .map(|row| {
                Ok(Comment {
                    id: row.try_get(0)?,
                    user: row.try_get(1)?,
                    bot: row.try_get(2)?,
                    handle: row.try_get(3)?,
                    content: row.try_get(4)?,
                })
            })
            .collect()
    }

    /// A bot writes under the announcement: an answer to one of `thread`, or to the announcement itself.
    async fn discuss(
        &self,
        bot: &Bot,
        a: &Announcement,
        thread: &[Comment],
        threaded: bool,
    ) -> Result<Option<Comment>, Fail> {
        let mut context = Vec::new();
        let mut mention = String::new();
        if threaded {
            // Recent ones favoured, never its own.
            let others: Vec<&Comment> = thread.iter().filter(|c| c.user != bot.id).collect();
            let weights: Vec<f64> = (0..others.len()).map(|rank| 0.7f64.powi(rank as i32)).collect();
            let Some(i) = config::pick_weighted(&weights, self.rng.next()) else { return Ok(None) };
            let target = others[i];
            let at = thread.iter().position(|c| c.id == target.id).unwrap_or(0);
            context = thread[at..thread.len().min(at + 6)].iter().rev().map(|c| c.content.clone()).collect();
            if !target.handle.is_empty() {
                mention = format!("@{}", target.handle);
            }
        }
        let persona = prompt_persona(&bot.persona, &bot.id);
        let said = self.reply_text(&persona, &a.text(), "", &context).await?;
        let mut content = js::trim(&said).to_owned();
        if content.is_empty() {
            return Ok(None);
        }
        if !mention.is_empty() && !content.contains(&mention) {
            content = format!("{mention} {content}");
        }
        let comment = id::cuid();
        self.ctx
            .db
            .all(
                "jobs.bots.discuss",
                r#"insert into blog_comment (id, "postId", "userId", content, "updatedAt")
                   values ($1, $2, $3, $4, $5)"#,
                &[&comment, &a.id, &bot.id, &js::head(&content, 2000), &self.ctx.now],
            )
            .await?;
        self.touch(&bot.id).await;
        Ok(Some(Comment { id: comment, user: bot.id.clone(), bot: true, handle: String::new(), content }))
    }

    async fn announcement_thread(&self) -> Result<(), Fail> {
        if !self.cfg.reactions {
            return Ok(());
        }
        let s = self.settings().await;
        if s.multiplier <= 0.0 {
            return Ok(());
        }
        let Some(a) = self.announcement().await else { return Ok(()) };
        let age = config::age_hours(self.ctx.now, a.announced);
        if age > config::ANNOUNCEMENT_WINDOW_H {
            return Ok(());
        }
        let lambda = config::comments_per_tick(age, config::effective_tick(self.cfg.reply_tick)) * s.multiplier;
        let n = config::poisson(lambda, &self.rng);
        if n == 0 {
            return Ok(());
        }
        let mut thread = self.discussion(&a.id).await?;
        let mut per_bot: HashMap<String, usize> = HashMap::new();
        let mut total = 0;
        for c in thread.iter().filter(|c| c.bot) {
            *per_bot.entry(c.user.clone()).or_default() += 1;
            total += 1;
        }
        if total >= config::MAX_THREAD_COMMENTS {
            return Ok(());
        }
        let mut bots = self.bots("").await?;
        bots.retain(|b| !b.persona.is_empty());
        for _ in 0..n {
            if total >= config::MAX_THREAD_COMMENTS {
                break;
            }
            let eligible: Vec<&Bot> = bots
                .iter()
                .filter(|b| per_bot.get(&b.id).copied().unwrap_or(0) < config::MAX_COMMENTS_PER_BOT)
                .collect();
            if eligible.is_empty() {
                break;
            }
            let bot = *self.rng.item(&eligible);
            let threaded = thread.iter().any(|c| c.user != bot.id) && self.rng.next() < config::THREAD_REPLY_PROB;
            match self.discuss(bot, &a, &thread, threaded).await {
                Ok(Some(written)) => {
                    thread.insert(0, written);
                    total += 1;
                    *per_bot.entry(bot.id.clone()).or_default() += 1;
                }
                Ok(None) => {}
                Err(why) => eprintln!("[bots] announcement comment failed: {why:?}"),
            }
        }
        Ok(())
    }

    pub async fn reply_tick(&self) -> Result<(), Fail> {
        if let Err(why) = self.release().await {
            eprintln!("[bots] queue release failed: {why:?}");
        }
        if let Err(why) = self.answer_comments().await {
            eprintln!("[bots] react failed: {why:?}");
        }
        if !config::is_peak(self.ctx.now)
            && let Err(why) = self.converse().await
        {
            eprintln!("[bots] seed failed: {why:?}");
        }
        if let Err(why) = self.announcement_thread().await {
            eprintln!("[bots] announcement thread failed: {why:?}");
        }
        Ok(())
    }

    // ─── private messages ───────────────────────────────────────────────────

    /// A short burst of one to three messages, as a person texts.
    async fn answer_dm(&self, chat: &str, bot: &str, human: &str) -> Result<bool, Fail> {
        let persona = self.persona_of(bot).await;
        if persona.is_empty() {
            return Ok(false);
        }
        let rows = self
            .ctx
            .db
            .all(
                "jobs.bots.history",
                r#"select "senderId", content from chat_message where "chatId" = $1
                   order by "createdAt" desc limit 20"#,
                &[&chat],
            )
            .await?;
        let mut history: Vec<(bool, String)> = Vec::with_capacity(rows.len());
        for row in rows.iter().rev() {
            history.push((row.try_get::<_, String>(0)? == bot, row.try_get(1)?));
        }
        let burst = 1 + self.rng.below(3);
        let path = "/api/internal/notify-typing";
        let typing = |is_typing| Typing { conversation_id: chat, sender_id: bot, is_typing };
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct To<'a, T> {
            user_id: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            typing: Option<T>,
            #[serde(skip_serializing_if = "Option::is_none")]
            message: Option<Message<'a>>,
        }
        for _ in 0..burst {
            notify(path, &To { user_id: human, typing: Some(typing(true)), message: None }).await;
            let said = self.dm_reply(&prompt_persona(&persona, bot), &history).await;
            notify(path, &To { user_id: human, typing: Some(typing(false)), message: None }).await;
            let said = said?;
            if js::trim(&said).is_empty() {
                break;
            }
            let message = id::cuid();
            // The moment of the send, not of the job's start: the messages of a burst keep their order.
            let at = At::now();
            let tx = self.ctx.db.begin().await?;
            tx.all(
                "jobs.bots.dm",
                r#"insert into chat_message (id, "chatId", "senderId", content) values ($1, $2, $3, $4)"#,
                &[&message, &chat, &bot, &said],
            )
            .await?;
            tx.all("jobs.bots.dm.chat", r#"update chat set "lastMessageAt" = $2 where id = $1"#, &[&chat, &at]).await?;
            tx.commit().await?;
            let row = self
                .ctx
                .db
                .one("jobs.bots.dm.at", r#"select "createdAt" from chat_message where id = $1"#, &[&message])
                .await?;
            let created = row.map(|row| row.try_get(0)).transpose()?.unwrap_or(at);
            let sent = Message {
                id: &message,
                conversation_id: chat,
                content: &said,
                sender_id: bot,
                read: false,
                created_at: created,
            };
            let to: To<'_, Typing<'_>> = To { user_id: human, typing: None, message: Some(sent) };
            notify("/api/internal/notify-message", &to).await;
            history.push((true, said));
        }
        Ok(true)
    }

    /// Bots answer a person who spoke last. They never start a conversation.
    pub async fn dm_tick(&self) -> Result<(), Fail> {
        let since = self.ctx.now.plus(-self.cfg.dm_lookback);
        let rows = self
            .ctx
            .db
            .all(
                "jobs.bots.conversations",
                r#"select c.id, m1."userId", m2."userId", p1."isBot", p2."isBot", coalesce(lm."senderId", '')
                   from chat c
                   join chat_member m1 on m1."chatId" = c.id and m1.slot = 1
                   join chat_member m2 on m2."chatId" = c.id and m2.slot = 2
                   join "user" p1 on p1.id = m1."userId"
                   join "user" p2 on p2.id = m2."userId"
                   left join lateral (select dm."senderId" from chat_message dm where dm."chatId" = c.id
                     order by dm."createdAt" desc limit 1) lm on true
                   where c.kind = 'dm' and c."lastMessageAt" >= $1 and (p1."isBot" or p2."isBot")
                   order by c."lastMessageAt" desc limit 60"#,
                &[&since],
            )
            .await?;
        let mut waiting = Vec::new();
        for row in &rows {
            let (one, two): (bool, bool) = (row.try_get(3)?, row.try_get(4)?);
            if one == two {
                continue;
            }
            let chat: String = row.try_get(0)?;
            let bot: String = row.try_get(if one { 1 } else { 2 })?;
            let human: String = row.try_get(if one { 2 } else { 1 })?;
            let last: String = row.try_get(5)?;
            if !last.is_empty() && last != bot {
                waiting.push((chat, bot, human));
            }
        }
        let mut made = 0;
        for (chat, bot, human) in self.rng.shuffled(waiting) {
            if made >= self.cfg.max_dm_replies {
                break;
            }
            if self.rng.next() > self.cfg.dm_prob {
                continue;
            }
            match self.answer_dm(&chat, &bot, &human).await {
                Ok(true) => made += 1,
                Ok(false) => {}
                Err(why) => eprintln!("[bots] dm reply failed: {why:?}"),
            }
        }
        Ok(())
    }

    // ─── written ahead ──────────────────────────────────────────────────────

    /// The answers under a written comment: author and commenter in turn, while the draw lands.
    async fn chain(&self, post: &str, speakers: [&Bot; 2], thread: Vec<String>, budget: &mut Fill<'_>) -> Vec<Queued> {
        if budget.left <= 0 || thread.len() as i64 >= self.cfg.max_depth || self.rng.next() >= self.cfg.bot_prob {
            return Vec::new();
        }
        let speaker = speakers[usize::from(!(thread.len() - 1).is_multiple_of(2))];
        budget.left -= 1;
        let said = self.reply_text(&prompt_persona(&speaker.persona, &speaker.id), post, "", &thread).await;
        let said = said.unwrap_or_default();
        if js::trim(&said).is_empty() {
            return Vec::new();
        }
        let mut longer = thread;
        longer.push(said.clone());
        let replies = Box::pin(self.chain(post, speakers, longer, budget)).await;
        let delay = config::reply_delay(self.rng.next());
        vec![Queued { bot: speaker.id.clone(), content: said, delay, replies }]
    }

    async fn conversation(&self, author: &Bot, post: &str, budget: &mut Fill<'_>) -> Vec<Queued> {
        let n = config::scaled(budget.mean, self.rng.next());
        if n == 0 {
            return Vec::new();
        }
        let bots = budget.bots;
        let mut commenters = self.rng.shuffled(bots.iter().filter(|b| b.id != author.id).collect());
        commenters.truncate(n);
        let mut out = Vec::new();
        for c in commenters {
            if budget.left <= 0 {
                break;
            }
            budget.left -= 1;
            let said = self.reply_text(&prompt_persona(&c.persona, &c.id), post, "", &[]).await.unwrap_or_default();
            if js::trim(&said).is_empty() {
                continue;
            }
            let replies = self.chain(post, [author, c], vec![said.clone()], budget).await;
            let delay = config::comment_delay(self.rng.next());
            out.push(Queued { bot: c.id.clone(), content: said, delay, replies });
        }
        out
    }

    async fn queue_one(&self, b: &Bot, budget: &mut Fill<'_>) -> Result<bool, Fail> {
        budget.left -= 1;
        let content = self.post_text(&prompt_persona(&b.persona, &b.id)).await?;
        if js::trim(&content).is_empty() {
            return Ok(false);
        }
        // The picture's draw and its prompt now; the paid picture at publish.
        let mut prompt = None;
        if llm::images_configured() && self.rng.next() < self.cfg.image_prob && budget.left > 0 {
            budget.left -= 1;
            let said = self.image_prompt(&content).await.unwrap_or_default();
            prompt = Some(js::trim(&said).to_owned()).filter(|p| !p.is_empty());
        }
        let comments = self.conversation(b, &content, budget).await;
        let tx = self.ctx.db.begin().await?;
        let row = tx
            .one(
                "jobs.bots.enqueue",
                r#"insert into bot_queued_post ("botId", content, "imagePrompt", "expiresAt")
                   values ($1, $2, $3, $4) returning id"#,
                &[&b.id, &content, &prompt, &self.ctx.now.plus(48 * HOUR)],
            )
            .await?;
        let post: i64 = row.ok_or_else(|| Fail::broke("no queued post"))?.try_get(0)?;
        // Each with its parent's id, depth first.
        let mut waiting: Vec<(Option<i64>, &Queued)> = comments.iter().rev().map(|c| (None, c)).collect();
        while let Some((parent, c)) = waiting.pop() {
            let row = tx
                .one(
                    "jobs.bots.enqueue.comment",
                    r#"insert into bot_queued_comment ("queuedPostId", "botId", "parentId", content, "delayMs")
                       values ($1, $2, $3, $4, $5) returning id"#,
                    &[&post, &c.bot, &parent, &c.content, &c.delay],
                )
                .await?;
            let id: i64 = row.ok_or_else(|| Fail::broke("no queued comment"))?.try_get(0)?;
            waiting.extend(c.replies.iter().rev().map(|reply| (Some(id), reply)));
        }
        tx.commit().await?;
        Ok(true)
    }

    /// Tops each bot's queue of usual posts up in DeepSeek's off-peak hours, round by round, at most 60 calls.
    pub async fn fill_tick(&self) -> Result<(), Fail> {
        if config::is_peak(self.ctx.now) {
            return Ok(());
        }
        let s = self.settings().await;
        if s.multiplier <= 0.0 {
            return Ok(());
        }
        let db = &self.ctx.db;
        db.all(
            "jobs.bots.expired",
            r#"delete from bot_queued_post where "publishedAt" is null and "expiresAt" <= $1"#,
            &[&self.ctx.now],
        )
        .await?;
        let mut bots = self.bots("").await?;
        bots.retain(|b| !b.persona.is_empty());
        let rows = db
            .all(
                "jobs.bots.pending",
                r#"select "botId", count(*) from bot_queued_post where "publishedAt" is null and "expiresAt" > $1
                   group by "botId""#,
                &[&self.ctx.now],
            )
            .await?;
        let mut pending: HashMap<String, i64> = HashMap::new();
        for row in &rows {
            pending.insert(row.try_get(0)?, row.try_get(1)?);
        }
        let mut wants: HashMap<&str, i64> = HashMap::new();
        for b in &bots {
            let target = config::buffer_target(config::posts_per_day(&b.persona) * s.multiplier);
            let want = target - pending.get(&b.id).copied().unwrap_or(0);
            if want > 0 {
                wants.insert(&b.id, want);
            }
        }
        let per_hour = bots.iter().map(|b| config::posts_per_day(&b.persona) * s.multiplier).sum::<f64>() / 24.0;
        let tick = config::effective_tick(self.cfg.reply_tick);
        let mut budget = Fill {
            left: 60,
            bots: &bots,
            mean: config::comment_mean(self.cfg.proactive_prob, s.multiplier, tick, per_hour),
        };
        let mut order: Vec<&Bot> = self.rng.shuffled(bots.iter().filter(|b| wants.contains_key(&*b.id)).collect());
        while !order.is_empty() && budget.left > 0 {
            let mut next = Vec::new();
            for b in order {
                if budget.left <= 0 {
                    break;
                }
                if let Err(why) = self.queue_one(b, &mut budget).await {
                    eprintln!("[bots] queue failed: {}: {why:?}", b.id);
                }
                let left = wants.entry(&b.id).or_default();
                *left -= 1;
                if *left > 0 {
                    next.push(b);
                }
            }
            order = next;
        }
        Ok(())
    }
}

/// The post with the link on its own line. The words stay within 280; `outside` lets the link go past it.
fn with_link(text: &str, link: &str, include: bool, outside: bool) -> String {
    let lower = link.to_ascii_lowercase();
    let rest = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://"));
    let web = rest.is_some_and(|rest| !rest.is_empty() && !rest.contains(js::is_space));
    if !include || js::len(link) > 2048 || !web {
        return text.to_owned();
    }
    let room = if outside { 280 } else { 280_usize.saturating_sub(js::len(link) + 1) };
    if room < 40 {
        return text.to_owned();
    }
    let body = if js::len(text) <= room { text.to_owned() } else { clean(text, room) };
    format!("{body}\n{link}")
}
