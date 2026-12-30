//! VerseCraft: a member's save and progress, and the gallery of story seeds (`lib/versecraft`).
//!
//! Node's still: what asks a model (chapter, outline, world) and publishing a seed, whose title the automatic
//! moderation then screens.

use std::sync::Arc;

use http::{Method, header};
use serde::Serialize;

use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json as Any};
use crate::limit::{Limit, READ, WRITE};
use crate::people;
use crate::reply::{Json, Reply};
use crate::valid::{self, No, object};
use crate::visible;

const PROGRESS: Limit = Limit::new("versecraft-progress", 20.0, 60_000);
const SAVES: Limit = Limit::new("versecraft-save", 20.0, 60_000);
const MOST_SAVE: usize = 500_000;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/versecraft/progress", progress).limit(PROGRESS),
        endpoint(Method::GET, "/api/versecraft/save", load),
        endpoint(Method::POST, "/api/versecraft/save", save).limit(SAVES),
        endpoint(Method::GET, "/api/versecraft/seeds", seeds).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::DELETE, "/api/versecraft/seeds/$id", remove).limit(WRITE),
        endpoint(Method::POST, "/api/versecraft/seeds/fork", fork).for_whom(Who::Anybody).limit(WRITE),
        endpoint(Method::POST, "/api/versecraft/seeds/rate", rate).limit(WRITE),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    completed_chapters: Any,
    unlocked_endings: Any,
    completed_routes: Any,
    total_poems_written: i32,
    total_playtime: i32,
}

async fn kept_progress(ctx: &Ctx) -> Result<Option<Progress>, Fail> {
    let sql = r#"select "completedChapters", "unlockedEndings", "completedRoutes", "totalPoemsWritten",
        "totalPlaytime" from versecraft_progress where "userId" = $1"#;
    let row = ctx.db.one("versecraftProgress.ofMember", sql, &[&ctx.me()?.id]).await?;
    row.map(|row| {
        Ok(Progress {
            completed_chapters: row.try_get(0)?,
            unlocked_endings: row.try_get(1)?,
            completed_routes: row.try_get(2)?,
            total_poems_written: row.try_get(3)?,
            total_playtime: row.try_get(4)?,
        })
    })
    .transpose()
}

#[derive(Serialize)]
struct ProgressOnly {
    progress: Option<Progress>,
}

async fn progress(ctx: Ctx, (): ()) -> Result<Json<ProgressOnly>, Fail> {
    Ok(Json(ProgressOnly { progress: kept_progress(&ctx).await? }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Loaded {
    save_data: Option<Any>,
    progress: Option<Progress>,
}

async fn load(ctx: Ctx, (): ()) -> Result<Json<Loaded>, Fail> {
    let save = async {
        let sql = r#"select "saveData" from versecraft_save where "userId" = $1"#;
        let row = ctx.db.one("versecraftSave.ofMember", sql, &[&ctx.me()?.id]).await?;
        Ok::<Option<Any>, Fail>(row.map(|row| row.try_get(0)).transpose()?)
    };
    let (save_data, progress) = tokio::try_join!(save, kept_progress(&ctx))?;
    Ok(Json(Loaded { save_data, progress }))
}

/// What of the progress was sent. The numbers are as they came: the database is what refuses a fraction.
struct Sent {
    completed_chapters: Option<Any>,
    unlocked_endings: Option<Any>,
    completed_routes: Option<Any>,
    total_poems_written: Option<f64>,
    total_playtime: Option<f64>,
}

struct Save {
    data: Any,
    progress: Option<Sent>,
}

fn sent(value: &Any) -> Result<Sent, No> {
    let fields = object(value)?;
    let texts = |value: &Any| {
        valid::array(0..=usize::MAX, |item| item.as_str().ok_or(No))(value)?;
        Ok(value.clone())
    };
    let number = |value: &Any| value.as_f64().ok_or(No);
    Ok(Sent {
        completed_chapters: fields.maybe("completedChapters", texts)?,
        unlocked_endings: fields.maybe("unlockedEndings", texts)?,
        completed_routes: fields.maybe("completedRoutes", texts)?,
        total_poems_written: fields.maybe("totalPoemsWritten", number)?,
        total_playtime: fields.maybe("totalPlaytime", number)?,
    })
}

impl Input for Save {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let said = |error| Invalid::Saying(Box::new(Reply::error(400, error)));
        let fields = object(given.body).map_err(|_| said("Invalid JSON body"))?;
        let data = fields.get("saveData").filter(|data| data.as_object().is_some() || data.as_array().is_some());
        let data = data.ok_or_else(|| said("Missing or invalid saveData"))?.clone();
        let progress = fields.maybe("progress", sent).map_err(|_| said("Invalid JSON body"))?;
        Ok(Save { data, progress })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    success: bool,
    updated_at: At,
}

async fn save(ctx: Ctx, Save { data, progress }: Save) -> Result<Json<Saved>, Fail> {
    let text = js::stringify(&data)?;
    if js::len(&String::from_utf8_lossy(&text)) > MOST_SAVE {
        return Err(Reply::error(413, "Payload too large").into());
    }
    let me = &ctx.me()?.id;
    let sql = r#"insert into versecraft_save (id, "userId", "saveData", "updatedAt") values ($1, $2, $3, $4)
        on conflict ("userId") do update set "saveData" = excluded."saveData", "updatedAt" = excluded."updatedAt"
        returning "updatedAt""#;
    let row = ctx.db.one("versecraftSave.upsert", sql, &[&id::cuid(), me, &data, &At::now()]).await?;
    let updated_at = row.ok_or_else(|| Fail::broke("nothing was saved"))?.try_get(0)?;
    if let Some(progress) = progress {
        keep(&ctx, me, progress).await?;
    }
    Ok(Json(Saved { success: true, updated_at }))
}

/// After the save and apart from it, as in Node: what fails here leaves the save kept.
async fn keep(ctx: &Ctx, me: &str, sent: Sent) -> Result<(), Fail> {
    let whole = |value: Option<f64>| {
        value
            .map(|value| {
                let fits = value.fract() == 0.0 && value >= f64::from(i32::MIN) && value <= f64::from(i32::MAX);
                if fits { Ok(value as i32) } else { Err(Fail::broke("a count that is no integer")) }
            })
            .transpose()
    };
    let (poems, playtime) = (whole(sent.total_poems_written)?, whole(sent.total_playtime)?);
    let lists = [&sent.completed_chapters, &sent.unlocked_endings, &sent.completed_routes];
    let nothing = lists.iter().all(|list| list.is_none()) && poems.is_none() && playtime.is_none();
    let then = if nothing {
        "do nothing"
    } else {
        r#"do update set "completedChapters" = coalesce($3, p."completedChapters"),
            "unlockedEndings" = coalesce($4, p."unlockedEndings"),
            "completedRoutes" = coalesce($5, p."completedRoutes"),
            "totalPoemsWritten" = coalesce($6, p."totalPoemsWritten"),
            "totalPlaytime" = coalesce($7, p."totalPlaytime"), "updatedAt" = $8"#
    };
    let sql = format!(
        r#"insert into versecraft_progress as p (id, "userId", "completedChapters", "unlockedEndings",
            "completedRoutes", "totalPoemsWritten", "totalPlaytime", "updatedAt")
        values ($1, $2, coalesce($3, '[]'::jsonb), coalesce($4, '[]'::jsonb), coalesce($5, '[]'::jsonb),
            coalesce($6, 0), coalesce($7, 0), $8)
        on conflict ("userId") {then}"#
    );
    let [chapters, endings, routes] = lists;
    let args: &[&dyn Arg] = &[&id::cuid(), &me, chapters, endings, routes, &poems, &playtime, &At::now()];
    ctx.db.all("versecraftProgress.upsert", &sql, args).await?;
    Ok(())
}

struct Sort {
    newest: bool,
}

impl Input for Sort {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Sort { newest: given.query.one_of("sort", &["top", "new"])? == Some("new") })
    }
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

#[derive(Serialize)]
struct Listings {
    listings: Vec<Listing>,
}

/// An average of stars, to a tenth.
fn average(sum: i32, count: i32) -> f64 {
    (f64::from(sum) / f64::from(count) * 10.0 + 0.5).floor() / 10.0
}

async fn seeds(ctx: Ctx, sort: Sort) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let hidden = visible::hidden(&ctx, viewer).await;
    let order = if sort.newest { r#"l."createdAt" desc"# } else { r#"l."ratingSum" desc, l."createdAt" desc"# };
    let sql = format!(
        r#"select l.id, l.seed, l.title, l."authorId", l."ratingSum", l."ratingCount", l.forks, r.stars
        from versecraft_seed_listing l join "user" u on u.id = l."authorId"
        left join versecraft_seed_rating r on r."listingId" = l.id and r."userId" = $1
        where l."moderatedAt" is null and l."authorId" <> all($2) and (u."bannedUntil" is null or u."bannedUntil" <= $3)
        order by {order}, l.id asc limit 40"#
    );
    let rows = ctx.db.all("versecraftSeedListing.gallery", &sql, &[&viewer, &hidden, &At::now()]).await?;
    let authors = rows.iter().map(|row| Ok(row.try_get(3)?)).collect::<Result<Vec<String>, Fail>>()?;
    let people = people::fresh(&ctx, &authors).await?;
    let listing = |(row, author): (&tokio_postgres::Row, &String)| {
        let (sum, count): (i32, i32) = (row.try_get(4)?, row.try_get(5)?);
        Ok(Listing {
            id: row.try_get(0)?,
            seed: row.try_get(1)?,
            title: row.try_get(2)?,
            author: people.get(author).map(Arc::as_ref).and_then(|person| person.name.clone()),
            average: if count != 0 { average(sum, count) } else { 0.0 },
            rating_count: count,
            forks: row.try_get(6)?,
            my_stars: row.try_get::<_, Option<i32>>(7)?.unwrap_or(0),
            mine: viewer == Some(author.as_str()),
        })
    };
    let listings = rows.iter().zip(&authors).map(listing).collect::<Result<_, Fail>>()?;
    Ok(Reply::json(&Listings { listings })?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

const NOT_THERE: &str = "That doesn't exist (or was removed)";

async fn remove(ctx: Ctx, (): ()) -> Result<Json<Success>, Fail> {
    let (listing, me) = (ctx.param("id"), &ctx.me()?.id);
    let missing = || Fail::from(Reply::code(404, "NOT_FOUND", NOT_THERE));
    let tx = ctx.db.begin().await?;
    let lock = format!("versecraft-seed:{listing}");
    tx.all("advisoryLock", "select pg_advisory_xact_lock(hashtext($1))", &[&lock]).await?;
    let sql = r#"select "authorId", "moderatedAt" from versecraft_seed_listing where id = $1"#;
    let row = tx.one("versecraftSeedListing.owner", sql, &[&listing]).await?.ok_or_else(missing)?;
    if row.try_get::<_, &str>(0)? != me {
        return Err(missing());
    }
    if row.try_get::<_, Option<At>>(1)?.is_some() {
        let text = "A moderator removed this, so it cannot be changed or deleted";
        return Err(Reply::code(409, "GAME_CONTENT_REMOVED_BY_MODERATOR", text).into());
    }
    let sql = r#"delete from versecraft_seed_rating where "listingId" = $1"#;
    tx.all("versecraftSeedRating.ofListing", sql, &[&listing]).await?;
    let sql = r#"delete from versecraft_seed_listing where id = $1 and "authorId" = $2 and "moderatedAt" is null
        returning id"#;
    let gone = tx.one("versecraftSeedListing.delete", sql, &[&listing, me]).await?.is_some();
    tx.commit().await?;
    if gone { Ok(Json(Success { success: true })) } else { Err(missing()) }
}

/// `z.string().min(1).max(40)`.
fn listing_id(body: &Any) -> Result<String, No> {
    Ok(object(body)?.must("listingId", valid::text(1..=40))?.to_owned())
}

struct Fork(String);

impl Input for Fork {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Fork(listing_id(given.body)?))
    }
}

#[derive(Serialize)]
struct Seed {
    seed: String,
}

fn not_found() -> Fail {
    Reply::error(404, "not-found").into()
}

async fn fork(ctx: Ctx, Fork(listing): Fork) -> Result<Json<Seed>, Fail> {
    let sql = r#"update versecraft_seed_listing set forks = forks + 1 where id = $1 and "moderatedAt" is null
        returning seed"#;
    // Node takes every failure of this for a story that is not there.
    let row = ctx.db.one("versecraftSeedListing.fork", sql, &[&listing]).await.ok().flatten();
    let seed = row.ok_or_else(not_found)?.try_get(0)?;
    Ok(Json(Seed { seed }))
}

struct Stars {
    listing: String,
    stars: i32,
}

impl Input for Stars {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let stars = object(given.body)?.must("stars", valid::integer(1..=5))? as i32;
        Ok(Stars { listing: listing_id(given.body)?, stars })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Rated {
    average: f64,
    rating_count: i32,
}

async fn rate(ctx: Ctx, Stars { listing, stars }: Stars) -> Result<Json<Rated>, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select "authorId", "moderatedAt" from versecraft_seed_listing where id = $1"#;
    let row = ctx.db.one("versecraftSeedListing.owner", sql, &[&listing]).await?.ok_or_else(not_found)?;
    if row.try_get::<_, Option<At>>(1)?.is_some() {
        return Err(not_found());
    }
    let author: String = row.try_get(0)?;
    if author == *me {
        return Err(Reply::error(403, "own-seed").into());
    }
    if visible::blocked(&ctx, Some(me)).await?.contains(&author) {
        return Err(not_found());
    }
    let tx = ctx.db.begin().await?;
    let sql = r#"select stars from versecraft_seed_rating where "listingId" = $1 and "userId" = $2"#;
    let before = tx.one("versecraftSeedRating.mine", sql, &[&listing, me]).await?;
    let before: Option<i32> = before.map(|row| row.try_get(0)).transpose()?;
    let sql = r#"insert into versecraft_seed_rating ("listingId", "userId", stars, "createdAt") values ($1, $2, $3, $4)
        on conflict ("listingId", "userId") do update set stars = excluded.stars"#;
    tx.all("versecraftSeedRating.upsert", sql, &[&listing, me, &stars, &At::now()]).await?;
    let (more, one) = (stars - before.unwrap_or(0), i32::from(before.is_none()));
    let sql = r#"update versecraft_seed_listing set "ratingSum" = "ratingSum" + $2, "ratingCount" = "ratingCount" + $3
        where id = $1 returning "ratingSum", "ratingCount""#;
    let row = tx.one("versecraftSeedListing.rate", sql, &[&listing, &more, &one]).await?;
    let row = row.ok_or_else(|| Fail::broke("the story went away"))?;
    let (sum, count): (i32, i32) = (row.try_get(0)?, row.try_get(1)?);
    tx.commit().await?;
    Ok(Json(Rated { average: average(sum, count), rating_count: count }))
}
