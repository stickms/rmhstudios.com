//! The reputation: one's own, the board, and the ledger of it (`engine/ledger.server.ts`). `reason` and `metadata` are
//! never read.

use base64::Engine;
use base64::engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD};
use http::{Method, header};
use serde::Serialize;

use super::{caught, xp::here, zone};
use crate::db::Sql;
use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY, Json as Any};
use crate::limit::{Limit, READ};
use crate::reply::{Json, Reply};
use crate::visible;

const OWN: Limit = Limit::new("doctrine-rep", 30.0, 60_000);
const BOARD: Limit = Limit::new("doctrine-rep-lb", 20.0, 60_000);
const BOARD_KEPT: Cached = Cached::public(30).shared(60).stale(300);

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/doctrine/reputation", own).limit(OWN),
        endpoint(Method::GET, "/api/doctrine/reputation/leaderboard", board)
            .for_whom(Who::Unasked)
            .limit(BOARD)
            .cached(BOARD_KEPT)
            .not_micro(),
        endpoint(Method::GET, "/api/doctrine/reputation/ledger", ledger).limit(READ),
        endpoint(Method::GET, "/api/doctrine/reputation/activity", activity).limit(READ),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Rank {
    name: &'static str,
    min_xp: i64,
    badge: &'static str,
}

/// `RANKS`.
const RANKS: [(&str, i64, &str); 7] = [
    ("Recruit", 0, "\u{1f518}"),
    ("Analyst", 100, "\u{1f4ca}"),
    ("Field Agent", 500, "\u{1f575}\u{fe0f}"),
    ("Case Officer", 1500, "\u{1f4c1}"),
    ("Station Chief", 5000, "\u{1f3db}\u{fe0f}"),
    ("Director", 15000, "\u{2b50}"),
    ("Shadow Ops", 50000, "\u{1f311}"),
];

fn rank(xp: i64) -> Rank {
    let (name, min_xp, badge) = RANKS.iter().rev().find(|rank| xp >= rank.1).copied().unwrap_or(RANKS[0]);
    Rank { name, min_xp, badge }
}

/// An answer that was written when it was made.
fn kept(body: &str) -> Reply {
    Reply { stream: None, status: http::StatusCode::OK, headers: http::HeaderMap::new(), body: body.to_owned().into() }
        .header(header::CONTENT_TYPE, "application/json")
}

fn text<T: Serialize>(value: &T) -> Result<String, Fail> {
    String::from_utf8(js::stringify(value)?).map_err(Fail::broke)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Own {
    total_xp: i32,
    current_streak: i32,
    longest_streak: i32,
    last_active_at: At,
    coalition_score: f64,
    sahur_count: i32,
    rank: Rank,
}

async fn own(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let user = ctx.me()?.id.clone();
    let done = async {
        let load = async || {
            let sql = r#"select "totalXp", "currentStreak", "longestStreak", "lastActiveAt", "coalitionScore", "sahurCount"
                from doctrine_reputation where "userId" = $1"#;
            let row = ctx.db.one("doctrineReputation.own", sql, &[&user]).await?;
            let own = match row {
                Some(row) => Own {
                    total_xp: row.try_get(0)?,
                    current_streak: row.try_get(1)?,
                    longest_streak: row.try_get(2)?,
                    last_active_at: row.try_get(3)?,
                    coalition_score: row.try_get(4)?,
                    sahur_count: row.try_get(5)?,
                    rank: rank(row.try_get::<_, i32>(0)?.into()),
                },
                None => Own {
                    total_xp: 0,
                    current_streak: 0,
                    longest_streak: 0,
                    last_active_at: At::now(),
                    coalition_score: 1.0,
                    sahur_count: 0,
                    rank: rank(0),
                },
            };
            text(&own)
        };
        let body = ctx.cache.get(&format!("doctrine:rep:{user}"), here(60_000), load).await?;
        Ok(kept(&body))
    };
    caught("GET /api/doctrine/reputation", done.await)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Standing {
    rank: usize,
    user_id: String,
    user: Player,
    total_xp: i32,
    current_streak: i32,
    level: Rank,
}

#[derive(Serialize)]
pub struct Player {
    pub id: String,
    pub name: Option<String>,
    pub handle: Option<String>,
    pub image: Option<String>,
}

async fn board(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let limit = js::page_size(query.first("limit"), 50, 100);
    let done = async {
        let hidden = visible::hidden_from_boards(&ctx).await?;
        let load = async || {
            let mut sql = Sql::new(
                r#"select r."userId", u.id, u.name, u.handle, u.image, r."totalXp", r."currentStreak"
                    from doctrine_reputation r join "user" u on u.id = r."userId""#,
            );
            if !hidden.is_empty() {
                let hidden = sql.arg((*hidden).clone());
                sql.push(&format!(r#" where not r."userId" = any({hidden})"#));
            }
            let limit = sql.arg(limit);
            sql.push(&format!(r#" order by r."totalXp" desc, r.id asc limit {limit}"#));
            let rows = sql.all(&ctx.db, "doctrineReputation.board").await?;
            let entries = rows
                .iter()
                .enumerate()
                .map(|(place, row)| {
                    let total: i32 = row.try_get(5)?;
                    Ok(Standing {
                        rank: place + 1,
                        user_id: row.try_get(0)?,
                        user: Player {
                            id: row.try_get(1)?,
                            name: row.try_get(2)?,
                            handle: row.try_get(3)?,
                            image: row.try_get(4)?,
                        },
                        total_xp: total,
                        current_streak: row.try_get(6)?,
                        level: rank(total.into()),
                    })
                })
                .collect::<Result<Vec<_>, Fail>>()?;
            text(&entries)
        };
        let body = ctx.cache.get(&format!("doctrine:leaderboard:rep:{limit}"), here(30_000), load).await?;
        Ok(kept(&body))
    };
    caught("GET /api/doctrine/reputation/leaderboard", done.await)
}

async fn reputation_of(ctx: &Ctx, user: &str) -> Result<Option<String>, Fail> {
    let sql = r#"select id from doctrine_reputation where "userId" = $1"#;
    let row = ctx.db.one("doctrineReputation.id", sql, &[&user]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?)
}

/// `atob` of a base64url text, as forgiving as it is.
fn decode_token(token: &str) -> Option<String> {
    let mut text = token.replace('-', "+").replace('_', "/");
    text.push_str(&"=".repeat((4 - token.len() % 4) % 4));
    text.retain(|c| !matches!(c, '\t' | '\n' | '\u{c}' | '\r' | ' '));
    if text.len().is_multiple_of(4) {
        text = text.strip_suffix("==").or_else(|| text.strip_suffix('=')).unwrap_or(&text).to_owned();
    }
    let loose = base64::engine::general_purpose::GeneralPurpose::new(
        &base64::alphabet::STANDARD,
        STANDARD_NO_PAD.config().with_decode_allow_trailing_bits(true),
    );
    let bytes = loose.decode(text).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    Some(text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned())
}

/// `decodeTimeIdCursor`.
fn cursor(token: &str) -> Option<(i64, String)> {
    let text = decode_token(token)?;
    let (ms, id) = text.split_once('.').filter(|(ms, _)| !ms.is_empty())?;
    let ms = js::number(ms);
    let whole = ms.fract() == 0.0 && ms.abs() <= js::MAX_SAFE_INTEGER as f64;
    let valid = whole && ms.abs() <= 8.64e15 && !id.is_empty() && js::len(id) <= 64;
    valid.then(|| (ms as i64, id.to_owned()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    rows: Vec<Line>,
    next_cursor: Option<String>,
    summary: Option<Summary>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    id: String,
    action: String,
    xp_delta: i32,
    at: At,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Summary {
    gained: i64,
    lost: i64,
    by_action: Vec<ByAction>,
}

#[derive(Serialize)]
struct ByAction {
    action: String,
    xp: i64,
}

/// The last thirty days, by action.
async fn summary(ctx: &Ctx, reputation: &str, now: At) -> Result<Summary, Fail> {
    let sql = r#"select action, "xpDelta" from doctrine_reputation_ledger where "reputationId" = $1 and "createdAt" >= $2
        order by "createdAt" desc, id asc limit 20000"#;
    let since = now.plus(-30 * DAY);
    let rows = ctx.db.all("doctrineReputationLedger.summary", sql, &[&reputation, &since]).await?;
    let mut summary = Summary::default();
    let mut net: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
    for row in &rows {
        let (action, delta): (String, i32) = (row.try_get(0)?, row.try_get(1)?);
        let delta = i64::from(delta);
        summary.gained += delta.max(0);
        summary.lost += (-delta).max(0);
        *net.entry(action).or_default() += delta;
    }
    summary.by_action =
        net.into_iter().filter(|(_, xp)| *xp != 0).map(|(action, xp)| ByAction { action, xp }).collect();
    summary.by_action.sort_by(|a, b| b.xp.abs().cmp(&a.xp.abs()).then_with(|| js::compare_ids(&a.action, &b.action)));
    Ok(summary)
}

/// `cursor: z.string().min(1).max(200).optional()`.
struct Asked(Option<String>);

impl Input for Asked {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Asked(given.query.text("cursor", 1..=200)?.map(str::to_owned)))
    }
}

/// `tz: z.string().max(64).optional()`.
struct Zone(Option<String>);

impl Input for Zone {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Zone(given.query.text("tz", 0..=64)?.map(str::to_owned)))
    }
}

async fn ledger(ctx: Ctx, Asked(token): Asked) -> Result<Reply, Fail> {
    let after = match token.as_deref() {
        Some(token) => match cursor(token) {
            // Outside the years 1 to 9999 the two spell a date apart.
            Some((ms, _)) if !(-62_135_596_800_000..253_402_300_800_000).contains(&ms) => return Err(Fail::Node),
            Some(after) => Some(after),
            None => return Ok(Reply::code(400, "INVALID_INPUT", "Check the form and try again")),
        },
        None => None,
    };
    let user = ctx.me()?.id.clone();
    let Some(reputation) = reputation_of(&ctx, &user).await? else {
        let summary = after.is_none().then(Summary::default);
        return Reply::json(&Page { rows: Vec::new(), next_cursor: None, summary });
    };
    let mut sql = Sql::new(
        r#"select id, action, "xpDelta", "createdAt" from doctrine_reputation_ledger where "reputationId" = "#,
    );
    let of = sql.arg(reputation.clone());
    sql.push(&of);
    if let Some((ms, id)) = &after {
        let (at, id) = (sql.arg(At(*ms)), sql.arg(id.clone()));
        sql.push(&format!(r#" and ("createdAt" < {at} or ("createdAt" = {at} and id < {id}))"#));
    }
    sql.push(r#" order by "createdAt" desc, id desc limit 31"#);
    let found = sql.all(&ctx.db, "doctrineReputationLedger.page").await?;
    let mut rows = found
        .iter()
        .map(|row| {
            Ok(Line { id: row.try_get(0)?, action: row.try_get(1)?, xp_delta: row.try_get(2)?, at: row.try_get(3)? })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    let more = rows.len() > 30;
    rows.truncate(30);
    let next_cursor =
        rows.last().filter(|_| more).map(|last| URL_SAFE_NO_PAD.encode(format!("{}.{}", last.at.0, last.id)));
    let summary = match after {
        Some(_) => None,
        None => Some(summary(&ctx, &reputation, At::now()).await?),
    };
    Reply::json(&Page { rows, next_cursor, summary })
}

#[derive(Serialize)]
struct Days {
    days: Any,
}

async fn activity(ctx: Ctx, Zone(asked): Zone) -> Result<Json<Days>, Fail> {
    let user = ctx.me()?.id.clone();
    // A zone only `Intl` knows, or none at all, which counts in UTC: Node says which.
    let tz = match asked.as_deref().filter(|tz| !tz.is_empty()) {
        Some(tz) => zone::known(&ctx, tz).await?.ok_or(Fail::Node)?,
        None => "UTC",
    };
    let Some(reputation) = reputation_of(&ctx, &user).await? else {
        return Ok(Json(Days { days: Any::Object(Vec::new()) }));
    };
    let sql = r#"select to_char(("createdAt" at time zone 'UTC') at time zone $2, 'YYYY-MM-DD')
        from doctrine_reputation_ledger where "reputationId" = $1 and "xpDelta" > 0 and "createdAt" >= $3
        order by "createdAt" desc, id asc limit 20000"#;
    // Sixteen weeks, and a day of slack for zones ahead and behind.
    let since = At::now().plus(-113 * DAY);
    let rows = ctx.db.all("doctrineReputationLedger.days", sql, &[&reputation, &tz, &since]).await?;
    let mut days: Vec<(String, f64)> = Vec::new();
    let mut places = std::collections::HashMap::new();
    for row in &rows {
        let day: String = row.try_get(0)?;
        let at = *places.entry(day.clone()).or_insert_with(|| {
            days.push((day, 0.0));
            days.len() - 1
        });
        days[at].1 += 1.0;
    }
    let days = Any::Object(days.into_iter().map(|(day, count)| (day, Any::Number(count))).collect());
    Ok(Json(Days { days }))
}
