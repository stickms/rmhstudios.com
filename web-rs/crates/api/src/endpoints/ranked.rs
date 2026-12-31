//! Ratings and ladders (`lib/ranked`), challenging somebody and acting on a challenge.

use std::collections::HashMap;
use std::sync::Arc;

use http::{Method, StatusCode};
use serde::Serialize;
use tokio_postgres::Row;

use crate::App;
use crate::db::{Arg, Sql};
use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{At, DAY};
use crate::limit::{Limit, READ};
use crate::notify::{self, Notice, Preview, Type};
use crate::people::{self, Person};
use crate::play_lists::{RankTier, RankedGame};
use crate::reply::{Json, Reply};
use crate::{progress, valid, visible};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/ranked", overview).for_whom(Who::Anybody),
        endpoint(Method::POST, "/api/ranked", issue).empty_body(),
        endpoint(Method::POST, "/api/ranked/challenge/$id", act).empty_body(),
        endpoint(Method::GET, "/api/ranked/standing", standing).limit(READ),
        endpoint(Method::GET, "/api/ranked/$game/leaderboard", ladder)
            .for_whom(Who::Unasked)
            .limit(READ)
            .cached(Cached::public(30).shared(60)),
    ]
}

// ── Tiers (`tiers.ts`) ─────────────────────────────────────────────────────

/// `tierForRating`: the first it reaches, and the lowest for any other.
fn tier_of(app: &App, rating: i32) -> Result<RankTier, Fail> {
    let tiers = &app.build.play.rank_tiers;
    let tier = tiers.iter().find(|tier| rating >= tier.min).or(tiers.last());
    tier.cloned().ok_or_else(|| Fail::broke("there are no tiers"))
}

// ── Seasons (`season.ts`, on the clock of `lib/seasons/clock.ts`) ──────────

/// 2026-07-07 and 2026-01-05, when the shared clock and the older ranked calendar began.
const CLOCK_EPOCH: i64 = 1_783_382_400_000;
const LEGACY_EPOCH: i64 = 1_767_571_200_000;
const SEASON: i64 = 56 * DAY;
/// Ranked season 7 is the clock's season 4, from 2026-12-22 on.
const OFFSET: i64 = 3;
const CUTOVER: i64 = CLOCK_EPOCH + 3 * SEASON;
const PLACEMENTS: i32 = 5;

fn season_at(at: At) -> i32 {
    let season = if at.0 >= CUTOVER {
        (at.0 - CLOCK_EPOCH).div_euclid(SEASON) + 1 + OFFSET
    } else {
        ((at.0 - LEGACY_EPOCH).div_euclid(SEASON) + 1).clamp(1, 6)
    };
    season as i32
}

/// When a season starts and ends.
fn window(season: i32) -> (i64, i64) {
    let season = i64::from(season);
    if season > 6 {
        let start = CLOCK_EPOCH + (season - OFFSET - 1) * SEASON;
        return (start, start + SEASON);
    }
    let start = LEGACY_EPOCH + (season - 1) * SEASON;
    (start, if season == 6 { CUTOVER } else { start + SEASON })
}

fn progress(now: At) -> f64 {
    let (start, end) = window(season_at(now));
    (((now.0 - start) as f64) / ((end - start) as f64)).clamp(0.0, 1.0)
}

fn idle_days(last: Option<At>, now: At) -> i64 {
    last.map_or(0, |last| (now.0 - last.0).div_euclid(DAY).max(0))
}

/// `applyDecay`: ten points a day after fourteen idle ones, never below 1200. The rating and what was shed.
fn decayed(rating: i32, last: Option<At>, now: At) -> (i32, i32) {
    let overdue = idle_days(last, now) - 14;
    if rating <= 1200 || overdue <= 0 {
        return (rating, 0);
    }
    let shed = overdue.saturating_mul(10).min(i64::from(rating - 1200)) as i32;
    (rating - shed, shed)
}

// ── The viewer's own (`ranked.server.ts`) ──────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Rating {
    id: String,
    user_id: String,
    game: String,
    rating: i32,
    tier: RankTier,
    wins: i32,
    losses: i32,
    draws: i32,
    updated_at: At,
}

#[derive(Serialize)]
struct Challenge {
    id: String,
    game: String,
    status: String,
    user: Arc<Person>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Overview {
    games: Vec<RankedGame>,
    signed_in: bool,
    ratings: Vec<Rating>,
    incoming: Vec<Challenge>,
    outgoing: Vec<Challenge>,
}

async fn challenges(app: &App, me: &str, mine: &str, theirs: &str) -> Result<Vec<Challenge>, Fail> {
    let sql = format!(
        r#"select id, game, status, "{theirs}" from ranked_challenge
        where "{mine}" = $1 and status in ('pending', 'accepted') order by "createdAt" desc, id limit 50"#
    );
    let rows = app.db.all("rankedChallenge.open", &sql, &[&me]).await?;
    let ids = rows.iter().map(|row| Ok(row.try_get(3)?)).collect::<Result<Vec<String>, Fail>>()?;
    let people = people::fresh(app, &ids).await?;
    rows.iter()
        .zip(&ids)
        .map(|(row, id)| {
            let user = people.get(id).cloned().ok_or_else(|| Fail::broke("a challenge with nobody"))?;
            Ok(Challenge { id: row.try_get(0)?, game: row.try_get(1)?, status: row.try_get(2)?, user })
        })
        .collect()
}

async fn overview(ctx: Ctx, (): ()) -> Result<Json<Overview>, Fail> {
    let games = ctx.build.play.ranked_games.clone();
    let Some(me) = ctx.member().map(|user| user.id.clone()) else {
        let (ratings, incoming, outgoing) = Default::default();
        return Ok(Json(Overview { games, signed_in: false, ratings, incoming, outgoing }));
    };
    let sql = r#"select id, "userId", game, rating, wins, losses, draws, "updatedAt" from elo_rating
        where "userId" = $1 order by rating desc"#;
    let args: [&dyn Arg; 1] = [&me];
    let (rows, incoming, outgoing) = tokio::try_join!(
        ctx.db.all("eloRating.ofMember", sql, &args),
        challenges(&ctx, &me, "opponentId", "challengerId"),
        challenges(&ctx, &me, "challengerId", "opponentId"),
    )?;
    let ratings = rows
        .iter()
        .map(|row| {
            let rating: i32 = row.try_get(3)?;
            Ok(Rating {
                id: row.try_get(0)?,
                user_id: row.try_get(1)?,
                game: row.try_get(2)?,
                rating,
                tier: tier_of(&ctx, rating)?,
                wins: row.try_get(4)?,
                losses: row.try_get(5)?,
                draws: row.try_get(6)?,
                updated_at: row.try_get(7)?,
            })
        })
        .collect::<Result<_, Fail>>()?;
    Ok(Json(Overview { games, signed_in: true, ratings, incoming, outgoing }))
}

// ── Standing (`getStandings`) ──────────────────────────────────────────────

/// `PLACE_SCAN_CAP`: past this many above them the place is "beyond the cap".
const PLACE_SCAN: usize = 5000;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Standing {
    game: String,
    name: String,
    played: bool,
    rating: Option<i32>,
    tier: Option<String>,
    tier_id: Option<String>,
    provisional: bool,
    placements_left: i32,
    wins: i32,
    losses: i32,
    draws: i32,
    place: Option<usize>,
    beyond_cap: bool,
    of: Option<i64>,
    shed: i32,
    idle_days: i64,
}

/// The placed, visible players of a game this season.
fn ladder_of(select: &str, game: &str, season: i32, hidden: &[String]) -> Sql {
    let mut sql = Sql::new(select);
    let (game, season) = (sql.arg(game.to_owned()), sql.arg(season));
    sql.push(&format!(r#" from ranked_season_rating where game = {game} and season = {season}"#));
    sql.push(r#" and "placementsLeft" = 0"#);
    if !hidden.is_empty() {
        let hidden = sql.arg(hidden.to_vec());
        sql.push(&format!(r#" and "userId" <> all({hidden})"#));
    }
    sql
}

/// `placeOf` and `ladderSize`.
async fn place(
    app: &App,
    game: &str,
    shown: i32,
    now: At,
    hidden: &[String],
) -> Result<(Option<usize>, bool, i64), Fail> {
    let season = season_at(now);
    let mut above = ladder_of(r#"select rating, "lastPlayedAt""#, game, season, hidden);
    let rating = above.arg(shown);
    above.push(&format!(" and rating > {rating} order by rating desc, id limit {PLACE_SCAN}"));
    let size = ladder_of("select count(*)", game, season, hidden);
    let (rows, size) = tokio::try_join!(
        above.all(&app.read, "rankedSeasonRating.above"),
        size.one(&app.read, "rankedSeasonRating.size"),
    )?;
    let size = size.map_or(Ok(0), |row| row.try_get::<_, i64>(0))?;
    if rows.len() >= PLACE_SCAN {
        return Ok((None, true, size));
    }
    let mut place = 1;
    for row in &rows {
        place += usize::from(decayed(row.try_get(0)?, row.try_get(1)?, now).0 > shown);
    }
    Ok((Some(place), false, size))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Standings {
    season: i32,
    ends_at: At,
    progress: f64,
    games: Vec<Standing>,
}

async fn standing(ctx: Ctx, (): ()) -> Result<Json<Standings>, Fail> {
    let me = &ctx.me()?.id;
    let now = At::now();
    let season = season_at(now);
    let played = &ctx.build.play.ranked_games;
    let ids: Vec<&str> = played.iter().map(|game| game.id.as_str()).collect();
    let sql = r#"select game, rating, wins, losses, draws, "placementsLeft", "lastPlayedAt" from ranked_season_rating
        where "userId" = $1 and season = $2 and game = any($3)"#;
    let args: [&dyn Arg; 3] = [me, &season, &ids];
    let (rows, hidden) =
        tokio::try_join!(ctx.db.all("rankedSeasonRating.ofMember", sql, &args), visible::hidden_from_boards(&ctx),)?;
    let mine = rows.iter().map(|row| Ok((row.try_get(0)?, row))).collect::<Result<HashMap<String, &Row>, Fail>>()?;
    let on_ladder = !hidden.contains(me);

    let mut games = Vec::new();
    for game in played {
        let mut one = Standing {
            game: game.id.clone(),
            name: game.name.clone(),
            played: false,
            rating: None,
            tier: None,
            tier_id: None,
            provisional: true,
            placements_left: PLACEMENTS,
            wins: 0,
            losses: 0,
            draws: 0,
            place: None,
            beyond_cap: false,
            of: None,
            shed: 0,
            idle_days: 0,
        };
        if let Some(row) = mine.get(&game.id) {
            let (stored, placements, last): (i32, i32, Option<At>) =
                (row.try_get(1)?, row.try_get(5)?, row.try_get(6)?);
            one.played = true;
            one.provisional = placements > 0;
            one.placements_left = placements;
            one.wins = row.try_get(2)?;
            one.losses = row.try_get(3)?;
            one.draws = row.try_get(4)?;
            one.idle_days = idle_days(last, now);
            if !one.provisional {
                let (rating, shed) = decayed(stored, last, now);
                one.rating = Some(rating);
                let tier = tier_of(&ctx, rating)?;
                (one.tier, one.tier_id) = (Some(tier.label), Some(tier.key));
                one.shed = shed;
                if on_ladder {
                    let (at, beyond, of) = place(&ctx, &game.id, rating, now, &hidden).await?;
                    (one.place, one.beyond_cap, one.of) = (at, beyond, Some(of));
                }
            }
        }
        games.push(one);
    }
    Ok(Json(Standings { season, ends_at: At(window(season).1), progress: progress(now), games }))
}

// ── A game's ladder ────────────────────────────────────────────────────────

struct Scope {
    lifetime: bool,
}

impl Input for Scope {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let scope = given.query.one_of("scope", &["season", "lifetime"])?;
        Ok(Scope { lifetime: scope == Some("lifetime") })
    }
}

#[derive(Serialize)]
struct Place {
    rank: usize,
    rating: i32,
    tier: RankTier,
    wins: i32,
    losses: i32,
    draws: i32,
    user: Option<Arc<Person>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Ladder {
    game: String,
    game_name: String,
    scope: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    season: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    season_ends_at: Option<At>,
    #[serde(skip_serializing_if = "Option::is_none")]
    season_progress: Option<f64>,
    leaderboard: Vec<Place>,
}

struct Held {
    user: String,
    rating: i32,
    wins: i32,
    losses: i32,
    draws: i32,
}

async fn ladder(ctx: Ctx, scope: Scope) -> Result<Reply, Fail> {
    let game = ctx.param("game").to_owned();
    let Some(known) = ctx.build.play.ranked_games.iter().find(|known| known.id == game) else {
        return Err(Fail::thrown(404, "NOT_FOUND", "That doesn't exist (or was removed)"));
    };
    let game_name = known.name.clone();
    let now = At::now();
    let season = season_at(now);
    let hidden = visible::hidden_from_boards(&ctx).await?;
    let sql = if scope.lifetime {
        let mut sql = Sql::new(r#"select "userId", rating, wins, losses, draws from elo_rating where"#);
        let of = sql.arg(game.clone());
        sql.push(&format!(" game = {of}"));
        if !hidden.is_empty() {
            let hidden = sql.arg(hidden.to_vec());
            sql.push(&format!(r#" and "userId" <> all({hidden})"#));
        }
        sql.push(" order by rating desc, id limit 100");
        sql
    } else {
        let columns = r#"select "userId", rating, wins, losses, draws, "lastPlayedAt""#;
        let mut sql = ladder_of(columns, &game, season, &hidden);
        sql.push(" order by rating desc, id limit 300");
        sql
    };
    let rows = sql.all(&ctx.read, "ranked.ladder").await?;
    let mut held = Vec::with_capacity(rows.len());
    for row in &rows {
        let stored: i32 = row.try_get(1)?;
        let rating = if scope.lifetime { stored } else { decayed(stored, row.try_get(5)?, now).0 };
        held.push(Held {
            user: row.try_get(0)?,
            rating,
            wins: row.try_get(2)?,
            losses: row.try_get(3)?,
            draws: row.try_get(4)?,
        });
    }
    if !scope.lifetime {
        // Decay is applied on reading, and the order follows it.
        held.sort_by_key(|held| std::cmp::Reverse(held.rating));
        held.truncate(100);
    }
    let ids: Vec<String> = held.iter().map(|held| held.user.clone()).collect();
    let people = people::fresh(&ctx, &ids).await?;
    let leaderboard = held
        .into_iter()
        .zip(1..)
        .map(|(held, rank)| {
            Ok(Place {
                rank,
                rating: held.rating,
                tier: tier_of(&ctx, held.rating)?,
                wins: held.wins,
                losses: held.losses,
                draws: held.draws,
                user: people.get(&held.user).cloned(),
            })
        })
        .collect::<Result<_, Fail>>()?;
    let seasonal = !scope.lifetime;
    let answer = Ladder {
        game,
        game_name,
        scope: if seasonal { "season" } else { "lifetime" },
        season: seasonal.then_some(season),
        season_ends_at: seasonal.then(|| At(window(season).1)),
        season_progress: seasonal.then(|| progress(now)),
        leaderboard,
    };
    Reply::json(&answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_season_is_the_one_typescript_says() {
        assert_eq!(At::parse("2026-07-07T00:00:00Z").map(|at| at.0), Some(CLOCK_EPOCH));
        assert_eq!(At::parse("2026-01-05T00:00:00Z").map(|at| at.0), Some(LEGACY_EPOCH));
        assert_eq!(At::parse("2026-12-22T00:00:00Z").map(|at| at.0), Some(CUTOVER));
        assert_eq!((season_at(At(CUTOVER - 1)), season_at(At(CUTOVER))), (6, 7));
        let now = At::parse("2026-12-30T00:00:00Z").unwrap();
        assert_eq!(decayed(1500, Some(now.plus(-20 * DAY)), now), (1440, 60));
        assert_eq!(decayed(1210, Some(now.plus(-20 * DAY)), now), (1200, 10));
    }
}

// ── Challenging (`ranked.server.ts`, `ranked.challenge.$id.server.ts`) ─────

struct Issue {
    game: String,
    opponent: String,
}

impl Input for Issue {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = valid::object(given.body).map_err(|_| Invalid::Body)?;
        let game = body.must("game", valid::text(0..=40)).map_err(|_| Invalid::Body)?;
        let opponent = body.must("opponent", valid::text(1..=64)).map_err(|_| Invalid::Body)?;
        Ok(Issue { game: game.to_owned(), opponent: opponent.to_owned() })
    }
}

#[derive(Serialize)]
struct Issued {
    success: bool,
    id: String,
}

async fn issue(ctx: Ctx, asked: Issue) -> Result<Reply, Fail> {
    const BY_ADDRESS: Limit = Limit::new("ranked-challenge", 20.0, 60_000);
    let me = ctx.me()?;
    if ctx.limiter.check_here(&BY_ADDRESS, &ctx.ip()).is_some() {
        return Ok(Reply::error(429, "Too many requests"));
    }
    if !ctx.build.play.ranked_games.iter().any(|game| game.id == asked.game) {
        return Ok(Reply::error(400, "Unknown game"));
    }
    let sql = r#"select id from "user" where id = $1 or handle = $1 limit 1"#;
    let Some(row) = ctx.db.one("user.byIdOrHandle", sql, &[&asked.opponent]).await? else {
        return Ok(Reply::error(404, "Player not found"));
    };
    let opponent: String = row.try_get(0)?;
    if opponent == me.id {
        return Ok(Reply::error(400, "You can't challenge yourself"));
    }
    let sql = r#"select id from ranked_challenge where game = $1 and status in ('pending', 'accepted')
        and (("challengerId" = $2 and "opponentId" = $3) or ("challengerId" = $3 and "opponentId" = $2)) limit 1"#;
    if ctx.db.one("rankedChallenge.duplicate", sql, &[&asked.game, &me.id, &opponent]).await?.is_some() {
        return Ok(Reply::error(400, "You already have an open challenge for this game"));
    }
    let challenge = id::cuid();
    let sql = r#"insert into ranked_challenge (id, game, "challengerId", "opponentId") values ($1, $2, $3, $4)"#;
    ctx.db.all("rankedChallenge.create", sql, &[&challenge, &asked.game, &me.id, &opponent]).await?;

    let name = me.name.as_deref().unwrap_or("Someone");
    notify::create(
        &ctx.app,
        &Notice {
            actor: Some(&me.id),
            entity: Some(("ranked", &challenge)),
            preview: Preview::key("ranked-challenge", vec![("name", name.into())]),
            link: Some("/ranked"),
            ..Notice::new(&opponent, Type::System)
        },
    )
    .await;
    Ok(Reply::json(&Issued { success: true, id: challenge })?.status(StatusCode::CREATED))
}

#[derive(Clone, Copy)]
enum Act {
    Accept,
    Decline,
    /// 'win', 'loss' or 'draw', as the reporter saw it.
    Report(&'static str),
}

impl Input for Act {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = valid::object(given.body).map_err(|_| Invalid::Body)?;
        let action = body.must("action", valid::one_of(&["accept", "decline", "report"])).map_err(|_| Invalid::Body)?;
        Ok(match action {
            "accept" => Act::Accept,
            "decline" => Act::Decline,
            _ => Act::Report(body.must("result", valid::one_of(&["win", "loss", "draw"])).map_err(|_| Invalid::Body)?),
        })
    }
}

#[derive(Serialize)]
struct Done {
    success: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Reported {
    success: bool,
    rated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    challenger_rating: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    opponent_rating: Option<i32>,
}

/// Rated results one pair of accounts can settle in one game per rolling day.
const PAIR_RATED_PER_DAY: i64 = 2;

async fn act(ctx: Ctx, asked: Act) -> Result<Reply, Fail> {
    const BY_ADDRESS: Limit = Limit::new("ranked-act", 30.0, 60_000);
    const BY_MEMBER: Limit = Limit::new("ranked-act-user", 30.0, 60_000);
    let me = &ctx.me()?.id;
    if ctx.limiter.check_here(&BY_ADDRESS, &ctx.ip()).is_some() || ctx.limiter.check_here(&BY_MEMBER, me).is_some() {
        return Ok(Reply::error(429, "Too many requests"));
    }
    let sql = r#"select id, game, "challengerId", "opponentId", status from ranked_challenge where id = $1"#;
    let Some(row) = ctx.db.one("rankedChallenge.byId", sql, &[&ctx.param("id")]).await? else {
        return Ok(Reply::error(404, "Not found"));
    };
    let (challenge, game): (String, String) = (row.try_get(0)?, row.try_get(1)?);
    let (challenger, opponent, status): (String, String, String) = (row.try_get(2)?, row.try_get(3)?, row.try_get(4)?);
    let (is_opponent, is_challenger) = (opponent == *me, challenger == *me);
    if !is_opponent && !is_challenger {
        return Ok(Reply::error(403, "Not your challenge"));
    }
    let now = At::now();
    let result = match asked {
        Act::Report(result) => result,
        answer => {
            if !is_opponent {
                return Ok(Reply::error(403, "Only the challenged player can respond"));
            }
            if status != "pending" {
                return Ok(Reply::error(409, "Already responded"));
            }
            let declined = matches!(answer, Act::Decline);
            let next = if declined { "declined" } else { "accepted" };
            let resolved = declined.then_some(now);
            let sql = r#"update ranked_challenge set status = $2, "resolvedAt" = coalesce($3, "resolvedAt")
                where id = $1 and status = 'pending' returning 1"#;
            if ctx.db.all("rankedChallenge.respond", sql, &[&challenge, &next, &resolved]).await?.is_empty() {
                return Ok(Reply::error(409, "Already responded"));
            }
            return Reply::json(&Done { success: true });
        }
    };
    if status != "accepted" {
        return Ok(Reply::error(409, "Challenge must be accepted first"));
    }
    let winner: Option<&str> = match result {
        "draw" => None,
        "win" => Some(me),
        _ if is_challenger => Some(&opponent),
        _ => Some(&challenger),
    };
    let sql = r#"update ranked_challenge set status = 'done', "winnerId" = $2, "resolvedAt" = $3
        where id = $1 and status = 'accepted' returning 1"#;
    if ctx.db.all("rankedChallenge.resolve", sql, &[&challenge, &winner, &now]).await?.is_empty() {
        return Ok(Reply::error(409, "Challenge already resolved"));
    }
    let since = now.plus(-DAY);
    let sql = r#"select count(*) from ranked_challenge where id <> $1 and game = $2 and status = 'done'
        and "resolvedAt" >= $3
        and (("challengerId" = $4 and "opponentId" = $5) or ("challengerId" = $5 and "opponentId" = $4))"#;
    let row =
        ctx.db.one("rankedChallenge.pairToday", sql, &[&challenge, &game, &since, &challenger, &opponent]).await?;
    let recent: i64 = row.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
    if recent >= PAIR_RATED_PER_DAY {
        return Reply::json(&Reported { success: true, rated: false, challenger_rating: None, opponent_rating: None });
    }
    let score = match winner {
        None => 0.5,
        Some(winner) if winner == challenger => 1.0,
        Some(_) => 0.0,
    };
    let (first, second) = rate(&ctx, &game, &challenger, &opponent, score).await?;
    for player in [&challenger, &opponent] {
        progress::grant_achievement(&ctx.app, player, "game.first_ranked").await;
    }
    Reply::json(&Reported { success: true, rated: true, challenger_rating: Some(first), opponent_rating: Some(second) })
}

/// `nextRatingWithK`.
fn next_rating(rating: i32, against: i32, score: f64, k: f64) -> i32 {
    let expected = 1.0 / (1.0 + libm::pow(10.0, f64::from(against - rating) / 400.0));
    (f64::from(rating) + k * (score - expected) + 0.5).floor() as i32
}

/// `applyChallengeResult` with `applySeasonResult`: the lifetime ratings and the season's, together. The lifetime
/// ratings after it.
async fn rate(ctx: &Ctx, game: &str, challenger: &str, opponent: &str, score: f64) -> Result<(i32, i32), Fail> {
    let now = At::now();
    let season = season_at(now);
    let players = [(challenger, score), (opponent, 1.0 - score)];
    let tx = ctx.db.begin().await?;
    let mut lifetime = [0i32; 2];
    for (at, (user, _)) in players.iter().enumerate() {
        tx.all(
            "eloRating.ensure",
            r#"insert into elo_rating (id, "userId", game, rating, "updatedAt") values ($1, $2, $3, 1000, $4)
               on conflict ("userId", game) do nothing"#,
            &[&id::cuid(), user, &game, &now],
        )
        .await?;
        let sql = r#"select rating from elo_rating where "userId" = $1 and game = $2"#;
        lifetime[at] = tx.must("eloRating.rating", sql, &[user, &game]).await?.try_get(0)?;
    }
    let next = [
        next_rating(lifetime[0], lifetime[1], players[0].1, 32.0),
        next_rating(lifetime[1], lifetime[0], players[1].1, 32.0),
    ];
    let counted = |score: f64| (i32::from(score == 1.0), i32::from(score == 0.0), i32::from(score == 0.5));
    for (at, (user, score)) in players.iter().enumerate() {
        let (won, lost, drawn) = counted(*score);
        let sql = r#"update elo_rating set rating = $3, wins = wins + $4, losses = losses + $5, draws = draws + $6,
            "updatedAt" = $7 where "userId" = $1 and game = $2 returning 1"#;
        tx.must("eloRating.apply", sql, &[user, &game, &next[at], &won, &lost, &drawn, &now]).await?;
    }
    // Where each starts the season's match, and the placements left.
    let mut seasonal = [(0i32, 0i32); 2];
    for (at, (user, _)) in players.iter().enumerate() {
        tx.all(
            "rankedSeasonRating.ensure",
            r#"insert into ranked_season_rating (id, "userId", game, season, rating, "placementsLeft", "updatedAt")
               values ($1, $2, $3, $4, 1000, $5, $6) on conflict ("userId", game, season) do nothing"#,
            &[&id::cuid(), user, &game, &season, &PLACEMENTS, &now],
        )
        .await?;
        let sql = r#"select rating, "placementsLeft", "lastPlayedAt" from ranked_season_rating
            where "userId" = $1 and game = $2 and season = $3"#;
        let row = tx.must("rankedSeasonRating.own", sql, &[user, &game, &season]).await?;
        let (rating, left, last): (i32, i32, Option<At>) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
        let start = if left > 0 { rating } else { decayed(rating, last, now).0 };
        seasonal[at] = (start, left);
    }
    for (at, (user, score)) in players.iter().enumerate() {
        let ((start, left), against) = (seasonal[at], seasonal[1 - at].0);
        let rating = next_rating(start, against, *score, if left > 0 { 64.0 } else { 32.0 });
        let (won, lost, drawn) = counted(*score);
        let left = (left - 1).max(0);
        let sql = r#"update ranked_season_rating set rating = $4, "lastPlayedAt" = $5, "placementsLeft" = $6,
            wins = wins + $7, losses = losses + $8, draws = draws + $9, "updatedAt" = $5
            where "userId" = $1 and game = $2 and season = $3 returning 1"#;
        let args: [&dyn Arg; 9] = [user, &game, &season, &rating, &now, &left, &won, &lost, &drawn];
        tx.must("rankedSeasonRating.apply", sql, &args).await?;
    }
    tx.commit().await?;
    Ok((next[0], next[1]))
}
