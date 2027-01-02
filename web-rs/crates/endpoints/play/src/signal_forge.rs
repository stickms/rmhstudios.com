//! Signal Forge's board and cloud save (`features/signal-forge/api`). Its score route goes through the games' shared
//! pipeline and grants achievements, both Node's.

use http::Method;
use serde::Serialize;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, LEADERBOARD, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json as Any};
use crate::limit::Limit;
use crate::reply::{Json, Reply};
use crate::valid::{boolean, integer, object};
use crate::{App, session, visible};

/// The most a save may say it is (`MAX_SAVE_BODY_BYTES`).
const MOST_SAVE: f64 = 512_000.0;

pub fn endpoints() -> Vec<Endpoint> {
    const BOARD: Limit = Limit::new("signal-forge-leaderboard", 20.0, 60_000);
    const LOAD: Limit = Limit::new("signal-forge-load", 20.0, 60_000);
    const SAVE: Limit = Limit::new("signal-forge-save", 20.0, 60_000);
    const ABANDON: Limit = Limit::new("signal-forge-abandon", 20.0, 60_000);
    vec![
        endpoint(Method::GET, "/api/signal-forge/leaderboard", leaderboard)
            .for_whom(Who::Unasked)
            .limit(BOARD)
            .cached(LEADERBOARD),
        endpoint(Method::GET, "/api/signal-forge/load", load).limit(LOAD),
        // The size is refused before anybody is asked who they are, so the handler asks.
        endpoint(Method::POST, "/api/signal-forge/save", save).for_whom(Who::Unasked).limit(SAVE).most_body(4_000_000),
        endpoint(Method::POST, "/api/signal-forge/abandon", abandon).limit(ABANDON),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Best {
    username: String,
    high_score: i32,
    floor_reached: i32,
    games_played: i32,
    updated_at: At,
}

async fn top(app: &App) -> Result<Vec<Best>, Fail> {
    let hidden = visible::hidden_from_boards(app).await?;
    let mut sql = Sql::new(
        r#"select username, "highScore", "floorReached", "gamesPlayed", "updatedAt" from "SignalForgePlayer""#,
    );
    if !hidden.is_empty() {
        let hidden = sql.arg(hidden.to_vec());
        sql.push(&format!(r#" where "userId" is null or "userId" <> all({hidden})"#));
    }
    sql.push(r#" order by "highScore" desc, "floorReached" desc, id limit 100"#);
    let rows = sql.all(&app.db, "signalForgePlayer.top").await?;
    rows.iter()
        .map(|row| {
            Ok(Best {
                username: row.try_get(0)?,
                high_score: row.try_get(1)?,
                floor_reached: row.try_get(2)?,
                games_played: row.try_get(3)?,
                updated_at: row.try_get(4)?,
            })
        })
        .collect()
}

async fn leaderboard(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    match top(&ctx).await {
        Ok(best) => Reply::json(&best),
        Err(error) => {
            eprintln!("[api] signal forge board: {error:?}");
            Ok(Reply::error(500, "Internal Server Error"))
        }
    }
}

/// The saved run of a member: no row at all, or what its column holds.
async fn saved(app: &App, me: &str) -> Result<Option<Option<Any>>, Fail> {
    let sql = r#"select "savedRunState" from "SignalForgePlayer" where "userId" = $1"#;
    let row = app.db.one("signalForgePlayer.saved", sql, &[&me]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?)
}

/// What JavaScript takes for true.
fn truthy(value: &Any) -> bool {
    !value.is_null() && value.as_bool() != Some(false) && value.as_f64() != Some(0.0) && value.as_str() != Some("")
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Loaded {
    has_saved_run: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    run_state: Option<Any>,
}

async fn load(ctx: Ctx, (): ()) -> Result<Json<Loaded>, Fail> {
    let run_state = saved(&ctx, &ctx.me()?.id).await?.flatten().filter(truthy);
    Ok(Json(Loaded { has_saved_run: run_state.is_some(), run_state }))
}

#[derive(Serialize)]
struct Done {
    success: bool,
}

async fn abandon(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let me = &ctx.me()?.id;
    if let Some(state) = saved(&ctx, me).await? {
        // A save of the second version keeps what was unlocked; anything older is cleared outright.
        let keep = state
            .filter(|state| state.get("v").and_then(Any::as_f64) == Some(2.0))
            .and_then(|state| state.get("meta").filter(|meta| truthy(meta)).cloned())
            .map(|meta| {
                Any::Object(vec![
                    ("v".to_owned(), Any::Number(2.0)),
                    ("run".to_owned(), Any::Null),
                    ("meta".to_owned(), meta),
                ])
            });
        let sql = r#"update "SignalForgePlayer" set "savedRunState" = $2, "updatedAt" = $3::timestamp at time zone 'UTC'
            where "userId" = $1 returning id"#;
        let row = ctx.db.one("signalForgePlayer.abandon", sql, &[me, &keep, &At::now()]).await?;
        row.ok_or_else(|| Fail::broke("the save is gone"))?;
    }
    Ok(Json(Done { success: true }))
}

/// The body, which is read only after the member is known.
struct Sent(Any);

impl Input for Sent {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Sent(given.body.clone()))
    }
}

/// `signalForgeSaveBody`: the run state as it is stored, with what the schema does not name left out.
fn run_state(body: &Any) -> Option<Any> {
    let state = object(object(body).ok()?.get("runState")?).ok()?;
    if state.get("v")?.as_f64() != Some(2.0) {
        return None;
    }
    let run = state.get("run")?;
    if !run.is_null() && run.as_object().is_none() {
        return None;
    }
    let meta = object(state.get("meta")?).ok()?;
    let ascension = meta.must("ascensionUnlocked", integer(0..=20)).ok()?;
    let wins = meta.must("wins", integer(0..=js::MAX_SAFE_INTEGER)).ok()?;
    let runs = meta.must("runs", integer(0..=js::MAX_SAFE_INTEGER)).ok()?;
    let tutorial = meta.must("tutorialDone", boolean).ok()?;
    let number = |name: &str, value: i64| (name.to_owned(), Any::Number(value as f64));
    let meta = Any::Object(vec![
        number("ascensionUnlocked", ascension),
        number("wins", wins),
        number("runs", runs),
        ("tutorialDone".to_owned(), Any::Bool(tutorial)),
    ]);
    Some(Any::Object(vec![
        ("v".to_owned(), Any::Number(2.0)),
        ("run".to_owned(), run.clone()),
        ("meta".to_owned(), meta),
    ]))
}

async fn save(ctx: Ctx, Sent(body): Sent) -> Result<Reply, Fail> {
    // `parseInt(contentLength, 10)`.
    if ctx.header("content-length").and_then(|length| js::parse_int(&length)).is_some_and(|size| size > MOST_SAVE) {
        return Ok(Reply::error(413, "Request body too large. Maximum size is 500 KB."));
    }
    let done = async {
        let Some(known) = session::of(&ctx, &ctx.cookie(), false).await? else {
            return Ok(Reply::error(401, "Unauthorized"));
        };
        let user = known.user;
        // `refuseIfBanned`.
        if !user.is_admin && user.banned_until.is_some_and(|until| until > At::now()) {
            return Ok(Reply::code(403, "ACCOUNT_SUSPENDED", "Your account is suspended"));
        }
        let Some(state) = run_state(&body) else { return Ok(Reply::error(400, "Invalid run state")) };
        let given = |text: &Option<String>| text.clone().filter(|text| !text.is_empty());
        let username = given(&user.name).or_else(|| given(&user.email)).unwrap_or_else(|| "Anonymous".to_owned());
        let sql = r#"insert into "SignalForgePlayer" (username, "userId", "savedRunState", "highScore",
                "floorReached", "updatedAt") values ($1, $2, $3, 0, 1, $4::timestamp at time zone 'UTC')
            on conflict ("userId") do update set "savedRunState" = $3, username = $1,
                "updatedAt" = $4::timestamp at time zone 'UTC'"#;
        ctx.db.all("signalForgePlayer.save", sql, &[&username, &user.id, &state, &At::now()]).await?;
        Reply::json(&Done { success: true })
    };
    match done.await {
        Ok(reply) => Ok(reply),
        Err(error @ Fail::Broke(_)) => {
            eprintln!("[api] signal forge save: {error:?}");
            Ok(Reply::error(500, "Internal Server Error"))
        }
        Err(error) => Err(error),
    }
}
