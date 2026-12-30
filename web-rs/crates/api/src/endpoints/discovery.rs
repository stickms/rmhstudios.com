//! What a member has asked to hear of, and why a tag is everywhere (`lib/discovery`).

use http::{Method, StatusCode, header};
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::App;
use crate::cache::Keep;
use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Cut, DAY};
use crate::limit::{READ, WRITE};
use crate::people;
use crate::reply::Reply;
use crate::valid;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/discovery/trending/$tag", trending).for_whom(Who::Unasked).limit(READ),
        endpoint(Method::GET, "/api/discovery/memories", memories).limit(READ),
        endpoint(Method::GET, "/api/discovery/alerts", alerts).limit(READ),
        endpoint(Method::GET, "/api/discovery/watch", watch).limit(READ),
        endpoint(Method::GET, "/api/discovery/today", today).for_whom(Who::Unasked).limit(READ),
        endpoint(Method::POST, "/api/discovery/alerts", add_alert).limit(WRITE),
        endpoint(Method::DELETE, "/api/discovery/alerts", remove_alert).limit(WRITE),
        endpoint(Method::PUT, "/api/discovery/memories", set_memories).limit(WRITE),
        endpoint(Method::PUT, "/api/discovery/watch", set_watch).limit(WRITE),
    ]
}

/// A member's own answer that not even their browser keeps.
fn own<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

/// Why a tag is trending, as Node keeps it.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Trending {
    tag: String,
    first_seen: At,
    last24h: i64,
    baseline_per_day: f64,
    /// None while there was nothing to grow from.
    growth_pct: Option<f64>,
    starters: Vec<Starter>,
}

/// One of the first posts of the surge.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Starter {
    id: String,
    snippet: Cut,
    author: String,
    href: String,
    created_at: At,
}

async fn trending(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let tag = js::trim(ctx.param("tag")).to_lowercase();
    let tag = js::head(tag.strip_prefix('#').unwrap_or(&tag), 50);
    let not_found = || Reply::error(404, "Not found").into();
    if tag.is_empty() {
        return Err(not_found());
    }
    let key = format!("discovery:why:{tag}");
    let why = ctx.cache.get(&key, Keep::ms(600_000), async || why_trending(&ctx, tag).await).await?;
    let why: &Trending = Option::as_ref(&why).ok_or_else(not_found)?;
    Ok(Reply::json(why)?.header(header::CACHE_CONTROL, "public, max-age=300"))
}

async fn why_trending(app: &App, tag: &str) -> Result<Option<Trending>, Fail> {
    let sql = r#"select id, "createdAt" from hashtag where tag = $1"#;
    let Some(row) = app.db.one("hashtag.byTag", sql, &[&tag]).await? else { return Ok(None) };
    let (id, first_seen): (String, At) = (row.try_get(0)?, row.try_get(1)?);
    let now = At::now();
    let counts = r#"select count(*) filter (where "createdAt" >= $2), count(*) filter (where "createdAt" < $2)
        from post_hashtag where "hashtagId" = $1 and "createdAt" >= $3"#;
    // The first of the surge, and of those the posts that a stranger may read: the snippet is text for anybody.
    let first = r#"select p.id, p.content, p."contentWarning", p."createdAt", p."userId" from rmheet p
        where p.id = any(array(select "rmheetId" from post_hashtag where "hashtagId" = $1 and "createdAt" >= $2
                order by "createdAt", id limit 12))
            and p.audience = 'PUBLIC' and p."deletedAt" is null and p."communityId" is null
            and (p."unlockPrice" is null or p."unlockPrice" = 0)
        order by p."createdAt", p.id limit 3"#;
    let (day, week, surge) = (now.plus(-DAY), now.plus(-8 * DAY), first_seen.max(now.plus(-7 * DAY)));
    let counts_args: [&dyn Arg; 3] = [&id, &day, &week];
    let first_args: [&dyn Arg; 2] = [&id, &surge];
    let (counts, first) = tokio::try_join!(
        app.db.one("postHashtag.lately", counts, &counts_args),
        app.db.all("rmheet.firstOfTag", first, &first_args),
    )?;
    let counts = counts.ok_or_else(|| Fail::broke("nothing was counted"))?;
    let (last24h, week): (i64, i64) = (counts.try_get(0)?, counts.try_get(1)?);
    let round = |x: f64| (x + 0.5).floor();
    let baseline_per_day = round(week as f64 / 7.0 * 10.0) / 10.0;
    let grown = (last24h as f64 - baseline_per_day) / baseline_per_day * 100.0;
    let authors = first.iter().map(|row| Ok(row.try_get(4)?)).collect::<Result<Vec<String>, Fail>>()?;
    let people = people::fresh(app, &authors).await?;
    let starter = |(row, author): (&tokio_postgres::Row, &String)| {
        let author = people.get(author).ok_or_else(|| Fail::broke("a post without its author"))?;
        let (id, text, warning): (String, String, Option<String>) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
        // What is behind a warning is not shown here, where nobody can agree to see it.
        let warning = warning.as_deref().map(js::trim).filter(|warning| !warning.is_empty());
        let text = warning.map_or(text, |warning| format!("Content warning: {warning}"));
        let handle = author.handle.as_ref();
        Ok(Starter {
            snippet: Cut::at(&js::one_line(&text), 140)?,
            author: author.name.as_ref().or(handle).map_or("Someone", |name| name).to_owned(),
            href: format!("/u/{}/post/{id}", handle.unwrap_or(&author.id)),
            created_at: row.try_get(3)?,
            id,
        })
    };
    Ok(Some(Trending {
        tag: tag.to_owned(),
        first_seen,
        last24h,
        baseline_per_day,
        growth_pct: (baseline_per_day > 0.0).then(|| round(grown)),
        starters: first.iter().zip(&authors).map(starter).collect::<Result<_, Fail>>()?,
    }))
}

#[derive(Serialize)]
struct Enabled {
    enabled: bool,
}

/// Whether they want to hear of what they wrote on this day in other years.
async fn memories(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select 1 from memories_opt_in where "userId" = $1"#;
    own(&Enabled { enabled: ctx.db.one("memoriesOptIn.own", sql, &[&ctx.me()?.id]).await?.is_some() })
}

#[derive(Serialize)]
struct Alerts {
    alerts: Vec<Alert>,
}

#[derive(Serialize)]
struct Alert {
    id: String,
    query: String,
}

/// The words they want to be told of.
async fn alerts(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select id, coalesce(query, '') from custom_feed where "ownerId" = $1 and kind = 'alert'
        order by "createdAt", id limit 10"#;
    let rows = ctx.db.all("customFeed.alerts", sql, &[&ctx.me()?.id]).await?;
    let alerts = rows.iter().map(|row| Ok(Alert { id: row.try_get(0)?, query: row.try_get(1)? }));
    own(&Alerts { alerts: alerts.collect::<Result<_, Fail>>()? })
}

struct Watched {
    kind: &'static str,
    target: String,
}

impl Input for Watched {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let kind = given.query.one_of("kind", &["community", "build", "market"])?.ok_or(Invalid::Query)?;
        let target = given.query.trimmed("targetId", 1..=200)?.ok_or(Invalid::Query)?.to_owned();
        Ok(Watched { kind, target })
    }
}

#[derive(Serialize)]
struct Level {
    level: String,
}

async fn watch(ctx: Ctx, watched: Watched) -> Result<Reply, Fail> {
    let sql = r#"select level from watch where "userId" = $1 and kind = $2 and "targetId" = $3"#;
    let row = ctx.db.one("watch.level", sql, &[&ctx.me()?.id, &watched.kind, &watched.target]).await?;
    let level = row.map(|row| row.try_get::<_, String>(0)).transpose()?;
    let level = level.filter(|level| matches!(level.as_str(), "all" | "important"));
    own(&Level { level: level.unwrap_or_else(|| "nothing".to_owned()) })
}

/// The newest day's digest. Node builds the first one when there is none yet, so that request is Node's.
async fn today(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let load = async || {
        let sql = "select payload from daily_digest_snapshot order by day desc limit 1";
        let row = ctx.db.one("dailyDigestSnapshot.latest", sql, &[]).await?;
        row.map(|row| Ok::<_, Fail>(row.try_get::<_, js::Json>(0)?)).transpose()
    };
    let kept = ctx.cache.maybe("discovery:today", Keep::ms(300_000), load).await?;
    let digest: &js::Json = Option::as_ref(&kept).ok_or(Fail::Node)?;
    Ok(Reply::json(digest)?.header(header::CACHE_CONTROL, "public, max-age=300, s-maxage=600"))
}

/// `fold` (`lib/search/keyword-alerts.ts`): without accents, in lower case.
fn fold(text: &str) -> String {
    text.nfd().filter(|c| !is_combining_mark(*c)).collect::<String>().to_lowercase()
}

/// The words a term of an alert looks for.
fn words(term: &str) -> Vec<String> {
    let folded = fold(term);
    let words = folded.split(|c| !(js::is_letter(c) || js::is_number(c)));
    words.filter(|word| !word.is_empty()).map(str::to_owned).collect()
}

/// `/(-?)(?:"([^"]+)"|(\S+))/g`: each term, and whether it excludes.
fn terms(source: &str) -> Vec<(bool, &str)> {
    let quoted = |text: &str| text.strip_prefix('"')?.find('"').filter(|end| *end > 0);
    let mut found = Vec::new();
    let mut rest = source.trim_start_matches(js::is_space);
    while !rest.is_empty() {
        let minus = rest.strip_prefix('-').filter(|after| after.chars().next().is_some_and(|c| !js::is_space(c)));
        let text = minus.unwrap_or(rest);
        let (term, after) = match quoted(text) {
            Some(end) => (&text[1..=end], &text[end + 2..]),
            None => text.split_at(text.find(js::is_space).unwrap_or(text.len())),
        };
        found.push((minus.is_some(), term));
        rest = after.trim_start_matches(js::is_space);
    }
    found
}

/// What is kept of an alert, and the longest word it needs (`compileAlert`, `alertAnchor`). None when nothing is looked
/// for.
fn compile(query: &str) -> Option<(&str, String)> {
    let source = js::head(js::trim(query), 80);
    let needed: Vec<String> =
        terms(source).into_iter().filter(|(excludes, _)| !excludes).flat_map(|(_, term)| words(term)).collect();
    let mut anchor: Option<&String> = None;
    for word in &needed {
        if js::len(word) > anchor.map_or(0, |best| js::len(best)) && js::len(word) <= 64 {
            anchor = Some(word);
        }
    }
    anchor.map(|anchor| (source, anchor.clone()))
}

struct NewAlert(String);

impl Input for NewAlert {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(NewAlert(valid::object(given.body)?.must("query", valid::trimmed(2..=80))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Added {
    alert: Alert,
}

async fn add_alert(ctx: Ctx, NewAlert(query): NewAlert) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some((source, anchor)) = compile(&query) else {
        return Ok(Reply::error(400, "Add at least one word to look for"));
    };
    let added = |id: String| {
        let alert = Alert { id, query: source.to_owned() };
        Ok::<_, Fail>(Reply::json(&Added { alert })?.status(StatusCode::CREATED))
    };
    // The same terms twice are the alert that is there.
    let sql = r#"select id from custom_feed where "ownerId" = $1 and kind = 'alert' and query = $2 limit 1"#;
    if let Some(row) = ctx.db.one("customFeed.sameAlert", sql, &[me, &source]).await? {
        return added(row.try_get(0)?);
    }
    let sql = r#"select count(*) from custom_feed where "ownerId" = $1 and kind = 'alert'"#;
    let row = ctx.db.one("customFeed.countAlerts", sql, &[me]).await?;
    if row.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? >= 10 {
        return Ok(Reply::error(409, "You can have at most 10 alerts"));
    }
    let (id, name, now) = (id::cuid(), js::head(source, 60), At::now());
    let sql = r#"insert into custom_feed (id, "ownerId", kind, name, query, anchor, notify, tags, keywords, types,
        "isPublic", visibility, pinned, "subscriberCount", "createdAt", "updatedAt")
        values ($1, $2, 'alert', $3, $4, $5, true, '{}', '{}', '{}', false, 'PRIVATE', false, 0, $6, $6)"#;
    ctx.db.all("customFeed.createAlert", sql, &[&id, me, &name, &source, &anchor, &now]).await?;
    added(id)
}

struct Gone(String);

impl Input for Gone {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Gone(given.query.text("id", 1..=40)?.ok_or(Invalid::Query)?.to_owned()))
    }
}

#[derive(Serialize)]
struct Removed {
    ok: bool,
}

async fn remove_alert(ctx: Ctx, Gone(id): Gone) -> Result<Reply, Fail> {
    let sql = r#"delete from custom_feed where id = $1 and "ownerId" = $2 and kind = 'alert'"#;
    ctx.db.all("customFeed.deleteAlert", sql, &[&id, &ctx.me()?.id]).await?;
    Reply::json(&Removed { ok: true })
}

struct Memories(bool);

impl Input for Memories {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Memories(valid::object(given.body)?.must("enabled", valid::boolean)?))
    }
}

async fn set_memories(ctx: Ctx, Memories(enabled): Memories) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    if enabled {
        let sql =
            r#"insert into memories_opt_in ("userId", "createdAt") values ($1, $2) on conflict ("userId") do nothing"#;
        ctx.db.all("memoriesOptIn.add", sql, &[me, &At::now()]).await?;
    } else {
        let sql = r#"delete from memories_opt_in where "userId" = $1"#;
        ctx.db.all("memoriesOptIn.remove", sql, &[me]).await?;
    }
    Reply::json(&Enabled { enabled })
}

struct Watching(Watched, &'static str);

impl Input for Watching {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let kind = fields.must("kind", valid::one_of(&["community", "build", "market"]))?;
        let target = fields.must("targetId", valid::trimmed(1..=200))?.to_owned();
        let level = fields.must("level", valid::one_of(&["all", "important", "nothing"]))?;
        Ok(Watching(Watched { kind, target }, level))
    }
}

/// Whether they may watch it: what they cannot see is not there.
async fn may_watch(ctx: &Ctx, me: &str, watched: &Watched) -> Result<bool, Fail> {
    let target = &watched.target;
    Ok(match watched.kind {
        "community" => {
            let sql = r#"select "isPrivate" from community where id = $1"#;
            match ctx.db.one("community.isPrivate", sql, &[target]).await? {
                None => false,
                Some(row) if !row.try_get::<_, bool>(0)? => true,
                Some(_) => {
                    let sql = r#"select 1 from community_member where "communityId" = $1 and "userId" = $2 limit 1"#;
                    ctx.db.one("communityMember.is", sql, &[target, &me]).await?.is_some()
                }
            }
        }
        "build" => {
            let sql = r#"select 1 from user_build where id = $1 and visibility::text = 'PUBLIC' limit 1"#;
            ctx.db.one("userBuild.public", sql, &[target]).await?.is_some()
        }
        _ => ctx.build.shop.item(target).is_some(),
    })
}

async fn set_watch(ctx: Ctx, Watching(watched, level): Watching) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    if level == "nothing" {
        let sql = r#"delete from watch where "userId" = $1 and kind = $2 and "targetId" = $3"#;
        ctx.db.all("watch.remove", sql, &[me, &watched.kind, &watched.target]).await?;
    } else {
        if !may_watch(&ctx, me, &watched).await? {
            return Ok(Reply::error(404, "Not found"));
        }
        let sql = r#"insert into watch (id, "userId", kind, "targetId", level, "createdAt") values ($1, $2, $3, $4, $5, $6)
            on conflict ("userId", kind, "targetId") do update set level = excluded.level"#;
        let (id, now) = (id::cuid(), At::now());
        ctx.db.all("watch.set", sql, &[&id, me, &watched.kind, &watched.target, &level, &now]).await?;
    }
    Reply::json(&Level { level: level.to_owned() })
}
