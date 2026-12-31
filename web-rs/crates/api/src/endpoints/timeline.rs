//! The feed (`GET` of `lib/feed/api/rmharks.server.ts`, `lib/feed/timeline.ts`, `lib/feed/ranking.ts`,
//! `lib/feed/personalize.server.ts`, `lib/feed/page-reconcile.server.ts`).
//!
//! Three things of it stay Node's (`Fail::Node`): the first page while an election is near, since its card needs live
//! results; the first page of a member with a scheduled post that is due, since that read publishes it; and a cursor
//! that neither server made.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use http::{Method, header};
use serde::{Deserialize, Serialize};

use crate::App;
use crate::cache::Keep;
use crate::cursor::Cursor;
use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::limit::Limit;
use crate::people::{self, Person};
use crate::posts::{self, Card, Post};
use crate::reply::Reply;
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::GET, "/api/rmharks", timeline).for_whom(Who::Anybody)]
}

/// ×4 like every limit: well above what typing asks.
const SEARCH: Limit = Limit::new("feed:search", 40.0, 60_000);

/// `TimelineResult`. In both servers' cache as Node stores it.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    items: Vec<Item>,
    next_cursor: Option<String>,
    has_more: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    empty: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    muted_words: Option<Vec<String>>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(untagged, try_from = "Raw")]
enum Item {
    Post(Box<Card>),
    /// A game, an app or a Log. Nothing in it depends on who reads.
    News(Json),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Raw {
    Post(Box<Card>),
    News(Json),
}

/// A post this server cannot read must not go out unchecked as something else: such a page is made anew.
impl TryFrom<Raw> for Item {
    type Error = &'static str;
    fn try_from(raw: Raw) -> Result<Item, Self::Error> {
        match raw {
            Raw::Post(card) => Ok(Item::Post(card)),
            Raw::News(item) if item.get("type").and_then(Json::as_str).is_none_or(|kind| kind == "rmhark") => {
                Err("a post that is not whole")
            }
            Raw::News(item) => Ok(Item::News(item)),
        }
    }
}

impl Item {
    fn post(&self) -> Option<&Card> {
        match self {
            Item::Post(card) => Some(card),
            Item::News(_) => None,
        }
    }

    fn created_at(&self) -> At {
        match self {
            Item::Post(card) => card.created_at,
            Item::News(item) => item.get("createdAt").and_then(Json::as_str).and_then(At::parse).unwrap_or(At(0)),
        }
    }
}

/// Where the next page begins: a repost has a place of its own.
fn cursor_at(card: &Card) -> String {
    Cursor::write(card.created_at, card.id.strip_prefix("repost:").unwrap_or(&card.id))
}

/// `GetTimelineParams`.
struct Ask {
    viewer: Option<String>,
    following: bool,
    filter: String,
    cursor: Option<Cursor>,
    limit: usize,
    search: Option<String>,
}

async fn timeline(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let filter = query.first("filter").filter(|filter| !filter.is_empty()).unwrap_or("all").to_owned();
    let ask = Ask {
        viewer: ctx.member().map(|user| user.id.clone()),
        following: query.first("feed") == Some("following") || filter == "friends",
        filter,
        cursor: Cursor::of(query.first("cursor"))?,
        limit: js::page_size(query.first("limit"), 20, 50) as usize,
        search: query.first("search").filter(|search| !search.is_empty()).map(str::to_owned),
    };
    let is_first = ask.cursor.is_none();
    if is_first && !ask.following && ask.search.is_none() && election_is_near(At::now()) {
        return Err(Fail::Node);
    }
    if is_first
        && let Some(viewer) = &ask.viewer
        && something_is_due(&ctx.app, viewer).await
    {
        return Err(Fail::Node);
    }
    // A search reads much for little asking, so it is for members, and not for all of a member's time.
    if ask.search.as_ref().is_some_and(|search| !js::trim(search).is_empty()) {
        let Some(viewer) = &ask.viewer else {
            return Ok(Reply::error(401, "Sign in to search"));
        };
        if let Some(refused) = ctx.limiter.check(&SEARCH, viewer).await {
            let wait = refused.headers.get(header::RETRY_AFTER).and_then(|wait| wait.to_str().ok()).unwrap_or("60");
            let reply = Reply::error(429, "Searching too fast, please slow down");
            return Ok(reply.header(header::RETRY_AFTER, wait));
        }
    }
    let mut page = page(&ctx.app, Arc::new(ask)).await?;
    // A post past its time is gone at once, though a kept page still has it.
    let now = At::now();
    page.items.retain(|item| item.post().and_then(|card| card.expires_at).is_none_or(|end| end > now));
    Reply::json(&page)
}

/// Whether `for_you` can say what Node's `getTimeline` says today.
pub(super) fn for_you_is_ours() -> bool {
    !election_is_near(At::now())
}

/// A member's first page of the For-You feed, for the desk that looks at it (`lib/safety/view-as.server.ts`).
pub(super) async fn for_you(app: &Arc<App>, viewer: &str, limit: usize) -> Result<Json, Fail> {
    let ask = Ask {
        viewer: Some(viewer.to_owned()),
        following: false,
        filter: "all".to_owned(),
        cursor: None,
        limit,
        search: None,
    };
    let mut page = page(app, Arc::new(ask)).await?;
    let now = At::now();
    page.items.retain(|item| item.post().and_then(|card| card.expires_at).is_none_or(|end| end > now));
    Json::parse(&js::stringify(&page)?).ok_or_else(|| Fail::broke("a page that is no JSON"))
}

/// Whether the feed may hold the election's card: from 45 days before a general election (2 to 8 November) to the third
/// day after. A few days more on both sides cost only that Node answers.
fn election_is_near(now: At) -> bool {
    let (year, month, day) = now.date();
    year % 2 == 0 && ((9, 15)..=(11, 14)).contains(&(month, day))
}

/// Whether the member has a scheduled post to publish, asked once a minute at most. Node publishes it as it answers.
async fn something_is_due(app: &Arc<App>, viewer: &str) -> bool {
    let load = async || {
        let sql = r#"select exists (select 1 from scheduled_post
            where "userId" = $1 and "publishedId" is null and "scheduledAt" <= $2)"#;
        let args: [&dyn Arg; 2] = [&viewer, &At::now()];
        let row = app.db.one("scheduledPost.due", sql, &args).await?;
        Ok(row.map(|row| row.try_get::<_, bool>(0)).transpose()?.unwrap_or(false))
    };
    // While one is due nothing is kept.
    let ttl = |due: &bool| Duration::from_secs(if *due { 0 } else { 60 });
    let due = app.cache.through(&format!("rs:scheduled-due:{viewer}"), Keep::ms(60_000).here(), ttl, load).await;
    due.is_ok_and(|due| *due)
}

/// `getTimelineUnfiltered`.
async fn page(app: &Arc<App>, ask: Arc<Ask>) -> Result<Page, Fail> {
    let is_plain = ask.cursor.is_none() && ask.search.is_none();
    let Some(viewer) = ask.viewer.clone() else {
        if !(is_plain && !ask.following && ask.filter == "all") {
            return Ok(said(assembled(app, &ask).await?, &[]));
        }
        let key = format!("timeline:anon:v2:first:{}", ask.limit);
        let (of, ask) = (app.clone(), ask.clone());
        let load = async move || Ok(said(assembled(&of, &ask).await?, &[]));
        let page = app.cache.aging(&key, Keep::ms(30_000), Duration::from_secs(120), load).await?;
        return Ok((*page).clone());
    };
    let words = visible::muted_words(app, Some(&viewer));
    if !is_plain {
        let (page, words) = tokio::try_join!(assembled(app, &ask), words)?;
        return Ok(said(page, &words));
    }
    // One member's first page, as it was before the words they mute were taken out. Every time it is served from memory,
    // who may see what is asked of the database again.
    let surface = if ask.following { "following" } else { "foryou" };
    let key = format!("feed:v3:{surface}:{}:{viewer}:{}", ask.filter, ask.limit);
    let words = words.await?;
    let mut again = false;
    loop {
        let (of, asked) = (app.clone(), ask.clone());
        let load = async move || assembled(&of, &asked).await;
        let (page, is_new) = app.cache.aging_or_new(&key, Keep::ms(15_000), Duration::from_secs(45), load).await?;
        let mut page = (*page).clone();
        if !is_new && checked(app, &mut page.items, &viewer, ask.following).await? && !again {
            app.cache.drop_key(&key).await;
            again = true;
            continue;
        }
        return Ok(said(page, &words));
    }
}

/// A page as it is answered: without the posts that say a muted word, and with those words, for the posts that the
/// browser hears of later.
fn said(mut page: Page, words: &[String]) -> Page {
    if !words.is_empty() {
        page.items.retain(|item| item.post().is_none_or(|card| !visible::is_muted(card, words)));
    }
    page.muted_words = Some(words.to_vec());
    page
}

/// Whom and what a member's feed is made of and leaves out.
#[derive(Default)]
struct Taste {
    follows: Vec<String>,
    hidden: Vec<String>,
    circles: Vec<String>,
    muted_tags: Vec<String>,
    /// Whose reposts they turned off.
    no_reposts: Vec<String>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Signals {
    less_authors: Vec<String>,
    muted_tags: Vec<String>,
    followed_tags: Vec<String>,
}

async fn signals(app: &App, viewer: &str) -> Result<Vec<String>, Fail> {
    let load = async || {
        let mut found = Signals::default();
        let sql = r#"select kind, "targetId" from feed_signal where "userId" = $1"#;
        for row in &app.db.all("feedSignal.own", sql, &[&viewer]).await? {
            let (kind, target): (String, String) = (row.try_get(0)?, row.try_get(1)?);
            match kind.as_str() {
                "less_author" => found.less_authors.push(target),
                "mute_tag" => found.muted_tags.push(target),
                "follow_tag" => found.followed_tags.push(target),
                _ => {}
            }
        }
        Ok(found)
    };
    Ok(app.cache.get(&format!("feed-signals:{viewer}"), Keep::ms(60_000).here(), load).await?.muted_tags.clone())
}

/// `getRepostMutedIds`. A list that cannot be read is empty, as in Node: it is a wish, not a protection.
async fn repost_mutes(app: &App, viewer: &str) -> Vec<String> {
    let sql = r#"select "targetId" from repost_mute where "userId" = $1 order by id limit 1000"#;
    let load = async || visible::ids(app, "repostMute.own", sql, viewer).await;
    match app.cache.get(&format!("repost-mutes:{viewer}"), Keep::ms(30_000), load).await {
        Ok(ids) => (*ids).clone(),
        Err(error) => {
            eprintln!("[api] whose reposts {viewer} turned off: {error:?}");
            Vec::new()
        }
    }
}

/// `getFollowingIds`.
pub(crate) async fn follows(app: &App, viewer: &str) -> Result<Vec<String>, Fail> {
    let sql = r#"select "followingId" from follow where "followerId" = $1 order by "createdAt" desc, id limit 5000"#;
    let load = async || visible::ids(app, "follow.ids", sql, viewer).await;
    Ok((*app.cache.get(&format!("following-ids:{viewer}"), Keep::ms(30_000), load).await?).clone())
}

async fn taste(app: &App, viewer: Option<&str>) -> Result<Taste, Fail> {
    let Some(viewer) = viewer else { return Ok(Taste::default()) };
    let circles = r#"select "ownerId" from close_friend where "memberId" = $1"#;
    let more = async { Ok((visible::hidden(app, Some(viewer)).await, repost_mutes(app, viewer).await)) };
    let (follows, (hidden, no_reposts), circles, muted_tags) = tokio::try_join!(
        follows(app, viewer),
        more,
        visible::ids(app, "closeFriend.circles", circles, viewer),
        signals(app, viewer),
    )?;
    Ok(Taste { follows, hidden, circles, muted_tags, no_reposts })
}

/// `audienceWhere`: supporters' posts are in nobody's feed but their author's.
fn audience(sql: &mut Sql, viewer: Option<&str>, taste: &Taste) {
    let Some(viewer) = viewer else {
        sql.push(" and p.audience = 'PUBLIC'");
        return;
    };
    let (viewer, follows, circles) =
        (sql.arg(viewer.to_owned()), sql.arg(taste.follows.clone()), sql.arg(taste.circles.clone()));
    sql.push(&format!(
        r#" and (p.audience = 'PUBLIC' or p."userId" = {viewer}
            or (p.audience = 'FOLLOWERS' and p."userId" = any({follows}))
            or (p.audience = 'CIRCLE' and p."userId" = any({circles})))"#
    ));
}

/// A post, or somebody's repost of it.
struct Entry {
    post: Post,
    repost: Option<(String, At, String)>,
}

impl Entry {
    fn key(&self) -> (At, &str) {
        self.repost.as_ref().map_or((self.post.created_at, &self.post.id), |(id, at, _)| (*at, id))
    }
}

/// The newest posts and reposts that belong on the page, the newest first, without a repost of what is just above it.
async fn entries(app: &App, ask: &Ask, taste: &Taste) -> Result<Vec<Entry>, Fail> {
    let viewer = ask.viewer.as_deref();
    let found = match &ask.search {
        None => None,
        Some(search) => {
            // The index of words, and not a look through every post.
            let sql = r#"select id from rmheet where "deletedAt" is null
                and content_tsv @@ websearch_to_tsquery('simple', $1)
                order by "createdAt" desc, id desc limit 1000"#;
            Some(visible::ids(app, "rmheet.search", sql, search).await?)
        }
    };
    let among = |sql: &mut Sql| {
        if let Some(found) = &found {
            let found = sql.arg(found.clone());
            sql.push(&format!(" and p.id = any({found})"));
        }
    };
    let without_tags = |sql: &mut Sql| {
        if !ask.following && !taste.muted_tags.is_empty() {
            let tags = sql.arg(taste.muted_tags.clone());
            sql.push(&format!(
                r#" and not exists (select 1 from post_hashtag ph join hashtag h on h.id = ph."hashtagId"
                    where ph."rmheetId" = p.id and h.tag = any({tags}))"#
            ));
        }
    };
    let followed: Vec<String> = taste.follows.iter().filter(|id| !taste.hidden.contains(id)).cloned().collect();
    let limit = ask.limit;

    let own = posts::rows(app, "rmheet.feed", viewer, async |sql| {
        // The posts of a community, the parts of a thread, and those that a story or a daily question is discussed under
        // have places of their own.
        sql.push(
            r#" and p."deletedAt" is null and p."communityId" is null and p."threadRootId" is null
                and p.kind not in ('news', 'qotd')"#,
        );
        if ask.following {
            let (authors, circles) = (sql.arg(followed.clone()), sql.arg(taste.circles.clone()));
            sql.push(&format!(
                r#" and p."userId" = any({authors}) and (p.audience in ('PUBLIC', 'FOLLOWERS')
                    or (p.audience = 'CIRCLE' and p."userId" = any({circles})))"#
            ));
        } else {
            visible::not_by(sql, "p", taste.hidden.clone());
            audience(sql, viewer, taste);
            without_tags(sql);
        }
        among(sql);
        if let Some(cursor) = &ask.cursor {
            cursor.before(sql, "p");
        }
        sql.push(&format!(r#" order by p."createdAt" desc, p.id desc limit {limit}"#));
        Ok(())
    });
    let reposts = async {
        let mut sql = Sql::new("select ");
        posts::columns(&mut sql, viewer);
        sql.push(
            r#", rp.id, rp."createdAt", rp."userId" from rmheet_repost rp join rmheet p on p.id = rp."rmheetId"
            where p."deletedAt" is null and p."communityId" is null"#,
        );
        visible::not_by(&mut sql, "p", taste.hidden.clone());
        audience(&mut sql, viewer, taste);
        without_tags(&mut sql);
        among(&mut sql);
        let mut not_by = taste.no_reposts.clone();
        if ask.following {
            let authors = sql.arg(followed.clone());
            sql.push(&format!(r#" and rp."userId" = any({authors})"#));
        } else {
            not_by.extend(taste.hidden.iter().cloned());
        }
        visible::not_by(&mut sql, "rp", not_by);
        if let Some(cursor) = &ask.cursor {
            cursor.before(&mut sql, "rp");
        }
        sql.push(&format!(r#" order by rp."createdAt" desc, rp.id desc limit {limit}"#));
        let rows = sql.all(&app.db, "rmheetRepost.feed").await?;
        let entry = |row: &tokio_postgres::Row| {
            let at = posts::WIDTH;
            Ok(Entry {
                post: Post::read(row)?,
                repost: Some((row.try_get(at)?, row.try_get(at + 1)?, row.try_get(at + 2)?)),
            })
        };
        rows.iter().map(entry).collect::<Result<Vec<_>, Fail>>()
    };
    let (own, reposts) = tokio::try_join!(own, reposts)?;
    let mut entries: Vec<Entry> = own.into_iter().map(|post| Entry { post, repost: None }).chain(reposts).collect();
    entries.sort_by(|a, b| {
        let (a, b) = (a.key(), b.key());
        b.0.cmp(&a.0).then_with(|| js::compare_ids(b.1, a.1))
    });
    // `deduplicateReposts`.
    let mut kept: Vec<Entry> = Vec::new();
    for entry in entries {
        let is_near = |entry: &Entry| kept.iter().rev().take(2).any(|other| other.post.id == entry.post.id);
        if entry.repost.is_none() || !is_near(&entry) {
            kept.push(entry);
        }
    }
    kept.truncate(limit);
    Ok(kept)
}

async fn cards(app: &App, entries: &[Entry], viewer: Option<&str>) -> Result<Vec<Card>, Fail> {
    let posts: Vec<&Post> = entries.iter().map(|entry| &entry.post).collect();
    let by: Vec<String> = entries.iter().filter_map(|entry| Some(entry.repost.as_ref()?.2.clone())).collect();
    let (mut cards, people) = tokio::try_join!(posts::feed_cards(app, &posts, viewer), people::known(app, &by))?;
    for (card, entry) in cards.iter_mut().zip(entries) {
        if let Some((id, at, by)) = &entry.repost {
            card.actual_id = Some(std::mem::replace(&mut card.id, format!("repost:{id}")));
            card.created_at = *at;
            card.reposted_by = Some(people.get(by).cloned().unwrap_or_else(|| Arc::new(Person::nameless(by))));
            (card.edited, card.thread_reply_count) = (None, None);
        }
    }
    Ok(cards)
}

/// What a member liked lately: authors and hashtags with a weight of up to one. Node keeps it under the same key.
#[derive(Default, Serialize, Deserialize)]
struct Interest {
    a: Vec<(String, f64)>,
    t: Vec<(String, f64)>,
}

/// `extractTags`: `/#(\w{2,50})/g`.
fn hashtags(text: &str) -> Vec<String> {
    let mut tags = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('#') {
        rest = &rest[at + 1..];
        let long = rest.bytes().take(50).take_while(|c| c.is_ascii_alphanumeric() || *c == b'_').count();
        if long >= 2 {
            tags.push(rest[..long].to_ascii_lowercase());
            rest = &rest[long..];
        }
    }
    tags
}

async fn interest(app: &App, viewer: &str) -> Interest {
    let load = async || {
        let sql = r#"select p."userId", p.content from rmheet_like l join rmheet p on p.id = l."rmheetId"
            where l."userId" = $1 order by l."createdAt" desc, l.id limit 80"#;
        let mut counts: [Vec<(String, f64)>; 2] = Default::default();
        let mut count = |which: usize, name: String| {
            let of = &mut counts[which];
            match of.iter_mut().find(|(known, _)| *known == name) {
                Some((_, count)) => *count += 1.0,
                None => of.push((name, 1.0)),
            }
        };
        for row in &app.db.all("rmheetLike.interest", sql, &[&viewer]).await? {
            let (author, content): (String, String) = (row.try_get(0)?, row.try_get(1)?);
            if author != viewer {
                count(0, author);
            }
            hashtags(&content).into_iter().for_each(|tag| count(1, tag));
        }
        for of in &mut counts {
            let most = of.iter().map(|(_, count)| *count).fold(0.0, f64::max);
            of.iter_mut().for_each(|(_, count)| *count /= most);
        }
        let [a, t] = counts;
        Ok(Interest { a, t })
    };
    match app.cache.get(&format!("interest:{viewer}"), Keep::ms(300_000), load).await {
        Ok(found) => Interest { a: found.a.clone(), t: found.t.clone() },
        Err(error) => {
            eprintln!("[api] what {viewer} likes: {error:?}");
            Interest::default()
        }
    }
}

/// `scoreCandidate`. On the real numbers, also where the card hides them.
fn score(card: &Card, counts: [i32; 4], now: At, follows: &HashSet<&str>, interest: &Interest) -> f64 {
    let hours = ((now.0 - card.created_at.0) as f64 / 3_600_000.0).max(0.0);
    let recency = 0.5f64.powf(hours / 6.0);
    let [likes, comments, reposts, views] = counts.map(f64::from);
    let velocity = (likes + reposts * 2.0 + comments * 1.5 + views * 0.05) / (hours + 2.0);
    let affinity = if follows.contains(card.user.id.as_str()) { 1.25 } else { 1.0 };
    let weight = |of: &[(String, f64)], name: &str| of.iter().find(|(known, _)| known == name).map_or(0.0, |(_, w)| *w);
    let topic: f64 = hashtags(&card.content).iter().map(|tag| weight(&interest.t, tag)).sum();
    let personal = 1.0 + (weight(&interest.a, &card.user.id) * 0.6 + topic * 0.4).min(1.5);
    // What was posted in the last quarter of an hour is above everything.
    let fresh = if hours < 0.25 { 1_000_000.0 - hours } else { 0.0 };
    fresh + (recency * 3.0 + velocity.ln_1p()) * affinity * personal
}

/// `getFollowingTimeline` and `getForYouTimeline`.
async fn assembled(app: &App, ask: &Ask) -> Result<Page, Fail> {
    let viewer = ask.viewer.as_deref();
    let nothing = Page { items: Vec::new(), next_cursor: None, has_more: false, empty: Some(true), muted_words: None };
    if ask.following && viewer.is_none() {
        return Ok(nothing);
    }
    let taste = taste(app, viewer).await?;
    if ask.following {
        if taste.follows.iter().all(|id| taste.hidden.contains(id)) {
            return Ok(nothing);
        }
        let cards = cards(app, &entries(app, ask, &taste).await?, viewer).await?;
        let next = cards.last().filter(|_| cards.len() == ask.limit).map(cursor_at);
        let items = cards.into_iter().map(|card| Item::Post(Box::new(card))).collect();
        return Ok(Page { items, has_more: next.is_some(), next_cursor: next, ..nothing }.found());
    }

    let is_first = ask.cursor.is_none();
    let posts = async {
        if !(matches!(ask.filter.as_str(), "all" | "rmhark") || ask.search.is_some()) {
            return Ok(Vec::new());
        }
        let interest = async {
            match viewer.filter(|_| is_first) {
                Some(viewer) => interest(app, viewer).await,
                None => Interest::default(),
            }
        };
        let (interest, entries) = tokio::join!(interest, entries(app, ask, &taste));
        let entries = entries?;
        let cards = cards(app, &entries, viewer).await?;
        let (now, follows) = (At::now(), taste.follows.iter().map(String::as_str).collect());
        let mut scored: Vec<(f64, Card)> = cards
            .into_iter()
            .zip(&entries)
            .map(|(card, entry)| (score(&card, entry.post.counts, now, &follows, &interest), card))
            .collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0));
        Ok(scored.into_iter().map(|(_, card)| Item::Post(Box::new(card))).collect::<Vec<_>>())
    };
    let news =
        async { if is_first && ask.search.is_none() { announcements(app, &ask.filter).await } else { Ok(Vec::new()) } };
    let (posts, news) = tokio::try_join!(posts, news)?;
    let newest_first = |items: &mut Vec<Item>| items.sort_by_key(|item| std::cmp::Reverse(item.created_at()));
    let mut items = Vec::new();
    if ask.filter == "all" {
        // Three posts, then something new on the site.
        let mut news = news;
        newest_first(&mut news);
        let (mut posts, mut news) = (posts.into_iter(), news.into_iter());
        while items.len() < ask.limit && posts.len() + news.len() > 0 {
            items.extend(posts.by_ref().take(3.min(ask.limit - items.len())));
            if items.len() < ask.limit {
                items.extend(news.next());
            }
        }
    } else {
        items = posts;
        items.extend(news);
        newest_first(&mut items);
        items.truncate(ask.limit);
    }
    let last = items.iter().rev().find_map(Item::post).filter(|_| items.len() == ask.limit);
    let next = last.map(cursor_at);
    Ok(Page { items, has_more: next.is_some(), next_cursor: next, ..nothing }.found())
}

impl Page {
    fn found(self) -> Page {
        Page { empty: None, ..self }
    }
}

/// `getStaticAnnouncementItems`: the site's games, apps and Logs.
async fn announcements(app: &App, filter: &str) -> Result<Vec<Item>, Fail> {
    let is = |kind: &str| filter == "all" || filter == kind;
    let of = &app.build.announcements;
    let mut items: Vec<Item> = Vec::new();
    if is("game") {
        items.extend(of.games.iter().cloned().map(Item::News));
    }
    if is("app") {
        items.extend(of.apps.iter().cloned().map(Item::News));
    }
    if is("blog") {
        let logs = app.cache.get("rs:feed:logs", Keep::ms(60_000).here(), async || logs(app).await).await?;
        items.extend(logs.iter().cloned().map(Item::News));
    }
    Ok(items)
}

async fn logs(app: &App) -> Result<Vec<Json>, Fail> {
    let sql = r#"select slug, title, date, description, image, tags from blog_post
        where status = 'published' and "publishedAt" <= $1 and not "newsroomOnly" order by date desc"#;
    let text = |text: String| Json::String(text);
    let log = |row: &tokio_postgres::Row| {
        let (slug, date): (String, String) = (row.try_get(0)?, row.try_get(2)?);
        let at = match date.as_str() {
            "" => "2025-01-01T00:00:00.000Z".to_owned(),
            // A date that only JavaScript reads.
            date => At::parse(date).ok_or(Fail::Node)?.to_string(),
        };
        let (image, tags): (Option<String>, Option<Vec<String>>) = (row.try_get(4)?, row.try_get(5)?);
        let fields = [
            ("id", text(format!("blog:{slug}"))),
            ("type", text("blog".to_owned())),
            ("createdAt", text(at)),
            ("title", text(row.try_get(1)?)),
            ("description", text(row.try_get(3)?)),
            ("href", text(format!("/blog/{slug}"))),
            ("imagePath", image.map_or(Json::Null, text)),
            ("tags", Json::Array(tags.unwrap_or_default().into_iter().map(text).collect())),
        ];
        Ok(Json::Object(fields.map(|(name, value)| (name.to_owned(), value)).into()))
    };
    app.db.all("blogPost.feed", sql, &[&At::now()]).await?.iter().map(log).collect()
}

/// What decides about a kept card, as it is now.
struct Now {
    author: String,
    audience: String,
    /// It was deleted, or is a community's now.
    gone: bool,
    image_alts: Vec<String>,
    gif_alt: Option<String>,
    is_sensitive: bool,
    content_warning: Option<String>,
    tags: Vec<String>,
    unlocked: bool,
    hides_counts: Option<bool>,
}

async fn as_it_is(app: &App, ids: &Vec<String>, viewer: &str) -> Result<HashMap<String, Now>, Fail> {
    let sql = r#"select p.id, p."userId", p.audience::text, p."deletedAt" is not null or p."communityId" is not null,
            p."imageAlts", p."gifAlt", p."isSensitive", p."contentWarning",
            array(select h.tag from post_hashtag ph join hashtag h on h.id = ph."hashtagId" where ph."rmheetId" = p.id),
            exists (select 1 from post_unlock u where u."rmheetId" = p.id and u."userId" = $2),
            (select up."hideCountsOnMine" from user_profile up where up."userId" = p."userId")
        from rmheet p where p.id = any($1)"#;
    let now = |row: &tokio_postgres::Row| {
        let now = Now {
            author: row.try_get(1)?,
            audience: row.try_get(2)?,
            gone: row.try_get(3)?,
            image_alts: row.try_get(4)?,
            gif_alt: row.try_get(5)?,
            is_sensitive: row.try_get(6)?,
            content_warning: row.try_get(7)?,
            tags: row.try_get(8)?,
            unlocked: row.try_get(9)?,
            hides_counts: row.try_get(10)?,
        };
        Ok((row.try_get(0)?, now))
    };
    app.db.all("rmheet.asItIs", sql, &[ids, &viewer]).await?.iter().map(now).collect()
}

/// Whom of `people` the viewer has a row with, in one of the tables that say who may read what.
async fn among(app: &App, sql: &str, viewer: &str, people: HashSet<String>) -> Result<HashSet<String>, Fail> {
    if people.is_empty() {
        return Ok(people);
    }
    let people: Vec<String> = people.into_iter().collect();
    let rows = app.db.all("feed.relations", sql, &[&viewer, &people]).await?;
    rows.iter().map(|row| Ok(row.try_get(0)?)).collect()
}

fn alts(urls: &Option<Vec<String>>, alts: &[String]) -> Option<Vec<String>> {
    let urls = urls.as_ref().filter(|urls| !urls.is_empty())?;
    Some((0..urls.len()).map(|at| alts.get(at).cloned().unwrap_or_default()).collect())
}

/// `reconcileCachedPage`: takes out of a kept page what its reader may not see any more, and brings up to date what an
/// author may change at any time. True when something was paid for or shown again since, so the page must be made anew.
async fn checked(app: &App, items: &mut Vec<Item>, viewer: &str, following: bool) -> Result<bool, Fail> {
    let distinct = |ids: HashSet<&str>| ids.into_iter().map(str::to_owned).collect::<Vec<_>>();
    let ids = distinct(items.iter().filter_map(Item::post).map(Card::post).collect());
    if ids.is_empty() {
        return Ok(false);
    }
    let quoted = distinct(items.iter().filter_map(|item| Some(item.post()?.original.as_ref()?.id.as_str())).collect());
    let originals = async {
        if quoted.is_empty() {
            return Ok((HashMap::new(), HashSet::new()));
        }
        let found = posts::rows(app, "rmheet.quoted", None, async |sql| {
            let ids = sql.arg(quoted.clone());
            sql.push(&format!(" and p.id = any({ids})"));
            Ok(())
        });
        let hide = r#"select p.id from rmheet p join user_profile up on up."userId" = p."userId"
            where up."hideCountsOnMine" and p."userId" <> $1 and p.id = any($2)"#;
        let (found, hide) = tokio::try_join!(found, among(app, hide, viewer, quoted.iter().cloned().collect()))?;
        Ok((found.into_iter().map(|post| (post.id.clone(), post)).collect::<HashMap<_, _>>(), hide))
    };
    let feed = async { Ok((visible::hidden(app, Some(viewer)).await, repost_mutes(app, viewer).await)) };
    let ((hidden, no_reposts), blocked, (originals, quiet), rows, muted_tags) = tokio::try_join!(
        feed,
        // Whom the viewer has hidden may be unknown. Who blocked whom may not.
        visible::blocked(app, Some(viewer)),
        originals,
        as_it_is(app, &ids, viewer),
        signals(app, viewer),
    )?;

    let (mut ask_follow, mut ask_circle) = (HashSet::new(), HashSet::new());
    for card in items.iter().filter_map(Item::post) {
        let Some(now) = rows.get(card.post()) else { continue };
        if following {
            ask_follow.insert(card.reposted_by.as_ref().map_or(&now.author, |by| &by.id).clone());
        }
        match now.audience.as_str() {
            "FOLLOWERS" => drop(ask_follow.insert(now.author.clone())),
            "CIRCLE" => drop(ask_circle.insert(now.author.clone())),
            _ => {}
        }
    }
    let follow = r#"select "followingId" from follow where "followerId" = $1 and "followingId" = any($2)"#;
    let circle = r#"select "ownerId" from close_friend where "memberId" = $1 and "ownerId" = any($2)"#;
    let (followed, circles) =
        tokio::try_join!(among(app, follow, viewer, ask_follow), among(app, circle, viewer, ask_circle))?;

    let is_hidden = |id: &String| hidden.contains(id) || blocked.contains(id);
    let mut is_stale = false;
    items.retain_mut(|item| {
        let Item::Post(card) = item else { return true };
        let Some(now) = rows.get(card.post()).filter(|now| !now.gone) else { return false };
        let by = card.reposted_by.as_ref().map(|by| &by.id);
        let is_own = now.author == viewer;
        let may_read = match now.audience.as_str() {
            "PUBLIC" => true,
            "FOLLOWERS" => is_own || followed.contains(&now.author),
            "CIRCLE" => is_own || circles.contains(&now.author),
            _ => is_own,
        };
        let is_followed =
            !following || followed.contains(by.unwrap_or(&now.author)) && !(by.is_none() && now.audience == "PRIVATE");
        if !may_read
            || !is_followed
            || is_hidden(&now.author)
            || by.is_some_and(|by| is_hidden(by) || no_reposts.contains(by))
            || now.tags.iter().any(|tag| muted_tags.contains(tag))
        {
            return false;
        }
        is_stale |= card.locked && now.unlocked;
        is_stale |= card.counts.like_count.is_none() && now.hides_counts == Some(false);

        if let Some(quote) = &mut card.original {
            match originals.get(&quote.id) {
                Some(post) if post.deleted_at.is_none() => {
                    if post.is_quotable(Some(viewer), &blocked) {
                        if let Some(alts) = alts(&quote.image_urls, &post.image_alts) {
                            quote.image_alts = Some(alts);
                        }
                        if quote.gif_url.as_ref().is_some_and(|url| !url.is_empty()) {
                            quote.gif_alt.clone_from(&post.gif_alt);
                        }
                        quote.is_sensitive = Some(post.is_sensitive);
                        quote.content_warning.clone_from(&post.content_warning);
                        if quiet.contains(&post.id) {
                            quote.counts = Default::default();
                        }
                    } else {
                        quote.withhold(false);
                    }
                }
                _ => quote.withhold(true),
            }
        }
        if let Some(alts) = alts(&card.image_urls, &now.image_alts) {
            card.image_alts = Some(alts);
        }
        if card.gif_url.as_ref().is_some_and(|url| !url.is_empty()) {
            card.gif_alt.clone_from(&now.gif_alt);
        }
        card.is_sensitive = now.is_sensitive;
        card.content_warning.clone_from(&now.content_warning);
        if let Some(poll) = &mut card.poll {
            poll.told_to(Some(viewer), &now.author);
        }
        if now.hides_counts == Some(true) && !is_own {
            card.counts = Default::default();
        }
        true
    });
    Ok(is_stale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hashtag_is_two_letters_or_more() {
        assert_eq!(hashtags("#Ab #a ##cd é#ü #x_1! #"), ["ab", "cd", "x_1"]);
        assert_eq!(hashtags(&format!("#{}#yy", "x".repeat(60))), ["x".repeat(50), "yy".to_owned()]);
    }

    #[test]
    fn a_kept_post_that_is_not_whole_is_no_page() {
        let page = |item: &str| {
            serde_json::from_str::<Page>(&format!(r#"{{"items":[{item}],"nextCursor":null,"hasMore":false}}"#))
        };
        assert!(page(r#"{"type":"blog","id":"blog:x"}"#).is_ok());
        assert!(page(r#"{"type":"rmhark","id":"x"}"#).is_err() && page(r#"{"id":"x"}"#).is_err());
    }

    #[test]
    fn nodes_window_for_the_election_is_inside_ours() {
        let near = |day: &str| election_is_near(At::parse(day).unwrap());
        for day in ["2026-09-18", "2026-11-03", "2028-09-23", "2028-11-07", "2028-11-11"] {
            assert!(near(day), "{day}");
        }
        assert!(!near("2027-11-02") && !near("2026-12-30") && !near("2028-09-14"));
    }
}
