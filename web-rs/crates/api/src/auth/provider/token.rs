//! `/oauth2/token`: a code or a refresh token for tokens (`token.ts`, `createUserTokens`).

use super::client::{self, Client};
use super::dpop;
use super::jwt;
use super::query;
use super::{
    ACCESS_SECONDS, REFRESH_SECONDS, REUSE_SECONDS, bad, bad_reversed, ensure_apps, equal, hashed, no_store, number,
    object, text, userinfo_audience,
};
use crate::App;
use crate::auth::session::{random_id, random_of};
use crate::auth::wire::{self, Cx, Stop};
use crate::auth::{secrets, verification};
use crate::db::{Arg, Tx};
use crate::js::{self, At, Json};
use crate::reply::Reply;

const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

fn split(scope: &str) -> Vec<String> {
    scope.split(' ').map(str::to_owned).collect()
}

/// What the body must be. A form is all texts, so what can be wrong is what is missing or badly written.
struct Body {
    grant: String,
    code: Option<String>,
    verifier: Option<String>,
    redirect: Option<String>,
    refresh: Option<String>,
    resources: Vec<String>,
    scope: Option<String>,
}

fn body(cx: &Cx) -> Result<Body, Stop> {
    let wrong = |description: String| bad_reversed(400, "invalid_request", &description);
    let Some(body) = cx.request.body.as_ref().filter(|body| body.as_object().is_some()) else {
        let kind = wire::type_of(cx.request.body.as_ref());
        return Err(wrong(format!("Invalid input: expected object, received {kind}")));
    };
    let field = |name: &str| body.get(name).and_then(Json::as_str).map(str::to_owned);
    let Some(grant) = field("grant_type") else { return Err(wrong("grant_type is required".to_owned())) };
    let grant = js::trim(&grant).to_owned();
    if grant.is_empty() {
        return Err(wrong("grant_type: Too small: expected string to have >=1 characters".to_owned()));
    }
    let redirect = match field("redirect_uri") {
        Some(uri) => Some(query::redirect_uri(&uri).map_err(|why| wrong(format!("redirect_uri: {why}")))?),
        None => None,
    };
    // A repeated `resource` is a list (`extractRepeatedResourceFromForm`).
    let repeated: Vec<String> = url::form_urlencoded::parse(&cx.raw)
        .filter(|(name, _)| name == "resource")
        .map(|(_, value)| value.into_owned())
        .collect();
    let resources = if repeated.len() > 1 { repeated } else { field("resource").into_iter().collect() };
    if let Some(resource) = field("resource") {
        query::resource_uri(&resource)
            .map_err(|why| bad_reversed(400, "invalid_target", &format!("resource: {why}")))?;
    }
    Ok(Body {
        grant,
        code: field("code"),
        verifier: field("code_verifier"),
        redirect,
        refresh: field("refresh_token"),
        resources,
        scope: field("scope"),
    })
}

pub async fn token(cx: &mut Cx) -> Result<Reply, Stop> {
    ensure_apps(&cx.app).await?;
    let body = body(cx)?;
    no_store(cx);
    match body.grant.as_str() {
        "authorization_code" => code_grant(cx, body).await,
        "refresh_token" => refresh_grant(cx, body).await,
        other => Err(bad(400, &format!("unsupported grant_type {other}"), "unsupported_grant_type")),
    }
}

/// A row of `oauth_refresh_token`.
pub struct Refresh {
    pub id: String,
    pub client_id: String,
    pub session_id: Option<String>,
    pub user_id: String,
    pub reference_id: Option<String>,
    pub code_id: Option<String>,
    pub resources: Option<Vec<String>>,
    pub claims: Vec<String>,
    pub expires_at: At,
    pub created_at: At,
    pub revoked: Option<At>,
    pub rotated_at: Option<At>,
    pub replay: Option<String>,
    pub replay_until: Option<At>,
    pub auth_time: Option<At>,
    pub confirmation: Option<Json>,
    pub scopes: Vec<String>,
}

/// The `jkt` a token is bound to (`getConfirmationJkt`).
pub fn bound_to(confirmation: Option<&Json>) -> Option<&str> {
    confirmation?.get("jkt")?.as_str().filter(|jkt| !jkt.is_empty())
}

pub async fn find_refresh(app: &App, token: &str) -> Result<Option<Refresh>, Stop> {
    let sql = r#"select id, "clientId", "sessionId", "userId", "referenceId", "authorizationCodeId", resources,
            "requestedUserInfoClaims", "expiresAt", "createdAt", revoked, "rotatedAt", "rotationReplayResponse",
            "rotationReplayExpiresAt", "authTime", confirmation::text, scopes
        from oauth_refresh_token where token = $1 limit 1"#;
    let Some(row) = app.db.one("auth.oauth.refresh", sql, &[&hashed(token)]).await? else { return Ok(None) };
    Ok(Some(Refresh {
        id: row.try_get(0)?,
        client_id: row.try_get(1)?,
        session_id: row.try_get(2)?,
        user_id: row.try_get(3)?,
        reference_id: row.try_get(4)?,
        code_id: row.try_get(5)?,
        resources: row.try_get(6)?,
        claims: row.try_get::<_, Option<Vec<String>>>(7)?.unwrap_or_default(),
        expires_at: row.try_get(8)?,
        created_at: row.try_get(9)?,
        revoked: row.try_get(10)?,
        rotated_at: row.try_get(11)?,
        replay: row.try_get(12)?,
        replay_until: row.try_get(13)?,
        auth_time: row.try_get(14)?,
        confirmation: row.try_get::<_, Option<String>>(15)?.and_then(|text| Json::parse(text.as_bytes())),
        scopes: row.try_get(16)?,
    }))
}

/// `findActiveSessionId`.
pub async fn live_session(app: &App, id: Option<&str>) -> Result<Option<String>, Stop> {
    let Some(id) = id.filter(|id| !id.is_empty()) else { return Ok(None) };
    let sql = r#"select 1 from session where id = $1 and "expiresAt" >= $2"#;
    let found = app.db.one("auth.oauth.session", sql, &[&id, &At::now()]).await?;
    Ok(found.map(|_| id.to_owned()))
}

/// `isSessionBoundRefreshToken`: without `offline_access` a grant ends with the session it was made in.
pub fn session_bound(refresh: &Refresh, scopes: &[String]) -> bool {
    !scopes.iter().any(|s| s == "offline_access") && (refresh.session_id.is_some() || refresh.code_id.is_some())
}

/// `invalidateRefreshFamily`: a refresh token that came back ends every one of this member's for this app.
pub async fn end_family(app: &App, client_id: &str, user_id: &str) -> Result<(), Stop> {
    let tx = app.db.begin().await?;
    let access = r#"delete from oauth_access_token
        where "clientId" = $1 and "userId" = $2 and "refreshId" is not null"#;
    let args: [&dyn Arg; 2] = [&client_id, &user_id];
    tx.all("auth.oauth.family.access", access, &args).await?;
    let refresh = r#"delete from oauth_refresh_token where "clientId" = $1 and "userId" = $2"#;
    tx.all("auth.oauth.family.refresh", refresh, &args).await?;
    tx.all("auth.oauth.family.access", access, &args).await?;
    tx.commit().await?;
    Ok(())
}

/// What `resolveResourcePolicy` comes to here: no resource is configured, so only the provider's own address is one,
/// and it makes the access token a JWT with that audience.
fn audience(app: &App, resources: &[String]) -> Result<Option<String>, Stop> {
    let own = userinfo_audience(app);
    if let Some(other) = resources.iter().find(|resource| **resource != own) {
        return Err(bad_reversed(400, "invalid_target", &format!("requested resource {other} is not configured")));
    }
    Ok((!resources.is_empty()).then_some(own))
}

/// `resolveDpopTokenBinding`: the key a new token is bound to. `required`: the client or an earlier token says so.
fn binding(cx: &Cx, client: &Client, expected: Option<&str>) -> Result<Option<dpop::Proof>, Stop> {
    let invalid = |why: &str| bad_reversed(400, "invalid_dpop_proof", why);
    let Some(proof) = cx.request.header("dpop").filter(|value| !value.is_empty()) else {
        if client.dpop_bound || expected.is_some() {
            return Err(invalid("DPoP proof header is required"));
        }
        return Ok(None);
    };
    let url = format!("{}/oauth2/token", cx.app.auth.base());
    match dpop::verify(&proof, "POST", &url, None, expected) {
        Ok(proof) => Ok(Some(proof)),
        Err(dpop::Failed::Proof(why)) => Err(invalid(why)),
        Err(dpop::Failed::Broke(stop)) => Err(stop),
    }
}

async fn spend(app: &App, proof: Option<&dpop::Proof>) -> Result<(), Stop> {
    match proof {
        None => Ok(()),
        Some(proof) => match proof.spend(app).await {
            Ok(()) => Ok(()),
            Err(dpop::Failed::Proof(why)) => Err(bad_reversed(400, "invalid_dpop_proof", why)),
            Err(dpop::Failed::Broke(stop)) => Err(stop),
        },
    }
}

fn confirmation(proof: Option<&dpop::Proof>) -> Option<Json> {
    proof.map(|proof| object([("jkt", Some(text(proof.jkt.clone())))]))
}

/// What a code's row says (`verificationValueSchema`).
struct Code {
    query: Json,
    user_id: String,
    session_id: String,
    auth_time: Option<f64>,
    resource: Vec<String>,
}

impl Code {
    fn read(value: &str) -> Option<Code> {
        let json = Json::parse(value.as_bytes())?;
        let field = |name: &str| json.get(name).and_then(Json::as_str).map(str::to_owned);
        if field("type").as_deref() != Some("authorization_code") {
            return None;
        }
        let query = json.get("query")?.clone();
        query.get("client_id")?.as_str().filter(|id| !id.is_empty())?;
        let auth_time = match json.get("authTime") {
            None => None,
            Some(value) => Some(value.as_f64()?),
        };
        let resource = match json.get("resource") {
            None => Vec::new(),
            Some(value) => value.as_array()?.iter().map(|v| v.as_str().map(str::to_owned)).collect::<Option<_>>()?,
        };
        Some(Code { user_id: field("userId")?, session_id: field("sessionId")?, query, auth_time, resource })
    }

    fn param(&self, name: &str) -> Option<&str> {
        self.query.get(name).and_then(Json::as_str)
    }
}

/// `rejectAuthorizationCode`: a code that comes back takes with it what it gave.
async fn rejected(app: &App, code_id: &str) -> Result<Stop, Stop> {
    let args: [&dyn Arg; 1] = [&code_id];
    for table in ["oauth_access_token", "oauth_refresh_token", "oauth_access_token"] {
        let sql = format!(r#"delete from {table} where "authorizationCodeId" = $1"#);
        app.db.all("auth.oauth.code.revoke", &sql, &args).await?;
    }
    Ok(bad(400, "invalid code", "invalid_grant"))
}

async fn has_user(app: &App, id: &str) -> Result<bool, Stop> {
    let sql = r#"select 1 from "user" where id = $1"#;
    Ok(app.db.one("auth.oauth.user", sql, &[&id]).await?.is_some())
}

async fn code_grant(cx: &mut Cx, body: Body) -> Result<Reply, Stop> {
    let credentials = client::credentials(cx)?;
    let Some(client_id) = credentials.client_id.filter(|id| !id.is_empty()) else {
        return Err(bad(400, "client_id is required", "invalid_request"));
    };
    let Some(code) = body.code.filter(|code| !code.is_empty()) else {
        return Err(bad(400, "code is required", "invalid_request"));
    };
    let secret = credentials.secret.filter(|secret| !secret.is_empty());
    let verifier = body.verifier.filter(|verifier| !verifier.is_empty());
    if secret.is_none() && verifier.is_none() {
        return Err(bad(400, "Either code_verifier or client_secret is required", "invalid_request"));
    }
    let method = credentials.method;
    let client = client::validate(&cx.app, &client_id, secret.as_deref(), method, Some("authorization_code")).await?;

    let code_id = hashed(&code);
    let row = verification::find(&cx.app, &code_id).await?;
    let Some(row) = row.filter(|row| row.expires_at >= At::now()) else {
        return Err(rejected(&cx.app, &code_id).await?);
    };
    let Some(value) = Code::read(&row.value) else {
        return Err(bad(400, "malformed verification value", "invalid_grant"));
    };
    if value.param("client_id") != Some(client_id.as_str()) {
        return Err(bad(400, "invalid client_id", "invalid_grant"));
    }
    let redirect = body.redirect.filter(|redirect| !redirect.is_empty());
    match (value.param("redirect_uri").filter(|uri| !uri.is_empty()), redirect.as_deref()) {
        (Some(_), None) => return Err(bad(400, "redirect_uri is required", "invalid_request")),
        (Some(bound), Some(given)) if bound != given => {
            return Err(bad(400, "redirect_uri mismatch", "invalid_grant"));
        }
        (None, Some(_)) => return Err(bad(400, "redirect_uri mismatch", "invalid_grant")),
        _ => {}
    }
    let stored: Vec<String> = if value.resource.is_empty() {
        match value.query.get("resource") {
            Some(Json::String(one)) => vec![one.clone()],
            Some(Json::Array(all)) => all.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect(),
            _ => Vec::new(),
        }
    } else {
        value.resource.clone()
    };
    if !body.resources.is_empty() && !stored.is_empty() && body.resources.iter().any(|r| !stored.contains(r)) {
        return Err(bad(400, "requested resource not authorized", "invalid_target"));
    }
    let resources = if body.resources.is_empty() { stored.clone() } else { body.resources };

    let Some(scope) = value.param("scope") else {
        return Err(bad(500, "verification scope unset", "invalid_scope"));
    };
    let scopes = split(scope);
    client.check_scopes(scopes.iter().map(String::as_str))?;
    // Every app here is public, and a public client proves itself with PKCE.
    if client.auth_method.as_deref() == Some("none") && verifier.is_none() {
        return Err(bad(400, "PKCE is required for this client", "invalid_request"));
    }
    let challenge = value.param("code_challenge").filter(|challenge| !challenge.is_empty());
    match (challenge, verifier.as_deref()) {
        (Some(_), None) => {
            let why = "code_verifier required because PKCE was used in authorization";
            return Err(bad(400, why, "invalid_request"));
        }
        (None, Some(_)) => {
            let why = "code_verifier provided but PKCE was not used in authorization";
            return Err(bad(400, why, "invalid_request"));
        }
        (Some(challenge), Some(verifier)) => {
            let computed = (value.param("code_challenge_method") == Some("S256")).then(|| hashed(verifier));
            if !computed.is_some_and(|computed| equal(&computed, challenge)) {
                return Err(bad(400, "code verification failed", "invalid_grant"));
            }
        }
        (None, None) => {}
    }
    let missing = || bad(400, "missing user, user may have been deleted", "invalid_user");
    if value.user_id.is_empty() || !has_user(&cx.app, &value.user_id).await? {
        return Err(missing());
    }
    let sql = r#"select "createdAt" from session where id = $1 and "expiresAt" >= $2"#;
    let Some(session) = cx.db.one("auth.oauth.codeSession", sql, &[&value.session_id, &At::now()]).await? else {
        return Err(bad(400, "session no longer exists", "invalid_request"));
    };
    let auth_time = match value.auth_time {
        Some(ms) => At(ms as i64),
        None => session.try_get(0)?,
    };
    // The proof and the resource are checked before the code is spent: one that is refused leaves it for another try.
    let audience = audience(&cx.app, &resources)?;
    let bound = value.param("dpop_jkt").filter(|jkt| !jkt.is_empty());
    let proof = binding(cx, &client, bound)?;
    let consumed = verification::consume(&cx.app, &code_id).await?;
    if !consumed.is_some_and(|consumed| consumed.value == row.value) {
        return Err(rejected(&cx.app, &code_id).await?);
    }
    spend(&cx.app, proof.as_ref()).await?;

    let claims = super::authorize::userinfo_claims(value.param("claims"));
    let grant = Grant {
        client: &client,
        scopes,
        user_id: &value.user_id,
        session_id: Some(value.session_id.clone()),
        nonce: value.param("nonce").map(str::to_owned),
        auth_time: Some(auth_time),
        code_id: Some(code_id),
        reference_id: None,
        claims,
        refresh_resources: if stored.is_empty() { resources.clone() } else { stored },
        resources,
        audience,
        confirmation: confirmation(proof.as_ref()),
        rotated: None,
    };
    issue(cx, grant).await
}

/// What a rotation was asked with: the same again within the interval gets the same answer
/// (`buildRefreshTokenRotationReplayRequest`).
fn asked(scopes: &[String], resources: &[String], confirmation: Option<&Json>) -> Json {
    let sorted = |values: &[String]| {
        let mut values = values.to_vec();
        values.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
        values.dedup();
        Json::Array(values.into_iter().map(Json::String).collect())
    };
    object([
        ("effectiveScopes", Some(sorted(scopes))),
        ("requestedResources", (!resources.is_empty()).then(|| sorted(resources))),
        ("confirmation", confirmation.cloned()),
    ])
}

fn same_request(stored: &Json, now: &Json) -> bool {
    let list = |json: &Json, name: &str| -> Option<Vec<String>> {
        let mut all: Vec<String> =
            json.get(name)?.as_array()?.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect();
        all.sort();
        all.dedup();
        Some(all)
    };
    let key = |json: &Json| {
        let confirmation = json.get("confirmation")?;
        confirmation
            .get("jkt")
            .and_then(Json::as_str)
            .map(|jkt| format!("jkt:{jkt}"))
            .or_else(|| Some(format!("x5t#S256:{}", confirmation.get("x5t#S256")?.as_str()?)))
    };
    list(stored, "effectiveScopes") == list(now, "effectiveScopes")
        && list(stored, "requestedResources") == list(now, "requestedResources")
        && key(stored) == key(now)
}

/// The answer a rotation gave, with the time that is left of it (`getRefreshTokenRotationReplay`).
fn replayed(app: &App, refresh: &Refresh, request: &Json) -> Option<Json> {
    let text = secrets::decrypt(&app.auth.secret, refresh.replay.as_deref()?).ok()?;
    let replay = Json::parse(text.as_bytes())?;
    if !same_request(replay.get("request")?, request) {
        return None;
    }
    let Json::Object(mut response) = replay.get("response")?.clone() else { return None };
    let until = response.iter().find(|(name, _)| name == "expires_at")?.1.as_f64()?;
    let left = (until - (At::now().0 / 1000) as f64).max(0.0);
    response.iter_mut().find(|(name, _)| name == "expires_in")?.1 = Json::Number(left);
    Some(Json::Object(response))
}

async fn refresh_grant(cx: &mut Cx, body: Body) -> Result<Reply, Stop> {
    let credentials = client::credentials(cx)?;
    let Some(client_id) = credentials.client_id.filter(|id| !id.is_empty()) else {
        return Err(bad(400, "Missing required client_id", "invalid_request"));
    };
    let Some(token) = body.refresh.filter(|token| !token.is_empty()) else {
        let why = "Missing a required refresh_token for refresh_token grant";
        return Err(bad(400, why, "invalid_request"));
    };
    let secret = credentials.secret.filter(|secret| !secret.is_empty());
    let method = credentials.method;
    let client = client::validate(&cx.app, &client_id, secret.as_deref(), method, Some("refresh_token")).await?;

    let invalid = || bad(400, "invalid refresh token", "invalid_grant");
    let Some(refresh) = find_refresh(&cx.app, &token).await? else {
        return Err(bad(400, "session not found", "invalid_grant"));
    };
    if refresh.client_id != client_id || refresh.expires_at < At::now() {
        return Err(invalid());
    }
    if let Some(granted) = &refresh.resources
        && body.resources.iter().any(|r| !granted.contains(r))
    {
        return Err(bad(400, "requested resource invalid", "invalid_target"));
    }
    let requested = body.scope.filter(|scope| !scope.is_empty()).map(|scope| split(&scope));
    if let Some(unknown) = requested.iter().flatten().find(|scope| !refresh.scopes.contains(scope)) {
        return Err(bad(400, &format!("unable to issue scope {unknown}"), "invalid_scope"));
    }
    let scopes = requested.unwrap_or_else(|| refresh.scopes.clone());
    client.check_scopes(scopes.iter().map(String::as_str))?;
    let session_id = live_session(&cx.app, refresh.session_id.as_deref()).await?;
    if session_id.is_none() && session_bound(&refresh, &refresh.scopes) {
        return Err(invalid());
    }
    let resources =
        if body.resources.is_empty() { refresh.resources.clone().unwrap_or_default() } else { body.resources };
    let bound = bound_to(refresh.confirmation.as_ref());
    if refresh.revoked.is_some() {
        if refresh.rotated_at.is_some() && refresh.replay_until.is_some_and(|until| until >= At::now()) {
            audience(&cx.app, &resources)?;
            let proof = binding(cx, &client, bound)?;
            spend(&cx.app, proof.as_ref()).await?;
            let request = asked(&scopes, &resources, confirmation(proof.as_ref()).as_ref());
            return match replayed(&cx.app, &refresh, &request) {
                Some(response) => wire::ok(&response),
                None => Err(invalid()),
            };
        }
        let proof = binding(cx, &client, bound)?;
        spend(&cx.app, proof.as_ref()).await?;
        end_family(&cx.app, &client_id, &refresh.user_id).await?;
        return Err(invalid());
    }
    if !has_user(&cx.app, &refresh.user_id).await? {
        return Err(bad(400, "user not found", "invalid_request"));
    }
    let audience = audience(&cx.app, &resources)?;
    let proof = binding(cx, &client, bound)?;
    spend(&cx.app, proof.as_ref()).await?;
    let grant = Grant {
        client: &client,
        scopes,
        user_id: &refresh.user_id,
        session_id,
        nonce: None,
        auth_time: refresh.auth_time,
        code_id: refresh.code_id.clone(),
        reference_id: refresh.reference_id.clone(),
        claims: refresh.claims.clone(),
        refresh_resources: refresh.resources.clone().unwrap_or_else(|| resources.clone()),
        resources,
        audience,
        confirmation: confirmation(proof.as_ref()),
        rotated: Some(&refresh),
    };
    issue(cx, grant).await
}

struct Grant<'a> {
    client: &'a Client,
    scopes: Vec<String>,
    user_id: &'a str,
    session_id: Option<String>,
    nonce: Option<String>,
    auth_time: Option<At>,
    code_id: Option<String>,
    reference_id: Option<String>,
    claims: Vec<String>,
    resources: Vec<String>,
    refresh_resources: Vec<String>,
    audience: Option<String>,
    confirmation: Option<Json>,
    /// The refresh token this one takes the place of.
    rotated: Option<&'a Refresh>,
}

struct Times {
    iat: i64,
    exp: i64,
}

/// `createRefreshToken`. The old one is revoked only if nobody has done so: of two who ask at once, one gets it.
async fn new_refresh(tx: &Tx, grant: &Grant<'_>, times: &Times) -> Result<(String, String), Stop> {
    let token = random_of(LETTERS, 32);
    let id = random_id(32);
    let at = At(times.iat * 1000);
    if let Some(old) = grant.rotated {
        let sql = r#"update oauth_refresh_token set revoked = $2, "rotatedAt" = $2, "rotationReplayExpiresAt" = $3
            where id = $1 and revoked is null returning id"#;
        let until = At((times.iat + REUSE_SECONDS) * 1000);
        if tx.one("auth.oauth.rotate", sql, &[&old.id, &at, &until]).await?.is_none() {
            return Err(bad(400, "invalid refresh token", "invalid_grant"));
        }
    }
    let session = grant.rotated.and_then(|old| old.session_id.clone()).or_else(|| grant.session_id.clone());
    let sql = r#"insert into oauth_refresh_token (id, token, "clientId", "sessionId", "userId", "referenceId",
            "authorizationCodeId", "authTime", confirmation, "requestedUserInfoClaims", scopes, resources,
            "createdAt", "expiresAt")
        values ($1, $2, $3, $4, $5, $6, $7, $8, $9::text::jsonb, nullif($10::text[], '{}'), $11,
            nullif($12::text[], '{}'), $13, $14)"#;
    let confirmation = written(grant.confirmation.as_ref())?;
    let args: [&dyn Arg; 14] = [
        &id,
        &hashed(&token),
        &grant.client.client_id,
        &session,
        &grant.user_id,
        &grant.reference_id,
        &grant.code_id,
        &grant.auth_time,
        &confirmation,
        &grant.claims,
        &grant.scopes,
        &grant.refresh_resources,
        &at,
        &At((times.iat + REFRESH_SECONDS) * 1000),
    ];
    tx.all("auth.oauth.refresh.create", sql, &args).await?;
    Ok((id, token))
}

fn written(json: Option<&Json>) -> Result<Option<String>, Stop> {
    Ok(match json {
        Some(json) => Some(String::from_utf8(js::stringify(json)?).unwrap_or_default()),
        None => None,
    })
}

/// `createIdToken`.
async fn id_token(
    app: &App,
    grant: &Grant<'_>,
    key: &jwt::Signing,
    times: &Times,
    access: &str,
) -> Result<String, Stop> {
    let emit_session = grant.client.enable_end_session || grant.client.backchannel;
    let claims = object([
        ("auth_time", grant.auth_time.map(|at| number(at.0.div_euclid(1000)))),
        ("acr", Some(text("0"))),
        ("at_hash", Some(text(jwt::half_hash(access)))),
        ("iss", Some(text(app.auth.base()))),
        ("sub", Some(text(grant.user_id))),
        ("aud", Some(text(grant.client.client_id.clone()))),
        ("nonce", grant.nonce.clone().map(Json::String)),
        ("iat", Some(number(times.iat))),
        ("exp", Some(number(times.iat + 36_000))),
        ("sid", grant.session_id.clone().filter(|_| emit_session).map(Json::String)),
    ]);
    key.sign(None, &claims)
}

/// `createUserTokens`. The refresh token, its predecessor's end and the access token are written together.
async fn issue(cx: &mut Cx, grant: Grant<'_>) -> Result<Reply, Stop> {
    let app = cx.app.clone();
    let iat = At::now().0 / 1000;
    let times = Times { iat, exp: iat + ACCESS_SECONDS };
    let has = |scopes: &[String], name: &str| scopes.iter().any(|s| s == name);
    let refreshes = grant.client.allows("refresh_token")
        && (grant.rotated.is_some_and(|old| has(&old.scopes, "offline_access"))
            || has(&grant.scopes, "offline_access"));
    if refreshes
        && let Some(old) = grant.rotated
        && grant.session_id.is_none()
        && session_bound(old, &grant.scopes)
    {
        return Err(bad(400, "invalid refresh token", "invalid_grant"));
    }
    let openid = has(&grant.scopes, "openid");
    let key = if openid || grant.audience.is_some() { Some(jwt::signing(&app).await?) } else { None };
    let scope = grant.scopes.join(" ");

    let tx = app.db.begin().await?;
    let refresh = if refreshes { Some(new_refresh(&tx, &grant, &times).await?) } else { None };
    let access = match (&grant.audience, &key) {
        (Some(audience), Some(key)) => {
            let audience: Vec<&String> = vec![audience];
            let claims = object([
                ("sub", Some(text(grant.user_id))),
                ("aud", audience.first().map(|one| text(one.as_str()))),
                ("client_id", Some(text(grant.client.client_id.clone()))),
                ("azp", Some(text(grant.client.client_id.clone()))),
                ("scope", Some(text(scope.clone()))),
                ("sid", grant.session_id.clone().map(Json::String)),
                ("iss", Some(text(app.auth.base()))),
                ("iat", Some(number(times.iat))),
                ("exp", Some(number(times.exp))),
                ("jti", Some(text(random_id(32)))),
                ("cnf", grant.confirmation.clone()),
            ]);
            key.sign(Some("at+jwt"), &claims)?
        }
        _ => {
            let token = random_of(LETTERS, 32);
            let sql = r#"insert into oauth_access_token (id, token, "clientId", "sessionId", "userId",
                    "referenceId", "authorizationCodeId", resources, "refreshId", confirmation,
                    "requestedUserInfoClaims", scopes, "createdAt", "expiresAt")
                values ($1, $2, $3, $4, $5, $6, $7, nullif($8::text[], '{}'), $9, $10::text::jsonb,
                    nullif($11::text[], '{}'), $12, $13, $14)"#;
            let refresh_id = refresh.as_ref().map(|(id, _)| id.clone());
            let confirmation = written(grant.confirmation.as_ref())?;
            let args: [&dyn Arg; 14] = [
                &random_id(32),
                &hashed(&token),
                &grant.client.client_id,
                &grant.session_id,
                &grant.user_id,
                &grant.reference_id,
                &grant.code_id,
                &grant.resources,
                &refresh_id,
                &confirmation,
                &grant.claims,
                &grant.scopes,
                &At(times.iat * 1000),
                &At(times.exp * 1000),
            ];
            tx.all("auth.oauth.access.create", sql, &args).await?;
            token
        }
    };
    let id_token = match &key {
        Some(key) if openid => Some(id_token(&app, &grant, key, &times, &access).await?),
        _ => None,
    };
    let bound = bound_to(grant.confirmation.as_ref()).is_some();
    let response = object([
        ("access_token", Some(text(access))),
        ("expires_in", Some(number(times.exp - times.iat))),
        ("expires_at", Some(number(times.exp))),
        ("token_type", Some(text(if bound { "DPoP" } else { "Bearer" }))),
        ("refresh_token", refresh.map(|(_, token)| Json::String(token))),
        ("scope", Some(text(scope))),
        ("id_token", id_token.map(Json::String)),
    ]);
    if let Some(old) = grant.rotated
        && response.get("refresh_token").is_some()
    {
        let replay = object([
            ("request", Some(asked(&grant.scopes, &grant.resources, grant.confirmation.as_ref()))),
            ("response", Some(response.clone())),
        ]);
        let sealed = secrets::encrypt(&app.auth.secret, &written(Some(&replay))?.unwrap_or_default())?;
        let sql = r#"update oauth_refresh_token set "rotationReplayResponse" = $2 where id = $1"#;
        tx.all("auth.oauth.replay", sql, &[&old.id, &sealed]).await?;
    }
    tx.commit().await?;
    wire::ok(&response)
}
