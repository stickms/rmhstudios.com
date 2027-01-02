//! What goes with a game beside playing it: following it and its patch notes, reviews and guides, what the people a
//! member follows do, the member's collections and profile showcase, and tidying the hub (`lib/arcade/`,
//! `lib/games/`).

use std::collections::{HashMap, HashSet};

use http::{Method, header};
use serde::{Deserialize, Serialize};
use tokio_postgres::Row;

use crate::cache::Keep;
use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, LIVE_LIST, Query, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, DAY};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::{Json, Reply};
use crate::valid;
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    let follow = "/api/games/$gameId/follow";
    vec![
        endpoint(Method::GET, follow, follow_state).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::PUT, follow, follow_game).limit(WRITE),
        endpoint(Method::DELETE, follow, unfollow_game).limit(WRITE),
        endpoint(Method::GET, "/api/games/$gameId/updates", updates)
            .for_whom(Who::Unasked)
            .not_micro()
            .limit(READ)
            .cached(LIVE_LIST),
        endpoint(Method::GET, "/api/games/$id/guides", guides).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/games/$id/reviews", reviews).for_whom(Who::Anybody),
        endpoint(Method::PUT, "/api/games/$id/review", write_review).limit(Limit::new("game-review", 10.0, 60_000)),
        endpoint(Method::DELETE, "/api/games/$id/review", delete_review),
        endpoint(Method::GET, "/api/games/friends/activity", friend_activity).limit(READ),
        endpoint(Method::POST, "/api/games/collections/item", collection_item).limit(WRITE),
        endpoint(Method::POST, "/api/games/collections/delete", collection_delete).limit(WRITE),
        endpoint(Method::POST, "/api/games/collections/rename", collection_rename).limit(WRITE),
        endpoint(Method::POST, "/api/games/collections/import", collection_import).limit(WRITE),
        endpoint(Method::POST, "/api/games/customize", customize).limit(WRITE),
        endpoint(Method::POST, "/api/games/showcase", showcase).limit(WRITE),
        endpoint(Method::POST, "/api/games/hub/delete", hub_delete).limit(WRITE),
        endpoint(Method::POST, "/api/games/hub/moderate", hub_moderate).for_whom(Who::Admin).limit(WRITE),
    ]
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

const DONE: Json<Done> = Json(Done { ok: true });

/// `isValidGame`.
fn is_game(ctx: &Ctx, game: &str) -> bool {
    ctx.build.games.contains_key(game)
}

/// `updatesGame`: a game of the catalogue that is played on this site.
fn has_updates(ctx: &Ctx, game: &str) -> bool {
    ctx.build.games.get(game).is_some_and(|game| game.href.starts_with('/') && !game.href.starts_with("//"))
}

fn not_found() -> Fail {
    Reply::error(404, "Not found").into()
}

#[derive(Serialize)]
struct Following {
    following: bool,
    followers: i64,
}

async fn state(ctx: &Ctx, game: &str) -> Result<Json<Following>, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let count = r#"select count(*) from game_follow where "gameId" = $1"#;
    let mine = r#"select 1 from game_follow where "userId" = $1 and "gameId" = $2"#;
    let count_args: [&dyn Arg; 1] = [&game];
    let (count, mine) = tokio::try_join!(ctx.db.one("gameFollow.count", count, &count_args), async {
        match viewer {
            Some(viewer) => ctx.db.one("gameFollow.mine", mine, &[&viewer, &game]).await,
            None => Ok(None),
        }
    })?;
    let followers = match count {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    Ok(Json(Following { following: mine.is_some(), followers }))
}

async fn follow_state(ctx: Ctx, _: ()) -> Result<Json<Following>, Fail> {
    let game = ctx.param("gameId");
    if !has_updates(&ctx, game) {
        return Err(not_found());
    }
    state(&ctx, game).await
}

async fn follow_game(ctx: Ctx, _: ()) -> Result<Json<Following>, Fail> {
    let game = ctx.param("gameId");
    if !has_updates(&ctx, game) {
        return Err(not_found());
    }
    let sql = r#"insert into game_follow ("userId", "gameId") values ($1, $2) on conflict do nothing"#;
    ctx.db.all("gameFollow.add", sql, &[&ctx.me()?.id, &game]).await?;
    state(&ctx, game).await
}

/// Also of a game that is no longer listed: the row is the member's own.
async fn unfollow_game(ctx: Ctx, _: ()) -> Result<Json<Following>, Fail> {
    let game = ctx.param("gameId");
    let sql = r#"delete from game_follow where "userId" = $1 and "gameId" = $2"#;
    ctx.db.all("gameFollow.remove", sql, &[&ctx.me()?.id, &game]).await?;
    state(&ctx, game).await
}

struct Page {
    cursor: Option<String>,
}

impl Input for Page {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Page { cursor: given.query.text("cursor", 0..=80)?.map(str::to_owned) })
    }
}

/// `decodeUpdatesCursor`: `<milliseconds>_<id>`, and anything else is the first page.
fn updates_cursor(text: &str) -> Option<(At, &str)> {
    let (at, id) = text.split_once('_')?;
    let is_id = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
    let fits = (1..=15).contains(&at.len())
        && at.bytes().all(|b| b.is_ascii_digit())
        && (1..=64).contains(&id.len())
        && id.bytes().all(is_id);
    fits.then(|| at.parse().ok().map(|at| (At(at), id)))?
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Note {
    id: String,
    version: String,
    title: String,
    body: String,
    created_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Notes {
    notes: Vec<Note>,
    next_cursor: Option<String>,
}

const NOTES: usize = 20;

async fn updates(ctx: Ctx, asked: Page) -> Result<Json<Notes>, Fail> {
    let game = ctx.param("gameId");
    if !has_updates(&ctx, game) {
        return Err(not_found());
    }
    let cursor = asked.cursor.as_deref().and_then(updates_cursor);
    let mut sql =
        crate::db::Sql::new(r#"select id, version, title, body, "createdAt" from game_patch_note where "gameId" = "#);
    let of = sql.arg(game.to_owned());
    sql.push(&of);
    if let Some((at, id)) = cursor {
        let (at, id) = (sql.arg(at), sql.arg(id.to_owned()));
        sql.push(&format!(r#" and ("createdAt" < {at} or "createdAt" = {at} and id < {id})"#));
    }
    sql.push(&format!(r#" order by "createdAt" desc, id desc limit {}"#, NOTES + 1));
    let rows = sql.all(&ctx.db, "gamePatchNote.page").await?;
    let note = |row: &Row| {
        Ok(Note {
            id: row.try_get(0)?,
            version: row.try_get(1)?,
            title: row.try_get(2)?,
            body: row.try_get(3)?,
            created_at: row.try_get(4)?,
        })
    };
    let notes = rows.iter().take(NOTES).map(note).collect::<Result<Vec<_>, Fail>>()?;
    let next_cursor =
        notes.last().filter(|_| rows.len() > NOTES).map(|note| format!("{}_{}", note.created_at.0, note.id));
    Ok(Json(Notes { notes, next_cursor }))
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

async fn guides(ctx: Ctx, _: ()) -> Result<Json<Guides>, Fail> {
    let game = ctx.param("id");
    if !is_game(&ctx, game) {
        return Err(not_found());
    }
    let viewer = ctx.member().map(|user| user.id.as_str());
    // Published ones that no moderator removed, and the reader's own.
    let sql = r#"select g.id, g."authorId", g.title, g.published, g."moderatedAt" is not null, g."updatedAt",
            coalesce(up."displayName", u.name), u.handle
        from game_guide g join "user" u on u.id = g."authorId" left join user_profile up on up."userId" = u.id
        where g."gameId" = $1 and (g.published and g."moderatedAt" is null or g."authorId" = $2)
        order by g."updatedAt" desc, g.id limit 100"#;
    let rows = ctx.db.all("gameGuide.ofGame", sql, &[&game, &viewer]).await?;
    let guide = |row: &Row| {
        Ok(Guide {
            id: row.try_get(0)?,
            title: row.try_get(2)?,
            published: row.try_get(3)?,
            updated_at: row.try_get(5)?,
            author: Writer { name: row.try_get(6)?, handle: row.try_get(7)? },
            is_mine: viewer == Some(row.try_get::<_, &str>(1)?),
            removed: row.try_get(4)?,
        })
    };
    Ok(Json(Guides { guides: rows.iter().map(guide).collect::<Result<_, Fail>>()? }))
}

fn rating_key(game: &str) -> String {
    format!("game-rating:{game}")
}

#[derive(Serialize, Deserialize, Clone)]
struct Rating {
    average: f64,
    count: i64,
    positive: i64,
}

/// `getRatingAgg`. A review a moderator removed counts for nothing.
async fn rating(ctx: &Ctx, game: &str) -> Result<Rating, Fail> {
    let load = async || {
        let sql = r#"select avg(stars)::float8, count(*), count(*) filter (where stars >= 4) from game_review
            where "gameId" = $1 and "moderatedAt" is null"#;
        let Some(row) = ctx.db.one("gameReview.rating", sql, &[&game]).await? else {
            return Ok(Rating { average: 0.0, count: 0, positive: 0 });
        };
        let average: Option<f64> = row.try_get(0)?;
        let average = average.map_or(0.0, |average| (average * 10.0 + 0.5).floor() / 10.0);
        Ok(Rating { average, count: row.try_get(1)?, positive: row.try_get(2)? })
    };
    Ok((*ctx.cache.get(&rating_key(game), Keep::ms(60_000).here(), load).await?).clone())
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
    helpful_count: usize,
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
    agg: Rating,
}

/// `listReviews`. Others see no review that a moderator removed; its author sees it, marked.
async fn list_reviews(ctx: &Ctx, game: &str, viewer: Option<&str>, recent: bool) -> Result<Vec<Review>, Fail> {
    let sql = r#"select r.id, r."userId", r.stars, r.body, r."createdAt", r."updatedAt", r."moderatedAt" is not null,
            coalesce(up."displayName", u.name), u.handle, coalesce(up."customImage", u.image)
        from game_review r join "user" u on u.id = r."userId" left join user_profile up on up."userId" = u.id
        where r."gameId" = $1 and (r."moderatedAt" is null or r."userId" = $2)
        order by r."createdAt" desc, r.id limit 100"#;
    let rows = ctx.db.all("gameReview.ofGame", sql, &[&game, &viewer]).await?;
    let mut ids: Vec<String> = Vec::new();
    let mut authors: Vec<String> = Vec::new();
    for row in &rows {
        ids.push(row.try_get(0)?);
        authors.push(row.try_get(1)?);
    }
    let seen = viewer.filter(|_| !authors.is_empty());
    let plays = async {
        let Some(_) = seen else { return Ok(Vec::new()) };
        let sql = r#"select p."userId", p."totalSeconds", u."playtimePrivacy"::text from game_playtime p
            join "user" u on u.id = p."userId" where p."gameId" = $1 and p."userId" = any($2)"#;
        ctx.db.all("gamePlaytime.ofAuthors", sql, &[&game, &authors]).await
    };
    let followed = async {
        let Some(viewer) = seen else { return Ok(Vec::new()) };
        let sql = r#"select "followingId" from follow where "followerId" = $1 and "followingId" = any($2)"#;
        ctx.db.all("follow.ofAuthors", sql, &[&viewer, &authors]).await
    };
    let votes = async {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let sql = r#"select "reviewId", "userId", helpful from game_review_vote where "reviewId" = any($1)"#;
        ctx.db.all("gameReviewVote.ofReviews", sql, &[&ids]).await
    };
    let awards = async {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let sql = r#"select "entityId", "awardId", count("awardId") from content_award
            where "entityType" = 'review' and "entityId" = any($1) and not hidden group by "entityId", "awardId""#;
        ctx.db.all("contentAward.ofReviews", sql, &[&ids]).await
    };
    let (plays, followed, votes, awards) = tokio::try_join!(plays, followed, votes, awards)?;
    let mut follows: HashSet<String> = HashSet::new();
    for row in &followed {
        follows.insert(row.try_get(0)?);
    }
    // Time on record only where its owner's setting lets this viewer see it.
    let mut playtime: HashMap<String, i32> = HashMap::new();
    for row in &plays {
        let (owner, seconds, setting): (String, i32, String) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
        if may_see_playtime(&setting, viewer, &owner, follows.contains(&owner)) {
            playtime.insert(owner, seconds);
        }
    }
    let mut helpful: HashMap<String, usize> = HashMap::new();
    let mut mine: HashMap<String, bool> = HashMap::new();
    for row in &votes {
        let (review, voter, yes): (String, String, bool) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
        if viewer == Some(voter.as_str()) {
            mine.insert(review.clone(), yes);
        }
        if yes {
            *helpful.entry(review).or_default() += 1;
        }
    }
    let mut given: HashMap<String, Vec<Award>> = HashMap::new();
    for row in &awards {
        let award = Award { award_id: row.try_get(1)?, count: row.try_get(2)? };
        given.entry(row.try_get(0)?).or_default().push(award);
    }
    let mut reviews = Vec::new();
    for row in &rows {
        let (id, user): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        let mut awards = given.remove(&id).unwrap_or_default();
        awards.sort_by_key(|award| std::cmp::Reverse(award.count));
        reviews.push(Review {
            stars: row.try_get(2)?,
            body: row.try_get(3)?,
            created_at: row.try_get(4)?,
            updated_at: row.try_get(5)?,
            helpful_count: helpful.get(&id).copied().unwrap_or(0),
            author: Author { name: row.try_get(7)?, handle: row.try_get(8)?, image: row.try_get(9)? },
            my_vote: mine.get(&id).copied(),
            is_mine: viewer == Some(user.as_str()),
            removed: row.try_get(6)?,
            playtime_seconds: playtime.get(&user).copied(),
            awards,
            user_id: user,
            id,
        });
    }
    if !recent {
        reviews.sort_by_key(|review| std::cmp::Reverse(review.helpful_count));
    }
    Ok(reviews)
}

/// `canViewPlaytime`. A setting nobody knows is private.
fn may_see_playtime(setting: &str, viewer: Option<&str>, owner: &str, follows: bool) -> bool {
    viewer.is_some_and(|viewer| viewer == owner || setting == "public" || (setting == "followers" && follows))
}

async fn reviews(ctx: Ctx, query: Query) -> Result<Json<Reviews>, Fail> {
    let game = ctx.param("id");
    if !is_game(&ctx, game) {
        return Err(not_found());
    }
    let viewer = ctx.member().map(|user| user.id.as_str());
    let recent = query.first("sort") == Some("recent");
    let (reviews, agg) = tokio::try_join!(list_reviews(&ctx, game, viewer, recent), rating(&ctx, game))?;
    Ok(Json(Reviews { reviews, agg }))
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Restriction {
    feature: String,
    expires_at: Option<f64>,
}

#[derive(Serialize)]
struct Restricted<'a> {
    error: String,
    code: &'a str,
    #[serde(rename = "endsAt", skip_serializing_if = "Option::is_none")]
    ends_at: Option<At>,
    feature: &'a str,
    until: Option<At>,
}

/// `restrictionResponse(member, 'comment')`: a member who is timed out of it may not write. Read under Node's key,
/// which whoever gives or lifts a timeout drops.
async fn may_comment(ctx: &Ctx, member: &str) -> Result<(), Fail> {
    let load = async || {
        let sql = r#"select feature, "expiresAt" from feature_restriction
            where "userId" = $1 and "liftedAt" is null and ("expiresAt" is null or "expiresAt" > $2)"#;
        let now = At::now();
        let rows = ctx.db.all("featureRestriction.active", sql, &[&member, &now]).await?;
        let row = |row: &Row| {
            let ends: Option<At> = row.try_get(1)?;
            Ok(Restriction { feature: row.try_get(0)?, expires_at: ends.map(|at| at.0 as f64) })
        };
        rows.iter().map(row).collect::<Result<Vec<_>, Fail>>()
    };
    let rows = ctx.cache.get(&format!("feature-restrictions:{member}"), Keep::ms(30_000), load).await?;
    let now = At::now().0 as f64;
    let live: Vec<Option<f64>> = rows
        .iter()
        .filter(|row| row.feature == "comment" && row.expires_at.is_none_or(|ends| ends > now))
        .map(|row| row.expires_at)
        .collect();
    if live.is_empty() {
        return Ok(());
    }
    // The longest wins, and one with no end beats any.
    let until = live.iter().copied().collect::<Option<Vec<f64>>>();
    let until = until.and_then(|ends| ends.into_iter().reduce(f64::max)).map(|ends| At(ends as i64));
    let (code, error) = match until {
        None => ("FEATURE_RESTRICTED", "This is restricted on your account. See Settings, Account status".to_owned()),
        Some(until) => (
            "FEATURE_RESTRICTED_UNTIL",
            format!("This is restricted on your account until {until}. See Settings, Account status"),
        ),
    };
    let body = Restricted { error, code, ends_at: until, feature: "comment", until };
    Err(Reply::json(&body)?.status(http::StatusCode::FORBIDDEN).into())
}

fn removed() -> Fail {
    Reply::code(
        409,
        "GAME_CONTENT_REMOVED_BY_MODERATOR",
        "A moderator removed this, so it cannot be changed or deleted",
    )
    .into()
}

/// Whether the member's review of the game is there and a moderator removed it.
async fn is_removed(ctx: &Ctx, member: &str, game: &str) -> Result<bool, Fail> {
    let sql = r#"select "moderatedAt" is not null from game_review where "userId" = $1 and "gameId" = $2"#;
    let row = ctx.db.one("gameReview.removed", sql, &[&member, &game]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?.unwrap_or(false))
}

struct Written {
    stars: i64,
    body: Option<String>,
}

impl Input for Written {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = valid::object(given.body)?;
        let stars = body.must("stars", valid::integer(1..=5))?;
        let text = body.nullable("body", valid::trimmed(0..=2000))?.flatten();
        Ok(Written { stars, body: text.map(str::to_owned) })
    }
}

async fn write_review(ctx: Ctx, written: Written) -> Result<Json<Done>, Fail> {
    let member = ctx.me()?.id.as_str();
    let game = ctx.param("id");
    may_comment(&ctx, member).await?;
    if !is_game(&ctx, game) {
        return Err(Reply::error(400, "UNKNOWN_GAME").into());
    }
    if is_removed(&ctx, member, game).await? {
        return Err(removed());
    }
    let (id, stars, now) = (id::cuid(), written.stars as i32, At::now());
    let sql = r#"insert into game_review (id, "userId", "gameId", stars, body, "updatedAt")
        values ($1, $2, $3, $4, $5, $6)
        on conflict ("userId", "gameId") do update set stars = $4, body = $5, "updatedAt" = $6"#;
    ctx.db.all("gameReview.upsert", sql, &[&id, &member, &game, &stars, &written.body, &now]).await?;
    ctx.cache.drop_key(&rating_key(game)).await;
    Ok(DONE)
}

async fn delete_review(ctx: Ctx, _: ()) -> Result<Json<Done>, Fail> {
    let member = ctx.me()?.id.as_str();
    let game = ctx.param("id");
    // A removed review stays: deleting it and writing again would bring it back.
    let sql = r#"delete from game_review where "userId" = $1 and "gameId" = $2 and "moderatedAt" is null
        returning 1"#;
    let gone = ctx.db.all("gameReview.delete", sql, &[&member, &game]).await?;
    if gone.is_empty() && is_removed(&ctx, member, game).await? {
        return Err(removed());
    }
    ctx.cache.drop_key(&rating_key(game)).await;
    Ok(DONE)
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Friend {
    user_id: String,
    handle: Option<String>,
    name: String,
    image: Option<String>,
    #[serde(skip)]
    playtime: String,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Detail {
    Text(String),
    Number(i64),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    id: String,
    kind: &'static str,
    at: At,
    user: Friend,
    game_id: String,
    game_title: String,
    detail: Detail,
    #[serde(skip_serializing_if = "Option::is_none")]
    thread_id: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Playing {
    game_id: String,
    title: String,
}

#[derive(Serialize)]
struct InGame {
    user: Friend,
    game: Playing,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Activity {
    followed: usize,
    in_game: Vec<InGame>,
    events: Vec<Event>,
}

/// The people the viewer follows who may be shown to them, in the order they were followed.
async fn friends(ctx: &Ctx, viewer: &str) -> Result<Vec<Friend>, Fail> {
    let sql = r#"select u.id, u.handle, coalesce(up."displayName", u.name), coalesce(up."customImage", u.image),
            u."playtimePrivacy"::text, coalesce(u."banReason" = 'account_deleted', false) or u.id = 'deleted-user'
        from follow f join "user" u on u.id = f."followingId" left join user_profile up on up."userId" = u.id
        where f."followerId" = $1 and u."deletionScheduledAt" is null
            and (u."bannedUntil" is null or u."bannedUntil" <= $2)
        order by f."createdAt" desc, f.id limit 200"#;
    let now = At::now();
    let rows = ctx.db.all("follow.friends", sql, &[&viewer, &now]).await?;
    let mut people = Vec::new();
    for row in &rows {
        if row.try_get(5)? {
            continue;
        }
        let handle: Option<String> = row.try_get(1)?;
        let name: Option<String> = row.try_get(2)?;
        people.push(Friend {
            user_id: row.try_get(0)?,
            name: name.or_else(|| handle.clone()).unwrap_or_else(|| "Player".to_owned()),
            handle,
            image: row.try_get(3)?,
            playtime: row.try_get(4)?,
        });
    }
    if people.is_empty() {
        return Ok(people);
    }
    // `filterBlocked`, asked anew.
    let ids: Vec<&str> = people.iter().map(|friend| friend.user_id.as_str()).collect();
    let sql = r#"select "blockerId", "blockedId" from user_block
        where "blockerId" = $1 and "blockedId" = any($2) or "blockerId" = any($2) and "blockedId" = $1"#;
    let mut blocked: HashSet<String> = HashSet::new();
    for row in &ctx.db.all("userBlock.among", sql, &[&viewer, &ids]).await? {
        let (by, of): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        blocked.insert(if by == viewer { of } else { by });
    }
    people.retain(|friend| !blocked.contains(&friend.user_id));
    Ok(people)
}

async fn friend_activity(ctx: Ctx, _: ()) -> Result<Reply, Fail> {
    let viewer = ctx.me()?.id.as_str();
    let friends = friends(&ctx, viewer).await?;
    let mut activity = Activity { followed: friends.len(), in_game: Vec::new(), events: Vec::new() };
    if !friends.is_empty() {
        activity = assemble(&ctx, viewer, friends).await?;
    }
    Ok(Reply::json(&activity)?.header(header::CACHE_CONTROL, "private, no-store"))
}

/// `getFriendActivity` and `assembleActivity`.
async fn assemble(ctx: &Ctx, viewer: &str, friends: Vec<Friend>) -> Result<Activity, Fail> {
    let followed = friends.len();
    let ids: Vec<String> = friends.iter().map(|friend| friend.user_id.clone()).collect();
    let hidden = visible::hidden_from_boards(ctx).await?;
    let hidden: HashSet<&str> = hidden.iter().map(String::as_str).collect();
    // A member off the boards shows no achievements or badges, which are board standing.
    let standing: Vec<&str> = ids.iter().map(String::as_str).filter(|id| !hidden.contains(id)).collect();
    let now = At::now();
    let (since, played_since, live_since) = (now.plus(-14 * DAY), now.plus(-7 * DAY), now.plus(-90_000));
    let achievements = r#"select "userId", "achievementId", "unlockedAt" from user_achievement
        where "userId" = any($1) and "unlockedAt" >= $2 order by "unlockedAt" desc, id limit 40"#;
    let badges = r#"select "userId", "gameId", foil, level::int4, "craftedAt" from game_badge
        where "userId" = any($1) and "craftedAt" >= $2 order by "craftedAt" desc, "userId", "gameId", foil limit 40"#;
    let reviews = r#"select "userId", "gameId", stars, "createdAt" from game_review
        where "userId" = any($1) and "createdAt" >= $2 and "moderatedAt" is null order by "createdAt" desc, id limit 40"#;
    let threads = r#"select "authorId", "gameId", id, title, "createdAt" from game_thread
        where "authorId" = any($1) and "createdAt" >= $2 order by "createdAt" desc, id limit 40"#;
    let played = r#"select "userId", "gameId", day, seconds from game_playtime_day
        where "userId" = any($1) and day >= $2::timestamp::date order by "userId", "gameId", day limit 600"#;
    let live = r#"select "userId", "gameId" from game_playtime
        where "userId" = any($1) and "lastHeartbeatAt" >= $2 order by "lastHeartbeatAt" desc"#;
    let standing_args: [&dyn Arg; 2] = [&standing, &since];
    let all_args: [&dyn Arg; 2] = [&ids, &since];
    let played_args: [&dyn Arg; 2] = [&ids, &played_since];
    let live_args: [&dyn Arg; 2] = [&ids, &live_since];
    let (achievements, badges, reviews, threads, played, live) = tokio::try_join!(
        ctx.db.all("userAchievement.friends", achievements, &standing_args),
        ctx.db.all("gameBadge.friends", badges, &standing_args),
        ctx.db.all("gameReview.friends", reviews, &all_args),
        ctx.db.all("gameThread.friends", threads, &all_args),
        ctx.db.all("gamePlaytimeDay.friends", played, &played_args),
        ctx.db.all("gamePlaytime.friends", live, &live_args),
    )?;

    let people: HashMap<&str, &Friend> = friends.iter().map(|friend| (friend.user_id.as_str(), friend)).collect();
    let title = |game: &str| ctx.build.titles.get(game).map(|title| title.title.clone());
    let mut events = Vec::new();
    let event = |id: String, kind, at, user: &Friend, game: String, game_title, detail| Event {
        id,
        kind,
        at,
        user: user.clone(),
        game_id: game,
        game_title,
        detail,
        thread_id: None,
    };
    for row in &achievements {
        let (user, achievement, at): (String, String, At) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
        // The last of two with one id, as in a `Map`.
        let name = ctx.build.achievements.iter().rev().find(|known| known.id == achievement).map(|a| &a.name);
        let (Some(friend), Some(name)) = (people.get(user.as_str()), name.filter(|name| !name.is_empty())) else {
            continue;
        };
        let id = format!("ach:{user}:{achievement}");
        events.push(event(id, "achievement", at, friend, String::new(), String::new(), Detail::Text(name.clone())));
    }
    for row in &badges {
        let (user, game, foil): (String, String, bool) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
        let (level, at): (i32, At) = (row.try_get(3)?, row.try_get(4)?);
        let (Some(friend), Some(name)) = (people.get(user.as_str()), title(&game)) else { continue };
        let id = format!("badge:{user}:{game}:{foil}");
        events.push(event(id, "badge", at, friend, game, name, Detail::Number(level.into())));
    }
    for row in &reviews {
        let (user, game, stars, at): (String, String, i32, At) =
            (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?, row.try_get(3)?);
        let (Some(friend), Some(name)) = (people.get(user.as_str()), title(&game)) else { continue };
        let id = format!("review:{user}:{game}");
        events.push(event(id, "review", at, friend, game, name, Detail::Number(stars.into())));
    }
    for row in &threads {
        let (user, game, thread): (String, String, String) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
        let (text, at): (String, At) = (row.try_get(3)?, row.try_get(4)?);
        let (Some(friend), Some(name)) = (people.get(user.as_str()), title(&game)) else { continue };
        let id = format!("thread:{thread}");
        let mut said = event(id, "thread", at, friend, game, name, Detail::Text(text));
        said.thread_id = Some(thread);
        events.push(said);
    }
    // One entry for each person and title, only if its owner lets this viewer see it.
    let mut sums: Vec<(String, String, i64, At)> = Vec::new();
    let mut places: HashMap<(String, String), usize> = HashMap::new();
    for row in &played {
        let (user, game): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        let (day, seconds): (At, i32) = (row.try_get(2)?, row.try_get(3)?);
        let Some(friend) = people.get(user.as_str()) else { continue };
        if title(&game).is_none() || !may_see_playtime(&friend.playtime, Some(viewer), &user, true) {
            continue;
        }
        match places.get(&(user.clone(), game.clone())) {
            Some(at) => {
                sums[*at].2 += i64::from(seconds);
                sums[*at].3 = sums[*at].3.max(day);
            }
            None => {
                places.insert((user.clone(), game.clone()), sums.len());
                sums.push((user, game, seconds.into(), day));
            }
        }
    }
    for (user, game, seconds, day) in sums {
        let (Some(friend), Some(name)) = (people.get(user.as_str()), title(&game)) else { continue };
        let id = format!("played:{user}:{game}");
        events.push(event(id, "played", day, friend, game, name, Detail::Number(seconds)));
    }
    events.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| js::compare_ids(&a.id, &b.id)));
    events.truncate(30);

    // In a game now: each person once, at their latest beat.
    let mut in_game = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for row in &live {
        let (user, game): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        let (Some(friend), Some(name)) = (people.get(user.as_str()), title(&game)) else { continue };
        if seen.contains(&user) || !may_see_playtime(&friend.playtime, Some(viewer), &user, true) {
            continue;
        }
        seen.insert(user);
        in_game.push(InGame { user: (*friend).clone(), game: Playing { game_id: game, title: name } });
    }
    Ok(Activity { followed, in_game, events })
}

const FAVORITES: &str = "favorites";
const MOST_NAME: usize = 40;
const MOST_COLLECTIONS: usize = 20;
const MOST_ITEMS: usize = 200;

fn refused(status: u16, code: &str) -> Fail {
    Reply::error(status, code).into()
}

/// `validGame` of the collections: a title of the library.
fn is_title(ctx: &Ctx, game: &str) -> bool {
    ctx.build.titles.contains_key(game)
}

/// `normalizeCollectionName`.
fn collection_name(raw: &str) -> Option<String> {
    let kept: String = raw.chars().filter(|c| !matches!(c, '\0'..='\u{1f}' | '\u{7f}')).collect();
    let name = kept.split(js::is_space).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ");
    let fits = !name.is_empty() && js::len(&name) <= MOST_NAME && name.to_lowercase() != FAVORITES;
    fits.then_some(name)
}

/// The member's rows: the collection and the title of each.
async fn collections(ctx: &Ctx, member: &str) -> Result<Vec<(String, String)>, Fail> {
    let sql = r#"select collection, "gameId" from game_collection_item where "userId" = $1"#;
    let rows = ctx.db.all("gameCollectionItem.own", sql, &[&member]).await?;
    rows.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).collect()
}

/// The spelling the member already has for a name, in whatever case.
fn spelled<'a>(all: &'a [(String, String)], name: &str) -> Option<&'a str> {
    let lower = name.to_lowercase();
    all.iter().map(|(collection, _)| collection.as_str()).find(|collection| collection.to_lowercase() == lower)
}

struct Item {
    collection: String,
    game: String,
    on: bool,
}

impl Input for Item {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = valid::object(given.body)?;
        Ok(Item {
            collection: body.must("collection", valid::text(1..=200))?.to_owned(),
            game: body.must("gameId", valid::text(1..=64))?.to_owned(),
            on: body.must("on", valid::boolean)?,
        })
    }
}

async fn collection_item(ctx: Ctx, item: Item) -> Result<Json<Done>, Fail> {
    let member = ctx.me()?.id.as_str();
    if !is_title(&ctx, &item.game) {
        return Err(refused(404, "NOT_FOUND"));
    }
    let favorite = item.collection == FAVORITES;
    let name = if favorite {
        FAVORITES.to_owned()
    } else {
        collection_name(&item.collection).ok_or_else(|| refused(400, "BAD_NAME"))?
    };
    let all = collections(&ctx, member).await?;
    let name = match spelled(&all, &name) {
        Some(known) if !favorite => known.to_owned(),
        _ => name,
    };
    if !item.on {
        let sql = r#"delete from game_collection_item where "userId" = $1 and collection = $2 and "gameId" = $3"#;
        ctx.db.all("gameCollectionItem.remove", sql, &[&member, &name, &item.game]).await?;
        return Ok(DONE);
    }
    let held: HashSet<&str> = all.iter().filter(|(of, _)| *of == name).map(|(_, game)| game.as_str()).collect();
    let others: HashSet<&str> = all.iter().map(|(of, _)| of.as_str()).filter(|of| *of != FAVORITES).collect();
    if held.is_empty() && !favorite && others.len() >= MOST_COLLECTIONS {
        return Err(refused(409, "TOO_MANY"));
    }
    if held.len() >= MOST_ITEMS && !held.contains(item.game.as_str()) {
        return Err(refused(409, "TOO_MANY"));
    }
    let sql = r#"insert into game_collection_item ("userId", collection, "gameId") values ($1, $2, $3)
        on conflict do nothing"#;
    ctx.db.all("gameCollectionItem.add", sql, &[&member, &name, &item.game]).await?;
    Ok(DONE)
}

struct Named {
    collection: String,
}

impl Input for Named {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = valid::object(given.body)?;
        Ok(Named { collection: body.must("collection", valid::text(1..=200))?.to_owned() })
    }
}

async fn collection_delete(ctx: Ctx, named: Named) -> Result<Json<Done>, Fail> {
    let member = ctx.me()?.id.as_str();
    let all = collections(&ctx, member).await?;
    let known = if named.collection == FAVORITES { Some(FAVORITES) } else { spelled(&all, &named.collection) };
    // Deleting twice is not an error.
    if let Some(known) = known {
        let sql = r#"delete from game_collection_item where "userId" = $1 and collection = $2"#;
        ctx.db.all("gameCollectionItem.drop", sql, &[&member, &known]).await?;
    }
    Ok(DONE)
}

struct Renamed {
    from: String,
    to: String,
}

impl Input for Renamed {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = valid::object(given.body)?;
        Ok(Renamed {
            from: body.must("from", valid::text(1..=200))?.to_owned(),
            to: body.must("to", valid::text(1..=200))?.to_owned(),
        })
    }
}

async fn collection_rename(ctx: Ctx, renamed: Renamed) -> Result<Json<Done>, Fail> {
    let member = ctx.me()?.id.as_str();
    if renamed.from == FAVORITES {
        return Err(refused(400, "BAD_NAME"));
    }
    let to = collection_name(&renamed.to).ok_or_else(|| refused(400, "BAD_NAME"))?;
    let all = collections(&ctx, member).await?;
    let from = spelled(&all, &renamed.from).ok_or_else(|| refused(404, "NOT_FOUND"))?;
    // Changing only the case of its own name is fine.
    if spelled(&all, &to).is_some_and(|clash| clash != from) {
        return Err(refused(409, "EXISTS"));
    }
    let sql = r#"update game_collection_item set collection = $3 where "userId" = $1 and collection = $2"#;
    ctx.db.all("gameCollectionItem.rename", sql, &[&member, &from, &to]).await?;
    Ok(DONE)
}

struct Imported {
    ids: Vec<String>,
}

impl Input for Imported {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = valid::object(given.body)?;
        let ids = body.must("ids", valid::array(0..=200, valid::text(0..=64)))?;
        Ok(Imported { ids: ids.into_iter().map(str::to_owned).collect() })
    }
}

async fn collection_import(ctx: Ctx, imported: Imported) -> Result<Json<Done>, Fail> {
    let member = ctx.me()?.id.as_str();
    let mut seen = HashSet::new();
    let wanted: Vec<&str> = imported
        .ids
        .iter()
        .map(String::as_str)
        .filter(|id| is_title(&ctx, id) && seen.insert(*id))
        .take(MOST_ITEMS)
        .collect();
    if !wanted.is_empty() {
        let sql = r#"insert into game_collection_item ("userId", collection, "gameId")
            select $1, 'favorites', game from lateral unnest($2::text[]) with ordinality as t(game, place) order by place
            on conflict do nothing"#;
        ctx.db.all("gameCollectionItem.import", sql, &[&member, &wanted]).await?;
    }
    Ok(DONE)
}

struct Look {
    background: Option<String>,
    frame: Option<String>,
}

impl Input for Look {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = valid::object(given.body)?;
        let chosen = |name: &str| {
            body.must(name, |value| {
                if value.is_null() { Ok(None) } else { valid::text(0..=80)(value).map(|text| Some(text.to_owned())) }
            })
        };
        Ok(Look { background: chosen("background")?, frame: chosen("frame")? })
    }
}

#[derive(Serialize)]
struct Saved {
    background: Option<String>,
    frame: Option<String>,
}

/// `saveLook`: what the member's badges have not unlocked becomes nothing.
async fn customize(ctx: Ctx, look: Look) -> Result<Json<Saved>, Fail> {
    let member = ctx.me()?.id.as_str();
    let sql = r#"select "gameId", foil, level::int4 from game_badge where "userId" = $1"#;
    let rows = ctx.db.all("gameBadge.own", sql, &[&member]).await?;
    let (mut backgrounds, mut frames) = (HashSet::new(), HashSet::new());
    for row in &rows {
        let (game, foil, level): (String, bool, i32) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
        backgrounds.insert(format!("bg:{game}"));
        if foil {
            backgrounds.insert(format!("bg:{game}:foil"));
        }
        for needed in [3, 5] {
            if !foil && level >= needed {
                frames.insert(format!("frame:{game}:{needed}"));
            }
        }
    }
    let saved = Saved {
        background: look.background.filter(|key| backgrounds.contains(key)),
        frame: look.frame.filter(|key| frames.contains(key)),
    };
    let now = At::now();
    let sql = r#"insert into game_profile_showcase ("userId", background, frame, "updatedAt") values ($1, $2, $3, $4)
        on conflict ("userId") do update set background = $2, frame = $3, "updatedAt" = $4"#;
    ctx.db.all("gameProfileShowcase.look", sql, &[&member, &saved.background, &saved.frame, &now]).await?;
    Ok(Json(saved))
}

struct Featured {
    achievements: Vec<String>,
    badges: Vec<String>,
}

impl Input for Featured {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = valid::object(given.body)?;
        let list = |name: &str, most: usize| {
            body.must(name, valid::array(0..=12, valid::text(0..=most)))
                .map(|items| items.into_iter().map(str::to_owned).collect())
        };
        Ok(Featured { achievements: list("achievements", 64)?, badges: list("badges", 80)? })
    }
}

#[derive(Serialize)]
struct Showcase {
    achievements: Vec<String>,
    badges: Vec<String>,
}

/// `cleanShowcase`: only what is theirs, each once, six at most, in the order chosen.
fn owned_of(chosen: Vec<String>, owned: &HashSet<String>) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for item in chosen {
        if kept.len() < 6 && owned.contains(&item) && !kept.contains(&item) {
            kept.push(item);
        }
    }
    kept
}

async fn showcase(ctx: Ctx, featured: Featured) -> Result<Json<Showcase>, Fail> {
    let member = ctx.me()?.id.as_str();
    let achievements = r#"select "achievementId" from user_achievement
        where "userId" = $1 and "unlockedAt" is not null"#;
    let badges = r#"select "gameId" || ':' || case when foil then 'foil' else 'normal' end from game_badge
        where "userId" = $1"#;
    let owned = async |name, sql| -> Result<HashSet<String>, Fail> {
        Ok(visible::ids(&ctx, name, sql, member).await?.into_iter().collect())
    };
    let (achievements, badges) =
        tokio::try_join!(owned("userAchievement.unlocked", achievements), owned("gameBadge.keys", badges),)?;
    let saved = Showcase {
        achievements: owned_of(featured.achievements, &achievements),
        badges: owned_of(featured.badges, &badges),
    };
    let now = At::now();
    let sql = r#"insert into game_profile_showcase ("userId", "achievementIds", badges, "updatedAt")
        values ($1, $2, $3, $4)
        on conflict ("userId") do update set "achievementIds" = $2, badges = $3, "updatedAt" = $4"#;
    let args: [&dyn Arg; 4] = [&member, &saved.achievements, &saved.badges, &now];
    ctx.db.all("gameProfileShowcase.featured", sql, &args).await?;
    Ok(Json(saved))
}

struct Gone {
    thread: bool,
    id: String,
}

impl Input for Gone {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = valid::object(given.body)?;
        let kind = body.must("kind", valid::one_of(&["thread", "post"]))?;
        Ok(Gone { thread: kind == "thread", id: body.must("id", valid::text(1..=64))?.to_owned() })
    }
}

/// Deletes one's own thread or reply; an admin anybody's.
async fn hub_delete(ctx: Ctx, gone: Gone) -> Result<Json<Done>, Fail> {
    let member = ctx.me()?.id.as_str();
    let may = |author: &str| {
        if author == member || ctx.is_admin() { Ok(()) } else { Err(refused(403, "FORBIDDEN")) }
    };
    if gone.thread {
        let sql = r#"select "authorId" from game_thread where id = $1"#;
        let row = ctx.db.one("gameThread.author", sql, &[&gone.id]).await?;
        let row = row.ok_or_else(|| refused(404, "NOT_FOUND"))?;
        may(row.try_get(0)?)?;
        let sql = "delete from game_thread where id = $1 returning 1";
        if ctx.db.all("gameThread.delete", sql, &[&gone.id]).await?.is_empty() {
            return Err(Fail::broke("the thread was gone before it could be deleted"));
        }
        let sql = r#"delete from notification where "entityType" = 'hub-thread' and "entityId" = $1"#;
        ctx.db.all("notification.ofThread", sql, &[&gone.id]).await?;
        return Ok(DONE);
    }
    let tx = ctx.db.begin().await?;
    let sql = r#"select "authorId", "threadId" from game_thread_post where id = $1"#;
    let row = tx.one("gameThreadPost.author", sql, &[&gone.id]).await?;
    let row = row.ok_or_else(|| refused(404, "NOT_FOUND"))?;
    may(row.try_get(0)?)?;
    let thread: String = row.try_get(1)?;
    let sql = "delete from game_thread_post where id = $1 returning 1";
    if tx.all("gameThreadPost.delete", sql, &[&gone.id]).await?.is_empty() {
        return Err(Fail::broke("the reply was gone before it could be deleted"));
    }
    // Never below zero, even if the counter had drifted.
    let sql = r#"update game_thread set "replyCount" = "replyCount" - 1 where id = $1 and "replyCount" > 0"#;
    tx.all("gameThread.lessReply", sql, &[&thread]).await?;
    tx.commit().await?;
    Ok(DONE)
}

struct Moderated {
    thread: String,
    set: &'static str,
}

impl Input for Moderated {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = valid::object(given.body)?;
        let thread = body.must("threadId", valid::text(1..=64))?.to_owned();
        let set = match body.must("action", valid::one_of(&["lock", "unlock", "pin", "unpin"]))? {
            "lock" => "locked = true",
            "unlock" => "locked = false",
            "pin" => "pinned = true",
            _ => "pinned = false",
        };
        Ok(Moderated { thread, set })
    }
}

async fn hub_moderate(ctx: Ctx, moderated: Moderated) -> Result<Json<Done>, Fail> {
    let mut sql = crate::db::Sql::new(&format!("update game_thread set {} where id = ", moderated.set));
    let id = sql.arg(moderated.thread);
    sql.push(&format!("{id} returning 1"));
    if sql.all(&ctx.db, "gameThread.moderate").await?.is_empty() {
        return Err(refused(404, "NOT_FOUND"));
    }
    Ok(DONE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_one_line_and_not_the_reserved_one() {
        assert_eq!(collection_name("  a\u{a0} b\u{1}c  ").as_deref(), Some("a bc"));
        assert_eq!(collection_name("FAVORITES"), None);
        assert_eq!(updates_cursor("12_ab_c"), Some((At(12), "ab_c")));
        assert_eq!(updates_cursor("x_1"), None);
    }
}
