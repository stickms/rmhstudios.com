//! The tracker's tables (`store.server.ts`), and writing what the community API says of the stack (`sync.server.ts`,
//! `admin.server.ts`).

use serde::{Deserialize, Serialize};
use tokio_postgres::Row;

use super::stats::Weights;
use super::{Client, Up, object};
use crate::App;
use crate::db::Sql;
use crate::fail::Fail;
use crate::js::{self, At, DAY, Json};

/// A match line. `account_id` is there for a stored one.
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_id: Option<f64>,
    pub match_id: f64,
    pub hero_id: f64,
    pub started_at: f64,
    #[serde(rename = "durationS")]
    pub duration_s: f64,
    pub game_mode: f64,
    pub match_mode: f64,
    pub team: f64,
    pub won: bool,
    pub kills: f64,
    pub deaths: f64,
    pub assists: f64,
    pub net_worth: f64,
    pub last_hits: f64,
    pub denies: f64,
    pub hero_level: f64,
    #[serde(rename = "abandonedS")]
    pub abandoned_s: Option<f64>,
    pub rank_badge: Option<f64>,
    pub rank_delta: Option<f64>,
    pub details: Option<Json>,
}

fn row_to_line(r: &Row) -> Result<Line, Fail> {
    let int = |at: usize| -> Result<f64, Fail> { Ok(f64::from(r.try_get::<_, i32>(at)?)) };
    let maybe = |at: usize| -> Result<Option<f64>, Fail> { Ok(r.try_get::<_, Option<i32>>(at)?.map(f64::from)) };
    Ok(Line {
        account_id: Some(r.try_get::<_, i64>(0)? as f64),
        match_id: r.try_get::<_, i64>(1)? as f64,
        hero_id: int(2)?,
        started_at: r.try_get::<_, At>(3)?.0.div_euclid(1000) as f64,
        duration_s: int(4)?,
        game_mode: int(5)?,
        match_mode: int(6)?,
        team: int(7)?,
        won: r.try_get(8)?,
        kills: int(9)?,
        deaths: int(10)?,
        assists: int(11)?,
        net_worth: int(12)?,
        last_hits: int(13)?,
        denies: int(14)?,
        hero_level: int(15)?,
        abandoned_s: maybe(16)?,
        rank_badge: maybe(17)?,
        rank_delta: maybe(18)?,
        details: r.try_get::<_, Option<Json>>(19)?.filter(|d| !d.is_null()),
    })
}

/// Stored lines for these accounts, newest first, optionally only since these seconds.
pub async fn load_lines(app: &App, accounts: &[i64], since: Option<f64>) -> Result<Vec<Line>, Fail> {
    if accounts.is_empty() {
        return Ok(Vec::new());
    }
    let mut sql = Sql::new(
        r#"select "accountId"::int8, "matchId", "heroId", "startedAt", "durationS", "gameMode", "matchMode", team, won,
            kills, deaths, assists, "netWorth", "lastHits", denies, "heroLevel", "abandonedS", "rankBadge", "rankDelta",
            details from deadlock_player_match where "accountId" = any("#,
    );
    let ids = sql.arg(accounts.to_vec());
    sql.push(&format!("{ids})"));
    if let Some(since) = since {
        let since = sql.arg(At(since as i64 * 1000));
        sql.push(&format!(r#" and "startedAt" >= {since}"#));
    }
    sql.push(r#" order by "startedAt" desc"#);
    sql.all(&app.db, "deadlockPlayerMatch.lines").await?.iter().map(row_to_line).collect()
}

pub async fn stack_accounts(app: &App) -> Result<Vec<i64>, Fail> {
    let sql = r#"select "accountId"::int8 from deadlock_stack_member"#;
    let rows = app.db.all("deadlockStackMember.accounts", sql, &[]).await?;
    rows.iter().map(|r| Ok(r.try_get(0)?)).collect()
}

/// Which of these accounts are on the stack.
pub async fn on_stack(app: &App, accounts: &[i64]) -> Result<Vec<i64>, Fail> {
    let sql = r#"select "accountId"::int8 from deadlock_stack_member where "accountId" = any($1)"#;
    let rows = app.db.all("deadlockStackMember.among", sql, &[&accounts.to_vec()]).await?;
    rows.iter().map(|r| Ok(r.try_get(0)?)).collect()
}

pub async fn impact_weights(app: &App) -> Result<Weights, Fail> {
    let sql = r#"select "rankedWeight", "unrankedWeight", "brawlWeight" from deadlock_settings where id = 1"#;
    let row = app.db.one("deadlockSettings.read", sql, &[]).await?;
    Ok(Weights::clean(match row {
        Some(r) => Some((r.try_get(0)?, r.try_get(1)?, r.try_get(2)?)),
        None => None,
    }))
}

pub const MAX_STACK: i64 = 40;

async fn store_new_lines(app: &App, account: i64, lines: &[Line]) -> Result<usize, Fail> {
    let sql = r#"select "matchId" from deadlock_player_match where "accountId" = $1"#;
    let rows = app.db.all("deadlockPlayerMatch.have", sql, &[&account]).await?;
    let have: std::collections::HashSet<i64> = rows.iter().map(|r| r.try_get(0)).collect::<Result<_, _>>()?;
    let fresh: Vec<&Line> =
        lines.iter().filter(|m| !have.contains(&(m.match_id as i64)) && m.started_at > 0.0).collect();
    for chunk in fresh.chunks(1000) {
        let data: Json = Json::parse(&js::stringify(chunk)?).ok_or_else(|| Fail::broke("lines"))?;
        let sql = r#"insert into deadlock_player_match ("accountId", "matchId", "heroId", "startedAt", "durationS",
                "gameMode", "matchMode", team, won, kills, deaths, assists, "netWorth", "lastHits", denies, "heroLevel",
                "abandonedS", "rankBadge", "rankDelta")
            select $1, x."matchId", x."heroId", to_timestamp(x."startedAt") at time zone 'UTC', x."durationS",
                x."gameMode", x."matchMode", x.team, x.won, x.kills, x.deaths, x.assists, x."netWorth", x."lastHits",
                x.denies, x."heroLevel", x."abandonedS", x."rankBadge", x."rankDelta"
            from jsonb_to_recordset($2::jsonb) as x("matchId" bigint, "heroId" int, "startedAt" float8,
                "durationS" int, "gameMode" int, "matchMode" int, team int, won boolean, kills int, deaths int,
                assists int, "netWorth" int, "lastHits" int, denies int, "heroLevel" int, "abandonedS" int,
                "rankBadge" int, "rankDelta" int)
            on conflict do nothing"#;
        app.db.all("deadlockPlayerMatch.add", sql, &[&account, &data]).await?;
    }
    Ok(fresh.len())
}

/// Sync one account's matches, and its mates when due. Returns how many matches were new.
async fn sync_account(app: &App, client: &Client, account: i64) -> Result<usize, Up> {
    let done = async {
        let added = store_new_lines(app, account, &client.match_history(account).await?).await?;
        let sql = r#"select "mateStats" from deadlock_player where "accountId" = $1"#;
        let row = app.db.one("deadlockPlayer.mates", sql, &[&account]).await?;
        let held: Option<Json> = match row {
            Some(r) => r.try_get(0).map_err(Fail::from)?,
            None => None,
        };
        let now = At::now();
        let at = held
            .as_ref()
            .filter(|h| h.get("rows").and_then(Json::as_array).is_some())
            .and_then(|h| h.get("at"))
            .and_then(Json::as_f64);
        let mut mates = None;
        if at.is_none_or(|at| now.0 as f64 - at > 6.0 * 3_600_000.0) {
            match client.mate_stats(account).await {
                Ok(rows) => {
                    let rows = Json::parse(&js::stringify(&rows).map_err(Fail::from)?).unwrap_or_default();
                    mates = Some(object([("at", Json::Number(now.0 as f64)), ("rows", rows)]));
                }
                Err(error) => eprintln!("[deadlock] mate-stats failed {error:?}"),
            }
        }
        let sql = r#"update deadlock_player set "lastSyncedAt" = $1, "lastSyncError" = null, "updatedAt" = $1,
            "mateStats" = coalesce($2::jsonb, "mateStats") where "accountId" = $3"#;
        app.db.all("deadlockPlayer.synced", sql, &[&now, &mates, &account]).await?;
        Ok::<_, Up>(added)
    };
    let result = done.await;
    if let Err(error) = &result {
        let message = match error {
            Up::Api { message, .. } => message.clone(),
            Up::Other(_) => "the sync failed".to_owned(),
        };
        let sql = r#"update deadlock_player set "lastSyncError" = $1, "updatedAt" = $2 where "accountId" = $3"#;
        let note = js::head(&message, 300).to_owned();
        if let Err(error) = app.db.all("deadlockPlayer.syncError", sql, &[&note, &At::now(), &account]).await {
            eprintln!("[deadlock:sync-error-note] {error:?}");
        }
    }
    result
}

/// Profile, rank and hero aggregates of one account, in three calls.
async fn refresh_profile(app: &App, client: &Client, account: i64) -> Result<(), Fail> {
    let asked = [account];
    let (profiles, ranks, heroes) =
        tokio::join!(client.steam_profiles(&asked), client.ranks(&asked), client.hero_stats(&asked));
    let failed = |label: &str, error: Up| eprintln!("[deadlock] {label} failed {error:?}");
    let profile = profiles.map_err(|e| failed("steam profiles", e)).ok().and_then(|mut p| p.remove(&account));
    let badge = ranks.map_err(|e| failed("ranks", e)).ok().and_then(|r| r.get(&account).copied());
    let stats = heroes.map_err(|e| failed("hero stats", e)).ok().and_then(|mut h| h.remove(&account));

    let mut sql = Sql::new("");
    let id = sql.arg(account);
    let mut columns = vec![(r#""updatedAt""#, sql.arg(At::now()))];
    if let Some(p) = profile {
        columns.push((r#""personaName""#, sql.arg(p.persona_name)));
        columns.push((r#""avatarUrl""#, sql.arg(p.avatar)));
        columns.push((r#""profileUrl""#, sql.arg(p.profile_url)));
        columns.push((r#""countryCode""#, sql.arg(p.country_code)));
    }
    if let Some(badge) = badge {
        columns.push((r#""rankBadge""#, sql.arg(badge as i64)));
    }
    if let Some(stats) = stats {
        columns.push((r#""heroStats""#, format!("{}::jsonb", sql.arg(Json::Array(stats)))));
    }
    let names: Vec<&str> = columns.iter().map(|c| c.0).collect();
    let marks: Vec<&str> = columns.iter().map(|c| c.1.as_str()).collect();
    let set: Vec<String> = names.iter().map(|name| format!("{name} = excluded.{name}")).collect();
    sql.push(&format!(
        r#"insert into deadlock_player ("accountId", {}) values ({id}, {}) on conflict ("accountId") do update set {}"#,
        names.join(", "),
        marks.join(", "),
        set.join(", ")
    ));
    sql.all(&app.db, "deadlockPlayer.upsert").await?;
    Ok(())
}

/// Fill `details` for recent matches of this account that have none, newest first.
async fn enrich_details(app: &App, client: &Client, account: i64, most: i64) -> Result<(), Fail> {
    let sql = r#"select "matchId" from deadlock_player_match
        where "accountId" = $1 and "startedAt" >= $2 and details is null
        group by "matchId" order by max("startedAt") desc limit $3"#;
    let since = At(At::now().0 - 21 * DAY);
    let pending = app.db.all("deadlockPlayerMatch.pending", sql, &[&account, &since, &most]).await?;
    for row in pending {
        let match_id: i64 = row.try_get(0)?;
        let found = match client.match_metadata(match_id).await {
            Ok(found) => found,
            Err(error) => {
                eprintln!("[deadlock] metadata {match_id} failed {error:?}");
                continue;
            }
        };
        let Some(meta) = found else { continue };
        for p in meta.players.iter().filter(|p| p.account_id == account as f64) {
            let details = Json::parse(&js::stringify(&p.details)?).unwrap_or_default();
            let sql =
                r#"update deadlock_player_match set details = $1::jsonb where "accountId" = $2 and "matchId" = $3"#;
            app.db.all("deadlockPlayerMatch.details", sql, &[&details, &account, &match_id]).await?;
        }
    }
    Ok(())
}

pub enum Added {
    Yes { account: i64, added: usize },
    Unreadable,
    Exists,
    Full,
}

async fn is_member(app: &App, account: i64) -> Result<bool, Fail> {
    Ok(!on_stack(app, &[account]).await?.is_empty())
}

pub async fn add_member(app: &App, input: &str, display_name: Option<String>, by: &str) -> Result<Added, Fail> {
    let client = Client::from_env();
    let Some(found) = client.steam.resolve_account(input, true).await else { return Ok(Added::Unreadable) };
    let account = i64::from(found.account_id);
    if is_member(app, account).await? {
        return Ok(Added::Exists);
    }
    let count = app.db.one("deadlockStackMember.count", "select count(*) from deadlock_stack_member", &[]).await?;
    let count: i64 = count.ok_or_else(|| Fail::broke("no count"))?.try_get(0)?;
    if count >= MAX_STACK {
        return Ok(Added::Full);
    }
    let now = At::now();
    let sql = r#"insert into deadlock_player ("accountId", "updatedAt") values ($1, $2) on conflict do nothing"#;
    app.db.all("deadlockPlayer.create", sql, &[&account, &now]).await?;
    let sql = r#"insert into deadlock_stack_member ("accountId", "displayName", "addedById", "updatedAt")
        values ($1, $2, $3, $4)"#;
    app.db.all("deadlockStackMember.create", sql, &[&account, &display_name, &by.to_owned(), &now]).await?;
    // The first sync runs now. A failure is recorded on the row, and the next scheduled run tries again.
    let mut added = 0;
    let first = async {
        refresh_profile(app, &client, account).await?;
        added = sync_account(app, &client, account).await?;
        enrich_details(app, &client, account, 6).await?;
        Ok::<_, Up>(())
    };
    if let Err(error) = first.await {
        eprintln!("[deadlock] first sync failed {account} {error:?}");
    }
    app.cache.drop_tag(super::read::TAG).await;
    Ok(Added::Yes { account, added })
}

/// One member now. None for an account that is not on the stack.
pub async fn sync_member_now(app: &App, account: i64) -> Result<Option<usize>, Fail> {
    if !is_member(app, account).await? {
        return Ok(None);
    }
    let client = Client::from_env();
    refresh_profile(app, &client, account).await?;
    let added = sync_account(app, &client, account).await?;
    enrich_details(app, &client, account, 8).await?;
    app.cache.drop_tag(super::read::TAG).await;
    Ok(Some(added))
}
