//! What a Discord Activity asks beside its token: the day's progress and the vibe launched into a channel
//! (`app/routes/api/discord/daily-progress.ts`, `lib/rmhvibe/api/discord.vibe-launch.server.ts`). Scores, the embed and
//! the race lobby (which lives in Node's memory) stay Node's.

use bytes::Bytes;
use http::Method;
use serde::Serialize;

use crate::days;
use crate::db::Upsert;
use crate::discord;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, LIVE_LIST, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{At, Json};
use crate::limit::{Limit, READ};
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    const LOOK: Limit = Limit::new("daily-progress-get", 60.0, 60_000);
    const SAVE: Limit = Limit::new("daily-progress", 120.0, 60_000);
    const PATH: &str = "/api/discord/daily-progress";
    vec![
        endpoint(Method::GET, PATH, progress).for_whom(Who::Unasked).limit(LOOK),
        endpoint(Method::POST, PATH, save).for_whom(Who::Unasked).limit(SAVE).own_body(),
        endpoint(Method::GET, "/api/discord/vibe-launch", launch)
            .for_whom(Who::Unasked)
            .limit(READ)
            .cached(LIVE_LIST)
            .not_micro(),
    ]
}

async fn discord_id(ctx: &Ctx, sent: Option<&str>) -> Option<String> {
    let token = discord::bearer_token(&ctx.headers).or_else(|| sent.filter(|s| !s.is_empty()).map(str::to_owned))?;
    let identity = discord::verify_activity_token(&ctx.limiter, &token, &ctx.ip()).await?;
    Some(identity.discord_id)
}

fn no_token() -> Result<Reply, Fail> {
    Ok(Reply::error(401, "Invalid or missing Discord token"))
}

struct Day(String);

impl Input for Day {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let day = given.query.last("dateKey").filter(|day| days::is_shaped(day)).ok_or(Invalid::Query)?;
        Ok(Day(day.to_owned()))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    moves: i32,
    grid_json: Option<String>,
    completed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    rating_label: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rating_emoji: Option<Option<String>>,
}

async fn progress(ctx: Ctx, Day(day): Day) -> Result<Reply, Fail> {
    let Some(member) = discord_id(&ctx, None).await else { return no_token() };
    let found = async {
        let sql = r#"select moves, "gridJson", completed, "ratingLabel", "ratingEmoji" from discord_daily_progress
            where "discordId" = $1 and "dateKey" = $2"#;
        let Some(row) = ctx.db.one("discordDailyProgress.one", sql, &[&member, &day]).await? else {
            return Ok(None);
        };
        Ok::<_, Fail>(Some(Progress {
            moves: row.try_get(0)?,
            grid_json: Some(row.try_get(1)?),
            completed: row.try_get(2)?,
            rating_label: Some(row.try_get(3)?),
            rating_emoji: Some(row.try_get(4)?),
        }))
    };
    let none = Progress { moves: 0, grid_json: None, completed: false, rating_label: None, rating_emoji: None };
    let found = found.await.unwrap_or_else(|error| {
        eprintln!("[api] daily progress: {error:?}");
        None
    });
    Reply::json(&found.unwrap_or(none))
}

/// The body unread: what is no JSON is this handler's own 500.
struct Raw(Bytes);

impl Input for Raw {
    const BODY: bool = true;
    const RAW: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Raw(given.raw.clone()))
    }
}

#[derive(Serialize)]
struct Saved {
    success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    skipped: Option<&'static str>,
}

async fn save(ctx: Ctx, Raw(raw): Raw) -> Result<Reply, Fail> {
    let broken = || Ok(Reply::error(500, "Internal Server Error"));
    let body = Json::parse(String::from_utf8_lossy(&raw).as_bytes()).filter(|body| !body.is_null());
    let Some(body) = body else { return broken() };
    let Some(member) = discord_id(&ctx, body.get("accessToken").and_then(Json::as_str)).await else {
        return no_token();
    };
    match write(&ctx, &member, &body).await {
        Ok(reply) => Ok(reply),
        Err(error) => {
            eprintln!("[api] daily progress: {error:?}");
            broken()
        }
    }
}

fn truthy(value: &Json) -> bool {
    match value {
        Json::Null => false,
        Json::Bool(value) => *value,
        Json::Number(value) => *value != 0.0 && !value.is_nan(),
        Json::String(text) => !text.is_empty(),
        Json::Array(_) | Json::Object(_) => true,
    }
}

async fn write(ctx: &Ctx, member: &str, body: &Json) -> Result<Reply, Fail> {
    let day = body.get("dateKey").filter(|day| truthy(day));
    let (Some(day), Some(moves)) = (day, body.get("moves").and_then(Json::as_f64)) else {
        return Ok(Reply::error(400, "Missing required fields"));
    };
    let wrong = |field: &str| Fail::broke(format_args!("daily progress: {field} of the wrong kind"));
    let day = day.as_str().ok_or_else(|| wrong("dateKey"))?.to_owned();
    let sql = r#"select moves, completed from discord_daily_progress where "discordId" = $1 and "dateKey" = $2"#;
    if let Some(row) = ctx.db.one("discordDailyProgress.kept", sql, &[&member, &day]).await? {
        if row.try_get(1)? {
            return Reply::json(&Saved { success: true, skipped: Some("already-completed") });
        }
        if moves < f64::from(row.try_get::<_, i32>(0)?) {
            return Reply::json(&Saved { success: true, skipped: Some("stale") });
        }
    }
    let grid = match body.get("gridJson") {
        None | Some(Json::Null) => "[]".to_owned(),
        Some(value) => value.as_str().ok_or_else(|| wrong("gridJson"))?.to_owned(),
    };
    let completed = match body.get("completed") {
        None | Some(Json::Null) => false,
        Some(value) => value.as_bool().ok_or_else(|| wrong("completed"))?,
    };
    if moves.fract() != 0.0 || moves < f64::from(i32::MIN) || moves > f64::from(i32::MAX) {
        return Err(wrong("moves"));
    }
    let now = At::now();
    let mut row = Upsert::new();
    row.new_only("id", id::cuid())
        .new_only("discordId", member.to_owned())
        .new_only("dateKey", day)
        .set("gridJson", grid)
        .set("moves", moves as i32)
        .set("completed", completed)
        .set("updatedAt", now);
    if completed {
        for field in ["ratingLabel", "ratingEmoji"] {
            let value = match body.get(field) {
                None => continue,
                Some(Json::Null) => None,
                Some(value) => Some(value.as_str().ok_or_else(|| wrong(field))?.to_owned()),
            };
            row.set(field, value);
        }
    }
    row.run(&ctx.db, "discordDailyProgress.upsert", "discord_daily_progress", r#""discordId", "dateKey""#, "id")
        .await?;
    Reply::json(&Saved { success: true, skipped: None })
}

struct Channel(String);

impl Input for Channel {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let digits = |id: &&str| (1..=32).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit());
        Ok(Channel(given.query.last("channelId").filter(digits).ok_or(Invalid::Query)?.to_owned()))
    }
}

#[derive(Serialize)]
struct Launched {
    slug: Option<String>,
}

async fn launch(ctx: Ctx, Channel(channel): Channel) -> Result<Reply, Fail> {
    let since = At::now().plus(-30 * 60_000);
    let sql = r#"select slug from discord_vibe_launch where "channelId" = $1 and "createdAt" >= $2
        order by "createdAt" desc limit 1"#;
    let row = ctx.db.one("discordVibeLaunch.latest", sql, &[&channel, &since]).await?;
    Reply::json(&Launched { slug: row.map(|row| row.try_get(0)).transpose()? })
}
