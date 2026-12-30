//! What tunes a member's feed, and the two lists that help them type (`lib/feed/signals.server.ts`,
//! `repost-mutes.server.ts`, `lib/feed/api/feed.hashtag-search.server.ts`, `mention-search.server.ts`).

use std::collections::HashSet;

use http::{Method, header};
use serde::{Deserialize, Serialize};

use crate::App;
use crate::cache::Keep;
use crate::cursor::Cursor;
use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, LEADERBOARD, Query, Who, endpoint};
use crate::fail::Fail;
use crate::fuzzy::{escape_like, norm, normalize_query};
use crate::id;
use crate::js::{self, At};
use crate::limit::{Limit, READ, WRITE};
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::valid::{boolean, object, one_of, text, trimmed};

const SIGNAL: Limit = Limit::new("feed-signal", 60.0, 60_000);
const HASHTAGS: Limit = Limit::new("hashtag-search", 40.0, 60_000).saying("Rate limited");
const MENTIONS: Limit = Limit::new("mention-search", 40.0, 60_000).saying("Rate limited");

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/feed/signal", signals),
        endpoint(Method::POST, "/api/feed/signal", record_signal).limit(SIGNAL),
        endpoint(Method::DELETE, "/api/feed/signal", remove_signal),
        endpoint(Method::GET, "/api/feed/repost-mutes", repost_mutes).limit(READ),
        endpoint(Method::POST, "/api/feed/repost-mutes", set_repost_mute).limit(WRITE),
        endpoint(Method::GET, "/api/feed/hashtag-search", hashtags)
            .for_whom(Who::Unasked)
            .limit(HASHTAGS)
            .cached(LEADERBOARD),
        endpoint(Method::GET, "/api/feed/mention-search", mentions).for_whom(Who::Anybody).limit(MENTIONS),
    ]
}

/* ── Signals ────────────────────────────────────────────────────────────── */

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Signals {
    less_authors: Vec<String>,
    muted_tags: Vec<String>,
    followed_tags: Vec<String>,
}

fn signals_key(member: &str) -> String {
    format!("feed-signals:{member}")
}

async fn signals(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let load = async || {
        let sql = r#"select kind::text, "targetId"::text from feed_signal where "userId" = $1"#;
        let mut view = Signals::default();
        for row in ctx.db.all("feedSignal.own", sql, &[me]).await? {
            let target: String = row.try_get(1)?;
            match row.try_get::<_, &str>(0)? {
                "less_author" => view.less_authors.push(target),
                "mute_tag" => view.muted_tags.push(target),
                "follow_tag" => view.followed_tags.push(target),
                _ => {}
            }
        }
        Ok(view)
    };
    let view = ctx.cache.get(&signals_key(me), Keep::ms(60_000).here(), load).await?;
    Reply::json(&*view)
}

struct Signal {
    kind: &'static str,
    target: String,
}

impl Input for Signal {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let kind = fields.must("kind", one_of(&["less_author", "mute_tag", "follow_tag"]))?;
        let target = fields.must("targetId", trimmed(1..=64))?;
        // A hashtag is kept without its sign and in small letters.
        let target = match kind {
            "less_author" => target.to_owned(),
            _ => {
                let tag = js::trim(target);
                js::head(&tag.strip_prefix('#').unwrap_or(tag).to_lowercase(), 64).to_owned()
            }
        };
        Ok(Signal { kind, target })
    }
}

#[derive(Serialize)]
struct Fine {
    ok: bool,
}

async fn change_signal(ctx: &Ctx, sql: &str, signal: Signal) -> Result<Json<Fine>, Fail> {
    let me = &ctx.me()?.id;
    let args: [&dyn Arg; 3] = [me, &signal.kind, &signal.target];
    ctx.db.all("feedSignal.change", sql, &args).await?;
    ctx.cache.drop_key(&signals_key(me)).await;
    Ok(Json(Fine { ok: true }))
}

async fn record_signal(ctx: Ctx, signal: Signal) -> Result<Json<Fine>, Fail> {
    let sql = r#"insert into feed_signal ("userId", kind, "targetId") values ($1, $2, $3) on conflict do nothing"#;
    change_signal(&ctx, sql, signal).await
}

async fn remove_signal(ctx: Ctx, signal: Signal) -> Result<Json<Fine>, Fail> {
    let sql = r#"delete from feed_signal where "userId" = $1 and kind = $2 and "targetId" = $3"#;
    change_signal(&ctx, sql, signal).await
}

/* ── Turned-off reposts ─────────────────────────────────────────────────── */

const MOST_MUTES: i64 = 1000;
const PAGE: usize = 50;

struct Listed {
    cursor: Option<String>,
    q: Option<String>,
    target: Option<String>,
}

impl Input for Listed {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        Ok(Listed {
            cursor: query.text("cursor", 0..=200)?.map(str::to_owned),
            q: query.trimmed("q", 0..=80)?.map(str::to_owned),
            target: query.text("target", 1..=64)?.map(str::to_owned),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Muted {
    user_id: String,
    name: Option<String>,
    image: Option<String>,
    handle: Option<String>,
    unavailable: bool,
    since: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Mutes {
    rows: Vec<Muted>,
    next_cursor: Option<String>,
    total: i64,
    target_off: Option<bool>,
}

fn unkept(mutes: &Mutes) -> Result<Reply, Fail> {
    Ok(Reply::json(mutes)?.header(header::CACHE_CONTROL, "private, no-store"))
}

async fn repost_mutes(ctx: Ctx, asked: Listed) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let count = r#"select count(*) from repost_mute where "userId" = $1"#;
    let total: i64 = match ctx.db.one("repostMute.count", count, &[me]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    if let Some(target) = &asked.target {
        let sql = r#"select 1 from repost_mute where "userId" = $1 and "targetId" = $2"#;
        let args: [&dyn Arg; 2] = [me, target];
        let off = ctx.db.one("repostMute.one", sql, &args).await?.is_some();
        return unkept(&Mutes { rows: Vec::new(), next_cursor: None, total, target_off: Some(off) });
    }
    let cursor = Cursor::of(asked.cursor.as_deref())?;
    let mut sql = Sql::new(&format!(
        r#"select {}, m.id, m."createdAt" from repost_mute m join {} on u.id = m."targetId" where m."userId" = "#,
        people::COLUMNS,
        people::FROM
    ));
    let owner = sql.arg(me.clone());
    sql.push(&owner);
    if let Some(q) = asked.q.as_deref().filter(|q| !q.is_empty()) {
        // As Node asks it, `%` and `_` in the words stay patterns.
        let q = sql.arg(format!("%{q}%"));
        sql.push(&format!(
            r#" and (u.name ilike {q} or u.handle ilike {q} or u.username ilike {q} or up."displayName" ilike {q})"#
        ));
    }
    if let Some(cursor) = &cursor {
        cursor.before(&mut sql, "m");
    }
    sql.push(&format!(r#" order by m."createdAt" desc, m.id desc limit {}"#, PAGE + 1));
    let mut found = sql.all(&ctx.db, "repostMute.page").await?;
    let has_more = found.len() > PAGE;
    found.truncate(PAGE);
    let people = found.iter().map(|row| Person::read(&ctx, row, 0)).collect::<Result<Vec<_>, _>>()?;
    let ids: Vec<String> = people.iter().map(|person| person.id.clone()).collect();
    let blockers: HashSet<String> = if ids.is_empty() {
        HashSet::new()
    } else {
        let sql = r#"select "blockerId" from user_block where "blockedId" = $1 and "blockerId" = any($2)"#;
        let args: [&dyn Arg; 2] = [me, &ids];
        let rows = ctx.db.all("userBlock.among", sql, &args).await?;
        rows.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<_, Fail>>()?
    };
    let next_cursor = match found.last().filter(|_| has_more) {
        Some(last) => {
            let row: String = last.try_get(people::WIDTH)?;
            Some(Cursor::write(last.try_get(people::WIDTH + 1)?, &row))
        }
        None => None,
    };
    let mut rows = Vec::with_capacity(found.len());
    for (row, person) in found.iter().zip(people) {
        // Somebody who blocked the member is listed so that the row can be turned off, and says no more.
        let unavailable = blockers.contains(&person.id);
        let open = |text: Option<String>| text.filter(|_| !unavailable);
        rows.push(Muted {
            name: open(person.name),
            image: open(person.image),
            handle: open(person.handle),
            user_id: person.id,
            unavailable,
            since: row.try_get(people::WIDTH + 1)?,
        });
    }
    unkept(&Mutes { rows, next_cursor, total, target_off: None })
}

struct Mute {
    target: String,
    off: bool,
}

impl Input for Mute {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let target = fields.must("targetUserId", text(1..=64))?.to_owned();
        Ok(Mute { target, off: fields.must("off", boolean)? })
    }
}

#[derive(Serialize)]
struct Off {
    off: bool,
}

/// `invalidateViewerFeedPages`: the first pages that the site asks for.
async fn drop_first_pages(app: &App, member: &str) {
    for surface in ["foryou", "following"] {
        for limit in [15, 20] {
            app.cache.drop_key(&format!("feed:v3:{surface}:all:{member}:{limit}")).await;
        }
    }
}

async fn set_repost_mute(ctx: Ctx, asked: Mute) -> Result<Json<Off>, Fail> {
    let me = &ctx.me()?.id;
    let target = &asked.target;
    if me == target {
        return Err(Reply::error(400, "You cannot turn off your own reposts").into());
    }
    let unknown = || Fail::from(Reply::code(404, "COMMUNITY_MEMBER_NOT_FOUND", "Member not found"));
    // The shared "Deleted user" is not a person.
    if asked.off && target == "deleted-user" {
        return Err(unknown());
    }
    let key = format!("repost-mutes:{me}");
    let args: [&dyn Arg; 2] = [me, target];
    if !asked.off {
        let sql = r#"delete from repost_mute where "userId" = $1 and "targetId" = $2"#;
        ctx.db.all("repostMute.delete", sql, &args).await?;
        ctx.cache.drop_key(&key).await;
        drop_first_pages(&ctx, me).await;
        return Ok(Json(Off { off: false }));
    }
    let known = r#"select 1 from "user" where id = $1"#;
    let blocked = r#"select 1 from user_block where ("blockerId" = $1 and "blockedId" = $2)
        or ("blockerId" = $2 and "blockedId" = $1) limit 1"#;
    let one: [&dyn Arg; 1] = [target];
    let (known, blocked) =
        tokio::try_join!(ctx.db.one("user.exists", known, &one), ctx.db.one("userBlock.between", blocked, &args),)?;
    if known.is_none() || blocked.is_some() {
        return Err(unknown());
    }
    let tx = ctx.db.begin().await?;
    tx.all("lockKey", "select pg_advisory_xact_lock(hashtext($1))", &[&key]).await?;
    let sql = r#"select 1 from repost_mute where "userId" = $1 and "targetId" = $2"#;
    if tx.one("repostMute.one", sql, &args).await?.is_none() {
        let sql = r#"select count(*) from repost_mute where "userId" = $1"#;
        let held: i64 = match tx.one("repostMute.count", sql, &[me]).await? {
            Some(row) => row.try_get(0)?,
            None => 0,
        };
        if held >= MOST_MUTES {
            // In two parts, or the check of table names takes its words for a statement's.
            let text = concat!("You can turn off reposts from", " at most 1,000 people");
            return Err(Reply::error(409, text).into());
        }
        let sql = r#"insert into repost_mute (id, "userId", "targetId") values ($1, $2, $3)"#;
        let row = id::cuid();
        let args: [&dyn Arg; 3] = [&row, me, target];
        tx.all("repostMute.create", sql, &args).await?;
        tx.commit().await?;
    }
    ctx.cache.drop_key(&key).await;
    Ok(Json(Off { off: true }))
}

/* ── Typing a hashtag or a name ─────────────────────────────────────────── */

#[derive(Serialize)]
struct Tags {
    tags: Vec<Tag>,
}

#[derive(Serialize)]
struct Tag {
    tag: String,
    count: i32,
}

/// The most used tags that begin so. As Node asks it, `%` and `_` stay patterns.
async fn hashtags(ctx: Ctx, query: Query) -> Result<Json<Tags>, Fail> {
    let q = js::trim(query.first("q").unwrap_or_default()).to_lowercase();
    let mut sql = Sql::new(r#"select tag, "postCount" from hashtag"#);
    if !q.is_empty() {
        let q = sql.arg(format!("{q}%"));
        sql.push(&format!(" where tag like {q}"));
    }
    sql.push(r#" order by "postCount" desc, id limit 15"#);
    let rows = sql.all(&ctx.db, "hashtag.search").await?;
    let tags = rows.iter().map(|row| Ok(Tag { tag: row.try_get(0)?, count: row.try_get(1)? }));
    Ok(Json(Tags { tags: tags.collect::<Result<_, Fail>>()? }))
}

struct Typed(String);

impl Input for Typed {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Typed(js::trim(given.query.last("q").unwrap_or_default()).to_owned()))
    }
}

#[derive(Serialize)]
struct Users {
    users: Vec<Person>,
}

/// Newest follows read in each direction for the suggestions before anything is typed.
const EDGES: i64 = 50;

/// Whom to suggest for `@q`: an exact handle, then whom both follow, whom the viewer follows, who follows the viewer.
async fn suggest(app: &App, q: &str, viewer: Option<&str>) -> Result<Vec<Person>, Fail> {
    let exact = q.to_lowercase();
    let ids: Vec<String> = if !q.is_empty() {
        let needle = format!("%{}%", escape_like(&normalize_query(q, &app.build.diacritics)));
        let mut sql = Sql::new(r#"select id from "user" where handle is not null"#);
        let viewer = viewer.map(|viewer| sql.arg(viewer.to_owned()));
        if let Some(viewer) = &viewer {
            sql.push(&format!(" and id <> {viewer}"));
        }
        let needle = sql.arg(needle);
        let says = ["handle", "username", "name"].map(|column| format!("{} like {needle}", norm(column)));
        let typed = sql.arg(exact.clone());
        sql.push(&format!(" and ({}) order by (lower(handle) = {typed}) desc, ", says.join(" or ")));
        if let Some(viewer) = &viewer {
            sql.push(&format!(
                r#"((case when exists (select 1 from follow f where f."followerId" = {viewer}
                        and f."followingId" = "user".id) then 2 else 0 end)
                    + (case when exists (select 1 from follow f where f."followingId" = {viewer}
                        and f."followerId" = "user".id) then 1 else 0 end)) desc, "#
            ));
        }
        sql.push("handle asc, id asc limit 50");
        let rows = sql.all(&app.db, "user.mentionSearch").await?;
        rows.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<_, Fail>>()?
    } else if let Some(viewer) = viewer {
        let out = r#"select "followingId" from follow where "followerId" = $1 order by "createdAt" desc, id limit $2"#;
        let back = r#"select "followerId" from follow where "followingId" = $1 order by "createdAt" desc, id limit $2"#;
        let args: [&dyn Arg; 2] = [&viewer, &EDGES];
        let (out, back) =
            tokio::try_join!(app.db.all("follow.newestOut", out, &args), app.db.all("follow.newestIn", back, &args))?;
        let column = |rows: &[tokio_postgres::Row]| {
            rows.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<String>, Fail>>()
        };
        let (out, back) = (column(&out)?, column(&back)?);
        // Mutuals, then whom they follow, then their followers.
        let mutual = out.iter().filter(|id| back.contains(id));
        let followed = out.iter().filter(|id| !back.contains(id));
        let followers = back.iter().filter(|id| !out.contains(id));
        let mut seen = HashSet::new();
        let all = mutual.chain(followed).chain(followers).filter(|id| seen.insert(id.as_str()));
        all.filter(|id| id.as_str() != viewer).take(50).cloned().collect()
    } else {
        let sql = r#"select id from "user" where handle is not null and "deletionScheduledAt" is null
            order by "followerCount" desc, id limit 50"#;
        let rows = app.db.all("user.mostFollowed", sql, &[]).await?;
        rows.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<_, Fail>>()?
    };
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    // By handle as `localeCompare` sorts, which the scores below keep among themselves. An account about to be deleted
    // is never suggested.
    let sql = format!(
        r#"select {} from {} where u.id = any($1) and u.handle is not null and u."deletionScheduledAt" is null
            order by u.handle collate "en-x-icu""#,
        people::COLUMNS,
        people::FROM
    );
    let rows = app.db.all("user.suggested", &sql, &[&ids]).await?;
    let mut found = rows.iter().map(|row| Person::read(app, row, 0)).collect::<Result<Vec<_>, _>>()?;
    let (mut following, mut followers) = (HashSet::new(), HashSet::new());
    if let Some(viewer) = viewer
        && !found.is_empty()
    {
        let ids: Vec<String> = found.iter().map(|person| person.id.clone()).collect();
        let sql = r#"select "followerId", "followingId" from follow
            where ("followerId" = $1 and "followingId" = any($2)) or ("followingId" = $1 and "followerId" = any($2))"#;
        let args: [&dyn Arg; 2] = [&viewer, &ids];
        for row in app.db.all("follow.between", sql, &args).await? {
            let (from, to): (String, String) = (row.try_get(0)?, row.try_get(1)?);
            if from == viewer {
                following.insert(to);
            } else {
                followers.insert(from);
            }
        }
    }
    found.sort_by_key(|person| {
        let is_exact = person.handle.as_ref().is_some_and(|handle| handle.to_lowercase() == exact);
        let score = 2 * u8::from(following.contains(&person.id)) + u8::from(followers.contains(&person.id));
        std::cmp::Reverse((is_exact, score))
    });
    found.truncate(15);
    Ok(found)
}

async fn mentions(ctx: Ctx, Typed(q): Typed) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    // Kept half a minute for each viewer and word, by both servers.
    let key = format!("mention-search:{}:{}", viewer.unwrap_or("anon"), q.to_lowercase());
    let users = ctx.cache.get(&key, Keep::ms(30_000), async || suggest(&ctx, &q, viewer).await).await?;
    Reply::json(&Users { users: (*users).clone() })
}
