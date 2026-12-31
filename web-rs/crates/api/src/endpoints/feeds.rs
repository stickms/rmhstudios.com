//! Custom feeds (`lib/discovery/feeds.server.ts`, and `readFeedPage` of `lib/feeds/feeds.server.ts`). A keyword alert's
//! page is left to Node, which alone has its matcher.

use std::collections::{HashMap, HashSet};

use http::{Method, StatusCode, header};
use serde::Serialize;

use crate::App;
use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, DAY, Json as Any};
use crate::limit::{READ, WRITE};
use crate::people::{self, Person};
use crate::posts;
use crate::reply::Reply;
use crate::valid;
use crate::visible;

const MOST_FEEDS: i64 = 10;
const PAGE: usize = 20;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/feeds", list).limit(READ),
        endpoint(Method::POST, "/api/feeds", create).limit(WRITE),
        endpoint(Method::GET, "/api/feeds/$id", view).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::PATCH, "/api/feeds/$id", update).limit(WRITE),
        endpoint(Method::DELETE, "/api/feeds/$id", remove).limit(WRITE),
        endpoint(Method::POST, "/api/feeds/$id/subscribe", subscribe).limit(WRITE),
        endpoint(Method::DELETE, "/api/feeds/$id/subscribe", unsubscribe).limit(WRITE),
    ]
}

/// `feedSelect`, of `custom_feed f`.
const COLUMNS: &str = r#"f.id, f.kind, f.query, f.name, f.description, coalesce(f.tags, '{}'),
    coalesce(f.keywords, '{}'), (select count(*)::int4 from custom_feed_member m where m."feedId" = f.id),
    f."isPublic", f."subscriberCount", f."ownerId", f.visibility::text"#;

struct Feed {
    id: String,
    kind: String,
    query: Option<String>,
    name: String,
    description: Option<String>,
    tags: Vec<String>,
    keywords: Vec<String>,
    people_count: i32,
    is_public: bool,
    subscriber_count: i32,
    owner: String,
    visibility: String,
}

impl Feed {
    fn read(row: &tokio_postgres::Row) -> Result<Feed, Fail> {
        Ok(Feed {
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
            owner: row.try_get(10)?,
            visibility: row.try_get(11)?,
        })
    }

    fn summary(&self, viewer: Option<&str>, subscribed: bool) -> Summary<'_> {
        Summary {
            id: &self.id,
            kind: &self.kind,
            query: self.query.as_deref(),
            name: &self.name,
            description: self.description.as_deref(),
            tags: &self.tags,
            keywords: &self.keywords,
            people_count: self.people_count,
            is_public: self.is_public,
            subscriber_count: self.subscriber_count,
            is_owner: viewer == Some(self.owner.as_str()),
            subscribed,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary<'a> {
    id: &'a str,
    kind: &'a str,
    query: Option<&'a str>,
    name: &'a str,
    description: Option<&'a str>,
    tags: &'a [String],
    keywords: &'a [String],
    people_count: i32,
    is_public: bool,
    subscriber_count: i32,
    is_owner: bool,
    subscribed: bool,
}

fn private<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

async fn feeds(app: &App, name: &'static str, rest: &str, args: &[&dyn Arg]) -> Result<Vec<Feed>, Fail> {
    let sql = format!("select {COLUMNS} from custom_feed f {rest}");
    app.db.all(name, &sql, args).await?.iter().map(Feed::read).collect()
}

async fn list(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.as_str();
    let mine_args: [&dyn Arg; 2] = [&me, &MOST_FEEDS];
    let (mine, subscriptions, popular) = tokio::try_join!(
        feeds(
            &ctx,
            "customFeed.mine",
            r#"where f."ownerId" = $1 and f.kind = 'feed' order by f."createdAt" desc, f.id limit $2"#,
            &mine_args,
        ),
        feeds(
            &ctx,
            "customFeedSubscription.mine",
            r#"join custom_feed_subscription s on s."feedId" = f.id where s."userId" = $1
            order by s."createdAt" desc, s."feedId" limit 30"#,
            &mine_args[..1],
        ),
        feeds(
            &ctx,
            "customFeed.popular",
            r#"where f."isPublic" order by f."subscriberCount" desc, f."createdAt" desc, f.id limit 12"#,
            &[],
        ),
    )?;
    let subbed: HashSet<&str> = subscriptions.iter().map(|feed| feed.id.as_str()).collect();
    let viewer = Some(me);

    #[derive(Serialize)]
    struct Feeds<'a> {
        mine: Vec<Summary<'a>>,
        subscribed: Vec<Summary<'a>>,
        popular: Vec<Summary<'a>>,
    }
    private(&Feeds {
        mine: mine.iter().map(|feed| feed.summary(viewer, subbed.contains(feed.id.as_str()))).collect(),
        subscribed: subscriptions
            .iter()
            .filter(|feed| feed.owner != me)
            .map(|feed| feed.summary(viewer, true))
            .collect(),
        popular: popular
            .iter()
            .filter(|feed| feed.owner != me)
            .map(|feed| feed.summary(viewer, subbed.contains(feed.id.as_str())))
            .collect(),
    })
}

/// `customFeedSchema`.
struct Definition {
    name: String,
    description: Option<String>,
    tags: Vec<String>,
    people: Vec<String>,
    keywords: Vec<String>,
    is_public: bool,
}

/// `tagSchema`: a hashtag in small letters, without its sign.
fn tag(value: &Any) -> Result<String, valid::No> {
    let text = js::trim(value.as_str().ok_or(valid::No)?).to_lowercase();
    let bare = text.strip_prefix('#').unwrap_or(&text);
    let letters = (1..=50).contains(&bare.chars().count());
    if letters && bare.chars().all(|c| c == '_' || js::is_letter(c) || js::is_number(c)) {
        Ok(bare.to_owned())
    } else {
        Err(valid::No)
    }
}

/// Each once, where it first stood (`[...new Set(list)]`).
fn once(list: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    list.into_iter().filter(|item| seen.insert(item.clone())).collect()
}

impl Input for Definition {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = valid::object(given.body)?;
        let person = valid::trimmed(1..=64);
        let keyword = valid::trimmed(2..=40);
        let people = body.maybe("people", valid::array(0..=10, person))?.unwrap_or_default();
        let keywords = body.maybe("keywords", valid::array(0..=5, keyword))?.unwrap_or_default();
        Ok(Definition {
            name: body.must("name", valid::trimmed(2..=60))?.to_owned(),
            description: body.maybe("description", valid::trimmed(0..=200))?.map(str::to_owned),
            tags: body.maybe("tags", valid::array(0..=5, tag))?.unwrap_or_default(),
            people: people.into_iter().map(str::to_owned).collect(),
            keywords: keywords.into_iter().map(str::to_lowercase).collect(),
            is_public: body.maybe("isPublic", valid::boolean)?.unwrap_or(false),
        })
    }
}

/// `normalize`: what is stored, and whom the feed names. None when it names nothing at all.
async fn normalize(app: &App, mut feed: Definition) -> Result<Option<(Definition, Vec<String>)>, Fail> {
    let people = if feed.people.is_empty() {
        Vec::new()
    } else {
        let clean: Vec<String> =
            feed.people.iter().map(|one| one.strip_prefix('@').unwrap_or(one).to_owned()).collect();
        let sql = r#"select id from "user" where handle ilike any($1) or id = any($1) order by id limit 20"#;
        let rows = app.db.all("user.named", sql, &[&clean]).await?;
        rows.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<String>, Fail>>()?
    };
    if feed.tags.is_empty() && people.is_empty() && feed.keywords.is_empty() {
        return Ok(None);
    }
    feed.tags = once(feed.tags);
    feed.keywords = once(feed.keywords);
    feed.description = feed.description.filter(|said| !said.is_empty());
    Ok(Some((feed, people)))
}

const NOTHING_NAMED: &str = "Add at least one tag, person or keyword";

/// `setFeedPeople`.
async fn set_people(app: &App, feed: &str, people: &[String]) -> Result<(), Fail> {
    let tx = app.db.begin().await?;
    let sql = r#"delete from custom_feed_member where "feedId" = $1 and "userId" <> all($2)"#;
    tx.all("customFeedMember.drop", sql, &[&feed, &people]).await?;
    let sql = r#"insert into custom_feed_member ("feedId", "userId") select $1, unnest($2::text[])
        on conflict do nothing"#;
    tx.all("customFeedMember.add", sql, &[&feed, &people]).await?;
    tx.commit().await
}

async fn create(ctx: Ctx, asked: Definition) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some((feed, people)) = normalize(&ctx, asked).await? else { return Ok(Reply::error(400, NOTHING_NAMED)) };
    let sql = r#"select count(*) from custom_feed where "ownerId" = $1 and kind = 'feed'"#;
    let row = ctx.db.one("customFeed.count", sql, &[me]).await?.ok_or_else(|| Fail::broke("nothing was counted"))?;
    if row.try_get::<_, i64>(0)? >= MOST_FEEDS {
        return Ok(Reply::error(409, "You can have at most 10 feeds"));
    }
    let id = id::cuid();
    let visibility = if feed.is_public { "PUBLIC" } else { "PRIVATE" };
    let sql = r#"insert into custom_feed (id, "ownerId", kind, name, description, tags, keywords, "isPublic",
        visibility, "updatedAt") values ($1, $2, 'feed', $3, $4, $5, $6, $7, $8::text::"ListVisibility", $9)"#;
    let now = At::now();
    let args: [&dyn Arg; 9] =
        [&id, me, &feed.name, &feed.description, &feed.tags, &feed.keywords, &feed.is_public, &visibility, &now];
    ctx.db.all("customFeed.create", sql, &args).await?;
    if !people.is_empty() {
        set_people(&ctx, &id, &people).await?;
    }
    let made = feeds(&ctx, "customFeed.one", "where f.id = $1", &[&id]).await?;
    let made = made.first().ok_or_else(|| Fail::broke("the feed is gone"))?;

    #[derive(Serialize)]
    struct Made<'a> {
        feed: Summary<'a>,
    }
    Ok(Reply::json(&Made { feed: made.summary(Some(me), false) })?.status(StatusCode::CREATED))
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

fn done() -> Result<Reply, Fail> {
    Reply::json(&Done { ok: true })
}

fn not_found() -> Reply {
    Reply::error(404, "Not found")
}

async fn update(ctx: Ctx, asked: Definition) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let feed_id = ctx.param("id");
    let Some((feed, people)) = normalize(&ctx, asked).await? else { return Ok(Reply::error(400, NOTHING_NAMED)) };
    let visibility = if feed.is_public { "PUBLIC" } else { "PRIVATE" };
    let sql = r#"update custom_feed set name = $3, description = $4, tags = $5, keywords = $6, "isPublic" = $7,
        visibility = $8::text::"ListVisibility", "updatedAt" = $9
        where id = $1 and "ownerId" = $2 and kind = 'feed' returning 1"#;
    let now = At::now();
    let args: [&dyn Arg; 9] =
        [&feed_id, me, &feed.name, &feed.description, &feed.tags, &feed.keywords, &feed.is_public, &visibility, &now];
    if ctx.db.all("customFeed.update", sql, &args).await?.is_empty() {
        return Ok(not_found());
    }
    set_people(&ctx, feed_id, &people).await?;
    done()
}

async fn remove(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"delete from custom_feed where id = $1 and "ownerId" = $2 returning 1"#;
    if ctx.db.all("customFeed.delete", sql, &[&ctx.param("id"), me]).await?.is_empty() {
        return Ok(not_found());
    }
    done()
}

async fn set_subscribed(ctx: Ctx, on: bool) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let feed = ctx.param("id");
    let sql = r#"select "ownerId", "isPublic" from custom_feed where id = $1"#;
    let Some(row) = ctx.db.one("customFeed.owner", sql, &[&feed]).await? else { return Ok(not_found()) };
    if !row.try_get::<_, bool>(1)? || row.try_get::<_, &str>(0)? == me {
        return Ok(not_found());
    }
    let change = if on {
        r#"insert into custom_feed_subscription ("feedId", "userId") values ($1, $2) on conflict do nothing
            returning 1"#
    } else {
        r#"delete from custom_feed_subscription where "feedId" = $1 and "userId" = $2 returning 1"#
    };
    let tx = ctx.db.begin().await?;
    if !tx.all("customFeedSubscription.set", change, &[&feed, me]).await?.is_empty() {
        let sql = r#"update custom_feed set "subscriberCount" = "subscriberCount" + $2, "updatedAt" = $3
            where id = $1"#;
        let step: i32 = if on { 1 } else { -1 };
        tx.all("customFeed.subscribers", sql, &[&feed, &step, &At::now()]).await?;
    }
    tx.commit().await?;
    done()
}

async fn subscribe(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    set_subscribed(ctx, true).await
}

async fn unsubscribe(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    set_subscribed(ctx, false).await
}

/// `feedViewQuery`.
struct After(Option<String>);

impl Input for After {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(After(given.query.text("cursor", 0..=80)?.map(str::to_owned)))
    }
}

/// `parseCursor`: `<when>|<id>`. A date that only JavaScript reads is left to Node.
fn cursor(text: Option<&str>) -> Result<Option<(At, String)>, Fail> {
    let mut parts = text.unwrap_or_default().split('|');
    let (when, id) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
    if when.is_empty() || id.is_empty() {
        return Ok(None);
    }
    At::parse(when).map(|at| Some((at, id.to_owned()))).ok_or(Fail::Node)
}

/// The posts of one source, newest first: what `source` says of them, among those the viewer may read.
async fn hits(
    app: &App,
    viewer: Option<&str>,
    after: Option<&(At, String)>,
    source: impl FnOnce(&mut Sql) -> String,
) -> Result<Vec<(String, At)>, Fail> {
    let mut sql = Sql::new(
        r#"select p.id, p."createdAt" from rmheet p where p."threadRootId" is null and p."communityId" is null"#,
    );
    let source = source(&mut sql);
    sql.push(&format!(" and {source}"));
    visible::posts(app, &mut sql, "p", viewer, true).await?;
    if let Some((at, id)) = after {
        let (at, id) = (sql.arg(*at), sql.arg(id.clone()));
        sql.push(&format!(r#" and (p."createdAt" < {at} or (p."createdAt" = {at} and p.id < {id}))"#));
    }
    sql.push(&format!(r#" order by p."createdAt" desc, p.id desc limit {}"#, PAGE + 1));
    let rows = sql.all(&app.db, "rmheet.ofFeed").await?;
    rows.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).collect()
}

/// `readFeedPage`: the ids of one page, and where the next one begins.
async fn feed_page(
    app: &App,
    feed: &Feed,
    members: &[String],
    viewer: Option<&str>,
    after: Option<(At, String)>,
) -> Result<(Vec<String>, Option<String>), Fail> {
    if members.is_empty() && feed.tags.is_empty() && feed.keywords.is_empty() {
        return Ok((Vec::new(), None));
    }
    let hidden = visible::hidden(app, viewer).await;
    let people: Vec<String> = members.iter().filter(|id| !hidden.contains(id)).cloned().collect();
    let after = after.as_ref();
    let mut found = Vec::new();
    if !people.is_empty() {
        found.extend(hits(app, viewer, after, |sql| format!(r#"p."userId" = any({})"#, sql.arg(people))).await?);
    }
    if !feed.tags.is_empty() {
        let tags = |sql: &mut Sql| {
            let tags = sql.arg(feed.tags.clone());
            format!(
                r#"exists (select 1 from post_hashtag ph join hashtag h on h.id = ph."hashtagId"
                where ph."rmheetId" = p.id and h.tag = any({tags}))"#
            )
        };
        found.extend(hits(app, viewer, after, tags).await?);
    }
    if !feed.keywords.is_empty() {
        let keywords = |sql: &mut Sql| {
            let since = sql.arg(At::now().plus(-14 * DAY));
            // A priced post is matched only for whoever may read all of it.
            let mine = viewer.map(|viewer| {
                let viewer = sql.arg(viewer.to_owned());
                format!(
                    r#" or p."userId" = {viewer} or exists (select 1 from post_unlock u
                    where u."rmheetId" = p.id and u."userId" = {viewer})"#
                )
            });
            let any: Vec<String> =
                feed.keywords.iter().map(|word| format!("p.content ilike {}", sql.arg(format!("%{word}%")))).collect();
            format!(
                r#"p."createdAt" >= {since} and (p."unlockPrice" is null or p."unlockPrice" <= 0{}) and ({})"#,
                mine.unwrap_or_default(),
                any.join(" or ")
            )
        };
        found.extend(hits(app, viewer, after, keywords).await?);
    }
    let merged: HashMap<String, At> = found.into_iter().collect();
    let mut ordered: Vec<(String, At)> = merged.into_iter().collect();
    ordered.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.0.cmp(&a.0)));
    let more = ordered.len() > PAGE;
    ordered.truncate(PAGE);
    let next = ordered.last().filter(|_| more).map(|(id, at)| format!("{at}|{id}"));
    Ok((ordered.into_iter().map(|(id, _)| id).collect(), next))
}

async fn view(ctx: Ctx, After(asked): After) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|member| member.id.as_str());
    let id = ctx.param("id");
    let found = feeds(&ctx, "customFeed.one", "where f.id = $1", &[&id]).await?;
    let Some(feed) = found.first() else { return Ok(not_found()) };
    let is_owner = viewer == Some(feed.owner.as_str());
    if !is_owner && !(feed.is_public || feed.visibility != "PRIVATE") {
        return Ok(not_found());
    }
    if feed.kind == "alert" && feed.query.as_deref().is_some_and(|query| !query.is_empty()) {
        return Err(Fail::Node);
    }
    let after = cursor(asked.as_deref())?;
    let sql = r#"select "userId" from custom_feed_member where "feedId" = $1"#;
    let members = visible::ids(&ctx, "customFeedMember.of", sql, &feed.id).await?;
    let (ids, next_cursor) = feed_page(&ctx, feed, &members, viewer, after).await?;
    let mut rows = if ids.is_empty() {
        Vec::new()
    } else {
        posts::rows(&ctx, "rmheet.byIds", viewer, async |sql| {
            let ids = sql.arg(ids.clone());
            sql.push(&format!(" and p.id = any({ids})"));
            Ok(())
        })
        .await?
    };
    rows.sort_by_key(|post| ids.iter().position(|id| *id == post.id));
    let muted = visible::muted_words(&ctx, viewer).await?;
    let items = visible::without_muted(posts::cards(&ctx, &rows, viewer).await?, &muted);
    let subscribed = match viewer {
        Some(viewer) => {
            let sql = r#"select 1 from custom_feed_subscription where "feedId" = $1 and "userId" = $2"#;
            ctx.db.one("customFeedSubscription.one", sql, &[&feed.id, &viewer]).await?.is_some()
        }
        None => false,
    };
    // The owner gets the people back as handles, so that the form sends them again.
    let mut named = Vec::new();
    if is_owner && !members.is_empty() {
        let sql = r#"select id, handle from "user" where id = any($1)"#;
        for row in ctx.db.all("user.handles", sql, &[&members]).await? {
            let (id, handle): (String, Option<String>) = (row.try_get(0)?, row.try_get(1)?);
            named.push(handle.filter(|handle| !handle.is_empty()).map_or(id, |handle| format!("@{handle}")));
        }
    }
    let owners = people::fresh(&ctx, std::slice::from_ref(&feed.owner)).await?;
    let owner = owners.get(&feed.owner).ok_or_else(|| Fail::broke("a feed's owner is not there"))?;

    #[derive(Serialize)]
    struct Of<'a> {
        #[serde(flatten)]
        summary: Summary<'a>,
        people: Vec<String>,
        owner: &'a Person,
    }
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct View<'a> {
        feed: Of<'a>,
        items: Vec<posts::Card>,
        next_cursor: Option<String>,
    }
    let of = Of { summary: feed.summary(viewer, subscribed), people: named, owner: owner.as_ref() };
    private(&View { feed: of, items, next_cursor })
}
