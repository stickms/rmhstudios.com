//! The command line's tokens (`lib/rmhcode`). Only a token's SHA-256 is stored; it is shown once, as it is made.

use std::fmt::Write;

use http::{Method, StatusCode};
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::handles::{expected, saying, string_of};
use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{At, DAY, Json};
use crate::limit::Limit;
use crate::reply::{Json as Said, Reply};

const GENERATE: Limit = Limit::new("rmhcode-token-gen", 10.0, 3_600_000)
    .saying("Too many token generation requests. Please try again later.");
const INITIATE: Limit =
    Limit::new("rmhcode-oauth", 10.0, 3_600_000).saying("Too many requests. Please try again later.");
const VALIDATE: Limit = Limit::new("rmhcode-validate", 100.0, 60_000);
const LASTS: i64 = 30 * DAY;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/rmhcode/auth/list", list),
        endpoint(Method::POST, "/api/rmhcode/auth/generate", generate).limit(GENERATE).empty_body(),
        endpoint(Method::POST, "/api/rmhcode/auth/initiate", initiate).limit(INITIATE).empty_body(),
        endpoint(Method::POST, "/api/rmhcode/auth/revoke", revoke).empty_body().banned_too(),
        endpoint(Method::POST, "/api/rmhcode/auth/validate", validate)
            .for_whom(Who::Unasked)
            .limit(VALIDATE)
            .most_body(4096),
    ]
}

/// `hashRmhCodeToken`.
fn hash(token: &str) -> String {
    Sha256::digest(token.as_bytes()).iter().fold(String::with_capacity(64), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Token {
    id: String,
    name: Option<String>,
    last_used_at: Option<At>,
    created_at: At,
    expires_at: At,
}

#[derive(Serialize)]
struct Tokens {
    tokens: Vec<Token>,
}

async fn list(ctx: Ctx, (): ()) -> Result<Said<Tokens>, Fail> {
    let sql = r#"select id, name, "lastUsedAt", "createdAt", "expiresAt" from rmhcode_token
        where "userId" = $1 and "revokedAt" is null order by "createdAt" desc"#;
    let rows = ctx.db.all("rmhcode.list", sql, &[&ctx.me()?.id]).await?;
    let tokens = rows.iter().map(|row| {
        Ok::<_, Fail>(Token {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
            last_used_at: row.try_get(2)?,
            created_at: row.try_get(3)?,
            expires_at: row.try_get(4)?,
        })
    });
    Ok(Said(Tokens { tokens: tokens.collect::<Result<_, _>>()? }))
}

/// Writes a new token's hash and hands back the token, its row's id and when it ends.
async fn mint(ctx: &Ctx, member: &str, name: Option<&str>) -> Result<(String, String, At), Fail> {
    let (token, id) = (crate::id::hex::<32>(), crate::id::cuid());
    let expires = At::now().plus(LASTS);
    let sql = r#"insert into rmhcode_token (id, "userId", token, name, "expiresAt") values ($1, $2, $3, $4, $5)"#;
    let args: [&dyn Arg; 5] = [&id, &member.to_owned(), &hash(&token), &name.map(str::to_owned), &expires];
    ctx.db.all("rmhcode.create", sql, &args).await?;
    Ok((token, id, expires))
}

fn fields(body: &Json) -> Result<&[(String, Json)], Invalid> {
    body.as_object().ok_or_else(|| saying(expected("object", Some(body))))
}

fn field<'a>(fields: &'a [(String, Json)], name: &str) -> Option<&'a Json> {
    fields.iter().find(|(known, _)| known == name).map(|(_, value)| value)
}

struct Named(Option<String>);

impl Input for Named {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let name = match field(fields(given.body)?, "name") {
            None => None,
            value => Some(string_of(value, false, 0, 100).map_err(saying)?),
        };
        Ok(Named(name.filter(|name| !name.is_empty()).map(str::to_owned)))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Made {
    id: String,
    token: String,
    name: Option<String>,
    expires_at: At,
}

async fn generate(ctx: Ctx, Named(name): Named) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    let (token, id, expires_at) = mint(&ctx, &member, name.as_deref()).await?;
    Ok(Reply::json(&Made { id, token, name, expires_at })?.status(StatusCode::CREATED))
}

/// `parseCliCallback`: plain http to this machine, with a port, and no name, password or fragment.
fn is_callback(callback: &str) -> bool {
    !callback.is_empty()
        && url::Url::parse(callback).is_ok_and(|url| {
            url.scheme() == "http"
                && matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
                && url.port().is_some()
                && url.username().is_empty()
                && url.password().is_none_or(str::is_empty)
                && url.fragment().is_none_or(str::is_empty)
        })
}

struct Cli;

impl Input for Cli {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = fields(given.body)?;
        string_of(field(fields, "sessionId"), false, 1, 100).map_err(saying)?;
        let callback = string_of(field(fields, "callback"), false, 0, 2048).map_err(saying)?;
        if !is_callback(callback) {
            return Err(saying("Invalid callback URL".to_owned()));
        }
        Ok(Cli)
    }
}

#[derive(Serialize)]
struct Who_ {
    id: String,
    name: Option<String>,
    username: Option<String>,
}

#[derive(Serialize)]
struct Authorized {
    token: String,
    user: Who_,
}

async fn initiate(ctx: Ctx, Cli: Cli) -> Result<Said<Authorized>, Fail> {
    let user = ctx.me()?;
    let user = Who_ { id: user.id.clone(), name: user.name.clone(), username: user.username.clone() };
    // `toLocaleDateString()` of a server in English and UTC.
    let (year, month, day) = At::now().date();
    let name = format!("CLI Login ({month}/{day}/{year})");
    let (token, ..) = mint(&ctx, &user.id, Some(&name)).await?;
    Ok(Said(Authorized { token, user }))
}

struct Revoke(String);

impl Input for Revoke {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let id = string_of(field(fields(given.body)?, "tokenId"), false, 1, usize::MAX).map_err(saying)?;
        Ok(Revoke(id.to_owned()))
    }
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

async fn revoke(ctx: Ctx, Revoke(id): Revoke) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    let sql = r#"select "userId" from rmhcode_token where id = $1"#;
    let Some(row) = ctx.db.one("rmhcode.byId", sql, &[&id]).await? else {
        return Ok(Reply::error(404, "Token not found"));
    };
    if row.try_get::<_, String>(0)? != member {
        return Ok(Reply::error(403, "Unauthorized"));
    }
    let sql = r#"update rmhcode_token set "revokedAt" = $2 where id = $1 returning id"#;
    let args: [&dyn Arg; 2] = [&id, &At::now()];
    if ctx.db.all("rmhcode.revoke", sql, &args).await?.is_empty() {
        return Err(Fail::broke("the token went"));
    }
    Reply::json(&Success { success: true })
}

struct Presented(String);

impl Input for Presented {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let token = given.body.get("token").and_then(Json::as_str).filter(|token| crate::js::points(token) == 64);
        let refused = || Invalid::Saying(Box::new(Reply::error(400, "Invalid token format")));
        token.map(|token| Presented(token.to_owned())).ok_or_else(refused)
    }
}

#[derive(Serialize)]
struct Owner {
    id: String,
    name: Option<String>,
    username: Option<String>,
    email: Option<String>,
    image: Option<String>,
}

#[derive(Serialize)]
struct Valid {
    valid: bool,
    user: Owner,
}

async fn validate(ctx: Ctx, Presented(token): Presented) -> Result<Reply, Fail> {
    let sql = r#"select t.id, t."revokedAt", t."expiresAt", u.id, u.name, u.username, u.email, u.image
        from rmhcode_token t join "user" u on u.id = t."userId" where t.token = $1"#;
    let Some(row) = ctx.db.one("rmhcode.validate", sql, &[&hash(&token)]).await? else {
        return Ok(Reply::error(401, "Invalid token"));
    };
    if row.try_get::<_, Option<At>>(1)?.is_some() {
        return Ok(Reply::error(401, "Token has been revoked"));
    }
    if row.try_get::<_, At>(2)? < At::now() {
        return Ok(Reply::error(401, "Token has expired"));
    }
    let id: String = row.try_get(0)?;
    let sql = r#"update rmhcode_token set "lastUsedAt" = $2 where id = $1 returning id"#;
    let args: [&dyn Arg; 2] = [&id, &At::now()];
    if ctx.db.all("rmhcode.used", sql, &args).await?.is_empty() {
        return Err(Fail::broke("the token went"));
    }
    let user = Owner {
        id: row.try_get(3)?,
        name: row.try_get(4)?,
        username: row.try_get(5)?,
        email: row.try_get(6)?,
        image: row.try_get(7)?,
    };
    Reply::json(&Valid { valid: true, user })
}
