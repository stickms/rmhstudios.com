//! What a game keeps for a member that is no score: Temple of Joy's save and what it shows of it, Neon Driftway's
//! livery (`lib/temple-of-joy/api`, `lib/neon-driftway/api`). Ranking a figure is Node's, and so is writing the save:
//! it answers a body of `null` and one that is no JSON differently, which an endpoint here cannot tell apart.

use http::{Method, header};
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::js::{At, Json as Any};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::{Json, Reply};
use crate::valid::object;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/temple-of-joy/save", save),
        endpoint(Method::DELETE, "/api/temple-of-joy/save", wipe).limit(Limit::new("toj-wipe", 5.0, 60_000)),
        endpoint(Method::GET, "/api/temple-of-joy/efficiency", efficiency).limit(READ),
        endpoint(Method::GET, "/api/neon-driftway/livery", livery).limit(READ),
        endpoint(Method::PUT, "/api/neon-driftway/livery", set_livery).limit(WRITE),
    ]
}

fn own(value: &impl Serialize) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Save {
    save_data: Any,
}

async fn stored(ctx: &Ctx) -> Result<Any, Fail> {
    let sql = r#"select "saveData" from temple_of_joy_save where "userId" = $1"#;
    let row = ctx.db.one("templeOfJoySave.own", sql, &[&ctx.me()?.id]).await?;
    Ok(row.map_or(Ok(Any::Null), |row| row.try_get(0))?)
}

async fn save(ctx: Ctx, (): ()) -> Result<Json<Save>, Fail> {
    Ok(Json(Save { save_data: stored(&ctx).await? }))
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

async fn wipe(ctx: Ctx, (): ()) -> Result<Json<Success>, Fail> {
    // There may be no row, and none is what was asked for.
    ctx.db
        .all("templeOfJoySave.delete", r#"delete from temple_of_joy_save where "userId" = $1"#, &[&ctx.me()?.id])
        .await?;
    Ok(Json(Success { success: true }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Efficiency {
    score: f64,
    hours: f64,
    duration_ms: f64,
}

/// `efficiencyFromSave`.
fn efficiency_of(save: &Any) -> Option<Efficiency> {
    let number = |name: &str| save.get(name).and_then(Any::as_f64).filter(|n| n.is_finite());
    let (joy, playtime) = (number("lifetimeJoy")?, number("playtime")?);
    let hours = playtime / 3600.0;
    if joy <= 0.0 || hours < 1.0 {
        return None;
    }
    let per_hour = joy / hours;
    if !per_hour.is_finite() || per_hour < 1.0 {
        return None;
    }
    Some(Efficiency {
        score: (per_hour.log10() * 100.0).floor(),
        hours: hours.floor(),
        duration_ms: (playtime * 1000.0 + 0.5).floor(),
    })
}

#[derive(Serialize)]
struct Mine {
    efficiency: Option<Efficiency>,
}

async fn efficiency(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    own(&Mine { efficiency: efficiency_of(&stored(&ctx).await?) })
}

#[derive(Serialize)]
struct Livery {
    code: Option<String>,
}

async fn livery(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select code::text from ndw_livery where "userId" = $1"#;
    let row = ctx.db.one("ndwLivery.own", sql, &[&ctx.me()?.id]).await?;
    own(&Livery { code: row.map(|row| row.try_get(0)).transpose()? })
}

struct Code(String);

impl Input for Code {
    const BODY: bool = true;
    /// `^ND1-[0-9a-f]{6}-[0-9a-f]{6}-[0-9a-f]{6}-[0-4]$`.
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let code = object(given.body)?.get("code").and_then(Any::as_str).ok_or(Invalid::Body)?;
        let parts: Vec<&str> = code.split('-').collect();
        let colour = |part: &&str| part.len() == 6 && part.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        match parts.as_slice() {
            ["ND1", a, b, c, "0" | "1" | "2" | "3" | "4"] if [a, b, c].iter().all(|part| colour(part)) => {
                Ok(Code(code.to_owned()))
            }
            _ => Err(Invalid::Body),
        }
    }
}

async fn set_livery(ctx: Ctx, Code(code): Code) -> Result<Json<Livery>, Fail> {
    let sql = r#"insert into ndw_livery ("userId", code, "updatedAt") values ($1, $2, $3)
        on conflict ("userId") do update set code = $2, "updatedAt" = $3"#;
    ctx.db.all("ndwLivery.put", sql, &[&ctx.me()?.id, &code, &At::now()]).await?;
    Ok(Json(Livery { code: Some(code) }))
}
