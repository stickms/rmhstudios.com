//! A named, ordered list of one author's own public posts (`lib/posts-plus/series.server.ts`). A part is live while its
//! post is neither deleted nor past its time, which every read asks for itself.

use http::{Method, StatusCode, header};
use serde::{Deserialize, Serialize};
use tokio_postgres::Row;

use crate::cache::Keep;
use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::At;
use crate::limit::{READ, WRITE};
use crate::people::{self, Person};
use crate::posts::{self, Card};
use crate::reply::Reply;
use crate::valid;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/series", list).limit(READ),
        endpoint(Method::POST, "/api/series", create).limit(WRITE),
        endpoint(Method::GET, "/api/series/$id", view).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::PATCH, "/api/series/$id", update).limit(WRITE),
        endpoint(Method::DELETE, "/api/series/$id", remove).limit(WRITE),
        endpoint(Method::PUT, "/api/series/$id/follow", follow).limit(WRITE),
        endpoint(Method::DELETE, "/api/series/$id/follow", unfollow).limit(WRITE),
        endpoint(Method::PATCH, "/api/series/$id/posts/$postId", move_part).limit(WRITE),
        endpoint(Method::DELETE, "/api/series/$id/posts/$postId", remove_part).limit(WRITE),
        endpoint(Method::GET, "/api/series/post/$postId", nav).for_whom(Who::Anybody).limit(READ),
    ]
}

const MOST_SERIES: i64 = 50;
const MOST_POSTS: i64 = 200;
const NAV_MS: u64 = 30_000;

const NOT_FOUND: &str = "Series not found";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: String,
    title: String,
    description: Option<String>,
    post_count: i32,
    follow_count: i32,
    updated_at: At,
    #[serde(skip_serializing_if = "Option::is_none")]
    author: Option<Person>,
}

const SUMMARY: &str = r#"s.id, s.title, s.description, s."postCount", s."followCount", s."updatedAt""#;

fn summary(row: &Row, author: Option<Person>) -> Result<Summary, Fail> {
    Ok(Summary {
        id: row.try_get(0)?,
        title: row.try_get(1)?,
        description: row.try_get(2)?,
        post_count: row.try_get(3)?,
        follow_count: row.try_get(4)?,
        updated_at: row.try_get(5)?,
        author,
    })
}

#[derive(Serialize)]
struct Lists {
    mine: Vec<Summary>,
    following: Vec<Summary>,
}

fn private<T: Serialize>(value: &T, control: &str) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, control))
}

async fn list(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let mine = format!(
        r#"select {SUMMARY} from post_series s where s."userId" = $1 order by s."updatedAt" desc, s.id limit $2"#
    );
    let followed = format!(
        r#"select {SUMMARY}, {} from post_series_follow f join post_series s on s.id = f."seriesId"
            join ({}) on u.id = s."userId" where f."userId" = $1
            order by f."createdAt" desc, f."seriesId", f."userId" limit 50"#,
        people::COLUMNS,
        people::FROM
    );
    let mine_args: [&dyn Arg; 2] = [me, &MOST_SERIES];
    let followed_args: [&dyn Arg; 1] = [me];
    let (mine, followed) = tokio::try_join!(
        ctx.db.all("postSeries.mine", &mine, &mine_args),
        ctx.db.all("postSeriesFollow.mine", &followed, &followed_args),
    )?;
    let lists = Lists {
        mine: mine.iter().map(|row| summary(row, None)).collect::<Result<_, _>>()?,
        following: followed
            .iter()
            .map(|row| summary(row, Some(Person::read(&ctx, row, 6)?)))
            .collect::<Result<_, _>>()?,
    };
    private(&lists, "private, no-store")
}

/// `seriesCreateSchema`, and its `.partial()`.
struct Details {
    title: Option<String>,
    description: Option<String>,
}

fn details(given: &Given<'_>) -> Result<Details, valid::No> {
    let fields = valid::object(given.body)?;
    Ok(Details {
        title: fields.maybe("title", valid::trimmed(2..=80))?.map(str::to_owned),
        description: fields.maybe("description", valid::trimmed(0..=280))?.map(str::to_owned),
    })
}

struct New(String, Option<String>);

impl Input for New {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let details = details(&given)?;
        Ok(New(details.title.ok_or(Invalid::Body)?, details.description))
    }
}

struct Changes(Details);

impl Input for Changes {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Changes(details(&given)?))
    }
}

#[derive(Serialize)]
struct Made {
    id: String,
    title: String,
}

async fn create(ctx: Ctx, New(title, description): New) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select count(*) from post_series where "userId" = $1"#;
    let row = ctx.db.one("postSeries.count", sql, &[me]).await?;
    if row.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? >= MOST_SERIES {
        return Ok(Reply::error(400, "You can have at most 50 series"));
    }
    let id = id::cuid();
    let now = At::now();
    let description = description.filter(|text| !text.is_empty());
    let sql = r#"insert into post_series (id, "userId", title, description, "postCount", "followCount", "createdAt",
        "updatedAt") values ($1, $2, $3, $4, 0, 0, $5, $5)"#;
    ctx.db.all("postSeries.create", sql, &[&id, me, &title, &description, &now]).await?;
    Ok(Reply::json(&Made { id, title })?.status(StatusCode::CREATED))
}

/// `bustNav`.
async fn bust(ctx: &Ctx, series: &str) {
    ctx.cache.drop_prefix(&format!("series:nav:{series}")).await;
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

const DONE: Done = Done { ok: true };

async fn update(ctx: Ctx, Changes(changes): Changes) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let series = ctx.param("id").to_owned();
    let found = if changes.title.is_none() && changes.description.is_none() {
        // Nothing to set writes nothing, the time included.
        let sql = r#"select 1 from post_series where id = $1 and "userId" = $2"#;
        ctx.db.one("postSeries.own", sql, &[&series, me]).await?.is_some()
    } else {
        let has_description = changes.description.is_some();
        let description = changes.description.filter(|text| !text.is_empty());
        let now = At::now();
        let sql = r#"update post_series set title = coalesce($3, title),
            description = case when $4 then $5 else description end, "updatedAt" = $6
            where id = $1 and "userId" = $2 returning id"#;
        let args: [&dyn Arg; 6] = [&series, me, &changes.title, &has_description, &description, &now];
        !ctx.db.all("postSeries.update", sql, &args).await?.is_empty()
    };
    if !found {
        return Ok(Reply::error(404, NOT_FOUND));
    }
    bust(&ctx, &series).await;
    Reply::json(&DONE)
}

async fn owns(ctx: &Ctx, series: &str, me: &str) -> Result<bool, Fail> {
    let sql = r#"select 1 from post_series where id = $1 and "userId" = $2"#;
    Ok(ctx.db.one("postSeries.own", sql, &[&series, &me]).await?.is_some())
}

async fn remove(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let series = ctx.param("id");
    if !owns(&ctx, series, me).await? {
        return Ok(Reply::error(404, NOT_FOUND));
    }
    // The items go with the series, and the hint on the posts does not.
    let sql = r#"select "postId" from post_series_item where "seriesId" = $1 order by "postId" limit $2"#;
    let members = ctx.db.all("postSeriesItem.members", sql, &[&series, &(MOST_POSTS + 50)]).await?;
    let members = members.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<String>, Fail>>()?;
    let tx = ctx.db.begin().await?;
    let now = At::now();
    let sql = r#"update rmheet set "seriesId" = null, "updatedAt" = $3 where id = any($1) and "seriesId" = $2"#;
    tx.all("rmheet.leaveSeries", sql, &[&members, &series, &now]).await?;
    tx.all("postSeries.delete", "delete from post_series where id = $1", &[&series]).await?;
    tx.commit().await?;
    bust(&ctx, series).await;
    Reply::json(&DONE)
}

async fn remove_part(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let (series, post) = (ctx.param("id"), ctx.param("postId"));
    if !owns(&ctx, series, me).await? {
        return Ok(Reply::error(404, NOT_FOUND));
    }
    let tx = ctx.db.begin().await?;
    let sql = r#"delete from post_series_item where "postId" = $1 and "seriesId" = $2 returning "postId""#;
    if !tx.all("postSeriesItem.delete", sql, &[&post, &series]).await?.is_empty() {
        let now = At::now();
        let sql = r#"update rmheet set "seriesId" = null, "updatedAt" = $3 where id = $1 and "seriesId" = $2"#;
        tx.all("rmheet.leaveSeries", sql, &[&post, &series, &now]).await?;
        let sql = r#"update post_series set "postCount" = "postCount" - 1, "updatedAt" = $2
            where id = $1 and "postCount" > 0"#;
        tx.all("postSeries.fewer", sql, &[&series, &now]).await?;
    }
    tx.commit().await?;
    bust(&ctx, series).await;
    Reply::json(&DONE)
}

struct Direction(&'static str);

impl Input for Direction {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Direction(valid::object(given.body)?.must("direction", valid::one_of(&["up", "down"]))?))
    }
}

/// Swaps a part with its neighbour. Positions are an ordering key, not a dense index.
async fn move_part(ctx: Ctx, Direction(direction): Direction) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let (series, post) = (ctx.param("id"), ctx.param("postId"));
    if !owns(&ctx, series, me).await? {
        return Ok(Reply::error(404, NOT_FOUND));
    }
    let sql = r#"select position from post_series_item where "postId" = $1 and "seriesId" = $2 limit 1"#;
    let Some(row) = ctx.db.one("postSeriesItem.position", sql, &[&post, &series]).await? else {
        return Ok(Reply::error(404, "Post is not in this series"));
    };
    let position: i32 = row.try_get(0)?;
    let sql = if direction == "up" {
        r#"select "postId", position from post_series_item where "seriesId" = $1 and position < $2
            order by position desc limit 1"#
    } else {
        r#"select "postId", position from post_series_item where "seriesId" = $1 and position > $2
            order by position limit 1"#
    };
    let Some(row) = ctx.db.one("postSeriesItem.neighbour", sql, &[&series, &position]).await? else {
        return Reply::json(&DONE);
    };
    let (other, theirs): (String, i32) = (row.try_get(0)?, row.try_get(1)?);
    let tx = ctx.db.begin().await?;
    let sql = r#"update post_series_item set position = $2 where "postId" = $1 returning "postId""#;
    let first = tx.all("postSeriesItem.move", sql, &[&post, &theirs]).await?;
    let second = tx.all("postSeriesItem.move", sql, &[&other, &position]).await?;
    if first.is_empty() || second.is_empty() {
        return Err(Fail::broke("a part that was there is gone"));
    }
    tx.commit().await?;
    bust(&ctx, series).await;
    Reply::json(&DONE)
}

#[derive(Serialize)]
struct Following {
    following: bool,
}

async fn follow(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    set_follow(&ctx, true).await
}

async fn unfollow(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    set_follow(&ctx, false).await
}

async fn set_follow(ctx: &Ctx, follow: bool) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let series = ctx.param("id");
    let sql = r#"select "userId" from post_series where id = $1"#;
    let Some(row) = ctx.db.one("postSeries.owner", sql, &[&series]).await? else {
        return Ok(Reply::error(404, NOT_FOUND));
    };
    if row.try_get::<_, String>(0)? == *me {
        return Ok(Reply::error(400, "You already own this series"));
    }
    let now = At::now();
    if follow {
        let sql = r#"insert into post_series_follow ("seriesId", "userId", "createdAt") values ($1, $2, $3)
            on conflict do nothing returning "seriesId""#;
        if !ctx.db.all("postSeriesFollow.create", sql, &[&series, me, &now]).await?.is_empty() {
            let sql = r#"update post_series set "followCount" = "followCount" + 1, "updatedAt" = $2 where id = $1
                returning id"#;
            if ctx.db.all("postSeries.followed", sql, &[&series, &now]).await?.is_empty() {
                return Err(Fail::broke("the series is gone"));
            }
        }
    } else {
        let sql = r#"delete from post_series_follow where "seriesId" = $1 and "userId" = $2 returning "seriesId""#;
        if !ctx.db.all("postSeriesFollow.delete", sql, &[&series, me]).await?.is_empty() {
            let sql = r#"update post_series set "followCount" = "followCount" - 1, "updatedAt" = $2
                where id = $1 and "followCount" > 0"#;
            ctx.db.all("postSeries.unfollowed", sql, &[&series, &now]).await?;
        }
    }
    bust(ctx, series).await;
    Reply::json(&Following { following: follow })
}

async fn is_following(ctx: &Ctx, series: &str) -> Result<bool, Fail> {
    let Some(me) = ctx.member() else { return Ok(false) };
    let sql = r#"select 1 from post_series_follow where "seriesId" = $1 and "userId" = $2"#;
    Ok(ctx.db.one("postSeriesFollow.own", sql, &[&series, &me.id]).await?.is_some())
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Part {
    post_id: String,
    handle: Option<String>,
}

#[derive(Serialize)]
struct Ref<'a> {
    id: &'a str,
    handle: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Named<'a> {
    id: String,
    title: String,
    total: usize,
    following: bool,
    author_id: &'a str,
}

#[derive(Serialize)]
struct Nav<'a> {
    series: Named<'a>,
    position: usize,
    prev: Option<Ref<'a>>,
    next: Option<Ref<'a>>,
}

async fn nav(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let post = ctx.param("postId");
    let missing = || Reply::error(404, "Not found");
    let sql = r#"select s.id, s.title, s."userId" from post_series_item i join post_series s on s.id = i."seriesId"
        where i."postId" = $1"#;
    let Some(row) = ctx.db.one("postSeriesItem.byPost", sql, &[&post]).await? else { return Ok(missing()) };
    let (series, title, author): (String, String, String) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
    let load = async || {
        let sql = r#"select i."postId", u.handle from post_series_item i join rmheet p on p.id = i."postId"
            join "user" u on u.id = p."userId"
            where i."seriesId" = $1 and p."deletedAt" is null and (p."expiresAt" is null or p."expiresAt" > $2)
            order by i.position, i."postId" limit $3"#;
        let rows = ctx.db.all("postSeriesItem.live", sql, &[&series, &At::now(), &MOST_POSTS]).await?;
        rows.iter()
            .map(|row| Ok(Part { post_id: row.try_get(0)?, handle: row.try_get(1)? }))
            .collect::<Result<Vec<_>, Fail>>()
    };
    let parts = ctx.cache.get(&format!("series:nav:{series}"), Keep::ms(NAV_MS).here(), load).await?;
    let Some(index) = parts.iter().position(|part| part.post_id == post) else { return Ok(missing()) };
    let following = is_following(&ctx, &series).await?;
    let part = |at: Option<usize>| {
        at.and_then(|at| parts.get(at)).map(|part| Ref { id: &part.post_id, handle: part.handle.as_deref() })
    };
    let nav = Nav {
        position: index + 1,
        prev: part(index.checked_sub(1)),
        next: part(Some(index + 1)),
        series: Named { id: series.clone(), title, total: parts.len(), following, author_id: &author },
    };
    private(&nav, "private, max-age=30")
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Head {
    id: String,
    title: String,
    description: Option<String>,
    total: usize,
    follow_count: i32,
    following: bool,
    is_owner: bool,
    author: Person,
    updated_at: At,
}

#[derive(Serialize)]
struct View {
    series: Head,
    items: Vec<Card>,
}

async fn view(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let series = ctx.param("id").to_owned();
    let viewer = ctx.member().map(|user| user.id.clone());
    let sql = format!(
        r#"select {SUMMARY}, s."userId", {} from post_series s join ({}) on u.id = s."userId" where s.id = $1"#,
        people::COLUMNS,
        people::FROM
    );
    let Some(row) = ctx.db.one("postSeries.view", &sql, &[&series]).await? else {
        return Ok(Reply::error(404, "Not found"));
    };
    let owner: String = row.try_get(6)?;
    let head = summary(&row, Some(Person::read(&ctx, &row, 7)?))?;
    // A series shows its parts to whoever opens it, as Node's does: the cards take out what a viewer has not paid for.
    let found = posts::rows(&ctx, "postSeries.parts", viewer.as_deref(), async |sql| {
        let (id, now) = (sql.arg(series.clone()), sql.arg(At::now()));
        sql.push(&format!(
            r#" and p."deletedAt" is null and (p."expiresAt" is null or p."expiresAt" > {now})
            and p.id in (select i."postId" from post_series_item i where i."seriesId" = {id})
            order by (select i.position from post_series_item i where i."postId" = p.id), p.id limit {MOST_POSTS}"#
        ));
        Ok(())
    })
    .await?;
    let items = posts::cards(&ctx, &found, viewer.as_deref()).await?;
    let head = Head {
        total: items.len(),
        following: is_following(&ctx, &series).await?,
        is_owner: viewer.as_deref() == Some(owner.as_str()),
        author: head.author.ok_or_else(|| Fail::broke("a series without its author"))?,
        id: head.id,
        title: head.title,
        description: head.description,
        follow_count: head.follow_count,
        updated_at: head.updated_at,
    };
    private(&View { series: head, items }, "private, no-store")
}
