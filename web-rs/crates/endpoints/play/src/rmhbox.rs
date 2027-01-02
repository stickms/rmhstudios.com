//! RMHBox beside the hub: finished matches, a player's record, the leaderboard, prompt packs and removing a preset
//! (`app/routes/api/rmhbox/leaderboard.ts`, `lib/rmhbox/api`, `lib/party/packs.server.ts`). Presets are read and written
//! against each minigame's settings schema, a pack's lines against its game's rules, and a report files a case: those
//! stay Node's.

use std::collections::BTreeMap;

use http::{Method, header};
use serde::ser::{SerializeMap, Serializer};
use serde::{Deserialize, Serialize};
use tokio_postgres::Row;

use crate::cache::Keep;
use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY, Json, MAX_SAFE_INTEGER};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::Reply;
use crate::valid::{boolean, object};
use crate::visible;

/// `MAX_PACKS_PER_MEMBER`.
const MOST_PACKS: i64 = 10;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/rmhbox/history", history).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/rmhbox/stats", stats).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/rmhbox/leaderboard", leaderboard).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/rmhbox/packs", packs).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::DELETE, "/api/rmhbox/packs/$id", delete_pack).limit(WRITE),
        endpoint(Method::PATCH, "/api/rmhbox/packs/$id", set_pack).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::DELETE, "/api/rmhbox/presets/$id", delete_preset).limit(WRITE),
    ]
}

/// What both reads of a record take.
struct Asked {
    match_id: Option<String>,
    user_id: Option<String>,
    minigame: Option<String>,
    limit: Option<i64>,
    offset: i64,
}

fn asked(query: &Query) -> Result<Asked, Invalid> {
    let id = |name: &str| Ok::<_, Invalid>(query.text(name, 1..=64)?.map(str::to_owned));
    Ok(Asked {
        match_id: None,
        user_id: id("userId")?,
        minigame: id("minigame")?,
        // Clamped, not refused.
        limit: query.integer("limit", 1..=MAX_SAFE_INTEGER)?.map(|limit| limit.min(50)),
        offset: query.integer("offset", 0..=2_147_483_647)?.unwrap_or(0),
    })
}

struct History(Asked);

impl Input for History {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let match_id = given.query.text("matchId", 1..=64)?.map(str::to_owned);
        Ok(History(Asked { match_id, ..asked(given.query)? }))
    }
}

struct Stats(Asked);

impl Input for Stats {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let asked = asked(given.query)?;
        if asked.user_id.is_none() {
            return Err(Invalid::Query);
        }
        Ok(Stats(asked))
    }
}

struct Subject {
    id: String,
    name: String,
    image: Option<String>,
}

/// `resolveStatsAccess`: `full`, `totals`, `private`, or nobody at all.
async fn access(ctx: &Ctx, of: &str) -> Result<Option<(&'static str, Subject)>, Fail> {
    let now = At::now();
    let sql = r#"select u.id, coalesce(up."displayName", u.name, u.handle, ''), coalesce(up."customImage", u.image),
        u."playtimePrivacy"::text, u."bannedUntil"
        from "user" u left join user_profile up on up."userId" = u.id where u.id = $1"#;
    let Some(row) = ctx.db.one("user.statsSubject", sql, &[&of]).await? else { return Ok(None) };
    if row.try_get::<_, Option<At>>(4)?.is_some_and(|until| until > now) {
        return Ok(None);
    }
    let privacy: Option<&str> = row.try_get(3)?;
    let privacy = privacy.filter(|p| matches!(*p, "public" | "followers")).unwrap_or("private");
    let subject = Subject { id: row.try_get(0)?, name: row.try_get(1)?, image: row.try_get(2)? };
    let Some(viewer) = ctx.member().map(|user| user.id.as_str()) else {
        return Ok(Some((if privacy == "public" { "totals" } else { "private" }, subject)));
    };
    if viewer == of {
        return Ok(Some(("full", subject)));
    }
    let sql = r#"select "bannedUntil" from "user" where id = $1"#;
    let Some(row) = ctx.db.one("user.bannedUntil", sql, &[&viewer]).await? else { return Ok(None) };
    if row.try_get::<_, Option<At>>(0)?.is_some_and(|until| until > now) {
        return Ok(None);
    }
    let sql = r#"select id from user_block where ("blockerId" = $1 and "blockedId" = $2)
        or ("blockerId" = $2 and "blockedId" = $1) limit 1"#;
    if ctx.db.one("userBlock.pair", sql, &[&viewer, &of]).await?.is_some() {
        return Ok(None);
    }
    let allowed = match privacy {
        "public" => true,
        "followers" => {
            let sql = r#"select id from follow where "followerId" = $1 and "followingId" = $2 limit 1"#;
            ctx.db.one("follow.one", sql, &[&viewer, &of]).await?.is_some()
        }
        _ => false,
    };
    Ok(Some((if allowed { "full" } else { "private" }, subject)))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MatchPlayer {
    user_id: String,
    user_name: String,
    rank: i32,
    score: i32,
    was_winner: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    stats: Option<Json>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Match {
    id: String,
    minigame_id: String,
    lobby_id: String,
    started_at: At,
    ended_at: Option<At>,
    duration_ms: i32,
    winner_user_id: Option<String>,
    player_count: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    game_log: Option<Json>,
    #[serde(skip_serializing_if = "Option::is_none")]
    results: Option<Json>,
    players: Vec<MatchPlayer>,
}

const MATCH: &str = r#"m.id, m."minigameId", m."lobbyId", m."startedAt", m."endedAt", m."durationMs",
    m."winnerUserId", m."playerCount""#;

fn match_of(row: &Row) -> Result<Match, Fail> {
    Ok(Match {
        id: row.try_get(0)?,
        minigame_id: row.try_get(1)?,
        lobby_id: row.try_get(2)?,
        started_at: row.try_get(3)?,
        ended_at: row.try_get(4)?,
        duration_ms: row.try_get::<_, Option<i32>>(5)?.unwrap_or(0),
        winner_user_id: row.try_get(6)?,
        player_count: row.try_get(7)?,
        game_log: None,
        results: None,
        players: Vec::new(),
    })
}

/// The players of the matches, by placing.
async fn players(ctx: &Ctx, matches: &mut [Match], with_stats: bool) -> Result<(), Fail> {
    let ids: Vec<String> = matches.iter().map(|one| one.id.clone()).collect();
    let sql = r#"select "matchId", "userId", "userName", rank, score, "wasWinner", stats from rmhbox_match_player
        where "matchId" = any($1) order by rank"#;
    for row in &ctx.db.all("rmhboxMatchPlayer.ofMatches", sql, &[&ids]).await? {
        let of: &str = row.try_get(0)?;
        let player = MatchPlayer {
            user_id: row.try_get(1)?,
            user_name: row.try_get(2)?,
            rank: row.try_get(3)?,
            score: row.try_get(4)?,
            was_winner: row.try_get(5)?,
            stats: if with_stats { Some(row.try_get(6)?) } else { None },
        };
        if let Some(one) = matches.iter_mut().find(|one| one.id == of) {
            one.players.push(player);
        }
    }
    Ok(())
}

#[derive(Serialize)]
struct Matches {
    matches: Vec<Match>,
    total: i64,
    limit: i64,
    offset: i64,
}

async fn history(ctx: Ctx, History(asked): History) -> Result<Reply, Fail> {
    if let Some(id) = &asked.match_id {
        let sql = format!(r#"select {MATCH}, m."gameLog", m.results from rmhbox_match m where m.id = $1"#);
        let Some(row) = ctx.db.one("rmhboxMatch.one", &sql, &[id]).await? else {
            return Ok(Reply::error(404, "Match not found"));
        };
        let mut found = [match_of(&row)?];
        players(&ctx, &mut found, true).await?;
        let [mut found] = found;
        let viewer = ctx.member().map(|user| user.id.as_str());
        let detail =
            ctx.is_admin() || viewer.is_some_and(|viewer| found.players.iter().any(|player| player.user_id == viewer));
        let kept = |at: usize| -> Result<Json, Fail> {
            Ok(row.try_get::<_, Option<Json>>(at)?.filter(|_| detail).unwrap_or_default())
        };
        found.game_log = Some(kept(8)?);
        found.results = Some(kept(9)?);
        #[derive(Serialize)]
        struct One {
            r#match: Match,
        }
        return Reply::json(&One { r#match: found });
    }
    let limit = asked.limit.unwrap_or(20);
    let mut page = Matches { matches: Vec::new(), total: 0, limit, offset: asked.offset };
    if let Some(of) = &asked.user_id
        && !matches!(access(&ctx, of).await?, Some(("full", _)))
    {
        return Reply::json(&page);
    }
    let filtered = || {
        let mut sql = Sql::new(" from rmhbox_match m where true");
        if let Some(of) = &asked.user_id {
            let of = sql.arg(of.clone());
            sql.push(&format!(
                r#" and exists (select 1 from rmhbox_match_player p where p."matchId" = m.id and p."userId" = {of})"#
            ));
        }
        if let Some(minigame) = &asked.minigame {
            let minigame = sql.arg(minigame.clone());
            sql.push(&format!(r#" and m."minigameId" = {minigame}"#));
        }
        sql
    };
    let mut list = filtered();
    list.text = format!(
        r#"select {MATCH}{} order by m."startedAt" desc, m.id limit {limit} offset {}"#,
        list.text, asked.offset
    );
    let mut count = filtered();
    count.text = format!("select count(*){}", count.text);
    let (rows, count) =
        tokio::try_join!(list.all(&ctx.db, "rmhboxMatch.list"), count.one(&ctx.db, "rmhboxMatch.count"))?;
    page.matches = rows.iter().map(match_of).collect::<Result<_, _>>()?;
    page.total = count.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
    players(&ctx, &mut page.matches, false).await?;
    Reply::json(&page)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MinigameStats {
    games_played: f64,
    wins: f64,
    best_score: f64,
    total_score: f64,
    average_rank: Option<f64>,
}

/// In the order the stored object has them.
struct ByGame(Vec<(String, MinigameStats)>);

impl Serialize for ByGame {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let mut map = to.serialize_map(Some(self.0.len()))?;
        for (name, stats) in &self.0 {
            map.serialize_entry(name, stats)?;
        }
        map.end()
    }
}

/// `count`.
fn positive(row: &Json, name: &str) -> f64 {
    row.get(name).and_then(Json::as_f64).filter(|n| n.is_finite() && *n > 0.0).unwrap_or(0.0)
}

fn hundredths(value: f64) -> f64 {
    (value + 0.5).floor() / 100.0
}

/// `normalizeMinigameStats`.
fn by_game(stored: &Json) -> ByGame {
    let rows = stored.as_object().unwrap_or_default().iter().filter_map(|(name, row)| {
        let played = positive(row, "gamesPlayed");
        let ranks = positive(row, "totalRank");
        let mean = positive(row, "averageRank");
        (played != 0.0).then(|| {
            let stats = MinigameStats {
                games_played: played,
                wins: positive(row, "wins"),
                best_score: positive(row, "bestScore"),
                total_score: positive(row, "totalScore"),
                average_rank: if ranks > 0.0 {
                    Some(hundredths(ranks / played * 100.0))
                } else {
                    Some(mean).filter(|mean| *mean > 0.0)
                },
            };
            (name.clone(), stats)
        })
    });
    ByGame(rows.collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Global {
    total_games_played: i32,
    total_wins: i32,
    total_score: i32,
    total_play_time_ms: i32,
    current_win_streak: i32,
    best_win_streak: i32,
    win_rate: f64,
    favorite_minigame: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Recent {
    match_id: String,
    minigame_id: String,
    rank: i32,
    score: i32,
    was_winner: bool,
    player_count: i32,
    duration_ms: Option<i32>,
    played_at: At,
}

#[derive(Serialize)]
struct Player {
    id: String,
    name: String,
    image: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    access: &'static str,
    player: Player,
    global: Option<Global>,
    minigames: ByGame,
    recent_matches: Vec<Recent>,
}

async fn stats(ctx: Ctx, Stats(asked): Stats) -> Result<Reply, Fail> {
    let of = asked.user_id.unwrap_or_default();
    let Some((access, subject)) = access(&ctx, &of).await? else { return Ok(Reply::error(404, "Not found")) };
    let mut record = Record {
        access,
        player: Player { id: subject.id, name: subject.name, image: subject.image },
        global: None,
        minigames: ByGame(Vec::new()),
        recent_matches: Vec::new(),
    };
    if access == "private" {
        return Reply::json(&record);
    }
    let sql = r#"select "totalGamesPlayed", "totalWins", "totalScore", "totalPlayTimeMs", "currentWinStreak",
        "bestWinStreak", "minigameStats" from rmhbox_profile where "userId" = $1"#;
    let Some(row) = ctx.db.one("rmhboxProfile.one", sql, &[&of]).await? else { return Reply::json(&record) };
    let minigames = by_game(&row.try_get(6)?);
    let (played, wins): (i32, i32) = (row.try_get(0)?, row.try_get(1)?);
    // The one played most, then won most, then the first name.
    let favorite = minigames.0.iter().min_by(|(a, x), (b, y)| {
        y.games_played.total_cmp(&x.games_played).then(y.wins.total_cmp(&x.wins)).then(js::compare_ids(a, b))
    });
    record.global = Some(Global {
        total_games_played: played,
        total_wins: wins,
        total_score: row.try_get(2)?,
        total_play_time_ms: row.try_get(3)?,
        current_win_streak: row.try_get(4)?,
        best_win_streak: row.try_get(5)?,
        win_rate: if played > 0 { hundredths(f64::from(wins) / f64::from(played) * 10_000.0) } else { 0.0 },
        favorite_minigame: favorite.map(|(name, _)| name.clone()),
    });
    if access != "full" {
        return Reply::json(&record);
    }
    record.minigames = minigames;
    let mut sql = Sql::new(
        r#"select p.rank, p.score, p."wasWinner", m.id, m."minigameId", m."startedAt", m."durationMs",
        m."playerCount" from rmhbox_match_player p join rmhbox_match m on m.id = p."matchId" where p."userId" = "#,
    );
    let member = sql.arg(of);
    sql.push(&member);
    if let Some(minigame) = asked.minigame {
        let minigame = sql.arg(minigame);
        sql.push(&format!(r#" and m."minigameId" = {minigame}"#));
    }
    let limit = asked.limit.unwrap_or(20);
    sql.push(&format!(r#" order by p."createdAt" desc, p.id limit {limit} offset {}"#, asked.offset));
    for row in &sql.all(&ctx.db, "rmhboxMatchPlayer.recent").await? {
        record.recent_matches.push(Recent {
            rank: row.try_get(0)?,
            score: row.try_get(1)?,
            was_winner: row.try_get(2)?,
            match_id: row.try_get(3)?,
            minigame_id: row.try_get(4)?,
            played_at: row.try_get(5)?,
            duration_ms: row.try_get(6)?,
            player_count: row.try_get(7)?,
        });
    }
    Reply::json(&record)
}

/// `BoardRow`, as Node keeps it.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BoardRow {
    user_id: String,
    user_name: String,
    score: i64,
    games_played: i64,
    wins: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    rank: i64,
    user_id: String,
    user_name: String,
    avatar_url: Option<String>,
    value: i64,
    games_played: i64,
    wins: i64,
}

fn value(metric: &str, score: i64, games: i64, wins: i64) -> i64 {
    match metric {
        "wins" => wins,
        "games" => games,
        _ => score,
    }
}

/// The rows of one window or one minigame, the best first, for every viewer.
async fn aggregated(
    ctx: &Ctx,
    key: String,
    metric: &str,
    since: Option<i64>,
    minigame: Option<&str>,
) -> Result<Vec<BoardRow>, Fail> {
    let load = async || {
        let mut sql = Sql::new(
            r#"select p."userId", p."userName", coalesce(sum(p.score), 0)::int8, count(p.id),
            coalesce(w.wins, 0) from rmhbox_match_player p"#,
        );
        let filter = match (minigame, since) {
            (Some(minigame), _) => {
                let minigame = sql.arg(minigame.to_owned());
                format!(r#"x."matchId" in (select id from rmhbox_match where "minigameId" = {minigame})"#)
            }
            (None, since) => {
                let since = sql.arg(At::now().plus(-since.unwrap_or(0)));
                format!(r#"x."createdAt" >= {since}"#)
            }
        };
        sql.push(&format!(
            r#" left join (select x."userId", count(x.id) as wins from rmhbox_match_player x
                where {filter} and x."wasWinner" group by x."userId") w on w."userId" = p."userId"
            where {} group by p."userId", p."userName", w.wins"#,
            filter.replace("x.", "p.")
        ));
        let mut board = Vec::new();
        for row in &sql.all(&ctx.db, "rmhboxMatchPlayer.board").await? {
            board.push(BoardRow {
                user_id: row.try_get(0)?,
                user_name: row.try_get(1)?,
                score: row.try_get(2)?,
                games_played: row.try_get(3)?,
                wins: row.try_get(4)?,
            });
        }
        board.sort_by_key(|row| std::cmp::Reverse(value(metric, row.score, row.games_played, row.wins)));
        Ok(board)
    };
    Ok((*ctx.cache.get(&key, Keep::ms(60_000), load).await?).clone())
}

struct Ranking {
    period: String,
    minigame: Option<String>,
    metric: String,
    limit: i64,
    offset: i64,
}

impl Input for Ranking {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        let whole = |name: &str, fallback: i64, least: i64, most: i64| {
            let text = query.first(name).map(js::trim);
            let shaped = |text: &&str| {
                let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
                !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
            };
            // What is not all digits is a text to `Number.isSafeInteger`, and the fallback.
            let number = text.filter(shaped).map(js::number).filter(|n| n.abs() <= MAX_SAFE_INTEGER as f64);
            number.map_or(fallback, |n| n as i64).clamp(least, most)
        };
        Ok(Ranking {
            period: query.first("period").unwrap_or("all-time").to_owned(),
            minigame: query.first("minigame").map(str::to_owned),
            metric: query.first("metric").unwrap_or("score").to_owned(),
            limit: whole("limit", 20, 1, 50),
            offset: whole("offset", 0, 0, 2_147_483_647),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Sliced<'a> {
    entries: Vec<Entry>,
    total: i64,
    metric: &'a str,
    user_rank: Option<i64>,
    period: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    minigame: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AllTime<'a> {
    entries: Vec<Entry>,
    total: i64,
    period: &'a str,
    metric: &'a str,
    user_rank: Option<i64>,
}

async fn leaderboard(ctx: Ctx, asked: Ranking) -> Result<Reply, Fail> {
    // `rateLimit`, which counts in the process.
    const BOARD: Limit = Limit::new("rmhbox-lb", 30.0, 60_000);
    if let Some(refused) = ctx.limiter.check_here(&BOARD, &ctx.ip()) {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Limited {
            error: &'static str,
            retry_after: i64,
        }
        let after = refused.headers.get(header::RETRY_AFTER).and_then(|after| after.to_str().ok()?.parse().ok());
        let body = Limited { error: "Rate limit exceeded", retry_after: after.unwrap_or(60) };
        return Ok(Reply::json(&body)?.status(http::StatusCode::TOO_MANY_REQUESTS));
    }
    ranked(&ctx, &asked).await.or_else(|error| {
        eprintln!("[api] rmhbox leaderboard: {error:?}");
        Ok(Reply::error(500, "Internal server error"))
    })
}

async fn ranked(ctx: &Ctx, asked: &Ranking) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let (metric, period) = (asked.metric.as_str(), asked.period.as_str());
    let minigame = asked.minigame.as_deref().filter(|minigame| !minigame.is_empty());
    let hidden = visible::hidden_from_boards(ctx).await?;
    let window = match period {
        "weekly" => Some(7 * DAY),
        "monthly" => Some(30 * DAY),
        _ => None,
    };
    if minigame.is_some() || window.is_some() {
        let key = match minigame {
            Some(minigame) => format!("rmhbox-lb:minigame:{minigame}:{metric}"),
            None => format!("rmhbox-lb:period:{period}:{metric}"),
        };
        let mut board = aggregated(ctx, key, metric, window, minigame).await?;
        board.retain(|row| !hidden.contains(&row.user_id) || Some(row.user_id.as_str()) == viewer);
        let total = board.len() as i64;
        let user_rank = viewer.and_then(|viewer| board.iter().position(|row| row.user_id == viewer));
        let entries = board
            .into_iter()
            .skip(asked.offset as usize)
            .take(asked.limit as usize)
            .zip(asked.offset + 1..)
            .map(|(row, rank)| Entry {
                rank,
                value: value(metric, row.score, row.games_played, row.wins),
                user_id: row.user_id,
                user_name: row.user_name,
                avatar_url: None,
                games_played: row.games_played,
                wins: row.wins,
            })
            .collect();
        let user_rank = user_rank.map(|at| at as i64 + 1);
        return Reply::json(&Sliced { entries, total, metric, user_rank, period, minigame });
    }
    let field = match metric {
        "wins" => r#""totalWins""#,
        "games" => r#""totalGamesPlayed""#,
        _ => r#""totalScore""#,
    };
    // A profile reset by account deletion has no games and is never listed.
    let listed = r#"p."totalGamesPlayed" > 0 and p."userId" <> all($1)"#;
    let list = format!(
        r#"select p."userId", coalesce(up."displayName", u.name, 'Unknown'), coalesce(up."customImage", u.image),
        p."totalScore", p."totalGamesPlayed", p."totalWins"
        from rmhbox_profile p left join "user" u on u.id = p."userId"
        left join user_profile up on up."userId" = u.id
        where {listed} order by p.{field} desc, p.id limit $2 offset $3"#
    );
    let count = format!("select count(*) from rmhbox_profile p where {listed}");
    let hidden_ids: &[String] = &hidden;
    let args: [&dyn Arg; 3] = [&hidden_ids, &asked.limit, &asked.offset];
    let (rows, total) = tokio::try_join!(
        ctx.db.all("rmhboxProfile.board", &list, &args),
        ctx.db.one("rmhboxProfile.count", &count, &args[..1]),
    )?;
    let mut entries = Vec::new();
    for (row, rank) in rows.iter().zip(asked.offset + 1..) {
        let (score, games, wins): (i32, i32, i32) = (row.try_get(3)?, row.try_get(4)?, row.try_get(5)?);
        entries.push(Entry {
            rank,
            user_id: row.try_get(0)?,
            user_name: row.try_get(1)?,
            avatar_url: row.try_get(2)?,
            value: value(metric, score.into(), games.into(), wins.into()),
            games_played: games.into(),
            wins: wins.into(),
        });
    }
    let mut user_rank = None;
    if let Some(viewer) = viewer {
        let sql = format!(r#"select {field} from rmhbox_profile where "userId" = $1"#);
        if let Some(row) = ctx.db.one("rmhboxProfile.mine", &sql, &[&viewer]).await? {
            let mine: i32 = row.try_get(0)?;
            let sql = format!(r#"select count(*) from rmhbox_profile where {field} > $1 and "userId" <> all($2)"#);
            let above = ctx.db.one("rmhboxProfile.above", &sql, &[&mine, &hidden_ids]).await?;
            user_rank = Some(above.map(|row| row.try_get(0)).transpose()?.unwrap_or(0_i64) + 1);
        }
    }
    let total = total.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
    Reply::json(&AllTime { entries, total, period, metric, user_rank })
}

#[derive(Serialize)]
struct Writer {
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Pack {
    id: String,
    code: String,
    name: String,
    game: String,
    prompt_count: i32,
    featured: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    hidden: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    moderated: Option<bool>,
    mine: bool,
    author: Writer,
}

#[derive(Serialize)]
struct Shelves {
    featured: Vec<Pack>,
    recent: Vec<Pack>,
    mine: Vec<Pack>,
}

async fn shelf(ctx: &Ctx, filter: &str, take: i64, args: &[&dyn Arg]) -> Result<Vec<Pack>, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let sql = format!(
        r#"select p.id, p.code, p.name, p.game, p."promptCount", p.featured, p.hidden, p."moderatedAt", p."ownerId",
        coalesce(up."displayName", u.name), u.handle from rmhbox_pack p join "user" u on u.id = p."ownerId"
        left join user_profile up on up."userId" = u.id
        where {filter} order by p."createdAt" desc, p.id limit {take}"#
    );
    let rows = ctx.db.all("rmhboxPack.shelf", &sql, args).await?;
    rows.iter()
        .map(|row| {
            let mine = viewer == Some(row.try_get::<_, &str>(8)?);
            let trusted = mine || ctx.is_admin();
            let moderated: Option<At> = row.try_get(7)?;
            Ok(Pack {
                id: row.try_get(0)?,
                code: row.try_get(1)?,
                name: row.try_get(2)?,
                game: row.try_get(3)?,
                prompt_count: row.try_get(4)?,
                featured: row.try_get(5)?,
                hidden: trusted.then(|| row.try_get(6)).transpose()?,
                moderated: (trusted && moderated.is_some()).then_some(true),
                mine,
                author: Writer { name: row.try_get(9)?, handle: row.try_get(10)? },
            })
        })
        .collect()
}

async fn packs(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone());
    let shown = "not p.hidden and p.\"moderatedAt\" is null and p.featured = ";
    let (on, off) = (format!("{shown}true"), format!("{shown}false"));
    let (featured, recent) = tokio::try_join!(shelf(&ctx, &on, 12, &[]), shelf(&ctx, &off, 30, &[]))?;
    let mine = match &viewer {
        Some(viewer) => shelf(&ctx, r#"p."ownerId" = $1"#, MOST_PACKS, &[viewer]).await?,
        None => Vec::new(),
    };
    let shelves = Shelves { featured, recent, mine };
    Ok(Reply::json(&shelves)?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn delete_pack(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"delete from rmhbox_pack where id = $1 and ($2 or "ownerId" = $3) returning id"#;
    let admin = ctx.is_admin();
    let gone = ctx.db.all("rmhboxPack.delete", sql, &[&ctx.param("id"), &admin, me]).await?;
    if gone.len() != 1 {
        return Ok(Reply::error(404, "Not found"));
    }
    Reply::json(&Done { ok: true })
}

/// `adminPackSchema`.
struct Shelve {
    featured: Option<bool>,
    hidden: Option<bool>,
}

impl Input for Shelve {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Shelve { featured: fields.maybe("featured", boolean)?, hidden: fields.maybe("hidden", boolean)? })
    }
}

async fn set_pack(ctx: Ctx, asked: Shelve) -> Result<Reply, Fail> {
    let id = ctx.param("id").to_owned();
    let asks = asked.hidden == Some(false) || asked.featured == Some(true);
    let mut changed = BTreeMap::new();
    if let Some(featured) = asked.featured {
        changed.insert("featured", featured);
    }
    if let Some(hidden) = asked.hidden {
        changed.insert("hidden", hidden);
        if hidden {
            changed.insert("featured", false);
        }
    }
    let mut sql = Sql::default();
    let set: Vec<String> =
        changed.into_iter().map(|(column, value)| format!("{column} = {}", sql.arg(value))).collect();
    let mut set = set.join(", ");
    if asked.hidden.is_some() {
        set.push_str(r#", "autoHiddenAt" = null"#);
    }
    let id_place = sql.arg(id.clone());
    let mut held = format!("where id = {id_place}");
    if asks {
        held.push_str(r#" and "moderatedAt" is null"#);
    }
    sql.text = if set.is_empty() {
        format!("select id from rmhbox_pack {held}")
    } else {
        format!("update rmhbox_pack set {set} {held} returning id")
    };
    // What the database refuses is "not found" to Node.
    let Ok(done) = sql.all(&ctx.db, "rmhboxPack.adminSet").await else {
        return Ok(Reply::error(404, "Not found"));
    };
    if done.len() == 1 {
        return Reply::json(&Done { ok: true });
    }
    let sql = r#"select 1 from rmhbox_pack where id = $1"#;
    if asks && matches!(ctx.db.one("rmhboxPack.byId", sql, &[&id]).await, Ok(Some(_))) {
        return Ok(Reply::code(403, "FORBIDDEN", "You don't have access to this"));
    }
    Ok(Reply::error(404, "Not found"))
}

async fn delete_preset(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"delete from rmhbox_settings_preset where id = $1 and "userId" = $2 returning id"#;
    if ctx.db.all("rmhboxSettingsPreset.delete", sql, &[&ctx.param("id"), me]).await?.is_empty() {
        return Ok(Reply::code(404, "not-found", "Not found"));
    }
    Reply::json(&Done { ok: true })
}
