//! What is done with a token once it is out: userinfo, introspection and revocation (`userinfo.ts`, `introspect.ts`,
//! `revoke.ts`).

use http::header;

use super::client;
use super::dpop;
use super::jwt::{self, Read};
use super::token::{bound_to, end_family, find_refresh, live_session, session_bound};
use super::{
    bad, bad_reversed, challenged, ensure_apps, hashed, no_store, number, object, refuse, text, userinfo_audience,
};
use crate::App;
use crate::auth::wire::{self, Cx, Stop};
use crate::js::{At, Json};
use crate::reply::Reply;

/// `parseAccessTokenAuthorization`: the scheme (`Bearer`, `DPoP` or neither) and the token.
fn authorization(value: &str) -> Option<(&'static str, &str)> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let scheme = |c: char| c.is_ascii_alphanumeric() || "!#$%&'*+.^_`|~-".contains(c);
    let parts = value
        .split_once(crate::js::is_space)
        .filter(|(name, _)| name.starts_with(|c: char| c.is_ascii_alphabetic()) && name.chars().all(scheme));
    Some(match parts {
        Some((name, token)) if name.eq_ignore_ascii_case("bearer") => ("Bearer", token.trim()),
        Some((name, token)) if name.eq_ignore_ascii_case("dpop") => ("DPoP", token.trim()),
        _ => ("Unknown", value),
    })
}

/// A row of `oauth_access_token`.
struct Access {
    id: String,
    client_id: String,
    session_id: Option<String>,
    user_id: Option<String>,
    resources: Option<Vec<String>>,
    claims: Vec<String>,
    expires_at: At,
    created_at: At,
    revoked: Option<At>,
    confirmation: Option<Json>,
    scopes: Vec<String>,
}

async fn find_access(app: &App, token: &str) -> Result<Option<Access>, Stop> {
    let sql = r#"select id, "clientId", "sessionId", "userId", resources, "requestedUserInfoClaims", "expiresAt",
            "createdAt", revoked, confirmation::text, scopes from oauth_access_token where token = $1 limit 1"#;
    let Some(row) = app.db.one("auth.oauth.access", sql, &[&hashed(token)]).await? else { return Ok(None) };
    Ok(Some(Access {
        id: row.try_get(0)?,
        client_id: row.try_get(1)?,
        session_id: row.try_get(2)?,
        user_id: row.try_get(3)?,
        resources: row.try_get(4)?,
        claims: row.try_get::<_, Option<Vec<String>>>(5)?.unwrap_or_default(),
        expires_at: row.try_get(6)?,
        created_at: row.try_get(7)?,
        revoked: row.try_get(8)?,
        confirmation: row.try_get::<_, Option<String>>(9)?.and_then(|text| Json::parse(text.as_bytes())),
        scopes: row.try_get(10)?,
    }))
}

/// Every audience but the provider's own must be a row of `oauth_resource` (`isAudienceClaimAllowed`).
async fn audience_allowed(app: &App, audience: Option<&Json>) -> Result<bool, Stop> {
    let values: Vec<&Json> = match audience {
        None => return Ok(true),
        Some(Json::Array(all)) => all.iter().collect(),
        Some(one) => vec![one],
    };
    if values.len() > 64 {
        return Ok(false);
    }
    let own = userinfo_audience(app);
    for value in values {
        match value.as_str() {
            Some(value) if value == own => {}
            Some(value) => {
                let sql = "select 1 from oauth_resource where identifier = $1";
                if app.db.one("auth.oauth.resource", sql, &[&value]).await?.is_none() {
                    return Ok(false);
                }
            }
            None => return Ok(false),
        }
    }
    Ok(true)
}

/// A token as introspection would tell of it: the claims of a live one.
enum Told {
    Active {
        claims: Vec<(String, Json)>,
        wanted: Vec<String>,
    },
    Inactive,
    /// Not a token of this kind.
    Unknown,
}

fn claim<'a>(claims: &'a [(String, Json)], name: &str) -> Option<&'a Json> {
    claims.iter().find(|(known, _)| known == name).map(|(_, value)| value)
}

fn put(claims: &mut Vec<(String, Json)>, name: &str, value: Json) {
    match claims.iter_mut().find(|(known, _)| known == name) {
        Some(field) => field.1 = value,
        None => claims.push((name.to_owned(), value)),
    }
}

fn token_type(confirmation: Option<&Json>) -> Json {
    text(if bound_to(confirmation).is_some() { "DPoP" } else { "Bearer" })
}

/// `isIntrospectionAuthorized`: the app that got it, or one linked to a resource of its audience.
async fn may_ask(app: &App, asking: Option<&str>, issued_to: &str, audience: &[String]) -> Result<bool, Stop> {
    let Some(asking) = asking else { return Ok(true) };
    if asking == issued_to {
        return Ok(true);
    }
    if audience.is_empty() {
        return Ok(false);
    }
    let sql = r#"select 1 from oauth_client_resource where "clientId" = $1 and "resourceId" = any($2) limit 1"#;
    let audience = audience.to_vec();
    Ok(app.db.one("auth.oauth.linked", sql, &[&asking, &audience]).await?.is_some())
}

/// `validateJwtAccessToken`.
async fn jwt_access(app: &App, token: &str, asking: Option<&str>) -> Result<Told, Stop> {
    let claims = match jwt::read(app, token).await? {
        Read::Good(Json::Object(claims)) => claims,
        Read::Over => return Ok(Told::Inactive),
        _ => return Ok(Told::Unknown),
    };
    let audience = claim(&claims, "aud");
    if !audience_allowed(app, audience).await? {
        return Ok(Told::Inactive);
    }
    let Some(party) = claim(&claims, "azp").and_then(Json::as_str).filter(|azp| !azp.is_empty()) else {
        return Ok(Told::Inactive);
    };
    let Some(client) = client::get(app, party).await?.filter(|client| !client.disabled) else {
        return Ok(Told::Inactive);
    };
    let own = userinfo_audience(app);
    let resources: Vec<String> = match audience {
        Some(Json::Array(all)) => all.iter().filter_map(Json::as_str).map(str::to_owned).collect(),
        Some(one) => one.as_str().map(str::to_owned).into_iter().collect(),
        None => Vec::new(),
    };
    let resources: Vec<String> = resources.into_iter().filter(|one| *one != own).collect();
    if !may_ask(app, asking, &client.client_id, &resources).await? {
        return Ok(Told::Inactive);
    }
    let session = claim(&claims, "sid").and_then(Json::as_str).filter(|sid| !sid.is_empty());
    if session.is_some() && live_session(app, session).await?.is_none() {
        return Ok(Told::Inactive);
    }
    let kind = token_type(claim(&claims, "cnf"));
    let party = text(client.client_id);
    let mut claims = claims;
    put(&mut claims, "client_id", party);
    put(&mut claims, "active", Json::Bool(true));
    put(&mut claims, "token_type", kind);
    Ok(Told::Active { claims, wanted: Vec::new() })
}

/// `validateOpaqueAccessToken`.
async fn opaque_access(app: &App, token: &str, asking: Option<&str>) -> Result<Told, Stop> {
    let Some(row) = find_access(app, token).await? else { return Ok(Told::Unknown) };
    if row.expires_at < At::now() || row.revoked.is_some() {
        return Ok(Told::Inactive);
    }
    let resources = row.resources.clone().unwrap_or_default();
    if client::get(app, &row.client_id).await?.is_none_or(|client| client.disabled)
        || !may_ask(app, asking, &row.client_id, &resources).await?
    {
        return Ok(Told::Inactive);
    }
    let session = row.session_id.as_deref().filter(|id| !id.is_empty());
    if session.is_some() && live_session(app, session).await?.is_none() {
        return Ok(Told::Inactive);
    }
    let user = match &row.user_id {
        Some(id) => {
            let sql = r#"select id from "user" where id = $1"#;
            app.db.one("auth.oauth.user", sql, &[id]).await?.map(|_| id.clone())
        }
        None => None,
    };
    let own = userinfo_audience(app);
    let listed = Json::Array(resources.iter().cloned().map(Json::String).collect());
    if !resources.is_empty() && !audience_allowed(app, Some(&listed)).await? {
        return Ok(Told::Inactive);
    }
    let mut audience = resources;
    if !audience.is_empty() && row.scopes.iter().any(|s| s == "openid") && !audience.contains(&own) {
        audience.push(own);
    }
    let audience = match audience.len() {
        0 => None,
        1 => Some(text(audience.remove(0))),
        _ => Some(Json::Array(audience.into_iter().map(Json::String).collect())),
    };
    let Json::Object(claims) = object([
        ("active", Some(Json::Bool(true))),
        ("iss", Some(text(app.auth.base()))),
        ("aud", audience),
        ("client_id", Some(text(row.client_id.clone()))),
        ("azp", Some(text(row.client_id.clone()))),
        ("sub", user.map(Json::String)),
        ("sid", session.map(text)),
        ("exp", Some(number(row.expires_at.0.div_euclid(1000)))),
        ("iat", Some(number(row.created_at.0.div_euclid(1000)))),
        ("scope", Some(text(row.scopes.join(" ")))),
        ("token_type", Some(token_type(row.confirmation.as_ref()))),
        ("cnf", row.confirmation.clone()),
    ]) else {
        return Ok(Told::Unknown);
    };
    Ok(Told::Active { claims, wanted: row.claims })
}

/// `resolveAccessTokenValidation`: a JWT first, then the table.
async fn access(app: &App, token: &str, asking: Option<&str>) -> Result<Told, Stop> {
    match jwt_access(app, token, asking).await? {
        Told::Unknown => opaque_access(app, token, asking).await,
        told => Ok(told),
    }
}

/// `validateRefreshToken`. `None`: there is no such token.
async fn refresh(app: &App, token: &str, asking: &str) -> Result<Told, Stop> {
    let Some(row) = find_refresh(app, token).await? else { return Ok(Told::Unknown) };
    if row.client_id != asking || row.expires_at < At::now() || row.revoked.is_some() {
        return Ok(Told::Inactive);
    }
    let session = live_session(app, row.session_id.as_deref()).await?;
    if session.is_none() && session_bound(&row, &row.scopes) {
        return Ok(Told::Inactive);
    }
    let sql = r#"select 1 from "user" where id = $1"#;
    let user = app.db.one("auth.oauth.user", sql, &[&row.user_id]).await?.map(|_| row.user_id.clone());
    let Json::Object(claims) = object([
        ("active", Some(Json::Bool(true))),
        ("client_id", Some(text(asking))),
        ("iss", Some(text(app.auth.base()))),
        ("sub", user.map(Json::String)),
        ("sid", session.map(Json::String)),
        ("exp", Some(number(row.expires_at.0.div_euclid(1000)))),
        ("iat", Some(number(row.created_at.0.div_euclid(1000)))),
        ("scope", Some(text(row.scopes.join(" ")))),
        ("token_type", Some(token_type(row.confirmation.as_ref()))),
        ("cnf", row.confirmation.clone()),
    ]) else {
        return Ok(Told::Unknown);
    };
    Ok(Told::Active { claims, wanted: Vec::new() })
}

/// The body of introspect and revoke: a form, so only what is missing can be wrong.
fn form(cx: &Cx) -> Result<(String, Option<&'static str>), Stop> {
    let wrong = |description: String| bad_reversed(400, "invalid_request", &description);
    let Some(body) = cx.request.body.as_ref().filter(|body| body.as_object().is_some()) else {
        let kind = wire::type_of(cx.request.body.as_ref());
        return Err(wrong(format!("Invalid input: expected object, received {kind}")));
    };
    let Some(token) = body.get("token").and_then(Json::as_str) else {
        return Err(wrong("token is required".to_owned()));
    };
    let hint = match body.get("token_type_hint").and_then(Json::as_str) {
        Some("access_token") => Some("access_token"),
        Some("refresh_token") => Some("refresh_token"),
        _ => None,
    };
    let token = authorization(token).map_or(token, |(_, token)| token);
    Ok((token.to_owned(), hint))
}

fn no_credentials() -> Stop {
    challenged(401, "missing required credentials", "invalid_client", "Basic realm=\"oauth\"")
}

pub async fn introspect(cx: &mut Cx) -> Result<Reply, Stop> {
    ensure_apps(&cx.app).await?;
    let (token, hint) = form(cx)?;
    no_store(cx);
    let credentials = client::credentials(cx)?;
    let secret = credentials.secret.filter(|secret| !secret.is_empty());
    let (Some(client_id), Some(secret)) = (credentials.client_id.filter(|id| !id.is_empty()), secret) else {
        return Err(no_credentials());
    };
    if token.is_empty() {
        return Err(bad(400, "missing a required token for introspection", "invalid_request"));
    }
    let client = client::validate(&cx.app, &client_id, Some(&secret), credentials.method, None).await?;
    let asking = client.client_id.as_str();
    let mut told = Told::Unknown;
    if hint != Some("refresh_token") {
        told = access(&cx.app, &token, Some(asking)).await?;
    }
    if matches!(told, Told::Unknown) && hint != Some("access_token") {
        told = refresh(&cx.app, &token, asking).await?;
    }
    match told {
        Told::Active { claims, .. } => wire::ok(&Json::Object(claims)),
        Told::Inactive => wire::ok(&object([("active", Some(Json::Bool(false)))])),
        // A token nobody knows is one that is not active; one that neither kind could be is an error of the request.
        Told::Unknown if hint.is_some() => wire::ok(&object([("active", Some(Json::Bool(false)))])),
        Told::Unknown => Err(bad(400, "token not found", "invalid_request")),
    }
}

/// An answer of revocation: nothing, or `null` where the token was not this app's to end.
fn revoked(nothing: bool) -> Result<Reply, Stop> {
    let body = if nothing { bytes::Bytes::new() } else { bytes::Bytes::from_static(b"null") };
    Ok(wire::bare(200, body))
}

/// `revokeAccessToken`. None: not an access token.
async fn revoke_access(app: &App, token: &str, asking: &str) -> Result<Option<Reply>, Stop> {
    match jwt::read(app, token).await? {
        Read::Over => return revoked(false).map(Some),
        Read::Good(claims) => {
            let ours = claims.get("azp").and_then(Json::as_str).is_some_and(|azp| !azp.is_empty());
            if !ours || !audience_allowed(app, claims.get("aud")).await? {
                return revoked(false).map(Some);
            }
            let why = "JWT access tokens are self-contained and cannot be revoked server-side";
            return Err(bad(400, why, "unsupported_token_type"));
        }
        Read::Bad => {}
    }
    let Some(row) = find_access(app, token).await? else { return Ok(None) };
    if row.client_id != asking {
        return revoked(false).map(Some);
    }
    app.db.all("auth.oauth.access.revoke", "delete from oauth_access_token where id = $1", &[&row.id]).await?;
    revoked(true).map(Some)
}

/// `revokeRefreshToken`. None: not a refresh token.
async fn revoke_refresh(app: &App, token: &str, asking: &str) -> Result<Option<Reply>, Stop> {
    let Some(row) = find_refresh(app, token).await? else { return Ok(None) };
    let gone = || bad(400, "refresh token revoked", "invalid_request");
    if row.revoked.is_some() {
        if row.client_id == asking {
            end_family(app, asking, &row.user_id).await?;
        }
        return Err(gone());
    }
    if row.client_id != asking {
        return revoked(false).map(Some);
    }
    let tx = app.db.begin().await?;
    let sql = "update oauth_refresh_token set revoked = $2 where id = $1 and revoked is null returning id";
    let now = At((At::now().0 / 1000) * 1000);
    if tx.one("auth.oauth.refresh.revoke", sql, &[&row.id, &now]).await?.is_none() {
        drop(tx);
        end_family(app, asking, &row.user_id).await?;
        return Err(gone());
    }
    let sql = r#"delete from oauth_access_token where "refreshId" = $1"#;
    tx.all("auth.oauth.refresh.access", sql, &[&row.id]).await?;
    tx.commit().await?;
    revoked(true).map(Some)
}

pub async fn revoke(cx: &mut Cx) -> Result<Reply, Stop> {
    ensure_apps(&cx.app).await?;
    let (token, hint) = form(cx)?;
    let credentials = client::credentials(cx)?;
    let Some(client_id) = credentials.client_id.filter(|id| !id.is_empty()) else { return Err(no_credentials()) };
    if token.is_empty() {
        return Err(bad(400, "missing a required token for introspection", "invalid_request"));
    }
    let secret = credentials.secret.filter(|secret| !secret.is_empty());
    let client = client::validate(&cx.app, &client_id, secret.as_deref(), credentials.method, None).await?;
    let asking = client.client_id.as_str();
    if hint != Some("refresh_token") {
        match revoke_access(&cx.app, &token, asking).await? {
            Some(reply) => return Ok(reply),
            None if hint.is_some() => return Err(bad(400, "Invalid access token", "invalid_request")),
            None => {}
        }
    }
    if hint != Some("access_token") {
        match revoke_refresh(&cx.app, &token, asking).await? {
            Some(reply) => return Ok(reply),
            None if hint.is_some() => return Err(bad(400, "token not found", "invalid_request")),
            None => {}
        }
    }
    Err(bad(400, "token not found", "invalid_request"))
}

fn dpop_unauthorized(error: &str, description: &str) -> Stop {
    let challenge =
        format!("DPoP error=\"{error}\", error_description=\"{description}\", algs=\"{}\"", dpop::ALGORITHMS);
    let body = object([("error", Some(text(error))), ("error_description", Some(text(description)))]);
    let headers =
        [(header::WWW_AUTHENTICATE, challenge.as_str()), (header::ACCESS_CONTROL_EXPOSE_HEADERS, "WWW-Authenticate")];
    refuse(401, &body, &headers)
}

/// `userNormalClaims`: what the scopes and the claims asked by name give of the member.
fn user_claims(
    id: &str,
    name: Option<String>,
    image: Option<String>,
    email: Option<String>,
    verified: Option<bool>,
    scopes: &[&str],
    wanted: &[String],
) -> Json {
    let takes = |claim: &str, scope: &str| scopes.contains(&scope) || wanted.iter().any(|w| w == claim);
    let parts: Vec<&str> = name.as_deref().unwrap_or_default().split(' ').filter(|p| !p.is_empty()).collect();
    let split = parts.split_last().filter(|(_, given)| !given.is_empty());
    let given = split.map(|(_, given)| given.join(" "));
    let family = split.map(|(family, _)| (*family).to_owned());
    object([
        ("sub", Some(text(id))),
        ("name", name.clone().filter(|_| takes("name", "profile")).map(Json::String)),
        ("picture", image.filter(|_| takes("picture", "profile")).map(Json::String)),
        ("given_name", given.filter(|_| takes("given_name", "profile")).map(Json::String)),
        ("family_name", family.filter(|_| takes("family_name", "profile")).map(Json::String)),
        ("email", email.filter(|_| takes("email", "email")).map(Json::String)),
        ("email_verified", takes("email_verified", "email").then(|| Json::Bool(verified.unwrap_or(false)))),
    ])
}

pub async fn userinfo(cx: &mut Cx) -> Result<Reply, Stop> {
    ensure_apps(&cx.app).await?;
    let post = cx.request.method == http::Method::POST;
    let in_body = match cx.request.body.as_ref() {
        None => None,
        Some(body) if body.as_object().is_some() => body.get("access_token").and_then(Json::as_str),
        Some(other) => {
            let kind = wire::type_of(Some(other));
            return Err(wire::invalid(&[(
                "body".to_owned(),
                format!("Invalid input: expected object, received {kind}"),
            )]));
        }
    };
    let in_body = in_body.filter(|token| post && !token.is_empty()).map(str::to_owned);
    no_store(cx);
    let sent = cx.request.header("authorization");
    let in_header = sent.as_deref().and_then(authorization);
    if in_header.is_some() && in_body.is_some() {
        return Err(bad(400, "Multiple access token transport methods are not allowed", "invalid_request"));
    }
    let (scheme, token) = match (in_header, &in_body) {
        (Some((scheme, token)), _) => (scheme, token.to_owned()),
        (None, Some(token)) => ("Bearer", token.clone()),
        (None, None) => ("Bearer", String::new()),
    };
    if token.is_empty() {
        let challenge = format!("Bearer, DPoP algs=\"{}\"", dpop::ALGORITHMS);
        return Err(challenged(401, "access token not found", "invalid_request", &challenge));
    }
    let Told::Active { claims, wanted } = access(&cx.app, &token, None).await? else {
        let (why, code) = ("Invalid access token", "invalid_token");
        if scheme == "DPoP" {
            return Err(dpop_unauthorized(code, why));
        }
        let challenge = format!("Bearer error=\"{code}\", error_description=\"{why}\"");
        // What was found out about a token is told the other way round.
        let body = object([("error", Some(text(code))), ("error_description", Some(text(why)))]);
        let headers = [
            (header::WWW_AUTHENTICATE, challenge.as_str()),
            (header::ACCESS_CONTROL_EXPOSE_HEADERS, "WWW-Authenticate"),
        ];
        return Err(refuse(401, &body, &headers));
    };
    // `enforceDpopBinding`.
    match bound_to(claim(&claims, "cnf")) {
        None if scheme == "DPoP" => {
            return Err(dpop_unauthorized("invalid_token", "DPoP authorization requires a DPoP-bound access token"));
        }
        None => {}
        Some(jkt) => {
            if scheme != "DPoP" {
                let why = "DPoP-bound access token requires the DPoP authorization scheme";
                return Err(dpop_unauthorized("invalid_token", why));
            }
            let Some(proof) = cx.request.header("dpop").filter(|proof| !proof.is_empty()) else {
                return Err(dpop_unauthorized("invalid_dpop_proof", "DPoP proof header is required"));
            };
            let url = userinfo_audience(&cx.app);
            let method = cx.request.method.as_str();
            let checked = match dpop::verify(&proof, method, &url, Some(&token), Some(jkt)) {
                Ok(proof) => proof.spend(&cx.app).await,
                Err(failed) => Err(failed),
            };
            match checked {
                Ok(()) => {}
                Err(dpop::Failed::Proof(why)) => return Err(dpop_unauthorized("invalid_dpop_proof", why)),
                Err(dpop::Failed::Broke(stop)) => return Err(stop),
            }
        }
    }
    let scopes: Vec<&str> =
        claim(&claims, "scope").and_then(Json::as_str).map(|s| s.split(' ').collect()).unwrap_or_default();
    if !scopes.contains(&"openid") {
        return Err(bad(400, "Missing required scope", "invalid_scope"));
    }
    let missing = || bad(400, "user not found", "invalid_request");
    let Some(sub) = claim(&claims, "sub").and_then(Json::as_str).filter(|sub| !sub.is_empty()) else {
        return Err(missing());
    };
    let sql = r#"select name, image, email, "emailVerified" from "user" where id = $1"#;
    let Some(row) = cx.db.one("auth.oauth.userinfo", sql, &[&sub]).await? else { return Err(missing()) };
    let claims = user_claims(sub, row.try_get(0)?, row.try_get(1)?, row.try_get(2)?, row.try_get(3)?, &scopes, &wanted);
    wire::ok(&claims)
}
