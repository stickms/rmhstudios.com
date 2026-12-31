//! Friendly challenges (`lib/competitive/friendly.server.ts`): unranked, and they move no rating.

use http::{Method, StatusCode, header};
use serde::Serialize;

use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::At;
use crate::limit::{READ, WRITE};
use crate::notify::{self, Notice, Preview, Type};
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::valid::{self, No, object};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/friendly", list).limit(READ),
        endpoint(Method::POST, "/api/friendly", send).limit(WRITE),
        endpoint(Method::POST, "/api/friendly/$id", act).limit(WRITE),
    ]
}

/// `HANDICAP_HOOKS`: the games that take a head start from their address, and where they are.
const HANDICAP_HOOKS: [(&str, &str); 1] = [("void-breaker", "/void-breaker")];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Handicap {
    kind: String,
    amount: i32,
    mine: bool,
    launch_url: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Challenge {
    id: String,
    game: String,
    status: String,
    incoming: bool,
    other: std::sync::Arc<Person>,
    handicap: Option<Handicap>,
    rating_gap: i32,
}

#[derive(Serialize)]
struct Challenges {
    challenges: Vec<Challenge>,
}

async fn list(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select id, game, status, "challengerId", "opponentId", "handicapKind", "handicapUserId",
            "handicapAmount", "ratingGap"
        from friendly_challenge
        where status in ('pending', 'accepted') and ("challengerId" = $1 or "opponentId" = $1)
        order by "createdAt" desc, id limit 50"#;
    let rows = ctx.db.all("friendlyChallenge.open", sql, &[me]).await?;
    let others = rows
        .iter()
        .map(|row| {
            let (challenger, opponent): (String, String) = (row.try_get(3)?, row.try_get(4)?);
            Ok(if opponent == *me { challenger } else { opponent })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    let people = people::fresh(&ctx, &others).await?;
    let mut challenges = Vec::with_capacity(rows.len());
    for (row, other) in rows.iter().zip(&others) {
        let Some(other) = people.get(other) else { return Err(Fail::broke("a player is not there")) };
        let game: String = row.try_get(1)?;
        let (kind, to): (Option<String>, Option<String>) = (row.try_get(5)?, row.try_get(6)?);
        let amount: i32 = row.try_get(7)?;
        let filled = |text: Option<String>| text.filter(|text| !text.is_empty());
        let handicap = filled(kind).zip(filled(to)).map(|(kind, to)| {
            let mine = to == *me;
            let hook = HANDICAP_HOOKS.iter().find(|(known, _)| *known == game).filter(|_| mine);
            let launch_url = hook.map(|(_, href)| format!("{href}?handicap={kind}:{amount}"));
            Handicap { kind, amount, mine, launch_url }
        });
        challenges.push(Challenge {
            id: row.try_get(0)?,
            status: row.try_get(2)?,
            incoming: row.try_get::<_, &str>(4)? == me,
            other: other.clone(),
            handicap,
            rating_gap: row.try_get(8)?,
            game,
        });
    }
    Ok(Reply::json(&Challenges { challenges })?.header(header::CACHE_CONTROL, "private, no-store"))
}

enum Action {
    Accept,
    Decline,
    Report { won: bool },
}

impl Input for Action {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(match fields.must("action", valid::one_of(&["accept", "decline", "report"]))? {
            "accept" => Action::Accept,
            "decline" => Action::Decline,
            "report" => Action::Report { won: fields.must("result", valid::one_of(&["win", "loss"]))? == "win" },
            _ => return Err(No.into()),
        })
    }
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn act(ctx: Ctx, action: Action) -> Result<Json<Done>, Fail> {
    let (me, id) = (&ctx.me()?.id, ctx.param("id"));
    let refused = |status, error| Fail::from(Reply::error(status, error));
    let sql = r#"select "challengerId", "opponentId", status from friendly_challenge where id = $1"#;
    let row = ctx.db.one("friendlyChallenge.byId", sql, &[&id]).await?;
    let Some(row) = row else { return Err(refused(404, "Challenge not found")) };
    let (challenger, opponent): (String, String) = (row.try_get(0)?, row.try_get(1)?);
    let status: &str = row.try_get(2)?;
    if challenger != *me && opponent != *me {
        return Err(refused(404, "Challenge not found"));
    }
    match action {
        Action::Accept | Action::Decline => {
            if opponent != *me {
                return Err(refused(403, "Only the opponent can respond"));
            }
            if status != "pending" {
                return Err(refused(409, "Already answered"));
            }
            let new = if matches!(action, Action::Accept) { "accepted" } else { "declined" };
            let sql = r#"update friendly_challenge set status = $2 where id = $1 and status = 'pending'"#;
            let args: [&dyn Arg; 2] = [&id, &new];
            ctx.db.all("friendlyChallenge.respond", sql, &args).await?;
        }
        Action::Report { won } => {
            if status != "accepted" {
                return Err(refused(409, "Challenge is not active"));
            }
            let other = if challenger == *me { opponent } else { challenger };
            let winner = if won { me.clone() } else { other };
            let sql = r#"update friendly_challenge set status = 'done', "winnerId" = $2, "resolvedAt" = $3
                where id = $1 and status = 'accepted'"#;
            let now = At::now();
            let args: [&dyn Arg; 3] = [&id, &winner, &now];
            ctx.db.all("friendlyChallenge.report", sql, &args).await?;
        }
    }
    Ok(Json(Done { ok: true }))
}

/// `RANKED_GAMES` of `lib/ranked/elo.ts`.
const RANKED_GAMES: [&str; 9] = [
    "altair",
    "rmhbox",
    "signal-forge",
    "vega",
    "void-breaker",
    "neon-driftway",
    "dream-rift",
    "laundry-sort",
    "synapse-storm",
];
/// `BASE_RATING`.
const BASE_RATING: i32 = 1000;

struct Challenged {
    game: String,
    opponent: String,
    handicap: bool,
}

impl Input for Challenged {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Challenged {
            game: fields.must("game", valid::text(0..=40))?.to_owned(),
            opponent: fields.must("opponent", valid::text(1..=64))?.to_owned(),
            handicap: fields.maybe("handicap", valid::boolean)?.unwrap_or(false),
        })
    }
}

/// `handicapFor`: what the lower rated gets, and whether that is the first of the two.
fn head_start(game: &str, first: i32, second: i32) -> Option<(&'static str, i32, bool, i32)> {
    // `HANDICAP_HOOKS`, `HANDICAP_MIN_GAP` and `HANDICAP_STEP`: at most three, for a gap of 100 and each 150 more.
    HANDICAP_HOOKS.iter().find(|(known, _)| *known == game)?;
    let gap = (first - second).abs();
    (gap >= 100).then(|| ("hp", (1 + (gap - 100) / 150).min(3), first < second, gap))
}

#[derive(Serialize)]
struct Sent {
    id: String,
}

/// `createFriendly`.
async fn send(ctx: Ctx, asked: Challenged) -> Result<Reply, Fail> {
    let user = ctx.me()?;
    let (me, name) = (user.id.clone(), user.name.clone());
    if !RANKED_GAMES.contains(&asked.game.as_str()) {
        return Ok(Reply::error(400, "Unknown game"));
    }
    let sql = r#"select id from "user" where id = $1 or handle = $1 limit 1"#;
    let Some(row) = ctx.db.one("user.byIdOrHandle", sql, &[&asked.opponent]).await? else {
        return Ok(Reply::error(404, "Player not found"));
    };
    let opponent: String = row.try_get(0)?;
    if opponent == me {
        return Ok(Reply::error(400, "You cannot challenge yourself"));
    }
    let sql = r#"select count(*) from friendly_challenge
        where "challengerId" = $1 and status in ('pending', 'accepted')"#;
    let open: i64 = match ctx.db.one("friendlyChallenge.count", sql, &[&me]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    if open >= 20 {
        return Ok(Reply::error(429, "Too many open challenges"));
    }
    let mut start = None;
    if asked.handicap && HANDICAP_HOOKS.iter().any(|(known, _)| *known == asked.game) {
        let sql = r#"select "userId", rating from elo_rating where game = $1 and "userId" in ($2, $3)"#;
        let args: [&dyn Arg; 3] = [&asked.game, &me, &opponent];
        let rows = ctx.db.all("eloRating.pair", sql, &args).await?;
        let rate = |id: &str| -> Result<i32, Fail> {
            for row in &rows {
                if row.try_get::<_, &str>(0)? == id {
                    return Ok(row.try_get(1)?);
                }
            }
            Ok(BASE_RATING)
        };
        start = head_start(&asked.game, rate(&me)?, rate(&opponent)?)
            .map(|(kind, amount, to_me, gap)| (kind, amount, if to_me { &me } else { &opponent }, gap));
    }
    let row = id::cuid();
    let sql = r#"insert into friendly_challenge
            (id, game, "challengerId", "opponentId", "handicapKind", "handicapAmount", "handicapUserId", "ratingGap")
        values ($1, $2, $3, $4, $5, $6, $7, $8)"#;
    let kind = start.map(|start| start.0);
    let amount = start.map_or(0, |start| start.1);
    let to = start.map(|start| start.2.clone());
    let gap = start.map_or(0, |start| start.3);
    let args: [&dyn Arg; 8] = [&row, &asked.game, &me, &opponent, &kind, &amount, &to, &gap];
    ctx.db.all("friendlyChallenge.create", sql, &args).await?;
    notify::create(
        &ctx.app,
        &Notice {
            actor: Some(&me),
            entity: Some(("friendly", &row)),
            preview: Preview::key("friendly-challenge", vec![("name", name.as_deref().unwrap_or("Someone").into())]),
            link: Some("/compete?tab=ranked"),
            ..Notice::new(&opponent, Type::System)
        },
    )
    .await;
    Ok(Reply::json(&Sent { id: row })?.status(StatusCode::CREATED))
}

#[cfg(test)]
mod tests {
    use super::head_start;

    #[test]
    fn a_head_start_is_the_lower_rated_players_and_no_more_than_three() {
        assert_eq!(head_start("void-breaker", 1000, 1099), None);
        assert_eq!(head_start("void-breaker", 1000, 1100), Some(("hp", 1, true, 100)));
        assert_eq!(head_start("void-breaker", 1250, 1000), Some(("hp", 2, false, 250)));
        assert_eq!(head_start("void-breaker", 3000, 1000), Some(("hp", 3, false, 2000)));
        assert_eq!(head_start("altair", 3000, 1000), None);
    }
}
