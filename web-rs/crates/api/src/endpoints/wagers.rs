//! Staked matches, as they are read (`lib/wager/wager.server.ts`). Making, accepting and reporting one are Node's: they
//! send notifications. A list is Node's while a challenge has run out, since to ask for it then pays the stake back.

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::people::{self, Person};
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/wager", list).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/wager/$id", one).for_whom(Who::Anybody),
    ]
}

/// `WAGER_ELIGIBLE_GAMES` (`lib/wager/eligible-games.ts`): the id, the title, and whether its hub reports the winner.
const GAMES: [(&str, &str, bool); 6] = [
    ("rmhtype", "RMHType", true),
    ("slice-it", "Slice It!", false),
    ("kowloon-knockout", "Kowloon Knockout", false),
    ("void-breaker", "Void Breaker", false),
    ("synapse-storm", "Synapse Storm", false),
    ("neon-driftway", "Neon Driftway", false),
];

struct Match {
    id: String,
    game: String,
    challenger: String,
    opponent: Option<String>,
    stake: i32,
    pot: i32,
    status: String,
    winner: Option<String>,
    source: Option<String>,
    challenger_said: Option<String>,
    opponent_said: Option<String>,
    expires: At,
    created: At,
}

const SELECT: &str = r#"select id, "gameId", "challengerId", "opponentId", "stakeCoins", "potCoins", status::text,
    "winnerId", "resultSource", "challengerReportedWinnerId", "opponentReportedWinnerId", "expiresAt", "createdAt"
    from wager_match"#;

fn read(row: &Row) -> Result<Match, Fail> {
    Ok(Match {
        id: row.try_get(0)?,
        game: row.try_get(1)?,
        challenger: row.try_get(2)?,
        opponent: row.try_get(3)?,
        stake: row.try_get(4)?,
        pot: row.try_get(5)?,
        status: row.try_get(6)?,
        winner: row.try_get(7)?,
        source: row.try_get(8)?,
        challenger_said: row.try_get(9)?,
        opponent_said: row.try_get(10)?,
        expires: row.try_get(11)?,
        created: row.try_get(12)?,
    })
}

/// `SerializedWager`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Shown {
    id: String,
    game_id: String,
    game_title: Option<&'static str>,
    game_href: Option<String>,
    authoritative: bool,
    stake_coins: i32,
    pot_coins: i32,
    status: String,
    challenger: Option<Person>,
    opponent: Option<Person>,
    winner_id: Option<String>,
    result_source: Option<String>,
    viewer_reported: bool,
    is_participant: bool,
    expires_at: At,
    created_at: At,
}

/// `serializeWager` for each, with who plays it.
async fn shown(ctx: &Ctx, matches: Vec<Match>, viewer: Option<&str>) -> Result<Vec<Shown>, Fail> {
    let ids: Vec<String> =
        matches.iter().flat_map(|m| [Some(m.challenger.clone()), m.opponent.clone()]).flatten().collect();
    let people = people::fresh(ctx, &ids).await?;
    let person = |id: &str| people.get(id).map(|person| (**person).clone());
    Ok(matches
        .into_iter()
        .map(|m| {
            let game = GAMES.iter().find(|game| game.0 == m.game);
            let is_challenger = viewer == Some(m.challenger.as_str());
            let is_opponent = viewer.is_some() && viewer == m.opponent.as_deref();
            let viewer_reported =
                if is_challenger { m.challenger_said.is_some() } else { is_opponent && m.opponent_said.is_some() };
            Shown {
                challenger: person(&m.challenger),
                opponent: m.opponent.as_deref().and_then(person),
                id: m.id,
                game_title: game.map(|game| game.1),
                game_href: game.map(|game| format!("/{}", game.0)),
                authoritative: game.is_some_and(|game| game.2),
                game_id: m.game,
                stake_coins: m.stake,
                pot_coins: m.pot,
                status: m.status,
                winner_id: m.winner,
                result_source: m.source,
                viewer_reported,
                is_participant: is_challenger || is_opponent,
                expires_at: m.expires,
                created_at: m.created,
            }
        })
        .collect())
}

#[derive(Serialize)]
struct Wagers {
    wagers: Vec<Shown>,
}

async fn list(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone());
    let mine = query.first("filter") == Some("mine");
    if mine && viewer.is_none() {
        return Ok(Reply::error(401, "Unauthorized"));
    }
    // `expireStaleWagers` pays stakes back, which is Node's to do.
    let stale = r#"select 1 from wager_match where status = 'OPEN' and "expiresAt" <= $1 limit 1"#;
    if ctx.db.one("wagerMatch.stale", stale, &[&At::now()]).await?.is_some() {
        return Err(Fail::Node);
    }
    let mut sql = Sql::new(SELECT);
    if let Some(viewer) = viewer.as_ref().filter(|_| mine) {
        let viewer = sql.arg(viewer.clone());
        sql.push(&format!(r#" where "challengerId" = {viewer} or "opponentId" = {viewer}"#));
    } else {
        sql.push(r#" where status = 'OPEN' and "opponentId" is null"#);
        if let Some(game) = query.first("game").filter(|game| !game.is_empty()) {
            let game = sql.arg(game.to_owned());
            sql.push(&format!(r#" and "gameId" = {game}"#));
        }
    }
    sql.push(r#" order by "createdAt" desc, id limit 30"#);
    let matches = sql.all(&ctx.db, "wagerMatch.list").await?.iter().map(read).collect::<Result<Vec<_>, _>>()?;
    Reply::json(&Wagers { wagers: shown(&ctx, matches, viewer.as_deref()).await? })
}

async fn one(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = format!("{SELECT} where id = $1");
    let Some(row) = ctx.db.one("wagerMatch.find", &sql, &[&ctx.param("id")]).await? else {
        return Ok(Reply::error(404, "Not found"));
    };
    let viewer = ctx.member().map(|user| user.id.as_str());
    let wager = shown(&ctx, vec![read(&row)?], viewer).await?.pop();
    #[derive(Serialize)]
    struct One {
        wager: Option<Shown>,
    }
    Reply::json(&One { wager })
}
