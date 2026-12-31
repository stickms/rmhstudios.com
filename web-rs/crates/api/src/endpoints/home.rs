//! What the site says about itself: what is new, what it announces, Explore's map and the museum
//! (`lib/home-updates.server.ts`, `lib/sitewide-announcement.server.ts`, `lib/blog/announcement-related.server.ts`,
//! `lib/explore-index.server.ts`, `lib/delight/museum.server.ts`).

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use http::{Method, header};
use serde::{Deserialize, Serialize};
use tokio_postgres::Row;

use super::explore::{shelves, viewer};
use crate::cache::Keep;
use crate::db::{Arg, Sql};
use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, LIVE_LIST, Who, endpoint};
use crate::explore_map::{Leaf, Map};
use crate::fail::Fail;
use crate::js::{self, At, Cut, DAY};
use crate::limit::READ;
use crate::posts::{self, Card};
use crate::reply::{Json, Reply};
use crate::{App, Place, visible};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        // What an admin writes shows at once: the write drops the key, and the whole answer is not kept.
        endpoint(Method::GET, "/api/museum", museum)
            .for_whom(Who::Unasked)
            .limit(READ)
            .not_micro()
            .cached(Cached::public(60).shared(300)),
        endpoint(Method::GET, "/api/sitewide-announcement", announcement).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/home/updates", updates)
            .for_whom(Who::Unasked)
            .limit(READ)
            .cached(LIVE_LIST)
            .not_micro(),
        endpoint(Method::GET, "/api/blog/$slug/related", related).for_whom(Who::Anybody).limit(READ).not_micro(),
        endpoint(Method::GET, "/api/explore/map", map).for_whom(Who::Anybody).limit(READ).cached(Cached::private(60)),
    ]
}

/// A time in the site's own history.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Era {
    id: String,
    era_date: String,
    title: String,
    body: String,
    image_url: Option<String>,
}

#[derive(Serialize)]
struct Museum {
    eras: Arc<Vec<Era>>,
}

async fn museum(ctx: Ctx, (): ()) -> Result<Json<Museum>, Fail> {
    let load = async || {
        let sql =
            r#"select id, "eraDate", title, body, "imageUrl" from site_era order by "eraDate" desc, id limit 200"#;
        let era = |row: &Row| {
            Ok(Era {
                id: row.try_get(0)?,
                era_date: row.try_get::<_, At>(1)?.to_string().chars().take(10).collect(),
                title: row.try_get(2)?,
                body: row.try_get(3)?,
                image_url: row.try_get(4)?,
            })
        };
        ctx.db.all("siteEra.list", sql, &[]).await?.iter().map(era).collect()
    };
    Ok(Json(Museum { eras: ctx.cache.get("delight:museum", Keep::ms(300_000).here(), load).await? }))
}

/// An answer for this reader that nobody keeps.
fn own<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

/// The Logs that anybody may read, of `blog_post`.
fn published(sql: &mut Sql, now: At) {
    let now = sql.arg(now);
    sql.push(&format!(r#" and status = 'published' and "publishedAt" <= {now} and not "newsroomOnly""#));
}

/// The Log that every page points at, as Node keeps it.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Announcement {
    id: String,
    slug: String,
    title: String,
    description: String,
    image: Option<String>,
    business: String,
    announced_at: At,
    expires_at: At,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    content: Option<String>,
}

/// `getCurrentAnnouncement`: the newest that is not over.
async fn current(app: &App) -> Result<Option<Announcement>, Fail> {
    let load = async || {
        let now = At::now();
        let mut sql = Sql::new(
            r#"select id, slug, title, description, image, business, "announcedAt", "announcementExpiresAt", content
            from blog_post where announcement and "announcedAt" is not null"#,
        );
        published(&mut sql, now);
        sql.push(r#" order by "announcedAt" desc, id limit 10"#);
        for row in &sql.all(&app.db, "blogPost.announced").await? {
            let (business, announced_at): (String, At) = (row.try_get(5)?, row.try_get(6)?);
            let expires_at = row.try_get::<_, Option<At>>(7)?.unwrap_or(announced_at.plus(30 * DAY));
            if expires_at <= now {
                continue;
            }
            let known = &app.build.businesses;
            return Ok(Some(Announcement {
                id: row.try_get(0)?,
                slug: row.try_get(1)?,
                title: row.try_get(2)?,
                description: row.try_get(3)?,
                image: row.try_get(4)?,
                business: known.iter().find(|id| **id == business).or(known.first()).cloned().unwrap_or_default(),
                announced_at,
                expires_at,
                content: row.try_get(8)?,
            }));
        }
        Ok(None)
    };
    let kept = app.cache.get("sitewide-announcement:current", Keep::ms(60_000), load).await?;
    Ok((*kept).clone().filter(|kept: &Announcement| kept.expires_at > At::now()))
}

/// Whether the text of it is wanted too.
struct Full(bool);

impl Input for Full {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Full(given.query.one_of("full", &["1"])?.is_some()))
    }
}

#[derive(Default, Serialize)]
struct Announced {
    announcement: Option<Announcement>,
    /// The reader has closed it.
    seen: bool,
}

async fn announcement(ctx: Ctx, Full(full): Full) -> Result<Reply, Fail> {
    let find = async || {
        let Some(current) = current(&ctx).await? else { return Ok(Announced::default()) };
        let seen = match viewer(&ctx) {
            Some(viewer) => {
                let sql = r#"select 1 from blog_announcement_seen where "userId" = $1 and "postId" = $2"#;
                ctx.db.one("blogAnnouncementSeen.own", sql, &[&viewer, &current.id]).await?.is_some()
            }
            None => false,
        };
        let content = current.content.clone().filter(|_| full);
        Ok(Announced { announcement: Some(Announcement { content, ..current }), seen })
    };
    own(&find().await.unwrap_or_else(|error: Fail| {
        eprintln!("[api] sitewide announcement: {error:?}");
        Announced::default()
    }))
}

/// Something new on the site (`HomeUpdate`).
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Update {
    id: String,
    kind: String,
    title: String,
    line: Option<String>,
    bullets: Vec<String>,
    date: At,
    href: String,
    /// What the site announces now. It is first, until it is over.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    live: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    until: Option<At>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    icon_path: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Updates {
    items: Vec<Update>,
}

async fn updates(ctx: Ctx, (): ()) -> Result<Json<Updates>, Fail> {
    // A note or an announcement that is saved drops the tag.
    let keep = Keep::ms(120_000).tagged(&["home-updates"]);
    let kept = ctx.cache.get("home-updates:v1", keep, async || find_updates(&ctx).await).await?;
    Ok(Json(Updates { items: merge(&kept.items, At::now()) }))
}

async fn find_updates(app: &App) -> Result<Updates, Fail> {
    let now = At::now();
    let notes = r#"select id, title, body, "publishedAt" from release_note where "publishedAt" <= $1
        order by "publishedAt" desc, id limit 4"#;
    let releases = r#"select "publishedAt", "catalogIds" from release_note where "publishedAt" <= $1
        and "catalogIds" <> '{}' order by "publishedAt" desc, id limit 4"#;
    let mut announced =
        Sql::new(r#"select id, title, description, "announcedAt", slug from blog_post where announcement"#);
    let since = announced.arg(now.plus(-45 * DAY));
    announced.push(&format!(r#" and "announcedAt" >= {since}"#));
    published(&mut announced, now);
    announced.push(r#" order by "announcedAt" desc, id limit 2"#);
    let args: [&dyn Arg; 1] = [&now];
    let live = async {
        Ok(current(app).await.unwrap_or_else(|error| {
            eprintln!("[api] home updates: {error:?}");
            None
        }))
    };
    let (notes, releases, live, announced) = tokio::try_join!(
        app.db.all("releaseNote.latest", notes, &args),
        app.db.all("releaseNote.releases", releases, &args),
        live,
        announced.all(&app.db, "blogPost.lately"),
    )?;
    let post = |id: String, title, line: String, date, slug: String, until: Option<At>| Update {
        id: format!("post:{id}"),
        kind: "announcement".to_owned(),
        title,
        line: Some(line).filter(|line| !line.is_empty()),
        bullets: Vec::new(),
        date,
        href: format!("/blog/{slug}"),
        live: until.is_some(),
        until,
        icon_path: None,
    };
    let mut all: Vec<Update> = Vec::new();
    if let Some(live) = live {
        all.push(post(live.id, live.title, live.description, live.announced_at, live.slug, Some(live.expires_at)));
    }
    for row in &announced {
        all.push(post(row.try_get(0)?, row.try_get(1)?, row.try_get(2)?, row.try_get(3)?, row.try_get(4)?, None));
    }
    for row in &notes {
        let (bullets, line) = note(row.try_get(2)?);
        all.push(Update {
            id: format!("note:{}", row.try_get::<_, &str>(0)?),
            kind: "patch".to_owned(),
            title: row.try_get(1)?,
            line: line.filter(|_| bullets.is_empty()),
            bullets,
            date: row.try_get(3)?,
            href: "/site-history#changes".to_owned(),
            live: false,
            until: None,
            icon_path: None,
        });
    }
    for row in &releases {
        for id in row.try_get::<_, Vec<String>>(1)? {
            let Some(release) = app.build.releases.get(&id) else { continue };
            all.push(Update {
                id: format!("release:{id}"),
                kind: if release.is_game { "game" } else { "app" }.to_owned(),
                title: release.title.clone(),
                line: Some(release.line.clone()),
                bullets: Vec::new(),
                date: row.try_get(0)?,
                href: release.href.clone(),
                live: false,
                until: None,
                icon_path: release.icon.clone(),
            });
        }
    }
    Ok(Updates { items: merge(&all, now) })
}

/// `parseNoteBody`: the bullets of a note, and its first paragraph.
fn note(body: &str) -> (Vec<String>, Option<String>) {
    let (mut bullets, mut first) = (Vec::new(), None);
    for line in body.split('\n').map(js::trim).filter(|line| !line.is_empty()) {
        let bullet = line.strip_prefix(['-', '*', '•']).filter(|rest| rest.starts_with(js::is_space));
        match bullet {
            Some(text) => bullets.push(text.trim_start_matches(js::is_space).to_owned()),
            None if first.is_none() => {
                let text = line.trim_start_matches('#');
                first =
                    Some(if text.len() < line.len() { text.trim_start_matches(js::is_space) } else { line }.to_owned());
            }
            None => {}
        }
    }
    (bullets, first)
}

/// `mergeUpdates`: what is announced now, then the newest, four in all and two notes at most. Only the first note keeps
/// its bullets.
fn merge(all: &[Update], now: At) -> Vec<Update> {
    let mut seen = HashSet::new();
    let ordered = all.iter().filter(|item| item.live).chain(all.iter().filter(|item| !item.live));
    let usable: Vec<&Update> =
        ordered.filter(|item| seen.insert(item.id.as_str()) && item.until.is_none_or(|until| until > now)).collect();
    let mut out: Vec<Update> = usable.iter().filter(|item| item.live).take(1).map(|item| (*item).clone()).collect();
    let mut rest: Vec<&Update> = usable.into_iter().filter(|item| !item.live).collect();
    rest.sort_by_key(|item| std::cmp::Reverse(item.date));
    let mut notes = 0;
    for item in rest {
        if out.len() >= 4 {
            break;
        }
        let mut item = item.clone();
        if item.kind == "patch" {
            notes += 1;
            match notes {
                1 => item.bullets.truncate(3),
                2 => {
                    item.line = item.line.or(item.bullets.first().cloned());
                    item.bullets.clear();
                }
                _ => continue,
            }
        } else {
            item.bullets.clear();
        }
        out.push(item);
    }
    out
}

#[derive(Serialize)]
struct Items {
    items: Vec<Card>,
}

/// The posts about the newest announcement: that link to it, that a bot wrote about it, and that quote one of a bot's.
async fn related(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let slug = ctx.param("slug");
    let mut sql = Sql::new(
        r#"select id, slug, "announcedAt", "announcementPostId" from blog_post where announcement and "announcedAt" is not null"#,
    );
    published(&mut sql, At::now());
    sql.push(r#" order by "announcedAt" desc, id desc limit 1"#);
    let log = sql.one(&ctx.db, "blogPost.newestAnnounced").await?;
    let log =
        log.map(|row| Ok::<_, Fail>((row.try_get::<_, String>(1)? == slug).then_some(row))).transpose()?.flatten();
    let log = log.ok_or_else(|| Reply::error(404, "Not found"))?;
    let reactions = r#"select "postId" from bot_reaction where kind = 'announcement' and "refKey" = $1
        and "postId" is not null order by "createdAt" desc, id limit 100"#;
    let reactions = ctx.db.all("botReaction.ofAnnouncement", reactions, &[&log.try_get::<_, String>(0)?]).await?;
    let mut direct = reactions.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<String>, Fail>>()?;
    direct.extend(log.try_get::<_, Option<String>>(3)?.filter(|id| !id.is_empty()));
    let since = log.try_get::<_, At>(2)?.plus(-DAY);

    let viewer = viewer(&ctx);
    let hidden = visible::hidden(&ctx, viewer).await;
    let mut found = posts::rows(&ctx, "rmheet.aboutAnnouncement", viewer, async |sql| {
        sql.push(r#" and p."deletedAt" is null"#);
        visible::community(sql, "p", viewer);
        visible::not_by(sql, "p", hidden);
        visible::audience(sql, "p", viewer);
        let (since, link, ids) = (sql.arg(since), sql.arg(format!("%/blog/{slug}%")), sql.arg(direct.clone()));
        sql.push(&format!(
            r#" and ((p."createdAt" >= {since} and p.content ilike {link}) or p.id = any({ids}) or p."originalId" = any({ids}))
                order by p."createdAt" desc, p.id desc limit 40"#
        ));
        Ok(())
    })
    .await?;
    let is_direct = |id: &String| direct.contains(id);
    found.retain(|post| {
        is_direct(&post.id) || post.original_id.as_ref().is_some_and(is_direct) || links_to(&post.content, slug)
    });
    found.truncate(20);
    own(&Items { items: posts::cards(&ctx, &found, viewer).await? })
}

/// Whether a text has the link to this Log, and not only to one whose name begins like it.
fn links_to(text: &str, slug: &str) -> bool {
    // As a regular expression with `i` compares: one letter's capital, and nothing else becomes ASCII.
    let same = |a: char| {
        let mut capital = a.to_uppercase();
        match (capital.next(), capital.next()) {
            (Some(b), None) if a.is_ascii() || !b.is_ascii() => b,
            _ => a,
        }
    };
    let text: Vec<char> = text.chars().map(same).collect();
    let link: Vec<char> = "/blog/".chars().chain(slug.chars()).map(same).collect();
    text.windows(link.len()).enumerate().any(|(at, part)| {
        part == link && !text.get(at + link.len()).is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
    })
}

#[derive(Serialize)]
struct Explore {
    index: Map,
    sidebar: Sidebar,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Sidebar {
    official_builds: js::Json,
    user_builds: Arc<Vec<Build>>,
    blog_posts: Arc<Vec<Log>>,
}

/// What a member built, as Node keeps it.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Build {
    id: String,
    slug: String,
    title: String,
    thumbnail_url: Option<String>,
    like_count: i32,
    comment_count: i32,
    view_count: i32,
    creator: Creator,
}

#[derive(Serialize, Deserialize)]
struct Creator {
    id: String,
    handle: Option<String>,
    username: Option<String>,
    name: Option<String>,
    image: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Log {
    slug: String,
    title: String,
    date: String,
}

/// How many there are of each. None when it could not be counted.
#[derive(Serialize, Deserialize)]
struct Stats {
    people: Option<i64>,
    posts: Option<i64>,
}

/// Explore's map, for the window that opens over any page.
async fn map(ctx: Ctx, (): ()) -> Result<Json<Explore>, Fail> {
    let build_list = async || {
        let sql = r#"select b.id, b.slug, b.title, b."thumbnailUrl", b."likeCount", b."commentCount", b."viewCount",
                u.id, u.handle, u.username, coalesce(p."displayName", u.name), coalesce(p."customImage", u.image)
            from user_build b join "user" u on u.id = b."userId" left join user_profile p on p."userId" = u.id
            where not b."isCurated" and b.visibility = 'PUBLIC'
            order by b."likeCount" desc, b."viewCount" desc, b."publishedAt" desc, b.id limit 3"#;
        let build = |row: &Row| {
            Ok(Build {
                id: row.try_get(0)?,
                slug: row.try_get(1)?,
                title: row.try_get(2)?,
                thumbnail_url: row.try_get(3)?,
                like_count: row.try_get(4)?,
                comment_count: row.try_get(5)?,
                view_count: row.try_get(6)?,
                creator: Creator {
                    id: row.try_get(7)?,
                    handle: row.try_get(8)?,
                    username: row.try_get(9)?,
                    name: row.try_get(10)?,
                    image: row.try_get(11)?,
                },
            })
        };
        ctx.db.all("userBuild.sidebar", sql, &[]).await?.iter().map(build).collect::<Result<_, Fail>>()
    };
    let logs = async || {
        let mut sql = Sql::new("select slug, title, date from blog_post where true");
        published(&mut sql, At::now());
        sql.push(r#" order by date desc, "createdAt" desc, id limit 3"#);
        let log = |row: &Row| Ok(Log { slug: row.try_get(0)?, title: row.try_get(1)?, date: row.try_get(2)? });
        sql.all(&ctx.db, "blogPost.sidebar").await?.iter().map(log).collect::<Result<Vec<Log>, Fail>>()
    };
    // Numbers that are not all there are asked for again soon.
    let stats_ttl =
        |stats: &Stats| Duration::from_secs(if stats.people.is_some() && stats.posts.is_some() { 600 } else { 30 });
    let viewer = viewer(&ctx);
    let (shelves, blog_posts, stats, user_builds) = tokio::try_join!(
        shelves(&ctx, viewer),
        ctx.cache.get("sidebar:blogPosts", Keep::ms(120_000), logs),
        ctx.cache.through("explore:stats", Keep::ms(600_000), stats_ttl, async || Ok(count(&ctx).await)),
        ctx.cache.get("sidebar:userBuilds", Keep::ms(60_000), build_list),
    )?;
    let build = &ctx.build;
    let place = |place: &Place| {
        let Place { key, title, href, image } = place.clone();
        Ok(Leaf { key, title: Cut::whole(&title)?, href, image: Some(image), round: false })
    };
    let leaf = |key: &str, title: &str, href: String| {
        Ok(Leaf { key: key.to_owned(), title: Cut::whole(title)?, href, image: None, round: false })
    };
    let filled = |text: &Option<String>| text.clone().filter(|text| !text.is_empty());
    let people = shelves.suggested_users.iter().map(|one| {
        let one = &one.person;
        let handle = filled(&one.handle);
        let title = filled(&one.name).or_else(|| filled(&one.username)).or_else(|| handle.clone());
        let href = format!("/u/{}", handle.as_ref().unwrap_or(&one.id));
        let leaf = leaf(&one.id, &title.unwrap_or_default(), href)?;
        Ok(Leaf { image: Some(one.image.clone()), round: true, ..leaf })
    });
    let posts = shelves.hot_posts.iter().filter_map(|post| {
        let line = post.content.split('\n').map(js::trim).find(|line| !line.is_empty());
        let title = line.map(str::to_owned).or_else(|| filled(&post.user.name))?;
        let title = if line.is_some() { Cut::dotted(&title, 60, 59) } else { Cut::whole(&title) };
        let who = filled(&post.user.handle).unwrap_or_else(|| post.user.id.clone());
        let (key, href) = (post.id.clone(), format!("/u/{who}/post/{}", post.id));
        Some(title.map_err(Fail::from).map(|title| Leaf { key, title, href, image: None, round: false }))
    });
    let all = |leaves: &mut dyn Iterator<Item = Result<Leaf, Fail>>| leaves.collect::<Result<Vec<_>, _>>();
    let games = build.map_games.len() + build.map_apps.len();
    let index = Map::of(
        [
            ("/games", all(&mut build.map_games.iter().map(place))?),
            ("/games?kind=app", all(&mut build.map_apps.iter().map(place))?),
            ("/explore?tab=people", all(&mut { people })?),
            (
                "/communities",
                all(&mut shelves.communities.iter().map(|c| leaf(&c.id, &c.name, format!("/c/{}", c.slug))))?,
            ),
            (
                "/explore?tab=tags",
                all(&mut shelves
                    .trending_tags
                    .iter()
                    .map(|t| leaf(&t.tag, &format!("#{}", t.tag), format!("/tag/{}", t.tag))))?,
            ),
            (
                "/library",
                all(&mut shelves.library_docs.iter().map(|d| leaf(&d.id, &d.title, format!("/library/{}", d.slug))))?,
            ),
            ("/blog", all(&mut blog_posts.iter().map(|p| leaf(&p.slug, &p.title, format!("/blog/{}", p.slug))))?),
            ("/", all(&mut { posts })?),
        ],
        [("people", stats.people), ("posts", stats.posts), ("games", Some(games as i64))],
    );
    Ok(Json(Explore {
        index,
        sidebar: Sidebar { official_builds: build.official_builds.clone(), user_builds, blog_posts },
    }))
}

async fn count(app: &App) -> Stats {
    let now = At::now();
    let people = r#"select count(*) from "user" where not "isBot" and ("bannedUntil" is null or "bannedUntil" < $1)"#;
    let posts = r#"select count(*) from rmheet where "deletedAt" is null and "createdAt" >= $1"#;
    let one = async |name, sql, at: At| match app.db.one(name, sql, &[&at]).await {
        Ok(row) => row.and_then(|row| row.try_get(0).ok()),
        Err(error) => {
            eprintln!("[api] explore's numbers: {error:?}");
            None
        }
    };
    let (people, posts) =
        tokio::join!(one("user.count", people, now), one("rmheet.countWeek", posts, now.plus(-7 * DAY)));
    Stats { people, posts }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_its_bullets_or_its_first_line() {
        let (bullets, line) = note("## New\n- one\n*\ttwo\n-three\n • four ");
        assert_eq!((bullets, line.as_deref()), (["one", "two", "four"].map(str::to_owned).into(), Some("New")));
        assert_eq!((note(" #  \nb").1.as_deref(), note("\n ").1), (Some(""), None));
    }

    #[test]
    fn a_link_is_to_a_whole_name() {
        assert!(links_to("see HTTPS://x/BLOG/My-log.", "my-log") && links_to("/blog/my-log-2 /blog/my-log", "my-log"));
        assert!(!links_to("/blog/my-log-2", "my-log") && !links_to("/blog/my-lo", "my-log") && !links_to("", "x"));
    }
}
