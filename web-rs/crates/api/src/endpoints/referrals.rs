//! Invitations (`lib/referrals.server.ts`). The reward is paid when an achievement is unlocked, which is not here.

use http::Method;
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At};
use crate::limit::Limit;
use crate::reply::{Json, Reply};
use crate::valid::{No, object};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/referrals/me", mine),
        endpoint(Method::POST, "/api/referrals/claim", claim).limit(Limit::new("referral-claim", 5.0, 60_000)),
    ]
}

const REWARD: i32 = 50;
/// How long after signing up an invitation can still be claimed.
const CLAIM_WINDOW: i64 = 7 * js::DAY;
/// Nothing that is taken for something else.
const LETTERS: &[u8] = b"23456789abcdefghjkmnpqrstuvwxyz";

/// Eight letters, each as likely as the next.
fn code() -> Result<String, Fail> {
    let mut code = String::new();
    while code.len() < 8 {
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes).map_err(Fail::broke)?;
        let fair = bytes.iter().map(|byte| usize::from(byte & 31)).filter_map(|at| LETTERS.get(at));
        for letter in fair.take(8 - code.len()) {
            code.push(char::from(*letter));
        }
    }
    Ok(code)
}

/// The member's code, made the first time it is asked for.
async fn own_code(ctx: &Ctx, me: &str) -> Result<String, Fail> {
    let sql = r#"select "referralCode" from "user" where id = $1"#;
    let row = ctx.db.one("user.referralCode", sql, &[&me]).await?;
    let stored: Option<String> = row.map_or(Ok(None), |row| row.try_get(0))?;
    if let Some(code) = stored.filter(|code| !code.is_empty()) {
        return Ok(code);
    }
    for _ in 0..3 {
        let code = code()?;
        let sql = r#"update "user" set "referralCode" = $2, "updatedAt" = $3 where id = $1 returning id"#;
        // Somebody has that one already: another.
        if let Ok(Some(_)) = ctx.db.one("user.setReferralCode", sql, &[&me, &code, &At::now()]).await {
            return Ok(code);
        }
    }
    Err(Fail::broke("Could not allocate a referral code"))
}

#[derive(Serialize)]
struct Mine {
    code: String,
    url: String,
    reward: i32,
    invited: i64,
    rewarded: i64,
}

async fn mine(ctx: Ctx, (): ()) -> Result<Json<Mine>, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select count(*), count("rewardedAt") from referral where "referrerId" = $1"#;
    let code = own_code(&ctx, me).await?;
    let row = ctx.db.one("referral.counts", sql, &[me]).await?;
    let (invited, rewarded) = match row {
        Some(row) => (row.try_get(0)?, row.try_get(1)?),
        None => (0, 0),
    };
    // `new URL(request.url).origin`, which behind the proxy is http (`lib/api/cross-site.ts`).
    let host = ctx.header("host").unwrap_or_default().to_ascii_lowercase();
    let host = host.strip_suffix(":80").unwrap_or(&host);
    Ok(Json(Mine { url: format!("http://{host}/ref/{code}"), code, reward: REWARD, invited, rewarded }))
}

struct Code(String);

impl Input for Code {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let read = || -> Result<Code, No> {
            let code = object(given.body)?.must("code", |code| code.as_str().ok_or(No))?;
            let fits = (4..=32).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_alphanumeric());
            if fits { Ok(Code(code.to_ascii_lowercase())) } else { Err(No) }
        };
        read().map_err(|_| Invalid::Saying(Box::new(Reply::error(400, "Invalid code"))))
    }
}

#[derive(Serialize)]
struct Claimed {
    result: &'static str,
    claimed: bool,
}

async fn attribute(ctx: &Ctx, me: &str, code: &str) -> Result<&'static str, Fail> {
    let sql = r#"select id from "user" where "referralCode" = $1"#;
    let Some(row) = ctx.db.one("user.byReferralCode", sql, &[&code]).await? else { return Ok("invalid-code") };
    let referrer: String = row.try_get(0)?;
    if referrer == me {
        return Ok("own-code");
    }
    let sql = r#"select "createdAt" from "user" where id = $1"#;
    let Some(row) = ctx.db.one("user.createdAt", sql, &[&me]).await? else { return Ok("invalid-code") };
    let joined: At = row.try_get(0)?;
    if At::now().0 - joined.0 > CLAIM_WINDOW {
        return Ok("too-old");
    }
    let sql = r#"insert into referral (id, "referrerId", "refereeId", code, "createdAt") values ($1, $2, $3, $4, $5)"#;
    let (id, now) = (cuid(), At::now());
    // An account is attributed once. Node takes any failure for that.
    Ok(match ctx.db.all("referral.create", sql, &[&id, &referrer, &me, &code, &now]).await {
        Ok(_) => "claimed",
        Err(_) => "already-claimed",
    })
}

async fn claim(ctx: Ctx, Code(code): Code) -> Result<Json<Claimed>, Fail> {
    let result = attribute(&ctx, &ctx.me()?.id, &code).await?;
    Ok(Json(Claimed { result, claimed: result == "claimed" }))
}
