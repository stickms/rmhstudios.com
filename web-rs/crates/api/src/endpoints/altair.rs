//! Altair's boards and a member's own record (`features/altair/api/altair.*.server.ts`). What takes a run, a score or
//! coins stays Node's: it replays the run or counts it towards quests.

use http::Method;
use serde::Serialize;

use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, LEADERBOARD, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::limit::{Limit, READ};
use crate::reply::{Json as Answered, Reply};
use crate::{time_cursor, visible};

const HEAT_MAX: i32 = 20;
/// Rows a co-op board lists.
const COOP_BOARD: i64 = 10;
const PAGE: usize = 20;
/// The verifier's reason codes that the screen has words for (`REJECT_REASON_KEYS`).
const REASONS: [&str; 12] = [
    "invalid_log",
    "setup_mismatch",
    "stale_sim",
    "too_long_for_wall_clock",
    "illegal_event",
    "stalled",
    "end_mismatch",
    "step_mismatch",
    "timeout",
    "claim_mismatch",
    "error",
    "no_run",
];

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/altair/leaderboard", leaderboard)
            .for_whom(Who::Unasked)
            .limit(Limit::new("altair-leaderboard", 20.0, 60_000))
            .cached(LEADERBOARD),
        endpoint(Method::GET, "/api/altair/heat", heat).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/altair/coop-place", coop_place)
            .for_whom(Who::Anybody)
            .limit(READ)
            .cached(Cached::private(0)),
        endpoint(Method::GET, "/api/altair/runs", runs).limit(READ),
        endpoint(Method::GET, "/api/altair/run/status", run_status)
            .limit(Limit::new("altair-run-status", 60.0, 60_000).by_member()),
        endpoint(Method::GET, "/api/altair/meta", meta),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Ranked {
    username: String,
    best_time: f64,
    total_kills: i32,
    #[serde(rename = "totalXP")]
    total_xp: i32,
    total_gold: i32,
    total_time_survived: f64,
    games_played: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CoopRow {
    username: String,
    total_coop_wins: i32,
    total_revives_given: i32,
    total_coop_runs: i32,
}

fn coop_column(kind: &str) -> &'static str {
    if kind == "coop-wins" { "totalCoopWins" } else { "totalRevivesGiven" }
}

async fn leaderboard(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let kind = query.first("type").filter(|kind| !kind.is_empty()).unwrap_or("time");
    let hidden = visible::hidden_from_boards(&ctx).await?;
    if matches!(kind, "coop-wins" | "coop-revives") {
        let column = coop_column(kind);
        let sql = format!(
            r#"select coalesce(u.name, u.handle, 'Player'), p."totalCoopWins", p."totalRevivesGiven", p."totalCoopRuns"
            from altair_coop_profile p join "user" u on u.id = p."userId"
            where p."userId" <> all($1) and p."{column}" > 0 order by p."{column}" desc, p.id limit $2"#
        );
        let rows = ctx.db.all("altairCoopProfile.board", &sql, &[&*hidden, &COOP_BOARD]).await?;
        let board = rows.iter().map(|row| {
            Ok(CoopRow {
                username: row.try_get(0)?,
                total_coop_wins: row.try_get(1)?,
                total_revives_given: row.try_get(2)?,
                total_coop_runs: row.try_get(3)?,
            })
        });
        return Reply::json(&board.collect::<Result<Vec<_>, Fail>>()?);
    }
    let column = match kind {
        "kills" => "totalKills",
        "xp" => "totalXP",
        "gold" => "totalGold",
        "survival" => "totalTimeSurvived",
        _ => "bestTime",
    };
    let sql = format!(
        r#"select username, "bestTime", "totalKills", "totalXP", "totalGold", "totalTimeSurvived", "gamesPlayed"
        from "AltairPlayer" where "userId" is null or "userId" <> all($1) order by "{column}" desc, id limit 10"#
    );
    let rows = ctx.db.all("altairPlayer.board", &sql, &[&*hidden]).await?;
    let board = rows.iter().map(|row| {
        Ok(Ranked {
            username: row.try_get(0)?,
            best_time: row.try_get(1)?,
            total_kills: row.try_get(2)?,
            total_xp: row.try_get(3)?,
            total_gold: row.try_get(4)?,
            total_time_survived: row.try_get(5)?,
            games_played: row.try_get(6)?,
        })
    });
    Reply::json(&board.collect::<Result<Vec<_>, Fail>>()?)
}

#[derive(Serialize)]
struct Heat {
    unlocked: i32,
    max: i32,
}

/// `maxUnlockedHeat`: one more than the highest tier among the verified victories.
async fn heat(ctx: Ctx, (): ()) -> Result<Answered<Heat>, Fail> {
    let mut unlocked = 0;
    if let Some(user) = ctx.member() {
        let sql = r#"select max(case when loadout->>'heat' ~ '^[0-9]+$' then (loadout->>'heat')::int else 0 end)
            from altair_solo_run where "userId" = $1 and status in ('verified') and result->>'status' = 'victory'"#;
        let row = ctx.db.one("altairSoloRun.highestHeat", sql, &[&user.id]).await?;
        let cleared: Option<i32> = row.map(|row| row.try_get(0)).transpose()?.flatten();
        unlocked = cleared.map_or(0, |tier| tier.clamp(0, HEAT_MAX) + 1).min(HEAT_MAX);
    }
    Ok(Answered(Heat { unlocked, max: HEAT_MAX }))
}

struct Kind(&'static str);

impl Input for Kind {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.one_of("type", &["coop-wins", "coop-revives"])?.map(Kind).ok_or(Invalid::Query)
    }
}

#[derive(Serialize)]
struct Place {
    place: i64,
    value: i32,
    runs: i32,
}

async fn coop_place(ctx: Ctx, Kind(kind): Kind) -> Result<Answered<Option<Place>>, Fail> {
    let Some(user) = ctx.member() else { return Ok(Answered(None)) };
    let hidden = visible::hidden_from_boards(&ctx).await?;
    if hidden.contains(&user.id) {
        return Ok(Answered(None));
    }
    let sql = r#"select id, "totalCoopWins", "totalRevivesGiven", "totalCoopRuns"
        from altair_coop_profile where "userId" = $1"#;
    let Some(mine) = ctx.db.one("altairCoopProfile.mine", sql, &[&user.id]).await? else { return Ok(Answered(None)) };
    let id: String = mine.try_get(0)?;
    let value: i32 = mine.try_get(if kind == "coop-wins" { 1 } else { 2 })?;
    if value <= 0 {
        return Ok(Answered(None));
    }
    let column = coop_column(kind);
    let sql = format!(
        r#"select count(*) from altair_coop_profile
        where "userId" <> all($1) and ("{column}" > $2 or ("{column}" = $2 and id < $3))"#
    );
    let row = ctx.db.one("altairCoopProfile.ahead", &sql, &[&*hidden, &value, &id]).await?;
    let ahead: i64 = row.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
    let place = ahead + 1;
    let runs = mine.try_get(3)?;
    Ok(Answered((place > COOP_BOARD).then_some(Place { place, value, runs })))
}

struct Wanted {
    coop: bool,
    cursor: Option<String>,
}

impl Input for Wanted {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let kind = given.query.one_of("kind", &["solo", "coop"])?.ok_or(Invalid::Query)?;
        let cursor = given.query.text("cursor", 1..=200)?.map(str::to_owned);
        Ok(Wanted { coop: kind == "coop", cursor })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Solo {
    id: String,
    class_id: String,
    double_time: bool,
    issued_at: At,
    status: String,
    result: Option<Outcome>,
    reason: Option<String>,
    coins_credited: i32,
    first_clear: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Outcome {
    outcome: String,
    time_survived: f64,
    kills: f64,
    level: f64,
    bosses: usize,
}

/// `parseSoloResult`: none for what `soloResultSchema` refuses.
fn outcome(raw: &Json) -> Option<Outcome> {
    let status = raw.get("status")?.as_str().filter(|status| ["victory", "dead", "incomplete"].contains(status))?;
    let number = |name: &str| raw.get(name)?.as_f64().filter(|n| n.is_finite() && *n >= 0.0);
    let whole = |name: &str| number(name).filter(|n| n.fract() == 0.0 && *n <= js::MAX_SAFE_INTEGER as f64);
    let bosses = match raw.get("bossesDefeated") {
        None => 0,
        Some(list) => list.as_array().filter(|list| list.iter().all(|boss| boss.as_str().is_some()))?.len(),
    };
    Some(Outcome {
        outcome: status.to_owned(),
        time_survived: number("gameTime")?,
        kills: whole("kills")?,
        level: whole("level")?,
        bosses,
    })
}

/// `rejectReasonKey`: the code alone, never the verifier's own words.
fn reason(stored: Option<&str>) -> String {
    let code = js::trim(stored.unwrap_or_default().split(':').next().unwrap_or_default());
    if REASONS.contains(&code) { code.to_owned() } else { "unknown".to_owned() }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SoloPage {
    kind: &'static str,
    runs: Vec<Solo>,
    next_cursor: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Mine {
    class_id: String,
    final_level: i32,
    kills: i32,
    coins_earned: i32,
    time_survived: f64,
    was_downed: bool,
    was_revived: bool,
    revives_given: i32,
    was_alive_at_end: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Teammate {
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    class_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Match {
    id: String,
    played_at: At,
    victory: bool,
    duration_ms: Option<i32>,
    player_count: i32,
    double_time: bool,
    shared_kills: i32,
    bosses_defeated: i32,
    me: Mine,
    teammates: Vec<Teammate>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    runs: i32,
    wins: i32,
    win_rate: f64,
    revives_given: i32,
    revives_received: i32,
    kills: i32,
    favourite_class: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CoopPage {
    kind: &'static str,
    matches: Vec<Match>,
    next_cursor: Option<String>,
    /// On the first page alone, `null` for one who has no co-op profile.
    #[serde(skip_serializing_if = "Option::is_none")]
    coop_record: Option<Option<Record>>,
}

fn refused_cursor() -> Fail {
    Reply::code(400, "INVALID_INPUT", "Check the form and try again").into()
}

async fn runs(ctx: Ctx, wanted: Wanted) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let cursor = wanted.cursor.as_deref().map(|token| time_cursor::read(token, refused_cursor)).transpose()?;
    let (at, id) = cursor.map_or((None, None), |(at, id)| (Some(at), Some(id)));
    if !wanted.coop {
        let sql = r#"select id, "classId", "doubleTime", "issuedAt", status, result, "rejectReason", "coinsCredited",
                "firstClearBonus"
            from altair_solo_run where "userId" = $1
                and status in ('submitted', 'verified', 'rejected', 'unverified', 'abandoned', 'expired')
                and ($2::timestamp is null or "issuedAt" < $2 or ("issuedAt" = $2 and id < $3))
            order by "issuedAt" desc, id desc limit 21"#;
        let rows = ctx.db.all("altairSoloRun.mine", sql, &[me, &at, &id]).await?;
        let mut runs = Vec::new();
        let mut last = None;
        for row in rows.iter().take(PAGE) {
            let status: String = row.try_get(4)?;
            let verified = status == "verified";
            let result: Option<Json> = row.try_get(5)?;
            let stored: Option<String> = row.try_get(6)?;
            let (id, issued_at): (String, At) = (row.try_get(0)?, row.try_get(3)?);
            last = Some((issued_at, id.clone()));
            runs.push(Solo {
                id,
                class_id: row.try_get(1)?,
                double_time: row.try_get(2)?,
                issued_at,
                result: result.filter(|_| verified).as_ref().and_then(outcome),
                reason: matches!(status.as_str(), "rejected" | "unverified").then(|| reason(stored.as_deref())),
                coins_credited: if verified { row.try_get(7)? } else { 0 },
                first_clear: verified && row.try_get::<_, i32>(8)? > 0,
                status,
            });
        }
        let next_cursor = last.filter(|_| rows.len() > PAGE).map(|(at, id)| time_cursor::write(at, &id));
        return Reply::json(&SoloPage { kind: "solo", runs, next_cursor });
    }

    let sql = r#"select p.id, p."createdAt", p."classId", p."finalLevel", p.kills, p."coinsEarned", p."timeSurvived",
            p."wasDowned", p."wasRevived", p."revivesGiven", p."wasAliveAtEnd", m.id, m.victory, m."durationMs",
            m."playerCount", m."doubleTime", m."sharedKills", coalesce(cardinality(m."bossesDefeated"), 0)
        from altair_match_player p join altair_match m on m.id = p."matchId"
        where p."userId" = $1 and ($2::timestamp is null or p."createdAt" < $2 or (p."createdAt" = $2 and p.id < $3))
        order by p."createdAt" desc, p.id desc limit 21"#;
    let rows = ctx.db.all("altairMatchPlayer.mine", sql, &[me, &at, &id]).await?;
    let page = &rows[..rows.len().min(PAGE)];
    let played: Vec<String> = page.iter().map(|row| row.try_get(11)).collect::<Result<_, _>>()?;
    let mut others = Vec::new();
    let mut blocked = Vec::new();
    if !page.is_empty() {
        let sql = r#"select p."matchId", p."userId", p."classId", u.id, u.name
            from altair_match_player p left join "user" u on u.id = p."userId"
            where p."matchId" = any($1) and p."userId" <> $2 order by p.slot, p.id"#;
        others = ctx.db.all("altairMatchPlayer.teammates", sql, &[&played, me]).await?;
        let sql = r#"select case when "blockerId" = $1 then "blockedId" else "blockerId" end
            from user_block where "blockerId" = $1 or "blockedId" = $1"#;
        for row in ctx.db.all("userBlock.eitherWay", sql, &[me]).await? {
            blocked.push(row.try_get::<_, String>(0)?);
        }
    }
    let mut matches = Vec::with_capacity(page.len());
    let mut last = None;
    for (row, played) in page.iter().zip(&played) {
        let mut teammates = Vec::new();
        for other in &others {
            if other.try_get::<_, &str>(0)? != played {
                continue;
            }
            let (member, class_id): (String, String) = (other.try_get(1)?, other.try_get(2)?);
            let (user, name): (Option<String>, Option<String>) = (other.try_get(3)?, other.try_get(4)?);
            let name = name.filter(|name| {
                user.is_some_and(|user| user != "deleted-user") && name != "Deleted user" && !name.is_empty()
            });
            teammates.push(match name {
                _ if blocked.contains(&member) => Teammate { kind: "blocked", name: None, class_id },
                Some(name) => Teammate { kind: "player", name: Some(name), class_id },
                None => Teammate { kind: "deleted", name: None, class_id },
            });
        }
        let (id, played_at): (String, At) = (row.try_get(0)?, row.try_get(1)?);
        last = Some((played_at, id.clone()));
        matches.push(Match {
            id,
            played_at,
            victory: row.try_get(12)?,
            duration_ms: row.try_get(13)?,
            player_count: row.try_get(14)?,
            double_time: row.try_get(15)?,
            shared_kills: row.try_get(16)?,
            bosses_defeated: row.try_get(17)?,
            me: Mine {
                class_id: row.try_get(2)?,
                final_level: row.try_get(3)?,
                kills: row.try_get(4)?,
                coins_earned: row.try_get(5)?,
                time_survived: row.try_get(6)?,
                was_downed: row.try_get(7)?,
                was_revived: row.try_get(8)?,
                revives_given: row.try_get(9)?,
                was_alive_at_end: row.try_get(10)?,
            },
            teammates,
        });
    }
    let next_cursor = last.filter(|_| rows.len() > PAGE).map(|(at, id)| time_cursor::write(at, &id));
    let coop_record = match wanted.cursor {
        Some(_) => None,
        None => Some(record(&ctx, me).await?),
    };
    Reply::json(&CoopPage { kind: "coop", matches, next_cursor, coop_record })
}

/// `getCoopRecord`, with the class played most: ties to the most recent, then to the lower id.
async fn record(ctx: &Ctx, me: &str) -> Result<Option<Record>, Fail> {
    let sql = r#"select "totalCoopRuns", "totalCoopWins", "totalRevivesGiven", "totalRevivesReceived",
        "totalCoopKills" from altair_coop_profile where "userId" = $1"#;
    let Some(row) = ctx.db.one("altairCoopProfile.record", sql, &[&me]).await? else { return Ok(None) };
    let sql = r#"select "classId" from altair_match_player where "userId" = $1 group by "classId"
        order by count(*) desc, max("createdAt") desc, "classId" collate "C" limit 1"#;
    let favourite = ctx.db.one("altairMatchPlayer.favourite", sql, &[&me]).await?;
    let (runs, wins): (i32, i32) = (row.try_get(0)?, row.try_get(1)?);
    let win_rate =
        if runs <= 0 || wins <= 0 { 0.0 } else { (f64::from(wins) / f64::from(runs) * 100.0 + 0.5).floor().min(100.0) };
    Ok(Some(Record {
        runs,
        wins,
        win_rate,
        revives_given: row.try_get(2)?,
        revives_received: row.try_get(3)?,
        kills: row.try_get(4)?,
        favourite_class: favourite.map(|row| row.try_get(0)).transpose()?,
    }))
}

struct RunId(String);

impl Input for RunId {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.text("runId", 8..=64)?.map(|id| RunId(id.to_owned())).ok_or(Invalid::Query)
    }
}

#[derive(Serialize)]
struct Status {
    status: String,
    coins: i32,
}

async fn run_status(ctx: Ctx, RunId(run): RunId) -> Result<Answered<Status>, Fail> {
    let sql = r#"select status, "coinsCredited" from altair_solo_run where id = $1 and "userId" = $2"#;
    let row = ctx.db.one("altairSoloRun.status", sql, &[&run, &ctx.me()?.id]).await?;
    let Some(row) = row else { return Err(Reply::error(404, "Unknown run").into()) };
    Ok(Answered(Status { status: row.try_get(0)?, coins: row.try_get(1)? }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    coins: i32,
    upgrades: Json,
    unlocked_classes: Json,
    double_time_unlocked: bool,
    class_first_clears: Json,
    total_runs_played: i32,
    best_time_survived: f64,
    best_kills: i32,
    bosses_defeated: Json,
    bestiary: Json,
}

#[derive(Serialize)]
struct Saved {
    data: Option<Progress>,
}

async fn meta(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select coins, upgrades, "unlockedClasses", "doubleTimeUnlocked", "classFirstClears",
            "totalRunsPlayed", "bestTimeSurvived", "bestKills", "bossesDefeated", bestiary
        from altair_meta_progress where "userId" = $1"#;
    let data = match ctx.db.one("altairMetaProgress.mine", sql, &[&ctx.me()?.id]).await? {
        None => None,
        Some(row) => Some(Progress {
            coins: row.try_get(0)?,
            upgrades: row.try_get(1)?,
            unlocked_classes: row.try_get(2)?,
            double_time_unlocked: row.try_get(3)?,
            class_first_clears: row.try_get(4)?,
            total_runs_played: row.try_get(5)?,
            best_time_survived: row.try_get(6)?,
            best_kills: row.try_get(7)?,
            bosses_defeated: row.try_get(8)?,
            bestiary: Some(row.try_get::<_, Json>(9)?)
                .filter(|bestiary| !bestiary.is_null())
                .unwrap_or_else(|| Json::Object(Vec::new())),
        }),
    };
    Reply::json(&Saved { data })
}
