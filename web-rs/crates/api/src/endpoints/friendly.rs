//! Friendly challenges (`lib/competitive/friendly.server.ts`): unranked, and they move no rating. Sending one notifies,
//! so it is Node's.

use http::{Method, header};
use serde::Serialize;

use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::limit::{READ, WRITE};
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::valid::{self, No, object};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/friendly", list).limit(READ),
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
