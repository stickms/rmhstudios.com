//! The daily puzzles, their answers and boards, and replays.

use http::{Method, header};
use serde::{Deserialize, Serialize};

use super::{caught, generator, xp, zone};
use super::reputation::Player;
use crate::cache::Keep;
use crate::db::Sql;
use crate::endpoint::{Cached, Ctx, DERIVED_CONTENT, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At, DAY, Json as Any};
use crate::limit::Limit;
use crate::reply::Reply;
use crate::valid::{integer, object, text};
use crate::visible;

const TODAY: Limit = Limit::new("doctrine-today", 30.0, 60_000);
const BOARD: Limit = Limit::new("doctrine-lb", 30.0, 60_000);
const MAKE: Limit = Limit::new("doctrine-replay-gen", 20.0, 60_000);
const ANSWER: Limit = Limit::new("doctrine-replay-submit", 15.0, 60_000);
const SUBMIT: Limit = Limit::new("doctrine-puzzle-submit", 10.0, 60_000);
const BOARD_KEPT: Cached = Cached::public(30).shared(60).stale(300);

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/doctrine/puzzles/today", today)
            .for_whom(Who::Unasked)
            .limit(TODAY)
            .cached(DERIVED_CONTENT),
        endpoint(Method::GET, "/api/doctrine/puzzles/leaderboard", board)
            .for_whom(Who::Unasked)
            .limit(BOARD)
            .cached(BOARD_KEPT)
            .not_micro(),
        // Node's wrapper does not ask who it is, the handler does.
        endpoint(Method::GET, "/api/doctrine/puzzles/replay", replay).for_whom(Who::Unasked).limit(MAKE),
        endpoint(Method::POST, "/api/doctrine/puzzles/replay", answer_replay).limit(ANSWER),
        endpoint(Method::POST, "/api/doctrine/puzzles/submit", submit).limit(SUBMIT),
    ]
}

fn json_body(body: String) -> Reply {
    Reply { status: http::StatusCode::OK, headers: http::HeaderMap::new(), body: body.into() }
        .header(header::CONTENT_TYPE, "application/json")
}

fn day_of(at: At) -> String {
    at.to_string().chars().take(10).collect()
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Card {
    id: String,
    mode: String,
    date: String,
    difficulty: i16,
    resets_at: At,
    is_sahur: bool,
    data: Any,
}

const CARD: &str = r#"id, mode::text, difficulty, "resetsAt", "isSahur", data"#;

/// A row with the answer taken out of it.
fn card(row: &tokio_postgres::Row, date: &str) -> Result<Card, Fail> {
    let mode: String = row.try_get(1)?;
    let data = generator::strip(&mode.to_ascii_lowercase(), row.try_get(5)?);
    Ok(Card {
        id: row.try_get(0)?,
        date: date.to_owned(),
        difficulty: row.try_get(2)?,
        resets_at: row.try_get(3)?,
        is_sahur: row.try_get(4)?,
        data,
        mode,
    })
}

/// `ensureTodaysPuzzles`: today's, made if they are not there.
async fn todays(ctx: &Ctx, date: &str) -> Result<Vec<Card>, Fail> {
    let midnight = At::parse(date).ok_or_else(|| Fail::broke("no date"))?;
    let sql = format!(r#"select {CARD} from doctrine_puzzle where date = $1::date and "isSahur" = false"#);
    let rows = ctx.db.all("doctrinePuzzle.today", &sql, &[&midnight]).await?;
    let mut cards = rows.iter().map(|row| card(row, date)).collect::<Result<Vec<_>, _>>()?;
    if cards.len() >= generator::MODES.len() {
        return Ok(cards);
    }
    for mode in generator::MODES {
        let upper = mode.to_ascii_uppercase();
        if rows.iter().any(|row| row.try_get::<_, &str>(1).is_ok_and(|known| known == upper)) {
            continue;
        }
        let seed = generator::seed_for(date, mode);
        let difficulty = generator::difficulty(midnight);
        let data = generator::content(mode, seed as i32, difficulty);
        let seed = i32::try_from(seed).map_err(|_| Fail::broke("a seed past the column"))?;
        let sql = format!(
            r#"insert into doctrine_puzzle (id, mode, date, seed, data, difficulty, "resetsAt", "isSahur", "createdAt")
                values ($1, $2::text::"DoctrinePuzzleMode", $3::date, $4, $5, $6, $7, false, $8) returning {CARD}"#
        );
        let (id, resets, now) = (cuid(), midnight.plus(DAY), At::now());
        let made = ctx
            .db
            .one(
                "doctrinePuzzle.create",
                &sql,
                &[&id, &upper, &midnight, &seed, &data, &(difficulty as i32), &resets, &now],
            )
            .await?;
        cards.push(card(&made.ok_or_else(|| Fail::broke("no puzzle made"))?, date)?);
    }
    Ok(cards)
}

async fn today(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let done = async {
        let today = day_of(At::now());
        let key = format!("doctrine:puzzles:today:{today}");
        let cards = ctx.cache.get(&key, Keep::ms(60_000), || todays(&ctx, &today)).await?;
        Reply::json(&*cards)
    };
    caught("GET /api/doctrine/puzzles/today", done.await)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    rank: usize,
    user_id: String,
    user: Player,
    score: i32,
    time_ms: i32,
    attempts: i32,
}

/// Not kept here: Node keeps each for half a minute under a tag, which a name made at run time cannot be in Rust.
async fn board(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let mode = query.first("mode").unwrap_or("ALIBI").to_owned();
    let date = query.first("date").map_or_else(|| day_of(At::now()), str::to_owned);
    let limit = js::page_size(query.first("limit"), 50, 100);
    // JavaScript reads dates that this does not.
    let Some(at) = At::parse(&format!("{date}T00:00:00Z")) else { return Err(Fail::Node) };
    let done = async {
        let hidden = visible::hidden_from_boards(&ctx).await?;
        let mut sql = Sql::new(
            r#"select s."userId", u.id, u.name, u.handle, u.image, s.score, s."timeMs", s.attempts
                from doctrine_puzzle_submission s join doctrine_puzzle p on p.id = s."puzzleId"
                join "user" u on u.id = s."userId" where s.correct and p.mode = "#,
        );
        let mode = sql.arg(mode);
        let date = sql.arg(at);
        sql.push(&format!(r#"{mode}::text::"DoctrinePuzzleMode" and p.date = {date}::date"#));
        if !hidden.is_empty() {
            let hidden = sql.arg((*hidden).clone());
            sql.push(&format!(r#" and not s."userId" = any({hidden})"#));
        }
        let limit = sql.arg(limit);
        sql.push(&format!(" order by s.score desc, s.id asc limit {limit}"));
        let rows = sql.all(&ctx.db, "doctrinePuzzleSubmission.board").await?;
        let entries = rows
            .iter()
            .enumerate()
            .map(|(place, row)| {
                Ok(Entry {
                    rank: place + 1,
                    user_id: row.try_get(0)?,
                    user: Player {
                        id: row.try_get(1)?,
                        name: row.try_get(2)?,
                        handle: row.try_get(3)?,
                        image: row.try_get(4)?,
                    },
                    score: row.try_get(5)?,
                    time_ms: row.try_get(6)?,
                    attempts: row.try_get(7)?,
                })
            })
            .collect::<Result<Vec<_>, Fail>>()?;
        Ok(json_body(String::from_utf8(js::stringify(&entries)?).map_err(Fail::broke)?))
    };
    caught("GET /api/doctrine/puzzles/leaderboard", done.await)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Fresh {
    id: String,
    mode: String,
    difficulty: u32,
    resets_at: At,
    data: Any,
}

async fn replay(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let done = async {
        let Some(known) = crate::session::of(&ctx.app, &ctx.cookie(), true).await? else {
            return Ok(Reply::error(401, "Unauthorized"));
        };
        let mode = query.first("mode").unwrap_or_default().to_lowercase();
        let Some(mode) = generator::MODES.into_iter().find(|known| *known == mode) else {
            return Ok(Reply::error(400, "Invalid mode"));
        };
        let mut bytes = [0u8; 4];
        getrandom::fill(&mut bytes).unwrap_or_else(|error| panic!("no randomness: {error}"));
        let seed = (u32::from_be_bytes(bytes) % 2_147_483_647) as i32;
        // Without a date, the middle difficulty.
        let data = generator::content(mode, seed, 3);
        let upper = mode.to_ascii_uppercase();
        let sql = r#"insert into doctrine_puzzle_replay (id, "userId", mode, seed, data, difficulty, "createdAt")
            values ($1, $2, $3::text::"DoctrinePuzzleMode", $4, $5, 3, $6) returning id"#;
        let (id, now) = (cuid(), At::now());
        ctx.db.all("doctrinePuzzleReplay.create", sql, &[&id, &known.user.id, &upper, &seed, &data, &now]).await?;
        let midnight = At((At::now().0.div_euclid(DAY) + 1) * DAY);
        Reply::json(&Fresh {
            id,
            mode: upper,
            difficulty: 3,
            resets_at: midnight,
            data: generator::strip(mode, data),
        })
    };
    caught("GET /api/doctrine/puzzles/replay", done.await)
}

/// `doctrinePuzzleSubmitBody`.
struct Answered {
    puzzle: String,
    /// `z.unknown()`: it may be missing altogether.
    answer: Option<Any>,
    time_ms: i64,
    attempts: i64,
}

impl Input for Answered {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Answered {
            puzzle: fields.must("puzzleId", text(1..=64))?.to_owned(),
            answer: fields.get("answer").cloned(),
            time_ms: fields.must("timeMs", integer(0..=2_147_483_647))?,
            attempts: fields.must("attempts", integer(1..=100))?,
        })
    }
}

/// `calculateScore`.
fn score(time_ms: i64, attempts: i64, difficulty: i16, correct: bool) -> i32 {
    if !correct {
        return 0;
    }
    let seconds = time_ms.max(0) as f64 / 1000.0;
    let bonus = (500.0 - seconds * 5.0).floor().max(0.0);
    let penalty = (attempts.max(1) - 1) as f64 * 50.0;
    (f64::from(difficulty) * 100.0 + bonus - penalty).max(0.0) as i32
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Verdict {
    correct: bool,
    score: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    xp_multiplier: Option<i32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Submitted {
    success: bool,
    submission: Verdict,
    #[serde(skip_serializing_if = "Option::is_none")]
    xp_multiplier: Option<i32>,
}

async fn answer_replay(ctx: Ctx, given: Answered) -> Result<Reply, Fail> {
    let user = ctx.me()?.id.clone();
    let done = async {
        let sql = r#"select "userId", mode::text, difficulty, data, answer from doctrine_puzzle_replay where id = $1"#;
        let row = ctx.db.one("doctrinePuzzleReplay.byId", sql, &[&given.puzzle]).await?;
        let row = match row {
            Some(row) if row.try_get::<_, &str>(0)? == user => row,
            _ => return Ok(Reply::error(404, "Replay puzzle not found")),
        };
        const AGAIN: &str = "Already submitted this replay.";
        if row.try_get::<_, Option<Any>>(4)?.is_some_and(|answer| !answer.is_null()) {
            return Ok(Reply::error(409, AGAIN));
        }
        let mode: String = row.try_get::<_, String>(1)?.to_ascii_lowercase();
        let data: Any = row.try_get(3)?;
        let correct = generator::validate(&mode, &data, given.answer.as_ref())?;
        let score = score(given.time_ms, given.attempts, row.try_get(2)?, correct);
        // Only where it has no answer yet: two at once are not both paid, where Node's check before the write lets them.
        let mut update = Sql::new(r#"update doctrine_puzzle_replay set "timeMs" = "#);
        let time = update.arg(i32::try_from(given.time_ms).unwrap_or(i32::MAX));
        let attempts = update.arg(i32::try_from(given.attempts).unwrap_or(i32::MAX));
        let (right, points) = (update.arg(correct), update.arg(score));
        update.push(&format!(r#"{time}, attempts = {attempts}, correct = {right}, score = {points}"#));
        match given.answer {
            Some(Any::Null) => drop(update.push(", answer = null")),
            Some(answer) => {
                let answer = update.arg(answer);
                update.push(&format!(", answer = {answer}"));
            }
            None => {}
        }
        let id = update.arg(given.puzzle.clone());
        update.push(&format!(r#" where id = {id} and (answer is null or answer = 'null'::jsonb) returning id"#));
        if update.all(&ctx.db, "doctrinePuzzleReplay.answer").await?.is_empty() {
            return Ok(Reply::error(409, AGAIN));
        }
        if correct {
            let metadata = vec![("replayId", Any::String(given.puzzle)), ("score", Any::Number(score.into()))];
            xp::award(&ctx, &user, "PUZZLE_REPLAY_SOLVE", metadata).await?;
        }
        let submission = Verdict { correct, score, xp_multiplier: Some(1) };
        Reply::json(&Submitted { success: true, submission, xp_multiplier: None })
    };
    caught("POST /api/doctrine/puzzles/replay", done.await)
}

async fn submit(ctx: Ctx, given: Answered) -> Result<Reply, Fail> {
    let user = ctx.me()?.id.clone();
    let done = async {
        let sql = r#"select mode::text, date, difficulty, data, "resetsAt", "isSahur" from doctrine_puzzle
            where id = $1"#;
        let Some(row) = ctx.db.one("doctrinePuzzle.byId", sql, &[&given.puzzle]).await? else {
            return Ok(Reply::error(404, "Puzzle not found"));
        };
        let mode: String = row.try_get(0)?;
        let date: At = row.try_get(1)?;
        let (difficulty, data, resets): (i16, Any, At) = (row.try_get(2)?, row.try_get(3)?, row.try_get(4)?);
        let sahur: bool = row.try_get(5)?;
        if At::now() > resets {
            return Ok(Reply::error(410, "Puzzle has expired. Time waits for no one."));
        }
        if sahur {
            let sql = r#"select "doctrineTimezone" from "user" where id = $1"#;
            let row = ctx.db.one("user.doctrineTimezone", sql, &[&user]).await?;
            let timezone: String =
                row.map(|row| row.try_get(0)).transpose()?.unwrap_or_else(|| "America/New_York".to_owned());
            // A zone the database does not surely know opens nothing.
            let active = match zone::known(&ctx, &timezone).await? {
                Some(zone) => zone::hour(zone::local(&ctx, zone, At::now()).await?) == zone::SAHUR_HOUR,
                None => false,
            };
            if !active {
                return Ok(Reply::error(403, "This puzzle is only available during Sahur Mode (3-4 AM)."));
            }
        }
        let sql = r#"select 1 from doctrine_puzzle_submission where "puzzleId" = $1 and "userId" = $2"#;
        if ctx.db.one("doctrinePuzzleSubmission.mine", sql, &[&given.puzzle, &user]).await?.is_some() {
            return Ok(Reply::error(409, "Already submitted. No second chances. TUNG TUNG TUNG."));
        }
        let lower = mode.to_ascii_lowercase();
        let correct = generator::validate(&lower, &data, given.answer.as_ref())?;
        let score = score(given.time_ms, given.attempts, difficulty, correct);
        // The column is not null, and a missing answer or a `null` one is Postgres's error.
        let answer = given.answer.filter(|answer| !answer.is_null()).ok_or_else(|| Fail::broke("no answer"))?;
        // One answer a member and puzzle: the unique key stops a second, and nothing is paid for it.
        let sql = r#"insert into doctrine_puzzle_submission
            (id, "puzzleId", "userId", answer, "timeMs", attempts, correct, score, "createdAt")
            values ($1, $2, $3, $4, $5, $6, $7, $8, $9)"#;
        let (id, now) = (cuid(), At::now());
        let time = i32::try_from(given.time_ms).unwrap_or(i32::MAX);
        let attempts = i32::try_from(given.attempts).unwrap_or(i32::MAX);
        let args: [&dyn crate::db::Arg; 9] =
            [&id, &given.puzzle, &user, &answer, &time, &attempts, &correct, &score, &now];
        ctx.db.all("doctrinePuzzleSubmission.create", sql, &args).await?;
        let multiplier = if sahur { 3 } else { 1 };
        if correct {
            let puzzle = || Any::String(given.puzzle.clone());
            let solved = vec![("puzzleId", puzzle()), ("score", Any::Number(score.into()))];
            xp::award(&ctx, &user, "PUZZLE_SOLVE", solved).await?;
            let (streak, advanced) = xp::streak(&ctx, &user, date, &id).await?;
            if advanced && streak > 1 {
                let streak = vec![("streak", Any::Number(streak as f64))];
                xp::award(&ctx, &user, "PUZZLE_SOLVE_STREAK_BONUS", streak).await?;
            }
            if sahur {
                xp::award(&ctx, &user, "SAHUR_CHALLENGE_COMPLETE", vec![("puzzleId", puzzle())]).await?;
            }
            let sql = r#"select count(*) from doctrine_puzzle_submission where "puzzleId" = $1 and correct"#;
            let count = ctx.db.one("doctrinePuzzleSubmission.solves", sql, &[&given.puzzle]).await?;
            if count.map(|row| row.try_get::<_, i64>(0)).transpose()? == Some(1) {
                xp::award(&ctx, &user, "PUZZLE_FIRST_SOLVE", vec![("puzzleId", puzzle())]).await?;
            }
        }
        ctx.cache.drop_tag(&format!("doctrine:leaderboard:{mode}:{}", day_of(date))).await;
        let submission = Verdict { correct, score, xp_multiplier: None };
        Reply::json(&Submitted { success: true, submission, xp_multiplier: Some(multiplier) })
    };
    caught("POST /api/doctrine/puzzles/submit", done.await)
}
