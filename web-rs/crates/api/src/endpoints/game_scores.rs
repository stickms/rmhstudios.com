//! The score routes that are `submitGameScore` and no more (`lib/game/api`): the shared one and those of Synapse Storm,
//! Neon Driftway and Void Breaker. The others judge a run by their game's own rules and stay Node's.

use http::Method;
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::js::Json as Any;
use crate::reply::Reply;
use crate::scores::{self, Celebrated, Submission};
use crate::valid;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/games/$id/score", shared).empty_body(),
        endpoint(Method::POST, "/api/games/synapse-storm/score", synapse),
        endpoint(Method::POST, "/api/neon-driftway/score", driftway),
        endpoint(Method::POST, "/api/void-breaker/score", void_breaker),
    ]
}

/// A run as a route hands it on.
#[derive(Default)]
struct Run {
    score: f64,
    progress: Option<f64>,
    duration_ms: Option<f64>,
    username: Option<String>,
    meta: Option<Vec<(String, f64)>>,
}

#[derive(Serialize)]
struct Refused<'a> {
    error: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'a str>,
}

#[derive(Serialize)]
struct Kept {
    success: bool,
    ranked: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    linked: Option<bool>,
    moment: Option<Celebrated>,
}

async fn submit(ctx: &Ctx, game: &str, run: Run, keep_claim: bool, linked: Option<bool>) -> Result<Reply, Fail> {
    let user = &ctx.me()?.id;
    let submission = Submission {
        game,
        user,
        score: run.score,
        progress: run.progress,
        duration_ms: run.duration_ms,
        username: run.username.as_deref(),
        meta: run.meta.as_deref(),
        keep_assist_claim: keep_claim,
    };
    match scores::submit(&ctx.app, &submission).await {
        Ok(done) => Reply::json(&Kept { success: true, ranked: done.ranked, linked, moment: done.moment }),
        Err(scores::Error::Rejected(no)) => {
            let mut reply = Reply::json(&Refused { error: &no.error, reason: no.reason })?;
            reply.status = http::StatusCode::from_u16(no.status).map_err(Fail::broke)?;
            Ok(reply)
        }
        Err(scores::Error::Fail(fail)) => Err(fail),
    }
}

/// `z.number()`, which is finite.
fn finite(value: &Any) -> Result<f64, valid::No> {
    value.as_f64().filter(|n| n.is_finite()).ok_or(valid::No)
}

/// `gameScoreBody`.
struct Shared(Run);

impl Shared {
    fn run(body: &Any) -> Result<Run, valid::No> {
        let body = valid::object(body)?;
        Ok(Run {
            score: body.must("score", finite)?,
            progress: body.maybe("progress", finite)?,
            duration_ms: body.maybe("durationMs", |v| finite(v).ok().filter(|n| *n >= 0.0).ok_or(valid::No))?,
            username: body.maybe("username", valid::text(0..=64))?.map(str::to_owned),
            meta: body.maybe("meta", |v| {
                let fields = v.as_object().ok_or(valid::No)?;
                fields.iter().map(|(name, value)| Ok((name.clone(), finite(value)?))).collect()
            })?,
        })
    }
}

impl Input for Shared {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Shared::run(given.body).map(Shared).map_err(|_| Invalid::Body)
    }
}

async fn shared(ctx: Ctx, run: Shared) -> Result<Reply, Fail> {
    let game = ctx.param("id").to_owned();
    submit(&ctx, &game, run.0, false, None).await
}

fn invalid(words: &str) -> Invalid {
    Invalid::Saying(Box::new(Reply::error(400, words)))
}

/// `synapseStormScoreBody`.
struct Synapse(Run);

impl Synapse {
    fn run(body: &Any) -> Result<Run, valid::No> {
        let names = ["score", "puzzlesSolved", "maxCombo", "peakDifficulty", "totalTime"];
        let body = valid::object(body)?.only(&names)?;
        let score = body.must("score", valid::integer(0..=10_000_000))?;
        let solved = body.must("puzzlesSolved", valid::integer(0..=10_000))?;
        let combo = body.must("maxCombo", valid::integer(0..=10_000))?;
        let peak =
            body.must("peakDifficulty", |v| finite(v).ok().filter(|n| (1.0..=100.0).contains(n)).ok_or(valid::No))?;
        let time =
            body.must("totalTime", |v| finite(v).ok().filter(|n| (0.0..=86_400.0).contains(n)).ok_or(valid::No))?;
        if (solved == 0 && score > 0) || combo > solved {
            return Err(valid::No);
        }
        Ok(Run {
            score: score as f64,
            progress: Some(combo as f64),
            duration_ms: Some((time * 1000.0 + 0.5).floor()),
            username: None,
            meta: Some(vec![("puzzlesSolved".to_owned(), solved as f64), ("peakDifficulty".to_owned(), peak)]),
        })
    }
}

impl Input for Synapse {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Synapse::run(given.body).map(Synapse).map_err(|_| invalid("Invalid score data"))
    }
}

async fn synapse(ctx: Ctx, run: Synapse) -> Result<Reply, Fail> {
    submit(&ctx, "synapse-storm", run.0, false, None).await
}

/// The loose bodies of Neon Driftway and Void Breaker: only `score` must be a number, any other field that is not of
/// its type counts as not there.
fn loose(body: &Any, progress: &str) -> Result<Run, Invalid> {
    let score =
        valid::object(body).and_then(|body| body.must("score", finite)).map_err(|_| invalid("Invalid score"))?;
    let number = |name: &str| body.get(name).and_then(Any::as_f64);
    Ok(Run {
        score,
        progress: Some(number(progress).unwrap_or(0.0)),
        duration_ms: number("timeMs"),
        username: body.get("username").and_then(Any::as_str).map(str::to_owned),
        meta: number("level").map(|level| vec![("level".to_owned(), level)]),
    })
}

struct Driftway(Run);

impl Input for Driftway {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        loose(given.body, "distance").map(Driftway)
    }
}

async fn driftway(ctx: Ctx, run: Driftway) -> Result<Reply, Fail> {
    // The ghost save that follows reads the same assist claim.
    submit(&ctx, "neon-driftway", run.0, true, Some(true)).await
}

struct Breaker(Run);

impl Input for Breaker {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let mut run = loose(given.body, "wave")?;
        // Void Breaker sends no level on.
        run.meta = None;
        Ok(Breaker(run))
    }
}

async fn void_breaker(ctx: Ctx, run: Breaker) -> Result<Reply, Fail> {
    submit(&ctx, "void-breaker", run.0, false, Some(true)).await
}
