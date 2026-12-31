//! The speedrun boards and their review queue as they are read (`lib/speedrun/api/*.server.ts`). Submitting a run
//! replays it, and a verdict tells the runner: both stay Node's, as does opening a board from the starter list.

use std::sync::Arc;

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, LEADERBOARD, Who, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::limit::READ;
use crate::reply::{Json, Reply};
use crate::visible;

/// `SPEEDRUN_VERIFIERS` (`lib/speedrun/verifier.ts`): the games a board may be opened for, and how runs are checked.
const GAMES: [(&str, &str); 5] = [
    ("lights-out", "consistency"),
    ("slice-it", "consistency"),
    ("laundry-sort", "consistency"),
    ("dream-rift", "manual"),
    ("kowloon-knockout", "manual"),
];

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/speedrun/categories", categories).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/speedrun/leaderboard", leaderboard)
            .for_whom(Who::Unasked)
            .limit(READ)
            .cached(LEADERBOARD),
        endpoint(Method::GET, "/api/speedrun/replays", replays).limit(READ),
        endpoint(Method::GET, "/api/speedrun/runs", runs).limit(READ),
        endpoint(Method::GET, "/api/speedrun/queue", queue).for_whom(Who::Admin).limit(READ),
        endpoint(Method::GET, "/api/speedrun/verify", pending).for_whom(Who::Admin).limit(READ),
    ]
}

fn tier(game: &str) -> &'static str {
    GAMES.iter().find(|(known, _)| *known == game).map_or("manual", |(_, tier)| tier)
}

fn metric(stored: &str) -> &'static str {
    if stored == "score" { "score" } else { "time" }
}

fn status(stored: &str) -> &'static str {
    match stored {
        "verified" => "verified",
        "rejected" => "rejected",
        _ => "pending",
    }
}

#[derive(Serialize)]
struct Category {
    id: String,
    game: String,
    slug: String,
    name: String,
    rules: String,
    metric: &'static str,
    version: String,
    active: bool,
    tier: &'static str,
}

const CATEGORY: &str = "select id, game, slug, name, rules, metric, version, active from speedrun_category";

fn category(row: &Row) -> Result<Category, Fail> {
    let (game, stored): (String, String) = (row.try_get(1)?, row.try_get(5)?);
    Ok(Category {
        id: row.try_get(0)?,
        slug: row.try_get(2)?,
        name: row.try_get(3)?,
        rules: row.try_get(4)?,
        metric: metric(&stored),
        version: row.try_get(6)?,
        active: row.try_get(7)?,
        tier: tier(&game),
        game,
    })
}

struct Which {
    game: Option<String>,
    inactive: bool,
}

impl Input for Which {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let game = given.query.text("game", 1..=32)?.map(str::to_owned);
        let inactive = given.query.one_of("includeInactive", &["0", "1"])? == Some("1");
        Ok(Which { game, inactive })
    }
}

#[derive(Serialize)]
struct Categories {
    categories: Vec<Category>,
    games: [&'static str; 5],
}

async fn categories(ctx: Ctx, which: Which) -> Result<Json<Categories>, Fail> {
    let mut sql = Sql::new(CATEGORY);
    sql.push(" where true");
    if let Some(game) = which.game {
        let game = sql.arg(game);
        sql.push(&format!(" and game = {game}"));
    }
    if !(which.inactive && ctx.is_admin()) {
        sql.push(" and active");
    }
    sql.push(" order by game, slug, version desc");
    let rows = sql.all(&ctx.db, "speedrunCategory.list").await?;
    let categories = rows.iter().map(category).collect::<Result<_, _>>()?;
    Ok(Json(Categories { categories, games: GAMES.map(|(game, _)| game) }))
}

#[derive(Serialize)]
struct Runner {
    id: String,
    name: Option<String>,
    image: Option<String>,
    handle: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    category_id: String,
    version: String,
    replay_id: String,
    time_ms: i32,
    score: Option<i32>,
    status: &'static str,
    reject_reason: Option<String>,
    verified_at: Option<At>,
    created_at: At,
    runner: Runner,
}

const ENTRY: &str = r#"select e.id, e."categoryId", c.version, e."replayId", e."timeMs", e.score, e.status,
        e."rejectReason", e."verifiedAt", e."createdAt", u.id, coalesce(up."displayName", u.name),
        coalesce(up."customImage", u.image), u.handle
    from speedrun_entry e join speedrun_category c on c.id = e."categoryId" join "user" u on u.id = e."userId"
        left join user_profile up on up."userId" = u.id"#;

fn entry(row: &Row) -> Result<Entry, Fail> {
    let stored: String = row.try_get(6)?;
    Ok(Entry {
        id: row.try_get(0)?,
        category_id: row.try_get(1)?,
        version: row.try_get(2)?,
        replay_id: row.try_get(3)?,
        time_ms: row.try_get(4)?,
        score: row.try_get(5)?,
        status: status(&stored),
        reject_reason: row.try_get(7)?,
        verified_at: row.try_get(8)?,
        created_at: row.try_get(9)?,
        runner: Runner {
            id: row.try_get(10)?,
            name: row.try_get(11)?,
            image: row.try_get(12)?,
            handle: row.try_get(13)?,
        },
    })
}

struct Board {
    game: String,
    slug: String,
    version: String,
    limit: i64,
}

impl Input for Board {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let game = given.query.text("game", 1..=32)?.ok_or(Invalid::Query)?.to_owned();
        let slug = given.query.text("slug", 1..=32)?.ok_or(Invalid::Query)?.to_owned();
        let version = given.query.text("version", 1..=16)?.unwrap_or("all").to_owned();
        let limit = given.query.integer("limit", 1..=200)?.unwrap_or(50);
        Ok(Board { game, slug, version, limit })
    }
}

#[derive(Serialize)]
struct Boards {
    categories: Vec<Category>,
    metric: &'static str,
    entries: Vec<Entry>,
}

async fn leaderboard(ctx: Ctx, board: Board) -> Result<Reply, Fail> {
    let mut sql = Sql::new(CATEGORY);
    let (game, slug) = (sql.arg(board.game), sql.arg(board.slug));
    sql.push(&format!(" where game = {game} and slug = {slug}"));
    if board.version != "all" {
        let version = sql.arg(board.version);
        sql.push(&format!(" and version = {version}"));
    }
    sql.push(" order by version desc");
    let rows = sql.all(&ctx.db, "speedrunCategory.board").await?;
    let categories = rows.iter().map(category).collect::<Result<Vec<_>, _>>()?;
    let Some(metric) = categories.first().map(|category| category.metric) else {
        return Ok(Reply::error(404, "No such category."));
    };
    let hidden: Arc<Vec<String>> = visible::hidden_from_boards(&ctx).await?;
    // Verified runs alone: the cut must not be filled with runs that anybody can file.
    let order = if metric == "score" { r#"e.score desc, e."timeMs""# } else { r#"e."timeMs""# };
    let sql = format!(
        r#"{ENTRY} where e."categoryId" = any($1) and e.status = 'verified' and e."userId" <> all($2)
        order by {order}, e.id limit $3"#
    );
    let ids: Vec<&str> = categories.iter().map(|category| category.id.as_str()).collect();
    let most = board.limit * categories.len() as i64;
    let rows = ctx.db.all("speedrunEntry.board", &sql, &[&ids, &*hidden, &most]).await?;
    let mut entries = rows.iter().map(entry).collect::<Result<Vec<_>, _>>()?;
    // What an admin wrote about a member never travels in a public answer.
    for entry in &mut entries {
        entry.reject_reason = None;
    }
    Reply::json(&Boards { categories, metric, entries })
}

struct Recordings {
    game: String,
    limit: i64,
}

impl Input for Recordings {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let game = given.query.text("game", 1..=32)?.ok_or(Invalid::Query)?.to_owned();
        Ok(Recordings { game, limit: given.query.integer("limit", 1..=50)?.unwrap_or(20) })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Replay {
    id: String,
    version: String,
    score: Option<i32>,
    duration_ms: i32,
    created_at: At,
}

#[derive(Serialize)]
struct Replays {
    replays: Vec<Replay>,
}

/// The member's newest replays of a game, without those already filed.
async fn replays(ctx: Ctx, wanted: Recordings) -> Result<Json<Replays>, Fail> {
    let sql = r#"select r.id, r.version, r.score, r."durationMs", r."createdAt" from (
            select id, version, score, "durationMs", "createdAt" from game_replay
            where "userId" = $1 and game = $2 order by "createdAt" desc, id limit $3) r
        where not exists (select 1 from speedrun_entry e where e."replayId" = r.id)
        order by r."createdAt" desc, r.id"#;
    let rows = ctx.db.all("gameReplay.submittable", sql, &[&ctx.me()?.id, &wanted.game, &wanted.limit]).await?;
    let replays = rows.iter().map(|row| {
        Ok(Replay {
            id: row.try_get(0)?,
            version: row.try_get(1)?,
            score: row.try_get(2)?,
            duration_ms: row.try_get(3)?,
            created_at: row.try_get(4)?,
        })
    });
    Ok(Json(Replays { replays: replays.collect::<Result<_, Fail>>()? }))
}

#[derive(Serialize)]
struct Runs {
    runs: Vec<Entry>,
}

async fn runs(ctx: Ctx, (): ()) -> Result<Json<Runs>, Fail> {
    let sql = format!(r#"{ENTRY} where e."userId" = $1 order by e."createdAt" desc, e.id limit 20"#);
    let rows = ctx.db.all("speedrunEntry.mine", &sql, &[&ctx.me()?.id]).await?;
    Ok(Json(Runs { runs: rows.iter().map(entry).collect::<Result<_, _>>()? }))
}

struct Most(i64);

impl Input for Most {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Most(given.query.integer("limit", 1..=200)?.unwrap_or(50)))
    }
}

#[derive(Serialize)]
struct Pending {
    pending: Vec<Entry>,
}

async fn pending(ctx: Ctx, Most(most): Most) -> Result<Json<Pending>, Fail> {
    let sql = format!(r#"{ENTRY} where e.status = 'pending' order by e."createdAt", e.id limit $1"#);
    let rows = ctx.db.all("speedrunEntry.pending", &sql, &[&most]).await?;
    Ok(Json(Pending { pending: rows.iter().map(entry).collect::<Result<_, _>>()? }))
}

struct View(&'static str);

impl Input for View {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.one_of("view", &["pending", "decided"])?.map(View).ok_or(Invalid::Query)
    }
}

#[derive(Serialize)]
struct Decider {
    id: String,
    name: Option<String>,
}

#[derive(Serialize)]
struct Reviewed {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Queued {
    id: String,
    replay_id: String,
    game: String,
    game_title: String,
    category_name: String,
    version: String,
    metric: &'static str,
    tier: &'static str,
    time_ms: i32,
    score: Option<i32>,
    status: &'static str,
    note: Option<String>,
    created_at: At,
    reviewed_at: Option<At>,
    decided_by: Option<Decider>,
    runner: Reviewed,
}

#[derive(Serialize)]
struct Queue {
    rows: Vec<Queued>,
}

async fn queue(ctx: Ctx, View(view): View) -> Result<Json<Queue>, Fail> {
    let which = if view == "pending" {
        r#"e.status = 'pending' order by e."createdAt", e.id"#
    } else {
        r#"e.status in ('verified', 'rejected') and e."reviewedAt" is not null order by e."reviewedAt" desc, e.id"#
    };
    let sql = format!(
        r#"select e.id, e."replayId", e."timeMs", e.score, e.status, e."rejectReason", e."reviewedById",
            e."reviewedAt", e."createdAt", c.game, c.name, c.version, c.metric, u.id,
            coalesce(up."displayName", u.name), u.handle, coalesce(dp."displayName", d.name)
        from speedrun_entry e join speedrun_category c on c.id = e."categoryId" join "user" u on u.id = e."userId"
            left join user_profile up on up."userId" = u.id
            left join "user" d on d.id = e."reviewedById" left join user_profile dp on dp."userId" = d.id
        where {which} limit 50"#
    );
    let rows = ctx.db.all("speedrunEntry.queue", &sql, &[]).await?;
    let rows = rows.iter().map(|row| {
        let game: String = row.try_get(9)?;
        let (stored, counted): (String, String) = (row.try_get(4)?, row.try_get(12)?);
        let decider: Option<String> = row.try_get(6)?;
        let decided_by = match decider {
            Some(id) => Some(Decider { id, name: row.try_get(16)? }),
            None => None,
        };
        Ok(Queued {
            id: row.try_get(0)?,
            replay_id: row.try_get(1)?,
            game_title: ctx.build.games.get(&game).map_or_else(|| game.clone(), |known| known.title.clone()),
            category_name: row.try_get(10)?,
            version: row.try_get(11)?,
            metric: metric(&counted),
            tier: tier(&game),
            time_ms: row.try_get(2)?,
            score: row.try_get(3)?,
            status: status(&stored),
            note: row.try_get(5)?,
            created_at: row.try_get(8)?,
            reviewed_at: row.try_get(7)?,
            decided_by,
            runner: Reviewed { id: row.try_get(13)?, name: row.try_get(14)?, handle: row.try_get(15)? },
            game,
        })
    });
    Ok(Json(Queue { rows: rows.collect::<Result<_, Fail>>()? }))
}
