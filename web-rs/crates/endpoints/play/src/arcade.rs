//! The arcade (`lib/arcade`, `lib/game/results.server.ts`): the day's challenges and seeded runs, the daily basket, what
//! a member is playing, patch notes and tips. Claiming a reward, publishing a note (it queues notices) and the rival
//! (every game's board) are Node's.

use std::collections::HashMap;

use http::{Method, StatusCode, header};
use serde::{Deserialize, Serialize};
use tokio_postgres::Row;

use crate::arcade_lists::{Challenge, Modifier, Seeded};
use crate::cache::Keep;
use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, DAY, Json as Any};
use crate::limit::{Limit, READ, WRITE};
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::valid::{No, integer, object, one_of, text, trimmed};
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/arcade", state),
        endpoint(Method::GET, "/api/arcade/daily", daily).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/arcade/daily/start", daily_start).limit(WRITE),
        endpoint(Method::GET, "/api/arcade/runs", seed_board).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/arcade/runs", run).limit(Limit::new("arcade-run", 20.0, 60_000)),
        endpoint(Method::GET, "/api/arcade/basket", basket).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/arcade/basket/start", basket_start).limit(WRITE),
        endpoint(Method::POST, "/api/arcade/basket/finish", basket_finish).limit(Limit::new(
            "basket-finish",
            10.0,
            60_000,
        )),
        endpoint(Method::GET, "/api/arcade/backlog", backlog).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::PUT, "/api/arcade/backlog", set_backlog).limit(WRITE),
        endpoint(Method::DELETE, "/api/arcade/backlog", clear_backlog).limit(WRITE),
        endpoint(Method::GET, "/api/arcade/patch-notes", latest_note).for_whom(Who::Unasked).limit(READ),
        endpoint(Method::PATCH, "/api/arcade/patch-notes/$id", edit_note).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::DELETE, "/api/arcade/patch-notes/$id", delete_note).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::GET, "/api/arcade/patch-notes/admin/$gameId", all_notes).for_whom(Who::Admin).limit(READ),
        endpoint(Method::GET, "/api/arcade/tips", tips).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/arcade/tips", write_tip).limit(WRITE),
        endpoint(Method::PUT, "/api/arcade/tips", vote_tip).limit(WRITE),
    ]
}

/// `MAX_ATTEMPT_MS`: an attempt that has been open longer is no run.
const MOST_ATTEMPT: i64 = 3 * 60 * 60 * 1000;

fn private<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

/// `utcDayKey`.
fn today() -> String {
    crate::days::key(At::now().0.div_euclid(DAY))
}

/// FNV-1a, over the units of a JavaScript string.
fn hash(text: &str) -> u32 {
    text.encode_utf16().fold(0x811c_9dc5, |h, unit| (h ^ u32::from(unit)).wrapping_mul(0x0100_0193))
}

// ── The day's challenges ────────────────────────────────────────────────

/// `challengesForDay`: three games, and one of the challenges of each.
fn challenges<'a>(pool: &'a [Challenge], day: &str) -> Vec<&'a Challenge> {
    let mut games: Vec<&str> = Vec::new();
    for challenge in pool {
        if !games.contains(&challenge.game.as_str()) {
            games.push(&challenge.game);
        }
    }
    let mut chosen = Vec::new();
    for turn in 0..games.len().min(3) {
        let at = hash(&format!("{day}#g{turn}")) as usize % games.len();
        chosen.push(games.remove(at));
    }
    chosen
        .into_iter()
        .filter_map(|game| {
            let variants: Vec<&Challenge> = pool.iter().filter(|one| one.game == game).collect();
            let at = hash(&format!("{day}#m{game}")) as usize % variants.len().max(1);
            variants.get(at).copied()
        })
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct State<'a> {
    day_key: String,
    challenges: Vec<Shown<'a>>,
    streak: Streak,
}

#[derive(Serialize)]
struct Shown<'a> {
    #[serde(flatten)]
    challenge: &'a Challenge,
    id: String,
    progress: f64,
    completed: bool,
    claimed: bool,
}

#[derive(Serialize)]
struct Streak {
    current: i32,
    best: i32,
}

/// `getArcadeState`.
async fn state(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let day = today();
    let chosen = challenges(&ctx.build.arcade.challenges, &day);
    let ids: Vec<String> = chosen.iter().map(|one| format!("a.{day}.{}.{}", one.game, one.metric)).collect();
    let quests = r#"select "questId", progress, completed, claimed from user_quest
        where "userId" = $1 and "periodKey" = $2 and "questId" = any($3)"#;
    let streak = r#"select current, longest from streak where "userId" = $1 and kind = 'arcade'"#;
    let (quest_args, streak_args): ([&dyn Arg; 3], [&dyn Arg; 1]) = ([me, &day, &ids], [me]);
    let (rows, streak) = tokio::try_join!(
        ctx.db.all("userQuest.arcadeDay", quests, &quest_args),
        ctx.db.one("streak.arcade", streak, &streak_args),
    )?;
    let mut done: HashMap<String, (i32, bool, bool)> = HashMap::new();
    for row in &rows {
        done.insert(row.try_get(0)?, (row.try_get(1)?, row.try_get(2)?, row.try_get(3)?));
    }
    let shown = chosen.into_iter().zip(ids).map(|(challenge, id)| {
        let (progress, completed, claimed) = done.get(&id).copied().unwrap_or_default();
        Shown { challenge, progress: f64::from(progress).min(challenge.target), completed, claimed, id }
    });
    let streak = match streak {
        Some(row) => Streak { current: row.try_get(0)?, best: row.try_get(1)? },
        None => Streak { current: 0, best: 0 },
    };
    Reply::json(&State { challenges: shown.collect(), day_key: day, streak })
}

// ── Seeded runs ─────────────────────────────────────────────────────────

#[derive(Serialize)]
struct Mutator<'a> {
    day: String,
    #[serde(rename = "gameId")]
    game_id: &'a str,
    modifier: &'a Modifier,
    seed: u32,
}

/// `dailyMutator`: the day picks the game, and then turns through its modifiers.
fn mutator<'a>(seeded: &'a [Seeded], day: i64) -> Result<Mutator<'a>, Fail> {
    let none = || Fail::broke("the build has no seeded games");
    let turns = seeded.len() as i64;
    let game = seeded.get(day.rem_euclid(turns.max(1)) as usize).ok_or_else(none)?;
    let at = day.div_euclid(turns).rem_euclid(game.modifiers.len().max(1) as i64);
    let modifier = game.modifiers.get(at as usize).ok_or_else(none)?;
    let day = crate::days::key(day);
    let seed = hash(&format!("{day}:{}", game.id));
    Ok(Mutator { day, game_id: &game.id, modifier, seed })
}

fn now_mutator(ctx: &Ctx) -> Result<Mutator<'_>, Fail> {
    mutator(&ctx.build.arcade.seeded, At::now().0.div_euclid(DAY))
}

/// A row of a board, as both servers keep it.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ranked {
    rank: usize,
    user_id: String,
    score: i32,
    user: Person,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Placed {
    #[serde(flatten)]
    row: Ranked,
    is_me: bool,
}

/// `board`: kept for half a minute, without those who hide from boards.
async fn board(ctx: &Ctx, kind: &str, game: &str, seed: &str, most: i64) -> Result<Vec<Placed>, Fail> {
    let load = async || {
        let hidden = visible::hidden_from_boards(ctx).await?;
        let mut sql = Sql::new(&format!(
            r#"select r."userId", r.score, {} from arcade_seed_run r join "user" u on u.id = r."userId"
                left join user_profile up on up."userId" = u.id"#,
            people::COLUMNS
        ));
        let (kind, game) = (sql.arg(kind.to_owned()), sql.arg(game.to_owned()));
        let seed = sql.arg(seed.to_owned());
        sql.push(&format!(
            r#" where r.kind = {kind} and r."gameId" = {game} and r."seedKey" = {seed} and r.score is not null"#
        ));
        visible::not_by(&mut sql, "r", (*hidden).clone());
        let most = sql.arg(most);
        sql.push(&format!(r#" order by r.score desc, r."finishedAt" asc, r.id asc limit {most}"#));
        let rows = sql.all(&ctx.db, "arcadeSeedRun.board").await?;
        let ranked = rows.iter().enumerate().map(|(at, row)| {
            Ok(Ranked {
                rank: at + 1,
                user_id: row.try_get(0)?,
                score: row.try_get(1)?,
                user: Person::read(ctx, row, 2)?,
            })
        });
        ranked.collect::<Result<Vec<_>, Fail>>()
    };
    let key = format!("arcade:board:{kind}:{game}:{seed}");
    let rows = ctx.cache.get(&key, Keep::ms(30_000), load).await?;
    let me = ctx.member().map(|user| user.id.as_str());
    Ok(rows.iter().map(|row| Placed { is_me: me == Some(row.user_id.as_str()), row: row.clone() }).collect())
}

/// An attempt: its score, and when it was begun and finished.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Attempt {
    score: Option<i32>,
    started_at: At,
    finished_at: Option<At>,
}

async fn attempt(ctx: &Ctx, kind: &str, game: &str, seed: &str, me: &str) -> Result<Option<Row>, Fail> {
    let sql = r#"select score, "startedAt", "finishedAt", detail from arcade_seed_run
        where kind = $1 and "gameId" = $2 and "seedKey" = $3 and "userId" = $4"#;
    ctx.db.one("arcadeSeedRun.own", sql, &[&kind, &game, &seed, &me]).await
}

fn read_attempt(row: &Row) -> Result<Attempt, Fail> {
    Ok(Attempt { score: row.try_get(0)?, started_at: row.try_get(1)?, finished_at: row.try_get(2)? })
}

/// Claims the one counted attempt. False when it is used.
async fn claim(ctx: &Ctx, kind: &str, game: &str, seed: &str) -> Result<bool, Fail> {
    let sql = r#"insert into arcade_seed_run (id, kind, "gameId", "seedKey", "userId") values ($1, $2, $3, $4, $5)
        on conflict (kind, "gameId", "seedKey", "userId") do nothing returning id"#;
    let id = id::cuid();
    let args: [&dyn Arg; 5] = [&id, &kind, &game, &seed, &ctx.me()?.id];
    Ok(!ctx.db.all("arcadeSeedRun.claim", sql, &args).await?.is_empty())
}

#[derive(Serialize)]
struct Daily<'a> {
    mutator: Mutator<'a>,
    board: Vec<Placed>,
    mine: Option<Attempt>,
}

async fn daily(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let mutator = now_mutator(&ctx)?;
    let (day, game) = (mutator.day.clone(), mutator.game_id);
    let mine = async {
        match ctx.member() {
            Some(me) => attempt(&ctx, "daily", game, &day, &me.id).await?.as_ref().map(read_attempt).transpose(),
            None => Ok(None),
        }
    };
    let (board, mine) = tokio::try_join!(board(&ctx, "daily", game, &day, 25), mine)?;
    private(&Daily { mutator, board, mine })
}

#[derive(Serialize)]
struct Started<'a> {
    counted: bool,
    mutator: Mutator<'a>,
}

async fn daily_start(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let mutator = now_mutator(&ctx)?;
    let counted = claim(&ctx, "daily", mutator.game_id, &mutator.day).await?;
    Reply::json(&Started { counted, mutator: now_mutator(&ctx)? })
}

struct OfSeed {
    game: String,
    seed: String,
}

impl Input for OfSeed {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let game = given.query.text("gameId", 0..=48)?.ok_or(Invalid::Query)?.to_owned();
        let seed = given.query.text("seedKey", 0..=64)?.ok_or(Invalid::Query)?.to_owned();
        Ok(OfSeed { game, seed })
    }
}

#[derive(Serialize)]
struct SeedBoard {
    board: Vec<Placed>,
}

async fn seed_board(ctx: Ctx, asked: OfSeed) -> Result<Json<SeedBoard>, Fail> {
    Ok(Json(SeedBoard { board: board(&ctx, "seed", &asked.game, &asked.seed, 10).await? }))
}

/// `consumeAssistRun` with the claim kept: whether this run had assists on, which no board takes. What cannot be read of
/// the settings counts as assisted.
async fn assisted(ctx: &Ctx, me: &str, game: &str) -> bool {
    if !ctx.build.assisted_games.iter().any(|known| known == game) {
        return false;
    }
    if let Some(redis) = &ctx.redis {
        let raw = redis.get(&format!("assist-run:{game}:{me}")).await;
        if raw.and_then(|raw| Any::parse(&raw)).is_some_and(|claim| !claim.is_null()) {
            return true;
        }
    }
    let sql = r#"select "holdToPress", "speedFloorPerMille", "calmVisuals", "colorSafe", "noTimedInput"
        from game_assist_preference where "userId" = $1"#;
    let settings = async {
        let Some(row) = ctx.db.one("gameAssistPreference.own", sql, &[&me]).await? else { return Ok(false) };
        let honoured = ctx.build.arcade.honoured_assists.get(game);
        let honours = |name: &str| honoured.is_none_or(|list| list.iter().any(|known| known == name));
        Ok::<_, Fail>(
            (honours("holdToPress") && row.try_get::<_, bool>(0)?)
                || (honours("speedFloor") && row.try_get::<_, i32>(1)? < 1000)
                || (honours("calmVisuals") && row.try_get::<_, bool>(2)?)
                || (honours("colorSafe") && row.try_get::<_, bool>(3)?)
                || (honours("noTimedInput") && row.try_get::<_, bool>(4)?),
        )
    };
    settings.await.unwrap_or(true)
}

/// The numbers a run says of itself, by name.
type Detail = Vec<(String, f64)>;

/// `plausibleRun`: not a replay, only what cannot be.
fn plausible(ctx: &Ctx, game: &Seeded, score: i64, elapsed: i64, detail: Option<&Detail>) -> bool {
    if !(0..=game.max_score).contains(&score) || elapsed < game.min_duration_ms {
        return false;
    }
    if game.id == "laundry-sort" {
        let sorted = detail.and_then(|detail| detail.iter().find(|(name, _)| name == "sorted")).map(|(_, n)| *n);
        let Some(sorted) = sorted.filter(|n| n.fract() == 0.0 && (0.0..=10_000.0).contains(n)) else { return false };
        return score as f64 <= (sorted * ctx.build.arcade.laundry_ceiling + 0.5).floor();
    }
    true
}

fn as_json(detail: &Detail) -> Any {
    Any::Object(detail.iter().map(|(name, value)| (name.clone(), Any::Number(*value))).collect())
}

/// `assistedDetail`: the run is kept, its score beside it where no board reads it.
fn kept_aside(detail: Option<&Detail>, score: i64) -> Any {
    let mut fields: Vec<(String, Any)> = detail
        .into_iter()
        .flatten()
        .filter(|(name, _)| name != "assisted" && name != "assistedScore")
        .map(|(name, value)| (name.clone(), Any::Number(*value)))
        .collect();
    fields.push(("assisted".to_owned(), Any::Bool(true)));
    fields.push(("assistedScore".to_owned(), Any::Number(score as f64)));
    Any::Object(fields)
}

/// First finish wins: only an unfinished row is written. Says whether this one was.
async fn finish(
    ctx: &Ctx,
    [kind, game, seed]: [&str; 3],
    score: Option<i32>,
    detail: Option<Any>,
) -> Result<bool, Fail> {
    let sql = r#"update arcade_seed_run set score = $5, detail = coalesce($6, detail), "finishedAt" = $7
        where kind = $1 and "gameId" = $2 and "seedKey" = $3 and "userId" = $4 and "finishedAt" is null returning id"#;
    let now = At::now();
    let args: [&dyn Arg; 7] = [&kind, &game, &seed, &ctx.me()?.id, &score, &detail, &now];
    Ok(ctx.db.all("arcadeSeedRun.finish", sql, &args).await?.len() == 1)
}

struct NewRun {
    is_daily: bool,
    game: String,
    seed: String,
    score: i64,
    detail: Option<Detail>,
}

impl Input for NewRun {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let numbers = |value: &Any| {
            let entries = value.as_object().ok_or(No)?.iter().filter(|(name, _)| name != "__proto__");
            entries.map(|(name, value)| Ok((name.clone(), value.as_f64().ok_or(No)?))).collect::<Result<Detail, No>>()
        };
        Ok(NewRun {
            is_daily: fields.must("kind", one_of(&["daily", "seed"]))? == "daily",
            game: fields.must("gameId", text(0..=48))?.to_owned(),
            seed: fields.must("seedKey", text(0..=64))?.to_owned(),
            score: fields.must("score", integer(0..=10_000_000))?,
            detail: fields.maybe("detail", numbers)?,
        })
    }
}

#[derive(Serialize)]
struct Ran {
    counted: bool,
    best: Option<i64>,
}

/// `parseSeedKey` and `findModifier`: whether a seed key names a run of this game.
fn is_seed_key(game: &Seeded, key: &str) -> bool {
    let is_small = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_lowercase());
    let is_word =
        |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit());
    let Some((seed, variant)) = key.split_once(':') else { return false };
    let Some((a, b)) = variant.split_once('-') else { return false };
    let is_seed = (1..=10).contains(&seed.len())
        && seed.bytes().all(|byte| byte.is_ascii_digit())
        && seed.parse::<u64>().is_ok_and(|seed| seed <= u64::from(u32::MAX));
    if !is_seed || !is_small(a) || !is_word(b) {
        return false;
    }
    if game.modifiers.iter().any(|modifier| modifier.id == variant) {
        return true;
    }
    if game.id == "laundry-sort" {
        let seconds = js::number(b);
        return ["relaxed", "standard", "frantic"].contains(&a) && [60.0, 90.0, 120.0].contains(&seconds);
    }
    let of_a_modifier = |character: &str| {
        game.modifiers.iter().any(|one| one.options.get("character").and_then(Any::as_str) == Some(character))
    };
    // `b in DR_CHARS` finds what every object has, too.
    ["easy", "normal", "hard", "lunatic"].contains(&a) && (of_a_modifier(b) || b == "constructor")
}

fn refused(status: u16, error: &str) -> Result<Reply, Fail> {
    Ok(Reply::error(status, error))
}

/// `submitRun`.
async fn run(ctx: Ctx, new: NewRun) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some(game) = ctx.build.arcade.seeded.iter().find(|game| game.id == new.game) else {
        return refused(404, "Unknown game");
    };
    let score = i32::try_from(new.score).map_err(Fail::broke)?;
    let detail = new.detail.as_ref();
    let ran = |counted, best| Reply::json(&Ran { counted, best });
    if new.is_daily {
        let today = now_mutator(&ctx)?;
        if new.seed != today.day || game.id != today.game_id {
            return refused(400, "Not today's challenge");
        }
        let Some(row) = attempt(&ctx, "daily", &game.id, &new.seed, me).await? else {
            return refused(400, "No attempt was started");
        };
        let row = read_attempt(&row)?;
        if row.finished_at.is_some() {
            return ran(false, None);
        }
        let elapsed = At::now().0 - row.started_at.0;
        if elapsed > MOST_ATTEMPT || !plausible(&ctx, game, new.score, elapsed, detail) {
            return refused(400, "Implausible result");
        }
        let assisted = assisted(&ctx, me, &game.id).await;
        let of = ["daily", game.id.as_str(), new.seed.as_str()];
        let claimed = if assisted {
            finish(&ctx, of, None, Some(kept_aside(detail, new.score))).await?
        } else {
            finish(&ctx, of, Some(score), detail.map(as_json)).await?
        };
        return ran(claimed && !assisted, Some(new.score));
    }

    if !is_seed_key(game, &new.seed) {
        return refused(400, "Bad seed");
    }
    // A shared seed has no start, so the floor of the time is waived.
    if !plausible(&ctx, game, new.score, js::MAX_SAFE_INTEGER, detail) {
        return refused(400, "Implausible result");
    }
    let existing = attempt(&ctx, "seed", &game.id, &new.seed, me).await?;
    let existing = existing.map(|row| row.try_get::<_, Option<i32>>(0)).transpose()?;
    let best = existing.map(|score| i64::from(score.unwrap_or(0)));
    let now = At::now();
    let id = id::cuid();
    if assisted(&ctx, me, &game.id).await {
        // Never takes a ranked score's place. With none yet, the run is kept unranked.
        if existing.is_none() {
            let sql = r#"insert into arcade_seed_run (id, kind, "gameId", "seedKey", "userId", detail, "finishedAt")
                values ($1, 'seed', $2, $3, $4, $5, $6)"#;
            let kept = kept_aside(detail, new.score);
            let args: [&dyn Arg; 6] = [&id, &game.id, &new.seed, me, &kept, &now];
            ctx.db.all("arcadeSeedRun.aside", sql, &args).await?;
        }
        return ran(false, Some(best.unwrap_or(0)));
    }
    if existing.is_some_and(|known| i64::from(known.unwrap_or(-1)) >= new.score) {
        return ran(false, best);
    }
    let sql = r#"insert into arcade_seed_run (id, kind, "gameId", "seedKey", "userId", score, detail, "finishedAt")
        values ($1, 'seed', $2, $3, $4, $5, $6, $7)
        on conflict (kind, "gameId", "seedKey", "userId") do update
        set score = $5, detail = coalesce($6, arcade_seed_run.detail), "finishedAt" = $7"#;
    let detail = detail.map(as_json);
    let args: [&dyn Arg; 7] = [&id, &game.id, &new.seed, me, &score, &detail, &now];
    ctx.db.all("arcadeSeedRun.best", sql, &args).await?;
    ran(true, Some(new.score))
}

// ── The daily basket ────────────────────────────────────────────────────

const BASKET: &str = "laundry-sort";

#[derive(Serialize)]
struct Basket {
    day: String,
    seed: u32,
    options: BasketOptions,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BasketOptions {
    difficulty: &'static str,
    duration_sec: u32,
}

/// `basketFor`: the same basket for everybody, each day.
fn basket_for(day: String) -> Basket {
    let seed = hash(&format!("basket:{day}"));
    Basket { day, seed, options: BasketOptions { difficulty: "standard", duration_sec: 90 } }
}

#[derive(Serialize)]
struct Baskets {
    basket: Basket,
    board: Vec<Placed>,
    mine: Option<MyBasket>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MyBasket {
    score: Option<i32>,
    detail: Any,
    started_at: At,
    finished_at: Option<At>,
}

async fn basket(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let basket = basket_for(today());
    let day = basket.day.clone();
    let mine = async {
        let Some(me) = ctx.member() else { return Ok(None) };
        let Some(row) = attempt(&ctx, "basket", BASKET, &day, &me.id).await? else { return Ok(None) };
        let Attempt { score, started_at, finished_at } = read_attempt(&row)?;
        let detail = row.try_get::<_, Option<Any>>(3)?.unwrap_or_default();
        Ok::<_, Fail>(Some(MyBasket { score, detail, started_at, finished_at }))
    };
    let (board, mine) = tokio::try_join!(board(&ctx, "basket", BASKET, &day, 25), mine)?;
    private(&Baskets { basket, board, mine })
}

#[derive(Serialize)]
struct BasketStarted {
    counted: bool,
    basket: Basket,
}

async fn basket_start(ctx: Ctx, (): ()) -> Result<Json<BasketStarted>, Fail> {
    let counted = claim(&ctx, "basket", BASKET, &today()).await?;
    Ok(Json(BasketStarted { counted, basket: basket_for(today()) }))
}

struct Sorted {
    score: i64,
    detail: Detail,
}

impl Input for Sorted {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let detail = object(fields.get("detail").ok_or(No)?)?;
        let detail = ["sorted", "wrong", "missed", "bestCombo"]
            .into_iter()
            .map(|name| Ok((name.to_owned(), detail.must(name, integer(0..=10_000))? as f64)))
            .collect::<Result<Detail, No>>()?;
        Ok(Sorted { score: fields.must("score", integer(0..=1_000_000))?, detail })
    }
}

#[derive(Serialize)]
struct Counted {
    counted: bool,
}

/// `finishBasket`.
async fn basket_finish(ctx: Ctx, sorted: Sorted) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let day = today();
    let Some(row) = attempt(&ctx, "basket", BASKET, &day, me).await? else {
        return refused(400, "No attempt was started today");
    };
    let row = read_attempt(&row)?;
    if row.finished_at.is_some() {
        return Reply::json(&Counted { counted: false });
    }
    let elapsed = At::now().0 - row.started_at.0;
    let game = ctx.build.arcade.seeded.iter().find(|game| game.id == BASKET);
    let game = game.ok_or_else(|| Fail::broke("the build has no Laundry Sort"))?;
    if elapsed > MOST_ATTEMPT || !plausible(&ctx, game, sorted.score, elapsed, Some(&sorted.detail)) {
        return refused(400, "Implausible result");
    }
    let assisted = assisted(&ctx, me, BASKET).await;
    let of = ["basket", BASKET, day.as_str()];
    let claimed = if assisted {
        finish(&ctx, of, None, Some(kept_aside(Some(&sorted.detail), sorted.score))).await?
    } else {
        let score = i32::try_from(sorted.score).map_err(Fail::broke)?;
        finish(&ctx, of, Some(score), Some(as_json(&sorted.detail))).await?
    };
    Reply::json(&Counted { counted: claimed && !assisted })
}

// ── What a member is playing ────────────────────────────────────────────

/// `PLAY_STATUSES`.
const STATUSES: [&str; 5] = ["want", "playing", "finished", "completed", "dropped"];

/// The `gameId` of the query.
struct OfGame(String);

impl Input for OfGame {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(OfGame(given.query.text("gameId", 0..=64)?.ok_or(Invalid::Query)?.to_owned()))
    }
}

/// What Node keeps under `arcade:median:<game>`.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    median_minutes: Option<f64>,
    count: i64,
}

#[derive(Serialize)]
struct Backlog {
    stats: std::sync::Arc<Stats>,
    mine: Option<Playing>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Playing {
    status: String,
    finish_minutes: Option<i32>,
}

async fn backlog(ctx: Ctx, OfGame(game): OfGame) -> Result<Reply, Fail> {
    if !ctx.build.games.contains_key(&game) {
        return refused(404, "Unknown game");
    }
    let load = async || {
        let sql = r#"select percentile_cont(0.5) within group (order by "finishMinutes"), count(*)
            from game_play_status
            where "gameId" = $1 and status = any(array['finished', 'completed']) and "finishMinutes" is not null"#;
        let row = ctx.db.one("gamePlayStatus.median", sql, &[&game]).await?;
        let row = row.ok_or_else(|| Fail::broke("nothing was counted"))?;
        let median: Option<f64> = row.try_get(0)?;
        Ok(Stats { median_minutes: median.map(|median| (median + 0.5).floor()), count: row.try_get(1)? })
    };
    let mine = async {
        let Some(me) = ctx.member() else { return Ok(None) };
        let sql = r#"select status, "finishMinutes" from game_play_status where "userId" = $1 and "gameId" = $2"#;
        let row = ctx.db.one("gamePlayStatus.own", sql, &[&me.id, &game]).await?;
        row.map(|row| Ok::<_, Fail>(Playing { status: row.try_get(0)?, finish_minutes: row.try_get(1)? })).transpose()
    };
    let key = format!("arcade:median:{game}");
    let (stats, mine) = tokio::try_join!(ctx.cache.get(&key, Keep::ms(300_000), load), mine)?;
    Reply::json(&Backlog { stats, mine })
}

struct SetStatus {
    game: String,
    status: &'static str,
    minutes: Option<i32>,
}

impl Input for SetStatus {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let minutes = fields.nullable("finishMinutes", integer(1..=60_000))?.flatten();
        Ok(SetStatus {
            game: fields.must("gameId", text(0..=64))?.to_owned(),
            status: fields.must("status", one_of(&STATUSES))?,
            minutes: minutes.and_then(|minutes| i32::try_from(minutes).ok()),
        })
    }
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn set_backlog(ctx: Ctx, set: SetStatus) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    if !ctx.build.games.contains_key(&set.game) {
        return refused(404, "Unknown game");
    }
    // Only a finished game has a time.
    let minutes = set.minutes.filter(|_| matches!(set.status, "finished" | "completed"));
    let sql = r#"insert into game_play_status (id, "userId", "gameId", status, "finishMinutes", "updatedAt")
        values ($1, $2, $3, $4, $5, $6)
        on conflict ("userId", "gameId") do update set status = $4, "finishMinutes" = $5, "updatedAt" = $6"#;
    let (id, now) = (id::cuid(), At::now());
    let args: [&dyn Arg; 6] = [&id, me, &set.game, &set.status, &minutes, &now];
    ctx.db.all("gamePlayStatus.set", sql, &args).await?;
    Reply::json(&Done { ok: true })
}

async fn clear_backlog(ctx: Ctx, OfGame(game): OfGame) -> Result<Json<Done>, Fail> {
    let sql = r#"delete from game_play_status where "userId" = $1 and "gameId" = $2"#;
    ctx.db.all("gamePlayStatus.clear", sql, &[&ctx.me()?.id, &game]).await?;
    Ok(Json(Done { ok: true }))
}

// ── Patch notes ─────────────────────────────────────────────────────────

struct AtPath(String);

impl Input for AtPath {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(AtPath(given.query.text("path", 0..=80)?.ok_or(Invalid::Query)?.to_owned()))
    }
}

/// What Node keeps under `arcade:patch:<game>`, and drops when a note is written.
#[derive(Serialize, Deserialize)]
struct Latest {
    version: String,
    title: String,
    body: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Launch<'a> {
    game_id: Option<&'a str>,
    note: std::sync::Arc<Option<Latest>>,
}

async fn latest_note(ctx: Ctx, AtPath(path): AtPath) -> Result<Reply, Fail> {
    let game = ctx.build.arcade.paths.iter().find(|game| game.href == path);
    let note = match game {
        Some(game) => {
            let load = async || {
                let sql = r#"select version, title, body from game_patch_note where "gameId" = $1
                    order by "createdAt" desc limit 1"#;
                let row = ctx.db.one("gamePatchNote.latest", sql, &[&game.id]).await?;
                let latest = |row: Row| {
                    Ok::<_, Fail>(Latest { version: row.try_get(0)?, title: row.try_get(1)?, body: row.try_get(2)? })
                };
                row.map(latest).transpose()
            };
            ctx.cache.get(&format!("arcade:patch:{}", game.id), Keep::ms(300_000), load).await?
        }
        None => Default::default(),
    };
    let launch = Launch { game_id: game.map(|game| game.id.as_str()), note };
    Ok(Reply::json(&launch)?.header(header::CACHE_CONTROL, "public, max-age=60"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Note {
    id: String,
    version: String,
    title: String,
    body: String,
    created_at: At,
}

fn note(row: &Row) -> Result<Note, Fail> {
    Ok(Note {
        id: row.try_get(0)?,
        version: row.try_get(1)?,
        title: row.try_get(2)?,
        body: row.try_get(3)?,
        created_at: row.try_get(4)?,
    })
}

struct Edit {
    title: String,
    body: String,
}

impl Input for Edit {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Edit {
            title: fields.must("title", trimmed(1..=120))?.to_owned(),
            body: fields.must("body", trimmed(1..=1000))?.to_owned(),
        })
    }
}

/// `logAdminAction`, which never fails what was done.
async fn audit(ctx: &Ctx, action: &str, target: &str, detail: &str) -> Result<(), Fail> {
    let sql = r#"insert into admin_audit_log (id, "adminId", action, "targetType", "targetId", detail)
        values ($1, $2, $3, 'game_patch_note', $4, $5)"#;
    let id = id::cuid();
    let args: [&dyn Arg; 5] = [&id, &ctx.me()?.id, &action, &target, &js::head(detail, 500)];
    if let Err(fail) = ctx.db.all("adminAuditLog.create", sql, &args).await {
        eprintln!("[audit] failed to log action: {fail:?}");
    }
    Ok(())
}

#[derive(Serialize)]
struct Edited {
    note: Note,
}

async fn edit_note(ctx: Ctx, edit: Edit) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    let sql = r#"update game_patch_note set title = $2, body = $3 where id = $1
        returning id, version, title, body, "createdAt", "gameId""#;
    let args: [&dyn Arg; 3] = [&id, &edit.title, &edit.body];
    let Some(row) = ctx.db.one("gamePatchNote.edit", sql, &args).await? else {
        return refused(404, "Not found");
    };
    let game: String = row.try_get(5)?;
    ctx.cache.drop_key(&format!("arcade:patch:{game}")).await;
    audit(&ctx, "game_patch_note.edit", id, &game).await?;
    Reply::json(&Edited { note: note(&row)? })
}

async fn delete_note(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    let sql = r#"delete from game_patch_note where id = $1 returning "gameId""#;
    let Some(row) = ctx.db.one("gamePatchNote.delete", sql, &[&id]).await? else {
        return refused(404, "Not found");
    };
    let game: String = row.try_get(0)?;
    ctx.cache.drop_key(&format!("arcade:patch:{game}")).await;
    audit(&ctx, "game_patch_note.delete", id, &game).await?;
    Reply::json(&Done { ok: true })
}

/// The last note of the page before (`decodeUpdatesCursor`). What is no cursor is the first page.
struct After(Option<(At, String)>);

impl Input for After {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(After(given.query.text("cursor", 0..=80)?.and_then(place)))
    }
}

fn place(cursor: &str) -> Option<(At, String)> {
    let (at, id) = cursor.split_once('_')?;
    let is_at = (1..=15).contains(&at.len()) && at.bytes().all(|byte| byte.is_ascii_digit());
    let is_id = (1..=64).contains(&id.len())
        && id.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');
    (is_at && is_id).then(|| Some((At(at.parse().ok()?), id.to_owned())))?
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Notes {
    notes: Vec<Note>,
    next_cursor: Option<String>,
}

/// `UPDATES_PAGE_SIZE`.
const NOTES: usize = 20;

async fn all_notes(ctx: Ctx, After(after): After) -> Result<Reply, Fail> {
    let game = ctx.param("gameId");
    if !ctx.build.games.contains_key(game) {
        return refused(404, "Not found");
    }
    let mut sql = Sql::new(r#"select id, version, title, body, "createdAt" from game_patch_note"#);
    let of = sql.arg(game.to_owned());
    sql.push(&format!(r#" where "gameId" = {of}"#));
    if let Some((at, id)) = after {
        // A year of five digits is written in a way the database does not read.
        if at.date().0 > 9999 {
            return Err(Fail::broke("a cursor of a year past 9999"));
        }
        let (at, id) = (sql.arg(at), sql.arg(id));
        sql.push(&format!(r#" and ("createdAt" < {at} or ("createdAt" = {at} and id < {id}))"#));
    }
    sql.push(&format!(r#" order by "createdAt" desc, id desc limit {}"#, NOTES + 1));
    let rows = sql.all(&ctx.db, "gamePatchNote.page").await?;
    let notes = rows.iter().take(NOTES).map(note).collect::<Result<Vec<_>, Fail>>()?;
    let last = notes.last().filter(|_| rows.len() > NOTES);
    let next_cursor = last.map(|note| format!("{}_{}", note.created_at.0, note.id));
    Reply::json(&Notes { notes, next_cursor })
}

// ── Tips for achievements ───────────────────────────────────────────────

struct OfAchievement(String);

impl Input for OfAchievement {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(OfAchievement(given.query.text("achievementId", 0..=64)?.ok_or(Invalid::Query)?.to_owned()))
    }
}

fn is_achievement(ctx: &Ctx, id: &str) -> bool {
    ctx.build.achievements.iter().any(|one| one.id == id)
}

#[derive(Serialize)]
struct Tips {
    tips: Vec<Tip>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Tip {
    id: String,
    body: String,
    votes: i32,
    author: Person,
    is_mine: bool,
    voted: bool,
    removed: bool,
}

async fn tips(ctx: Ctx, OfAchievement(achievement): OfAchievement) -> Result<Reply, Fail> {
    if !is_achievement(&ctx, &achievement) {
        return refused(404, "Unknown achievement");
    }
    let me = ctx.member().map(|user| user.id.clone());
    let sql = format!(
        r#"select t.id, t.body, t.votes, t."userId" = $2,
                exists (select 1 from achievement_tip_vote v where v."tipId" = t.id and v."userId" = $2),
                t."moderatedAt" is not null, {}
            from achievement_tip t join "user" u on u.id = t."userId"
                left join user_profile up on up."userId" = u.id
            where t."achievementId" = $1 and (t."moderatedAt" is null or t."userId" = $2)
            order by t.votes desc, t."createdAt" desc, t.id asc limit 20"#,
        people::COLUMNS
    );
    let rows = ctx.db.all("achievementTip.top", &sql, &[&achievement, &me]).await?;
    let tips = rows.iter().map(|row| {
        Ok(Tip {
            id: row.try_get(0)?,
            body: row.try_get(1)?,
            votes: row.try_get(2)?,
            is_mine: row.try_get::<_, Option<bool>>(3)? == Some(true),
            voted: row.try_get(4)?,
            removed: row.try_get(5)?,
            author: Person::read(&ctx, row, 6)?,
        })
    });
    Reply::json(&Tips { tips: tips.collect::<Result<_, Fail>>()? })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Restricted {
    error: String,
    code: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    ends_at: Option<At>,
    feature: &'static str,
    until: Option<At>,
}

/// `restrictionResponse(member, 'comment')`, read afresh: the longest timeout wins, and one with no end beats any.
async fn may_comment(ctx: &Ctx, me: &str) -> Result<(), Fail> {
    let sql = r#"select "expiresAt" from feature_restriction
        where "userId" = $1 and feature = 'comment' and "liftedAt" is null and ("expiresAt" is null or "expiresAt" > $2)
        order by "expiresAt" desc nulls first limit 1"#;
    let now = At::now();
    let args: [&dyn Arg; 2] = [&me, &now];
    let Some(row) = ctx.db.one("featureRestriction.comment", sql, &args).await? else { return Ok(()) };
    let until: Option<At> = row.try_get(0)?;
    let (code, error) = match until {
        None => ("FEATURE_RESTRICTED", "This is restricted on your account. See Settings, Account status".to_owned()),
        Some(until) => (
            "FEATURE_RESTRICTED_UNTIL",
            format!("This is restricted on your account until {until}. See Settings, Account status"),
        ),
    };
    let body = Restricted { error, code, ends_at: until, feature: "comment", until };
    Err(Reply::json(&body)?.status(StatusCode::FORBIDDEN).into())
}

struct NewTip {
    achievement: String,
    body: String,
}

impl Input for NewTip {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(NewTip {
            achievement: fields.must("achievementId", text(0..=64))?.to_owned(),
            body: fields.must("body", trimmed(8..=500))?.to_owned(),
        })
    }
}

#[derive(Serialize)]
struct Written {
    id: String,
}

async fn write_tip(ctx: Ctx, tip: NewTip) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    may_comment(&ctx, me).await?;
    if !is_achievement(&ctx, &tip.achievement) {
        return refused(404, "Unknown achievement");
    }
    let sql = r#"select count(*) from achievement_tip where "userId" = $1 and "achievementId" = $2"#;
    let count = ctx.db.one("achievementTip.mine", sql, &[me, &tip.achievement]).await?;
    if count.map(|row| row.try_get::<_, i64>(0)).transpose()?.unwrap_or(0) >= 3 {
        return refused(409, "You can leave up to 3 tips per achievement.");
    }
    let sql = r#"insert into achievement_tip (id, "achievementId", "userId", body) values ($1, $2, $3, $4)"#;
    let id = id::cuid();
    ctx.db.all("achievementTip.create", sql, &[&id, &tip.achievement, me, &tip.body]).await?;
    Ok(Reply::json(&Written { id })?.status(StatusCode::CREATED))
}

struct OfTip(String);

impl Input for OfTip {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(OfTip(object(given.body)?.must("tipId", text(0..=40))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Voted {
    voted: bool,
}

async fn vote_tip(ctx: Ctx, OfTip(tip): OfTip) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select "userId", "moderatedAt" is not null from achievement_tip where id = $1"#;
    let row = ctx.db.one("achievementTip.byId", sql, &[&tip]).await?;
    let Some(row) = row else { return refused(404, "Unknown tip") };
    // One that a moderator removed is gone to everyone else.
    if row.try_get(1)? {
        return refused(404, "Unknown tip");
    }
    if row.try_get::<_, &str>(0)? == me {
        return refused(409, "You can't vote on your own tip.");
    }
    let tx = ctx.db.begin().await?;
    let sql = r#"delete from achievement_tip_vote where "tipId" = $1 and "userId" = $2 returning 1"#;
    let voted = tx.one("achievementTipVote.delete", sql, &[&tip, me]).await?.is_none();
    if voted {
        let sql = r#"insert into achievement_tip_vote ("tipId", "userId") values ($1, $2)"#;
        tx.all("achievementTipVote.create", sql, &[&tip, me]).await?;
    }
    let step: i32 = if voted { 1 } else { -1 };
    let sql = r#"update achievement_tip set votes = votes + $2 where id = $1 returning 1"#;
    if tx.one("achievementTip.votes", sql, &[&tip, &step]).await?.is_none() {
        return Err(Fail::broke("the tip is gone"));
    }
    tx.commit().await?;
    Reply::json(&Voted { voted })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hash_is_fnv_1a() {
        assert_eq!((hash(""), hash("a")), (0x811c_9dc5, 0xe40c_292c));
    }

    #[test]
    fn a_cursor_is_a_moment_and_an_id() {
        assert_eq!(place("12_c_d"), Some((At(12), "c_d".to_owned())));
        for text in ["", "12", "12_", "_c", "-1_c", "1234567890123456_c", "1_c.d"] {
            assert_eq!(place(text), None, "{text}");
        }
    }
}
