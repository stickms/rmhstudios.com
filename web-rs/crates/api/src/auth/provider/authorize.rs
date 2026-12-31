//! `/oauth2/authorize` (`authorizeEndpoint`), and consent and continue, which end in it (`consent.ts`, `continue.ts`).

use std::net::IpAddr;

use super::query::{self, Params};
use super::{CODE_SECONDS, SCOPES, bad, carried, client, ensure_apps, found, hashed, issuer, object, text};
use crate::App;
use crate::auth::session::{self, Signed, random_of};
use crate::auth::verification;
use crate::auth::wire::{self, Cx, Stop};
use crate::db::Arg;
use crate::js::{self, At, Json};
use crate::reply::Reply;

/// How authorize was reached.
#[derive(Clone, Copy)]
pub struct How {
    /// The caller is answered in JSON, and not sent on: it asks for it, or it is not the browser itself.
    pub json: bool,
}

/// `ctx.headers.get('accept')` names JSON.
pub fn asks_json(cx: &Cx) -> bool {
    cx.request.header("accept").is_some_and(|accept| accept.contains("application/json"))
}

/// `handleRedirect`.
fn go(cx: &Cx, how: How, url: String) -> Result<Reply, Stop> {
    let fetched = cx.request.header("sec-fetch-mode").as_deref() == Some("cors");
    if fetched || how.json {
        return wire::ok(&object([("redirect", Some(Json::Bool(true))), ("url", Some(text(url)))]));
    }
    Ok(found(&url))
}

/// `appendQueryParams` for an absolute address: what it had stays as it was written.
fn with_query(address: &str, added: &Params) -> String {
    let Ok(mut url) = url::Url::parse(address) else { return address.to_owned() };
    let added = added.write();
    let query = match url.query().filter(|query| !query.is_empty()) {
        Some(had) => format!("{had}{}{added}", if had.ends_with('&') { "" } else { "&" }),
        None => added,
    };
    url.set_query(Some(&query));
    url.to_string()
}

/// `formatErrorURL`.
fn error_url(
    address: &str,
    error: &str,
    description: &str,
    state: Option<&str>,
    iss: Option<&str>,
) -> (String, Params) {
    let mut params = Params::default();
    params.append("error", error);
    params.append("error_description", description);
    if let Some(state) = state.filter(|state| !state.is_empty()) {
        params.append("state", state);
    }
    if let Some(iss) = iss {
        params.append("iss", iss);
    }
    (address.to_owned(), params)
}

/// `getErrorURL`: the provider's own page, when the app's address cannot be trusted.
fn own_error(app: &App, error: &str, description: &str) -> String {
    let (address, params) = error_url(&format!("{}/error", app.auth.base()), error, description, None, None);
    with_query(&address, &params)
}

/// An error sent to the app's address.
fn app_error(app: &App, redirect: &str, error: &str, description: &str, state: Option<&str>) -> String {
    let (address, params) = error_url(redirect, error, description, state, Some(&issuer(app)));
    with_query(&address, &params)
}

/// `classifyHost(host).kind` is loopback.
fn loopback_ip(host: &str) -> bool {
    let host = host.trim_start_matches('[').trim_end_matches(']');
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(v4)) => v4.is_loopback(),
        Ok(IpAddr::V6(v6)) => v6.is_loopback() || v6.to_ipv4_mapped().is_some_and(|v4| v4.is_loopback()),
        Err(_) => false,
    }
}

fn localhost_name(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    let host = host.strip_suffix('.').unwrap_or(&host);
    host == "localhost" || host.ends_with(".localhost")
}

/// `isRedirectUriTransportAllowed`: `http:` only to this machine, for an app that is installed.
pub fn transport_allowed(uri: &str, web: bool) -> bool {
    let Ok(url) = url::Url::parse(uri) else { return false };
    if url.scheme() != "http" {
        return true;
    }
    !web && url.host_str().is_some_and(|host| loopback_ip(host) || localhost_name(host))
}

/// `stripLoopbackRedirectPort`.
fn without_port(uri: &str) -> Option<String> {
    let url = url::Url::parse(uri).ok()?;
    let host = url.host_str()?;
    if url.scheme() != "http" || !(loopback_ip(host) || host == "localhost") {
        return None;
    }
    let start = uri.find("://")? + 3;
    let end = uri[start..].find(['/', '?', '#']).map_or(uri.len(), |at| start + at);
    let authority = &uri[start..end];
    let port_at = if authority.starts_with('[') {
        let close = authority.find(']')?;
        if authority.as_bytes().get(close + 1) != Some(&b':') {
            return Some(uri.to_owned());
        }
        close + 1
    } else {
        match authority.rfind(':') {
            Some(at) => at,
            None => return Some(uri.to_owned()),
        }
    };
    if !authority[port_at + 1..].bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(format!("{}{}", &uri[..start + port_at], &uri[end..]))
}

/// `findRegisteredRedirectUri`: the same text, or for an installed app's loopback address the same but for the port.
pub fn registered(known: &[String], asked: &str, web: bool) -> bool {
    let Ok(url) = url::Url::parse(asked) else { return false };
    if asked.contains('#') || !url.username().is_empty() || url.password().is_some_and(|p| !p.is_empty()) {
        return false;
    }
    let bare = (!web).then(|| without_port(asked)).flatten();
    known.iter().any(|one| one == asked || bare.as_ref().is_some_and(|bare| without_port(one).as_ref() == Some(bare)))
}

/// `resolveTrustedRedirectUri`.
pub async fn trusted_redirect(app: &App, client_id: Option<&str>, redirect: Option<&str>) -> Result<bool, Stop> {
    let (Some(client_id), Some(redirect)) = (client_id, redirect) else { return Ok(false) };
    let Some(client) = client::get(app, client_id).await? else { return Ok(false) };
    Ok(!client.disabled
        && transport_allowed(redirect, client.is_web())
        && registered(&client.redirect_uris, redirect, client.is_web()))
}

/// `authorizeRedirectOnError`.
async fn refused(cx: &Cx, how: How, given: &Params, error: &str, description: &str) -> Result<Reply, Stop> {
    let redirect = given.single("redirect_uri");
    if trusted_redirect(&cx.app, given.single("client_id"), redirect).await? {
        let redirect = redirect.unwrap_or_default();
        let (address, params) = error_url(redirect, error, description, given.single("state"), Some(&issuer(&cx.app)));
        let fragment = match given.single("response_mode") {
            Some("fragment") => true,
            Some("query") => false,
            _ => given.single("response_type").is_some_and(|kind| {
                kind.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .any(|word| word == "token" || word == "id_token")
            }),
        };
        let url = if fragment { format!("{address}#{}", params.write()) } else { with_query(&address, &params) };
        return go(cx, how, url);
    }
    go(cx, how, own_error(&cx.app, error, description))
}

fn prompts(params: &Params) -> Vec<&str> {
    params
        .get("prompt")
        .unwrap_or_default()
        .split(' ')
        .map(js::trim)
        .filter(|p| matches!(*p, "login" | "consent" | "create" | "select_account" | "none"))
        .collect()
}

/// `getRequestedUserInfoClaims`, bounded to what `claims_supported` names for these scopes.
pub fn userinfo_claims(claims: Option<&str>) -> Vec<String> {
    let Some(request) = claims.and_then(query::claims_request) else { return Vec::new() };
    let Some(wanted) = request.get("userinfo").and_then(Json::as_object) else { return Vec::new() };
    wanted
        .iter()
        .map(|(name, _)| name.as_str())
        .filter(|name| super::meta::CLAIMS.contains(name))
        .map(str::to_owned)
        .collect()
}

/// `redirectWithPromptCode`: on to the sign-in or the consent page with the request, signed.
fn ask(cx: &Cx, how: How, page: &str, params: &Params) -> Result<Reply, Stop> {
    let signed = query::sign(&cx.app, params.clone());
    go(cx, how, format!("{page}?{signed}"))
}

struct Grant<'a> {
    params: &'a Params,
    signed: &'a Signed,
}

/// `redirectWithAuthorizationCode`.
async fn give_code(cx: &Cx, how: How, grant: Grant<'_>) -> Result<Reply, Stop> {
    let code = random_of(b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789", 32);
    let mut fields: Vec<(String, Json)> = Vec::new();
    for (name, _) in &grant.params.0 {
        if fields.iter().any(|(known, _)| known == name) {
            continue;
        }
        let values = grant.params.all(name);
        let value = match values[..] {
            [value] if name == "max_age" => Json::Number(js::number(value)),
            [value] => text(value),
            _ => Json::Array(values.into_iter().map(text).collect()),
        };
        fields.push((name.clone(), value));
    }
    let resources = grant.params.all("resource");
    let session = &grant.signed.session;
    let value = object([
        ("type", Some(text("authorization_code"))),
        ("query", Some(Json::Object(fields))),
        ("userId", Some(text(grant.signed.user.id.clone()))),
        ("sessionId", Some(text(session.id.clone()))),
        ("authTime", Some(Json::Number(session.created_at.0 as f64))),
        ("resource", Some(Json::Array(resources.into_iter().map(text).collect()))),
    ]);
    let value = String::from_utf8(js::stringify(&value)?).unwrap_or_default();
    let expires = At((At::now().0 / 1000 + CODE_SECONDS) * 1000);
    verification::create(&cx.app, &hashed(&code), &value, expires).await?;

    let Some(Ok(mut url)) = grant.params.get("redirect_uri").map(url::Url::parse) else {
        return Err(bad(400, "invalid redirect uri", "invalid_request"));
    };
    let mut query = Params::read(url.query().unwrap_or_default());
    query.set("code", code);
    if let Some(state) = grant.params.get("state").filter(|state| !state.is_empty()) {
        query.set("state", state);
    }
    query.set("iss", issuer(&cx.app));
    url.set_query(Some(&query.write()));
    go(cx, how, url.to_string())
}

/// The consent stored for this member and app (`findConsent` without a reference).
pub struct Consent {
    pub id: String,
    pub scopes: Vec<String>,
    pub claims: Vec<String>,
    pub resources: Vec<String>,
}

async fn find_consent(app: &App, client_id: &str, user_id: &str) -> Result<Option<Consent>, Stop> {
    let sql = r#"select id, scopes, "requestedUserInfoClaims", resources from oauth_consent
        where "clientId" = $1 and "userId" = $2 and coalesce("referenceId", '') = ''
        order by "referenceId" nulls first limit 1"#;
    let Some(row) = app.db.one("auth.oauth.consent", sql, &[&client_id, &user_id]).await? else { return Ok(None) };
    Ok(Some(Consent {
        id: row.try_get(0)?,
        scopes: row.try_get(1)?,
        claims: row.try_get::<_, Option<Vec<String>>>(2)?.unwrap_or_default(),
        resources: row.try_get::<_, Option<Vec<String>>>(3)?.unwrap_or_default(),
    }))
}

/// `authorizeEndpoint` with the parameters of the query, or of the form of a `POST`.
pub async fn run(cx: &mut Cx, given: Params, how: How) -> Result<Reply, Stop> {
    let request = given.single("request");
    let request_uri = given.single("request_uri");
    if request.is_some() && request_uri.is_some() {
        let why = "request and request_uri cannot be used together";
        return refused(cx, how, &given, "invalid_request", why).await;
    }
    if request.is_some() {
        return refused(cx, how, &given, "request_not_supported", "request object not supported").await;
    }
    if request_uri.is_some() {
        if given.single("client_id").is_none_or(str::is_empty) {
            return refused(cx, how, &given, "invalid_request", "client_id is required").await;
        }
        return refused(cx, how, &given, "request_uri_not_supported", "request_uri not supported").await;
    }
    let mut params = match query::checked(&given) {
        Ok(params) => params,
        Err(wrong) => return refused(cx, how, &given, wrong.error, &wrong.description).await,
    };
    if params.get("response_type").is_none_or(str::is_empty) {
        return refused(cx, how, &params, "invalid_request", "response_type is required").await;
    }
    let prompt: Vec<String> = prompts(&params).into_iter().map(str::to_owned).collect();
    let has = |name: &str| prompt.iter().any(|p| p == name);
    let none = has("none");
    let own = |cx: &Cx, error: &str, why: &str| go(cx, how, own_error(&cx.app, error, why));
    if has("select_account") {
        return own(cx, "unsupported_prompt_select_account", "unsupported prompt type");
    }
    let client_id = params.get("client_id").unwrap_or_default().to_owned();
    let Some(client) = client::get(&cx.app, &client_id).await? else {
        return own(cx, "invalid_client", "client not found");
    };
    if client.disabled {
        return own(cx, "client_disabled", "client is disabled");
    }
    if !client.allows("authorization_code") {
        return own(cx, "unauthorized_client", "client is not authorized to use the authorization_code grant");
    }
    let redirect = params.get("redirect_uri").unwrap_or_default().to_owned();
    if redirect.is_empty() {
        return own(cx, "invalid_redirect", "redirect_uri is required");
    }
    if !transport_allowed(&redirect, client.is_web()) {
        let why = "Redirect URI must use HTTPS (HTTP allowed only for loopback hosts)";
        return own(cx, "invalid_request", why);
    }
    if !registered(&client.redirect_uris, &redirect, client.is_web()) {
        return own(cx, "invalid_redirect", "invalid redirect uri");
    }
    let state = params.get("state").map(str::to_owned);
    let to_app =
        |cx: &Cx, error: &str, why: &str| go(cx, how, app_error(&cx.app, &redirect, error, why, state.as_deref()));
    let asked: Option<Vec<String>> = params
        .get("scope")
        .filter(|scope| !scope.is_empty())
        .map(|scope| scope.split(' ').filter(|s| !s.is_empty()).map(str::to_owned).collect())
        .or_else(|| params.get("scope").map(|_| Vec::new()));
    if let Some(asked) = &asked {
        let allowed: Vec<&str> = match &client.scopes {
            Some(scopes) => scopes.iter().map(String::as_str).collect(),
            None => SCOPES.to_vec(),
        };
        let unknown: Vec<&str> = asked.iter().map(String::as_str).filter(|s| !allowed.contains(s)).collect();
        if !unknown.is_empty() {
            let why = format!("The following scopes are invalid: {}", unknown.join(", "));
            return to_app(cx, "invalid_scope", &why);
        }
    }
    let scopes = match asked {
        Some(scopes) => scopes,
        None => {
            let all = client.scopes.clone().unwrap_or_else(|| SCOPES.map(str::to_owned).to_vec());
            params.set("scope", all.join(" "));
            all
        }
    };
    let openid = scopes.iter().any(|scope| scope == "openid");
    let claims = params.get("claims").map(str::to_owned);
    if claims.is_some() && !openid {
        let why = "openid scope must be requested when using the claims parameter";
        return to_app(cx, "invalid_request", why);
    }
    if openid && let Some(claims) = &claims {
        let Some(request) = query::claims_request(claims) else {
            return to_app(cx, "invalid_request", "claims must be a valid Claims request object");
        };
        // `canSatisfyEssentialAcrRequest` with the only level there is, "0".
        if let Some(acr) = request.get("id_token").and_then(|id| id.get("acr"))
            && acr.get("essential").and_then(Json::as_bool) == Some(true)
            && (acr.get("value").is_some_and(|v| v.as_str() != Some("0"))
                || acr
                    .get("values")
                    .and_then(Json::as_array)
                    .is_some_and(|all| !all.iter().any(|v| v.as_str() == Some("0"))))
        {
            return to_app(cx, "access_denied", "essential acr requirement cannot be met");
        }
    }
    let wanted_claims = userinfo_claims(claims.as_deref());
    let resources: Vec<String> = params.all("resource").into_iter().map(str::to_owned).collect();
    if !resources.is_empty() {
        let audience = super::userinfo_audience(&cx.app);
        if let Some(other) = resources.iter().find(|resource| **resource != audience) {
            let why = format!("requested resource {other} is not configured");
            return to_app(cx, "invalid_target", &why);
        }
    }
    let challenge = params.get("code_challenge").is_some_and(|v| !v.is_empty());
    let method = params.get("code_challenge_method").is_some_and(|v| !v.is_empty());
    let nonce = params.get("nonce").is_some_and(|v| !v.is_empty());
    let required = if client.auth_method.as_deref() == Some("none") {
        Some("pkce is required for public clients")
    } else if scopes.iter().any(|s| s == "offline_access") && !(openid && nonce) {
        Some("pkce or OIDC nonce is required when requesting offline_access scope")
    } else if client.require_pkce {
        Some("pkce is required for this client")
    } else {
        None
    };
    if let Some(why) = required
        && !(challenge && method)
    {
        return to_app(cx, "invalid_request", why);
    }
    if (challenge || method) && !(challenge && method) {
        let why = "code_challenge and code_challenge_method must both be provided";
        return to_app(cx, "invalid_request", why);
    }

    // `getSessionFromCtx`: the copy in the cookie will do.
    let signed = session::current(cx, false).await?;
    let max_age = params.get("max_age").map(js::number);
    let within = signed.as_ref().zip(max_age).is_some_and(|(signed, max)| {
        max != 0.0 && ((At::now().0 - signed.session.created_at.0) as f64) <= max * 1000.0
    });
    let sign_in = signed.is_none() || (max_age.is_some() && !within) || has("login") || has("create");
    let Some(signed) = signed.filter(|_| !sign_in) else {
        if none {
            return to_app(cx, "login_required", "authentication required");
        }
        return ask(cx, how, "/oauth/sign-in", &params);
    };
    if within {
        params.delete("max_age");
    }
    if has("consent") {
        return ask(cx, how, "/oauth/ask", &params);
    }
    if !client.skip_consent {
        let consent = find_consent(&cx.app, &client.client_id, &signed.user.id).await?;
        let covered = consent.is_some_and(|consent| {
            scopes.iter().all(|scope| consent.scopes.contains(scope))
                && wanted_claims.iter().all(|claim| consent.claims.contains(claim))
                && resources.iter().all(|resource| consent.resources.contains(resource))
        });
        if !covered {
            if none {
                return to_app(cx, "consent_required", "End-User consent is required");
            }
            return ask(cx, how, "/oauth/ask", &params);
        }
    }
    give_code(cx, how, Grant { params: &params, signed: &signed }).await
}

/// `GET` and `POST /oauth2/authorize`.
pub async fn authorize(cx: &mut Cx) -> Result<Reply, Stop> {
    ensure_apps(&cx.app).await?;
    // A `POST` carries the request in its form, where the last of two wins.
    let given = if cx.request.method == http::Method::POST {
        let fields = cx.request.body.as_ref().and_then(Json::as_object).unwrap_or_default();
        Params(fields.iter().filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_owned()))).collect())
    } else {
        Params(cx.request.query.clone()).grouped()
    };
    let how = How { json: asks_json(cx) };
    run(cx, given, how).await
}

/// `POST /oauth2/consent`.
pub async fn consent(cx: &mut Cx) -> Result<Reply, Stop> {
    ensure_apps(&cx.app).await?;
    let mut checks = wire::Checks::object(&cx.request)?;
    let accept = match cx.request.field("accept") {
        Some(Json::Bool(accept)) => *accept,
        other => {
            checks.expected("accept", "boolean", other);
            false
        }
    };
    let scope = checks.optional_string(&cx.request, "scope").map(str::to_owned);
    let accepted = match cx.request.field("claims") {
        None => None,
        Some(value) => {
            let written = match value {
                Json::String(text) => Some(text.clone()),
                Json::Object(_) => String::from_utf8(js::stringify(value)?).ok(),
                _ => None,
            };
            match written {
                Some(written) if query::claims_request(&written).is_some() => Some(written),
                Some(_) => {
                    checks.issue("claims", "claims must be a valid Claims request object");
                    None
                }
                None => {
                    checks.issue("claims", "Invalid input");
                    None
                }
            }
        }
    };
    checks.optional_string(&cx.request, "oauth_query");
    checks.done()?;
    session::required(cx).await?;
    let carried = carried(cx)?;
    let mut params = Params::read(&carried.query);
    let original: Vec<String> =
        params.get("scope").map(|s| s.split(' ').map(str::to_owned).collect()).unwrap_or_default();
    let original_claims = userinfo_claims(params.get("claims"));
    let Some(client_id) = params.get("client_id").filter(|id| !id.is_empty()).map(str::to_owned) else {
        return Err(bad(400, "client_id is required", "invalid_client"));
    };
    let asked: Option<Vec<String>> = scope.map(|s| s.split(' ').map(str::to_owned).collect());
    if let Some(asked) = &asked
        && !asked.iter().all(|scope| original.contains(scope))
    {
        return Err(bad(400, "Scope not originally requested", "invalid_request"));
    }
    let claims = match &accepted {
        Some(accepted) => userinfo_claims(Some(accepted)),
        None => original_claims.clone(),
    };
    if accepted.is_some() && !claims.iter().all(|claim| original_claims.contains(claim)) {
        return Err(bad(400, "Claim not originally requested", "invalid_request"));
    }
    let how = How { json: true };
    if !accept {
        let redirect = params.get("redirect_uri").map(str::to_owned);
        let url = if trusted_redirect(&cx.app, Some(&client_id), redirect.as_deref()).await? {
            let redirect = redirect.unwrap_or_default();
            app_error(&cx.app, &redirect, "access_denied", "User denied access", params.get("state"))
        } else {
            own_error(&cx.app, "access_denied", "User denied access")
        };
        return wire::ok(&object([("redirect", Some(Json::Bool(true))), ("url", Some(text(url)))]));
    }
    let signed = session::required(cx).await?;
    let login = prompts(&params).contains(&"login");
    let satisfied = login && carried.signed_at.is_some_and(|at| signed.session.created_at >= at);
    if login && !satisfied {
        let again = params.grouped();
        return run(cx, again, how).await;
    }
    let scopes = asked.clone().unwrap_or(original);
    let now = At((At::now().0 / 1000) * 1000);
    let resources: Vec<String> = params.all("resource").into_iter().map(str::to_owned).collect();
    match find_consent(&cx.app, &client_id, &signed.user.id).await? {
        Some(known) => {
            // A field without a value is left as it was.
            let sql = r#"update oauth_consent set resources = coalesce(nullif($2::text[], '{}'), resources),
                scopes = $3, "requestedUserInfoClaims" = $4, "updatedAt" = $5 where id = $1"#;
            let args: [&dyn Arg; 5] = [&known.id, &resources, &scopes, &claims, &now];
            cx.db.all("auth.oauth.consent.update", sql, &args).await?;
        }
        None => {
            let sql = r#"insert into oauth_consent (id, "clientId", "userId", resources, scopes,
                "requestedUserInfoClaims", "createdAt", "updatedAt")
                values ($1, $2, $3, nullif($4::text[], '{}'), $5, $6, $7, $7)"#;
            let args: [&dyn Arg; 7] =
                [&session::random_id(32), &client_id, &signed.user.id, &resources, &scopes, &claims, &now];
            cx.db.all("auth.oauth.consent.create", sql, &args).await?;
        }
    }
    if asked.is_some() {
        params.set("scope", scopes.join(" "));
    }
    if accepted.is_some() {
        match filtered_claims(params.get("claims"), &claims)? {
            Some(claims) => params.set("claims", claims),
            None => params.delete("claims"),
        }
    }
    params.remove_prompt("consent");
    if satisfied {
        params.remove_prompt("login");
        params.delete("max_age");
    }
    let again = params.grouped();
    run(cx, again, how).await
}

/// `filterClaimsRequestUserInfoClaims`.
fn filtered_claims(value: Option<&str>, allowed: &[String]) -> Result<Option<String>, Stop> {
    let Some(Json::Object(mut fields)) = value.and_then(query::claims_request) else { return Ok(None) };
    let kept: Vec<(String, Json)> = fields
        .iter()
        .find(|(name, _)| name == "userinfo")
        .and_then(|(_, value)| value.as_object())
        .unwrap_or_default()
        .iter()
        .filter(|(name, _)| allowed.contains(name))
        .cloned()
        .collect();
    if kept.is_empty() {
        fields.retain(|(name, _)| name != "userinfo");
    } else {
        match fields.iter_mut().find(|(name, _)| name == "userinfo") {
            Some(field) => field.1 = Json::Object(kept),
            None => fields.push(("userinfo".to_owned(), Json::Object(kept))),
        }
    }
    if fields.is_empty() {
        return Ok(None);
    }
    Ok(String::from_utf8(js::stringify(&Json::Object(fields))?).ok())
}

/// `POST /oauth2/continue`.
pub async fn resume_continue(cx: &mut Cx) -> Result<Reply, Stop> {
    ensure_apps(&cx.app).await?;
    let mut checks = wire::Checks::object(&cx.request)?;
    let selected = checks.optional_bool(&cx.request, "selected");
    let created = checks.optional_bool(&cx.request, "created");
    let post_login = checks.optional_bool(&cx.request, "postLogin");
    checks.optional_string(&cx.request, "oauth_query");
    checks.done()?;
    session::required(cx).await?;
    let prompt = if selected == Some(true) {
        Some("select_account")
    } else if created == Some(true) {
        Some("create")
    } else if post_login == Some(true) {
        None
    } else {
        return Err(bad(400, "Missing parameters", "invalid_request"));
    };
    let mut params = Params::read(&carried(cx)?.query);
    if let Some(prompt) = prompt {
        params.remove_prompt(prompt);
    }
    let how = How { json: true };
    let again = params.grouped();
    run(cx, again, how).await
}
