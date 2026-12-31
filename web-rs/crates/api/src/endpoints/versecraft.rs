//! Versecraft's saves and its gallery of stories to continue (`lib/versecraft/api/*.server.ts`). Publishing a story
//! asks a model to screen it, which stays Node's.

use std::sync::Arc;

use http::{Method, header};
use serde::Serialize;

use crate::db::{Sql, Upsert};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At};
use crate::limit::{Limit, READ, WRITE};
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::valid::{No, integer, object, text};
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/versecraft/progress", progress).limit(Limit::new(
            "versecraft-progress",
            20.0,
            60_000,
        )),
        endpoint(Method::GET, "/api/versecraft/save", load),
        endpoint(Method::POST, "/api/versecraft/save", save).limit(Limit::new("versecraft-save", 20.0, 60_000)),
        endpoint(Method::GET, "/api/versecraft/seeds", seeds).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::DELETE, "/api/versecraft/seeds/$id", remove_seed).limit(WRITE),
        endpoint(Method::POST, "/api/versecraft/seeds/fork", fork).for_whom(Who::Anybody).limit(WRITE),
        endpoint(Method::POST, "/api/versecraft/seeds/rate", rate).limit(WRITE),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    completed_chapters: js::Json,
    unlocked_endings: js::Json,
    completed_routes: js::Json,
    total_poems_written: i32,
    total_playtime: i32,
}

async fn progress_of(ctx: &Ctx) -> Result<Option<Progress>, Fail> {
    let sql = r#"select "completedChapters", "unlockedEndings", "completedRoutes", "totalPoemsWritten",
        "totalPlaytime" from versecraft_progress where "userId" = $1"#;
    let Some(row) = ctx.db.one("versecraftProgress.own", sql, &[&ctx.me()?.id]).await? else { return Ok(None) };
    Ok(Some(Progress {
        completed_chapters: row.try_get(0)?,
        unlocked_endings: row.try_get(1)?,
        completed_routes: row.try_get(2)?,
        total_poems_written: row.try_get(3)?,
        total_playtime: row.try_get(4)?,
    }))
}

#[derive(Serialize)]
struct Own {
    progress: Option<Progress>,
}

async fn progress(ctx: Ctx, (): ()) -> Result<Json<Own>, Fail> {
    Ok(Json(Own { progress: progress_of(&ctx).await? }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Save {
    save_data: js::Json,
    progress: Option<Progress>,
}

async fn load(ctx: Ctx, (): ()) -> Result<Json<Save>, Fail> {
    let sql = r#"select "saveData" from versecraft_save where "userId" = $1"#;
    let row = ctx.db.one("versecraftSave.own", sql, &[&ctx.me()?.id]).await?;
    let save_data = row.map_or(Ok(js::Json::Null), |row| row.try_get(0))?;
    Ok(Json(Save { save_data, progress: progress_of(&ctx).await? }))
}

struct New {
    save: js::Json,
    /// The lists that were said, by their columns.
    lists: Vec<(&'static str, js::Json)>,
    numbers: Vec<(&'static str, f64)>,
    has_progress: bool,
}

/// What Node says when the body is wrong.
fn bad(error: &str) -> Invalid {
    Invalid::Saying(Box::new(Reply::error(400, error)))
}

impl Input for New {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let not_json = || bad("Invalid JSON body");
        let fields = object(given.body).map_err(|No| not_json())?;
        // `saveData` comes first in the schema, so its issue names the refusal.
        let save = fields.get("saveData").filter(|save| save.as_object().is_some() || save.as_array().is_some());
        let save = save.ok_or_else(|| bad("Missing or invalid saveData"))?.clone();
        let mut new = New { save, lists: Vec::new(), numbers: Vec::new(), has_progress: false };
        if let Some(progress) = fields.get("progress") {
            let progress = object(progress).map_err(|No| not_json())?;
            new.has_progress = true;
            for name in ["completedChapters", "unlockedEndings", "completedRoutes"] {
                if let Some(list) = progress.get(name) {
                    list.as_array()
                        .filter(|items| items.iter().all(|item| item.as_str().is_some()))
                        .ok_or_else(not_json)?;
                    new.lists.push((name, list.clone()));
                }
            }
            for name in ["totalPoemsWritten", "totalPlaytime"] {
                if let Some(number) = progress.get(name) {
                    new.numbers.push((name, number.as_f64().ok_or_else(not_json)?));
                }
            }
        }
        Ok(new)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    success: bool,
    updated_at: At,
}

async fn save(ctx: Ctx, new: New) -> Result<Reply, Fail> {
    let written = js::stringify(&new.save)?;
    if js::len(&String::from_utf8_lossy(&written)) > 500_000 {
        return Ok(Reply::error(413, "Payload too large"));
    }
    let me = &ctx.me()?.id;
    let mut row = Upsert::new();
    row.new_only("id", cuid()).new_only("userId", me.clone()).set("saveData", new.save).set("updatedAt", At::now());
    let returning = r#""updatedAt""#;
    let row = row.run(&ctx.db, "versecraftSave.save", "versecraft_save", r#""userId""#, returning).await?;
    let updated_at = row.try_get(0)?;
    if new.has_progress {
        let mut row = Upsert::new();
        row.new_only("id", cuid()).new_only("userId", me.clone()).set("updatedAt", At::now());
        for (column, list) in new.lists {
            row.set(column, list);
        }
        for (column, number) in new.numbers {
            // A column of whole numbers refuses any other, in Node with a 500 too.
            if number.fract() != 0.0 || number.abs() > f64::from(i32::MAX) {
                return Err(Fail::broke("not a whole number"));
            }
            row.set(column, number as i32);
        }
        row.run(&ctx.db, "versecraftProgress.save", "versecraft_progress", r#""userId""#, r#""userId""#).await?;
    }
    Reply::json(&Saved { success: true, updated_at })
}

struct Order(bool);

impl Input for Order {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Order(given.query.one_of("sort", &["top", "new"])? == Some("new")))
    }
}

#[derive(Serialize)]
struct Gallery {
    listings: Vec<Listing>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listing {
    id: String,
    seed: String,
    title: String,
    author: Option<String>,
    average: f64,
    rating_count: i32,
    forks: i32,
    my_stars: i32,
    mine: bool,
}

/// To one place, as `Math.round(x * 10) / 10` rounds.
fn average(sum: i32, count: i32) -> f64 {
    match count {
        0 => 0.0,
        count => (f64::from(sum) / f64::from(count) * 10.0 + 0.5).floor() / 10.0,
    }
}

async fn seeds(ctx: Ctx, Order(newest): Order) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|member| member.id.as_str());
    let hidden = visible::hidden(&ctx, viewer).await;
    let mut sql = Sql::new(r#"select l.id, l.seed, l.title, l."authorId", l."ratingSum", l."ratingCount", l.forks, "#);
    match viewer {
        Some(viewer) => {
            let viewer = sql.arg(viewer.to_owned());
            sql.push(&format!(
                r#"(select r.stars from versecraft_seed_rating r where r."listingId" = l.id and r."userId" = {viewer})"#
            ));
        }
        None => drop(sql.push("null::int")),
    }
    let now = sql.arg(At::now());
    sql.push(&format!(
        r#" from versecraft_seed_listing l join "user" u on u.id = l."authorId"
        where l."moderatedAt" is null and (u."bannedUntil" is null or u."bannedUntil" <= {now})"#
    ));
    if !hidden.is_empty() {
        let hidden = sql.arg(hidden);
        sql.push(&format!(r#" and not l."authorId" = any({hidden})"#));
    }
    let order = if newest { r#"l."createdAt" desc"# } else { r#"l."ratingSum" desc, l."createdAt" desc"# };
    sql.push(&format!(" order by {order}, l.id limit 40"));
    let rows = sql.all(&ctx.db, "versecraftSeedListing.gallery").await?;
    let authors: Vec<String> = rows.iter().map(|row| row.try_get(3)).collect::<Result<_, _>>()?;
    let people: std::collections::HashMap<String, Arc<Person>> = people::fresh(&ctx, &authors).await?;
    let listing = |(row, author): (&tokio_postgres::Row, &String)| {
        let count: i32 = row.try_get(5)?;
        Ok::<_, Fail>(Listing {
            id: row.try_get(0)?,
            seed: row.try_get(1)?,
            title: row.try_get(2)?,
            author: people.get(author).and_then(|person| person.name.clone()),
            average: average(row.try_get(4)?, count),
            rating_count: count,
            forks: row.try_get(6)?,
            my_stars: row.try_get::<_, Option<i32>>(7)?.unwrap_or(0),
            mine: viewer == Some(author.as_str()),
        })
    };
    let listings = rows.iter().zip(&authors).map(listing).collect::<Result<_, _>>()?;
    Ok(Reply::json(&Gallery { listings })?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize)]
struct Removed {
    success: bool,
}

async fn remove_seed(ctx: Ctx, (): ()) -> Result<Json<Removed>, Fail> {
    let (me, id) = (&ctx.me()?.id, ctx.param("id"));
    let missing = || Fail::from(Reply::code(404, "NOT_FOUND", "That doesn't exist (or was removed)"));
    let tx = ctx.db.begin().await?;
    let lock = "select pg_advisory_xact_lock(hashtext($1))::text";
    tx.all("versecraftSeedListing.lock", lock, &[&format!("versecraft-seed:{id}")]).await?;
    let sql = r#"select "authorId", "moderatedAt" from versecraft_seed_listing where id = $1"#;
    let row = tx.one("versecraftSeedListing.owner", sql, &[&id]).await?;
    let row = row.filter(|row| row.try_get::<_, &str>(0).is_ok_and(|author| author == me)).ok_or_else(missing)?;
    if row.try_get::<_, Option<At>>(1)?.is_some() {
        let text = "A moderator removed this, so it cannot be changed or deleted";
        return Err(Reply::code(409, "GAME_CONTENT_REMOVED_BY_MODERATOR", text).into());
    }
    let sql = r#"delete from versecraft_seed_rating where "listingId" = $1 returning "listingId""#;
    tx.all("versecraftSeedRating.ofListing", sql, &[&id]).await?;
    let sql = r#"delete from versecraft_seed_listing where id = $1 and "authorId" = $2 and "moderatedAt" is null
        returning id"#;
    let done = tx.one("versecraftSeedListing.delete", sql, &[&id, me]).await?;
    tx.commit().await?;
    done.ok_or_else(missing)?;
    Ok(Json(Removed { success: true }))
}

/// `z.string().min(1).max(40)`.
struct ListingId(String);

impl Input for ListingId {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(ListingId(object(given.body)?.must("listingId", text(1..=40))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Forked {
    seed: String,
}

async fn fork(ctx: Ctx, ListingId(id): ListingId) -> Result<Json<Forked>, Fail> {
    let sql = r#"update versecraft_seed_listing set forks = forks + 1 where id = $1 and "moderatedAt" is null
        returning seed"#;
    let row = ctx.db.one("versecraftSeedListing.fork", sql, &[&id]).await?;
    let row = row.ok_or_else(|| Fail::from(Reply::error(404, "not-found")))?;
    Ok(Json(Forked { seed: row.try_get(0)? }))
}

struct Stars(String, i32);

impl Input for Stars {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let listing = fields.must("listingId", text(1..=40))?.to_owned();
        Ok(Stars(listing, fields.must("stars", integer(1..=5))? as i32))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Rated {
    average: f64,
    rating_count: i32,
}

async fn rate(ctx: Ctx, Stars(listing, stars): Stars) -> Result<Json<Rated>, Fail> {
    let me = &ctx.me()?.id;
    let missing = || Fail::from(Reply::error(404, "not-found"));
    let sql = r#"select "authorId", "moderatedAt" from versecraft_seed_listing where id = $1"#;
    let row = ctx.db.one("versecraftSeedListing.rateable", sql, &[&listing]).await?.ok_or_else(missing)?;
    if row.try_get::<_, Option<At>>(1)?.is_some() {
        return Err(missing());
    }
    let author: &str = row.try_get(0)?;
    if author == me {
        return Err(Reply::error(403, "own-seed").into());
    }
    // Blocked either way, a member cannot move the other's average.
    if visible::blocked(&ctx, Some(me)).await?.iter().any(|blocked| blocked == author) {
        return Err(missing());
    }
    let tx = ctx.db.begin().await?;
    let sql = r#"select stars from versecraft_seed_rating where "listingId" = $1 and "userId" = $2"#;
    let before: Option<i32> = match tx.one("versecraftSeedRating.mine", sql, &[&listing, me]).await? {
        Some(row) => Some(row.try_get(0)?),
        None => None,
    };
    let sql = r#"insert into versecraft_seed_rating ("listingId", "userId", stars) values ($1, $2, $3)
        on conflict ("listingId", "userId") do update set stars = $3 returning stars"#;
    tx.must("versecraftSeedRating.save", sql, &[&listing, me, &stars]).await?;
    let sql = r#"update versecraft_seed_listing set "ratingSum" = "ratingSum" + $2,
        "ratingCount" = "ratingCount" + $3 where id = $1 returning "ratingSum", "ratingCount""#;
    let added = (stars - before.unwrap_or(0), i32::from(before.is_none()));
    let row = tx.one("versecraftSeedListing.rated", sql, &[&listing, &added.0, &added.1]).await?;
    let row = row.ok_or_else(missing)?;
    tx.commit().await?;
    let count: i32 = row.try_get(1)?;
    Ok(Json(Rated { average: average(row.try_get(0)?, count), rating_count: count }))
}
