//! Reading a pixel canvas's board and a finished one's history (`lib/canvas/canvas.server.ts`). Placing a pixel, the
//! viewer's cooldown with the palette, and the stream stay with Node.

use http::{HeaderValue, Method, StatusCode, header};
use serde::Serialize;

use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::limit::READ;
use crate::reply::Reply;

/// How many placements a page of the history holds.
const LOG_PAGE: i64 = 50_000;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/canvas/state", state).for_whom(Who::Unasked).limit(READ),
        endpoint(Method::GET, "/api/canvas/log", log).for_whom(Who::Unasked).limit(READ),
    ]
}

struct Board(String);

impl Input for Board {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Board(given.query.text("id", 1..=40)?.ok_or(Invalid::Query)?.to_owned()))
    }
}

/// One byte, the place in the palette, for each pixel.
async fn state(ctx: Ctx, Board(id): Board) -> Result<Reply, Fail> {
    let sql = "select state from canvas_event where id = $1";
    let row = ctx.db.one("canvasEvent.state", sql, &[&id]).await?;
    let Some(row) = row else { return Err(Reply::error(404, "Canvas not found").into()) };
    let state: Vec<u8> = row.try_get(0)?;
    let mut reply = Reply { status: StatusCode::OK, headers: Default::default(), body: state.into(), stream: None };
    reply.headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/octet-stream"));
    Ok(reply.header(header::CACHE_CONTROL, "no-store"))
}

struct Page {
    id: String,
    after: i64,
}

impl Input for Page {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let after = given.query.integer("after", 0..=i64::MAX);
        let Board(id) = Board::read(given)?;
        let after = after?.unwrap_or(0);
        Ok(Page { id, after })
    }
}

#[derive(Serialize)]
struct Log {
    width: i32,
    height: i32,
    cells: Vec<i64>,
    last: i64,
    done: bool,
}

/// Every pixel of a finished canvas in the order it was placed: `(y * width + x) * 16 + colour`.
async fn log(ctx: Ctx, Page { id, after }: Page) -> Result<Reply, Fail> {
    let none = || Fail::from(Reply::error(404, "No replay available"));
    let sql = r#"select width, height, "startsAt", "endsAt" from canvas_event where id = $1"#;
    let row = ctx.db.one("canvasEvent.meta", sql, &[&id]).await?.ok_or_else(none)?;
    let (width, height): (i32, i32) = (row.try_get(0)?, row.try_get(1)?);
    let (starts, ends): (At, At) = (row.try_get(2)?, row.try_get(3)?);
    let now = At::now().0;
    if now < starts.0 || now < ends.0 {
        return Err(none());
    }
    // The column is a 4-byte number: a larger `after` is an error of the database's, as in Node.
    if after > i64::from(i32::MAX) {
        return Err(Fail::broke("`after` is out of range"));
    }
    let sql = r#"select id, x::int, y::int, color::int from canvas_placement where "eventId" = $1 and id > $2 order by id limit $3"#;
    let args: [&dyn Arg; 3] = [&id, &after, &LOG_PAGE];
    let rows = ctx.db.all("canvasPlacement.log", sql, &args).await?;
    let mut cells = Vec::with_capacity(rows.len());
    let mut last = after;
    for row in &rows {
        let (at, x, y, color): (i32, i32, i32, i32) =
            (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?, row.try_get(3)?);
        cells.push((i64::from(y) * i64::from(width) + i64::from(x)) * 16 + i64::from(color));
        last = at.into();
    }
    let done = (rows.len() as i64) < LOG_PAGE;
    let reply = Reply::json(&Log { width, height, cells, last, done })?;
    Ok(reply.header(header::CACHE_CONTROL, "public, max-age=3600"))
}
