//! A member's series of posts (`lib/posts-plus/series.server.ts`). Adding a post to one tells its followers, which
//! Rust cannot yet, so that stays Node's.

use std::sync::Arc;

use http::{Method, StatusCode, header};
use serde::{Deserialize, Serialize};
use tokio_postgres::Row;

use crate::cache::Keep;
use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{At, Json as Any};
use crate::limit::{READ, WRITE};
use crate::people::{self, Person};
use crate::posts::{self, Card};
use crate::reply::{Json, Reply};
use crate::valid::{Fields, No, object, one_of, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/series", listed).limit(READ),
        endpoint(Method::POST, "/api/series", create).limit(WRITE),
        endpoint(Method::GET, "/api/series/$id", view).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::PATCH, "/api/series/$id", update).limit(WRITE),
        endpoint(Method::DELETE, "/api/series/$id", remove).limit(WRITE),
        endpoint(Method::PUT, "/api/series/$id/follow", follow).limit(WRITE),
        endpoint(Method::DELETE, "/api/series/$id/follow", unfollow).limit(WRITE),
        endpoint(Method::PATCH, "/api/series/$id/posts/$postId", move_post).limit(WRITE),
        endpoint(Method::DELETE, "/api/series/$id/posts/$postId", remove_post).limit(WRITE),
        endpoint(Method::GET, "/api/series/post/$postId", of_post).for_whom(Who::Anybody).limit(READ),
    ]
}

/// The most series of one member, and posts of one series.
const MOST_SERIES: i64 = 50;
const MOST_POSTS: i64 = 200;

fn refused(status: u16, error: &str) -> Fail {
    Reply::error(status, error).into()
}

fn not_found() -> Fail {
    refused(404, "Series not found")
}

fn own<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

const SUMMARY: &str = r#"s.id, s.title, s.description, s."postCount", s."followCount", s."updatedAt""#;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: String,
    title: String,
    description: Option<String>,
    post_count: i32,
    follow_count: i32,
    updated_at: At,
}

impl Summary {
    fn read(row: &Row) -> Result<Summary, Fail> {
        Ok(Summary {
            id: row.try_get(0)?,
            title: row.try_get(1)?,
            description: row.try_get(2)?,
            post_count: row.try_get(3)?,
            follow_count: row.try_get(4)?,
            updated_at: row.try_get(5)?,
        })
    }
}

#[derive(Serialize)]
struct Followed {
    #[serde(flatten)]
    summary: Summary,
    author: Arc<Person>,
}

#[derive(Serialize)]
struct Listed {
    mine: Vec<Summary>,
    following: Vec<Followed>,
}

async fn listed(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let mine = format!(
        r#"select {SUMMARY} from post_series s where s."userId" = $1 order by s."updatedAt" desc, s.id limit $2"#
    );
    let followed = format!(
        r#"select {SUMMARY}, s."userId" from post_series_follow f join post_series s on s.id = f."seriesId"
        where f."userId" = $1 order by f."createdAt" desc, f."seriesId" limit 50"#
    );
    let args: [&dyn Arg; 2] = [me, &MOST_SERIES];
    let theirs: [&dyn Arg; 1] = [me];
    let (mine, followed) = tokio::try_join!(
        ctx.db.all("postSeries.mine", &mine, &args),
        ctx.db.all("postSeriesFollow.mine", &followed, &theirs),
    )?;
    let authors: Vec<String> = followed.iter().map(|row| row.try_get(6)).collect::<Result<_, _>>()?;
    let people = people::fresh(&ctx, &authors).await?;
    let following = followed.iter().zip(&authors).map(|(row, author)| {
        let author = people.get(author).cloned().ok_or_else(|| Fail::broke("a series without its author"))?;
        Ok(Followed { summary: Summary::read(row)?, author })
    });
    own(&Listed {
        mine: mine.iter().map(Summary::read).collect::<Result<_, _>>()?,
        following: following.collect::<Result<_, Fail>>()?,
    })
}

struct New {
    title: Option<String>,
    description: Option<String>,
}

fn series_fields(fields: Fields<'_>) -> Result<New, No> {
    Ok(New {
        title: fields.maybe("title", trimmed(2..=80))?.map(str::to_owned),
        description: fields.maybe("description", trimmed(0..=280))?.map(str::to_owned),
    })
}

struct Create(String, Option<String>);

impl Input for Create {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let new = series_fields(object(given.body)?)?;
        Ok(Create(new.title.ok_or(No)?, new.description))
    }
}

#[derive(Serialize)]
struct Created {
    id: String,
    title: String,
}

async fn create(ctx: Ctx, Create(title, description): Create) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select count(*) from post_series where "userId" = $1"#;
    let count: i64 = ctx.db.one("postSeries.count", sql, &[me]).await?.map_or(Ok(0), |row| row.try_get(0))?;
    if count >= MOST_SERIES {
        return Err(refused(400, "You can have at most 50 series"));
    }
    let id = cuid();
    let description = description.filter(|text| !text.is_empty());
    let sql = r#"insert into post_series (id, "userId", title, description, "updatedAt") values ($1, $2, $3, $4, $5)
        returning id"#;
    ctx.db.one("postSeries.create", sql, &[&id, me, &title, &description, &At::now()]).await?;
    Ok(Reply::json(&Created { id, title })?.status(StatusCode::CREATED))
}

struct Update(New);

impl Input for Update {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Update(series_fields(object(given.body)?)?))
    }
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

/// What the pages of the posts in a series keep about it.
async fn forget_nav(ctx: &Ctx, series: &str) {
    ctx.cache.drop_prefix(&format!("series:nav:{series}")).await;
}

async fn update(ctx: Ctx, Update(new): Update) -> Result<Json<Done>, Fail> {
    let (me, series) = (&ctx.me()?.id, ctx.param("id"));
    // With nothing to change nothing is written, not even when it was (`updateMany` of no fields).
    if new.title.is_none() && new.description.is_none() {
        owned(&ctx).await?;
        forget_nav(&ctx, series).await;
        return Ok(Json(Done { ok: true }));
    }
    let mut sql = Sql::new(r#"update post_series set "updatedAt" = "#);
    let now = sql.arg(At::now());
    sql.push(&now);
    if let Some(title) = new.title {
        let title = sql.arg(title);
        sql.push(&format!(", title = {title}"));
    }
    if let Some(description) = new.description {
        let description = sql.arg(Some(description).filter(|text| !text.is_empty()));
        sql.push(&format!(", description = {description}"));
    }
    let (id, user) = (sql.arg(series.to_owned()), sql.arg(me.clone()));
    sql.push(&format!(r#" where id = {id} and "userId" = {user} returning id"#));
    if sql.one(&ctx.db, "postSeries.update").await?.is_none() {
        return Err(not_found());
    }
    forget_nav(&ctx, series).await;
    Ok(Json(Done { ok: true }))
}

/// Whether the series is there and the member's.
async fn owned(ctx: &Ctx) -> Result<(), Fail> {
    let sql = r#"select 1 from post_series where id = $1 and "userId" = $2"#;
    match ctx.db.one("postSeries.own", sql, &[&ctx.param("id"), &ctx.me()?.id]).await? {
        Some(_) => Ok(()),
        None => Err(not_found()),
    }
}

async fn remove(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    owned(&ctx).await?;
    let series = ctx.param("id");
    // The posts' own note of their series does not go with it.
    let sql = r#"select "postId" from post_series_item where "seriesId" = $1 limit 250"#;
    let members = ctx.db.all("postSeriesItem.members", sql, &[&series]).await?;
    let members: Vec<String> = members.iter().map(|row| row.try_get(0)).collect::<Result<_, _>>()?;
    let tx = ctx.db.begin().await?;
    let sql = r#"update rmheet set "seriesId" = null, "updatedAt" = $3 where id = any($1) and "seriesId" = $2
        returning id"#;
    tx.all("rmheet.leaveSeries", sql, &[&members, &series, &At::now()]).await?;
    tx.must("postSeries.delete", "delete from post_series where id = $1 returning id", &[&series]).await?;
    tx.commit().await?;
    forget_nav(&ctx, series).await;
    Ok(Json(Done { ok: true }))
}

#[derive(Serialize)]
struct Following {
    following: bool,
}

async fn set_follow(ctx: Ctx, follow: bool) -> Result<Json<Following>, Fail> {
    let (me, series) = (&ctx.me()?.id, ctx.param("id"));
    let sql = r#"select "userId" from post_series where id = $1"#;
    let Some(row) = ctx.db.one("postSeries.owner", sql, &[&series]).await? else { return Err(not_found()) };
    if row.try_get::<_, &str>(0)? == me {
        return Err(refused(400, "You already own this series"));
    }
    if follow {
        let sql = r#"insert into post_series_follow ("seriesId", "userId") values ($1, $2) on conflict do nothing
            returning "seriesId""#;
        if ctx.db.one("postSeriesFollow.create", sql, &[&series, me]).await?.is_some() {
            let sql = r#"update post_series set "followCount" = "followCount" + 1, "updatedAt" = $2 where id = $1
                returning id"#;
            ctx.db.one("postSeries.followed", sql, &[&series, &At::now()]).await?;
        }
    } else {
        let sql = r#"delete from post_series_follow where "seriesId" = $1 and "userId" = $2 returning "seriesId""#;
        if ctx.db.one("postSeriesFollow.delete", sql, &[&series, me]).await?.is_some() {
            let sql = r#"update post_series set "followCount" = "followCount" - 1, "updatedAt" = $2
                where id = $1 and "followCount" > 0 returning id"#;
            ctx.db.one("postSeries.unfollowed", sql, &[&series, &At::now()]).await?;
        }
    }
    forget_nav(&ctx, series).await;
    Ok(Json(Following { following: follow }))
}

async fn follow(ctx: Ctx, (): ()) -> Result<Json<Following>, Fail> {
    set_follow(ctx, true).await
}

async fn unfollow(ctx: Ctx, (): ()) -> Result<Json<Following>, Fail> {
    set_follow(ctx, false).await
}

async fn remove_post(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    owned(&ctx).await?;
    let (series, post) = (ctx.param("id"), ctx.param("postId"));
    let tx = ctx.db.begin().await?;
    let sql = r#"delete from post_series_item where "postId" = $1 and "seriesId" = $2 returning "postId""#;
    if tx.one("postSeriesItem.delete", sql, &[&post, &series]).await?.is_some() {
        let now = At::now();
        let sql = r#"update rmheet set "seriesId" = null, "updatedAt" = $3 where id = $1 and "seriesId" = $2
            returning id"#;
        tx.all("rmheet.leaveSeries", sql, &[&post, &series, &now]).await?;
        let sql = r#"update post_series set "postCount" = "postCount" - 1, "updatedAt" = $2
            where id = $1 and "postCount" > 0 returning id"#;
        tx.all("postSeries.lessOne", sql, &[&series, &now]).await?;
    }
    tx.commit().await?;
    forget_nav(&ctx, series).await;
    Ok(Json(Done { ok: true }))
}

struct Direction(bool);

impl Input for Direction {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Direction(object(given.body)?.must("direction", one_of(&["up", "down"]))? == "up"))
    }
}

async fn move_post(ctx: Ctx, Direction(up): Direction) -> Result<Json<Done>, Fail> {
    owned(&ctx).await?;
    let (series, post) = (ctx.param("id"), ctx.param("postId"));
    // Both places are read and changed under one lock, or two presses at once would give two posts one place.
    let tx = ctx.db.begin().await?;
    tx.one("postSeries.lock", "select 1 from post_series where id = $1 for update", &[&series]).await?;
    let sql = r#"select position from post_series_item where "postId" = $1 and "seriesId" = $2"#;
    let Some(row) = tx.one("postSeriesItem.place", sql, &[&post, &series]).await? else {
        return Err(refused(404, "Post is not in this series"));
    };
    let mine: i32 = row.try_get(0)?;
    let (than, order) = if up { ("<", "desc") } else { (">", "asc") };
    let sql = format!(
        r#"select "postId", position from post_series_item where "seriesId" = $1 and position {than} $2
        order by position {order} limit 1"#
    );
    // At the end already there is nothing to do.
    let Some(other) = tx.one("postSeriesItem.neighbour", &sql, &[&series, &mine]).await? else {
        return Ok(Json(Done { ok: true }));
    };
    let (neighbour, theirs): (String, i32) = (other.try_get(0)?, other.try_get(1)?);
    let sql = r#"update post_series_item set position = $2 where "postId" = $1 returning "postId""#;
    tx.must("postSeriesItem.move", sql, &[&post, &theirs]).await?;
    tx.must("postSeriesItem.move", sql, &[&neighbour.as_str(), &mine]).await?;
    tx.commit().await?;
    forget_nav(&ctx, series).await;
    Ok(Json(Done { ok: true }))
}

/// The posts of a series that are still there, in their order (`liveItemWhere`).
const LIVE: &str = r#"from post_series_item i join rmheet p on p.id = i."postId" where i."seriesId" = $1
    and p."deletedAt" is null and (p."expiresAt" is null or p."expiresAt" > $2)"#;

#[derive(Serialize)]
struct View {
    series: Series,
    items: Vec<Card>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Series {
    id: String,
    title: String,
    description: Option<String>,
    total: usize,
    follow_count: i32,
    following: bool,
    is_owner: bool,
    author: Arc<Person>,
    updated_at: At,
}

async fn is_following(ctx: &Ctx, series: &str) -> Result<bool, Fail> {
    let Some(me) = ctx.member() else { return Ok(false) };
    let sql = r#"select 1 from post_series_follow where "seriesId" = $1 and "userId" = $2"#;
    Ok(ctx.db.one("postSeriesFollow.one", sql, &[&series, &me.id]).await?.is_some())
}

async fn view(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let series = ctx.param("id");
    let sql = format!(r#"select {SUMMARY}, s."userId" from post_series s where s.id = $1"#);
    let Some(row) = ctx.db.one("postSeries.view", &sql, &[&series]).await? else {
        return Err(refused(404, "Not found"));
    };
    let (summary, author): (Summary, String) = (Summary::read(&row)?, row.try_get(6)?);
    let viewer = ctx.member().map(|member| member.id.as_str());
    let found = posts::rows(&ctx, "rmheet.ofSeries", viewer, async |sql| {
        let (id, now) = (sql.arg(series.to_owned()), sql.arg(At::now()));
        sql.push(&format!(
            r#" and exists (select 1 from post_series_item i where i."postId" = p.id and i."seriesId" = {id})
            and p."deletedAt" is null and (p."expiresAt" is null or p."expiresAt" > {now})
            order by (select i.position from post_series_item i where i."postId" = p.id), p.id limit {MOST_POSTS}"#
        ));
        Ok(())
    })
    .await?;
    let items = posts::cards(&ctx, &found, viewer).await?;
    let following = is_following(&ctx, series).await?;
    let authors = people::fresh(&ctx, std::slice::from_ref(&author)).await?;
    let author_shown = authors.get(&author).cloned().ok_or_else(|| Fail::broke("a series without its author"))?;
    own(&View {
        series: Series {
            id: summary.id,
            title: summary.title,
            description: summary.description,
            total: items.len(),
            follow_count: summary.follow_count,
            following,
            is_owner: viewer == Some(author.as_str()),
            author: author_shown,
            updated_at: summary.updated_at,
        },
        items,
    })
}

/// One post of a series, as both servers keep the list of them.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    post_id: String,
    position: i32,
    handle: Option<String>,
}

#[derive(Serialize)]
struct Nav {
    series: Of,
    position: usize,
    prev: Option<Any>,
    next: Option<Any>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Of {
    id: String,
    title: String,
    total: usize,
    following: bool,
    author_id: String,
}

fn link(item: Option<&Item>) -> Option<Any> {
    item.map(|item| {
        let handle = item.handle.clone().map_or(Any::Null, Any::String);
        Any::Object(vec![("id".to_owned(), Any::String(item.post_id.clone())), ("handle".to_owned(), handle)])
    })
}

async fn of_post(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let post = ctx.param("postId");
    let missing = || refused(404, "Not found");
    let sql = r#"select s.id, s.title, s."userId" from post_series_item i join post_series s on s.id = i."seriesId"
        where i."postId" = $1"#;
    let row = ctx.db.one("postSeriesItem.ofPost", sql, &[&post]).await?.ok_or_else(missing)?;
    let (id, title, author_id): (String, String, String) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
    let load = async || {
        let sql = format!(
            r#"select i."postId", i.position, (select u.handle from "user" u where u.id = p."userId") {LIVE}
            order by i.position, i."postId" limit {MOST_POSTS}"#
        );
        let rows = ctx.db.all("postSeriesItem.live", &sql, &[&id, &At::now()]).await?;
        rows.iter()
            .map(|row| Ok(Item { post_id: row.try_get(0)?, position: row.try_get(1)?, handle: row.try_get(2)? }))
            .collect::<Result<Vec<_>, Fail>>()
    };
    let items = ctx.cache.get(&format!("series:nav:{id}"), Keep::ms(30_000).here(), load).await?;
    let at = items.iter().position(|item| item.post_id == post).ok_or_else(missing)?;
    let following = is_following(&ctx, &id).await?;
    let nav = Nav {
        position: at + 1,
        prev: link(at.checked_sub(1).and_then(|at| items.get(at))),
        next: link(items.get(at + 1)),
        series: Of { id, title, total: items.len(), following, author_id },
    };
    Ok(Reply::json(&nav)?.header(header::CACHE_CONTROL, "private, max-age=30"))
}
