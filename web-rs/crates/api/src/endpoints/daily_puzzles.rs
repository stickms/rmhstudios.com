//! The daily puzzles: the day's puzzle, the boards, a member's results and figures, and their word that a puzzle is wrong
//! (`lib/daily-puzzles`). The score is Node's to take: a play earns XP and moves quests and achievements.

use std::collections::{HashMap, HashSet};

use http::Method;
use serde::{Deserialize, Serialize};
use tokio_postgres::Row;

use crate::days;
use crate::db::{Arg, Sql};
use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json as Any};
use crate::limit::{Limit, READ};
use crate::reply::{Json, Reply};
use crate::valid::{No, object, one_of, text};
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/daily-puzzles/puzzle", puzzle)
            .for_whom(Who::Unasked)
            .limit(Limit::new("daily-puzzle-content", 60.0, 60_000))
            .cached(Cached::public(300).shared(3600).stale(3600)),
        endpoint(Method::GET, "/api/daily-puzzles/leaderboard", leaderboard)
            .for_whom(Who::Unasked)
            .limit(Limit::new("daily-puzzle-leaderboard", 20.0, 60_000))
            .cached(Cached::public(30).shared(60).stale(300)),
        endpoint(Method::GET, "/api/daily-puzzles/results", results).limit(Limit::new(
            "daily-puzzle-results",
            30.0,
            60_000,
        )),
        endpoint(Method::GET, "/api/daily-puzzles/stats", stats).limit(READ),
        endpoint(Method::GET, "/api/daily-puzzles/following", following).limit(READ).cached(Cached::private(30)),
        endpoint(Method::GET, "/api/daily-puzzles/following/summary", summary).limit(READ).cached(Cached::private(30)),
        endpoint(Method::PUT, "/api/daily-puzzles/report", report)
            .limit(Limit::new("puzzle-report", 10.0, 3_600_000).by_member()),
    ]
}

/// `DAILY_MODES`, in the order the hub lists them.
const MODES: [&str; 7] = ["lights-out", "alibi", "spectrum", "outcast", "chainlink", "impostor", "globeset"];
/// `AI_PUZZLE_MODES`: those a model writes.
const WRITTEN: [&str; 5] = ["alibi", "spectrum", "outcast", "chainlink", "impostor"];

/// What Node's handler catches: a 500 that it answers itself.
fn caught(done: Result<Reply, Fail>) -> Result<Reply, Fail> {
    done.or_else(|fail| match fail {
        Fail::Broke(broke) => {
            eprintln!("[api] daily puzzles: {}", broke.why);
            Ok(Reply::error(500, "Internal Server Error"))
        }
        other => Err(other),
    })
}

#[derive(Serialize)]
struct Puzzle {
    puzzle: Any,
}

/// The stored puzzle of a day. A day that has none yet is Node's, which has one written and stores it.
async fn puzzle(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let mode = query.first("gameMode").unwrap_or_default();
    let date = query.first("date").unwrap_or_default();
    if !WRITTEN.contains(&mode) {
        return Ok(Reply::error(400, "Invalid game mode"));
    }
    if !days::is_shaped(date) {
        return Ok(Reply::error(400, "Invalid date"));
    }
    // Today or the recent past, never a day that has not begun.
    let today = days::today();
    if date > days::key(today).as_str() || date < days::key(today - 60).as_str() {
        return Ok(Reply::error(400, "Date out of range"));
    }
    let sql = r#"select data from daily_puzzle where "gameMode" = $1 and "dateKey" = $2"#;
    match ctx.db.one("dailyPuzzle.ofDay", sql, &[&mode, &date]).await {
        Ok(Some(row)) => Reply::json(&Puzzle { puzzle: row.try_get(0)? }),
        // Node makes one, or answers with its own when the table cannot be read.
        Ok(None) | Err(_) => Err(Fail::Node),
    }
}

/// `orderByForMode`, on a row `s` of `daily_puzzle_score`, with the primary key that a `take` adds.
fn order(mode: &str) -> &'static str {
    match mode {
        "lights-out" => r#"s.dnf asc, s.moves asc, s."createdAt" asc, s.id asc"#,
        "globeset" => r#"s.dnf asc, s."timeSeconds" asc, s."createdAt" asc, s.id asc"#,
        _ => r#"s.score desc, s."createdAt" asc, s.id asc"#,
    }
}

/// A row of a board: whose, their run, and the name and picture they are shown by.
const RUN: &str = r#"s."userId", s.score, s.moves, s."hintUsed", s.dnf, s."timeSeconds", s."createdAt",
    coalesce(nullif(u.username, ''), coalesce(up."displayName", u.name)), coalesce(up."customImage", u.image),
    s."gameMode""#;
const RUNS: &str = r#"daily_puzzle_score s join "user" u on u.id = s."userId"
    left join user_profile up on up."userId" = u.id"#;

struct Run {
    user: String,
    score: i32,
    moves: Option<i32>,
    hint_used: bool,
    dnf: bool,
    time_seconds: Option<i32>,
    created_at: At,
    name: String,
    avatar: Option<String>,
    mode: String,
}

fn run(row: &Row) -> Result<Run, Fail> {
    let filled = |text: Option<String>| text.filter(|text| !text.is_empty());
    Ok(Run {
        user: row.try_get(0)?,
        score: row.try_get(1)?,
        moves: row.try_get(2)?,
        hint_used: row.try_get::<_, Option<bool>>(3)?.unwrap_or(false),
        dnf: row.try_get::<_, Option<bool>>(4)?.unwrap_or(false),
        time_seconds: row.try_get(5)?,
        created_at: row.try_get(6)?,
        name: filled(row.try_get(7)?).unwrap_or_else(|| "Anonymous".to_owned()),
        avatar: filled(row.try_get(8)?),
        mode: row.try_get(9)?,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Board {
    leaderboard: Vec<Listed>,
    date_key: String,
    game_mode: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    rank: usize,
    score: i32,
    moves: Option<i32>,
    dnf: bool,
    hint_used: bool,
    time_seconds: Option<i32>,
    display_name: String,
    avatar: Option<String>,
    solved_at: At,
}

/// `boundedInteger(text, 20, 1, 50)`.
fn page_size(text: Option<&str>) -> i64 {
    let digits = |text: &&str| {
        let bare = text.strip_prefix(['+', '-']).unwrap_or(text);
        !bare.is_empty() && bare.bytes().all(|byte| byte.is_ascii_digit())
    };
    let asked = text.map(js::trim).filter(digits).map(js::number);
    let asked = asked.filter(|asked| asked.abs() <= js::MAX_SAFE_INTEGER as f64);
    asked.map_or(20, |asked| (asked as i64).clamp(1, 50))
}

/// The top runs of a mode and day, the same for everybody.
async fn leaderboard(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let Some(mode) = query.first("gameMode").filter(|mode| MODES.contains(mode)) else {
        return Ok(Reply::error(400, "Invalid game mode"));
    };
    let Some(date) = query.first("date").filter(|date| days::is_shaped(date)) else {
        return Ok(Reply::error(400, "Invalid date"));
    };
    let most = page_size(query.first("limit"));
    caught(
        async {
            // Left off before the cut, so the next member moves up.
            let hidden = visible::hidden_from_boards(&ctx).await?;
            let mut sql = Sql::new(&format!("select {RUN} from {RUNS}"));
            let (by_mode, by_date) = (sql.arg(mode.to_owned()), sql.arg(date.to_owned()));
            sql.push(&format!(r#" where s."gameMode" = {by_mode} and s."dateKey" = {by_date}"#));
            visible::not_by(&mut sql, "s", (*hidden).clone());
            let most = sql.arg(most);
            sql.push(&format!(" order by {} limit {most}", order(mode)));
            let rows = sql.all(&ctx.db, "dailyPuzzleScore.board").await?;
            let listed = rows.iter().enumerate().map(|(at, row)| {
                let run = run(row)?;
                Ok(Listed {
                    rank: at + 1,
                    score: run.score,
                    moves: run.moves,
                    dnf: run.dnf,
                    hint_used: run.hint_used,
                    time_seconds: run.time_seconds,
                    display_name: run.name,
                    avatar: run.avatar,
                    solved_at: run.created_at,
                })
            });
            Reply::json(&Board {
                leaderboard: listed.collect::<Result<_, Fail>>()?,
                date_key: date.to_owned(),
                game_mode: mode.to_owned(),
            })
        }
        .await,
    )
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Stored {
    puzzle_date: String,
    score: i32,
    moves: Option<i32>,
    hint_used: Option<bool>,
    dnf: Option<bool>,
    time_seconds: Option<i32>,
    result_json: Any,
    completed_at: At,
}

#[derive(Serialize)]
struct One {
    result: Option<Stored>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Many {
    results: ByDay,
    game_mode: String,
}

/// An object by date, in the order of its rows.
struct ByDay(Vec<Stored>);

impl Serialize for ByDay {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.collect_map(self.0.iter().map(|stored| (&stored.puzzle_date, stored)))
    }
}

fn stored(row: &Row) -> Result<Stored, Fail> {
    Ok(Stored {
        puzzle_date: row.try_get(0)?,
        score: row.try_get(1)?,
        moves: row.try_get(2)?,
        hint_used: row.try_get(3)?,
        dnf: row.try_get(4)?,
        time_seconds: row.try_get(5)?,
        result_json: row.try_get::<_, Option<Any>>(6)?.unwrap_or_default(),
        completed_at: row.try_get(7)?,
    })
}

const STORED: &str = r#"select "dateKey", score, moves, "hintUsed", dnf, "timeSeconds", "resultJson", "createdAt"
    from daily_puzzle_score where "userId" = $1 and "gameMode" = $2"#;

/// The reader's own run of a day, or their last thirty of a mode.
async fn results(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some(mode) = query.first("gameMode").filter(|mode| MODES.contains(mode)) else {
        return Ok(Reply::error(400, "Invalid game mode"));
    };
    let date = query.first("date").filter(|date| !date.is_empty());
    if date.is_some_and(|date| !days::is_shaped(date)) {
        return Ok(Reply::error(400, "Invalid date"));
    }
    caught(
        async {
            if let Some(date) = date {
                let sql = format!(r#"{STORED} and "dateKey" = $3"#);
                let row = ctx.db.one("dailyPuzzleScore.ofDay", &sql, &[me, &mode, &date]).await?;
                return Reply::json(&One { result: row.as_ref().map(stored).transpose()? });
            }
            let sql = format!(r#"{STORED} order by "dateKey" desc, id asc limit 30"#);
            let rows = ctx.db.all("dailyPuzzleScore.lately", &sql, &[me, &mode]).await?;
            let results = ByDay(rows.iter().map(stored).collect::<Result<_, Fail>>()?);
            Reply::json(&Many { results, game_mode: mode.to_owned() })
        }
        .await,
    )
}

// What Node keeps under `daily-puzzles:stats:<member>` and drops when a score is saved: the same JSON.

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    current_streak: usize,
    longest_streak: usize,
    days_played: usize,
    total_solves: usize,
    modes: Vec<ModeStats>,
    /// Day to the modes solved that day, in the order they were met.
    days: Any,
    first_day: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModeStats {
    mode: String,
    metric: String,
    played: usize,
    solved: usize,
    solve_rate: f64,
    current_streak: usize,
    longest_streak: usize,
    best: Option<i64>,
    average: Option<f64>,
    distribution: Vec<Bucket>,
}

#[derive(Serialize, Deserialize)]
struct Bucket {
    min: i64,
    max: Option<i64>,
    count: usize,
}

/// The columns of a score that the figures read.
struct Played {
    mode: String,
    date: String,
    score: i32,
    moves: Option<i32>,
    dnf: bool,
    time_seconds: Option<i32>,
}

/// `streaks`: the run that ends today or yesterday, and the longest.
fn streaks(days: &HashSet<i64>, today: i64) -> (usize, usize) {
    let run = |from: i64, step: i64| (0..).take_while(|ahead| days.contains(&(from + ahead * step))).count();
    let starts = days.iter().filter(|day| !days.contains(&(**day - 1)));
    let longest = starts.map(|day| run(*day, 1)).max().unwrap_or(0);
    let last = if days.contains(&today) { today } else { today - 1 };
    (run(last, -1), longest)
}

fn day_numbers<'a>(keys: impl Iterator<Item = &'a str>) -> Result<HashSet<i64>, Fail> {
    keys.map(|key| days::number(key).ok_or_else(|| Fail::broke("a bad day in daily_puzzle_score"))).collect()
}

/// `computeDailyStats`.
fn compute(rows: &[Played], today: i64) -> Result<Stats, Fail> {
    let mut solved_days: Vec<(String, Vec<&str>)> = Vec::new();
    let mut places: HashMap<&str, usize> = HashMap::new();
    let mut total_solves = 0;
    let mut modes = Vec::new();
    for mode in MODES {
        let mine: Vec<&Played> = rows.iter().filter(|row| row.mode == mode).collect();
        let solved: Vec<&&Played> = mine.iter().filter(|row| !row.dnf).collect();
        for row in &solved {
            total_solves += 1;
            let at = *places.entry(&row.date).or_insert_with(|| {
                solved_days.push((row.date.clone(), Vec::new()));
                solved_days.len() - 1
            });
            solved_days[at].1.push(mode);
        }
        let (metric, starts): (&str, [i64; 8]) = match mode {
            "lights-out" => ("moves", [0, 6, 11, 16, 21, 31, 41, 61]),
            "globeset" => ("time", [0, 60, 120, 180, 300, 600, 900, 1800]),
            _ => ("score", [0, 125, 250, 375, 500, 625, 750, 875]),
        };
        let value = |row: &&&Played| match metric {
            "moves" => row.moves,
            "time" => row.time_seconds,
            _ => Some(row.score),
        };
        let values: Vec<i64> = solved.iter().filter_map(value).map(i64::from).collect();
        let mut distribution: Vec<Bucket> = (0..starts.len())
            .map(|at| Bucket { min: starts[at], max: starts.get(at + 1).map(|next| next - 1), count: 0 })
            .collect();
        for value in &values {
            let at = starts.iter().rposition(|start| value >= start).unwrap_or(0);
            distribution[at].count += 1;
        }
        let (current_streak, longest_streak) =
            streaks(&day_numbers(solved.iter().map(|row| row.date.as_str()))?, today);
        let best = if metric == "score" { values.iter().max() } else { values.iter().min() }.copied();
        let average = (!values.is_empty()).then(|| {
            let mean = values.iter().sum::<i64>() as f64 / values.len() as f64;
            (mean * 10.0 + 0.5).floor() / 10.0
        });
        modes.push(ModeStats {
            mode: mode.to_owned(),
            metric: metric.to_owned(),
            played: mine.len(),
            solved: solved.len(),
            solve_rate: if mine.is_empty() { 0.0 } else { solved.len() as f64 / mine.len() as f64 },
            current_streak,
            longest_streak,
            best,
            average,
            distribution,
        });
    }
    let (current_streak, longest_streak) =
        streaks(&day_numbers(solved_days.iter().map(|(day, _)| day.as_str()))?, today);
    let first_day = solved_days.iter().map(|(day, _)| day).min().cloned();
    let days_played = solved_days.len();
    let listed = |modes: Vec<&str>| Any::Array(modes.into_iter().map(|mode| Any::String(mode.to_owned())).collect());
    Ok(Stats {
        current_streak,
        longest_streak,
        days_played,
        total_solves,
        modes,
        days: Any::Object(solved_days.into_iter().map(|(day, modes)| (day, listed(modes))).collect()),
        first_day,
    })
}

/// `getDailyStats`: kept for a minute, by both servers.
async fn stats(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let load = async || {
        let sql = r#"select "gameMode", "dateKey", score, moves, dnf, "timeSeconds" from daily_puzzle_score
            where "userId" = $1"#;
        let rows = ctx.db.all("dailyPuzzleScore.stats", sql, &[&me]).await?;
        let rows = rows.iter().map(|row| {
            Ok(Played {
                mode: row.try_get(0)?,
                date: row.try_get(1)?,
                score: row.try_get(2)?,
                moves: row.try_get(3)?,
                dnf: row.try_get::<_, Option<bool>>(4)? == Some(true),
                time_seconds: row.try_get(5)?,
            })
        });
        compute(&rows.collect::<Result<Vec<_>, Fail>>()?, days::today())
    };
    let stats = ctx.cache.get(&format!("daily-puzzles:stats:{me}"), crate::cache::Keep::ms(60_000), load).await?;
    Reply::json(&*stats)
}

/// `friendsAudience`: the viewer, then those who follow them back and are neither off the boards nor blocked.
async fn friends(ctx: &Ctx, me: &str) -> Result<Vec<String>, Fail> {
    let sql = r#"select "followingId" from follow where "followerId" = $1 order by "createdAt" desc limit 5000"#;
    let load = async || visible::ids(ctx, "follow.ids", sql, me).await;
    let keep = crate::cache::Keep::ms(30_000);
    let following = ctx.cache.get(&format!("following-ids:{me}"), keep, load).await?;
    let mut audience = vec![me.to_owned()];
    if following.is_empty() {
        return Ok(audience);
    }
    let hidden = visible::hidden_from_boards(ctx).await?;
    let sql = r#"select "followerId" from follow where "followerId" = any($1) and "followingId" = $2
        order by id limit 5000"#;
    let args: [&dyn Arg; 2] = [&*following, &me];
    let back = ctx.db.all("follow.back", sql, &args).await?;
    let blocked = visible::blocked(ctx, Some(me)).await?;
    for row in &back {
        let id: String = row.try_get(0)?;
        if id != me && !hidden.contains(&id) && !blocked.contains(&id) {
            audience.push(id);
        }
    }
    Ok(audience)
}

/// `listedWhere`: the viewer's own row, or one of a friend who is not banned right now.
fn listed_where(sql: &mut Sql, me: &str, audience: Vec<String>) {
    let (audience, me, now) = (sql.arg(audience), sql.arg(me.to_owned()), sql.arg(At::now()));
    sql.push(&format!(
        r#" and s."userId" = any({audience})
            and (s."userId" = {me} or u."bannedUntil" is null or u."bannedUntil" < {now})"#
    ));
}

/// A `date` of the query: a day that there is.
fn date_of(given: &Given<'_>) -> Result<String, Invalid> {
    let date = given.query.last("date").filter(|date| days::is_shaped(date));
    let exists = |date: &&str| At::parse(date).is_some_and(|at| at.to_string().starts_with(date));
    date.filter(exists).map(str::to_owned).ok_or(Invalid::Query)
}

struct OfMode {
    mode: &'static str,
    date: String,
}

impl Input for OfMode {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let asked = given.query.last("gameMode");
        let mode = MODES.into_iter().find(|mode| asked == Some(*mode)).ok_or(Invalid::Query)?;
        Ok(OfMode { mode, date: date_of(&given)? })
    }
}

struct OfDay(String);

impl Input for OfDay {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(OfDay(date_of(&given)?))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Friends {
    entries: Vec<Friend>,
    date_key: String,
    game_mode: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Friend {
    rank: usize,
    is_you: bool,
    score: i32,
    moves: Option<i32>,
    dnf: bool,
    hint_used: bool,
    time_seconds: Option<i32>,
    display_name: String,
    avatar: Option<String>,
    solved_at: At,
}

async fn following(ctx: Ctx, asked: OfMode) -> Result<Json<Friends>, Fail> {
    let me = &ctx.me()?.id;
    let audience = friends(&ctx, me).await?;
    let mut sql = Sql::new(&format!("select {RUN} from {RUNS}"));
    let (mode, date) = (sql.arg(asked.mode), sql.arg(asked.date.clone()));
    sql.push(&format!(r#" where s."gameMode" = {mode} and s."dateKey" = {date}"#));
    listed_where(&mut sql, me, audience);
    sql.push(&format!(" order by {} limit 100", order(asked.mode)));
    let rows = sql.all(&ctx.db, "dailyPuzzleScore.friends").await?;
    let entries = rows.iter().enumerate().map(|(at, row)| {
        let run = run(row)?;
        Ok(Friend {
            rank: at + 1,
            is_you: run.user == *me,
            score: run.score,
            moves: run.moves,
            dnf: run.dnf,
            hint_used: run.hint_used,
            time_seconds: run.time_seconds,
            display_name: run.name,
            avatar: run.avatar,
            solved_at: run.created_at,
        })
    });
    let entries = entries.collect::<Result<_, Fail>>()?;
    Ok(Json(Friends { entries, date_key: asked.date, game_mode: asked.mode }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    date_key: String,
    modes: Vec<Line>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    game_mode: &'static str,
    finished: usize,
    best: Option<Best>,
    you: Option<Mine>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Best {
    display_name: String,
    score: i32,
    moves: Option<i32>,
    time_seconds: Option<i32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Mine {
    score: i32,
    moves: Option<i32>,
    dnf: bool,
    time_seconds: Option<i32>,
}

/// `compareForMode`: what ranks a finished run, the earlier one first among equals.
fn rank(mode: &str, run: &Run) -> (bool, i64, At) {
    let last = |value: Option<i32>| value.map_or(i64::MAX, i64::from);
    match mode {
        "lights-out" => (run.dnf, last(run.moves), run.created_at),
        "globeset" => (run.dnf, last(run.time_seconds), run.created_at),
        _ => (false, -i64::from(run.score), run.created_at),
    }
}

/// One line per mode: how many friends finished, the best of them, and the viewer's own run.
async fn summary(ctx: Ctx, OfDay(date): OfDay) -> Result<Json<Summary>, Fail> {
    let me = &ctx.me()?.id;
    let audience = friends(&ctx, me).await?;
    let mut sql = Sql::new(&format!("select {RUN} from {RUNS}"));
    let (day, modes) = (sql.arg(date.clone()), sql.arg(MODES.to_vec()));
    sql.push(&format!(r#" where s."dateKey" = {day} and s."gameMode" = any({modes})"#));
    listed_where(&mut sql, me, audience);
    sql.push(" order by s.id asc limit 10000");
    let rows = sql.all(&ctx.db, "dailyPuzzleScore.friendsDay").await?;
    let runs = rows.iter().map(run).collect::<Result<Vec<_>, Fail>>()?;
    let line = |mode: &'static str| {
        let of_mode = runs.iter().filter(|run| run.mode == mode);
        let mine = of_mode.clone().find(|run| run.user == *me);
        let finished: Vec<&Run> = of_mode.filter(|run| run.user != *me && !run.dnf).collect();
        // The first of equals, as a stable sort leaves it.
        let top = finished.iter().min_by_key(|run| rank(mode, run));
        Line {
            game_mode: mode,
            finished: finished.len(),
            best: top.map(|run| Best {
                display_name: run.name.clone(),
                score: run.score,
                moves: run.moves,
                time_seconds: run.time_seconds,
            }),
            you: mine.map(|run| Mine {
                score: run.score,
                moves: run.moves,
                dnf: run.dnf,
                time_seconds: run.time_seconds,
            }),
        }
    };
    let modes = MODES.map(line).into();
    Ok(Json(Summary { date_key: date, modes }))
}

/// `fileReportBody`.
struct Report {
    mode: &'static str,
    date: String,
    kind: &'static str,
    note: Option<String>,
}

impl Input for Report {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let date = fields.must("dateKey", |value| value.as_str().filter(|date| days::is_shaped(date)).ok_or(No))?;
        let note = fields.maybe("note", text(0..=300))?;
        Ok(Report {
            mode: fields.must("gameMode", one_of(&WRITTEN))?,
            date: date.to_owned(),
            kind: fields.must("kind", one_of(&["two-answers", "wrong-answer", "unclear", "other"]))?,
            note: note.map(js::trim).filter(|note| !note.is_empty()).map(str::to_owned),
        })
    }
}

#[derive(Serialize)]
struct Filed {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    review: Option<Review>,
}

#[derive(Serialize)]
struct Review {
    outcome: String,
    note: Option<String>,
}

/// `fileReport`: from a member who finished it, one for each puzzle. A second send takes the first one's place.
async fn report(ctx: Ctx, report: Report) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let (today, day) = (days::today(), days::number(&report.date));
    if !day.is_some_and(|day| (today - 13..=today).contains(&day)) {
        return Ok(Reply::code(400, "INVALID_INPUT", "Check the form and try again"));
    }
    let sql = r#"select id from daily_puzzle_score where "userId" = $1 and "gameMode" = $2 and "dateKey" = $3"#;
    if ctx.db.one("dailyPuzzleScore.played", sql, &[me, &report.mode, &report.date]).await?.is_none() {
        return Ok(Reply::code(403, "PUZZLE_REPORT_NOT_PLAYED", "Finish this puzzle before reporting it"));
    }
    // A day that was looked at already: the row is written as looked at, and does not open it again.
    let sql = r#"select "reviewedAt", "reviewOutcome", "reviewNote" from daily_puzzle_report
        where "gameMode" = $1 and "dateKey" = $2 and "reviewedAt" is not null order by "reviewedAt" desc limit 1"#;
    let row = ctx.db.one("dailyPuzzleReport.review", sql, &[&report.mode, &report.date]).await?;
    let mut review: Option<(At, String, Option<String>)> = None;
    if let Some(row) = row {
        let outcome: Option<String> = row.try_get(1)?;
        if let Some(outcome) = outcome.filter(|outcome| outcome == "fault" || outcome == "stands") {
            review = Some((row.try_get(0)?, outcome, row.try_get(2)?));
        }
    }
    let sql = r#"insert into daily_puzzle_report
            (id, "userId", "gameMode", "dateKey", kind, note, "updatedAt", "reviewedAt", "reviewOutcome", "reviewNote")
        values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        on conflict ("userId", "gameMode", "dateKey") do update set kind = $5, note = $6, "updatedAt" = $7"#;
    let (id, now) = (id::cuid(), At::now());
    let at = review.as_ref().map(|review| review.0);
    let outcome = review.as_ref().map(|review| review.1.clone());
    let why = review.as_ref().and_then(|review| review.2.clone());
    let args: [&dyn Arg; 10] =
        [&id, me, &report.mode, &report.date, &report.kind, &report.note, &now, &at, &outcome, &why];
    ctx.db.all("dailyPuzzleReport.upsert", sql, &args).await?;
    let review = review.map(|(_, outcome, note)| Review { outcome, note });
    Reply::json(&Filed { ok: true, review })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_between_one_and_fifty() {
        for (text, size) in [(None, 20), (Some(" 7 "), 7), (Some("0"), 1), (Some("-3"), 1), (Some("999"), 50)] {
            assert_eq!(page_size(text), size, "{text:?}");
        }
        for text in ["", "x", "1.5", "1e1", "0x2", "99999999999999999999"] {
            assert_eq!(page_size(Some(text)), 20, "{text}");
        }
    }

    #[test]
    fn a_streak_ends_today_or_yesterday() {
        let days = |list: &[i64]| list.iter().copied().collect::<HashSet<_>>();
        assert_eq!(streaks(&days(&[1, 2, 3, 7, 8]), 9), (2, 3));
        assert_eq!(streaks(&days(&[1, 2, 3, 7, 8]), 10), (0, 3));
        assert_eq!(streaks(&days(&[]), 10), (0, 0));
    }
}
