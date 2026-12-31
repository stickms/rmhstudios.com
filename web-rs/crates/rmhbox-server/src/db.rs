//! What RMHbox reads and writes in Postgres: sessions and linked accounts, restrictions, packs, matches, profiles and
//! the live boards. Timestamps are `timestamp(3)` in UTC, so they go and come as milliseconds.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::postgres::PgPoolOptions;
use sqlx::types::Json;
use sqlx::{AssertSqlSafe, PgPool, Row};

use crate::hub::MatchRecord;
use crate::log;

const HIDDEN_TTL_MS: u64 = 60_000;
const HIDDEN_ID_CAP: i64 = 5_000;
const BOARD_TTL_MS: u64 = 30_000;
const BOARD_READ_LIMIT: usize = 50;
const RESTRICTIONS_TTL_MS: u64 = 30_000;
const RESTRICTION_TIMEOUT: Duration = Duration::from_millis(1_500);
const FAIL_OPEN_BACKOFF_MS: u64 = 5_000;
const TRANSIENT_DISCORD_ID_PREFIX: &str = "discord:";

/// A live session.
#[derive(Clone, Debug)]
pub struct SessionRow {
    pub user_id: String,
    pub name: Option<String>,
    pub image: Option<String>,
    pub expires_at: u64,
    pub banned_until: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct LinkedRow {
    pub user_id: String,
    pub name: Option<String>,
    pub image: Option<String>,
    pub banned_until: Option<u64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardEntry {
    pub rank: usize,
    pub user_id: String,
    pub user_name: String,
    pub avatar_url: Option<String>,
    pub value: i64,
    pub games_played: i64,
    pub wins: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MinigameStat {
    pub games_played: f64,
    pub wins: f64,
    pub best_score: f64,
    pub total_score: f64,
    pub total_rank: f64,
    pub average_rank: f64,
}

/// A profile's `minigameStats` after one more game.
pub fn add_game(stats: &Value, minigame: &str, score: f64, rank: f64, won: bool) -> Value {
    let mut all = stats.as_object().cloned().unwrap_or_default();
    let mut stat: MinigameStat =
        all.get(minigame).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
    stat.games_played += 1.0;
    if won {
        stat.wins += 1.0;
    }
    stat.best_score = stat.best_score.max(score);
    stat.total_score += score;
    stat.total_rank += rank;
    stat.average_rank = stat.total_rank / stat.games_played;
    let whole = |n: f64| crate::hub::number(n);
    all.insert(
        minigame.to_owned(),
        json!({ "gamesPlayed": whole(stat.games_played), "wins": whole(stat.wins), "bestScore": whole(stat.best_score),
            "totalScore": whole(stat.total_score), "totalRank": whole(stat.total_rank),
            "averageRank": whole(stat.average_rank) }),
    );
    Value::Object(all)
}

/// `cuid()` of `lib/db/schema/columns.ts`: the format every row id has.
pub fn cuid() -> String {
    static COUNT: Mutex<(u64, Option<String>)> = Mutex::new((0, None));
    fn base36(mut n: u64, width: usize) -> String {
        let mut out = Vec::new();
        while n > 0 || out.is_empty() {
            out.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % 36) as usize]);
            n /= 36;
        }
        while out.len() < width {
            out.push(b'0');
        }
        out.iter().rev().map(|b| *b as char).collect()
    }
    fn block() -> String {
        base36(u64::from(u32::from_be_bytes(crate::hub::random_bytes())) % 36u64.pow(4), 4)
    }
    let mut count = COUNT.lock().unwrap_or_else(|e| e.into_inner());
    count.0 = (count.0 + 1) % 36u64.pow(4);
    let fingerprint = count.1.get_or_insert_with(block).clone();
    let time = base36(log::now_ms(), 0);
    format!("c{time}{}{fingerprint}{}{}", base36(count.0, 4), block(), block())
}

type Board = (u64, Vec<BoardEntry>);
/// When a member's timeouts were read, and when each ends.
type Timeouts = HashMap<String, (u64, Vec<Option<u64>>)>;

pub struct Db {
    pub pool: PgPool,
    hidden: tokio::sync::Mutex<Option<(u64, Vec<String>)>>,
    boards: tokio::sync::Mutex<HashMap<&'static str, Board>>,
    restrictions: Mutex<Timeouts>,
    fail_open_until: Mutex<u64>,
}

macro_rules! sql {
    ($text:expr) => {
        // Unnamed statements: a pooler in front of Postgres keeps no prepared ones.
        sqlx::query($text).persistent(false)
    };
}

impl Db {
    /// Connects on first use: the server starts with the database down.
    pub fn open(url: &str, max: u32) -> Result<Self, sqlx::Error> {
        let pool = PgPoolOptions::new()
            .max_connections(max)
            .idle_timeout(Duration::from_secs(30))
            .acquire_timeout(Duration::from_secs(10))
            .connect_lazy(url)?;
        Ok(Self {
            pool,
            hidden: Default::default(),
            boards: Default::default(),
            restrictions: Default::default(),
            fail_open_until: Default::default(),
        })
    }

    /// The session of a token whose user is not banned.
    pub async fn session(&self, token: &str) -> Result<Option<SessionRow>, sqlx::Error> {
        let row = sql!(
            r#"SELECT s."userId", (extract(epoch from s."expiresAt") * 1000)::float8 AS expires, u."name", u."image",
                 (extract(epoch from u."bannedUntil") * 1000)::float8 AS banned
               FROM "session" s
               JOIN "user" u ON u."id" = s."userId"
               WHERE s."token" = $1
                 AND (u."bannedUntil" IS NULL OR u."bannedUntil" <= now())
               LIMIT 1"#
        )
        .bind(token)
        .fetch_optional(&self.pool)
        .await?;
        row.map(|r| {
            Ok(SessionRow {
                user_id: r.try_get("userId")?,
                name: r.try_get("name")?,
                image: r.try_get("image")?,
                expires_at: r.try_get::<f64, _>("expires")? as u64,
                banned_until: r.try_get::<Option<f64>, _>("banned")?.map(|v| v as u64),
            })
        })
        .transpose()
    }

    /// The site account a Discord account is linked to.
    pub async fn linked(&self, discord_id: &str) -> Result<Option<LinkedRow>, sqlx::Error> {
        let row = sql!(
            r#"SELECT a."userId", u."name", u."image", (extract(epoch from u."bannedUntil") * 1000)::float8 AS banned
               FROM "account" a
               JOIN "user" u ON u."id" = a."userId"
               WHERE a."providerId" = 'discord' AND a."accountId" = $1
               LIMIT 1"#
        )
        .bind(discord_id)
        .fetch_optional(&self.pool)
        .await?;
        row.map(|r| {
            Ok(LinkedRow {
                user_id: r.try_get("userId")?,
                name: r.try_get("name")?,
                image: r.try_get("image")?,
                banned_until: r.try_get::<Option<f64>, _>("banned")?.map(|v| v as u64),
            })
        })
        .transpose()
    }

    /// Whether a moderator has this member timed out of messages. A read that fails lets them through, and reads are
    /// left alone for a while after it; the web tier still enforces the timeout.
    pub async fn restricted(&self, user_id: &str) -> bool {
        let now = log::now_ms();
        let live = |ends: &[Option<u64>]| ends.iter().any(|e| e.is_none_or(|e| e > now));
        let cached = self.restrictions.lock().unwrap_or_else(|e| e.into_inner()).get(user_id).cloned();
        if let Some((at, ends)) = cached
            && now >= at
            && now - at < RESTRICTIONS_TTL_MS
        {
            return live(&ends);
        }
        if now < *self.fail_open_until.lock().unwrap_or_else(|e| e.into_inner()) {
            return false;
        }
        let read = sql!(
            r#"SELECT (extract(epoch from "expiresAt") * 1000)::float8 AS ends FROM "feature_restriction"
               WHERE "userId" = $1 AND "feature" = 'message' AND "liftedAt" IS NULL
                 AND ("expiresAt" IS NULL OR "expiresAt" > (now() at time zone 'utc'))"#
        )
        .bind(user_id)
        .fetch_all(&self.pool);
        match tokio::time::timeout(RESTRICTION_TIMEOUT, read).await {
            Ok(Ok(rows)) => {
                let ends: Vec<Option<u64>> =
                    rows.iter().map(|r| r.try_get::<Option<f64>, _>("ends").ok().flatten().map(|v| v as u64)).collect();
                let answer = live(&ends);
                let mut cache = self.restrictions.lock().unwrap_or_else(|e| e.into_inner());
                if cache.len() >= 5_000 {
                    cache.clear();
                }
                cache.insert(user_id.to_owned(), (now, ends));
                answer
            }
            other => {
                *self.fail_open_until.lock().unwrap_or_else(|e| e.into_inner()) = now + FAIL_OPEN_BACKOFF_MS;
                let error = match other {
                    Ok(Err(e)) => e.to_string(),
                    _ => "restriction read timed out".into(),
                };
                log::error("restriction_check_failed", json!({ "userId": user_id, "error": error }));
                false
            }
        }
    }

    /// `loadPackPrompts`: the strings of a pack that may be loaded, by a code already held to its shape.
    pub async fn pack(&self, code: &str, game: &str) -> Option<Vec<Value>> {
        let read = sql!(
            r#"SELECT "prompts" FROM "rmhbox_pack"
               WHERE "code" = $1 AND "game" = $2 AND "hidden" = false AND "moderatedAt" IS NULL
               ORDER BY "id" LIMIT 1"#
        )
        .bind(code)
        .bind(game)
        .fetch_optional(&self.pool)
        .await;
        match read {
            Ok(row) => {
                let Json(prompts): Json<Value> = row?.try_get("prompts").ok()?;
                Some(prompts.as_array()?.iter().filter(|p| p.is_string()).cloned().collect())
            }
            Err(e) => {
                log::error("pack_load_failed", json!({ "code": code, "error": e.to_string() }));
                None
            }
        }
    }

    // ─── Matches ─────────────────────────────────────────────────

    /// `persistMatchResults`: it never fails the game; what fails is logged.
    pub async fn persist(&self, m: MatchRecord) {
        if rmhbox_rules::minigame(&m.minigame_id).is_none() {
            log::warn("match_persist_unknown_minigame", json!({ "lobbyId": m.lobby_id }));
            return;
        }
        if let Err(e) = self.persist_match(&m).await {
            log::error(
                "match_persist_error",
                json!({ "lobbyId": m.lobby_id, "minigameId": m.minigame_id, "error": e.to_string() }),
            );
        }
        // The boards read before this match are stale now.
        self.boards.lock().await.clear();
    }

    async fn persist_match(&self, m: &MatchRecord) -> Result<(), sqlx::Error> {
        let match_id = cuid();
        let now = log::now_ms() as i64;
        let winner = m.rankings.iter().find(|r| r.rank == 1).map(|r| r.user_id.clone());
        let duration = m.duration.round() as i64;
        sql!(
            r#"INSERT INTO "rmhbox_match"
                 ("id", "minigameId", "lobbyId", "startedAt", "endedAt", "durationMs", "winnerUserId", "playerCount",
                  "gameLog", "results")
               VALUES ($1, $2, $3, to_timestamp($4::float8 / 1000) at time zone 'utc',
                 to_timestamp($4::float8 / 1000) at time zone 'utc', $5::int4, $6, $7::int4, $8, $9)"#
        )
        .bind(&match_id)
        .bind(&m.minigame_id)
        .bind(&m.lobby_id)
        .bind(now)
        .bind(duration)
        .bind(winner)
        .bind(m.rankings.len() as i64)
        .bind(m.game_log.clone().map(Json))
        .bind(Json(json!(m.rankings)))
        .execute(&self.pool)
        .await?;

        // A Discord player with no linked account has no `user` row for a profile to point at.
        for ranking in &m.rankings {
            let Some(name) = m.names.get(&ranking.user_id) else { continue };
            if ranking.user_id.starts_with(TRANSIENT_DISCORD_ID_PREFIX) {
                continue;
            }
            // One player's failure must not lose the others' stats.
            if let Err(e) = self.persist_player(m, &match_id, ranking, name, duration, now).await {
                log::error(
                    "match_player_persist_error",
                    json!({ "matchId": match_id, "lobbyId": m.lobby_id, "error": e.to_string() }),
                );
            }
        }
        log::info("match_persisted", json!({ "matchId": match_id, "lobbyId": m.lobby_id }));
        Ok(())
    }

    async fn persist_player(
        &self,
        m: &MatchRecord,
        match_id: &str,
        ranking: &rmhbox_rules::types::Ranking,
        name: &str,
        duration: i64,
        now: i64,
    ) -> Result<(), sqlx::Error> {
        let won = ranking.rank == 1;
        let score = number_text(ranking.score);
        let existing = sql!(
            r#"SELECT "id", "minigameStats", "currentWinStreak", "bestWinStreak" FROM "rmhbox_profile"
               WHERE "userId" = $1 LIMIT 1"#
        )
        .bind(&ranking.user_id)
        .fetch_optional(&self.pool)
        .await?;
        let profile_id: String = match existing {
            Some(row) => {
                let Json(stats): Json<Value> = row.try_get("minigameStats")?;
                let stats = add_game(&stats, &m.minigame_id, ranking.score, f64::from(ranking.rank), won);
                let current: i32 = row.try_get("currentWinStreak")?;
                let best: i32 = row.try_get("bestWinStreak")?;
                let streak = if won { current + 1 } else { 0 };
                sql!(
                    r#"UPDATE "rmhbox_profile" SET
                         "totalGamesPlayed" = "totalGamesPlayed" + 1,
                         "totalWins" = "totalWins" + $2::int4,
                         "totalScore" = "totalScore" + $3::int4,
                         "totalPlayTimeMs" = "totalPlayTimeMs" + $4::int4,
                         "minigameStats" = $5, "currentWinStreak" = $6, "bestWinStreak" = $7,
                         "updatedAt" = to_timestamp($8::float8 / 1000) at time zone 'utc'
                       WHERE "userId" = $1"#
                )
                .bind(&ranking.user_id)
                .bind(i32::from(won))
                .bind(&score)
                .bind(duration)
                .bind(Json(stats))
                .bind(streak)
                .bind(best.max(streak))
                .bind(now)
                .execute(&self.pool)
                .await?;
                row.try_get("id")?
            }
            None => {
                let id = cuid();
                let stats = add_game(&json!({}), &m.minigame_id, ranking.score, f64::from(ranking.rank), won);
                sql!(
                    r#"INSERT INTO "rmhbox_profile"
                         ("id", "userId", "totalGamesPlayed", "totalWins", "totalScore", "totalPlayTimeMs",
                          "minigameStats", "currentWinStreak", "bestWinStreak", "updatedAt")
                       VALUES ($1, $2, 1, $3::int4, $4::int4, $5::int4, $6, $3::int4, $3::int4,
                         to_timestamp($7::float8 / 1000) at time zone 'utc')"#
                )
                .bind(&id)
                .bind(&ranking.user_id)
                .bind(i32::from(won))
                .bind(&score)
                .bind(duration)
                .bind(Json(stats))
                .bind(now)
                .execute(&self.pool)
                .await?;
                id
            }
        };
        let deltas: BTreeMap<&String, Value> =
            ranking.deltas.iter().map(|(k, v)| (k, crate::hub::number(*v))).collect();
        sql!(
            r#"INSERT INTO "rmhbox_match_player"
                 ("id", "matchId", "profileId", "userId", "userName", "rank", "score", "wasWinner", "stats")
               VALUES ($1, $2, $3, $4, $5, $6::int4, $7::int4, $8, $9)"#
        )
        .bind(cuid())
        .bind(match_id)
        .bind(profile_id)
        .bind(&ranking.user_id)
        .bind(name)
        .bind(i64::from(ranking.rank))
        .bind(&score)
        .bind(won)
        .bind(Json(json!(deltas)))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    // ─── The boards ──────────────────────────────────────────────

    /// Who is left off a board: the members who hide themselves and those banned now.
    async fn hidden(&self) -> Result<Vec<String>, sqlx::Error> {
        let mut memo = self.hidden.lock().await;
        let now = log::now_ms();
        if let Some((at, ids)) = memo.as_ref()
            && now - at < HIDDEN_TTL_MS
        {
            return Ok(ids.clone());
        }
        let rows = sql!(
            r#"(SELECT "userId" AS id FROM "user_profile" WHERE "hideFromLeaderboards" LIMIT $1)
               UNION
               (SELECT "id" FROM "user" WHERE "bannedUntil" > (now() at time zone 'utc') LIMIT $1)"#
        )
        .bind(HIDDEN_ID_CAP)
        .fetch_all(&self.pool)
        .await?;
        let ids: Vec<String> = rows.iter().filter_map(|r| r.try_get("id").ok()).collect();
        *memo = Some((now, ids.clone()));
        Ok(ids)
    }

    /// The first `limit` of a board; one read serves everyone for 30 seconds.
    pub async fn board(&self, metric: &str, limit: usize) -> Result<Vec<BoardEntry>, sqlx::Error> {
        let (metric, column) = match metric {
            "wins" => ("wins", "totalWins"),
            "games" => ("games", "totalGamesPlayed"),
            _ => ("score", "totalScore"),
        };
        // Held across the read, so that fetches that miss at once make one query.
        let mut boards = self.boards.lock().await;
        let now = log::now_ms();
        if let Some((at, rows)) = boards.get(metric)
            && now - at < BOARD_TTL_MS
        {
            return Ok(rows.iter().take(limit).cloned().collect());
        }
        let hidden = self.hidden().await?;
        // A profile reset by account deletion (no games) is never listed.
        let text = format!(
            r#"SELECT p."userId", p."{column}"::int8 AS value, p."totalGamesPlayed"::int8 AS played,
                 p."totalWins"::int8 AS wins, u."name", u."image"
               FROM "rmhbox_profile" p LEFT JOIN "user" u ON u."id" = p."userId"
               WHERE p."totalGamesPlayed" > 0 AND p."userId" <> ALL($1)
               ORDER BY p."{column}" DESC, p."id" LIMIT {BOARD_READ_LIMIT}"#
        );
        let found = sqlx::query(AssertSqlSafe(text)).persistent(false).bind(hidden).fetch_all(&self.pool).await?;
        let mut rows = Vec::new();
        for (i, r) in found.iter().enumerate() {
            rows.push(BoardEntry {
                rank: i + 1,
                user_id: r.try_get("userId")?,
                user_name: r.try_get::<Option<String>, _>("name")?.unwrap_or_else(|| "Unknown".into()),
                avatar_url: r.try_get("image")?,
                value: r.try_get("value")?,
                games_played: r.try_get("played")?,
                wins: r.try_get("wins")?,
            });
        }
        let out = rows.iter().take(limit).cloned().collect();
        boards.insert(metric, (now, rows));
        Ok(out)
    }
}

/// A score as text for an `int4` column: a fraction is refused by the database, as it refuses it from Node.
fn number_text(n: f64) -> String {
    format!("{n}")
}
