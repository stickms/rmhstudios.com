//! One pipeline for every scored game (`lib/game/submit.server.ts` with its registry, adapters, assist claim and
//! personal bests): a limit for the account, the game's bounds, the board's row, then XP, quests, the day's challenges,
//! the history of the best and what a new best sets off.
//!
//! An endpoint has checked the session and the body; `submit` does the rest.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::App;
use crate::db::{Arg, Moment};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json};
use crate::limit::Limit;
use crate::progress::{self, GameResult};

const INT4_MAX: f64 = 2_147_483_647.0;
const BESTS_KEPT: i64 = 100;

/// `GameScoreRules`.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rules {
    pub id: String,
    pub max_score: f64,
    pub max_score_per_second: Option<f64>,
    pub min_duration_ms: Option<f64>,
    pub direction: String,
    pub max_progress: Option<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct Submission<'a> {
    pub game: &'a str,
    pub user: &'a str,
    pub score: f64,
    /// Wave, floor, distance or combo.
    pub progress: Option<f64>,
    /// How long the run was. It enables the plausibility checks.
    pub duration_ms: Option<f64>,
    /// As posted: `submit` cleans it.
    pub username: Option<&'a str>,
    /// The game's own extra numbers.
    pub meta: Option<&'a [(String, f64)]>,
    /// The assist claim is read again by a second path, so it is shortened and not cleared.
    pub keep_assist_claim: bool,
}

/// What made a run worth celebrating.
#[derive(Clone, Debug, Serialize)]
pub struct Celebrated {
    /// `first-score` or `pb`.
    pub kind: &'static str,
    pub score: i64,
    pub previous: Option<i64>,
    pub rank: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct Accepted {
    /// False when the run was assisted, so it never reached the board.
    pub ranked: bool,
    pub moment: Option<Celebrated>,
}

#[derive(Clone, Debug)]
pub struct Rejected {
    pub status: u16,
    pub error: String,
    pub reason: Option<&'static str>,
}

#[derive(Debug)]
pub enum Error {
    /// The run is refused: the endpoint answers with the status and the words.
    Rejected(Rejected),
    Fail(Fail),
}

impl<E: Into<Fail>> From<E> for Error {
    fn from(error: E) -> Error {
        Error::Fail(error.into())
    }
}

fn rejected(status: u16, error: impl Into<String>, reason: Option<&'static str>) -> Error {
    Error::Rejected(Rejected { status, error: error.into(), reason })
}

/// The games with a table of their own, and what it keeps beside the score.
#[derive(Clone, Copy, PartialEq)]
enum Board {
    VoidBreaker,
    NeonDriftway,
    Nightrail,
    SignalForge,
    SynapseStorm,
    /// `game_stat`, with whether the smaller score is better.
    Stats {
        lower: bool,
    },
}

impl Board {
    fn table(self) -> &'static str {
        match self {
            Board::VoidBreaker => r#""VoidBreakerPlayer""#,
            Board::NeonDriftway => r#""NeonDriftwayPlayer""#,
            Board::Nightrail => r#""NightrailPlayer""#,
            Board::SignalForge => r#""SignalForgePlayer""#,
            Board::SynapseStorm => "synapse_storm_player",
            Board::Stats { .. } => "game_stat",
        }
    }
}

fn board(app: &App, game: &str) -> Option<Board> {
    Some(match game {
        "void-breaker" => Board::VoidBreaker,
        "neon-driftway" => Board::NeonDriftway,
        "nightrail" => Board::Nightrail,
        "signal-forge" => Board::SignalForge,
        "synapse-storm" => Board::SynapseStorm,
        // Their boards are read here and written by routes of their own.
        "vega" | "laundry-sort" | "slice-it" => return None,
        _ => {
            let rules = app.build.progress.score_rules.iter().find(|rules| rules.id == game)?;
            Board::Stats { lower: rules.direction == "lower-is-better" }
        }
    })
}

fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// `validateScore`: the rule that the run breaks.
fn broken(rules: &Rules, score: f64, progress: f64, duration: Option<f64>) -> Option<(&'static str, &'static str)> {
    let whole = |value: f64| value.is_finite() && value.fract() == 0.0 && value >= 0.0;
    if !whole(score) {
        return Some(("INVALID_SCORE", "Invalid score."));
    }
    if score > rules.max_score {
        return Some(("SCORE_TOO_HIGH", "That score is above this game’s maximum."));
    }
    if !whole(progress) {
        return Some(("INVALID_PROGRESS", "Invalid progress value."));
    }
    if rules.max_progress.is_some_and(|most| progress > most) {
        return Some(("PROGRESS_TOO_HIGH", "That progress value is above this game’s maximum."));
    }
    if let Some(duration) = duration.filter(|duration| duration.is_finite()) {
        if rules.min_duration_ms.is_some_and(|least| duration < least) {
            return Some(("RUN_TOO_SHORT", "That run was too short to produce a score."));
        }
        if duration > 0.0 && rules.max_score_per_second.is_some_and(|most| score / (duration / 1000.0) > most) {
            return Some(("SCORE_RATE_IMPLAUSIBLE", "That score is not achievable in the time reported."));
        }
    }
    None
}

/// `sanitizeUsername`: None where nothing usable is left.
pub fn username(raw: &str) -> Option<String> {
    let clean: String = js::trim(raw)
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ' '))
        .take(24)
        .collect();
    (clean.len() >= 2).then_some(clean)
}

async fn personal_best(app: &App, board: Board, game: &str, user: &str) -> Result<Option<i64>, Fail> {
    let row = match board {
        Board::Stats { .. } => {
            let sql = r#"select score from game_stat where "gameId" = $1 and "userId" = $2"#;
            app.db.one("gameStat.best", sql, &[&game, &user]).await?
        }
        _ => {
            let sql = format!(r#"select "highScore" from {} where "userId" = $1"#, board.table());
            app.db.one("gamePlayer.best", &sql, &[&user]).await?
        }
    };
    Ok(row.map(|row| row.try_get::<_, i32>(0)).transpose()?.map(i64::from))
}

/// The place `score` would hold, among those who are listed.
async fn rank_of(app: &App, board: Board, game: &str, score: i32) -> Result<i64, Fail> {
    let hidden = crate::visible::hidden_from_boards(app).await?;
    let hidden: &[String] = &hidden;
    let row = match board {
        Board::Stats { lower } => {
            let sql = format!(
                r#"select count(*) from game_stat where "gameId" = $1 and score {} $2 and "userId" <> all($3)"#,
                if lower { "<" } else { ">" }
            );
            app.db.one("gameStat.rank", &sql, &[&game, &score, &hidden]).await?
        }
        _ => {
            // A score of nobody's account stays on the board.
            let listed = if board == Board::SynapseStorm { "" } else { r#""userId" is null or "# };
            let sql = format!(
                r#"select count(*) from {} where "highScore" > $1 and ({listed}"userId" <> all($2))"#,
                board.table()
            );
            app.db.one("gamePlayer.rank", &sql, &[&score, &hidden]).await?
        }
    };
    Ok(1 + row.map_or(Ok(0), |row| row.try_get::<_, i64>(0))?)
}

struct Run<'a> {
    game: &'a str,
    user: &'a str,
    score: i32,
    progress: i32,
    username: Option<String>,
    duration: i32,
    meta: Option<&'a [(String, f64)]>,
}

impl Run<'_> {
    fn meta(&self, name: &str) -> Option<f64> {
        self.meta?.iter().find(|(known, _)| known == name).map(|(_, value)| *value)
    }

    fn whole(&self, name: &str, missing: f64, least: f64, most: f64) -> i32 {
        round(self.meta(name).unwrap_or(missing)).clamp(least, most) as i32
    }
}

/// The adapter's `submit`: a best is kept, never written over by a worse run.
async fn keep(app: &App, board: Board, run: &Run<'_>) -> Result<(), Fail> {
    let now = At::now();
    match board {
        Board::Stats { lower } => return keep_stat(app, run, lower).await,
        Board::SynapseStorm => return keep_synapse(app, run).await,
        _ => {}
    }
    let table = board.table();
    let found = format!(r#"select id::text from {table} where "userId" = $1"#);
    let found = app.db.one("gamePlayer.of", &found, &[&run.user]).await?;
    let fallback = || format!("Player-{}", js::head(run.user, 6));
    if let Some(row) = found {
        let row_id: String = row.try_get(0)?;
        let mut sql = crate::db::Sql::new(&format!(r#"update {table} set "gamesPlayed" = "gamesPlayed" + 1"#));
        let score = sql.arg(run.score);
        sql.push(&format!(r#", "highScore" = greatest("highScore", {score})"#));
        let best = |sql: &mut crate::db::Sql, column: &str, value: i32| {
            let value = sql.arg(value);
            sql.push(&format!(r#", "{column}" = greatest("{column}", {value})"#));
        };
        match board {
            Board::VoidBreaker => {
                best(&mut sql, "bestWave", run.progress);
                best(&mut sql, "bestTimeMs", run.duration);
            }
            Board::NeonDriftway => {
                best(&mut sql, "bestDistance", run.progress);
                best(&mut sql, "bestTimeMs", run.duration);
                best(&mut sql, "bestLevel", run.whole("level", 1.0, 1.0, 3.0));
            }
            Board::Nightrail => {
                best(&mut sql, "bestDistance", run.progress);
                best(&mut sql, "bestMultiplier", run.whole("multiplier", 1.0, 1.0, INT4_MAX));
                best(&mut sql, "bestLevel", run.whole("level", 1.0, 1.0, 5.0));
                let finished = sql.arg(i32::from(run.meta("finished") == Some(1.0)));
                sql.push(&format!(r#", "runsFinished" = "runsFinished" + {finished}"#));
            }
            _ => best(&mut sql, "floorReached", run.progress),
        }
        if let Some(name) = &run.username {
            let name = sql.arg(name.clone());
            sql.push(&format!(", username = {name}"));
        }
        let now = if board == Board::SignalForge { sql.arg(Moment(now)) } else { sql.arg(now) };
        let row_id = sql.arg(row_id);
        sql.push(&format!(r#", "updatedAt" = {now} where id::text = {row_id}"#));
        sql.all(&app.db, "gamePlayer.run").await?;
        return Ok(());
    }

    let name = run.username.clone().unwrap_or_else(fallback);
    let row_id = id::uuid_v4();
    let (mut columns, mut values): (Vec<&str>, Vec<Box<dyn Arg + Send + Sync>>) = (
        vec!["userId", "username", "highScore", "gamesPlayed"],
        vec![Box::new(run.user.to_owned()), Box::new(name), Box::new(run.score), Box::new(1i32)],
    );
    let mut add = |column: &'static str, value: i32| {
        columns.push(column);
        values.push(Box::new(value));
    };
    match board {
        Board::VoidBreaker => {
            add("bestWave", run.progress);
            add("bestTimeMs", run.duration);
        }
        Board::NeonDriftway => {
            add("bestDistance", run.progress);
            add("bestTimeMs", run.duration);
            add("bestLevel", run.whole("level", 1.0, 1.0, 3.0));
        }
        Board::Nightrail => {
            add("bestDistance", run.progress);
            add("bestMultiplier", run.whole("multiplier", 1.0, 1.0, INT4_MAX));
            add("bestLevel", run.whole("level", 1.0, 1.0, 5.0));
            add("runsFinished", i32::from(run.meta("finished") == Some(1.0)));
        }
        _ => add("floorReached", run.progress.max(1)),
    }
    // Signal Forge's table makes its own id and keeps its time with a zone.
    columns.push("updatedAt");
    if board == Board::SignalForge {
        values.push(Box::new(Moment(now)));
    } else {
        values.push(Box::new(now));
        columns.push("id");
        values.push(Box::new(row_id));
    }
    let names: Vec<String> = columns.iter().map(|column| format!(r#""{column}""#)).collect();
    let places: Vec<String> = (1..=values.len()).map(|i| format!("${i}")).collect();
    let sql = format!("insert into {table} ({}) values ({})", names.join(", "), places.join(", "));
    let args: Vec<&dyn Arg> = values.iter().map(|value| &**value as &dyn Arg).collect();
    app.db.all("gamePlayer.create", &sql, &args).await?;
    Ok(())
}

async fn keep_synapse(app: &App, run: &Run<'_>) -> Result<(), Fail> {
    let puzzles = run.whole("puzzlesSolved", 0.0, 0.0, INT4_MAX);
    let difficulty = round(run.meta("peakDifficulty").unwrap_or(1.0)).max(1.0);
    let seconds = f64::from(run.duration) / 1000.0;
    let now = At::now();
    app.db
        .all(
            "synapseStorm.run",
            r#"insert into synapse_storm_player (id, "userId", "highScore", "maxCombo", "puzzlesSolved", "peakDifficulty",
                 "totalTime", "updatedAt") values ($1, $2, $3, $4, $5, $6, $7, $8)
               on conflict ("userId") do update set "puzzlesSolved" = synapse_storm_player."puzzlesSolved" + $5,
                 "totalTime" = synapse_storm_player."totalTime" + $7, "updatedAt" = $8"#,
            &[&id::cuid(), &run.user, &run.score, &run.progress, &puzzles, &difficulty, &seconds, &now],
        )
        .await?;
    // Each best is raised on its own: two runs at once must not lower one.
    let bests: [(&str, &dyn Arg); 3] =
        [("highScore", &run.score), ("maxCombo", &run.progress), ("peakDifficulty", &difficulty)];
    for (column, value) in bests {
        let sql = format!(
            r#"update synapse_storm_player set "{column}" = $2, "updatedAt" = $3 where "userId" = $1 and "{column}" < $2"#
        );
        app.db.all("synapseStorm.best", &sql, &[&run.user, value, &At::now()]).await?;
    }
    Ok(())
}

async fn keep_stat(app: &App, run: &Run<'_>, lower: bool) -> Result<(), Fail> {
    // Cursed Logic keeps its own numbers alone, each within its bounds.
    let mut meta: Vec<(String, Json)> = Vec::new();
    if run.game == "cursed-logic" {
        for (key, most) in [("sector", 5.0), ("victory", 1.0), ("pacts", 4.0)] {
            if let Some(value) = run.meta(key).filter(|value| value.is_finite()) {
                meta.push((key.to_owned(), Json::Number(round(value).clamp(0.0, most))));
            }
        }
    } else {
        meta.extend(run.meta.unwrap_or_default().iter().map(|(name, value)| (name.clone(), Json::Number(*value))));
    }
    let meta = Json::Object(meta);
    app.db
        .all(
            "gameStat.run",
            r#"insert into game_stat ("gameId", "userId", username, score, progress, plays, meta, "updatedAt")
               values ($1, $2, $3, $4, $5, 1, $6, $7)
               on conflict ("gameId", "userId") do update set plays = game_stat.plays + 1,
                 username = coalesce($3, game_stat.username), "updatedAt" = $7"#,
            &[&run.game, &run.user, &run.username, &run.score, &run.progress, &meta, &At::now()],
        )
        .await?;
    // `meta` describes the record run, so it moves only with the score.
    let better = if lower { ">" } else { "<" };
    let sql = format!(
        r#"update game_stat set score = $3, meta = $4, "updatedAt" = $5
           where "gameId" = $1 and "userId" = $2 and score {better} $3"#
    );
    app.db.all("gameStat.score", &sql, &[&run.game, &run.user, &run.score, &meta, &At::now()]).await?;
    app.db
        .all(
            "gameStat.progress",
            r#"update game_stat set progress = $3, "updatedAt" = $4 where "gameId" = $1 and "userId" = $2 and progress < $3"#,
            &[&run.game, &run.user, &run.progress, &At::now()],
        )
        .await?;
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct Claim {
    at: i64,
}

async fn assisted_by_settings(app: &App, game: &str, user: &str) -> Result<bool, Fail> {
    let row = app
        .db
        .one(
            "gameAssist.byUser",
            r#"select "holdToPress", "speedFloorPerMille", "calmVisuals", "colorSafe", "noTimedInput"
               from game_assist_preference where "userId" = $1"#,
            &[&user],
        )
        .await?;
    let Some(row) = row else { return Ok(false) };
    let honoured = app.build.progress.assist_honoured.get(game);
    let heeds = |name: &str| honoured.is_none_or(|list| list.iter().any(|known| known == name));
    let flags = [("holdToPress", 0), ("calmVisuals", 2), ("colorSafe", 3), ("noTimedInput", 4)];
    for (name, column) in flags {
        if heeds(name) && row.try_get::<_, bool>(column)? {
            return Ok(true);
        }
    }
    Ok(heeds("speedFloor") && row.try_get::<_, i32>(1)? < 1000)
}

/// `consumeAssistRun`: whether the run was assisted, by the claim made at its start or by the settings now.
async fn assisted(app: &App, game: &str, user: &str, keep_claim: bool) -> bool {
    let game = if game == "void-breaker-boss-rush" { "void-breaker" } else { game };
    if !app.build.assisted_games.iter().any(|known| known == game) {
        return false;
    }
    let key = format!("assist-run:{game}:{user}");
    if let Some(redis) = &app.redis
        && redis.get(&key).await.is_some_and(|value| Json::parse(&value).is_some_and(|v| !v.is_null()))
    {
        if keep_claim {
            if let Ok(claim) = js::stringify(&Claim { at: At::now().0 }) {
                redis.set(&key, &claim, std::time::Duration::from_secs(5 * 60)).await;
            }
        } else {
            redis.delete(&key).await;
        }
        return true;
    }
    // Settings that cannot be read leave the run off the board.
    assisted_by_settings(app, game, user).await.unwrap_or_else(|error| {
        eprintln!("[api] assist-run: settings read failed: {error:?}");
        true
    })
}

/// `recordPersonalBest`: once for each new best, and only the last hundred are kept.
async fn record_best(app: &App, run: &Run<'_>, previous: Option<i64>) -> Result<bool, Fail> {
    let previous = previous.map(|previous| previous as i32);
    let made = app
        .db
        .all(
            "gamePersonalBest.record",
            r#"insert into game_personal_best ("userId", "gameId", score, previous, progress) values ($1, $2, $3, $4, $5)
               on conflict do nothing returning 1"#,
            &[&run.user, &run.game, &run.score, &previous, &run.progress],
        )
        .await?;
    if made.is_empty() {
        return Ok(false);
    }
    app.db
        .all(
            "gamePersonalBest.trim",
            r#"delete from game_personal_best where id in (
                 select id from game_personal_best where "userId" = $1 and "gameId" = $2
                 order by "createdAt" desc, id desc offset $3)"#,
            &[&run.user, &run.game, &BESTS_KEPT],
        )
        .await?;
    Ok(true)
}

/// `emitPersonalBest`: a job for the member's recipes that wait for a new best.
async fn tell_recipes(app: &App, run: &Run<'_>) -> Result<(), Fail> {
    let any = r#"select 1 from dev_recipe where "userId" = $1 and trigger = 'new_pb' and enabled limit 1"#;
    if app.db.all("devRecipe.any", any, &[&run.user]).await?.is_empty() {
        return Ok(());
    }
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Event<'a> {
        user_id: &'a str,
        trigger: &'a str,
        game_id: &'a str,
        score: i32,
    }
    let event = Event { user_id: run.user, trigger: "new_pb", game_id: run.game, score: run.score };
    let event = Json::parse(&js::stringify(&event)?).ok_or_else(|| Fail::broke("no event"))?;
    let schema = std::env::var("PGBOSS_SCHEMA").ok().filter(|name| !name.is_empty());
    let schema = schema.unwrap_or_else(|| "pgboss".to_owned());
    if !schema.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return Err(Fail::broke("PGBOSS_SCHEMA is no name"));
    }
    // What `boss.send` with `retryLimit: 1, expireInSeconds: 300` writes: the rest is the queue's.
    let sql = format!(
        "insert into {schema}.job (name, data, retry_limit, expire_seconds, policy, dead_letter, deletion_seconds, keep_until)
         select name, $1, 1, 300, policy, dead_letter, deletion_seconds, now() + retention_seconds * interval '1s'
         from {schema}.queue where name = 'devplatform.recipe-event'"
    );
    app.db.all("jobs.recipeEvent", &sql, &[&event]).await?;
    Ok(())
}

/// `submitGameScore`.
pub async fn submit(app: &Arc<App>, run: &Submission<'_>) -> Result<Accepted, Error> {
    let (game, user) = (run.game, run.user);
    let Some(board) = board(app, game) else { return Err(rejected(404, "Unknown game", Some("UNKNOWN_GAME"))) };
    const RATE: Limit = Limit::new("game-score", 10.0, 60_000);
    if let Some(refusal) = app.limiter.check(&RATE, user).await {
        let wait = refusal.headers.get(http::header::RETRY_AFTER).and_then(|v| v.to_str().ok()).unwrap_or("60");
        return Err(rejected(429, format!("Too many score submissions. Try again in {wait}s."), None));
    }

    let score = round(run.score);
    let progress = round(run.progress.unwrap_or(0.0));
    let duration = round(run.duration_ms.unwrap_or(0.0)).max(0.0);
    let rules = app.build.progress.score_rules.iter().find(|rules| rules.id == game);
    let Some(rules) = rules else { return Err(rejected(400, "Unknown game.", Some("UNKNOWN_GAME"))) };
    // A run that names no time is not held to one.
    if let Some((reason, words)) = broken(rules, score, progress, (duration > 0.0).then_some(duration)) {
        return Err(rejected(400, words, Some(reason)));
    }

    // The best before this run. A failed read means no celebration, never a lost score.
    let previous = personal_best(app, board, game, user).await.ok();
    let ranked = !assisted(app, game, user, run.keep_assist_claim).await;

    let kept = Run {
        game,
        user,
        score: score.min(INT4_MAX) as i32,
        progress: progress.min(INT4_MAX) as i32,
        username: run.username.and_then(username),
        duration: duration.min(INT4_MAX) as i32,
        meta: run.meta,
    };
    if ranked {
        keep(app, board, &kept).await?;
    }

    // The run happened whether or not a quest moves.
    progress::record_game_play(app, user).await;
    let result = GameResult { game, score: Some(score), cleared: Some(progress), ..GameResult::default() };
    progress::report_game_result(app, user, &result).await;

    let lower = matches!(board, Board::Stats { lower: true });
    let score = i64::from(kept.score);
    let kind = match previous {
        Some(None) if score > 0 => Some("first-score"),
        Some(Some(best)) if score > 0 && (if lower { score < best } else { score > best }) => Some("pb"),
        _ => None,
    };
    let Some(kind) = kind else { return Ok(Accepted { ranked, moment: None }) };
    let previous = previous.flatten();
    let rank = if ranked { rank_of(app, board, game, kept.score).await.ok() } else { None };
    let moment = Celebrated { kind, score, previous, rank };

    let recorded = record_best(app, &kept, previous).await.unwrap_or(false);
    // Only a run that is on the board is announced.
    if recorded && ranked {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Best<'a> {
            game_id: &'a str,
            game_title: &'a str,
            score: i64,
            previous_score: Option<i64>,
            achieved_at: At,
        }
        let title = app.build.games.get(game).map_or(game, |known| known.title.as_str());
        let data = Best { game_id: game, game_title: title, score, previous_score: previous, achieved_at: At::now() };
        crate::webhooks::emit(app, user, "personal_best.created", &data).await;
    }
    if ranked
        && kind == "pb"
        && let Err(error) = tell_recipes(app, &kept).await
    {
        eprintln!("[api] recipes: emit failed: {error:?}");
    }
    Ok(Accepted { ranked, moment: Some(moment) })
}
