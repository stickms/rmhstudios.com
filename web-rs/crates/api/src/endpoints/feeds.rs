//! Custom feeds (`lib/discovery/feeds.server.ts`) and the one reader that a feed and a list are paged by
//! (`readFeedPage`, `lib/feeds/feeds.server.ts`). A keyword alert's own page is Node's, which alone has its matcher.

use std::collections::{HashMap, HashSet};

use http::{Method, StatusCode, header};
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, DAY, Json as Value};
use crate::limit::{READ, WRITE};
use crate::people::{self, Person};
use crate::posts::{self, Card, Post};
use crate::reply::{Json, Reply};
use crate::valid::{array, boolean, object, trimmed};
use crate::visible;

const MOST_FEEDS: i64 = 10;
const PAGE: usize = 20;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/feeds", list).limit(READ),
        endpoint(Method::POST, "/api/feeds", create).limit(WRITE),
        endpoint(Method::GET, "/api/feeds/$id", view).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::PATCH, "/api/feeds/$id", update).limit(WRITE),
        endpoint(Method::DELETE, "/api/feeds/$id", delete).limit(WRITE),
        endpoint(Method::POST, "/api/feeds/$id/subscribe", subscribe).limit(WRITE),
        endpoint(Method::DELETE, "/api/feeds/$id/subscribe", unsubscribe).limit(WRITE),
    ]
}

/// What the reader needs of a feed row.
pub(super) struct Source {
    pub id: String,
    pub tags: Vec<String>,
    pub keywords: Vec<String>,
}

/// One keyset page of a feed's post ids, newest first, and where the next page starts.
pub(super) async fn page(
    ctx: &Ctx,
    source: &Source,
    viewer: Option<&str>,
    cursor: Option<&str>,
    size: usize,
) -> Result<(Vec<String>, Option<String>), Fail> {
    let sql = r#"select "userId" from custom_feed_member where "feedId" = $1"#;
    let members = visible::ids(&ctx.app, "customFeedMember.ids", sql, &source.id).await?;
    if members.is_empty() && source.tags.is_empty() && source.keywords.is_empty() {
        return Ok((Vec::new(), None));
    }
    // `<time>|<id>`. A time in another spelling than ours is Node's to read.
    let mut parts = cursor.unwrap_or_default().split('|');
    let cursor = match (parts.next(), parts.next()) {
        (Some(at), Some(id)) if !at.is_empty() && !id.is_empty() => {
            Some((At::parse(at).ok_or(Fail::Node)?, id.to_owned()))
        }
        _ => None,
    };
    let hidden: HashSet<String> = visible::hidden(&ctx.app, viewer).await.into_iter().collect();
    let authors: Vec<String> = members.into_iter().filter(|id| !hidden.contains(id)).collect();

    let start = async || -> Result<Sql, Fail> {
        let mut sql = Sql::new(
            r#"select p.id, p."createdAt" from rmheet p where p."threadRootId" is null and p."communityId" is null"#,
        );
        visible::posts(&ctx.app, &mut sql, "p", viewer, true).await?;
        if let Some((at, id)) = &cursor {
            let (at, id) = (sql.arg(*at), sql.arg(id.clone()));
            sql.push(&format!(r#" and (p."createdAt" < {at} or (p."createdAt" = {at} and p.id < {id}))"#));
        }
        Ok(sql)
    };
    // Words are looked for only in what the viewer can read in full, or a feed would tell what a paid post says.
    let readable = |sql: &mut Sql| {
        let since = sql.arg(At(At::now().0 - 14 * DAY));
        sql.push(&format!(r#" and p."createdAt" >= {since} and (p."unlockPrice" is null or p."unlockPrice" <= 0"#));
        if let Some(viewer) = viewer {
            let viewer = sql.arg(viewer.to_owned());
            sql.push(&format!(
                r#" or p."userId" = {viewer} or exists (select 1 from post_unlock x
                    where x."rmheetId" = p.id and x."userId" = {viewer})"#
            ));
        }
        sql.push(")");
    };
    let mut reads = Vec::new();
    if !authors.is_empty() {
        let mut sql = start().await?;
        let authors = sql.arg(authors);
        sql.push(&format!(r#" and p."userId" = any({authors})"#));
        reads.push(sql);
    }
    if !source.tags.is_empty() {
        let mut sql = start().await?;
        let tags = sql.arg(source.tags.clone());
        sql.push(&format!(
            r#" and exists (select 1 from post_hashtag ph join hashtag h on h.id = ph."hashtagId"
                where ph."rmheetId" = p.id and h.tag = any({tags}))"#
        ));
        reads.push(sql);
    }
    if !source.keywords.is_empty() {
        let mut sql = start().await?;
        readable(&mut sql);
        // `contains`, as the query builder writes it: the word's own `%` and `_` are wildcards.
        let words: Vec<String> = source.keywords.iter().map(|word| format!("%{word}%")).collect();
        let words = sql.arg(words);
        sql.push(&format!(" and p.content ilike any({words})"));
        reads.push(sql);
    }
    let mut merged: HashMap<String, At> = HashMap::new();
    for mut sql in reads {
        sql.push(&format!(r#" order by p."createdAt" desc, p.id desc limit {}"#, size + 1));
        for row in sql.all(&ctx.db, "rmheet.feed").await? {
            merged.insert(row.try_get(0)?, row.try_get(1)?);
        }
    }
    let mut ordered: Vec<(String, At)> = merged.into_iter().collect();
    ordered.sort_by(|a, b| (b.1.0, &b.0).cmp(&(a.1.0, &a.0)));
    let more = ordered.len() > size;
    ordered.truncate(size);
    let next = ordered.last().filter(|_| more).map(|(id, at)| format!("{at}|{id}"));
    Ok((ordered.into_iter().map(|(id, _)| id).collect(), next))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: String,
    kind: String,
    query: Option<String>,
    name: String,
    description: Option<String>,
    tags: Vec<String>,
    keywords: Vec<String>,
    people_count: i64,
    is_public: bool,
    subscriber_count: i32,
    is_owner: bool,
    subscribed: bool,
}

/// The columns `summary` reads, of `custom_feed f`.
const COLUMNS: &str = r#"f.id, f.kind::text, f.query, f.name, f.description, coalesce(f.tags, '{}'),
    coalesce(f.keywords, '{}'), (select count(*) from custom_feed_member m where m."feedId" = f.id), f."isPublic",
    f."subscriberCount", f."ownerId", f.visibility::text"#;

fn summary(row: &Row, viewer: Option<&str>, subscribed: bool) -> Result<Summary, Fail> {
    Ok(Summary {
        id: row.try_get(0)?,
        kind: row.try_get(1)?,
        query: row.try_get(2)?,
        name: row.try_get(3)?,
        description: row.try_get(4)?,
        tags: row.try_get(5)?,
        keywords: row.try_get(6)?,
        people_count: row.try_get(7)?,
        is_public: row.try_get(8)?,
        subscriber_count: row.try_get(9)?,
        is_owner: viewer == Some(row.try_get::<_, String>(10)?.as_str()),
        subscribed,
    })
}

fn private<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize)]
struct Feeds {
    mine: Vec<Summary>,
    subscribed: Vec<Summary>,
    popular: Vec<Summary>,
}

async fn list(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.as_str();
    let mine = format!(
        r#"select {COLUMNS} from custom_feed f where f."ownerId" = $1 and f.kind = 'feed'
            order by f."createdAt" desc, f.id limit $2"#
    );
    let subs = format!(
        r#"select {COLUMNS} from custom_feed_subscription s join custom_feed f on f.id = s."feedId"
            where s."userId" = $1 order by s."createdAt" desc, s."feedId" limit 30"#
    );
    let popular = format!(
        r#"select {COLUMNS} from custom_feed f where f."isPublic"
            order by f."subscriberCount" desc, f."createdAt" desc, f.id limit 12"#
    );
    let args: [&dyn Arg; 2] = [&me, &MOST_FEEDS];
    let (mine, subs, popular) = tokio::try_join!(
        ctx.db.all("customFeed.mine", &mine, &args),
        ctx.db.all("customFeedSubscription.mine", &subs, &args[..1]),
        ctx.db.all("customFeed.popular", &popular, &[]),
    )?;
    let subbed = subs.iter().map(|row| row.try_get(0)).collect::<Result<HashSet<String>, _>>()?;
    let others = |rows: &[Row], subscribed: Option<bool>| {
        rows.iter()
            .filter(|row| row.try_get::<_, String>(10).map_or(true, |owner| owner != me))
            .map(|row| summary(row, Some(me), subscribed.unwrap_or(subbed.contains(&row.try_get::<_, String>(0)?))))
            .collect::<Result<Vec<_>, _>>()
    };
    let mine = mine
        .iter()
        .map(|row| summary(row, Some(me), subbed.contains(&row.try_get::<_, String>(0)?)))
        .collect::<Result<_, _>>()?;
    private(&Feeds { mine, subscribed: others(&subs, Some(true))?, popular: others(&popular, None)? })
}

struct Cursor(Option<String>);

impl Input for Cursor {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Cursor(given.query.text("cursor", 0..=80)?.map(str::to_owned)))
    }
}

#[derive(Serialize)]
struct Full {
    #[serde(flatten)]
    summary: Summary,
    people: Vec<String>,
    owner: Person,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct View {
    feed: Full,
    items: Vec<Card>,
    next_cursor: Option<String>,
}

async fn view(ctx: Ctx, Cursor(cursor): Cursor) -> Result<Reply, Fail> {
    let id = ctx.param("id").to_owned();
    let viewer = ctx.member().map(|user| user.id.clone());
    let viewer = viewer.as_deref();
    let not_found = || Fail::from(Reply::error(404, "Not found"));
    let sql = format!("select {COLUMNS} from custom_feed f where f.id = $1");
    let row = ctx.db.one("customFeed.view", &sql, &[&id]).await?.ok_or_else(not_found)?;
    let owner: String = row.try_get(10)?;
    let is_owner = viewer == Some(owner.as_str());
    let readable = row.try_get::<_, bool>(8)? || row.try_get::<_, String>(11)? != "PRIVATE";
    if !is_owner && !readable {
        return Err(not_found());
    }
    let found = summary(&row, viewer, false)?;
    if found.kind == "alert" && found.query.as_deref().is_some_and(|query| !query.is_empty()) {
        return Err(Fail::Node);
    }
    let source = Source { id: id.clone(), tags: found.tags.clone(), keywords: found.keywords.clone() };
    let (ids, next_cursor) = page(&ctx, &source, viewer, cursor.as_deref(), PAGE).await?;
    let mut items = Vec::new();
    if !ids.is_empty() {
        let wanted = ids.clone();
        // These ids were already chosen among what the viewer may read.
        let rows = posts::rows(&ctx.app, "rmheet.byIds", viewer, async |sql| {
            let wanted = sql.arg(wanted);
            sql.push(&format!(" and p.id = any({wanted})"));
            Ok(())
        })
        .await?;
        let mut by_id: HashMap<String, Post> = rows.into_iter().map(|post| (post.id.clone(), post)).collect();
        let sorted: Vec<Post> = ids.iter().filter_map(|id| by_id.remove(id)).collect();
        let words = visible::muted_words(&ctx.app, viewer).await?;
        items = visible::without_muted(posts::cards(&ctx.app, &sorted, viewer).await?, &words);
    }
    let mut subscribed = false;
    if let Some(viewer) = viewer {
        let sql = r#"select 1 from custom_feed_subscription where "feedId" = $1 and "userId" = $2"#;
        subscribed = ctx.db.one("customFeedSubscription.one", sql, &[&id, &viewer]).await?.is_some();
    }
    // The owner gets their people back as @handles, so that the form can send them again.
    let mut named = Vec::new();
    if is_owner {
        let sql = r#"select u.id, u.handle from custom_feed_member m join "user" u on u.id = m."userId"
            where m."feedId" = $1"#;
        for row in ctx.db.all("customFeedMember.handles", sql, &[&id]).await? {
            let handle: Option<String> = row.try_get(1)?;
            named.push(match handle.filter(|handle| !handle.is_empty()) {
                Some(handle) => format!("@{handle}"),
                None => row.try_get(0)?,
            });
        }
    }
    let mut owners = people::fresh(&ctx.app, std::slice::from_ref(&owner)).await?;
    let owner = owners.remove(&owner).ok_or_else(|| Fail::broke("a feed's owner is not there"))?;
    let owner = std::sync::Arc::unwrap_or_clone(owner);
    let summary = Summary { subscribed, ..found };
    private(&View { feed: Full { summary, people: named, owner }, items, next_cursor })
}

struct Definition {
    name: String,
    description: Option<String>,
    tags: Vec<String>,
    people: Vec<String>,
    keywords: Vec<String>,
    is_public: bool,
}

/// `#?` and one to fifty letters, numbers and underscores, in small letters and without the `#`.
fn tag(value: &Value) -> Result<String, crate::valid::No> {
    let tag = js::trim(value.as_str().ok_or(crate::valid::No)?).to_lowercase();
    let bare = tag.strip_prefix('#').unwrap_or(&tag);
    let length = bare.chars().count();
    let is_word = |c: char| js::is_letter(c) || js::is_number(c) || c == '_';
    if (1..=50).contains(&length) && bare.chars().all(is_word) { Ok(bare.to_owned()) } else { Err(crate::valid::No) }
}

impl Input for Definition {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let owned = |list: Vec<&str>| list.into_iter().map(str::to_owned).collect::<Vec<_>>();
        Ok(Definition {
            name: fields.must("name", trimmed(2..=60))?.to_owned(),
            description: fields.maybe("description", trimmed(0..=200))?.map(str::to_owned),
            tags: fields.maybe("tags", array(0..=5, tag))?.unwrap_or_default(),
            people: owned(fields.maybe("people", array(0..=10, trimmed(1..=64)))?.unwrap_or_default()),
            keywords: owned(fields.maybe("keywords", array(0..=5, trimmed(2..=40)))?.unwrap_or_default()),
            is_public: fields.maybe("isPublic", boolean)?.unwrap_or(false),
        })
    }
}

fn distinct(values: impl Iterator<Item = String>) -> Vec<String> {
    let mut seen = HashSet::new();
    values.filter(|value| seen.insert(value.clone())).collect()
}

/// The definition as it is stored, and whose ids its people are.
async fn normalized(ctx: &Ctx, mut given: Definition) -> Result<Definition, Fail> {
    if !given.people.is_empty() {
        let clean: Vec<String> = given.people.iter().map(|p| p.strip_prefix('@').unwrap_or(p).to_owned()).collect();
        // A handle is matched by `ilike` as it was given, as Node asks it.
        let sql = r#"select id from "user" where handle ilike any($1) or id = any($1) order by id limit 20"#;
        let rows = ctx.db.all("user.resolve", sql, &[&clean]).await?;
        given.people = rows.iter().map(|row| row.try_get(0)).collect::<Result<_, _>>()?;
    }
    if given.tags.is_empty() && given.people.is_empty() && given.keywords.is_empty() {
        return Err(Reply::error(400, "Add at least one tag, person or keyword").into());
    }
    given.description = given.description.filter(|text| !text.is_empty());
    given.tags = distinct(given.tags.into_iter());
    given.keywords = distinct(given.keywords.iter().map(|word| word.to_lowercase()));
    Ok(given)
}

/// `setFeedPeople`.
async fn set_people(ctx: &Ctx, feed: &str, people: &[String]) -> Result<(), Fail> {
    let tx = ctx.db.begin().await?;
    let sql = r#"delete from custom_feed_member where "feedId" = $1 and "userId" <> all($2)"#;
    tx.all("customFeedMember.drop", sql, &[&feed, &people]).await?;
    let sql = r#"insert into custom_feed_member ("feedId", "userId") select $1, unnest($2::text[])
        on conflict do nothing"#;
    tx.all("customFeedMember.fill", sql, &[&feed, &people]).await?;
    tx.commit().await
}

#[derive(Serialize)]
struct Made {
    feed: Summary,
}

async fn create(ctx: Ctx, given: Definition) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let feed = normalized(&ctx, given).await?;
    let count = r#"select count(*) from custom_feed where "ownerId" = $1 and kind = 'feed'"#;
    let row = ctx.db.one("customFeed.countFeeds", count, &[&me]).await?;
    if row.map(|row| row.try_get::<_, i64>(0)).transpose()?.unwrap_or(0) >= MOST_FEEDS {
        return Err(Reply::error(409, &format!("You can have at most {MOST_FEEDS} feeds")).into());
    }
    let id = id::cuid();
    let visibility = if feed.is_public { "PUBLIC" } else { "PRIVATE" };
    let sql = r#"insert into custom_feed
        (id, "ownerId", kind, name, description, tags, keywords, "isPublic", visibility, "updatedAt")
        values ($1, $2, 'feed', $3, $4, $5, $6, $7, $8::text::"ListVisibility", $9)"#;
    let args: [&dyn Arg; 9] =
        [&id, &me, &feed.name, &feed.description, &feed.tags, &feed.keywords, &feed.is_public, &visibility, &At::now()];
    ctx.db.all("customFeed.createFeed", sql, &args).await?;
    if !feed.people.is_empty() {
        set_people(&ctx, &id, &feed.people).await?;
    }
    let sql = format!("select {COLUMNS} from custom_feed f where f.id = $1");
    let row = ctx.db.one("customFeed.made", &sql, &[&id]).await?;
    let row = row.ok_or_else(|| Fail::broke("the feed just made is not there"))?;
    Ok(Reply::json(&Made { feed: summary(&row, Some(&me), false)? })?.status(StatusCode::CREATED))
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

const DONE: Json<Done> = Json(Done { ok: true });

fn gone() -> Fail {
    Reply::error(404, "Not found").into()
}

async fn update(ctx: Ctx, given: Definition) -> Result<Json<Done>, Fail> {
    let me = ctx.me()?.id.clone();
    let id = ctx.param("id").to_owned();
    let feed = normalized(&ctx, given).await?;
    let visibility = if feed.is_public { "PUBLIC" } else { "PRIVATE" };
    let sql = r#"update custom_feed set name = $3, description = $4, tags = $5, keywords = $6, "isPublic" = $7,
        visibility = $8::text::"ListVisibility", "updatedAt" = $9
        where id = $1 and "ownerId" = $2 and kind = 'feed' returning id"#;
    let args: [&dyn Arg; 9] =
        [&id, &me, &feed.name, &feed.description, &feed.tags, &feed.keywords, &feed.is_public, &visibility, &At::now()];
    if ctx.db.all("customFeed.updateFeed", sql, &args).await?.is_empty() {
        return Err(gone());
    }
    set_people(&ctx, &id, &feed.people).await?;
    Ok(DONE)
}

async fn delete(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let sql = r#"delete from custom_feed where id = $1 and "ownerId" = $2 returning id"#;
    let args: [&dyn Arg; 2] = [&ctx.param("id"), &ctx.me()?.id];
    if ctx.db.all("customFeed.deleteFeed", sql, &args).await?.is_empty() {
        return Err(gone());
    }
    Ok(DONE)
}

/// Only a published feed of somebody else is subscribed to.
async fn set_subscribed(ctx: Ctx, on: bool) -> Result<Json<Done>, Fail> {
    let me = ctx.me()?.id.clone();
    let id = ctx.param("id").to_owned();
    let sql = r#"select "ownerId", "isPublic" from custom_feed where id = $1"#;
    let row = ctx.db.one("customFeed.subscribable", sql, &[&id]).await?.ok_or_else(gone)?;
    if !row.try_get::<_, bool>(1)? || row.try_get::<_, String>(0)? == me {
        return Err(gone());
    }
    let tx = ctx.db.begin().await?;
    let (sql, step) = if on {
        (
            r#"insert into custom_feed_subscription ("feedId", "userId") values ($1, $2)
            on conflict do nothing returning "feedId""#,
            1,
        )
    } else {
        (r#"delete from custom_feed_subscription where "feedId" = $1 and "userId" = $2 returning "feedId""#, -1)
    };
    if !tx.all("customFeedSubscription.set", sql, &[&id, &me]).await?.is_empty() {
        let sql =
            r#"update custom_feed set "subscriberCount" = "subscriberCount" + $2, "updatedAt" = $3 where id = $1"#;
        let args: [&dyn Arg; 3] = [&id, &step, &At::now()];
        tx.all("customFeed.subscribers", sql, &args).await?;
    }
    tx.commit().await?;
    Ok(DONE)
}

async fn subscribe(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    set_subscribed(ctx, true).await
}

async fn unsubscribe(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    set_subscribed(ctx, false).await
}
