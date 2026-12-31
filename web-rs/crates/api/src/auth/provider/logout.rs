//! `/oauth2/end-session`: an app asks to sign the browser out (`logout.ts`). Without a token that proves it may, the
//! member is asked on a page of the provider's own.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use bytes::Bytes;
use http::{HeaderMap, HeaderValue, StatusCode, header};

use super::authorize::transport_allowed;
use super::client::{self, Client};
use super::jwt;
use super::query;
use super::{bad_reversed, ensure_apps, found, issuer, no_store, object, text};
use crate::auth::session::{self, Session};
use crate::auth::wire::{self, Cx, Stop};
use crate::js::{self, At, Json};
use crate::reply::Reply;

/// The cookie the confirmation waits in, after the session cookie's name.
const COOKIE: &str = "session_token.oauth_logout_confirmation";
const COOKIE_SECONDS: i64 = 300;

/// What was asked, of the query and the body together.
#[derive(Default)]
struct Asked {
    hint: Option<String>,
    client_id: Option<String>,
    redirect: Option<String>,
    state: Option<String>,
}

fn wrong(description: &str) -> Stop {
    bad_reversed(400, "invalid_request", description)
}

/// `rpInitiatedLogoutRequestSchema` for the body and then the query.
fn asked(cx: &Cx) -> Result<Asked, Stop> {
    let mut asked = Asked::default();
    let body = match cx.request.body.as_ref() {
        None => Vec::new(),
        Some(Json::Object(fields)) => fields.clone(),
        Some(other) => {
            let kind = wire::type_of(Some(other));
            return Err(wrong(&format!("Invalid input: expected object, received {kind}")));
        }
    };
    let names = ["id_token_hint", "client_id", "post_logout_redirect_uri", "state"];
    let mut values: [Option<String>; 4] = Default::default();
    for (at, name) in names.iter().enumerate() {
        if let Some((_, value)) = body.iter().find(|(known, _)| known == name) {
            let text = value.as_str().ok_or_else(|| wrong(&format!("{name} must be a string")))?;
            values[at] = Some(text.to_owned());
        }
    }
    let mut queried: [Option<String>; 4] = Default::default();
    for (at, name) in names.iter().enumerate() {
        match cx.request.queries(name) {
            0 => {}
            1 => queried[at] = cx.request.query(name).map(str::to_owned),
            _ => return Err(wrong(&format!("{name} must not appear more than once"))),
        }
    }
    for set in [&mut values, &mut queried] {
        if let Some(uri) = &set[2] {
            let checked = query::redirect_uri(uri).map_err(|why| wrong(&format!("post_logout_redirect_uri: {why}")))?;
            set[2] = Some(checked);
        }
    }
    // `{ ...query, ...body }`.
    let [hint, client_id, redirect, state] = values;
    let [query_hint, query_client, query_redirect, query_state] = queried;
    asked.hint = hint.or(query_hint);
    asked.client_id = client_id.or(query_client);
    asked.redirect = redirect.or(query_redirect);
    asked.state = state.or(query_state);
    Ok(asked)
}

/// `isBrowserNavigation`.
fn navigation(cx: &Cx) -> bool {
    let mode = cx.request.header("sec-fetch-mode");
    if mode.as_deref() == Some("cors") {
        return false;
    }
    let accept = cx.request.header("accept").unwrap_or_default();
    mode.as_deref() == Some("navigate") || accept.contains("text/html") || accept.contains("application/xhtml+xml")
}

fn escape(value: &str) -> String {
    value.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

/// `logoutPage`: it has headers of its own.
fn page(title: &str, body: &str, status: u16, form: bool) -> Reply {
    let html = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{}</title></head><body>{body}</body></html>",
        escape(title)
    );
    let policy = if form {
        "default-src 'none'; base-uri 'none'; frame-ancestors 'none'"
    } else {
        "default-src 'none'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'"
    };
    let mut headers = HeaderMap::new();
    for (name, value) in [
        (header::CACHE_CONTROL, "no-store"),
        (header::CONTENT_SECURITY_POLICY, policy),
        (header::CONTENT_TYPE, "text/html; charset=utf-8"),
        (header::PRAGMA, "no-cache"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    Reply { status, headers, body: Bytes::from(html) }
}

fn success(invalid: bool) -> Reply {
    let text =
        if invalid { "Logged out. The requested post-logout redirect was not registered." } else { "Logged out." };
    let body = format!("<main><p data-oidc-logout-state=\"logged-out\">{}</p></main>", escape(text));
    page("Logged out", &body, 200, false)
}

/// `logoutProtocolError`: a page for a browser, JSON for the rest.
fn failed(cx: &Cx, status: u16, error: &str, description: &str) -> Result<Reply, Stop> {
    if navigation(cx) {
        let body = format!(
            "<main><h1>Logout error</h1><p data-oidc-logout-state=\"error\">{}</p></main>",
            escape(description)
        );
        return Ok(page("Logout error", &body, status, false));
    }
    Err(bad_reversed(status, error, description))
}

fn cookie_line(cx: &Cx, value: &str, max_age: i64) -> String {
    let path = url::Url::parse(&format!("{}/oauth2/end-session/confirm", cx.app.auth.base()))
        .map_or_else(|_| "/oauth2/end-session/confirm".to_owned(), |url| url.path().to_owned());
    let secure = if cx.app.auth.secure { "; Secure" } else { "" };
    format!("{}; Max-Age={max_age}; Path={path}; HttpOnly{secure}; SameSite=Lax", js::encode_component(value))
}

/// Where the browser goes once it is signed out, if the app's address is one it may name.
#[derive(Default)]
struct Onward {
    uri: Option<String>,
    invalid: bool,
}

/// `getRegisteredLogoutRedirect`.
fn onward(client: &Client, requested: Option<&str>, state: Option<&str>) -> Onward {
    let Some(requested) = requested.filter(|uri| !uri.is_empty()) else { return Onward::default() };
    if !client.post_logout_redirect_uris.iter().any(|known| known == requested) {
        return Onward { uri: None, invalid: true };
    }
    let Some(state) = state.filter(|state| !state.is_empty()) else {
        return Onward { uri: Some(requested.to_owned()), invalid: false };
    };
    let Ok(mut url) = url::Url::parse(requested) else { return Onward { uri: None, invalid: true } };
    let mut params = query::Params::read(url.query().unwrap_or_default());
    params.set("state", state);
    url.set_query(Some(&params.write()));
    Onward { uri: Some(url.to_string()), invalid: false }
}

/// What the confirmation must remember (`getLogoutConfirmationContext`).
fn remembered(client: &Client, asked: &Asked) -> Vec<(String, Json)> {
    let Some(redirect) = asked.redirect.as_deref().filter(|uri| !uri.is_empty()) else { return Vec::new() };
    if onward(client, Some(redirect), asked.state.as_deref()).invalid {
        return vec![("redirectInvalid".to_owned(), Json::Bool(true))];
    }
    let mut kept = vec![
        ("clientId".to_owned(), text(client.client_id.clone())),
        ("postLogoutRedirectUri".to_owned(), text(redirect)),
    ];
    if let Some(state) = &asked.state {
        kept.push(("state".to_owned(), text(state.clone())));
    }
    kept
}

/// `confirmationRequired`: the page that asks, with a signed cookie that says what was asked.
fn confirm_first(cx: &mut Cx, current: Option<&Session>, context: Vec<(String, Json)>) -> Result<Reply, Stop> {
    if !navigation(cx) {
        let why = if current.is_some() {
            "User confirmation is required to complete logout"
        } else {
            "No active session is available for logout"
        };
        return failed(cx, 400, "invalid_request", why);
    }
    let mut state: Vec<(String, Json)> = Vec::new();
    if let Some(session) = current {
        state.push(("sessionId".to_owned(), text(session.id.clone())));
    }
    state.extend(context);
    state.push(("expiresAt".to_owned(), Json::Number((At::now().0 + COOKIE_SECONDS * 1000) as f64)));
    let state = String::from_utf8(js::stringify(&Json::Object(state))?).unwrap_or_default();
    let signed = format!("{state}.{}", cx.app.keys.signature(&state));
    let line = cookie_line(cx, &signed, COOKIE_SECONDS);
    let name = cx.cookie_name(COOKIE);
    cx.jar.put(&name, line);
    let action = format!("{}/oauth2/end-session/confirm", cx.app.auth.base());
    let body = format!(
        "<main><h1>Confirm logout</h1><p>Do you want to log out of this account?</p>\
         <form method=\"post\" data-oidc-logout-confirmation action=\"{}\">\
         <button type=\"submit\" name=\"action\" value=\"confirm\">Confirm logout</button></form></main>",
        escape(&action)
    );
    Ok(page("Confirm logout", &body, 200, true))
}

fn forget(cx: &mut Cx) {
    let line = cookie_line(cx, "", 0);
    let name = cx.cookie_name(COOKIE);
    cx.jar.put(&name, line);
}

/// `getCurrentBrowserSession`: of the cookie's token, whether it is over or not.
async fn current(cx: &Cx) -> Result<Option<Session>, Stop> {
    let Some(token) = cx.signed_cookie("session_token").filter(|token| !token.is_empty()) else { return Ok(None) };
    Ok(session::find(&cx.app, &token).await?.map(|(session, _)| session))
}

/// The claims of an `id_token_hint` of ours for this app. Its time is not looked at.
async fn hinted(cx: &Cx, hint: &str, client: &Client) -> Result<Option<Json>, Stop> {
    let Some(claims) = jwt::verified(&cx.app, hint).await?.and_then(|payload| Json::parse(&payload)) else {
        return Ok(None);
    };
    let ours = [issuer(&cx.app), cx.app.auth.base()];
    let named = |name: &str| claims.get(name).and_then(Json::as_str).filter(|value| !value.is_empty());
    let audience = match claims.get("aud") {
        Some(Json::Array(all)) => all.iter().any(|one| one.as_str() == Some(client.client_id.as_str())),
        one => one.and_then(Json::as_str) == Some(client.client_id.as_str()),
    };
    let good = named("iss").is_some_and(|iss| ours.iter().any(|one| one == iss))
        && audience
        && named("sid").is_some()
        && named("sub").is_some();
    Ok(good.then_some(claims))
}

/// Which app a hint names, before it is verified (`getHintClientId`).
fn named_by(hint: &str) -> Option<String> {
    let payload = URL_SAFE_NO_PAD.decode(hint.split('.').nth(1)?).ok()?;
    let claims = Json::parse(&payload)?;
    let text = |value: Option<&Json>| value.and_then(Json::as_str).filter(|v| !v.is_empty()).map(str::to_owned);
    text(claims.get("aud")).or_else(|| text(claims.get("azp"))).or_else(|| match claims.get("aud")?.as_array()? {
        [one] => one.as_str().map(str::to_owned),
        _ => None,
    })
}

async fn end(cx: &mut Cx) -> Result<Reply, Stop> {
    let asked = asked(cx)?;
    no_store(cx);
    if let Some(redirect) = asked.redirect.as_deref().filter(|uri| !uri.is_empty())
        && !transport_allowed(redirect, true)
    {
        let why = "Redirect URI must use HTTPS (HTTP allowed only for loopback hosts)";
        return failed(cx, 400, "invalid_request", why);
    }
    let current = current(cx).await?;
    let named = asked.client_id.clone().filter(|id| !id.is_empty());
    let barred = "The client is not allowed to initiate logout";
    let Some(hint) = asked.hint.clone() else {
        let mut context = Vec::new();
        if let Some(client_id) = &named {
            let Some(client) = client::get(&cx.app, client_id).await? else {
                return failed(cx, 400, "invalid_client", "The logout client does not exist");
            };
            if client.disabled {
                return failed(cx, 400, "invalid_client", "The logout client is disabled");
            }
            if !client.enable_end_session {
                return failed(cx, 401, "invalid_client", barred);
            }
            context = remembered(&client, &asked);
        }
        return confirm_first(cx, current.as_ref(), context);
    };
    let client = match named.clone().or_else(|| named_by(&hint)) {
        Some(client_id) => client::get(&cx.app, &client_id).await?,
        None => None,
    };
    let Some(client) = client else {
        if current.is_some() && navigation(cx) {
            return confirm_first(cx, current.as_ref(), Vec::new());
        }
        return failed(cx, 400, "invalid_client", "The logout client does not exist");
    };
    if client.disabled {
        return failed(cx, 400, "invalid_client", "The logout client is disabled");
    }
    if !client.enable_end_session {
        return failed(cx, 401, "invalid_client", barred);
    }
    let Some(claims) = hinted(cx, &hint, &client).await? else {
        if current.is_some() && navigation(cx) {
            let context = if named.is_some() { remembered(&client, &asked) } else { Vec::new() };
            return confirm_first(cx, current.as_ref(), context);
        }
        return failed(cx, 401, "invalid_token", "The id_token_hint is invalid");
    };
    let session_id = claims.get("sid").and_then(Json::as_str).unwrap_or_default();
    let matches = current.as_ref().is_some_and(|session| session.id == session_id);
    if current.is_some() && !matches {
        let context = remembered(&client, &asked);
        return confirm_first(cx, current.as_ref(), context);
    }
    let sql = "select token from session where id = $1";
    let token: Option<String> = match cx.db.one("auth.oauth.hinted", sql, &[&session_id]).await? {
        Some(row) => Some(row.try_get(0)?),
        None => current.as_ref().filter(|_| matches).map(|session| session.token.clone()),
    };
    let onward = onward(&client, asked.redirect.as_deref(), asked.state.as_deref());
    if let Some(token) = token {
        session::delete(&cx.app, &token).await?;
    }
    if matches {
        session::delete_cookies(cx);
    }
    forget(cx);
    finish(cx, onward)
}

/// The end of a logout that was done: on to the app, a page, or nothing.
fn finish(cx: &Cx, onward: Onward) -> Result<Reply, Stop> {
    if let Some(uri) = onward.uri {
        return redirect_or_json(cx, &uri);
    }
    if navigation(cx) {
        return Ok(success(onward.invalid));
    }
    Ok(wire::bare(200, Bytes::from_static(b"null")))
}

/// `handleRedirect`.
fn redirect_or_json(cx: &Cx, url: &str) -> Result<Reply, Stop> {
    let fetched = cx.request.header("sec-fetch-mode").as_deref() == Some("cors");
    if fetched || super::authorize::asks_json(cx) {
        return wire::ok(&object([("redirect", Some(Json::Bool(true))), ("url", Some(text(url)))]));
    }
    Ok(found(url))
}

pub async fn end_session(cx: &mut Cx) -> Result<Reply, Stop> {
    ensure_apps(&cx.app).await?;
    end(cx).await
}

/// `completeConfirmedLogout`: the member pressed the button. The signed cookie alone says what was asked.
pub async fn confirm(cx: &mut Cx) -> Result<Reply, Stop> {
    ensure_apps(&cx.app).await?;
    let action = cx.request.field("action").and_then(Json::as_str);
    if action != Some("confirm") {
        let why = match cx.request.body.as_ref() {
            Some(Json::Object(_)) if action.is_none() => "action is required".to_owned(),
            Some(Json::Object(_)) => "action must be one of: confirm".to_owned(),
            other => format!("Invalid input: expected object, received {}", wire::type_of(other)),
        };
        return Err(wrong(&why));
    }
    no_store(cx);
    let invalid = "The logout confirmation is invalid or expired";
    let state = cx
        .signed_cookie(COOKIE)
        .and_then(|value| Json::parse(value.as_bytes()))
        .filter(|state| state.get("expiresAt").and_then(Json::as_f64).is_some_and(|end| end > At::now().0 as f64));
    let current = current(cx).await?;
    let Some(state) = state else { return failed(cx, 400, "invalid_request", invalid) };
    let named = |name: &str| state.get(name).and_then(Json::as_str).filter(|value| !value.is_empty());
    // `getConfirmedLogoutRedirect`.
    let next = if state.get("redirectInvalid").and_then(Json::as_bool) == Some(true) {
        Onward { uri: None, invalid: true }
    } else if let (Some(client_id), Some(uri)) = (named("clientId"), named("postLogoutRedirectUri")) {
        match client::get(&cx.app, client_id).await? {
            Some(client) if transport_allowed(uri, true) && !client.disabled && client.enable_end_session => {
                onward(&client, Some(uri), named("state"))
            }
            _ => Onward { uri: None, invalid: true },
        }
    } else {
        Onward::default()
    };
    let Some(session) = current else {
        forget(cx);
        if let Some(uri) = &next.uri {
            return redirect_or_json(cx, uri);
        }
        if navigation(cx) {
            return Ok(success(next.invalid));
        }
        return failed(cx, 400, "invalid_request", "No active session is available for logout");
    };
    if named("sessionId").is_some_and(|id| id != session.id) {
        return failed(cx, 400, "invalid_request", invalid);
    }
    session::delete(&cx.app, &session.token).await?;
    session::delete_cookies(cx);
    forget(cx);
    finish(cx, next)
}
