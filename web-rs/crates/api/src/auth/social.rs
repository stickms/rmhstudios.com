//! Sign-in through other sites: Discord and GitHub (OAuth 2), Steam (OpenID 2), and the accounts a member has of them
//! (`api/routes/{sign-in,callback,account}.mjs` of Better Auth, `lib/auth/steam.server.ts`).
//!
//! The callbacks are not marked ready: they sign somebody in and connect accounts, and what tells the member of that
//! (`effects`) and what lifts a deletion's hold (`hooks::cancel_deletion`) are not written yet. So is `/unlink-account`
//! not. The states their first halves make are Node's to the byte, so Node's callback takes them.

mod link;
mod providers;
mod state;
mod steam;
#[cfg(test)]
mod tests;

use serde::Serialize;

use super::effects::{self, Change};
use super::session::{self, Signed};
use super::wire::{self, Checks, Cx, Stop, answer, invalid, ok, redirect, refused};
use super::{Config, Route, hooks, route, secrets};
use crate::App;
use crate::js::{At, Json};
use crate::reply::Reply;
use providers::{Provider, Tokens};

pub fn routes() -> Vec<Route> {
    vec![
        route!(POST, "/sign-in/social", sign_in).ready(),
        route!(POST, "/link-social", link_social).ready(),
        route!(GET, "/callback/:id", callback).sends(),
        // Only the turn into a GET.
        route!(POST, "/callback/:id", callback_post).form().ready(),
        route!(GET, "/list-accounts", list_accounts).ready(),
        route!(POST, "/unlink-account", unlink_account),
        route!(POST, "/get-access-token", get_access_token).ready(),
        route!(POST, "/refresh-token", refresh_token).ready(),
        route!(GET, "/account-info", account_info).ready(),
        route!(POST, "/sign-in/steam", steam::sign_in).ready(),
        route!(POST, "/link/steam", steam::link).ready(),
        route!(GET, "/steam/callback", steam::callback).sends(),
    ]
}

/// Whether this server can do what Node does on a path of this file, with what the environment switches on.
pub fn ours(config: &Config, path: &str) -> bool {
    let set = |name: &str| std::env::var(name).is_ok_and(|value| !value.is_empty());
    // Discord and GitHub are ported. Where another is on, or one of the two has no credentials, Node answers.
    let providers = config.discord.is_some()
        && config.github.is_some()
        && !["TWITCH", "MICROSOFT", "GITLAB", "X"]
            .iter()
            .any(|name| set(&format!("{name}_CLIENT_ID")) && set(&format!("{name}_CLIENT_SECRET")));
    // The Stripe plugin makes a customer for every new member, which Rust does not.
    let stripe = std::env::var("STRIPE_SECRET_KEY").is_ok_and(|key| !key.is_empty() && key != "sk_unconfigured");
    match path {
        "/callback/:id" => providers && !stripe,
        "/steam/callback" => !stripe,
        "/sign-in/social" | "/link-social" | "/get-access-token" | "/refresh-token" | "/account-info" => providers,
        _ => true,
    }
}

/* ── What a body holds ──────────────────────────────────────────────────── */

const RESERVED_PARAMS: [&str; 8] =
    ["state", "client_id", "redirect_uri", "response_type", "code_challenge", "code_challenge_method", "nonce", "scope"];

/// What the two ways of starting a connection ask for.
#[derive(Default)]
struct Start {
    callback_url: Option<String>,
    new_user_url: Option<String>,
    error_url: Option<String>,
    provider: String,
    disable_redirect: bool,
    id_token: bool,
    scopes: Vec<String>,
    request_sign_up: Option<bool>,
    login_hint: Option<String>,
    params: Vec<(String, String)>,
    additional: Vec<(String, Json)>,
}

fn optional_text(checks: &mut Checks, from: Option<&Json>, name: &str) -> Option<String> {
    let value = from?;
    if value.as_str().is_none() {
        checks.expected(name, "string", Some(value));
    }
    value.as_str().map(str::to_owned)
}

/// `idToken`. Neither provider takes one, so it is only checked for its shape.
fn id_token(checks: &mut Checks, value: &Json, sign_in: bool) {
    if value.as_object().is_none() {
        return checks.expected("idToken", "object", Some(value));
    }
    let token = value.get("token");
    if token.and_then(Json::as_str).is_none() {
        checks.expected("idToken.token", "string", token);
    }
    for name in ["nonce", "accessToken", "refreshToken"] {
        optional_text(checks, value.get(name), &format!("idToken.{name}"));
    }
    if !sign_in {
        return;
    }
    if let Some(expires) = value.get("expiresAt")
        && expires.as_f64().is_none_or(|at| !at.is_finite())
    {
        checks.expected("idToken.expiresAt", "number", Some(expires));
    }
    let Some(user) = value.get("user") else { return };
    if user.as_object().is_none() {
        return checks.expected("idToken.user", "object", Some(user));
    }
    if let Some(name) = user.get("name") {
        if name.as_object().is_none() {
            checks.expected("idToken.user.name", "object", Some(name));
        } else {
            optional_text(checks, name.get("firstName"), "idToken.user.name.firstName");
            optional_text(checks, name.get("lastName"), "idToken.user.name.lastName");
        }
    }
    optional_text(checks, user.get("email"), "idToken.user.email");
}

fn scopes(checks: &mut Checks, value: Option<&Json>) -> Vec<String> {
    let Some(value) = value else { return Vec::new() };
    let Some(items) = value.as_array() else {
        checks.expected("scopes", "array", Some(value));
        return Vec::new();
    };
    for (at, item) in items.iter().enumerate() {
        if item.as_str().is_none() {
            checks.expected(&format!("scopes.{at}"), "string", Some(item));
        }
    }
    items.iter().filter_map(Json::as_str).map(str::to_owned).collect()
}

fn additional_params(checks: &mut Checks, value: Option<&Json>) -> Vec<(String, String)> {
    let Some(value) = value else { return Vec::new() };
    let Some(fields) = value.as_object() else {
        checks.expected("additionalParams", "record", Some(value));
        return Vec::new();
    };
    let mut all_text = true;
    for (name, field) in fields {
        if field.as_str().is_none() {
            all_text = false;
            checks.expected(&format!("additionalParams.{name}"), "string", Some(field));
        }
    }
    if all_text && fields.iter().any(|(name, _)| RESERVED_PARAMS.contains(&name.as_str())) {
        let text =
            format!("additionalParams cannot include reserved OAuth parameters: {}", RESERVED_PARAMS.join(", "));
        checks.issue("additionalParams", &text);
    }
    fields.iter().filter_map(|(name, field)| Some((name.clone(), field.as_str()?.to_owned()))).collect()
}

/// `socialSignInBodySchema` and the body of `/link-social`: the fields in the order of each, which is the order of what
/// is wrong with them.
fn start_body(cx: &Cx, sign_in: bool) -> Result<Start, Stop> {
    const SIGN_IN: [&str; 11] = [
        "callbackURL",
        "newUserCallbackURL",
        "errorCallbackURL",
        "provider",
        "disableRedirect",
        "idToken",
        "scopes",
        "requestSignUp",
        "loginHint",
        "additionalParams",
        "additionalData",
    ];
    const LINK: [&str; 10] = [
        "callbackURL",
        "provider",
        "idToken",
        "requestSignUp",
        "scopes",
        "errorCallbackURL",
        "disableRedirect",
        "loginHint",
        "additionalParams",
        "additionalData",
    ];
    let request = &cx.request;
    let mut checks = Checks::object(request)?;
    let mut start = Start::default();
    let order: &[&str] = if sign_in { &SIGN_IN } else { &LINK };
    for &name in order {
        let value = request.field(name);
        match name {
            "callbackURL" => start.callback_url = optional_text(&mut checks, value, name),
            "newUserCallbackURL" => start.new_user_url = optional_text(&mut checks, value, name),
            "errorCallbackURL" => start.error_url = optional_text(&mut checks, value, name),
            "provider" => match value.and_then(Json::as_str) {
                Some(provider) => start.provider = provider.to_owned(),
                None => checks.issue(name, "Invalid input"),
            },
            "disableRedirect" => start.disable_redirect = checks.optional_bool(request, name) == Some(true),
            "requestSignUp" => start.request_sign_up = checks.optional_bool(request, name),
            "idToken" => {
                if let Some(value) = value {
                    start.id_token = true;
                    id_token(&mut checks, value, sign_in);
                }
            }
            "scopes" => start.scopes = scopes(&mut checks, value),
            "loginHint" => start.login_hint = optional_text(&mut checks, value, name),
            "additionalParams" => start.params = additional_params(&mut checks, value),
            _ => match value {
                Some(Json::Object(fields)) => start.additional = fields.clone(),
                Some(other) => checks.expected(name, "record", Some(other)),
                None => {}
            },
        }
    }
    checks.done()?;
    Ok(start)
}

fn provider_of(cx: &Cx, id: &str) -> Result<Provider, Stop> {
    Provider::of(&cx.app.auth, id).ok_or_else(|| refused(404, "PROVIDER_NOT_FOUND", "Provider not found"))
}

fn no_id_token() -> Stop {
    refused(404, "ID_TOKEN_NOT_SUPPORTED", "id_token not supported")
}

#[derive(Serialize)]
struct Url<'a> {
    url: &'a str,
    redirect: bool,
}

/// The state is kept, and the browser is told where to go with it.
async fn send_off(
    cx: &mut Cx,
    provider: &Provider,
    start: Start,
    link: Option<Json>,
    context: Option<Json>,
) -> Result<Reply, Stop> {
    let made = state::Make {
        additional: &start.additional,
        callback_url: start.callback_url.as_deref(),
        error_url: start.error_url.as_deref(),
        new_user_url: start.new_user_url.as_deref(),
        request_sign_up: start.request_sign_up,
        link,
        context,
    };
    let (state, verifier) = state::generate(cx, made).await?;
    let url = provider.authorize(&providers::Authorize {
        state: &state,
        verifier: &verifier,
        redirect_uri: &provider.redirect_uri(&cx.app.auth),
        scopes: &start.scopes,
        login_hint: start.login_hint.as_deref(),
        params: &start.params,
    });
    let mut reply = ok(&Url { url: &url, redirect: !start.disable_redirect })?;
    if !start.disable_redirect {
        reply = reply.header(http::header::LOCATION, &url);
    }
    Ok(reply)
}

async fn sign_in(cx: &mut Cx) -> Result<Reply, Stop> {
    let context = state::oauth_query(cx)?;
    let start = start_body(cx, true)?;
    let provider = provider_of(cx, &start.provider)?;
    if start.id_token {
        return Err(no_id_token());
    }
    send_off(cx, &provider, start, None, context).await
}

async fn link_social(cx: &mut Cx) -> Result<Reply, Stop> {
    state::oauth_query(cx)?;
    let mut start = start_body(cx, false)?;
    start.new_user_url = None;
    let signed = session::required_from_row(cx).await?;
    let provider = provider_of(cx, &start.provider)?;
    if start.id_token {
        return Err(no_id_token());
    }
    let link = state::link_of(cx, &signed, true)?;
    send_off(cx, &provider, start, Some(link), None).await
}

/* ── The way back ───────────────────────────────────────────────────────── */

const CALLBACK_FIELDS: [&str; 7] = ["code", "error", "device_id", "error_description", "state", "user", "iss"];

/// A query or a body where `CALLBACK_FIELDS` must each be one text.
fn repeated(cx: &Cx, names: &[&str]) -> Result<(), Stop> {
    let issues: Vec<(String, String)> = names
        .iter()
        .filter(|name| cx.request.queries(name) > 1)
        .map(|name| (format!("query.{name}"), "Invalid input: expected string, received array".to_owned()))
        .collect();
    if issues.is_empty() { Ok(()) } else { Err(invalid(&issues)) }
}

async fn callback_post(cx: &mut Cx) -> Result<Reply, Stop> {
    state::oauth_query(cx)?;
    if cx.request.body.is_some() {
        let mut checks = Checks::object(&cx.request)?;
        for name in CALLBACK_FIELDS {
            checks.optional_string(&cx.request, name);
        }
        checks.done()?;
    }
    repeated(cx, &CALLBACK_FIELDS)?;
    let mut params = url::form_urlencoded::Serializer::new(String::new());
    for name in CALLBACK_FIELDS {
        if let Some(value) = cx.request.query(name).or_else(|| cx.request.text(name)) {
            params.append_pair(name, value);
        }
    }
    let url = format!("{}/callback/{}?{}", cx.app.auth.base(), cx.request.param("id"), params.finish());
    Ok(redirect(&url))
}

async fn callback(cx: &mut Cx) -> Result<Reply, Stop> {
    repeated(cx, &CALLBACK_FIELDS)?;
    let given = |name: &str| cx.request.query(name).filter(|value| !value.is_empty()).map(str::to_owned);
    let (code, error, description) = (given("code"), given("error"), given("error_description"));
    let Some(value) = given("state") else {
        return Ok(redirect(&state::with_error(&state::error_page(&cx.app.auth), "state_not_found", None)));
    };
    let state = state::parse(cx, &value).await?;
    let failed = |code: &str, why: Option<&str>| Ok(redirect(&state::with_error(&state.error_url, code, why)));
    if let Some(error) = error {
        return failed(&error, description.as_deref());
    }
    let Some(code) = code else { return failed("no_code", None) };
    let Some(provider) = Provider::of(&cx.app.auth, cx.request.param("id")) else {
        return failed("oauth_provider_not_found", None);
    };
    let tokens = match provider.exchange(&code, &state.code_verifier, &provider.redirect_uri(&cx.app.auth)).await {
        Ok(tokens) => tokens,
        Err(why) => {
            eprintln!("[auth] could not exchange a code: {why:?}");
            return failed("invalid_code", None);
        }
    };
    let info = match provider.user_info(tokens.access.as_deref()).await {
        Ok(Some(info)) => info,
        Ok(None) => return failed("unable_to_get_user_info", None),
        Err(why) => return Err(Stop::Broke(why)),
    };
    let Some(account_id) = info.id.clone() else { return failed("unable_to_get_user_info", None) };
    if state.callback_url.is_empty() {
        return failed("no_callback_url", None);
    }
    let account = link::Account { provider: provider.id, account_id, tokens };
    if let Some(link) = &state.link {
        return match link::connect(cx, link, &info, &account).await? {
            Ok(()) => Ok(redirect(&state.callback_url)),
            Err(code) => failed(code, None),
        };
    }
    if info.email.as_deref().is_none_or(str::is_empty) {
        return failed("email_not_found", None);
    }
    match link::sign_in(cx, &info, &account, true).await? {
        Ok(done) => {
            session::set_cookies(cx, &done.session, &done.user, None)?;
            let to = done.registered.then_some(state.new_user_url.as_deref()).flatten().filter(|url| !url.is_empty());
            Ok(redirect(to.unwrap_or(&state.callback_url)))
        }
        Err(code) => failed(code, None),
    }
}

/* ── A member's accounts ────────────────────────────────────────────────── */

struct Stored {
    id: String,
    provider: String,
    account_id: String,
    user_id: String,
    access: Option<String>,
    refresh: Option<String>,
    id_token: Option<String>,
    access_until: Option<At>,
    refresh_until: Option<At>,
    scope: Option<String>,
    created_at: At,
    updated_at: At,
}

/// `findAccounts`.
async fn accounts(app: &App, user_id: &str) -> Result<Vec<Stored>, Stop> {
    let sql = r#"select id, "providerId", "accountId", "userId", "accessToken", "refreshToken", "idToken",
        "accessTokenExpiresAt", "refreshTokenExpiresAt", scope, "createdAt", "updatedAt"
        from account where "userId" = $1 limit 100"#;
    let rows = app.db.all("auth.account.list", sql, &[&user_id.to_owned()]).await?;
    rows.iter()
        .map(|row| {
            Ok(Stored {
                id: row.try_get(0)?,
                provider: row.try_get(1)?,
                account_id: row.try_get(2)?,
                user_id: row.try_get(3)?,
                access: row.try_get(4)?,
                refresh: row.try_get(5)?,
                id_token: row.try_get(6)?,
                access_until: row.try_get(7)?,
                refresh_until: row.try_get(8)?,
                scope: row.try_get(9)?,
                created_at: row.try_get(10)?,
                updated_at: row.try_get(11)?,
            })
        })
        .collect()
}

/// `parseStoredScopes`.
fn scopes_of(scope: Option<&str>) -> Vec<&str> {
    scope.unwrap_or_default().split(',').map(crate::js::trim).filter(|scope| !scope.is_empty()).collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listed<'a> {
    account_id: &'a str,
    provider_id: &'a str,
    user_id: &'a str,
    created_at: At,
    updated_at: At,
    id: &'a str,
    scopes: Vec<&'a str>,
}

async fn list_accounts(cx: &mut Cx) -> Result<Reply, Stop> {
    let signed = session::required(cx).await?;
    let all = accounts(cx, &signed.user.id).await?;
    let listed: Vec<Listed> = all
        .iter()
        .map(|account| Listed {
            account_id: &account.account_id,
            provider_id: &account.provider,
            user_id: &account.user_id,
            created_at: account.created_at,
            updated_at: account.updated_at,
            id: &account.id,
            scopes: scopes_of(account.scope.as_deref()),
        })
        .collect();
    ok(&listed)
}

async fn unlink_account(cx: &mut Cx) -> Result<Reply, Stop> {
    state::oauth_query(cx)?;
    let mut checks = Checks::object(&cx.request)?;
    let account_id = checks.string(&cx.request, "accountId").to_owned();
    checks.done()?;
    let signed = session::required_fresh(cx).await?;
    // The rows are held, so that two requests at once cannot take the last two ways in (Node's can).
    let tx = cx.db.begin().await?;
    let sql = r#"select id, "providerId" from account where "userId" = $1 order by id for update"#;
    let rows = tx.all("auth.account.hold", sql, &[&signed.user.id]).await?;
    if rows.len() == 1 {
        return Err(refused(400, "FAILED_TO_UNLINK_LAST_ACCOUNT", "You can't unlink your last account"));
    }
    let mut provider = None;
    for row in &rows {
        if row.try_get::<_, String>(0)? == account_id {
            provider = Some(row.try_get::<_, String>(1)?);
        }
    }
    let Some(provider) = provider else { return Err(account_not_found()) };
    tx.all("auth.account.delete", "delete from account where id = $1", &[&account_id]).await?;
    tx.commit().await?;
    // `databaseHooks.account.delete.after`.
    let (app, user_id) = (cx.app.clone(), signed.user.id.clone());
    hooks::beside(async move {
        effects::sign_in_changed(&app, &user_id, Change::Removed(provider.clone())).await;
        link::record(&app, &user_id, "method_removed", &provider).await;
    });
    #[derive(Serialize)]
    struct Done {
        status: bool,
    }
    ok(&Done { status: true })
}

fn account_not_found() -> Stop {
    refused(400, "ACCOUNT_NOT_FOUND", "Account not found")
}

/// `accountSelectionSchema`: `{ accountId, userId? }` or `{ useAccountCookie: true, userId? }`, and nothing besides.
/// The account asked for, or none for the cookie's, which this site does not keep.
fn selection(at: &str, fields: Option<&[(String, Json)]>) -> Result<Option<String>, Stop> {
    let wrong = |text: &str| Err(invalid(&[(at.to_owned(), text.to_owned())]));
    let Some(fields) = fields else { return wrong("Invalid input") };
    let field = |name: &str| fields.iter().find(|(known, _)| known == name).map(|(_, value)| value);
    let user = field("userId").is_none_or(|value| value.as_str().is_some());
    let by_id = user.then(|| field("accountId").and_then(Json::as_str)).flatten();
    let by_cookie = user && field("useAccountCookie").and_then(Json::as_bool) == Some(true);
    let extra = |own: &str| {
        let names: Vec<String> = fields
            .iter()
            .filter(|(name, _)| name != own && name != "userId")
            .map(|(name, _)| crate::js::stringify(name).map(|text| String::from_utf8_lossy(&text).into_owned()))
            .collect::<Result<_, _>>()?;
        Ok::<_, serde_json::Error>(names)
    };
    // zod says what the one option that is of the right types has too much.
    let (own, id) = match (by_id, by_cookie) {
        (Some(id), false) => ("accountId", Some(id.to_owned())),
        (None, true) => ("useAccountCookie", None),
        _ => return wrong("Invalid input"),
    };
    let extra = extra(own)?;
    match extra.len() {
        0 => Ok(id),
        1 => wrong(&format!("Unrecognized key: {}", extra[0])),
        _ => wrong(&format!("Unrecognized keys: {}", extra.join(", "))),
    }
}

/// `resolveUserId`: the session's row, whatever the request names.
async fn member(cx: &mut Cx) -> Result<Signed, Stop> {
    session::current(cx, true).await?.ok_or_else(|| wire::empty(401))
}

/// `resolveUserAccount`.
async fn chosen(cx: &Cx, user_id: &str, account_id: Option<&str>) -> Result<Stored, Stop> {
    let Some(id) = account_id else { return Err(account_not_found()) };
    accounts(cx, user_id).await?.into_iter().find(|account| account.id == id).ok_or_else(account_not_found)
}

fn supported(cx: &Cx, account: &Stored) -> Result<Provider, Stop> {
    Provider::of(&cx.app.auth, &account.provider).ok_or_else(|| {
        let text = format!("Provider {} is not supported.", account.provider);
        refused(400, "PROVIDER_NOT_SUPPORTED", &text)
    })
}

/// `decryptOAuthToken`: what does not look sealed was written before tokens were.
fn opened(secret: &str, token: &str) -> Result<String, crate::fail::Fail> {
    let hex = !token.is_empty() && token.len().is_multiple_of(2) && token.bytes().all(|b| b.is_ascii_hexdigit());
    if hex || token.starts_with("$ba$") { secrets::decrypt(secret, token) } else { Ok(token.to_owned()) }
}

/// The tokens a refresh gave, written over the old ones. What the provider did not send stays.
async fn keep(app: &App, account: &Stored, tokens: &Tokens) -> Result<(), crate::fail::Fail> {
    let sealed = |token: Option<&str>| match token {
        Some(token) if !token.is_empty() => secrets::encrypt(&app.auth.secret, token).map(Some),
        other => Ok(other.map(str::to_owned)),
    };
    let access = sealed(tokens.access.as_deref())?;
    let refresh = match sealed(tokens.refresh.as_deref().filter(|token| !token.is_empty()))? {
        Some(new) => Some(new),
        None => account.refresh.clone(),
    };
    let refresh_until = tokens.refresh_until.or(account.refresh_until);
    let id_token = tokens.id_token.clone().filter(|t| !t.is_empty()).or_else(|| account.id_token.clone());
    let sql = r#"update account set "accessToken" = coalesce($2, "accessToken"),
        "refreshToken" = coalesce($3, "refreshToken"), "accessTokenExpiresAt" = coalesce($4, "accessTokenExpiresAt"),
        "refreshTokenExpiresAt" = coalesce($5, "refreshTokenExpiresAt"), "idToken" = coalesce($6, "idToken"),
        "updatedAt" = $7 where id = $1"#;
    let values: crate::db::Args = &[&account.id, &access, &refresh, &tokens.access_until, &refresh_until, &id_token, &At::now()];
    app.db.all("auth.account.refreshed", sql, values).await?;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Access<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    access_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    access_token_expires_at: Option<At>,
    scopes: Vec<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    id_token: Option<String>,
}

/// `getValidAccessToken`: refreshed first where it is within five seconds of its end.
async fn valid_token<'a>(app: &App, provider: &Provider, account: &'a Stored) -> Result<Access<'a>, Stop> {
    let got = async {
        let secret = &app.auth.secret;
        let mut new = None;
        let over = account.access_until.is_some_and(|until| until.0 - At::now().0 < 5_000);
        if over && let Some(refresh) = account.refresh.as_deref().filter(|token| !token.is_empty()) {
            let tokens = provider.refresh(&opened(secret, refresh)?).await?;
            keep(app, account, &tokens).await?;
            new = Some(tokens);
        }
        let access = match new.as_ref().and_then(|new| new.access.clone()) {
            Some(access) => access,
            None => {
                let stored = account.access.as_deref().unwrap_or_default();
                if stored.is_empty() { String::new() } else { opened(secret, stored)? }
            }
        };
        Ok::<_, crate::fail::Fail>(Access {
            access_token: Some(access),
            access_token_expires_at: new.as_ref().and_then(|new| new.access_until).or(account.access_until),
            scopes: scopes_of(account.scope.as_deref()),
            id_token: new.and_then(|new| new.id_token).or_else(|| account.id_token.clone()),
        })
    };
    got.await.map_err(|why| {
        eprintln!("[auth] no valid access token: {why:?}");
        refused(400, "FAILED_TO_GET_ACCESS_TOKEN", "Failed to get a valid access token")
    })
}

async fn get_access_token(cx: &mut Cx) -> Result<Reply, Stop> {
    state::oauth_query(cx)?;
    let wanted = selection("body", cx.request.body.as_ref().and_then(Json::as_object))?;
    let signed = member(cx).await?;
    let account = chosen(cx, &signed.user.id, wanted.as_deref()).await?;
    let provider = supported(cx, &account)?;
    ok(&valid_token(cx, &provider, &account).await?)
}

async fn refresh_token(cx: &mut Cx) -> Result<Reply, Stop> {
    state::oauth_query(cx)?;
    let wanted = selection("body", cx.request.body.as_ref().and_then(Json::as_object))?;
    let signed = member(cx).await?;
    let account = chosen(cx, &signed.user.id, wanted.as_deref()).await?;
    let provider = supported(cx, &account)?;
    let Some(stored) = account.refresh.as_deref().filter(|token| !token.is_empty()) else {
        return Err(refused(400, "REFRESH_TOKEN_NOT_FOUND", "Refresh token not found"));
    };
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Refreshed<'a> {
        #[serde(skip_serializing_if = "Option::is_none")]
        access_token: Option<&'a str>,
        refresh_token: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        access_token_expires_at: Option<At>,
        #[serde(skip_serializing_if = "Option::is_none")]
        refresh_token_expires_at: Option<At>,
        scope: Option<&'a str>,
        #[serde(skip_serializing_if = "Option::is_none")]
        id_token: Option<&'a str>,
        provider_id: &'a str,
        account_id: &'a str,
    }
    let done = async {
        let old = opened(&cx.app.auth.secret, stored)?;
        let tokens = provider.refresh(&old).await?;
        keep(cx, &account, &tokens).await?;
        Ok::<_, crate::fail::Fail>((old, tokens))
    };
    let (old, tokens) = done.await.map_err(|why| {
        eprintln!("[auth] could not refresh a token: {why:?}");
        refused(400, "FAILED_TO_REFRESH_ACCESS_TOKEN", "Failed to refresh access token")
    })?;
    ok(&Refreshed {
        access_token: tokens.access.as_deref(),
        refresh_token: tokens.refresh.as_deref().unwrap_or(&old),
        access_token_expires_at: tokens.access_until,
        refresh_token_expires_at: tokens.refresh_until.or(account.refresh_until),
        scope: account.scope.as_deref(),
        id_token: tokens.id_token.as_deref().filter(|t| !t.is_empty()).or(account.id_token.as_deref()),
        provider_id: &account.provider,
        account_id: &account.id,
    })
}

async fn account_info(cx: &mut Cx) -> Result<Reply, Stop> {
    let mut fields: Vec<(String, Json)> = Vec::new();
    for (name, value) in &cx.request.query {
        match fields.iter_mut().find(|(known, _)| known == name) {
            // Two of a name are a list, which is no text.
            Some(field) => field.1 = Json::Array(Vec::new()),
            None => fields.push((name.clone(), Json::String(value.clone()))),
        }
    }
    let wanted = selection("query", Some(&fields))?;
    let signed = member(cx).await?;
    let account = chosen(cx, &signed.user.id, wanted.as_deref()).await?;
    let Some(provider) = Provider::of(&cx.app.auth, &account.provider) else {
        let text = "Account is not associated with a configured social provider.";
        return Err(refused(400, "PROVIDER_NOT_CONFIGURED", text));
    };
    let tokens = valid_token(cx, &provider, &account).await?;
    let Some(access) = tokens.access_token.filter(|token| !token.is_empty()) else {
        return Err(refused(400, "ACCESS_TOKEN_NOT_FOUND", "Access token not found"));
    };
    let Some(info) = provider.user_info(Some(&access)).await? else {
        return Err(refused(401, "FAILED_TO_GET_USER_INFO", "Failed to get user info"));
    };
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Of<'a> {
        id: &'a str,
        provider_id: &'a str,
        account_id: &'a str,
    }
    #[derive(Serialize)]
    struct Info<'a> {
        user: &'a Json,
        data: &'a Json,
        account: Of<'a>,
    }
    answer(
        200,
        &Info {
            user: &info.user,
            data: &info.data,
            account: Of { id: &account.id, provider_id: &account.provider, account_id: &account.account_id },
        },
    )
}
