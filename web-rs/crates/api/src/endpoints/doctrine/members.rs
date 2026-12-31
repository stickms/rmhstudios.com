//! Recruitment codes and the Sahur window.

use http::Method;
use serde::Serialize;

use super::{OPERATOR, body, caught, slice, tier, xp, zone};
use crate::endpoint::{Ctx, Endpoint, Query, Who, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{At, DAY, Json as Any};
use crate::limit::Limit;
use crate::reply::Reply;

const RECRUIT: Limit = Limit::new("doctrine-recruit", 5.0, 300_000);
const REDEEM: Limit = Limit::new("doctrine-redeem", 5.0, 300_000);
const SAHUR: Limit = Limit::new("doctrine-sahur", 60.0, 60_000);
const MOST_BODY: usize = 4_000_000;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/doctrine/recruitment/create", create)
            .limit(RECRUIT)
            .most_body(MOST_BODY)
            .own_body(),
        endpoint(Method::POST, "/api/doctrine/recruitment/redeem", redeem)
            .limit(REDEEM)
            .most_body(MOST_BODY)
            .own_body(),
        // Node's wrapper does not ask who it is, the handler does.
        endpoint(Method::GET, "/api/doctrine/sahur/status", sahur).for_whom(Who::Unasked).limit(SAHUR),
    ]
}

/// `nanoid(12)`: its alphabet has 64 letters, so six random bits are one of them.
fn code() -> String {
    const ALPHABET: &[u8; 64] = b"useandom-26T198340PX75pxJACKVERYMINDBUSHWOLF_GQZbfghjklqvwyzrict";
    let mut bytes = [0u8; 12];
    getrandom::fill(&mut bytes).unwrap_or_else(|error| panic!("no randomness: {error}"));
    bytes.iter().map(|byte| char::from(ALPHABET[usize::from(byte & 63)])).collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Created {
    success: bool,
    code: String,
    expires_at: At,
    max_uses: i32,
}

async fn create(ctx: Ctx, given: Any) -> Result<Reply, Fail> {
    let user = ctx.me()?.id.clone();
    let done = async {
        if tier(&ctx, &user).await? < OPERATOR {
            return Ok(Reply::error(403, "Operator tier required for recruitment"));
        }
        let given = body(&given)?;
        let message = given.get("personalMessage").and_then(Any::as_str).filter(|text| !text.is_empty());
        let Some(message) = message else { return Ok(Reply::error(400, "Personal message is required")) };
        let skills = match given.get("targetSkills") {
            Some(Any::Array(skills)) => Any::Array(skills.iter().take(10).cloned().collect()),
            _ => Any::Array(Vec::new()),
        };
        // The column takes whole numbers. Any other is Postgres's error, a 500.
        let max = match given.get("maxUses") {
            Some(Any::Number(max)) => {
                let max = max.min(20.0);
                if max.fract() != 0.0 || max < f64::from(i32::MIN) {
                    return Err(Fail::broke("maxUses is no whole number"));
                }
                max as i32
            }
            _ => 5,
        };
        let now = At::now();
        let expires = now.plus(30 * DAY);
        let sql = r#"insert into doctrine_recruitment_code
            (id, code, "recruiterId", "personalMessage", "targetSkills", "maxUses", "expiresAt", "createdAt")
            values ($1, $2, $3, $4, array(select jsonb_array_elements_text($5)), $6, $7, $8) returning id"#;
        let (id, code, message) = (cuid(), code(), slice(message, 500));
        ctx.db
            .all("doctrineRecruitmentCode.create", sql, &[&id, &code, &user, &message, &skills, &max, &expires, &now])
            .await?;
        Reply::json(&Created { success: true, code, expires_at: expires, max_uses: max })
    };
    caught("POST /api/doctrine/recruitment/create", done.await)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Redeemed<'a> {
    success: bool,
    recruited_by: &'a str,
    message: &'a str,
}

const EXHAUSTED: &str = "Recruitment code has reached maximum uses";
const TAKEN: &str = "Already recruited by another operator";

async fn redeem(ctx: Ctx, given: Any) -> Result<Reply, Fail> {
    let user = ctx.me()?.id.clone();
    let done = async {
        let given = body(&given)?;
        let code = given.get("code").and_then(Any::as_str).filter(|code| !code.is_empty());
        let Some(code) = code else { return Ok(Reply::error(400, "Recruitment code is required")) };
        let sql = r#"select id, "recruiterId", "personalMessage", uses, "maxUses", "expiresAt"
            from doctrine_recruitment_code where code = $1"#;
        let Some(row) = ctx.db.one("doctrineRecruitmentCode.byCode", sql, &[&code]).await? else {
            return Ok(Reply::error(404, "Invalid recruitment code"));
        };
        let (id, recruiter, message): (String, String, String) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
        let (uses, max, expires): (i32, i32, At) = (row.try_get(3)?, row.try_get(4)?, row.try_get(5)?);
        if At::now() > expires {
            return Ok(Reply::error(410, "Recruitment code has expired"));
        }
        if uses >= max {
            return Ok(Reply::error(410, EXHAUSTED));
        }
        if recruiter == user {
            return Ok(Reply::error(400, "Cannot redeem your own recruitment code"));
        }
        let sql = r#"select "doctrineRecruitedById" from "user" where id = $1"#;
        let mine = ctx.db.one("user.recruitedBy", sql, &[&user]).await?;
        let by: Option<String> = mine.map(|row| row.try_get(0)).transpose()?.flatten();
        if by.is_some_and(|by| !by.is_empty()) {
            return Ok(Reply::error(409, TAKEN));
        }
        // The guards above are only the quick answers: what is once is so by these two `where`s, in one transaction.
        let tx = ctx.db.begin().await?;
        let claim = r#"update "user" set "doctrineRecruitedById" = $2, "updatedAt" = $3
            where id = $1 and "doctrineRecruitedById" is null returning id"#;
        let now = At::now();
        if tx.all("user.recruit", claim, &[&user, &recruiter, &now]).await?.is_empty() {
            return Ok(Reply::error(409, TAKEN));
        }
        let spend = r#"update doctrine_recruitment_code
            set uses = uses + 1, "convertedIds" = "convertedIds" || array[$3]::text[]
            where id = $1 and uses < $2 returning id"#;
        if tx.all("doctrineRecruitmentCode.use", spend, &[&id, &max, &user]).await?.is_empty() {
            // Dropping the transaction takes the claim back.
            return Ok(Reply::error(410, EXHAUSTED));
        }
        tx.commit().await?;
        xp::award(&ctx, &recruiter, "RECRUIT_SIGNUP", vec![("recruitedUserId", Any::String(user.clone()))]).await?;
        Reply::json(&Redeemed { success: true, recruited_by: &recruiter, message: &message })
    };
    caught("POST /api/doctrine/recruitment/redeem", done.await)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    active: bool,
    minutes_remaining: i64,
    next_sahur_at: Option<At>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    active: bool,
    theme: &'static str,
    xp_multiplier: i32,
    greeting: &'static str,
    minutes_remaining: i64,
}

#[derive(Serialize)]
struct Sahur {
    status: Status,
    config: Option<Config>,
}

async fn sahur(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let done = async {
        let mut timezone = "America/New_York".to_owned();
        if let Some(known) = crate::session::of(&ctx.app, &ctx.cookie(), true).await? {
            let sql = r#"select "doctrineTimezone" from "user" where id = $1"#;
            if let Some(row) = ctx.db.one("user.doctrineTimezone", sql, &[&known.user.id]).await? {
                timezone = row.try_get(0)?;
            }
        }
        if let Some(asked) = query.first("timezone").filter(|asked| !asked.is_empty()) {
            asked.clone_into(&mut timezone);
        }
        // A name the database does not surely know as `Intl` does, or one that is none at all: Node says.
        let Some(zone) = zone::known(&ctx, &timezone).await? else { return Err(Fail::Node) };
        let now = At::now();
        let local = zone::local(&ctx, zone, now).await?;
        let (hour, minute) = (zone::hour(local), local.0.rem_euclid(3_600_000) / 60_000);
        let sahur = if hour == zone::SAHUR_HOUR {
            let minutes = 60 - minute;
            Sahur {
                status: Status { active: true, minutes_remaining: minutes, next_sahur_at: None },
                config: Some(Config {
                    active: true,
                    theme: "sahur",
                    xp_multiplier: 3,
                    greeting: "TUNG TUNG TUNG SAHUUUUUR",
                    minutes_remaining: minutes,
                }),
            }
        } else {
            // As `getNextSahurTime` counts it, on a server whose own clock is UTC.
            let day = if hour >= zone::SAHUR_HOUR { DAY } else { 0 };
            let target = now.0 + day + (zone::SAHUR_HOUR - hour) * 3_600_000;
            let next = At(target - target.rem_euclid(3_600_000));
            let minutes = (next.0 - now.0).div_euclid(60_000);
            Sahur {
                status: Status { active: false, minutes_remaining: minutes, next_sahur_at: Some(next) },
                config: None,
            }
        };
        Reply::json(&sahur)
    };
    caught("GET /api/doctrine/sahur/status", done.await)
}
