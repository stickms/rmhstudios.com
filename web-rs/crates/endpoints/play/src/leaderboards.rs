//! The boards of the games and of the site's players, a member's own records, and Synapse Storm's own reads
//! (`lib/game/adapters.server.ts`, `lib/game/generic-adapter.server.ts`, `lib/game/leaderboard-scope.server.ts`,
//! `lib/leaderboard.server.ts`, `features/synapse-storm/engine/`). No score is written here: that is Node's.

use std::collections::{HashMap, HashSet};

use http::{Method, header};
use serde::{Deserialize, Serialize};
use tokio_postgres::Row;

use crate::cache::Keep;
use crate::db::{Arg, Sql};
use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, LEADERBOARD, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json as Any};
use crate::limit::{READ, WRITE};
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::time_cursor;
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/games/$id/leaderboard", game_board)
            .for_whom(Who::Unasked)
            .cached(Cached::public(60).shared(60).stale(300)),
        endpoint(Method::GET, "/api/leaderboards/$gameId", scoped_board).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/leaderboards/players", players).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/games/$id/personal-bests", personal_bests).limit(READ),
        endpoint(Method::DELETE, "/api/games/$id/personal-bests", clear_personal_bests).limit(WRITE),
        endpoint(Method::GET, "/api/games/synapse-storm/leaderboard", synapse_board)
            .for_whom(Who::Unasked)
            .cached(LEADERBOARD),
        endpoint(Method::GET, "/api/games/synapse-storm/save", synapse_save),
        endpoint(Method::GET, "/api/games/synapse-storm/matches", matches).limit(READ),
        endpoint(Method::GET, "/api/games/synapse-storm/rivals", rivals).limit(READ),
    ]
}

/// The deepest rank a board is paged to.
const MAX_OFFSET: i64 = 500;
/// How many rows the shared table's board walks at most.
const MAX_SCAN: i64 = 500;
/// The most ids of an audience.
const AUDIENCE: i64 = 5000;
/// `PERSONAL_BEST_KEEP`.
const BESTS_KEPT: i64 = 100;

/// `getGameScoreRules`: the last of two with one id wins, as in a `Map`.
fn rules<'a>(ctx: &'a Ctx, game: &str) -> Option<&'a Any> {
    ctx.build.score_rules.iter().rev().find(|rules| rules.get("id").and_then(Any::as_str) == Some(game))
}

fn rule<'a>(rules: &'a Any, name: &str) -> Option<&'a str> {
    rules.get(name).and_then(Any::as_str)
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Ranked {
    rank: i64,
    username: String,
    score: i32,
    progress: i32,
    user_id: Option<String>,
}

/// A row as username, score, progress and member.
fn ranked(row: &Row, rank: i64) -> Result<Ranked, Fail> {
    Ok(Ranked {
        rank,
        username: row.try_get(0)?,
        score: row.try_get(1)?,
        progress: row.try_get(2)?,
        user_id: row.try_get(3)?,
    })
}

/// The boards with tables of their own. Every other game is in `game_stat`, and so is Cursed Logic.
fn own_table(game: &str) -> Option<&'static str> {
    Some(match game {
        "void-breaker" => {
            r#"select username, "highScore", "bestWave", "userId" from "VoidBreakerPlayer"
                order by "highScore" desc, id limit $1"#
        }
        "neon-driftway" => {
            r#"select username, "highScore", "bestDistance", "userId" from "NeonDriftwayPlayer"
                order by "highScore" desc, id limit $1"#
        }
        "nightrail" => {
            r#"select username, "highScore", "bestDistance", "userId" from "NightrailPlayer"
                order by "highScore" desc, id limit $1"#
        }
        "signal-forge" => {
            r#"select username, "highScore", "floorReached", "userId" from "SignalForgePlayer"
                order by "highScore" desc, id limit $1"#
        }
        "synapse-storm" => {
            r#"select coalesce(u.name, u.handle, 'Player'), p."highScore", p."maxCombo", p."userId"
                from synapse_storm_player p left join "user" u on u.id = p."userId"
                order by p."highScore" desc, p.id limit $1"#
        }
        "vega" => {
            r#"select username, "highestLevel", "highestLoop", "userId" from "VegaPlayer"
                order by "highestLevel" desc, id limit $1"#
        }
        "laundry-sort" => {
            r#"select username, "highScore", "gamesPlayed", "userId" from "LaundryPlayer"
                order by "highScore" desc, id limit $1"#
        }
        "slice-it" => {
            r#"select username, "totalScore", "gamesPlayed", "userId" from "Player"
                order by "totalScore" desc, id limit $1"#
        }
        _ => return None,
    })
}

/// `genericLeaderboardRows`.
async fn shared_rows(
    ctx: &Ctx,
    game: &str,
    rules: &Any,
    audience: Option<&[String]>,
    skip: i64,
    take: i64,
) -> Result<Vec<Ranked>, Fail> {
    let take = take.clamp(0, MAX_SCAN);
    if take == 0 {
        return Ok(Vec::new());
    }
    let hidden = visible::hidden_from_boards(ctx).await?;
    let mut sql = Sql::new(
        r#"select coalesce(s.username, u.name, u.handle, 'Player'), s.score, s.progress, s."userId"
            from game_stat s left join "user" u on u.id = s."userId" where s."gameId" = "#,
    );
    let game = sql.arg(game.to_owned());
    sql.push(&game);
    if let Some(audience) = audience {
        let audience = sql.arg(audience.to_vec());
        sql.push(&format!(r#" and s."userId" = any({audience})"#));
    }
    if !hidden.is_empty() {
        let hidden = sql.arg((*hidden).clone());
        sql.push(&format!(r#" and not s."userId" = any({hidden})"#));
    }
    let order = if rule(rules, "direction") == Some("lower-is-better") { "asc" } else { "desc" };
    sql.push(&format!(r#" order by s.score {order}, s."updatedAt", s.id limit {take} offset {skip}"#));
    let rows = sql.all(&ctx.read, "gameStat.board").await?;
    rows.iter().enumerate().map(|(i, row)| ranked(row, skip + i as i64 + 1)).collect()
}

/// `adapter.leaderboard(limit)`. A board of its own is read with room for the members it leaves out.
async fn top(ctx: &Ctx, game: &str, rules: &Any, limit: i64) -> Result<Vec<Ranked>, Fail> {
    let Some(sql) = own_table(game) else { return shared_rows(ctx, game, rules, None, 0, limit).await };
    let hidden = visible::hidden_from_boards(ctx).await?;
    let hidden: HashSet<&str> = hidden.iter().map(String::as_str).collect();
    let take = limit + (hidden.len() as i64).min(200);
    let rows = ctx.db.all("player.board", sql, &[&take]).await?;
    let mut kept = Vec::new();
    for row in &rows {
        if kept.len() as i64 >= limit {
            break;
        }
        let row = ranked(row, kept.len() as i64 + 1)?;
        if !row.user_id.as_deref().is_some_and(|id| hidden.contains(id)) {
            kept.push(row);
        }
    }
    Ok(kept)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Named<'a> {
    id: Option<&'a str>,
    label: Option<&'a str>,
    progress_label: Option<&'a str>,
}

#[derive(Serialize)]
struct GameBoard<'a> {
    game: Named<'a>,
    entries: Vec<Ranked>,
}

async fn game_board(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let game = ctx.param("id");
    let Some(rules) = rules(&ctx, game) else { return Err(Reply::error(404, "Unknown game").into()) };
    // `Number(null)` is 0, so no limit is one row.
    let raw = query.first("limit").map_or(0.0, js::number);
    let limit = if raw.is_finite() { raw.trunc().clamp(1.0, 100.0) as i64 } else { 10 };
    let entries = top(&ctx, game, rules, limit).await?;
    let named =
        Named { id: rule(rules, "id"), label: rule(rules, "label"), progress_label: rule(rules, "progressLabel") };
    Reply::json(&GameBoard { game: named, entries })
}

struct Scoped {
    scope: &'static str,
    window: &'static str,
    community: Option<String>,
    limit: i64,
    cursor: i64,
}

impl Input for Scoped {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        let community = query.last("communityId");
        // `z.cuid()`.
        let is_cuid = |id: &str| {
            id.len() >= 7
                && id.starts_with(['c', 'C'])
                && id.bytes().skip(1).all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
        };
        if community.is_some_and(|id| !is_cuid(id)) {
            return Err(Invalid::Query);
        }
        Ok(Scoped {
            scope: query.one_of("scope", &["global", "friends", "community", "country"])?.unwrap_or("global"),
            window: query.one_of("window", &["all", "season", "month", "week", "day"])?.unwrap_or("all"),
            community: community.map(str::to_owned),
            limit: query.integer("limit", 1..=100)?.unwrap_or(25),
            cursor: query.integer("cursor", 0..=MAX_OFFSET)?.unwrap_or(0),
        })
    }
}

/// `getFollowingIds`, under Node's key.
async fn following(ctx: &Ctx, viewer: &str) -> Result<Vec<String>, Fail> {
    let sql = r#"select "followingId" from follow where "followerId" = $1 order by "createdAt" desc, id limit 5000"#;
    let load = async || visible::ids(ctx, "follow.ids", sql, viewer).await;
    Ok((*ctx.cache.get(&format!("following-ids:{viewer}"), Keep::ms(30_000), load).await?).clone())
}

/// `scopeFilter`: who is on the board. None is everybody.
async fn audience(ctx: &Ctx, asked: &Scoped) -> Result<Option<Vec<String>>, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let listed = async |ids: Vec<String>| -> Result<Option<Vec<String>>, Fail> {
        let hidden = visible::hidden_from_boards(ctx).await?;
        let hidden: HashSet<&str> = hidden.iter().map(String::as_str).collect();
        Ok(Some(ids.into_iter().filter(|id| !hidden.contains(id.as_str())).collect()))
    };
    match asked.scope {
        "friends" => {
            let Some(viewer) = viewer else { return Ok(Some(Vec::new())) };
            let following = following(ctx, viewer).await?;
            let mut ids = vec![viewer.to_owned()];
            if !following.is_empty() {
                let sql = r#"select "followerId" from follow where "followerId" = any($1) and "followingId" = $2
                    order by id limit $3"#;
                let args: [&dyn Arg; 3] = [&following, &viewer, &AUDIENCE];
                for row in &ctx.db.all("follow.back", sql, &args).await? {
                    ids.push(row.try_get(0)?);
                }
            }
            listed(ids).await
        }
        "community" => {
            let community = asked.community.as_deref().map(js::trim).filter(|id| !id.is_empty());
            let Some(community) = community else {
                return Err(Reply::error(400, "A community leaderboard needs a communityId.").into());
            };
            let Some(viewer) = viewer else {
                return Err(Reply::error(401, "Sign in to see a community leaderboard.").into());
            };
            // Membership first: the board is the list of members.
            let sql = r#"select role::text from community_member where "communityId" = $1 and "userId" = $2"#;
            if ctx.db.one("communityMember.role", sql, &[&community, &viewer]).await?.is_none() {
                return Err(Reply::error(403, "Join this community to see its leaderboard.").into());
            }
            let sql = r#"select "userId" from community_member where "communityId" = $1
                order by "joinedAt", id limit $2"#;
            let rows = ctx.db.all("communityMember.ids", sql, &[&community, &AUDIENCE]).await?;
            listed(rows.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<_, Fail>>()?).await
        }
        "country" => Err(Reply::error(
            400,
            "Country leaderboards are not available: accounts have no country. \
             Add a user-set country field before enabling this scope.",
        )
        .into()),
        _ => Ok(None),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ScopedBoard<'a> {
    rows: Vec<Ranked>,
    rules: &'a Any,
    scope: &'static str,
    next_cursor: Option<String>,
}

async fn scoped_board(ctx: Ctx, asked: Scoped) -> Result<Reply, Fail> {
    let game = ctx.param("gameId");
    let Some(rules) = rules(&ctx, game) else { return Err(Reply::error(404, "Unknown game").into()) };
    if asked.window != "all" {
        let why = format!(
            "The \"{}\" leaderboard window is not available: scores are stored as one rolling personal best per \
             player, with no per-run history to window over. Use window=all.",
            asked.window
        );
        return Err(Reply::error(400, &why).into());
    }
    let audience = audience(&ctx, &asked).await?;
    let (offset, limit) = (asked.cursor, asked.limit);
    let page = |rows: Vec<Ranked>| rows.into_iter().skip(offset as usize).take(limit as usize).collect::<Vec<_>>();
    let rows = match &audience {
        None => page(top(&ctx, game, rules, (offset + limit).min(MAX_OFFSET + limit)).await?),
        Some(audience) if own_table(game).is_none() && game != "cursed-logic" => {
            shared_rows(&ctx, game, rules, Some(audience), offset, limit).await?
        }
        // A board of its own is narrowed here, among its top players.
        Some(audience) => {
            let allowed: HashSet<&str> = audience.iter().map(String::as_str).collect();
            let mut rows = top(&ctx, game, rules, MAX_OFFSET).await?;
            rows.retain(|row| row.user_id.as_deref().is_some_and(|id| allowed.contains(id)));
            for (i, row) in rows.iter_mut().enumerate() {
                row.rank = i as i64 + 1;
            }
            page(rows)
        }
    };
    let next_cursor =
        (rows.len() as i64 == limit && offset + limit <= MAX_OFFSET).then(|| (offset + limit).to_string());
    let control = if asked.scope == "global" { "public, max-age=60" } else { "private, no-store" };
    let reply = Reply::json(&ScopedBoard { rows, rules, scope: asked.scope, next_cursor })?;
    Ok(reply.header(header::CACHE_CONTROL, control))
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Entry {
    rank: i64,
    user_id: String,
    xp: i32,
    level: i64,
    coins: f64,
    is_viewer: bool,
    user: Person,
}

/// `levelFromXp`.
fn level(xp: i32) -> i64 {
    if xp <= 0 { 0 } else { (f64::from(xp) / 100.0).sqrt().floor() as i64 }
}

/// A player of the XP board, as `COLUMNS` and then `up.xp, up.coins`.
fn entry(ctx: &Ctx, row: &Row, rank: i64, viewer: Option<&str>) -> Result<Entry, Fail> {
    let user = Person::read(ctx, row, 0)?;
    let xp: i32 = row.try_get(people::WIDTH)?;
    let coins: i64 = row.try_get(people::WIDTH + 1)?;
    Ok(Entry {
        rank,
        user_id: user.id.clone(),
        xp,
        level: level(xp),
        coins: coins as f64,
        is_viewer: viewer == Some(user.id.as_str()),
        user,
    })
}

/// The start of a read of the XP board: ranked players, without those who left the boards.
async fn xp_board(ctx: &Ctx, what: &str) -> Result<Sql, Fail> {
    let hidden = visible::hidden_from_boards(ctx).await?;
    let mut sql = Sql::new(&format!("select {what} from {} where up.xp > 0", people::FROM));
    if !hidden.is_empty() {
        let hidden = sql.arg((*hidden).clone());
        sql.push(&format!(r#" and not up."userId" = any({hidden})"#));
    }
    Ok(sql)
}

fn player_columns() -> String {
    format!("{}, up.xp, up.coins::int8", people::COLUMNS)
}

/// `buildEntries`: the top hundred, of everybody or of these.
async fn entries(ctx: &Ctx, ids: Option<Vec<String>>, viewer: Option<&str>) -> Result<Vec<Entry>, Fail> {
    let mut sql = xp_board(ctx, &player_columns()).await?;
    match ids {
        Some(ids) => {
            let ids = sql.arg(ids);
            sql.push(&format!(r#" and up."userId" = any({ids})"#));
        }
        None => drop(sql.push(r#" and not u."isBot""#)),
    }
    sql.push(r#" order by up.xp desc, up."userId" limit 100"#);
    let rows = sql.all(&ctx.read, "userProfile.board").await?;
    rows.iter().enumerate().map(|(i, row)| entry(ctx, row, i as i64 + 1, viewer)).collect()
}

/// The viewer's rank and two players to each side.
async fn nearby(ctx: &Ctx, viewer: &str) -> Result<Option<Vec<Entry>>, Fail> {
    let sql = r#"select xp from user_profile where "userId" = $1"#;
    let Some(me) = ctx.read.one("userProfile.xp", sql, &[&viewer]).await? else { return Ok(None) };
    let xp: i32 = me.try_get(0)?;
    if xp <= 0 {
        return Ok(None);
    }
    let around = async |what: &str, ahead: bool| -> Result<Sql, Fail> {
        let mut sql = xp_board(ctx, what).await?;
        let (xp, id) = (sql.arg(xp), sql.arg(viewer.to_owned()));
        sql.push(r#" and not u."isBot""#);
        sql.push(&if ahead {
            format!(r#" and (up.xp > {xp} or up.xp = {xp} and up."userId" < {id})"#)
        } else {
            format!(r#" and (up.xp < {xp} or up.xp = {xp} and up."userId" > {id})"#)
        });
        Ok(sql)
    };
    let count = around("count(*)", true).await?;
    let mut above = around(&player_columns(), true).await?;
    above.push(r#" order by up.xp, up."userId" desc limit 2"#);
    let mut below = around(&player_columns(), false).await?;
    below.push(r#" order by up.xp desc, up."userId" limit 2"#);
    let own = format!("select {} from {} where up.\"userId\" = $1", player_columns(), people::FROM);
    let own_args: [&dyn Arg; 1] = [&viewer];
    let (ahead, above, own, below) = tokio::try_join!(
        count.one(&ctx.read, "userProfile.ahead"),
        above.all(&ctx.read, "userProfile.above"),
        ctx.read.one("userProfile.own", &own, &own_args),
        below.all(&ctx.read, "userProfile.below"),
    )?;
    let (Some(ahead), Some(own)) = (ahead, own) else { return Ok(None) };
    let ahead: i64 = ahead.try_get(0)?;
    let first = ahead + 1 - above.len() as i64;
    let rows = above.iter().rev().chain([&own]).chain(&below);
    let rows = rows.enumerate().map(|(i, row)| entry(ctx, row, first + i as i64, Some(viewer)));
    Ok(Some(rows.collect::<Result<_, _>>()?))
}

#[derive(Serialize)]
struct Players {
    scope: &'static str,
    entries: Vec<Entry>,
    nearby: Option<Vec<Entry>>,
}

async fn players(ctx: Ctx, query: Query) -> Result<Json<Players>, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    if let Some(viewer) = viewer.filter(|_| query.first("scope") == Some("friends")) {
        let load = async || {
            let mut ids = vec![viewer.to_owned()];
            let mut seen: HashSet<String> = ids.iter().cloned().collect();
            ids.extend(following(&ctx, viewer).await?.into_iter().filter(|id| seen.insert(id.clone())));
            entries(&ctx, Some(ids), Some(viewer)).await
        };
        let found = ctx.cache.get(&format!("leaderboard:friends:{viewer}"), Keep::ms(30_000), load).await?;
        return Ok(Json(Players { scope: "friends", entries: (*found).clone(), nearby: None }));
    }
    let found = ctx.cache.get("leaderboard:global:100", Keep::ms(60_000), async || entries(&ctx, None, None).await);
    let mut found = (*found.await?).clone();
    let listed = viewer.is_some_and(|viewer| found.iter().any(|entry| entry.user_id == viewer));
    let near = match viewer.filter(|_| !listed) {
        Some(viewer) => {
            let key = format!("leaderboard:nearby:{viewer}");
            (*ctx.cache.get(&key, Keep::ms(30_000), async || nearby(&ctx, viewer).await).await?).clone()
        }
        None => None,
    };
    for entry in &mut found {
        if viewer == Some(entry.user_id.as_str()) {
            entry.is_viewer = true;
        }
    }
    Ok(Json(Players { scope: "global", entries: found, nearby: near }))
}

#[derive(Serialize)]
struct Best {
    id: String,
    score: i32,
    previous: Option<i32>,
    progress: Option<i32>,
    at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bests {
    lower_is_better: bool,
    rows: Vec<Best>,
}

async fn personal_bests(ctx: Ctx, _: ()) -> Result<Reply, Fail> {
    let Some(rules) = rules(&ctx, ctx.param("id")) else { return Err(Reply::error(400, "Unknown game").into()) };
    let sql = r#"select id::text, score, previous, progress, "createdAt" from game_personal_best
        where "userId" = $1 and "gameId" = $2 order by "createdAt" desc, game_personal_best.id desc limit $3"#;
    let args: [&dyn Arg; 3] = [&ctx.me()?.id, &ctx.param("id"), &BESTS_KEPT];
    let rows = ctx.db.all("gamePersonalBest.own", sql, &args).await?;
    let best = |row: &Row| {
        Ok(Best {
            id: row.try_get(0)?,
            score: row.try_get(1)?,
            previous: row.try_get(2)?,
            progress: row.try_get(3)?,
            at: row.try_get(4)?,
        })
    };
    let rows = rows.iter().map(best).collect::<Result<_, Fail>>()?;
    let lower_is_better = rule(rules, "direction") == Some("lower-is-better");
    Ok(Reply::json(&Bests { lower_is_better, rows })?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize)]
struct Cleared {
    cleared: i64,
}

async fn clear_personal_bests(ctx: Ctx, _: ()) -> Result<Json<Cleared>, Fail> {
    let game = ctx.param("id");
    if rules(&ctx, game).is_none() {
        return Err(Reply::error(400, "Unknown game").into());
    }
    let sql = r#"with gone as (delete from game_personal_best where "userId" = $1 and "gameId" = $2 returning 1)
        select count(*) from gone"#;
    let row = ctx.db.one("gamePersonalBest.clear", sql, &[&ctx.me()?.id, &game]).await?;
    let cleared = match row {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    Ok(Json(Cleared { cleared }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Storm {
    rank: i64,
    user_id: String,
    display_name: String,
    avatar: Option<String>,
    high_score: i32,
    max_combo: i32,
    puzzles_solved: i32,
    peak_difficulty: f64,
    total_time: f64,
    updated_at: At,
}

#[derive(Serialize)]
struct StormBoard {
    leaderboard: Vec<Storm>,
}

async fn synapse_board(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let limit = js::page_size(query.first("limit"), 20, 50);
    let hidden = visible::hidden_from_boards(&ctx).await?;
    let sql = r#"select p."userId", u.username, coalesce(up."displayName", u.name), coalesce(up."customImage", u.image),
            p."highScore", p."maxCombo", p."puzzlesSolved", p."peakDifficulty", p."totalTime", p."updatedAt"
        from synapse_storm_player p left join "user" u on u.id = p."userId"
            left join user_profile up on up."userId" = u.id
        where p."highScore" > 0 and not p."userId" = any($1) order by p."highScore" desc, p.id limit $2"#;
    let rows = ctx.db.all("synapseStormPlayer.board", sql, &[&*hidden, &limit]).await?;
    let filled = |text: Option<String>| text.filter(|text| !text.is_empty());
    let entry = |(i, row): (usize, &Row)| {
        let name = filled(row.try_get(1)?).or(filled(row.try_get(2)?));
        Ok(Storm {
            rank: i as i64 + 1,
            user_id: row.try_get(0)?,
            display_name: name.unwrap_or_else(|| "Anonymous".to_owned()),
            avatar: filled(row.try_get(3)?),
            high_score: row.try_get(4)?,
            max_combo: row.try_get(5)?,
            puzzles_solved: row.try_get(6)?,
            peak_difficulty: row.try_get(7)?,
            total_time: row.try_get(8)?,
            updated_at: row.try_get(9)?,
        })
    };
    let leaderboard = rows.iter().enumerate().map(entry).collect::<Result<_, Fail>>()?;
    Reply::json(&StormBoard { leaderboard })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Save {
    id: String,
    user_id: String,
    high_score: i32,
    puzzles_solved: i32,
    max_combo: i32,
    peak_difficulty: f64,
    total_time: f64,
    updated_at: At,
}

async fn synapse_save(ctx: Ctx, _: ()) -> Result<Json<Option<Save>>, Fail> {
    let sql = r#"select id, "userId", "highScore", "puzzlesSolved", "maxCombo", "peakDifficulty", "totalTime",
        "updatedAt" from synapse_storm_player where "userId" = $1"#;
    let row = ctx.db.one("synapseStormPlayer.own", sql, &[&ctx.me()?.id]).await?;
    let save = |row: Row| {
        Ok::<_, Fail>(Save {
            id: row.try_get(0)?,
            user_id: row.try_get(1)?,
            high_score: row.try_get(2)?,
            puzzles_solved: row.try_get(3)?,
            max_combo: row.try_get(4)?,
            peak_difficulty: row.try_get(5)?,
            total_time: row.try_get(6)?,
            updated_at: row.try_get(7)?,
        })
    };
    Ok(Json(row.map(save).transpose()?))
}

const MATCHES_PAGE: usize = 20;
const GUEST: &str = "guest:";
const TOMBSTONE: &str = "deleted:";

fn is_account(id: &str) -> bool {
    !id.is_empty() && !id.starts_with(GUEST) && !id.starts_with(TOMBSTONE)
}

/// What the rules of who may be named need of an account.
struct Account {
    name: Option<String>,
    banned_until: Option<At>,
    deleted: bool,
}

async fn accounts(ctx: &Ctx, ids: &[String]) -> Result<HashMap<String, Account>, Fail> {
    let sql = r#"select id, name, "bannedUntil", coalesce("banReason" = 'account_deleted', false)
        or id = 'deleted-user' from "user" where id = any($1)"#;
    let rows = ctx.db.all("user.chip", sql, &[&ids]).await?;
    let account = |row: &Row| {
        let account = Account { name: row.try_get(1)?, banned_until: row.try_get(2)?, deleted: row.try_get(3)? };
        Ok((row.try_get(0)?, account))
    };
    rows.iter().map(account).collect()
}

/// `isListableRival`, without the blocks and the hidden, which are asked first.
fn listable(user: &Account, now: At) -> Option<&str> {
    let name = user.name.as_deref().filter(|name| !name.is_empty() && *name != "Deleted user")?;
    (!user.deleted && user.banned_until.is_none_or(|until| until <= now)).then_some(name)
}

/// Blocks either way and everyone hidden from the boards.
async fn excluded(ctx: &Ctx, viewer: &str) -> Result<Vec<String>, Fail> {
    let (mut blocked, hidden) =
        tokio::try_join!(visible::blocked(ctx, Some(viewer)), visible::hidden_from_boards(ctx))?;
    let known: HashSet<String> = blocked.iter().cloned().collect();
    blocked.extend(hidden.iter().filter(|id| !known.contains(*id)).cloned());
    Ok(blocked)
}

/// `resolveRivalKey`: the account a key names, for somebody who shared that match.
async fn rival_of(ctx: &Ctx, viewer: &str, key: &str) -> Result<Option<String>, Fail> {
    let sql = r#"select "matchId", "userId" from ss_player_match where id = $1"#;
    let Some(row) = ctx.db.one("sSPlayerMatch.byId", sql, &[&key]).await? else { return Ok(None) };
    let (of, other): (String, String) = (row.try_get(0)?, row.try_get(1)?);
    if other == viewer || !is_account(&other) {
        return Ok(None);
    }
    let sql = r#"select id from ss_player_match where "matchId" = $1 and "userId" = $2 limit 1"#;
    if ctx.db.one("sSPlayerMatch.mine", sql, &[&of, &viewer]).await?.is_none() {
        return Ok(None);
    }
    let ids = [other.clone()];
    let (users, excluded) = tokio::try_join!(accounts(ctx, &ids), excluded(ctx, viewer))?;
    let named = users.get(&other).is_some_and(|user| listable(user, At::now()).is_some());
    Ok((named && !excluded.contains(&other)).then_some(other))
}

struct Matches {
    cursor: Option<String>,
    with: Option<String>,
}

impl Input for Matches {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Matches {
            cursor: given.query.text("cursor", 1..=200)?.map(str::to_owned),
            with: given.query.text("with", 1..=64)?.map(str::to_owned),
        })
    }
}

#[derive(Serialize)]
struct Other {
    kind: &'static str,
    name: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Match {
    id: String,
    ended_at: At,
    place: usize,
    players: usize,
    score: i32,
    max_combo: i32,
    solved: i32,
    missed: i32,
    finished: bool,
    others: Vec<Other>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MatchesPage {
    matches: Vec<Match>,
    next_cursor: Option<String>,
}

async fn matches(ctx: Ctx, asked: Matches) -> Result<Json<MatchesPage>, Fail> {
    let me = ctx.me()?.id.as_str();
    let rival = match &asked.with {
        Some(key) => match rival_of(&ctx, me, key).await? {
            Some(rival) => Some(rival),
            None => {
                return Err(Reply::code(404, "NOT_FOUND", "That doesn't exist (or was removed)").into());
            }
        },
        None => None,
    };
    let refused = || Reply::code(400, "INVALID_INPUT", "Check the form and try again").into();
    let cursor = asked.cursor.as_deref().map(|token| time_cursor::read(token, refused)).transpose()?;
    let mut sql = Sql::new(
        r#"select m.id, m.score, m."maxCombo", m."puzzlesSolved", m."puzzlesMissed", m."finishedAt",
            m."lastUpdateAt", s."endAt", m."matchId" from ss_player_match m join ss_match s on s.id = m."matchId"
            where s.status = 'FINISHED' and m."userId" = "#,
    );
    let of = sql.arg(me.to_owned());
    sql.push(&of);
    if let Some(rival) = rival {
        let rival = sql.arg(rival);
        sql.push(&format!(
            r#" and m."finishedAt" is not null and exists (select 1 from ss_player_match o
                where o."matchId" = m."matchId" and o."userId" = {rival} and o."finishedAt" is not null)"#
        ));
    }
    if let Some((at, id)) = cursor {
        let (at, id) = (sql.arg(at), sql.arg(id));
        sql.push(&format!(r#" and (m."lastUpdateAt" < {at} or m."lastUpdateAt" = {at} and m.id < {id})"#));
    }
    sql.push(&format!(r#" order by m."lastUpdateAt" desc, m.id desc limit {}"#, MATCHES_PAGE + 1));
    let rows = sql.all(&ctx.db, "sSPlayerMatch.page").await?;
    let page = &rows[..rows.len().min(MATCHES_PAGE)];

    let mut of_matches: Vec<String> = Vec::new();
    for row in page {
        of_matches.push(row.try_get(8)?);
    }
    let sql = r#"select "matchId", id, "userId", score from ss_player_match where "matchId" = any($1)"#;
    let mut seats: HashMap<String, Vec<(String, String, i32)>> = HashMap::new();
    if !of_matches.is_empty() {
        for row in &ctx.db.all("sSPlayerMatch.seats", sql, &[&of_matches]).await? {
            seats.entry(row.try_get(0)?).or_default().push((row.try_get(1)?, row.try_get(2)?, row.try_get(3)?));
        }
    }
    let mut lookup: HashSet<String> = HashSet::new();
    for row in page {
        let (own, of): (String, String) = (row.try_get(0)?, row.try_get(8)?);
        let others = seats.get(&of).into_iter().flatten();
        lookup.extend(
            others.filter(|(id, user, _)| *id != own && user != me && is_account(user)).map(|seat| seat.1.clone()),
        );
    }
    let (users, blocked) = if lookup.is_empty() {
        (HashMap::new(), Vec::new())
    } else {
        let ids: Vec<String> = lookup.into_iter().collect();
        tokio::try_join!(accounts(&ctx, &ids), visible::blocked(&ctx, Some(me)))?
    };
    let now = At::now();
    // `otherPlayerView`.
    let view = |user: &str| {
        let unnamed = |kind| Other { kind, name: None };
        if user.starts_with(TOMBSTONE) {
            return unnamed("deleted");
        }
        if user.starts_with(GUEST) {
            return unnamed("anonymous");
        }
        let Some(known) = users.get(user).filter(|u| !u.deleted && u.name.as_deref() != Some("Deleted user")) else {
            return unnamed("deleted");
        };
        let banned = known.banned_until.is_some_and(|until| until > now);
        match known.name.as_ref().filter(|name| !name.is_empty()) {
            Some(name) if !banned && !blocked.iter().any(|id| id == user) => {
                Other { kind: "player", name: Some(name.clone()) }
            }
            _ => unnamed("anonymous"),
        }
    };
    let mut found = Vec::new();
    let mut last = None;
    for row in page {
        let (id, of): (String, String) = (row.try_get(0)?, row.try_get(8)?);
        let (score, updated): (i32, At) = (row.try_get(1)?, row.try_get(6)?);
        let players = seats.get(&of).map_or(&[][..], Vec::as_slice);
        last = Some((updated, id.clone()));
        found.push(Match {
            ended_at: row.try_get::<_, Option<At>>(7)?.unwrap_or(updated),
            place: 1 + players.iter().filter(|(_, _, other)| *other > score).count(),
            players: players.len(),
            score,
            max_combo: row.try_get(2)?,
            solved: row.try_get(3)?,
            missed: row.try_get(4)?,
            finished: row.try_get::<_, Option<At>>(5)?.is_some(),
            others: players.iter().filter(|seat| seat.0 != id).map(|seat| view(&seat.1)).collect(),
            id,
        });
    }
    let next_cursor = last.filter(|_| rows.len() > MATCHES_PAGE).map(|(at, id)| time_cursor::write(at, &id));
    Ok(Json(MatchesPage { matches: found, next_cursor }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Rival {
    key: String,
    name: String,
    matches: i64,
    wins: i64,
    losses: i64,
    ties: i64,
    last_at: At,
}

#[derive(Serialize)]
struct Rivals {
    rivals: Vec<Rival>,
}

async fn rivals(ctx: Ctx, _: ()) -> Result<Json<Rivals>, Fail> {
    let me = ctx.me()?.id.as_str();
    let excluded = excluded(&ctx, me).await?;
    let (guest, tombstone) = (format!("{GUEST}%"), format!("{TOMBSTONE}%"));
    let sql = r#"select o."userId",
            (array_agg(o.id order by m."lastUpdateAt" desc, m.id desc))[1],
            count(*),
            count(*) filter (where m.score > o.score),
            count(*) filter (where m.score < o.score),
            count(*) filter (where m.score = o.score),
            max(m."lastUpdateAt")
        from ss_player_match m
        join ss_match s on s.id = m."matchId" and s.status = 'FINISHED'
        join ss_player_match o on o."matchId" = m."matchId" and o."userId" <> m."userId"
        where m."userId" = $1 and m."finishedAt" is not null and o."finishedAt" is not null
            and o."userId" not like $2 and o."userId" not like $3 and o."userId" <> all($4)
        group by o."userId" order by count(*) desc, max(m."lastUpdateAt") desc limit 50"#;
    let rows = ctx.db.all("sSPlayerMatch.rivals", sql, &[&me, &guest, &tombstone, &excluded]).await?;
    if rows.is_empty() {
        return Ok(Json(Rivals { rivals: Vec::new() }));
    }
    let ids = rows.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<String>, Fail>>()?;
    let users = accounts(&ctx, &ids).await?;
    let now = At::now();
    let mut found = Vec::new();
    for (row, id) in rows.iter().zip(&ids) {
        let Some(name) = users.get(id).and_then(|user| listable(user, now)) else { continue };
        found.push(Rival {
            key: row.try_get(1)?,
            name: name.to_owned(),
            matches: row.try_get(2)?,
            wins: row.try_get(3)?,
            losses: row.try_get(4)?,
            ties: row.try_get(5)?,
            last_at: row.try_get(6)?,
        });
    }
    found.sort_by_key(|rival| std::cmp::Reverse((rival.matches, rival.last_at)));
    Ok(Json(Rivals { rivals: found }))
}
