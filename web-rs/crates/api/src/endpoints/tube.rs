//! RMHTube beside the rooms: timed comments, commentary, the heat of a video, watch later, watch statistics,
//! subscriptions and watch parties (`lib/rmhtube/*.server.ts`). Scheduling, changing and cancelling a party tell
//! members and queue jobs, and stay Node's.

use std::collections::HashSet;

use http::{Method, StatusCode, header};
use serde::{Deserialize, Serialize};
use tokio_postgres::Row;

use crate::cache::Keep;
use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, DAY, Json as Value};
use crate::limit::{READ, WRITE};
use crate::reply::{Json, Reply};
use crate::restrictions;
use crate::valid::{No, array, boolean, integer, object, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    const COMMENTS: &str = "/api/rmhtube/timed-comments";
    const TRACKS: &str = "/api/rmhtube/commentary";
    const LATER: &str = "/api/rmhtube/watch-later";
    const STATS: &str = "/api/rmhtube/stats";
    const SUBSCRIBE: &str = "/api/rmhtube/subscribe/$channelId";
    const RSVP: &str = "/api/rmhtube/parties/$roomId/rsvp";
    vec![
        endpoint(Method::GET, COMMENTS, comments).limit(READ),
        endpoint(Method::POST, COMMENTS, comment).limit(WRITE),
        endpoint(Method::DELETE, COMMENTS, uncomment).limit(WRITE),
        endpoint(Method::GET, TRACKS, tracks).limit(READ),
        endpoint(Method::POST, TRACKS, record).limit(WRITE),
        endpoint(Method::GET, "/api/rmhtube/heat", heat).limit(READ),
        endpoint(Method::GET, LATER, later).limit(READ),
        endpoint(Method::POST, LATER, keep_later).limit(WRITE),
        endpoint(Method::DELETE, LATER, forget_later).limit(WRITE),
        endpoint(Method::GET, STATS, stats).limit(READ),
        endpoint(Method::DELETE, STATS, clear_stats).limit(WRITE),
        endpoint(Method::PUT, "/api/rmhtube/stats/pause", pause).limit(WRITE),
        endpoint(Method::PUT, SUBSCRIBE, subscribe).limit(WRITE),
        endpoint(Method::DELETE, SUBSCRIBE, unsubscribe).limit(WRITE),
        endpoint(Method::GET, "/api/rmhtube/subscriptions", subscriptions).limit(READ),
        endpoint(Method::GET, "/api/rmhtube/parties", parties).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/rmhtube/parties/$roomId", party).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::PUT, RSVP, going).limit(WRITE),
        endpoint(Method::DELETE, RSVP, not_going).limit(WRITE),
    ]
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

/// `mediaUrlSchema`: an address, at most 2048 long, kept without its fragment and no longer than 1024.
fn media_url(text: &str) -> Option<String> {
    let trimmed = js::trim(text);
    url::Url::parse(trimmed).ok()?;
    let clean: String = trimmed.chars().filter(|c| !matches!(c, '\t' | '\n' | '\r')).collect();
    if js::len(&clean) > 2048 {
        return None;
    }
    let key = js::trim(&clean).split('#').next().unwrap_or_default();
    Some(js::head(key, 1024).to_owned())
}

fn url_field(value: &Value) -> Result<String, No> {
    value.as_str().and_then(media_url).ok_or(No)
}

/// `?url=`, which has to be there.
struct OfUrl(String);

impl Input for OfUrl {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.last("url").and_then(media_url).map(OfUrl).ok_or(Invalid::Query)
    }
}

/// `?id=`, which has to be there.
struct OfId(String);

impl Input for OfId {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.text("id", 1..=40)?.map(|id| OfId(id.to_owned())).ok_or(Invalid::Query)
    }
}

#[derive(Serialize)]
struct Comments {
    comments: Vec<Comment>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Comment {
    id: String,
    at_sec: i32,
    body: String,
    author: String,
    mine: bool,
}

const AUTHOR: &str = r#"coalesce(up."displayName", u.name, 'Member')"#;

async fn comments(ctx: Ctx, OfUrl(url): OfUrl) -> Result<Json<Comments>, Fail> {
    let me = &ctx.me()?.id;
    let sql = format!(
        r#"select c.id, c."atSec", c.body, {AUTHOR}, c."userId" = $2 from rmhtube_timed_comment c
        join "user" u on u.id = c."userId" left join user_profile up on up."userId" = u.id
        where c."mediaUrl" = $1 order by c."atSec", c.id limit 600"#
    );
    let rows = ctx.db.all("rmhTubeTimedComment.ofMedia", &sql, &[&url, me]).await?;
    let comments = rows.iter().map(|row| {
        Ok(Comment {
            id: row.try_get(0)?,
            at_sec: row.try_get(1)?,
            body: row.try_get(2)?,
            author: row.try_get(3)?,
            mine: row.try_get(4)?,
        })
    });
    Ok(Json(Comments { comments: comments.collect::<Result<_, Fail>>()? }))
}

struct NewComment {
    url: String,
    at_sec: i32,
    body: String,
}

impl Input for NewComment {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(NewComment {
            url: fields.must("url", url_field)?,
            at_sec: fields.must("atSec", integer(0..=86_400))? as i32,
            body: fields.must("body", trimmed(1..=200))?.to_owned(),
        })
    }
}

#[derive(Serialize)]
struct Commented {
    comment: Comment,
}

async fn author(ctx: &Ctx, member: &str) -> Result<String, Fail> {
    let sql =
        format!(r#"select {AUTHOR} from "user" u left join user_profile up on up."userId" = u.id where u.id = $1"#);
    let row = ctx.db.one("user.author", &sql, &[&member]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?.unwrap_or_else(|| "Member".to_owned()))
}

/// How many of `table` a member has for one video.
async fn mine_here(ctx: &Ctx, sql: &str, member: &str, url: &str) -> Result<i64, Fail> {
    let row = ctx.db.one("rmhTube.mineHere", sql, &[&member, &url]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?.unwrap_or(0))
}

async fn comment(ctx: Ctx, new: NewComment) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    restrictions::check(&ctx, me, "comment").await?;
    let count = r#"select count(*) from rmhtube_timed_comment where "userId" = $1 and "mediaUrl" = $2"#;
    if mine_here(&ctx, count, me, &new.url).await? >= 100 {
        return Ok(Reply::error(429, "Comment limit reached for this video."));
    }
    let id = id::cuid();
    let sql =
        r#"insert into rmhtube_timed_comment (id, "mediaUrl", "userId", "atSec", body) values ($1, $2, $3, $4, $5)"#;
    ctx.db.all("rmhTubeTimedComment.create", sql, &[&id, &new.url, me, &new.at_sec, &new.body]).await?;
    let comment = Comment { id, at_sec: new.at_sec, body: new.body, author: author(&ctx, me).await?, mine: true };
    Ok(Reply::json(&Commented { comment })?.status(StatusCode::CREATED))
}

async fn uncomment(ctx: Ctx, OfId(id): OfId) -> Result<Json<Done>, Fail> {
    let sql = r#"delete from rmhtube_timed_comment where id = $1 and "userId" = $2"#;
    ctx.db.all("rmhTubeTimedComment.delete", sql, &[&id, &ctx.me()?.id]).await?;
    Ok(Json(Done { ok: true }))
}

struct TrackQuery {
    url: Option<String>,
    id: Option<String>,
}

impl Input for TrackQuery {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let url = given.query.last("url").map(|url| media_url(url).ok_or(Invalid::Query)).transpose()?;
        let id = given.query.text("id", 0..=40)?.filter(|id| !id.is_empty()).map(str::to_owned);
        Ok(TrackQuery { url, id })
    }
}

#[derive(Serialize)]
struct Track {
    id: String,
    title: String,
    author: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    lines: Option<Value>,
}

#[derive(Serialize)]
struct OneTrack {
    track: Track,
}

#[derive(Serialize)]
struct Tracks {
    tracks: Vec<Track>,
}

fn track(row: &Row, lines: Option<Value>) -> Result<Track, Fail> {
    Ok(Track { id: row.try_get(0)?, title: row.try_get(1)?, author: row.try_get(2)?, lines })
}

const TRACK_FROM: &str = r#"rmhtube_commentary_track c
    join "user" u on u.id = c."userId" left join user_profile up on up."userId" = u.id"#;

async fn tracks(ctx: Ctx, query: TrackQuery) -> Result<Reply, Fail> {
    if let Some(id) = &query.id {
        let sql = format!("select c.id, c.title, {AUTHOR}, c.lines from {TRACK_FROM} where c.id = $1");
        let Some(row) = ctx.db.one("rmhTubeCommentaryTrack.byId", &sql, &[id]).await? else {
            return Ok(Reply::error(404, "Not found"));
        };
        return Reply::json(&OneTrack { track: track(&row, Some(row.try_get(3)?))? });
    }
    // An empty address cannot be, so none is none.
    let Some(url) = &query.url else { return Ok(Reply::error(400, "url or id required")) };
    let sql = format!(
        r#"select c.id, c.title, {AUTHOR} from {TRACK_FROM} where c."mediaUrl" = $1
        order by c."createdAt" desc, c.id limit 20"#
    );
    let rows = ctx.db.all("rmhTubeCommentaryTrack.ofMedia", &sql, &[url]).await?;
    let tracks = rows.iter().map(|row| track(row, None)).collect::<Result<_, Fail>>()?;
    Reply::json(&Tracks { tracks })
}

struct NewTrack {
    url: String,
    title: String,
    /// When and what, sorted by when.
    lines: Vec<(f64, String)>,
}

impl Input for NewTrack {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let line = |value| {
            let fields = object(value)?;
            let at = fields.must("t", |t| t.as_f64().filter(|t| (0.0..=86_400.0).contains(t)).ok_or(No))?;
            Ok((at, fields.must("text", trimmed(1..=200))?.to_owned()))
        };
        let url = fields.must("url", url_field)?;
        let title = fields.must("title", trimmed(1..=80))?.to_owned();
        let mut lines = fields.must("lines", array(1..=500, line))?;
        lines.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        Ok(NewTrack { url, title, lines })
    }
}

#[derive(Serialize)]
struct Recorded {
    track: Named,
}

#[derive(Serialize)]
struct Named {
    id: String,
    title: String,
}

async fn record(ctx: Ctx, new: NewTrack) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    restrictions::check(&ctx, me, "comment").await?;
    let count = r#"select count(*) from rmhtube_commentary_track where "userId" = $1 and "mediaUrl" = $2"#;
    if mine_here(&ctx, count, me, &new.url).await? >= 5 {
        return Ok(Reply::error(429, "Track limit reached for this video."));
    }
    let lines = new.lines.into_iter().map(|(t, text)| {
        Value::Object(vec![("t".to_owned(), Value::Number(t)), ("text".to_owned(), Value::String(text))])
    });
    let lines = Value::Array(lines.collect());
    let id = id::cuid();
    let sql = r#"insert into rmhtube_commentary_track (id, "mediaUrl", "userId", title, lines)
        values ($1, $2, $3, $4, $5)"#;
    ctx.db.all("rmhTubeCommentaryTrack.create", sql, &[&id, &new.url, me, &new.title, &lines]).await?;
    let track = Named { id, title: new.title };
    Ok(Reply::json(&Recorded { track })?.status(StatusCode::CREATED))
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Bucket {
    b: i32,
    n: i32,
}

#[derive(Serialize)]
struct Heat<'a> {
    buckets: &'a [Bucket],
}

async fn heat(ctx: Ctx, OfUrl(url): OfUrl) -> Result<Reply, Fail> {
    let load = async || {
        let sql = r#"select bucket, count from rmhtube_heat_bucket where "mediaUrl" = $1 order by bucket limit 2000"#;
        let rows = ctx.db.all("rmhTubeHeatBucket.ofMedia", sql, &[&url]).await?;
        let buckets = rows.iter().map(|row| Ok(Bucket { b: row.try_get(0)?, n: row.try_get(1)? }));
        buckets.collect::<Result<Vec<_>, Fail>>()
    };
    let buckets = ctx.cache.get(&format!("rmhtube:heat:{url}"), Keep::ms(60_000), load).await?;
    Reply::json(&Heat { buckets: &buckets })
}

#[derive(Serialize)]
struct Later {
    items: Vec<Item>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: String,
    url: String,
    title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    created_at: Option<At>,
}

fn private(reply: Reply) -> Reply {
    reply.header(header::CACHE_CONTROL, "private, no-store")
}

async fn later(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select id, url, title from rmhtube_watch_later where "userId" = $1
        order by "createdAt", id limit 200"#;
    let rows = ctx.db.all("rmhTubeWatchLater.own", sql, &[&ctx.me()?.id]).await?;
    let items = rows
        .iter()
        .map(|row| Ok(Item { id: row.try_get(0)?, url: row.try_get(1)?, title: row.try_get(2)?, created_at: None }));
    Ok(private(Reply::json(&Later { items: items.collect::<Result<_, Fail>>()? })?))
}

struct NewLater {
    url: String,
    title: Option<String>,
}

impl Input for NewLater {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let title = fields.maybe("title", trimmed(0..=256))?;
        Ok(NewLater {
            url: fields.must("url", url_field)?,
            title: title.filter(|title| !title.is_empty()).map(str::to_owned),
        })
    }
}

#[derive(Serialize)]
struct Kept {
    item: Item,
}

async fn keep_later(ctx: Ctx, new: NewLater) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    // The host's name stands in for a title, and an address cut short may not be one any more.
    let host = url::Url::parse(&new.url).map_err(Fail::broke)?.host_str().unwrap_or_default().to_owned();
    let title = new.title.unwrap_or(host);
    let id = id::cuid();
    let sql = r#"insert into rmhtube_watch_later (id, "userId", url, title) values ($1, $2, $3, $4)
        on conflict ("userId", url) do nothing"#;
    ctx.db.all("rmhTubeWatchLater.upsert", sql, &[&id, me, &new.url, &title]).await?;
    let sql = r#"select id, url, title, "createdAt" from rmhtube_watch_later where "userId" = $1 and url = $2"#;
    let row = ctx.db.one("rmhTubeWatchLater.byUrl", sql, &[me, &new.url]).await?;
    let row = row.ok_or_else(|| Fail::broke("the row is gone"))?;
    let item =
        Item { id: row.try_get(0)?, url: row.try_get(1)?, title: row.try_get(2)?, created_at: Some(row.try_get(3)?) };
    // The oldest past 200 go.
    let sql = r#"delete from rmhtube_watch_later where id in (select id from rmhtube_watch_later
        where "userId" = $1 order by "createdAt" desc, id offset 200)"#;
    ctx.db.all("rmhTubeWatchLater.trim", sql, &[me]).await?;
    Ok(Reply::json(&Kept { item })?.status(StatusCode::CREATED))
}

async fn forget_later(ctx: Ctx, OfId(id): OfId) -> Result<Json<Done>, Fail> {
    let sql = r#"delete from rmhtube_watch_later where id = $1 and "userId" = $2"#;
    ctx.db.all("rmhTubeWatchLater.delete", sql, &[&id, &ctx.me()?.id]).await?;
    Ok(Json(Done { ok: true }))
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Counters {
    total_watch_time_minutes: i32,
    videos_watched: i32,
    rooms_created: i32,
    rooms_joined: i32,
    messages_sent: i32,
    reactions_used: i32,
}

#[derive(Serialize)]
struct Stats {
    counters: Counters,
    paused: bool,
    days: Vec<WatchDay>,
}

#[derive(Serialize)]
struct WatchDay {
    day: String,
    minutes: i32,
}

fn utc_day(at: At) -> String {
    let (year, month, day) = at.date();
    format!("{year:04}-{month:02}-{day:02}")
}

/// Their own counts and the last thirty days.
async fn stats(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let now = At::now();
    let first = utc_day(now.plus(-29 * DAY));
    let counters = r#"select "totalWatchTimeMinutes", "videosWatched", "roomsCreated", "roomsJoined",
        "messagesSent", "reactionsUsed", paused from rmhtube_user_stats where "userId" = $1"#;
    let days = r#"select day, minutes from rmhtube_watch_day where "userId" = $1 and day >= $2"#;
    let (by_me, by_day): ([&dyn Arg; 1], [&dyn Arg; 2]) = ([me], [me, &first]);
    let (row, days) = tokio::try_join!(
        ctx.db.one("rmhTubeUserStats.own", counters, &by_me),
        ctx.db.all("rmhTubeWatchDay.own", days, &by_day),
    )?;
    let mut counters = Counters::default();
    let mut paused = false;
    if let Some(row) = &row {
        counters = Counters {
            total_watch_time_minutes: row.try_get(0)?,
            videos_watched: row.try_get(1)?,
            rooms_created: row.try_get(2)?,
            rooms_joined: row.try_get(3)?,
            messages_sent: row.try_get(4)?,
            reactions_used: row.try_get(5)?,
        };
        paused = row.try_get(6)?;
    }
    let days = days.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?)));
    let days = days.collect::<Result<Vec<(String, i32)>, Fail>>()?;
    let filled = (0..30).rev().map(|back| {
        let day = utc_day(now.plus(-back * DAY));
        let minutes = days.iter().filter(|(known, _)| *known == day).map(|(_, minutes)| (*minutes).max(0)).sum();
        WatchDay { day, minutes }
    });
    let days = filled.collect();
    Ok(private(Reply::json(&Stats { counters, paused, days })?))
}

#[derive(Serialize)]
struct Cleared {
    ok: bool,
}

async fn clear_stats(ctx: Ctx, (): ()) -> Result<Json<Cleared>, Fail> {
    let me = &ctx.me()?.id;
    let now = At::now();
    let tx = ctx.db.begin().await?;
    let sql = r#"insert into rmhtube_user_stats ("userId", "clearedAt", "updatedAt") values ($1, $2, $2)
        on conflict ("userId") do update set "totalWatchTimeMinutes" = 0, "videosWatched" = 0, "roomsCreated" = 0,
            "roomsJoined" = 0, "messagesSent" = 0, "reactionsUsed" = 0, "clearedAt" = $2, "updatedAt" = $2"#;
    tx.all("rmhTubeUserStats.clear", sql, &[me, &now]).await?;
    tx.all("rmhTubeWatchDay.clear", r#"delete from rmhtube_watch_day where "userId" = $1"#, &[me]).await?;
    tx.commit().await?;
    Ok(Json(Cleared { ok: true }))
}

struct Pause(bool);

impl Input for Pause {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Pause(object(given.body)?.must("paused", boolean)?))
    }
}

#[derive(Serialize)]
struct Paused {
    paused: bool,
}

async fn pause(ctx: Ctx, Pause(paused): Pause) -> Result<Json<Paused>, Fail> {
    let now = At::now();
    let since = paused.then_some(now);
    let sql = r#"insert into rmhtube_user_stats ("userId", paused, "pausedAt", "updatedAt") values ($1, $2, $3, $4)
        on conflict ("userId") do update set paused = $2, "pausedAt" = $3, "updatedAt" = $4"#;
    ctx.db.all("rmhTubeUserStats.pause", sql, &[&ctx.me()?.id, &paused, &since, &now]).await?;
    Ok(Json(Paused { paused }))
}

#[derive(Serialize)]
struct Subscribed {
    subscribed: bool,
}

#[derive(Serialize)]
struct Full<'a> {
    error: &'a str,
    code: &'a str,
    max: i64,
}

const MOST_SUBSCRIPTIONS: i64 = 200;

fn no_such_host() -> Reply {
    Reply::code(404, "NOT_FOUND", "That doesn't exist (or was removed)")
}

/// Following twice is the same as once. A host who is blocked either way, banned or leaving is not there.
async fn subscribe(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let host = ctx.param("channelId").to_owned();
    if host == *me {
        return Ok(Reply::code(400, "TUBE_SUBSCRIBE_SELF", "You cannot subscribe to yourself"));
    }
    let now = At::now();
    let sql = r#"select 1 from "user" where id = $1 and "deletionScheduledAt" is null
        and ("bannedUntil" is null or "bannedUntil" <= $2)"#;
    if ctx.db.one("user.reachable", sql, &[&host, &now]).await?.is_none() {
        return Ok(no_such_host());
    }
    let sql = r#"select 1 from user_block where ("blockerId" = $1 and "blockedId" = $2)
        or ("blockerId" = $2 and "blockedId" = $1) limit 1"#;
    if ctx.db.one("userBlock.eitherWay", sql, &[me, &host]).await?.is_some() {
        return Ok(no_such_host());
    }
    let tx = ctx.db.begin().await?;
    let key = format!("tube-subscriptions:{me}");
    tx.all("advisory.lock", "select pg_advisory_xact_lock(hashtext($1))", &[&key]).await?;
    let sql = r#"select 1 from rmhtube_subscription where "subscriberId" = $1 and "channelId" = $2"#;
    if tx.one("rmhTubeSubscription.one", sql, &[me, &host]).await?.is_none() {
        let sql = r#"select count(*) from rmhtube_subscription where "subscriberId" = $1"#;
        let row = tx.one("rmhTubeSubscription.count", sql, &[me]).await?;
        let count: i64 = row.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
        if count >= MOST_SUBSCRIPTIONS {
            let full = Full {
                error: "You can subscribe to up to 200 hosts. Unsubscribe from one first",
                code: "TUBE_SUBSCRIBE_LIMIT",
                max: MOST_SUBSCRIPTIONS,
            };
            return Ok(Reply::json(&full)?.status(StatusCode::CONFLICT));
        }
        let sql = r#"insert into rmhtube_subscription (id, "subscriberId", "channelId") values ($1, $2, $3)"#;
        tx.all("rmhTubeSubscription.create", sql, &[&id::cuid(), me, &host]).await?;
    }
    tx.commit().await?;
    Reply::json(&Subscribed { subscribed: true })
}

async fn unsubscribe(ctx: Ctx, (): ()) -> Result<Json<Subscribed>, Fail> {
    let sql = r#"delete from rmhtube_subscription where "subscriberId" = $1 and "channelId" = $2"#;
    ctx.db.all("rmhTubeSubscription.delete", sql, &[&ctx.me()?.id, &ctx.param("channelId")]).await?;
    Ok(Json(Subscribed { subscribed: false }))
}

#[derive(Serialize)]
struct Hosts {
    hosts: Vec<Host>,
}

#[derive(Serialize)]
struct Host {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

/// Whom they follow, newest first, without the gone and the blocked.
async fn subscriptions(ctx: Ctx, (): ()) -> Result<Json<Hosts>, Fail> {
    let sql = r#"select u.id, coalesce(up."displayName", u.name), u.handle from (
            select id, "channelId", "createdAt" from rmhtube_subscription where "subscriberId" = $1
            order by "createdAt" desc, id limit 200) s
        join "user" u on u.id = s."channelId" left join user_profile up on up."userId" = u.id
        where u."deletionScheduledAt" is null and (u."bannedUntil" is null or u."bannedUntil" <= $2)
          and not exists (select 1 from user_block b where (b."blockerId" = $1 and b."blockedId" = u.id)
              or (b."blockedId" = $1 and b."blockerId" = u.id))
        order by s."createdAt" desc, s.id"#;
    let rows = ctx.db.all("rmhTubeSubscription.own", sql, &[&ctx.me()?.id, &At::now()]).await?;
    let hosts = rows.iter().map(|row| Ok(Host { id: row.try_get(0)?, name: row.try_get(1)?, handle: row.try_get(2)? }));
    Ok(Json(Hosts { hosts: hosts.collect::<Result<_, Fail>>()? }))
}

#[derive(Serialize)]
struct Guest {
    id: String,
    name: Option<String>,
    image: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Party {
    room_id: String,
    name: String,
    description: Option<String>,
    scheduled_for: At,
    is_public: bool,
    max_members: i32,
    host: Guest,
    going_count: i64,
    first_going: Vec<Guest>,
    viewer_going: bool,
    viewer_is_host: bool,
    closed: bool,
}

#[derive(Serialize)]
struct Parties {
    parties: Vec<Party>,
}

#[derive(Serialize)]
struct OneParty {
    party: Party,
}

/// The columns of a room `r` with its host, as `party_of` reads them.
const PARTY: &str = r#"r.id, r.name, r.description, r."scheduledFor", r."isPublic", r."maxMembers", r."hostId",
    r."closedAt", h.id, coalesce(hp."displayName", h.name), coalesce(hp."customImage", h.image),
    (select count(*) from rmhtube_room_rsvp c where c."roomId" = r.id)
    from rmhtube_room r join "user" h on h.id = r."hostId" left join user_profile hp on hp."userId" = h.id"#;
const EXPIRE_AFTER: i64 = 3 * 3_600_000;

async fn parties_of(ctx: &Ctx, rows: Vec<Row>) -> Result<Vec<Party>, Fail> {
    let ids = rows.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;
    let viewer = ctx.member().map(|user| user.id.clone());
    let sql = r#"select s."roomId", u.id, coalesce(up."displayName", u.name), coalesce(up."customImage", u.image)
        from unnest($1::text[]) room(id)
        cross join lateral (select * from rmhtube_room_rsvp where "roomId" = room.id
            order by "createdAt", "userId" limit 5) s
        join "user" u on u.id = s."userId" left join user_profile up on up."userId" = u.id
        order by s."createdAt", s."userId""#;
    let mine = r#"select "roomId" from rmhtube_room_rsvp where "userId" = $1 and "roomId" = any($2)"#;
    let firsts = ctx.db.all("rmhTubeRoomRsvp.first", sql, &[&ids]).await?;
    let going: HashSet<String> = match &viewer {
        Some(viewer) => {
            let rows = ctx.db.all("rmhTubeRoomRsvp.mine", mine, &[viewer, &ids]).await?;
            rows.iter().map(|row| row.try_get(0)).collect::<Result<_, _>>()?
        }
        None => HashSet::new(),
    };
    rows.iter()
        .map(|row| {
            let room_id: String = row.try_get(0)?;
            let name: Option<&str> = row.try_get(1)?;
            let host_id: &str = row.try_get(6)?;
            let mut first_going = Vec::new();
            for first in &firsts {
                if first.try_get::<_, &str>(0)? == room_id {
                    first_going.push(Guest {
                        id: first.try_get(1)?,
                        name: first.try_get(2)?,
                        image: first.try_get(3)?,
                    });
                }
            }
            Ok(Party {
                name: name.map(js::trim).filter(|name| !name.is_empty()).unwrap_or("Watch party").to_owned(),
                description: row.try_get(2)?,
                scheduled_for: row.try_get(3)?,
                is_public: row.try_get(4)?,
                max_members: row.try_get(5)?,
                host: Guest { id: row.try_get(8)?, name: row.try_get(9)?, image: row.try_get(10)? },
                going_count: row.try_get(11)?,
                first_going,
                viewer_going: going.contains(&room_id),
                viewer_is_host: viewer.as_deref() == Some(host_id),
                closed: row.try_get::<_, Option<At>>(7)?.is_some(),
                room_id,
            })
        })
        .collect()
}

/// Their own, hosted or going, then the public ones of the week.
async fn parties(ctx: Ctx, (): ()) -> Result<Json<Parties>, Fail> {
    let now = At::now();
    let since = now.plus(-EXPIRE_AFTER);
    let open = r#"r."closedAt" is null and r."moderatedAt" is null and r."scheduledFor" >= $1"#;
    let mut rows = Vec::new();
    if let Some(me) = ctx.member().map(|user| user.id.clone()) {
        let sql = format!(
            r#"select {PARTY} where {open} and (r."hostId" = $2 or exists (select 1 from rmhtube_room_rsvp s
                where s."roomId" = r.id and s."userId" = $2))
            order by r."scheduledFor", r.id limit 30"#
        );
        rows = ctx.db.all("rmhTubeRoom.myParties", &sql, &[&since, &me]).await?;
    }
    let until = now.plus(7 * DAY);
    let sql = format!(
        r#"select {PARTY} where {open} and r."isPublic" and r."scheduledFor" <= $2
        order by r."scheduledFor", r.id limit 30"#
    );
    let public = ctx.db.all("rmhTubeRoom.publicParties", &sql, &[&since, &until]).await?;
    let seen = rows.iter().map(|row| row.try_get(0)).collect::<Result<HashSet<String>, _>>()?;
    for row in public {
        if !seen.contains(row.try_get::<_, &str>(0)?) {
            rows.push(row);
        }
    }
    Ok(Json(Parties { parties: parties_of(&ctx, rows).await? }))
}

/// `refusalResponse`: why, with the line the page translates.
fn refused(status: u16, reason: &str) -> Result<Reply, Fail> {
    #[derive(Serialize)]
    struct Refused<'a> {
        error: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        code: Option<&'a str>,
        reason: &'a str,
    }
    let (error, code) = if reason == "MODERATED" {
        ("A moderator removed this, so it cannot be made public again", Some("CONTENT_REMOVED_BY_MODERATOR"))
    } else {
        ("Request not allowed", None)
    };
    let reply = Reply::json(&Refused { error, code, reason })?;
    Ok(reply.status(StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR)))
}

/// `roomIdFromParams`: six characters, upper-cased the way the hub does.
fn room_id(ctx: &Ctx) -> Option<String> {
    let id = ctx.param("roomId").to_uppercase();
    (id.len() == 6 && id.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())).then_some(id)
}

/// A room that is a party and that no moderator removed.
async fn party_row(ctx: &Ctx, room: &str) -> Result<Option<Party>, Fail> {
    let sql = format!(r#"select {PARTY} where r.id = $1 and r."moderatedAt" is null and r."scheduledFor" is not null"#);
    let rows = ctx.db.all("rmhTubeRoom.party", &sql, &[&room]).await?;
    Ok(parties_of(ctx, rows).await?.pop())
}

async fn party(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let Some(room) = room_id(&ctx) else { return refused(404, "NOT_FOUND") };
    if let Some(party) = party_row(&ctx, &room).await? {
        return Reply::json(&OneParty { party });
    }
    let sql =
        r#"select 1 from rmhtube_room where id = $1 and "moderatedAt" is not null and "scheduledFor" is not null"#;
    match ctx.db.one("rmhTubeRoom.moderated", sql, &[&room]).await? {
        Some(_) => refused(409, "MODERATED"),
        None => refused(404, "NOT_FOUND"),
    }
}

async fn going(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    set_going(ctx, true).await
}

async fn not_going(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    set_going(ctx, false).await
}

/// Reminders already past are stamped, so that a late answer is not told "now".
async fn set_going(ctx: Ctx, going: bool) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some(room) = room_id(&ctx) else { return refused(404, "NOT_FOUND") };
    let now = At::now();
    let sql = r#"select "scheduledFor", "moderatedAt", "closedAt" from rmhtube_room where id = $1"#;
    let row = ctx.db.one("rmhTubeRoom.byId", sql, &[&room]).await?;
    let Some(row) = row else { return refused(404, "NOT_FOUND") };
    let (start, moderated, closed): (Option<At>, Option<At>, Option<At>) =
        (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
    let Some(start) = start.filter(|_| moderated.is_none()) else { return refused(404, "NOT_FOUND") };
    if closed.is_some() || start.plus(EXPIRE_AFTER) <= now {
        return refused(409, "CLOSED");
    }
    if going {
        let reminded = (now >= start.plus(-15 * 60_000)).then_some(now);
        let started = (now >= start).then_some(now);
        let sql = r#"insert into rmhtube_room_rsvp ("roomId", "userId", "remindedAt", "startedNotifiedAt")
            values ($1, $2, $3, $4) on conflict do nothing"#;
        ctx.db.all("rmhTubeRoomRsvp.create", sql, &[&room, me, &reminded, &started]).await?;
    } else {
        let sql = r#"delete from rmhtube_room_rsvp where "roomId" = $1 and "userId" = $2"#;
        ctx.db.all("rmhTubeRoomRsvp.delete", sql, &[&room, me]).await?;
    }
    let sql = format!(r#"select {PARTY} where r.id = $1"#);
    let rows = ctx.db.all("rmhTubeRoom.afterRsvp", &sql, &[&room]).await?;
    match parties_of(&ctx, rows).await?.pop() {
        Some(party) => Reply::json(&OneParty { party }),
        None => refused(404, "NOT_FOUND"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_video_is_kept_under_its_address_without_the_fragment() {
        assert_eq!(media_url(" https://x.test/a?b=1#c ").as_deref(), Some("https://x.test/a?b=1"));
        assert_eq!(media_url("not one"), None);
        assert_eq!(media_url(&format!("https://x.test/{}", "a".repeat(2048))), None);
    }
}
