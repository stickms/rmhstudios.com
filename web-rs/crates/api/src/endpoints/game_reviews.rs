//! What members think of a game and how to play it (`lib/games/meta.server.ts`): reviews and guides.

use std::collections::HashMap;

use http::Method;
use serde::{Deserialize, Serialize};

use crate::cache::Keep;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::At;
use crate::limit::Limit;
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::restrictions;
use crate::valid::{integer, object, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/games/$id/reviews", reviews).for_whom(Who::Anybody),
        endpoint(Method::PUT, "/api/games/$id/review", set_review).limit(Limit::new("game-review", 10.0, 60_000)),
        endpoint(Method::DELETE, "/api/games/$id/review", delete_review),
        endpoint(Method::GET, "/api/games/$id/guides", guides).for_whom(Who::Anybody),
    ]
}

fn agg_key(game: &str) -> String {
    format!("game-rating:{game}")
}

#[derive(Serialize, Deserialize)]
struct Rating {
    average: f64,
    count: i64,
    positive: i64,
}

#[derive(Serialize)]
struct Author {
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Award {
    award_id: String,
    count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Review {
    id: String,
    user_id: String,
    stars: i32,
    body: Option<String>,
    created_at: At,
    updated_at: At,
    helpful_count: i64,
    author: Author,
    my_vote: Option<bool>,
    is_mine: bool,
    removed: bool,
    playtime_seconds: Option<i32>,
    awards: Vec<Award>,
}

#[derive(Serialize)]
struct Reviews {
    reviews: Vec<Review>,
    agg: std::sync::Arc<Rating>,
}

async fn listed(ctx: &Ctx, game: &str, recent: bool) -> Result<Vec<Review>, Fail> {
    let viewer = ctx.member().map(|me| me.id.clone());
    // A removed review is only its author's to see.
    let sql = format!(
        r#"select r.id, r."userId", r.stars, r.body::text, r."createdAt", r."updatedAt", r."moderatedAt",
            (select count(*) from game_review_vote v where v."reviewId" = r.id and v.helpful),
            (select v.helpful from game_review_vote v where v."reviewId" = r.id and v."userId" = $2),
            {}
            from game_review r join "user" u on u.id = r."userId" left join user_profile up on up."userId" = u.id
            where r."gameId" = $1 and (r."moderatedAt" is null or r."userId" = $2)
            order by r."createdAt" desc, r.id limit 100"#,
        people::COLUMNS
    );
    let rows = ctx.db.all("gameReview.list", &sql, &[&game, &viewer]).await?;
    let ids = rows.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;
    let authors = rows.iter().map(|row| row.try_get(1)).collect::<Result<Vec<String>, _>>()?;

    let plays = async {
        if viewer.is_none() || authors.is_empty() {
            return Ok(HashMap::new());
        }
        // Time on record is shown only where the author's setting lets this viewer see it.
        let sql = r#"select p."userId", p."totalSeconds" from game_playtime p join "user" u on u.id = p."userId"
            where p."gameId" = $1 and p."userId" = any($2) and (p."userId" = $3 or u."playtimePrivacy"::text = 'public'
                or (u."playtimePrivacy"::text = 'followers' and exists (select 1 from follow f
                    where f."followerId" = $3 and f."followingId" = p."userId")))"#;
        let rows = ctx.db.all("gamePlaytime.ofAuthors", sql, &[&game, &authors, &viewer]).await?;
        rows.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).collect::<Result<HashMap<String, i32>, Fail>>()
    };
    let awards = async {
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        let sql = r#"select "entityId", "awardId"::text, count(*) from content_award
            where "entityType" = 'review' and "entityId" = any($1) and not hidden
            group by "entityId", "awardId" order by "entityId", count(*) desc, "awardId""#;
        let mut all: HashMap<String, Vec<Award>> = HashMap::new();
        for row in ctx.db.all("contentAward.ofReviews", sql, &[&ids]).await? {
            all.entry(row.try_get(0)?).or_default().push(Award { award_id: row.try_get(1)?, count: row.try_get(2)? });
        }
        Ok::<_, Fail>(all)
    };
    let (plays, mut awards) = tokio::try_join!(plays, awards)?;

    let mut reviews = Vec::with_capacity(rows.len());
    for row in &rows {
        let (id, user_id): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        let person = Person::read(ctx, row, 9)?;
        reviews.push(Review {
            stars: row.try_get(2)?,
            body: row.try_get(3)?,
            created_at: row.try_get(4)?,
            updated_at: row.try_get(5)?,
            removed: row.try_get::<_, Option<At>>(6)?.is_some(),
            helpful_count: row.try_get(7)?,
            my_vote: row.try_get(8)?,
            is_mine: viewer.as_deref() == Some(&user_id),
            playtime_seconds: plays.get(&user_id).copied(),
            awards: awards.remove(&id).unwrap_or_default(),
            author: Author { name: person.name, handle: person.handle, image: person.image },
            id,
            user_id,
        });
    }
    if !recent {
        reviews.sort_by_key(|review| std::cmp::Reverse(review.helpful_count));
    }
    Ok(reviews)
}

async fn reviews(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let game = ctx.param("id").to_owned();
    if !ctx.build.games.contains_key(&game) {
        return Ok(Reply::error(404, "Not found"));
    }
    let recent = query.first("sort") == Some("recent");
    let load = async || {
        // A review a moderator removed counts for nothing.
        let sql = r#"select avg(stars)::float8, count(*), count(*) filter (where stars >= 4)
            from game_review where "gameId" = $1 and "moderatedAt" is null"#;
        let row = ctx.db.one("gameReview.agg", sql, &[&game]).await?;
        let row = row.ok_or_else(|| Fail::broke("nothing was counted"))?;
        let average: Option<f64> = row.try_get(0)?;
        let average = average.map_or(0.0, |average| (average * 10.0 + 0.5).floor() / 10.0);
        Ok(Rating { average, count: row.try_get(1)?, positive: row.try_get(2)? })
    };
    let key = agg_key(&game);
    let (reviews, agg) =
        tokio::try_join!(listed(&ctx, &game, recent), ctx.cache.get(&key, Keep::ms(60_000).here(), load))?;
    Reply::json(&Reviews { reviews, agg })
}

struct NewReview {
    stars: i32,
    body: Option<String>,
}

impl Input for NewReview {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let stars = fields.must("stars", integer(1..=5))?;
        let body = fields.nullable("body", trimmed(0..=2000))?.flatten().map(str::to_owned);
        Ok(NewReview { stars: i32::try_from(stars).map_err(|_| Invalid::Body)?, body })
    }
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

#[derive(Serialize)]
struct Coded<'a> {
    error: &'a str,
    code: &'a str,
}

fn removed() -> Result<Reply, Fail> {
    let body = Coded {
        error: "A moderator removed this, so it cannot be changed or deleted",
        code: "GAME_CONTENT_REMOVED_BY_MODERATOR",
    };
    Ok(Reply::json(&body)?.status(http::StatusCode::CONFLICT))
}

/// Whether a moderator has removed the member's review of the game. It stays: nothing they do lifts it.
async fn is_removed(ctx: &Ctx, member: &str, game: &str) -> Result<bool, Fail> {
    let sql = r#"select 1 from game_review where "userId" = $1 and "gameId" = $2 and "moderatedAt" is not null"#;
    Ok(ctx.db.one("gameReview.removed", sql, &[&member, &game]).await?.is_some())
}

async fn set_review(ctx: Ctx, new: NewReview) -> Result<Reply, Fail> {
    let (me, game) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    if let Some(refused) = restrictions::refusal(&ctx, &me, "comment").await? {
        return Ok(refused);
    }
    if !ctx.build.games.contains_key(&game) {
        return Ok(Reply::error(400, "UNKNOWN_GAME"));
    }
    if is_removed(&ctx, &me, &game).await? {
        return removed();
    }
    // The stamp is never written here, and a row that carries it is not written at all.
    let sql = r#"insert into game_review (id, "userId", "gameId", stars, body, "updatedAt")
        values ($1, $2, $3, $4, $5, $6)
        on conflict ("userId", "gameId") do update set stars = $4, body = $5, "updatedAt" = $6
            where game_review."moderatedAt" is null"#;
    let (id, now) = (cuid(), At::now());
    ctx.db.all("gameReview.put", sql, &[&id, &me, &game, &new.stars, &new.body, &now]).await?;
    ctx.cache.drop_key(&agg_key(&game)).await;
    Reply::json(&Done { ok: true })
}

async fn delete_review(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (me, game) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let sql = r#"delete from game_review where "userId" = $1 and "gameId" = $2 and "moderatedAt" is null returning id"#;
    if ctx.db.all("gameReview.delete", sql, &[&me, &game]).await?.is_empty() && is_removed(&ctx, &me, &game).await? {
        return removed();
    }
    ctx.cache.drop_key(&agg_key(&game)).await;
    Reply::json(&Done { ok: true })
}

#[derive(Serialize)]
struct Writer {
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Guide {
    id: String,
    title: String,
    published: bool,
    updated_at: At,
    author: Writer,
    is_mine: bool,
    removed: bool,
}

#[derive(Serialize)]
struct Guides {
    guides: Vec<Guide>,
}

async fn guides(ctx: Ctx, (): ()) -> Result<Json<Guides>, Fail> {
    let game = ctx.param("id").to_owned();
    if !ctx.build.games.contains_key(&game) {
        return Err(Reply::error(404, "Not found").into());
    }
    let viewer = ctx.member().map(|me| me.id.clone());
    // Published ones that no moderator removed, and the viewer's own.
    let sql = r#"select g.id, g.title::text, g.published, g."updatedAt", coalesce(up."displayName", u.name), u.handle,
            coalesce(g."authorId" = $2, false), g."moderatedAt" is not null
        from game_guide g join "user" u on u.id = g."authorId" left join user_profile up on up."userId" = u.id
        where g."gameId" = $1 and ((g.published and g."moderatedAt" is null) or g."authorId" = $2)
        order by g."updatedAt" desc, g.id limit 100"#;
    let rows = ctx.db.all("gameGuide.list", sql, &[&game, &viewer]).await?;
    let guides = rows.iter().map(|row| {
        Ok(Guide {
            id: row.try_get(0)?,
            title: row.try_get(1)?,
            published: row.try_get(2)?,
            updated_at: row.try_get(3)?,
            author: Writer { name: row.try_get(4)?, handle: row.try_get(5)? },
            is_mine: row.try_get(6)?,
            removed: row.try_get(7)?,
        })
    });
    Ok(Json(Guides { guides: guides.collect::<Result<_, Fail>>()? }))
}
