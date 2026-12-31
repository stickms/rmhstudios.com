//! Member-made Lights Out boards (`lib/lights-out/boards.server.ts`, `boards.ts`, `solve.ts`). A count of moves is
//! only ever that of presses replayed here on the stored cells, and a board's optimum is the exact solver's.

use http::{Method, StatusCode, header};
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{At, DAY, Json as Any};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::Reply;
use crate::valid::{No, array, integer, object, one_of, text, trimmed};
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/lights-out/b", list).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/lights-out/b", create).limit(WRITE),
        endpoint(Method::GET, "/api/lights-out/b/$id", board).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::DELETE, "/api/lights-out/b/$id", delete).limit(WRITE),
        endpoint(Method::POST, "/api/lights-out/b/$id/play", play).limit(Limit::new(
            "lights-out-board-play",
            60.0,
            60_000,
        )),
        endpoint(Method::POST, "/api/lights-out/b/$id/solve", solve).limit(Limit::new(
            "lights-out-board-solve",
            30.0,
            60_000,
        )),
    ]
}

/// `PAGE_SIZE`, `MIN_BOARD_MOVES`, `MAX_BOARDS_PER_DAY`, `MAX_BOARDS_PER_MEMBER` and `MAX_PRESSES`.
const PAGE_SIZE: usize = 25;
const MIN_MOVES: usize = 3;
const MOST_A_DAY: i64 = 10;
const MOST_IN_ALL: i64 = 200;
const MOST_PRESSES: usize = 2000;

/// The daily's masked shapes by their labels (`SHAPES`), and its triangles.
const MASKS: [(&str, &[&str]); 8] = [
    ("◇ Diamond", &["..#..", ".###.", "#####", ".###.", "..#.."]),
    ("✚ Plus", &["..#..", "..#..", "#####", "..#..", "..#.."]),
    ("H-Shape", &["#.#", "#.#", "###", "#.#", "#.#"]),
    ("◻ Ring", &["####", "#..#", "#..#", "####"]),
    ("↑ Arrow", &["..#..", ".###.", "#####", "..#..", "..#.."]),
    ("U-Shape", &["#.#", "#.#", "#.#", "###"]),
    ("⦿ Butterfly", &["#...#", "##.##", "..#..", "##.##", "#...#"]),
    ("T-Shape", &["#####", "..#..", "..#..", "..#.."]),
];
const TRIANGLES: [i64; 2] = [4, 5];

#[derive(Clone, Copy)]
enum Shape {
    Rect(i64, i64),
    Triangle(i64),
    Custom(&'static str, &'static [&'static str]),
}

/// What an untrusted value says of a shape.
#[derive(Default)]
struct Claimed<'a> {
    kind: Option<&'a str>,
    rows: Option<i64>,
    cols: Option<i64>,
    size: Option<i64>,
    label: Option<&'a str>,
}

/// `isAllowedShape`.
fn allowed(claimed: &Claimed<'_>) -> Option<Shape> {
    let side = |value: Option<i64>| value.filter(|side| (3..=7).contains(side));
    match claimed.kind? {
        "rect" => Some(Shape::Rect(side(claimed.rows)?, side(claimed.cols)?)),
        "triangle" => claimed.size.filter(|size| TRIANGLES.contains(size)).map(Shape::Triangle),
        "custom" => {
            let label = claimed.label?;
            MASKS.iter().find(|(known, _)| *known == label).map(|(known, mask)| Shape::Custom(known, mask))
        }
        _ => None,
    }
}

/// The same of a stored column.
fn stored_shape(stored: &Any) -> Option<Shape> {
    let whole = |name: &str| stored.get(name).and_then(Any::as_f64).filter(|n| n.fract() == 0.0).map(|n| n as i64);
    allowed(&Claimed {
        kind: stored.get("type").and_then(Any::as_str),
        rows: whole("rows"),
        cols: whole("cols"),
        size: whole("size"),
        label: stored.get("label").and_then(Any::as_str),
    })
}

impl Shape {
    /// `toStoredShape`.
    fn stored(self) -> Any {
        let kind = |name: &str| ("type".to_owned(), Any::String(name.to_owned()));
        let number = |name: &str, value: i64| (name.to_owned(), Any::Number(value as f64));
        Any::Object(match self {
            Shape::Rect(rows, cols) => vec![kind("rect"), number("rows", rows), number("cols", cols)],
            Shape::Triangle(size) => vec![kind("triangle"), number("size", size)],
            Shape::Custom(label, _) => vec![kind("custom"), ("label".to_owned(), Any::String(label.to_owned()))],
        })
    }

    /// `isActiveCell`.
    fn holds(self, r: i64, c: i64) -> bool {
        match self {
            Shape::Rect(rows, cols) => (0..rows).contains(&r) && (0..cols).contains(&c),
            Shape::Triangle(size) => (0..size).contains(&r) && (0..=r).contains(&c),
            Shape::Custom(_, mask) => {
                let row = usize::try_from(r).ok().and_then(|r| mask.get(r));
                let cell = row.zip(usize::try_from(c).ok()).and_then(|(row, c)| row.as_bytes().get(c));
                cell == Some(&b'#')
            }
        }
    }

    /// `activeCells`: row by row, at most 49.
    fn cells(self) -> Vec<(i64, i64)> {
        let (rows, cols) = match self {
            Shape::Rect(rows, cols) => (rows, cols),
            Shape::Triangle(size) => (size, size),
            Shape::Custom(_, mask) => (mask.len() as i64, mask.first().map_or(0, |row| row.len() as i64)),
        };
        let all = (0..rows).flat_map(|r| (0..cols).map(move |c| (r, c)));
        all.filter(|(r, c)| self.holds(*r, *c)).collect()
    }

    /// `pressFootprint`, as the bits of the cells a press flips.
    fn press(self, cells: &[(i64, i64)], r: i64, c: i64) -> u64 {
        let near: &[(i64, i64)] = match self {
            Shape::Triangle(_) => &[(0, 0), (-1, -1), (-1, 0), (0, -1), (0, 1), (1, 0), (1, 1)],
            _ => &[(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)],
        };
        near.iter()
            .filter_map(|(dr, dc)| cells.iter().position(|cell| *cell == (r + dr, c + dc)))
            .fold(0, |bits, at| bits | 1 << at)
    }
}

/// `decodeCells`: the lit cells as bits, or nothing when the text does not fit the shape.
fn lit(cells: &str, shape: Shape) -> Option<u64> {
    let fits = cells.len() == shape.cells().len() && cells.bytes().all(|byte| matches!(byte, b'0' | b'1'));
    fits.then(|| cells.bytes().enumerate().fold(0, |bits, (at, byte)| bits | u64::from(byte == b'1') << at))
}

/// `solveMinimum`: the fewest presses that turn `board` dark, by elimination over GF(2) and a walk of the null space.
fn fewest_presses(shape: Shape, board: u64) -> Option<u32> {
    let cells = shape.cells();
    let n = cells.len();
    let mut rows = vec![0u64; n];
    for (j, (r, c)) in cells.iter().enumerate() {
        let flips = shape.press(&cells, *r, *c);
        for (i, row) in rows.iter_mut().enumerate() {
            *row ^= (flips >> i & 1) << j;
        }
    }
    let rhs = 1u64 << n;
    for (i, row) in rows.iter_mut().enumerate() {
        *row |= (board >> i & 1) << n;
    }
    let mut pivots: Vec<(usize, usize)> = Vec::new();
    for col in 0..n {
        let (rank, bit) = (pivots.len(), 1u64 << col);
        let Some(found) = (rank..n).find(|i| rows[*i] & bit != 0) else { continue };
        rows.swap(rank, found);
        let pivot = rows[rank];
        for (i, row) in rows.iter_mut().enumerate() {
            if i != rank && *row & bit != 0 {
                *row ^= pivot;
            }
        }
        pivots.push((col, rank));
    }
    if rows[pivots.len()..].iter().any(|row| row & rhs != 0) {
        return None;
    }
    let with =
        |bit: u64| pivots.iter().filter(|(_, row)| rows[*row] & bit != 0).fold(0u64, |all, (col, _)| all | 1 << col);
    let basis: Vec<u64> = (0..n)
        .filter(|free| pivots.iter().all(|(col, _)| col != free))
        .map(|free| with(1 << free) | 1 << free)
        .collect();
    if basis.len() > 16 {
        return None;
    }
    let mut current = with(rhs);
    let mut best = current.count_ones();
    // Gray code: each step adds one basis vector, so the whole null space is visited once.
    for step in 1u32..1 << basis.len() {
        current ^= basis[step.trailing_zeros() as usize];
        best = best.min(current.count_ones());
    }
    Some(best)
}

/// `replayPresses`: whether the presses are all on the board and leave it dark.
fn replays(shape: Shape, board: u64, presses: &[(i64, i64)]) -> bool {
    let cells = shape.cells();
    if presses.is_empty() || presses.len() > MOST_PRESSES || presses.iter().any(|(r, c)| !shape.holds(*r, *c)) {
        return false;
    }
    presses.iter().fold(board, |board, (r, c)| board ^ shape.press(&cells, *r, *c)) == 0
}

/// A board's columns, its author's shown name and handle, and what decides who sees it.
const BOARD: &str = r#"b.id, b."authorId", b.title, b.shape, b.cells, b."optimalMoves", b."playCount",
    b."solveCount", b."createdAt", coalesce(up."displayName", u.name, ''), u.handle, b.hidden, u."bannedUntil""#;
const BOARDS: &str = r#"lights_out_board b join "user" u on u.id = b."authorId"
    left join user_profile up on up."userId" = u.id"#;

#[derive(Serialize)]
struct Author {
    name: String,
    handle: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: String,
    title: String,
    author: Author,
    shape: Any,
    optimal_moves: i32,
    plays: i32,
    solves: i32,
    created_at: At,
}

fn summary(row: &Row) -> Result<Summary, Fail> {
    let shape: Any = row.try_get(3)?;
    Ok(Summary {
        id: row.try_get(0)?,
        title: row.try_get(2)?,
        author: Author { name: row.try_get(9)?, handle: row.try_get(10)? },
        shape: stored_shape(&shape).map_or(shape, Shape::stored),
        optimal_moves: row.try_get(5)?,
        plays: row.try_get(6)?,
        solves: row.try_get(7)?,
        created_at: row.try_get(8)?,
    })
}

/// `listBoardsQuery`.
struct Listing {
    tab: &'static str,
    cursor: Option<String>,
}

impl Input for Listing {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let tab = given.query.one_of("tab", &["recent", "played", "mine"])?.unwrap_or("recent");
        let cursor = given.query.text("cursor", 0..=200)?.filter(|cursor| !cursor.is_empty());
        Ok(Listing { tab, cursor: cursor.map(str::to_owned) })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    items: Vec<Summary>,
    next_cursor: Option<String>,
}

fn private(reply: Reply) -> Reply {
    reply.header(header::CACHE_CONTROL, "private, no-store")
}

async fn list(ctx: Ctx, listing: Listing) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone());
    if listing.tab == "mine" && viewer.is_none() {
        return Ok(private(Reply::json(&Page { items: Vec::new(), next_cursor: None })?));
    }
    let blocked = visible::blocked(&ctx, viewer.as_deref()).await?;
    let mut sql = Sql::new(&format!("select {BOARD} from {BOARDS} where not b.hidden"));
    match viewer.filter(|_| listing.tab == "mine") {
        Some(viewer) => {
            let viewer = sql.arg(viewer);
            sql.push(&format!(r#" and b."authorId" = {viewer}"#));
        }
        None => {
            let now = sql.arg(At::now());
            sql.push(&format!(r#" and (u."bannedUntil" is null or u."bannedUntil" <= {now})"#));
            if !blocked.is_empty() {
                let blocked = sql.arg(blocked);
                sql.push(&format!(r#" and not b."authorId" = any({blocked})"#));
            }
        }
    }
    let keys: &[&str] = if listing.tab == "played" { &["playCount", "createdAt", "id"] } else { &["createdAt", "id"] };
    let row_of = |table: &str| keys.iter().map(|key| format!(r#"{table}."{key}""#)).collect::<Vec<_>>().join(", ");
    let skip = i64::from(listing.cursor.is_some());
    if let Some(cursor) = listing.cursor {
        // From the cursor's own place on, and one less: the place may be of a board that is not on this list.
        let cursor = sql.arg(cursor);
        sql.push(&format!(
            " and exists (select 1 from lights_out_board c where c.id = {cursor} and ({}) <= ({}))",
            row_of("b"),
            row_of("c")
        ));
    }
    let order = keys.iter().map(|key| format!(r#"b."{key}" desc"#)).collect::<Vec<_>>().join(", ");
    let skip = sql.arg(skip);
    sql.push(&format!(" order by {order} limit {} offset {skip}", PAGE_SIZE + 1));
    let rows = sql.all(&ctx.db, "lightsOutBoard.page").await?;
    let items = rows.iter().take(PAGE_SIZE).map(summary).collect::<Result<Vec<_>, Fail>>()?;
    let next_cursor = items.last().filter(|_| rows.len() > PAGE_SIZE).map(|last| last.id.clone());
    Ok(private(Reply::json(&Page { items, next_cursor })?))
}

/// `visibleBoard`: the board as the viewer may see it. Missing, taken down, its author banned or blocked: nothing.
async fn visible_board(ctx: &Ctx, id: &str, viewer: Option<&str>) -> Result<Option<(Row, Shape)>, Fail> {
    let sql = format!("select {BOARD} from {BOARDS} where b.id = $1");
    let Some(row) = ctx.db.one("lightsOutBoard.byId", &sql, &[&id]).await? else { return Ok(None) };
    if row.try_get::<_, bool>(11)? {
        return Ok(None);
    }
    let author: String = row.try_get(1)?;
    if viewer != Some(author.as_str()) {
        if row.try_get::<_, Option<At>>(12)?.is_some_and(|until| until > At::now()) {
            return Ok(None);
        }
        if visible::blocked(ctx, viewer).await?.contains(&author) {
            return Ok(None);
        }
    }
    let shape = stored_shape(&row.try_get(3)?);
    Ok(shape.map(|shape| (row, shape)))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    best_moves: Option<i32>,
    solved_at: Option<At>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Fewest {
    rank: usize,
    name: String,
    handle: Option<String>,
    moves: i32,
    solved_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct View {
    #[serde(flatten)]
    summary: Summary,
    cells: String,
    is_author: bool,
    mine: Option<Record>,
    fewest: Vec<Fewest>,
}

#[derive(Serialize)]
struct One {
    board: View,
}

/// `fewestMoves`: the ten best, without those who hide from boards (but the viewer) or whom the viewer has blocked.
async fn fewest(ctx: &Ctx, board: &str, viewer: Option<&str>) -> Result<Vec<Fewest>, Fail> {
    let mut hidden = (*visible::hidden_from_boards(ctx).await?).clone();
    hidden.retain(|id| viewer != Some(id.as_str()));
    hidden.extend(visible::blocked(ctx, viewer).await?);
    let mut sql = Sql::new(
        r#"select coalesce(up."displayName", u.name, ''), u.handle, p."bestMoves", p."solvedAt"
            from lights_out_board_play p join "user" u on u.id = p."userId"
            left join user_profile up on up."userId" = u.id"#,
    );
    let board = sql.arg(board.to_owned());
    sql.push(&format!(r#" where p."boardId" = {board} and p."bestMoves" is not null"#));
    visible::not_by(&mut sql, "p", hidden);
    sql.push(r#" order by p."bestMoves" asc, p."solvedAt" asc, p.id asc limit 10"#);
    let rows = sql.all(&ctx.db, "lightsOutBoardPlay.fewest").await?;
    let mut list = Vec::new();
    for row in &rows {
        let Some(solved_at) = row.try_get::<_, Option<At>>(3)? else { continue };
        list.push(Fewest {
            rank: list.len() + 1,
            name: row.try_get(0)?,
            handle: row.try_get(1)?,
            moves: row.try_get(2)?,
            solved_at,
        });
    }
    Ok(list)
}

fn not_found() -> Reply {
    Reply::code(404, "NOT_FOUND", "That doesn't exist (or was removed)")
}

async fn board(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    let viewer = ctx.member().map(|user| user.id.as_str());
    let Some((row, _)) = visible_board(&ctx, id, viewer).await? else { return Ok(not_found()) };
    let mine = async {
        let Some(viewer) = viewer else { return Ok(None) };
        let sql = r#"select "bestMoves", "solvedAt" from lights_out_board_play
            where "boardId" = $1 and "userId" = $2"#;
        let row = ctx.db.one("lightsOutBoardPlay.own", sql, &[&id, &viewer]).await?;
        row.map(|row| Ok::<_, Fail>(Record { best_moves: row.try_get(0)?, solved_at: row.try_get(1)? })).transpose()
    };
    let (mine, fewest) = tokio::try_join!(mine, fewest(&ctx, id, viewer))?;
    let view = View {
        summary: summary(&row)?,
        cells: row.try_get(4)?,
        is_author: viewer == Some(row.try_get::<_, &str>(1)?),
        mine,
        fewest,
    };
    Ok(private(Reply::json(&One { board: view })?))
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn delete(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"delete from lights_out_board where id = $1 and "authorId" = $2 returning id"#;
    let gone = ctx.db.all("lightsOutBoard.delete", sql, &[&ctx.param("id"), &ctx.me()?.id]).await?;
    if gone.len() == 1 { Reply::json(&Done { ok: true }) } else { Ok(not_found()) }
}

/// `createBoardSchema`.
struct NewBoard {
    title: String,
    shape: Shape,
    cells: String,
}

impl Input for NewBoard {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let title = fields.must("title", trimmed(1..=60))?.to_owned();
        let shape = object(fields.get("shape").ok_or(No)?)?.only(&["type", "rows", "cols", "size", "label"])?;
        let whole = integer(-crate::js::MAX_SAFE_INTEGER..=crate::js::MAX_SAFE_INTEGER);
        let claimed = Claimed {
            kind: Some(shape.must("type", one_of(&["rect", "triangle", "custom"]))?),
            rows: shape.maybe("rows", &whole)?,
            cols: shape.maybe("cols", &whole)?,
            size: shape.maybe("size", &whole)?,
            label: shape.maybe("label", text(0..=40))?,
        };
        let shape = allowed(&claimed).ok_or(No)?;
        let cells = fields.must("cells", text(1..=64))?;
        if !cells.bytes().all(|byte| matches!(byte, b'0' | b'1')) {
            return Err(Invalid::Body);
        }
        Ok(NewBoard { title, shape, cells: cells.to_owned() })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Created {
    id: String,
    optimal_moves: u32,
}

/// `createBoard`: the caps are counted and the row written under one lock of the member's own.
async fn create(ctx: Ctx, new: NewBoard) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some(board) = lit(&new.cells, new.shape) else {
        return Ok(Reply::code(400, "INVALID_INPUT", "Check the form and try again"));
    };
    // Lit, solvable, and not in fewer than three presses.
    let optimal = (board != 0).then(|| fewest_presses(new.shape, board)).flatten();
    let Some(optimal) = optimal.filter(|moves| *moves as usize >= MIN_MOVES) else {
        let why = "A board must be solvable in at least three moves";
        return Ok(Reply::code(400, "LIGHTS_OUT_BOARD_UNPLAYABLE", why));
    };
    let now = At::now();
    let tx = ctx.db.begin().await?;
    let lock = format!("lights-out-boards:{me}");
    tx.all("lightsOutBoard.lock", "select pg_advisory_xact_lock(hashtext($1))::text", &[&lock]).await?;
    let sql = r#"select "bannedUntil" from "user" where id = $1"#;
    let member = tx.one("user.bannedUntil", sql, &[me]).await?;
    let banned = member.as_ref().map(|row| row.try_get::<_, Option<At>>(0)).transpose()?;
    if banned.is_none_or(|until| until.is_some_and(|until| until > now)) {
        return Ok(Reply::code(403, "FORBIDDEN", "You don't have access to this"));
    }
    let sql = r#"select count(*), count(*) filter (where "createdAt" > $2) from lights_out_board
        where "authorId" = $1"#;
    let day_ago = now.plus(-DAY);
    let args: [&dyn Arg; 2] = [me, &day_ago];
    let counts = tx.one("lightsOutBoard.counts", sql, &args).await?;
    let counts = counts.ok_or_else(|| Fail::broke("nothing was counted"))?;
    if counts.try_get::<_, i64>(0)? >= MOST_IN_ALL || counts.try_get::<_, i64>(1)? >= MOST_A_DAY {
        return Ok(Reply::code(409, "LIGHTS_OUT_BOARD_LIMIT", "You have reached the limit for new boards"));
    }
    let sql = r#"insert into lights_out_board (id, "authorId", title, shape, cells, "optimalMoves")
        values ($1, $2, $3, $4, $5, $6)"#;
    let (id, shape, moves) = (id::cuid(), new.shape.stored(), optimal as i32);
    let args: [&dyn Arg; 6] = [&id, me, &new.title, &shape, &new.cells, &moves];
    tx.all("lightsOutBoard.create", sql, &args).await?;
    tx.commit().await?;
    Ok(Reply::json(&Created { id, optimal_moves: optimal })?.status(StatusCode::CREATED))
}

/// `memberMayPlay`.
async fn may_play(ctx: &Ctx, me: &str) -> Result<bool, Fail> {
    let sql = r#"select "bannedUntil" from "user" where id = $1"#;
    let Some(row) = ctx.db.one("user.bannedUntil", sql, &[&me]).await? else { return Ok(false) };
    Ok(!row.try_get::<_, Option<At>>(0)?.is_some_and(|until| until > At::now()))
}

/// `ensurePlay`: the member's row on the board. The first one counts as a play.
async fn ensure_play(ctx: &Ctx, board: &str, me: &str) -> Result<bool, Fail> {
    let sql = r#"insert into lights_out_board_play (id, "boardId", "userId", "updatedAt") values ($1, $2, $3, $4)
        on conflict do nothing returning id"#;
    let (id, now) = (id::cuid(), At::now());
    let args: [&dyn Arg; 4] = [&id, &board, &me, &now];
    let made = ctx.db.all("lightsOutBoardPlay.create", sql, &args).await?.len() == 1;
    if made {
        let sql = r#"update lights_out_board set "playCount" = "playCount" + 1 where id = $1"#;
        ctx.db.all("lightsOutBoard.played", sql, &[&board]).await?;
    }
    Ok(made)
}

#[derive(Serialize)]
struct Play {
    ok: bool,
    counted: bool,
}

fn forbidden() -> Reply {
    Reply::code(403, "FORBIDDEN", "You don't have access to this")
}

async fn play(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (me, board) = (&ctx.me()?.id, ctx.param("id"));
    if !may_play(&ctx, me).await? {
        return Ok(forbidden());
    }
    if visible_board(&ctx, board, Some(me)).await?.is_none() {
        return Ok(not_found());
    }
    Reply::json(&Play { ok: true, counted: ensure_play(&ctx, board, me).await? })
}

/// `solveBoardSchema`.
struct Presses(Vec<(i64, i64)>);

impl Input for Presses {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let press = |value: &Any| {
            let at = integer(0..=31);
            match value.as_array() {
                Some([r, c]) => Ok((at(r)?, at(c)?)),
                _ => Err(No),
            }
        };
        Ok(Presses(object(given.body)?.must("presses", array(1..=MOST_PRESSES, press))?))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Solved {
    ok: bool,
    moves: usize,
    best: i32,
    improved: bool,
    optimal_moves: i32,
}

/// `recordSolve`: nothing is written unless the presses turn every light off, and the member's best only ever falls.
async fn solve(ctx: Ctx, Presses(presses): Presses) -> Result<Reply, Fail> {
    let (me, board) = (&ctx.me()?.id, ctx.param("id"));
    if !may_play(&ctx, me).await? {
        return Ok(forbidden());
    }
    let Some((row, shape)) = visible_board(&ctx, board, Some(me)).await? else { return Ok(not_found()) };
    let Some(cells) = lit(row.try_get(4)?, shape) else { return Ok(not_found()) };
    if !replays(shape, cells, &presses) {
        return Ok(Reply::code(400, "INVALID_INPUT", "Check the form and try again"));
    }
    ensure_play(&ctx, board, me).await?;
    let (moves, now) = (presses.len() as i32, At::now());
    let args: [&dyn Arg; 4] = [&board, me, &moves, &now];
    let sql = r#"update lights_out_board_play set "bestMoves" = $3, "solvedAt" = $4, "updatedAt" = $4
        where "boardId" = $1 and "userId" = $2 and "bestMoves" is null returning id"#;
    let first = ctx.db.all("lightsOutBoardPlay.firstSolve", sql, &args).await?.len() == 1;
    let mut improved = first;
    if first {
        let sql = r#"update lights_out_board set "solveCount" = "solveCount" + 1 where id = $1"#;
        ctx.db.all("lightsOutBoard.solved", sql, &[&board]).await?;
    } else {
        let sql = r#"update lights_out_board_play set "bestMoves" = $3, "solvedAt" = $4, "updatedAt" = $4
            where "boardId" = $1 and "userId" = $2 and "bestMoves" > $3 returning id"#;
        improved = ctx.db.all("lightsOutBoardPlay.betterSolve", sql, &args).await?.len() == 1;
    }
    let sql = r#"select "bestMoves" from lights_out_board_play where "boardId" = $1 and "userId" = $2"#;
    let best = ctx.db.one("lightsOutBoardPlay.best", sql, &[&board, me]).await?;
    let best = best.map(|row| row.try_get::<_, Option<i32>>(0)).transpose()?.flatten();
    Reply::json(&Solved {
        ok: true,
        moves: presses.len(),
        best: best.unwrap_or(moves),
        improved,
        optimal_moves: row.try_get(5)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_solver_finds_the_fewest_presses() {
        let shape = Shape::Rect(5, 5);
        let cells = shape.cells();
        let pressed = |list: &[(i64, i64)]| list.iter().fold(0, |board, (r, c)| board ^ shape.press(&cells, *r, *c));
        let three = [(0, 0), (2, 2), (4, 1)];
        assert_eq!(fewest_presses(shape, pressed(&three)), Some(3));
        assert!(replays(shape, pressed(&three), &three));
        assert!(!replays(shape, pressed(&three), &three[..2]));
        assert!(!replays(shape, 0, &[(5, 0), (5, 0)]));
        // One lit corner of a 5x5 cannot be solved.
        assert_eq!(fewest_presses(shape, 1), None);
    }

    #[test]
    fn only_the_sites_shapes_are_boards() {
        let claimed = |kind, rows, size, label| {
            allowed(&Claimed { kind: Some(kind), rows, cols: Some(3), size, label }).is_some()
        };
        assert!(claimed("rect", Some(7), None, None) && !claimed("rect", Some(8), None, None));
        assert!(claimed("triangle", None, Some(5), None) && !claimed("triangle", None, Some(6), None));
        assert!(claimed("custom", None, None, Some("T-Shape")) && !claimed("custom", None, None, Some("T")));
        assert_eq!(Shape::Triangle(4).cells().len(), 10);
        assert_eq!(Shape::Custom(MASKS[0].0, MASKS[0].1).cells().len(), 13);
    }
}
