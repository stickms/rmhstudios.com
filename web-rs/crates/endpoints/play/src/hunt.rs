//! The hunt across the site (`lib/delight/hunt.server.ts`): a member sees only the clue they are on, and no answer
//! leaves the server. Taking an answer is Node's: the last one grants an achievement, which pays and tells.

use http::{Method, header};
use serde::Serialize;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js;
use crate::limit::READ;
use crate::people::{self, Person};
use crate::reply::Reply;
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/hunt", state).limit(READ),
        endpoint(Method::GET, "/api/hunt/marker", marker).limit(READ),
    ]
}

struct Hunt {
    id: String,
    title: String,
    clues: i64,
}

async fn active(ctx: &Ctx) -> Result<Option<Hunt>, Fail> {
    let sql = r#"select h.id, h.title, (select count(*) from hunt_clue c where c."huntId" = h.id) from hunt h
        where h.active limit 1"#;
    let row = ctx.db.one("hunt.active", sql, &[]).await?;
    row.map(|row| Ok(Hunt { id: row.try_get(0)?, title: row.try_get(1)?, clues: row.try_get(2)? })).transpose()
}

#[derive(Serialize)]
struct Answer {
    state: Option<State>,
    board: Option<Board>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct State {
    hunt_id: String,
    title: String,
    total: i64,
    solved: i32,
    finished: bool,
    duration_ms: Option<i32>,
    hint: Option<String>,
    position: Option<i32>,
}

#[derive(Serialize)]
struct Board {
    title: String,
    rows: Vec<Finisher>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Finisher {
    duration_ms: Option<i32>,
    user: Person,
}

fn private<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

/// `getHuntState`, whose first look starts the member's clock.
async fn progress(ctx: &Ctx, hunt: &Hunt, me: &str) -> Result<State, Fail> {
    let read = r#"select solved, "finishedAt" is not null, "durationMs" from hunt_progress
        where "huntId" = $1 and "userId" = $2"#;
    let mut row = ctx.db.one("huntProgress.own", read, &[&hunt.id, &me]).await?;
    if row.is_none() {
        let sql = r#"insert into hunt_progress (id, "huntId", "userId") values ($1, $2, $3)
            on conflict ("huntId", "userId") do nothing"#;
        ctx.db.all("huntProgress.start", sql, &[&id::cuid(), &hunt.id, &me]).await?;
        row = ctx.db.one("huntProgress.own", read, &[&hunt.id, &me]).await?;
    }
    let row = row.ok_or_else(|| Fail::broke("no progress was made"))?;
    let (solved, finished): (i32, bool) = (row.try_get(0)?, row.try_get(1)?);
    let clue = if finished {
        None
    } else {
        let sql = r#"select hint, position from hunt_clue where "huntId" = $1 and position = $2"#;
        ctx.db.one("huntClue.hint", sql, &[&hunt.id, &(solved + 1)]).await?
    };
    let (hint, position) = match clue {
        Some(clue) => (Some(clue.try_get(0)?), Some(clue.try_get(1)?)),
        None => (None, None),
    };
    Ok(State {
        hunt_id: hunt.id.clone(),
        title: hunt.title.clone(),
        total: hunt.clues,
        solved,
        finished,
        duration_ms: row.try_get(2)?,
        hint,
        position,
    })
}

/// `huntLeaderboard`: those who hide from boards are left out before the cut.
async fn board(ctx: &Ctx) -> Result<Option<Board>, Fail> {
    let Some(hunt) = active(ctx).await? else { return Ok(None) };
    let hidden = visible::hidden_from_boards(ctx).await?;
    let mut sql = Sql::new(&format!(
        r#"select p."durationMs", {} from hunt_progress p join "user" u on u.id = p."userId"
            left join user_profile up on up."userId" = u.id"#,
        people::COLUMNS
    ));
    let of = sql.arg(hunt.id);
    sql.push(&format!(r#" where p."huntId" = {of} and p."durationMs" is not null"#));
    visible::not_by(&mut sql, "p", (*hidden).clone());
    sql.push(r#" order by p."durationMs" asc, p.id asc limit 25"#);
    let rows = sql.all(&ctx.db, "huntProgress.fastest").await?;
    let rows = rows.iter().map(|row| Ok(Finisher { duration_ms: row.try_get(0)?, user: Person::read(ctx, row, 1)? }));
    Ok(Some(Board { title: hunt.title, rows: rows.collect::<Result<_, Fail>>()? }))
}

async fn state(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some(hunt) = active(&ctx).await? else { return private(&Answer { state: None, board: None }) };
    let state = progress(&ctx, &hunt, me).await?;
    private(&Answer { state: Some(state), board: board(&ctx).await? })
}

/// `sitePathSchema`: an absolute path of this site.
struct Path(String);

impl Input for Path {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let path = given.query.last("path").map(js::trim).ok_or(Invalid::Query)?;
        let fits = |byte: u8| byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte);
        let is_path = path.len() <= 200 && path.starts_with('/') && !path.starts_with("//") && path.bytes().all(fits);
        if is_path { Ok(Path(path.to_owned())) } else { Err(Invalid::Query) }
    }
}

#[derive(Serialize)]
struct Marked {
    marker: Option<Marker>,
}

#[derive(Serialize)]
struct Marker {
    text: String,
}

/// `markerFor`: the clue's text, only on the page that hides the one the member is on.
async fn marker(ctx: Ctx, Path(path): Path) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select c."clueText" from hunt h
        join hunt_progress p on p."huntId" = h.id and p."userId" = $1 and p."finishedAt" is null
        join hunt_clue c on c."huntId" = h.id and c.position = p.solved + 1 and c."hiddenPath" = $2
        where h.id = $3"#;
    let marker = match active(&ctx).await? {
        None => None,
        Some(hunt) => {
            let row = ctx.db.one("huntClue.marker", sql, &[me, &path, &hunt.id]).await?;
            row.map(|row| Ok::<_, Fail>(Marker { text: row.try_get(0)? })).transpose()?
        }
    };
    private(&Marked { marker })
}
