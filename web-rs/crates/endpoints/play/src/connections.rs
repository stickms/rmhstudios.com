//! Connections grids (`lib/party/connections.server.ts`): the lists, one to play, making one, guessing and rating.

use std::collections::HashSet;

use http::{Method, StatusCode, header};
use serde::{Deserialize, Serialize};
use tokio_postgres::Row;

use crate::cache::Keep;
use crate::db::Tx;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At, Json};
use crate::limit::{Limit, READ, WRITE};
use crate::people::{self, Person};
use crate::reply::Reply;
use crate::valid::{self, No, array, boolean, integer, object};

const LIST_KEY: &str = "connections:list";

pub fn endpoints() -> Vec<Endpoint> {
    let grid = "/api/connections/grids/$id";
    vec![
        endpoint(Method::GET, "/api/connections/grids", list).for_whom(Who::Unasked).limit(READ),
        endpoint(Method::POST, "/api/connections/grids", create).limit(WRITE),
        endpoint(Method::GET, grid, one).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::PATCH, grid, edit).limit(WRITE),
        endpoint(Method::DELETE, grid, delete).limit(WRITE),
        endpoint(Method::POST, "/api/connections/grids/$id/guess", guess).limit(Limit::new(
            "connections-guess",
            60.0,
            60_000,
        )),
        endpoint(Method::POST, "/api/connections/grids/$id/publish", publish).limit(WRITE),
        endpoint(Method::POST, "/api/connections/grids/$id/rate", rate).limit(WRITE),
        endpoint(Method::POST, "/api/connections/grids/$id/schedule", schedule).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::GET, "/api/connections/mine", mine).limit(READ),
    ]
}

/// As `jsonb` gives its keys back.
#[derive(Clone, Serialize, Deserialize)]
struct Group {
    items: Vec<String>,
    label: String,
}

#[derive(Serialize, Deserialize, Clone)]
struct Author {
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: String,
    title: String,
    author: Author,
    plays: i32,
    solve_rate: Option<i64>,
    rating: Option<f64>,
    rating_count: i32,
    daily_date: Option<String>,
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

fn done() -> Result<Reply, Fail> {
    Reply::json(&Done { ok: true })
}

fn said(status: u16, error: &str) -> Result<Reply, Fail> {
    Ok(Reply::error(status, error))
}

fn not_found() -> Result<Reply, Fail> {
    Ok(Reply::code(404, "NOT_FOUND", "That doesn't exist (or was removed)"))
}

fn played() -> Result<Reply, Fail> {
    Ok(Reply::code(409, "CONNECTIONS_GRID_PLAYED", "This grid has been played, so it can no longer be changed"))
}

fn incomplete() -> Result<Reply, Fail> {
    Ok(Reply::code(400, "CONNECTIONS_GRID_INCOMPLETE", "Fill in all four groups before publishing"))
}

fn private<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

/// `Math.round((sum / count) * 10) / 10`.
fn average(sum: i32, count: i32) -> f64 {
    (f64::from(sum) / f64::from(count) * 10.0 + 0.5).floor() / 10.0
}

const SUMMARY: &str = r#"g.id, g.title, g."playCount", g."solveCount", g."ratingSum", g."ratingCount", g."dailyDate""#;

fn summary(ctx: &Ctx, row: &Row) -> Result<Summary, Fail> {
    let (plays, solves, sum, count): (i32, i32, i32, i32) =
        (row.try_get(2)?, row.try_get(3)?, row.try_get(4)?, row.try_get(5)?);
    let person = Person::read(&ctx.app, row, 7)?;
    Ok(Summary {
        id: row.try_get(0)?,
        title: row.try_get(1)?,
        author: Author { name: person.name, handle: person.handle },
        plays,
        solve_rate: (plays != 0).then(|| (f64::from(solves) / f64::from(plays) * 100.0 + 0.5).floor() as i64),
        rating: (count != 0).then(|| average(sum, count)),
        rating_count: count,
        daily_date: row.try_get(6)?,
    })
}

fn select(rest: &str) -> String {
    format!(
        r#"select {SUMMARY}, {} from connections_grid g join {} on u.id = g."authorId" {rest}"#,
        people::COLUMNS,
        people::FROM
    )
}

#[derive(Serialize, Deserialize)]
struct Lists {
    daily: Option<Summary>,
    top: Vec<Summary>,
    recent: Vec<Summary>,
}

/// `gridScore`.
fn score(grid: &Summary) -> f64 {
    match grid.rating {
        Some(rating) if grid.rating_count >= 3 => rating * 10.0 + grid.solve_rate.unwrap_or(0) as f64,
        _ => -1.0,
    }
}

async fn list(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let lists = ctx
        .cache
        .get(LIST_KEY, Keep::ms(30_000), async || {
            let today = At::now().to_string().chars().take(10).collect::<String>();
            let daily = select(r#"where g."dailyDate" = $1 and not g.hidden and not g.draft limit 1"#);
            let recent = select(r#"where not g.hidden and not g.draft order by g."createdAt" desc, g.id limit 60"#);
            let args: [&dyn crate::db::Arg; 1] = [&today];
            let (daily, recent) = tokio::try_join!(
                ctx.db.one("connectionsGrid.daily", &daily, &args),
                ctx.db.all("connectionsGrid.recent", &recent, &[]),
            )?;
            let all = recent.iter().map(|row| summary(&ctx, row)).collect::<Result<Vec<_>, Fail>>()?;
            let mut top: Vec<Summary> = all.iter().filter(|grid| score(grid) >= 0.0).cloned().collect();
            top.sort_by(|a, b| score(b).total_cmp(&score(a)));
            top.truncate(10);
            let daily = daily.map(|row| summary(&ctx, &row)).transpose()?;
            Ok(Lists { daily, top, recent: all.into_iter().take(30).collect() })
        })
        .await?;
    Ok(Reply::json(&*lists)?.header(header::CACHE_CONTROL, "public, max-age=15, s-maxage=30"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MyGrid {
    id: String,
    title: String,
    draft: bool,
    published_at: Option<At>,
    play_count: i32,
    solve_count: i32,
    rating_average: Option<f64>,
    rating_count: i32,
    daily_date: Option<String>,
    hidden: bool,
}

#[derive(Serialize)]
struct Mine {
    grids: Vec<MyGrid>,
}

async fn mine(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select id, title, draft, "publishedAt", "playCount", "solveCount", "ratingSum", "ratingCount",
            "dailyDate", hidden from connections_grid where "authorId" = $1
        order by draft desc, "createdAt" desc, id limit 20"#;
    let grids = ctx
        .db
        .all("connectionsGrid.mine", sql, &[me])
        .await?
        .iter()
        .map(|row| {
            let (sum, count): (i32, i32) = (row.try_get(6)?, row.try_get(7)?);
            Ok(MyGrid {
                id: row.try_get(0)?,
                title: row.try_get(1)?,
                draft: row.try_get(2)?,
                published_at: row.try_get(3)?,
                play_count: row.try_get(4)?,
                solve_count: row.try_get(5)?,
                rating_average: (count >= 3).then(|| average(sum, count)),
                rating_count: count,
                daily_date: row.try_get(8)?,
                hidden: row.try_get(9)?,
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    private(&Mine { grids })
}

// ─── Making ─────────────────────────────────────────────────────────────────────────────────────────────────────

fn cell(value: &Json) -> Result<String, No> {
    Ok(valid::trimmed(0..=30)(value)?.to_owned())
}

fn group(value: &Json) -> Result<Group, No> {
    let fields = object(value)?;
    let label = fields.must("label", valid::trimmed(0..=40))?.to_owned();
    Ok(Group { label, items: fields.must("items", array(4..=4, cell))? })
}

struct Grid {
    title: String,
    groups: Vec<Group>,
}

impl Grid {
    fn read(body: &Json) -> Result<Grid, Invalid> {
        let fields = object(body)?;
        Ok(Grid {
            title: fields.must("title", valid::trimmed(1..=80))?.to_owned(),
            groups: fields.must("groups", array(4..=4, group))?,
        })
    }
}

/// `createGridSchema`, of what has been read.
fn complete(title: &str, groups: &[Group]) -> bool {
    let within = |text: &str, least: usize, most: usize| (least..=most).contains(&js::points(js::trim(text)));
    let lower = |text: &str| js::trim(text).to_lowercase();
    within(title, 3, 80)
        && groups.len() == 4
        && groups
            .iter()
            .all(|g| within(&g.label, 2, 40) && g.items.len() == 4 && g.items.iter().all(|item| within(item, 1, 30)))
        && groups.iter().flat_map(|g| &g.items).map(|item| lower(item)).collect::<HashSet<_>>().len() == 16
        && groups.iter().map(|g| lower(&g.label)).collect::<HashSet<_>>().len() == 4
}

struct NewGrid(Grid, bool);

impl Input for NewGrid {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let draft = object(given.body)?.maybe("draft", boolean)?.unwrap_or(false);
        Ok(NewGrid(Grid::read(given.body)?, draft))
    }
}

impl Input for Grid {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Grid::read(given.body)
    }
}

async fn lock(tx: &Tx, key: &str) -> Result<(), Fail> {
    tx.all("lock.key", "select pg_advisory_xact_lock(hashtext($1::text))::text", &[&key]).await?;
    Ok(())
}

fn written(groups: &[Group]) -> Result<String, Fail> {
    serde_json::to_string(groups).map_err(Fail::broke)
}

#[derive(Serialize)]
struct Made {
    id: String,
}

async fn create(ctx: Ctx, NewGrid(grid, draft): NewGrid) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    if !draft && !complete(&grid.title, &grid.groups) {
        return incomplete();
    }
    let tx = ctx.db.begin().await?;
    lock(&tx, &format!("connections-grids:{me}")).await?;
    let sql = r#"select count(*) from connections_grid where "authorId" = $1"#;
    if tx.must("connectionsGrid.count", sql, &[me]).await?.try_get::<_, i64>(0)? >= 20 {
        return said(409, "Limit of 20 grids");
    }
    let id = cuid();
    let published = (!draft).then(At::now);
    let sql = r#"insert into connections_grid (id, "authorId", title, groups, draft, "publishedAt")
        values ($1, $2, $3, $4::text::jsonb, $5, $6)"#;
    let groups = written(&grid.groups)?;
    tx.all("connectionsGrid.create", sql, &[&id, me, &grid.title, &groups, &draft, &published]).await?;
    tx.commit().await?;
    if !draft {
        ctx.cache.drop_key(LIST_KEY).await;
    }
    Ok(Reply::json(&Made { id })?.status(StatusCode::CREATED))
}

async fn edit(ctx: Ctx, grid: Grid) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    let tx = ctx.db.begin().await?;
    lock(&tx, &format!("connections-grid:{id}")).await?;
    let sql = r#"select "authorId", draft, hidden, "playCount" from connections_grid where id = $1"#;
    let found = tx.one("connectionsGrid.forEdit", sql, &[&id]).await?;
    let Some(found) = found else { return not_found() };
    if found.try_get::<_, &str>(0)? != me || found.try_get::<_, bool>(2)? {
        return not_found();
    }
    if found.try_get::<_, i32>(3)? > 0 {
        return played();
    }
    let draft: bool = found.try_get(1)?;
    if !draft && !complete(&grid.title, &grid.groups) {
        return incomplete();
    }
    let sql = r#"update connections_grid set title = $3, groups = $4::text::jsonb, "updatedAt" = $5
        where id = $1 and "authorId" = $2 and "playCount" = 0 and not hidden returning id"#;
    let groups = written(&grid.groups)?;
    if tx.all("connectionsGrid.edit", sql, &[&id, me, &grid.title, &groups, &At::now()]).await?.len() != 1 {
        return played();
    }
    tx.commit().await?;
    if !draft {
        ctx.cache.drop_key(LIST_KEY).await;
    }
    done()
}

async fn publish(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    let tx = ctx.db.begin().await?;
    lock(&tx, &format!("connections-grid:{id}")).await?;
    let sql = r#"select "authorId", draft, hidden, title, groups::text from connections_grid where id = $1"#;
    let Some(found) = tx.one("connectionsGrid.forPublish", sql, &[&id]).await? else { return not_found() };
    if found.try_get::<_, &str>(0)? != me || found.try_get::<_, bool>(2)? {
        return not_found();
    }
    if !found.try_get::<_, bool>(1)? {
        return done();
    }
    let groups: Vec<Group> = match serde_json::from_str(found.try_get(4)?) {
        Ok(groups) => groups,
        Err(_) => return incomplete(),
    };
    if !complete(found.try_get(3)?, &groups) {
        return incomplete();
    }
    let sql = r#"update connections_grid set draft = false, "publishedAt" = $3, "updatedAt" = $3
        where id = $1 and "authorId" = $2 and draft returning id"#;
    if tx.all("connectionsGrid.publish", sql, &[&id, me, &At::now()]).await?.len() != 1 {
        return not_found();
    }
    tx.commit().await?;
    ctx.cache.drop_key(LIST_KEY).await;
    done()
}

async fn delete(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"delete from connections_grid where id = $1 and ($2 or "authorId" = $3) returning id"#;
    let gone = ctx.db.all("connectionsGrid.delete", sql, &[&ctx.param("id"), &ctx.is_admin(), me]).await?;
    if gone.is_empty() {
        return said(404, "Not found");
    }
    ctx.cache.drop_key(LIST_KEY).await;
    done()
}

// ─── Playing ────────────────────────────────────────────────────────────────────────────────────────────────────

/// `stableOrder`: the same shuffle for everybody.
fn shuffled(id: &str, mut items: Vec<String>) -> Vec<String> {
    let hash = |item: &str| {
        id.encode_utf16()
            .chain(item.encode_utf16())
            .fold(0x811c_9dc5_u32, |x, unit| (x ^ u32::from(unit)).wrapping_mul(0x0100_0193))
    };
    items.sort_by_cached_key(|item| hash(item));
    items
}

fn found_list(text: &str) -> Result<Vec<usize>, Fail> {
    serde_json::from_str(text).map_err(Fail::broke)
}

#[derive(Serialize, Clone)]
struct Found {
    index: usize,
    #[serde(flatten)]
    group: Group,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Play {
    #[serde(flatten)]
    summary: Summary,
    items: Vec<String>,
    is_author: bool,
    draft: bool,
    editable: bool,
    found: Vec<Found>,
    mistakes: i32,
    status: String,
    my_rating: Option<i32>,
    solution: Option<Vec<Group>>,
}

#[derive(Serialize)]
struct Played {
    grid: Play,
}

async fn one(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let id = ctx.param("id");
    let sql = format!(
        r#"select {SUMMARY}, {}, g."authorId", g.hidden, g.draft, g.groups::text
        from connections_grid g join {} on u.id = g."authorId" where g.id = $1"#,
        people::COLUMNS,
        people::FROM
    );
    let Some(row) = ctx.db.one("connectionsGrid.byId", &sql, &[&id]).await? else { return said(404, "Not found") };
    let at = 7 + people::WIDTH;
    let is_author = viewer == Some(row.try_get::<_, &str>(at)?);
    let draft: bool = row.try_get(at + 2)?;
    if row.try_get::<_, bool>(at + 1)? || (draft && !is_author) {
        return said(404, "Not found");
    }
    let groups: Vec<Group> = serde_json::from_str(row.try_get(at + 3)?).map_err(Fail::broke)?;
    let play = match viewer {
        Some(viewer) => {
            let sql = r#"select found::text, mistakes, status, rating from connections_play
                where "gridId" = $1 and "userId" = $2"#;
            ctx.db.one("connectionsPlay.mine", sql, &[&id, &viewer]).await?
        }
        None => None,
    };
    let (mut found, mut mistakes, mut status, mut my_rating) = (Vec::new(), 0, "active".to_owned(), None);
    if let Some(play) = play {
        for index in found_list(play.try_get(0)?)? {
            if let Some(group) = groups.get(index) {
                found.push(Found { index, group: group.clone() });
            }
        }
        (mistakes, status, my_rating) = (play.try_get(1)?, play.try_get(2)?, play.try_get(3)?);
    }
    let summary = summary(&ctx, &row)?;
    let grid = Play {
        items: shuffled(id, groups.iter().flat_map(|g| g.items.clone()).collect()),
        is_author,
        draft,
        editable: is_author && summary.plays == 0,
        summary,
        found,
        mistakes,
        solution: (is_author || status != "active").then_some(groups),
        status,
        my_rating,
    };
    private(&Played { grid })
}

struct Guess(Vec<String>);

impl Input for Guess {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let item = |value: &Json| Ok::<_, No>(valid::trimmed(1..=30)(value)?.to_owned());
        Ok(Guess(object(given.body)?.must("items", array(4..=4, item))?))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Judged {
    ok: bool,
    correct: bool,
    one_away: bool,
    group: Option<Found>,
    mistakes: i32,
    state: &'static str,
    solution: Option<Vec<Group>>,
}

async fn guess(ctx: Ctx, Guess(items): Guess) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    let tx = ctx.db.begin().await?;
    lock(&tx, &format!("connections-grid:{id}")).await?;
    let sql = r#"select "authorId", groups::text, hidden, draft from connections_grid where id = $1"#;
    let Some(row) = tx.one("connectionsGrid.forGuess", sql, &[&id]).await? else { return said(404, "Not found") };
    if row.try_get::<_, bool>(2)? || row.try_get::<_, bool>(3)? {
        return said(404, "Not found");
    }
    if row.try_get::<_, &str>(0)? == me {
        return said(403, "You made this grid");
    }
    let groups: Vec<Group> = serde_json::from_str(row.try_get(1)?).map_err(Fail::broke)?;
    let picked: HashSet<String> = items.iter().map(|item| item.to_lowercase()).collect();
    if picked.len() != 4 {
        return said(400, "Pick four different items");
    }
    let all: HashSet<String> = groups.iter().flat_map(|g| &g.items).map(|item| item.to_lowercase()).collect();
    if !picked.is_subset(&all) {
        return said(400, "Unknown item");
    }
    let sql = r#"select id, found::text, mistakes, status from connections_play where "gridId" = $1 and "userId" = $2"#;
    let play = match tx.one("connectionsPlay.forGuess", sql, &[&id, me]).await? {
        Some(play) => play,
        None => {
            let sql = r#"insert into connections_play (id, "gridId", "userId", "updatedAt") values ($1, $2, $3, $4)
                returning id, found::text, mistakes, status"#;
            let play = tx.must("connectionsPlay.create", sql, &[&cuid(), &id, me, &At::now()]).await?;
            let sql = r#"update connections_grid set "playCount" = "playCount" + 1 where id = $1 returning id"#;
            tx.must("connectionsGrid.played", sql, &[&id]).await?;
            play
        }
    };
    let play_id: String = play.try_get(0)?;
    let mut found = found_list(play.try_get(1)?)?;
    let mut mistakes: i32 = play.try_get(2)?;
    if play.try_get::<_, &str>(3)? != "active" {
        return said(409, "Already finished");
    }
    let within = |group: &Group| group.items.iter().filter(|item| picked.contains(&item.to_lowercase())).count();
    if found.iter().any(|index| groups.get(*index).is_some_and(|group| within(group) > 0)) {
        return said(400, "Item already solved");
    }
    let hit = groups
        .iter()
        .enumerate()
        .find(|(index, g)| !found.contains(index) && g.items.iter().all(|item| picked.contains(&item.to_lowercase())));
    let (answer, sql_value);
    let state;
    if let Some((index, group)) = hit {
        found.push(index);
        state = if found.len() == 4 { "solved" } else { "active" };
        sql_value = serde_json::to_string(&found).map_err(Fail::broke)?;
        let sql = r#"update connections_play set found = $2::text::jsonb, status = $3, "updatedAt" = $4
            where id = $1 returning id"#;
        tx.must("connectionsPlay.hit", sql, &[&play_id, &sql_value, &state, &At::now()]).await?;
        if state == "solved" {
            let sql = r#"update connections_grid set "solveCount" = "solveCount" + 1 where id = $1 returning id"#;
            tx.must("connectionsGrid.solved", sql, &[&id]).await?;
        }
        let group = Some(Found { index, group: group.clone() });
        let solution = (state == "solved").then(|| groups.clone());
        answer = Judged { ok: true, correct: true, one_away: false, group, mistakes, state, solution };
    } else {
        let one_away = groups.iter().any(|group| within(group) == 3);
        mistakes += 1;
        state = if mistakes >= 4 { "failed" } else { "active" };
        let sql = r#"update connections_play set mistakes = $2, status = $3, "updatedAt" = $4
            where id = $1 returning id"#;
        tx.must("connectionsPlay.miss", sql, &[&play_id, &mistakes, &state, &At::now()]).await?;
        let solution = (state == "failed").then(|| groups.clone());
        answer = Judged { ok: true, correct: false, one_away, group: None, mistakes, state, solution };
    }
    tx.commit().await?;
    Reply::json(&answer)
}

struct Stars(i32);

impl Input for Stars {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Stars(object(given.body)?.must("rating", integer(1..=5))? as i32))
    }
}

async fn rate(ctx: Ctx, Stars(rating): Stars) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    let tx = ctx.db.begin().await?;
    // The row is held, so that two presses count one rating.
    let sql = r#"select p.id, p.status, p.rating from connections_play p
        join connections_grid g on g.id = p."gridId" and not g.draft
        where p."gridId" = $1 and p."userId" = $2 limit 1 for update of p"#;
    let play = tx.one("connectionsPlay.forRating", sql, &[&id, me]).await?;
    let Some(play) = play.filter(|row| row.try_get::<_, &str>(1).is_ok_and(|status| status != "active")) else {
        return said(409, "Finish the grid first");
    };
    let (play_id, before): (String, Option<i32>) = (play.try_get(0)?, play.try_get(2)?);
    let sql = r#"update connections_play set rating = $2, "updatedAt" = $3 where id = $1 returning id"#;
    tx.must("connectionsPlay.rate", sql, &[&play_id, &rating, &At::now()]).await?;
    let sql = r#"update connections_grid set "ratingSum" = "ratingSum" + $2, "ratingCount" = "ratingCount" + $3
        where id = $1 returning id"#;
    let (change, more) = (rating - before.unwrap_or(0), i32::from(before.is_none()));
    tx.must("connectionsGrid.rate", sql, &[&id, &change, &more]).await?;
    tx.commit().await?;
    ctx.cache.drop_key(LIST_KEY).await;
    done()
}

struct Day(Option<String>);

impl Input for Day {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let value = object(given.body)?.get("date").ok_or(Invalid::Body)?;
        if value.is_null() {
            return Ok(Day(None));
        }
        let text = value.as_str().ok_or(Invalid::Body)?;
        let shaped = text.len() == 10
            && text.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() });
        if shaped { Ok(Day(Some(text.to_owned()))) } else { Err(Invalid::Body) }
    }
}

async fn schedule(ctx: Ctx, Day(date): Day) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    if let Some(date) = &date {
        let today: String = At::now().to_string().chars().take(10).collect();
        if At::parse(&format!("{date}T00:00:00Z")).is_none() || *date < today {
            return said(400, "Pick today or a future date");
        }
    }
    let tx = ctx.db.begin().await?;
    if let Some(date) = &date {
        let sql = r#"update connections_grid set "dailyDate" = null where "dailyDate" = $1 and id <> $2"#;
        tx.all("connectionsGrid.unschedule", sql, &[date, &id]).await?;
    }
    let sql = r#"update connections_grid set "dailyDate" = $2 where id = $1 and not draft returning id"#;
    if tx.all("connectionsGrid.schedule", sql, &[&id, &date]).await?.len() != 1 {
        return said(404, "Not found");
    }
    tx.commit().await?;
    ctx.cache.drop_key(LIST_KEY).await;
    done()
}
