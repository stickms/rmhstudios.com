//! Temple of Joy: the save, and the efficiency read from it (`lib/temple-of-joy/api/*.server.ts`). Ranking the figure
//! stays Node's: it goes through the shared score pipeline.

use http::{Method, header};
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At, Json};
use crate::limit::{Limit, READ};
use crate::reply::{Json as Answered, Reply};

/// A save is at most 500,000 UTF-16 units written anew, which is more bytes than the usual limit of a body. Node sets
/// none here.
const MOST_BODY: usize = 4_000_000;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/temple-of-joy/save", load),
        endpoint(Method::POST, "/api/temple-of-joy/save", save)
            .own_body()
            .limit(Limit::new("toj-save", 20.0, 60_000))
            .most_body(MOST_BODY),
        endpoint(Method::DELETE, "/api/temple-of-joy/save", wipe).limit(Limit::new("toj-wipe", 5.0, 60_000)),
        endpoint(Method::GET, "/api/temple-of-joy/efficiency", efficiency).limit(READ),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Loaded {
    save_data: Json,
}

async fn stored(ctx: &Ctx) -> Result<Json, Fail> {
    let sql = r#"select "saveData" from temple_of_joy_save where "userId" = $1"#;
    let row = ctx.db.one("templeOfJoySave.mine", sql, &[&ctx.me()?.id]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?.unwrap_or(Json::Null))
}

async fn load(ctx: Ctx, (): ()) -> Result<Answered<Loaded>, Fail> {
    Ok(Answered(Loaded { save_data: stored(&ctx).await? }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    success: bool,
    updated_at: At,
}

async fn save(ctx: Ctx, body: Json) -> Result<Reply, Fail> {
    // What is no JSON reads as `null`.
    if body.is_null() {
        return Ok(Reply::error(400, "Invalid JSON body"));
    }
    let Some(data) = body.get("saveData").filter(|data| data.as_object().is_some() || data.as_array().is_some()) else {
        return Ok(Reply::error(400, "Missing or invalid saveData"));
    };
    let written = js::stringify(data).map_err(Fail::broke)?;
    if js::len(std::str::from_utf8(&written).map_err(Fail::broke)?) > 500_000 {
        return Ok(Reply::error(413, "Payload too large"));
    }
    let sql = r#"insert into temple_of_joy_save (id, "userId", "saveData", "updatedAt") values ($1, $2, $3, $4)
        on conflict ("userId") do update set "saveData" = $3, "updatedAt" = $4 returning "updatedAt""#;
    let (id, now) = (cuid(), At::now());
    let row = ctx.db.one("templeOfJoySave.put", sql, &[&id, &ctx.me()?.id, data, &now]).await?;
    let row = row.ok_or_else(|| Fail::broke("nothing was written"))?;
    Reply::json(&Saved { success: true, updated_at: row.try_get(0)? })
}

#[derive(Serialize)]
struct Done {
    success: bool,
}

async fn wipe(ctx: Ctx, (): ()) -> Result<Answered<Done>, Fail> {
    let sql = r#"delete from temple_of_joy_save where "userId" = $1"#;
    ctx.db.all("templeOfJoySave.wipe", sql, &[&ctx.me()?.id]).await?;
    Ok(Answered(Done { success: true }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Efficiency {
    score: f64,
    hours: f64,
    duration_ms: f64,
}

/// `efficiencyFromSave`: gladness per real hour, as `floor(log10 * 100)`.
fn from_save(save: &Json) -> Option<Efficiency> {
    let joy = save.get("lifetimeJoy")?.as_f64().filter(|joy| joy.is_finite() && *joy > 0.0)?;
    let playtime = save.get("playtime")?.as_f64().filter(|playtime| playtime.is_finite())?;
    let hours = playtime / 3600.0;
    if hours < 1.0 {
        return None;
    }
    let per_hour = Some(joy / hours).filter(|per_hour| per_hour.is_finite() && *per_hour >= 1.0)?;
    Some(Efficiency {
        score: (per_hour.log10() * 100.0).floor(),
        hours: hours.floor(),
        duration_ms: (playtime * 1000.0 + 0.5).floor(),
    })
}

#[derive(Serialize)]
struct Ranking {
    efficiency: Option<Efficiency>,
}

async fn efficiency(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let efficiency = from_save(&stored(&ctx).await?);
    Ok(Reply::json(&Ranking { efficiency })?.header(header::CACHE_CONTROL, "private, no-store"))
}
