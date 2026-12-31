//! Sign in with RMH Studios: the site as an OAuth 2.1 and OpenID Connect provider, as `@better-auth/oauth-provider` and
//! Better Auth's `jwt` plugin make it with this site's options (`lib/auth/oauth-provider.server.ts`). Codes, tokens,
//! signed requests and keys are the plugins', so what one server makes the other takes.
//!
//! The plugins also hook into every other request: `before` checks a signed `oauth_query` that a request carries, and
//! `after` goes on with the app's request once a request has signed somebody in (`mod.rs` calls both).
//!
//! Left out, since no app of this site can reach it (apps are written in code and all public): `private_key_jwt` client
//! assertions, access tokens for a configured resource (`oauth_resource` has no rows) and back-channel logout calls.
//! Each is refused.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use http::{HeaderName, HeaderValue, header};
use sha2::{Digest, Sha256};

use super::secrets::same;
use super::session::{self, Signed};
use super::wire::{self, Cx, Stop};
use super::{Route, route};
use crate::App;
use crate::db::Arg;
use crate::js::{self, At, Json};
use crate::reply::Reply;

mod authorize;
mod client;
mod dpop;
mod jwt;
mod logout;
mod meta;
mod query;
mod token;
mod tokens;

use query::Params;

/// `OAUTH_SCOPES` (`lib/auth/oauth-clients.ts`).
pub(super) const SCOPES: [&str; 4] = ["openid", "profile", "offline_access", "worlds"];
pub(super) const ACCESS_SECONDS: i64 = 60 * 60;
pub(super) const REFRESH_SECONDS: i64 = 60 * 60 * 24 * 60;
pub(super) const REUSE_SECONDS: i64 = 30;
pub(super) const CODE_SECONDS: i64 = 600;

pub fn routes() -> Vec<Route> {
    // `BETTER_AUTH_SECRETS` makes what is sealed an envelope with a version, which is not read here.
    if std::env::var("BETTER_AUTH_SECRETS").is_ok_and(|value| !value.is_empty()) {
        return Vec::new();
    }
    vec![
        route!(GET, "/jwks", jwt::jwks).ready(),
        route!(GET, "/.well-known/openid-configuration", meta::discovery).ready(),
        route!(GET, "/.well-known/oauth-authorization-server", meta::discovery).ready(),
        route!(GET, "/oauth2/authorize", authorize::authorize).ready(),
        route!(POST, "/oauth2/authorize", authorize::authorize).only_form().ready(),
        route!(POST, "/oauth2/consent", authorize::consent).ready(),
        route!(POST, "/oauth2/continue", authorize::resume_continue).ready(),
        route!(POST, "/oauth2/token", token::token).only_form().ready(),
        route!(POST, "/oauth2/introspect", tokens::introspect).only_form().ready(),
        route!(POST, "/oauth2/revoke", tokens::revoke).only_form().ready(),
        route!(GET, "/oauth2/userinfo", tokens::userinfo).ready(),
        route!(POST, "/oauth2/userinfo", tokens::userinfo).only_form().ready(),
        route!(GET, "/oauth2/end-session", logout::end_session).ready(),
        route!(POST, "/oauth2/end-session", logout::end_session).form().ready(),
        route!(POST, "/oauth2/end-session/confirm", logout::confirm).only_form().ready(),
        route!(GET, "/oauth2/public-client", meta::public_client).ready(),
        route!(POST, "/oauth2/public-client-prelogin", meta::public_client_prelogin).ready(),
        route!(GET, "/oauth2/get-consent", meta::get_consent).ready(),
        route!(GET, "/oauth2/get-consents", meta::get_consents).ready(),
        route!(POST, "/oauth2/delete-consent", meta::delete_consent).ready(),
    ]
}

/* ── What the pieces share ──────────────────────────────────────────────── */

pub(super) fn text(value: impl Into<String>) -> Json {
    Json::String(value.into())
}

pub(super) fn number(value: i64) -> Json {
    Json::Number(value as f64)
}

/// An object in the order given; a field without a value is left out, as `JSON.stringify` leaves `undefined`.
pub(super) fn object<const N: usize>(fields: [(&str, Option<Json>); N]) -> Json {
    Json::Object(fields.into_iter().filter_map(|(name, value)| Some((name.to_owned(), value?))).collect())
}

/// `new APIError(status, body)` with headers of its own.
pub(super) fn refuse(status: u16, body: &Json, headers: &[(HeaderName, &str)]) -> Stop {
    let mut reply = wire::bare(status, js::stringify(body).unwrap_or_default().into());
    for (name, value) in headers {
        if let Ok(value) = HeaderValue::from_str(value) {
            reply.headers.insert(name.clone(), value);
        }
    }
    Stop::Said(Box::new(reply))
}

/// `{ error_description, error }`, the order most of the plugin's refusals have.
pub(super) fn bad(status: u16, description: &str, error: &str) -> Stop {
    refuse(status, &object([("error_description", Some(text(description))), ("error", Some(text(error)))]), &[])
}

/// `{ error, error_description }`: a body that failed its schema, and a resource or a DPoP proof that was refused.
pub(super) fn bad_reversed(status: u16, error: &str, description: &str) -> Stop {
    refuse(status, &object([("error", Some(text(error))), ("error_description", Some(text(description)))]), &[])
}

/// The headers of a refusal that carries a challenge.
pub(super) fn challenged(status: u16, description: &str, error: &str, challenge: &str) -> Stop {
    let body = object([("error_description", Some(text(description))), ("error", Some(text(error)))]);
    let headers = [(header::WWW_AUTHENTICATE, challenge), (header::ACCESS_CONTROL_EXPOSE_HEADERS, "WWW-Authenticate")];
    refuse(status, &body, &headers)
}

/// `metadata: { noStore: true }`: on the answers of the handler, not on a body that failed its schema.
pub(super) fn no_store(cx: &mut Cx) {
    cx.set_header(header::CACHE_CONTROL, "no-store");
    cx.set_header(header::PRAGMA, "no-cache");
}

/// `defaultHasher`: how codes and tokens are kept.
pub(super) fn hashed(token: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(token.as_bytes()))
}

/// The issuer as published (`validateIssuerUrl(ctx.context.baseURL)`).
pub(super) fn issuer(app: &App) -> String {
    let base = app.auth.base();
    base.strip_suffix('/').map(str::to_owned).unwrap_or(base)
}

pub(super) fn userinfo_audience(app: &App) -> String {
    format!("{}/oauth2/userinfo", app.auth.base())
}

/// `redirect` of better-call: a 302 that says it is JSON and has no body.
pub(super) fn found(url: &str) -> Reply {
    let mut reply = wire::redirect(url);
    reply.headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    reply
}

/// `ensureOAuthApps` with `OAUTH_APPS` (`lib/auth/oauth-clients.ts`): once for each process, tried again after a
/// failure.
pub(super) async fn ensure_apps(app: &App) -> Result<(), Stop> {
    static WRITTEN: tokio::sync::OnceCell<()> = tokio::sync::OnceCell::const_new();
    WRITTEN.get_or_try_init(|| write_apps(app)).await.map(|_| ())
}

pub(super) struct Client {
    id: &'static str,
    name: &'static str,
    uri: &'static str,
    kind: &'static str,
    redirects: &'static [&'static str],
}

pub(super) const APPS: [Client; 1] = [Client {
    id: "industrial-messiah",
    name: "Industrial Messiah",
    uri: "https://github.com/rmhstudios/industrial-messiah",
    kind: "native",
    redirects: &["http://127.0.0.1/callback"],
}];

async fn write_apps(app: &App) -> Result<(), Stop> {
    let now = At::now();
    for known in &APPS {
        let redirects: Vec<&str> = known.redirects.to_vec();
        let scopes: Vec<&str> = SCOPES.to_vec();
        let sql = r#"insert into oauth_client (id, "clientId", "createdAt", name, uri, "applicationType", "redirectUris",
                scopes, "grantTypes", "responseTypes", "tokenEndpointAuthMethod", "requirePKCE", "skipConsent",
                disabled, "updatedAt")
            values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 'none', true, false, false, $3)
            on conflict ("clientId") do update set name = excluded.name, uri = excluded.uri,
                "applicationType" = excluded."applicationType", "redirectUris" = excluded."redirectUris",
                scopes = excluded.scopes, "grantTypes" = excluded."grantTypes",
                "responseTypes" = excluded."responseTypes",
                "tokenEndpointAuthMethod" = excluded."tokenEndpointAuthMethod", "requirePKCE" = excluded."requirePKCE",
                "skipConsent" = excluded."skipConsent", disabled = excluded.disabled,
                "updatedAt" = excluded."updatedAt""#;
        let args: [&dyn Arg; 10] = [
            &crate::id::cuid(),
            &known.id,
            &now,
            &known.name,
            &known.uri,
            &known.kind,
            &redirects.as_slice(),
            &scopes.as_slice(),
            &["authorization_code", "refresh_token"].as_slice(),
            &["code"].as_slice(),
        ];
        app.db.all("auth.oauth.apps", sql, &args).await?;
    }
    Ok(())
}

/* ── The plugin's hooks ─────────────────────────────────────────────────── */

/// The app's request that a request carried, signed by this provider (`oAuthState`, `serverContext`).
#[derive(Clone, Debug)]
pub struct Carried {
    /// The request without what signing added.
    pub query: String,
    /// `ba_iat`.
    pub signed_at: Option<At>,
    /// `ba_pl`.
    pub cleared_for: Option<String>,
}

impl Carried {
    /// `serverContext` of the state of a social sign-in: what `social.rs` keeps over the trip to the provider
    /// (`addOAuthServerContext` on `/sign-in/social`).
    pub fn server_context(&self) -> Json {
        object([
            ("query", Some(text(self.query.clone()))),
            ("signedQueryIssuedAtMs", self.signed_at.map(|at| number(at.0))),
        ])
    }

    /// `getOAuthState().serverContext`: for the callback, from the state it read.
    pub fn from_server_context(context: &Json) -> Option<Carried> {
        let query = context.get("query")?.as_str()?.to_owned();
        let ms = match context.get("signedQueryIssuedAtMs") {
            Some(Json::Number(ms)) => *ms,
            Some(Json::String(ms)) => js::number(ms),
            _ => 0.0,
        };
        let signed_at = (ms.is_finite() && ms > 0.0).then_some(At(ms as i64));
        Some(Carried { query, signed_at, cleared_for: None })
    }
}

/// `hooks.before`: a request with `oauth_query` in its body is refused unless this provider signed it and it is in time.
/// What it carries is kept on `cx.made.oauth` for the handler and for `after`.
pub fn before(cx: &mut Cx) -> Result<(), Stop> {
    let Some(value) = cx.request.field("oauth_query") else { return Ok(()) };
    // What JavaScript takes for nothing is not looked at.
    if value.is_null() || value.as_bool() == Some(false) || value.as_str() == Some("") || value.as_f64() == Some(0.0) {
        return Ok(());
    }
    let refused = || refuse(400, &object([("error", Some(text("invalid_signature")))]), &[]);
    let signed = value.as_str().ok_or_else(refused)?;
    cx.made.oauth = Some(query::open(&cx.app, signed).ok_or_else(refused)?);
    Ok(())
}

/// `hooks.after`: a request that signed somebody in while it carried an app's request answers with what
/// `/oauth2/authorize` says to that request.
pub async fn after(cx: &mut Cx, done: Result<Reply, Stop>) -> Result<Reply, Stop> {
    let Some(carried) = cx.made.oauth.clone() else { return done };
    let done = match done {
        Ok(reply) => reply,
        Err(Stop::Said(reply)) => *reply,
        Err(broke) => return Err(broke),
    };
    let name = cx.cookie_name("session_token");
    let token = cx
        .jar
        .last(&name)
        .and_then(js::decode_component)
        .and_then(|value| value.split('.').next().map(str::to_owned))
        .filter(|token| !token.is_empty());
    let Some(token) = token else { return Ok(done) };
    let Some((session, user)) = session::find(&cx.app, &token).await? else { return Ok(done) };

    let signed_at = carried.signed_at;
    let fresh = signed_at.is_some_and(|at| session.created_at >= at);
    cx.session = Some(Signed { session, user, copied: false });
    let mode = cx.request.header("sec-fetch-mode").map(|mode| mode.to_ascii_lowercase()).filter(|m| !m.is_empty());
    let accept = cx.request.header("accept").unwrap_or_default().to_ascii_lowercase();
    let navigates = mode.as_deref() == Some("navigate")
        || (mode.is_none() && (accept.contains("text/html") || accept.contains("application/xhtml+xml")));
    let how = authorize::How { json: !navigates || authorize::asks_json(cx) };
    let mut params = Params::read(&carried.query);
    params.remove_prompt("login");
    if fresh {
        params.delete("max_age");
    }
    let resumed = match authorize::run(cx, params, how).await {
        Ok(reply) => reply,
        Err(Stop::Said(reply)) => *reply,
        Err(broke) => return Err(broke),
    };
    // The answer keeps the headers the sign-in had; a redirect it had keeps its status.
    let mut reply = done;
    if resumed.status.as_u16() == 302 || reply.status.as_u16() < 300 {
        reply.status = resumed.status;
    }
    reply.body = resumed.body;
    for (name, value) in &resumed.headers {
        reply.headers.insert(name.clone(), value.clone());
    }
    Ok(reply)
}

/// `body.oauth_query` or nothing, for a handler of the plugin that needs it (`oAuthState.get()`).
pub(super) fn carried(cx: &Cx) -> Result<Carried, Stop> {
    cx.made
        .oauth
        .clone()
        .filter(|carried| !carried.query.is_empty())
        .ok_or_else(|| bad(400, "missing oauth query", "invalid_request"))
}

pub(super) fn equal(a: &str, b: &str) -> bool {
    same(a.as_bytes(), b.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The apps and scopes are written twice until Node is gone: this fails when the TypeScript list has moved on.
    #[test]
    fn the_apps_are_those_of_the_typescript_list() {
        let listed = include_str!("../../../../../lib/auth/oauth-clients.ts");
        assert_eq!(listed.matches("clientId: '").count(), APPS.len());
        for app in &APPS {
            for value in [app.id, app.name, app.uri, app.kind].iter().chain(app.redirects) {
                assert!(listed.contains(&format!("'{value}'")), "{value}");
            }
        }
        let scopes = SCOPES.map(|scope| format!("'{scope}'")).join(", ");
        assert!(listed.contains(&format!("OAUTH_SCOPES = [{scopes}]")));
    }
}
