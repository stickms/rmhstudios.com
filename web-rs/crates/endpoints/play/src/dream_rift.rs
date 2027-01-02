//! Dream Rift's boards, a member's co-op runs, and the host filing one (`features/dream-rift/api/*.server.ts`,
//! `engine/coop-runs.ts`). The score stays Node's: it counts towards quests.

use std::collections::HashMap;

use http::Method;
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, LEADERBOARD, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::limit::{Limit, READ};
use crate::reply::{Json as Answered, Reply};
use crate::valid::{self, boolean, integer, object};
use crate::{time_cursor, visible};

/// A member who was erased (`DELETED_USER_ID`), and what says so of an account.
const DELETED: &str = "deleted-user";
const DELETED_REASON: &str = "account_deleted";
const DELETED_NAME: &str = "Deleted user";
/// The host has this long after the hub started a run to post it.
const FINISH_WINDOW: i64 = 6 * 60 * 60_000;
const PAGE: usize = 20;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/dream-rift/leaderboard", leaderboard)
            .for_whom(Who::Unasked)
            .limit(Limit::new("dream-rift-leaderboard", 20.0, 60_000))
            .cached(LEADERBOARD),
        endpoint(Method::GET, "/api/dream-rift/coop", board)
            .for_whom(Who::Unasked)
            .limit(Limit::new("dream-rift-coop-get", 20.0, 60_000))
            .cached(LEADERBOARD),
        endpoint(Method::GET, "/api/dream-rift/coop/mine", mine).limit(READ),
        endpoint(Method::POST, "/api/dream-rift/coop", finish).limit(Limit::new("dream-rift-coop-post", 5.0, 60_000)),
    ]
}

fn object_of<const N: usize>(fields: [(&str, Json); N]) -> Json {
    Json::Object(fields.into_iter().map(|(name, value)| (name.to_owned(), value)).collect())
}

fn text(value: Option<String>) -> Json {
    value.map_or(Json::Null, Json::String)
}

async fn leaderboard(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let wanted = query.first("difficulty").filter(|wanted| !wanted.is_empty()).unwrap_or("normal").to_lowercase();
    let field = match wanted.as_str() {
        "easy" => "highScoreEasy",
        "hard" => "highScoreHard",
        "lunatic" => "highScoreLunatic",
        _ => "highScoreNormal",
    };
    let hidden = visible::hidden_from_boards(&ctx).await?;
    let sql = format!(
        r#"select p.username, p."{field}", p."bestStage", p.character, p."spellsCaptured", u.id, u.handle, u.name,
            u.image
        from "DreamRiftPlayer" p left join "user" u on u.id = p."userId"
        where p."userId" is null or p."userId" <> all($1) order by p."{field}" desc, p.id limit 20"#
    );
    let rows = ctx.db.all("dreamRiftPlayer.board", &sql, &[&*hidden]).await?;
    let number = |value: i32| Json::Number(value.into());
    let mut board = Vec::with_capacity(rows.len());
    for row in &rows {
        let account = match row.try_get::<_, Option<String>>(5)? {
            Some(id) => object_of([
                ("id", Json::String(id)),
                ("handle", text(row.try_get(6)?)),
                ("name", text(row.try_get(7)?)),
                ("image", text(row.try_get(8)?)),
            ]),
            None => Json::Null,
        };
        board.push(object_of([
            ("username", Json::String(row.try_get(0)?)),
            (field, number(row.try_get(1)?)),
            ("bestStage", number(row.try_get(2)?)),
            ("character", Json::String(row.try_get(3)?)),
            ("spellsCaptured", number(row.try_get(4)?)),
            ("account", account),
        ]));
    }
    Reply::json(&board)
}

/// One slot of a run as it is stored (`readStoredPlayers`).
struct Stored {
    slot: Option<i64>,
    name: String,
    char_id: String,
    score: f64,
    account: Option<String>,
}

fn stored(players: &Json) -> Vec<Stored> {
    let slot = |item: &Json| item.get("slot")?.as_f64().filter(|slot| slot.fract() == 0.0).map(|slot| slot as i64);
    let text = |item: &Json, name: &str| item.get(name).and_then(Json::as_str).map(str::to_owned);
    players
        .as_array()
        .unwrap_or_default()
        .iter()
        .filter(|item| item.as_object().is_some() || item.as_array().is_some())
        .map(|item| Stored {
            slot: slot(item),
            name: text(item, "name").unwrap_or_default(),
            char_id: text(item, "charId").unwrap_or_else(|| "bllm".to_owned()),
            score: item.get("score").and_then(Json::as_f64).filter(|score| score.is_finite()).unwrap_or(0.0),
            account: item.get("account").and_then(|account| text(account, "id")),
        })
        .collect()
}

struct Run {
    id: String,
    difficulty: String,
    combined_score: i32,
    time_survived: i32,
    stage_reached: i32,
    cleared: bool,
    player_count: i32,
    players: Vec<Stored>,
    started: bool,
    finished_at: Option<At>,
    member_ids: Vec<String>,
    created_at: At,
}

impl Run {
    /// `slotAccountId`: from the hub's seats, or for a row from before them from the old snapshot.
    fn account<'a>(&'a self, player: &'a Stored) -> Option<&'a str> {
        let id = if self.started {
            usize::try_from(player.slot?).ok().and_then(|slot| self.member_ids.get(slot))
        } else {
            player.account.as_ref()
        };
        id.map(String::as_str).filter(|id| !id.is_empty())
    }
}

const COLUMNS: &str = r#"id, difficulty, "combinedScore", "timeSurvived", "stageReached", cleared, "playerCount",
    players, "startedAt" is not null, "finishedAt", coalesce("memberIds", '{}'), "createdAt""#;

fn run(row: &tokio_postgres::Row) -> Result<Run, Fail> {
    Ok(Run {
        id: row.try_get(0)?,
        difficulty: row.try_get(1)?,
        combined_score: row.try_get(2)?,
        time_survived: row.try_get(3)?,
        stage_reached: row.try_get(4)?,
        cleared: row.try_get(5)?,
        player_count: row.try_get(6)?,
        players: stored(&row.try_get::<_, Json>(7)?),
        started: row.try_get(8)?,
        finished_at: row.try_get(9)?,
        member_ids: row.try_get(10)?,
        created_at: row.try_get(11)?,
    })
}

struct Account {
    handle: Option<String>,
    name: Option<String>,
    image: Option<String>,
    banned_until: Option<At>,
    reason: Option<String>,
}

/// Every account a set of runs names, looked up once.
async fn accounts(ctx: &Ctx, runs: &[Run]) -> Result<HashMap<String, Account>, Fail> {
    let mut ids: Vec<&str> = runs
        .iter()
        .flat_map(|run| run.players.iter().filter_map(|player| run.account(player)))
        .filter(|id| *id != DELETED)
        .collect();
    ids.sort_unstable();
    ids.dedup();
    let mut found = HashMap::new();
    if ids.is_empty() {
        return Ok(found);
    }
    let sql = r#"select id, handle, name, image, "bannedUntil", "banReason" from "user" where id = any($1)"#;
    for row in ctx.db.all("user.coopSeats", sql, &[&ids]).await? {
        let account = Account {
            handle: row.try_get(1)?,
            name: row.try_get(2)?,
            image: row.try_get(3)?,
            banned_until: row.try_get(4)?,
            reason: row.try_get(5)?,
        };
        found.insert(row.try_get(0)?, account);
    }
    Ok(found)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Seen {
    char_id: String,
    score: f64,
    kind: &'static str,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

/// `resolvePlayerView`.
fn seen(run: &Run, player: &Stored, accounts: &HashMap<String, Account>, hidden: impl Fn(&str) -> bool) -> Seen {
    let nameless = |kind, name| {
        let (char_id, score) = (player.char_id.clone(), player.score);
        Seen { char_id, score, kind, name, handle: None, image: None }
    };
    let Some(id) = run.account(player) else {
        let typed = js::head(&player.name, 24);
        return nameless("guest", Some(typed.to_owned()).filter(|name| !name.is_empty()));
    };
    let account = accounts.get(id).filter(|account| {
        id != DELETED
            && account.reason.as_deref() != Some(DELETED_REASON)
            && account.name.as_deref() != Some(DELETED_NAME)
    });
    let Some(account) = account else { return nameless("deleted", None) };
    let banned = account.banned_until.is_some_and(|until| until > At::now());
    match account.name.as_deref().filter(|name| !name.is_empty()) {
        Some(name) if !hidden(id) && !banned => Seen {
            handle: account.handle.clone(),
            image: account.image.clone(),
            ..nameless("player", Some(name.to_owned()))
        },
        _ => nameless("anonymous", None),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    combined_score: i32,
    time_survived: i32,
    stage_reached: i32,
    cleared: bool,
    player_count: i32,
    players: Vec<Seen>,
    created_at: At,
}

struct Wanted {
    difficulty: &'static str,
    by_time: bool,
}

impl Input for Wanted {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let difficulty = given.query.one_of("difficulty", &["easy", "normal", "hard", "lunatic"])?;
        let metric = given.query.one_of("metric", &["combined", "time"])?;
        Ok(Wanted { difficulty: difficulty.unwrap_or("normal"), by_time: metric == Some("time") })
    }
}

async fn board(ctx: Ctx, wanted: Wanted) -> Result<Reply, Fail> {
    let hidden = visible::hidden_from_boards(&ctx).await?;
    let metric = if wanted.by_time { "timeSurvived" } else { "combinedScore" };
    let sql = format!(
        r#"select {COLUMNS} from "DreamRiftCoopRun" where difficulty = $1
            and ("finishedAt" is not null or "startedAt" is null)
        order by "{metric}" desc, "createdAt" desc, id limit 20"#
    );
    let rows = ctx.db.all("dreamRiftCoopRun.board", &sql, &[&wanted.difficulty]).await?;
    let runs = rows.iter().map(run).collect::<Result<Vec<_>, _>>()?;
    let accounts = accounts(&ctx, &runs).await?;
    let hide = |id: &str| hidden.iter().any(|hidden| hidden == id);
    let entries: Vec<Entry> = runs
        .iter()
        .map(|run| Entry {
            combined_score: run.combined_score,
            time_survived: run.time_survived,
            stage_reached: run.stage_reached,
            cleared: run.cleared,
            player_count: run.player_count,
            players: run.players.iter().map(|player| seen(run, player, &accounts, hide)).collect(),
            created_at: run.created_at,
        })
        .collect();
    Reply::json(&entries)
}

struct Cursor(Option<String>);

impl Input for Cursor {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Cursor(given.query.text("cursor", 1..=200)?.map(str::to_owned)))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MyRun {
    id: String,
    difficulty: String,
    combined_score: i32,
    time_survived: i32,
    stage_reached: i32,
    cleared: bool,
    player_count: i32,
    players: Vec<Seen>,
    created_at: At,
    ended_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MyRuns {
    runs: Vec<MyRun>,
    next_cursor: Option<String>,
}

async fn mine(ctx: Ctx, Cursor(cursor): Cursor) -> Result<Answered<MyRuns>, Fail> {
    let me = &ctx.me()?.id;
    let refused = || Fail::from(Reply::code(400, "INVALID_INPUT", "Check the form and try again"));
    let cursor = cursor.as_deref().map(|token| time_cursor::read(token, refused)).transpose()?;
    let (at, id) = cursor.map_or((None, None), |(at, id)| (Some(at), Some(id)));
    let sql = format!(
        r#"select {COLUMNS} from "DreamRiftCoopRun" where "memberIds" @> array[$1::text] and "finishedAt" is not null
            and ($2::timestamp is null or "finishedAt" < $2 or ("finishedAt" = $2 and id < $3))
        order by "finishedAt" desc, id desc limit 21"#
    );
    let rows = ctx.db.all("dreamRiftCoopRun.mine", &sql, &[me, &at, &id]).await?;
    let mut runs = rows.iter().map(run).collect::<Result<Vec<_>, _>>()?;
    let more = runs.len() > PAGE;
    runs.truncate(PAGE);
    let (accounts, hidden, blocked) =
        tokio::try_join!(accounts(&ctx, &runs), visible::hidden_from_boards(&ctx), visible::blocked(&ctx, Some(me)),)?;
    let hide = |id: &str| hidden.iter().chain(&blocked).any(|hidden| hidden == id);
    let next_cursor =
        runs.last().filter(|_| more).and_then(|last| last.finished_at.map(|at| time_cursor::write(at, &last.id)));
    let runs = runs
        .iter()
        .map(|run| MyRun {
            id: run.id.clone(),
            difficulty: run.difficulty.clone(),
            combined_score: run.combined_score,
            time_survived: run.time_survived,
            stage_reached: run.stage_reached,
            cleared: run.cleared,
            player_count: run.player_count,
            // The member's own seat is left out: the screen shows it.
            players: run
                .players
                .iter()
                .filter(|player| run.account(player) != Some(me.as_str()))
                .map(|player| seen(run, player, &accounts, hide))
                .collect(),
            created_at: run.created_at,
            ended_at: run.finished_at.unwrap_or(run.created_at),
        })
        .collect();
    Ok(Answered(MyRuns { runs, next_cursor }))
}

struct Seat {
    slot: i64,
    name: String,
    char_id: String,
    score: f64,
}

/// `coopFinishBody`.
struct Finish {
    run_id: String,
    combined_score: f64,
    time_survived: f64,
    stage_reached: f64,
    cleared: bool,
    players: Vec<Seat>,
}

fn between(low: f64, high: f64) -> impl Fn(&Json) -> Result<f64, valid::No> {
    move |value| value.as_f64().filter(|n| (low..=high).contains(n)).ok_or(valid::No)
}

/// `Math.round`.
fn round(n: f64) -> f64 {
    (n + 0.5).floor()
}

fn seat(value: &Json) -> Result<Seat, valid::No> {
    let fields = object(value)?;
    Ok(Seat {
        slot: fields.must("slot", integer(0..=3))?,
        name: fields.must("name", valid::text(0..=40))?.to_owned(),
        char_id: fields.must("charId", valid::text(1..=16))?.to_owned(),
        score: fields.must("score", between(0.0, 10_000_000.0))?,
    })
}

impl Input for Finish {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        fields.must("difficulty", valid::text(0..=16))?;
        let finish = Finish {
            run_id: fields.must("runId", valid::text(1..=64))?.to_owned(),
            combined_score: fields.must("combinedScore", between(0.0, 40_000_000.0))?,
            time_survived: fields.must("timeSurvived", between(0.0, 21_600.0))?,
            stage_reached: fields.must("stageReached", between(1.0, 99.0))?,
            cleared: fields.must("cleared", boolean)?,
            players: fields.must("players", valid::array(2..=4, seat))?,
        };
        let mut slots: Vec<i64> = finish.players.iter().map(|seat| seat.slot).collect();
        slots.sort_unstable();
        slots.dedup();
        if slots.len() == finish.players.len() { Ok(finish) } else { Err(Invalid::Body) }
    }
}

#[derive(Serialize)]
struct Done {
    success: bool,
}

/// `finishCoopRun`: the host, once, in time, with the seats the hub recorded.
async fn finish(ctx: Ctx, post: Finish) -> Result<Answered<Done>, Fail> {
    let me = &ctx.me()?.id;
    let now = At::now();
    let since = now.plus(-FINISH_WINDOW);
    let unknown = || Fail::from(Reply::code(404, "COOP_RUN_UNKNOWN", "That co-op run can't be posted"));
    let sql = r#"select coalesce("memberIds", '{}'), "playerCount" from "DreamRiftCoopRun"
        where id = $1 and "hostUserId" = $2 and "finishedAt" is null and "startedAt" >= $3 limit 1"#;
    let run = ctx.db.one("dreamRiftCoopRun.open", sql, &[&post.run_id, me, &since]).await?.ok_or_else(unknown)?;
    let (members, count): (Vec<String>, i32) = (run.try_get(0)?, run.try_get(1)?);
    let every_member = members
        .iter()
        .enumerate()
        .all(|(slot, id)| id.is_empty() || post.players.iter().any(|seat| seat.slot == slot as i64));
    let seats = i32::try_from(post.players.len()).map_err(Fail::broke)?;
    if seats != count || !every_member {
        return Err(unknown());
    }
    let players = post.players.iter().map(|seat| {
        let taken = members.get(seat.slot as usize).is_some_and(|id| !id.is_empty());
        let name = if taken { "" } else { js::head(js::trim(&seat.name), 24) };
        object_of([
            ("slot", Json::Number(seat.slot as f64)),
            ("name", Json::String(name.to_owned())),
            ("charId", Json::String(seat.char_id.clone())),
            ("score", Json::Number(round(seat.score))),
        ])
    });
    let players = Json::Array(players.collect());
    let whole = |n: f64| round(n) as i32;
    let sql = r#"update "DreamRiftCoopRun" set "finishedAt" = $4, "combinedScore" = $5, "timeSurvived" = $6,
            "stageReached" = $7, cleared = $8, players = $9
        where id = $1 and "hostUserId" = $2 and "finishedAt" is null and "startedAt" >= $3 and "playerCount" = $10
        returning id"#;
    let written = ctx
        .db
        .all(
            "dreamRiftCoopRun.finish",
            sql,
            &[
                &post.run_id,
                me,
                &since,
                &now,
                &whole(post.combined_score),
                &whole(post.time_survived),
                &whole(post.stage_reached),
                &post.cleared,
                &players,
                &seats,
            ],
        )
        .await?;
    if written.len() != 1 {
        return Err(unknown());
    }
    Ok(Answered(Done { success: true }))
}
