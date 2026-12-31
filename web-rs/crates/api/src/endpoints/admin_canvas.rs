//! The desk's side of the shared canvas (`lib/canvas/canvas.server.ts`): its events, a new one, and taking one away.

use http::{Method, StatusCode};
use serde::Serialize;

use super::saves::is_datetime;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::At;
use crate::limit::{READ, WRITE};
use crate::reply::Reply;
use crate::valid::{No, integer, object, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/canvas", list).limit(READ),
        endpoint(Method::POST, "/api/admin/canvas", create).limit(WRITE),
        endpoint(Method::DELETE, "/api/admin/canvas/$id", delete).limit(WRITE),
    ]
    .into_iter()
    .map(|endpoint| endpoint.for_whom(Who::Admin))
    .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    id: String,
    title: String,
    width: i32,
    height: i32,
    cooldown_sec: i32,
    starts_at: At,
    ends_at: At,
    phase: &'static str,
    /// When a reader may place again, which the desk's list never says.
    next_at: Option<At>,
    placements: i64,
}

#[derive(Serialize)]
struct Events {
    events: Vec<Event>,
}

async fn list(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select e.id, e.title, e.width, e.height, e."cooldownSec", e."startsAt", e."endsAt",
        (select count(*) from canvas_placement p where p."eventId" = e.id)
        from canvas_event e order by e."startsAt" desc, e.id limit 30"#;
    let now = At::now();
    let mut events = Vec::new();
    for row in ctx.db.all("canvasEvent.list", sql, &[]).await? {
        let starts_at: At = row.try_get(5)?;
        let ends_at: At = row.try_get(6)?;
        let phase = if now < starts_at {
            "upcoming"
        } else if now < ends_at {
            "live"
        } else {
            "ended"
        };
        events.push(Event {
            id: row.try_get(0)?,
            title: row.try_get(1)?,
            width: row.try_get(2)?,
            height: row.try_get(3)?,
            cooldown_sec: row.try_get(4)?,
            starts_at,
            ends_at,
            phase,
            next_at: None,
            placements: row.try_get(7)?,
        });
    }
    Reply::json(&Events { events })
}

struct NewEvent {
    title: String,
    size: i32,
    cooldown_minutes: i32,
    starts_at: At,
    ends_at: At,
}

impl Input for NewEvent {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let size = fields.must("size", integer(64..=256))?;
        if ![64, 128, 256].contains(&size) {
            return Err(Invalid::Body);
        }
        let moment = |name| {
            fields.must(name, |value| value.as_str().filter(|text| is_datetime(text)).and_then(At::parse).ok_or(No))
        };
        let new = NewEvent {
            title: fields.must("title", trimmed(1..=80))?.to_owned(),
            size: size as i32,
            cooldown_minutes: fields.must("cooldownMinutes", integer(1..=120))? as i32,
            starts_at: moment("startsAt")?,
            ends_at: moment("endsAt")?,
        };
        if new.ends_at <= new.starts_at {
            return Err(Invalid::Body);
        }
        Ok(new)
    }
}

#[derive(Serialize)]
struct Made {
    id: String,
}

async fn create(ctx: Ctx, new: NewEvent) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    if new.ends_at <= At::now() {
        return Ok(Reply::error(400, "End must be in the future"));
    }
    let sql = r#"select exists (select 1 from canvas_event where "startsAt" < $1 and "endsAt" > $2)"#;
    let clash = ctx.db.one("canvasEvent.overlapping", sql, &[&new.ends_at, &new.starts_at]).await?;
    if clash.map(|row| row.try_get::<_, bool>(0)).transpose()?.unwrap_or(false) {
        return Ok(Reply::error(409, "Overlaps another canvas event"));
    }
    let id = id::cuid();
    let cooldown = new.cooldown_minutes * 60;
    // One byte for each cell, all of them blank.
    let sql = r#"insert into canvas_event (id, title, width, height, "cooldownSec", "startsAt", "endsAt", state,
        "createdById") values ($1, $2, $3, $3, $4, $5, $6, decode(repeat('00', $3 * $3), 'hex'), $7)"#;
    let args =
        [&id as _, &new.title as _, &new.size as _, &cooldown as _, &new.starts_at as _, &new.ends_at as _, me as _];
    ctx.db.all("canvasEvent.create", sql, &args).await?;
    Ok(Reply::json(&Made { id })?.status(StatusCode::CREATED))
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn delete(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = "delete from canvas_event where id = $1 returning id";
    if ctx.db.all("canvasEvent.delete", sql, &[&ctx.param("id")]).await?.is_empty() {
        return Ok(Reply::error(404, "Not found"));
    }
    Reply::json(&Done { ok: true })
}
