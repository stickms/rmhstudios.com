//! The pixel canvas (`lib/canvas/canvas.server.ts`). The stream of placed pixels (`/api/canvas/stream`) is Node's: what
//! is placed here reaches it over the same channel of Redis.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use http::{HeaderMap, Method, StatusCode, header};
use serde::Serialize;

use crate::App;
use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, MAX_SAFE_INTEGER};
use crate::limit::{Limit, READ};
use crate::reply::Reply;
use crate::valid;

const PLACE: Limit = Limit::new("canvas-place", 20.0, 60_000);
const LOG_PAGE: usize = 50_000;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/canvas", current).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/canvas/state", state).for_whom(Who::Unasked).limit(READ),
        endpoint(Method::GET, "/api/canvas/log", log).for_whom(Who::Unasked).limit(READ),
        endpoint(Method::POST, "/api/canvas/place", place).limit(PLACE),
    ]
}

struct Event {
    id: String,
    title: String,
    width: i32,
    height: i32,
    cooldown_sec: i32,
    starts_at: At,
    ends_at: At,
}

const EVENT: &str = r#"id, title, width, height, "cooldownSec", "startsAt", "endsAt""#;

impl Event {
    fn read(row: &tokio_postgres::Row) -> Result<Event, Fail> {
        Ok(Event {
            id: row.try_get(0)?,
            title: row.try_get(1)?,
            width: row.try_get(2)?,
            height: row.try_get(3)?,
            cooldown_sec: row.try_get(4)?,
            starts_at: row.try_get(5)?,
            ends_at: row.try_get(6)?,
        })
    }

    /// `phaseOf`.
    fn phase(&self, now: At) -> &'static str {
        if now < self.starts_at {
            "upcoming"
        } else if now < self.ends_at {
            "live"
        } else {
            "ended"
        }
    }

    fn view(&self, next_at: Option<At>) -> View<'_> {
        let now = At::now();
        View {
            id: &self.id,
            title: &self.title,
            width: self.width,
            height: self.height,
            cooldown_sec: self.cooldown_sec,
            starts_at: self.starts_at,
            ends_at: self.ends_at,
            phase: self.phase(now),
            next_at: next_at.filter(|next| *next > now),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct View<'a> {
    id: &'a str,
    title: &'a str,
    width: i32,
    height: i32,
    cooldown_sec: i32,
    starts_at: At,
    ends_at: At,
    phase: &'static str,
    next_at: Option<At>,
}

async fn first(app: &App, rest: &str, args: &[&dyn Arg]) -> Result<Option<Event>, Fail> {
    let sql = format!("select {EVENT} from canvas_event {rest}");
    app.db.one("canvasEvent.first", &sql, args).await?.as_ref().map(Event::read).transpose()
}

async fn by_id(app: &App, id: &str) -> Result<Option<Event>, Fail> {
    first(app, "where id = $1", &[&id]).await
}

async fn placed_at(app: &App, event: &str, member: &str) -> Result<Option<At>, Fail> {
    let sql = r#"select "lastPlacedAt" from canvas_cooldown where "eventId" = $1 and "userId" = $2"#;
    let row = app.db.one("canvasCooldown.one", sql, &[&event, &member]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?)
}

async fn current(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let now = At::now();
    let mut event = first(&ctx, r#"where "startsAt" <= $1 and "endsAt" > $1 limit 1"#, &[&now]).await?;
    if event.is_none() {
        event = first(&ctx, r#"where "startsAt" > $1 order by "startsAt" limit 1"#, &[&now]).await?;
    }
    if event.is_none() {
        event = first(&ctx, r#"order by "endsAt" desc limit 1"#, &[]).await?;
    }
    let shown = event.as_ref().map(|event| event.id.clone());
    let sql = format!(
        r#"select {EVENT} from canvas_event where "endsAt" <= $1 and ($2::text is null or id <> $2)
        order by "endsAt" desc, id limit 5"#
    );
    let rows = ctx.db.all("canvasEvent.past", &sql, &[&now, &shown]).await?;
    let past = rows.iter().map(Event::read).collect::<Result<Vec<_>, _>>()?;
    let past: Vec<View<'_>> = past.iter().map(|event| event.view(None)).collect();

    #[derive(Serialize)]
    struct Current<'a> {
        event: Option<View<'a>>,
        past: Vec<View<'a>>,
    }
    let next_at = match (&event, ctx.member()) {
        (Some(event), Some(member)) => {
            placed_at(&ctx, &event.id, &member.id).await?.map(|last| last.plus(i64::from(event.cooldown_sec) * 1000))
        }
        _ => None,
    };
    let answer = Current { event: event.as_ref().map(|event| event.view(next_at)), past };
    Ok(Reply::json(&answer)?.header(header::CACHE_CONTROL, "private, no-store"))
}

/// `canvasEventQuery`, `canvasLogQuery`.
struct Which<const AFTER: bool> {
    id: String,
    after: i64,
}

impl<const AFTER: bool> Input for Which<AFTER> {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let id = given.query.text("id", 1..=40)?.ok_or(Invalid::Query)?.to_owned();
        let after = if AFTER { given.query.integer("after", 0..=MAX_SAFE_INTEGER)? } else { None };
        Ok(Which { id, after: after.unwrap_or(0) })
    }
}

async fn state(ctx: Ctx, which: Which<false>) -> Result<Reply, Fail> {
    let sql = "select state from canvas_event where id = $1";
    let Some(row) = ctx.db.one("canvasEvent.state", sql, &[&which.id]).await? else {
        return Ok(Reply::error(404, "Canvas not found"));
    };
    let board: Vec<u8> = row.try_get(0)?;
    let reply = Reply { status: StatusCode::OK, headers: HeaderMap::new(), body: Bytes::from(board), stream: None };
    Ok(reply.header(header::CONTENT_TYPE, "application/octet-stream").header(header::CACHE_CONTROL, "no-store"))
}

async fn log(ctx: Ctx, which: Which<true>) -> Result<Reply, Fail> {
    let event = by_id(&ctx, &which.id).await?.filter(|event| event.phase(At::now()) == "ended");
    let Some(event) = event else { return Ok(Reply::error(404, "No replay available")) };
    // A number past what the column holds is refused by the database, and so a 500, in Node too.
    let after = i32::try_from(which.after).map_err(Fail::broke)?;
    let sql = r#"select id, x::int4, y::int4, color::int4 from canvas_placement where "eventId" = $1 and id > $2
        order by id limit 50000"#;
    let rows = ctx.db.all("canvasPlacement.log", sql, &[&which.id, &after]).await?;
    let mut cells = Vec::with_capacity(rows.len());
    let mut last = i64::from(after);
    for row in &rows {
        let (id, x, y, color): (i32, i32, i32, i32) =
            (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?, row.try_get(3)?);
        cells.push((i64::from(y) * i64::from(event.width) + i64::from(x)) * 16 + i64::from(color));
        last = i64::from(id);
    }

    #[derive(Serialize)]
    struct Log {
        width: i32,
        height: i32,
        cells: Vec<i64>,
        last: i64,
        done: bool,
    }
    let log = Log { width: event.width, height: event.height, cells, last, done: rows.len() < LOG_PAGE };
    Ok(Reply::json(&log)?.header(header::CACHE_CONTROL, "public, max-age=3600"))
}

/// `placePixelSchema`.
struct Pixel {
    event: String,
    x: i32,
    y: i32,
    color: i32,
}

impl Input for Pixel {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = valid::object(given.body)?;
        let number = |name, most| body.must(name, valid::integer(0..=most));
        Ok(Pixel {
            event: body.must("eventId", valid::text(1..=40))?.to_owned(),
            x: number("x", 255)? as i32,
            y: number("y", 255)? as i32,
            color: number("color", 15)? as i32,
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Waiting {
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_at: Option<At>,
}

async fn place(ctx: Ctx, pixel: Pixel) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some(event) = by_id(&ctx, &pixel.event).await? else { return Ok(Reply::error(404, "Canvas not found")) };
    if event.phase(At::now()) != "live" {
        return Ok(Reply::error(409, "This canvas is not open"));
    }
    if pixel.x >= event.width || pixel.y >= event.height {
        return Ok(Reply::error(400, "Out of bounds"));
    }
    let now = At::now();
    let cooldown = i64::from(event.cooldown_sec) * 1000;
    let (threshold, next_at) = (now.plus(-cooldown), now.plus(cooldown));
    let position = pixel.y * event.width + pixel.x + 1;

    // The one row of this member for this canvas is what lets one of two requests at once through.
    let tx = ctx.db.begin().await?;
    let gate = r#"insert into canvas_cooldown ("eventId", "userId", "lastPlacedAt") values ($1, $2, $3)
        on conflict ("eventId", "userId") do update set "lastPlacedAt" = $3
        where canvas_cooldown."lastPlacedAt" <= $4 returning "userId""#;
    if tx.one("canvasCooldown.gate", gate, &[&event.id, me, &now, &threshold]).await?.is_none() {
        drop(tx);
        let wait = placed_at(&ctx, &event.id, me).await?.map(|last| last.plus(cooldown));
        let answer = Waiting { error: Some("Wait for your cooldown"), next_at: wait };
        return Ok(Reply::json(&answer)?.status(StatusCode::TOO_MANY_REQUESTS));
    }
    let paint = "update canvas_event set state = overlay(state placing substr(int4send($1), 4, 1) from $2 for 1)
        where id = $3";
    tx.all("canvasEvent.paint", paint, &[&pixel.color, &position, &event.id]).await?;
    let placement = r#"insert into canvas_placement ("eventId", "userId", x, y, color) values ($1, $2, $3, $4, $5)"#;
    tx.all("canvasPlacement.create", placement, &[&event.id, me, &pixel.x, &pixel.y, &pixel.color]).await?;
    tx.commit().await?;
    queue_pixel(&ctx.app, &event.id, (pixel.x, pixel.y, pixel.color));
    Reply::json(&Waiting { error: None, next_at: Some(next_at) })
}

type Placed = (i32, i32, i32);

static PENDING: LazyLock<Mutex<HashMap<String, Vec<Placed>>>> = LazyLock::new(Mutex::default);

/// `queuePixel`: what is placed within a quarter of a second goes out as one message, on the channel the streams of
/// both servers' readers listen to.
fn queue_pixel(app: &Arc<App>, event: &str, pixel: Placed) {
    let mut pending = PENDING.lock().unwrap_or_else(PoisonError::into_inner);
    let waiting = pending.entry(event.to_owned()).or_default();
    let first = waiting.is_empty();
    waiting.push(pixel);
    drop(pending);
    if !first {
        return;
    }
    let (app, event) = (app.clone(), event.to_owned());
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(250)).await;
        let pixels = PENDING.lock().unwrap_or_else(PoisonError::into_inner).remove(&event);
        #[derive(Serialize)]
        struct Batch {
            pixels: Vec<Placed>,
        }
        if let (Some(redis), Some(pixels)) = (&app.redis, pixels)
            && let Ok(message) = js::stringify(&Batch { pixels })
        {
            redis.publish(&format!("rt:canvas:{event}"), &message).await;
        }
    });
}
