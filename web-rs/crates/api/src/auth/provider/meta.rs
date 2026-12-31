//! What the provider tells of itself (`metadata.ts`) and of a member's consents and an app (`oauthConsent`,
//! `oauthClient/endpoints.ts`).

use http::header;

use super::client;
use super::{SCOPES, ensure_apps, issuer, object, refuse, text};
use crate::auth::session;
use crate::auth::wire::{self, Cx, Stop};
use crate::js::{At, Json};
use crate::reply::Reply;

/// `claims_supported`: the protocol's own, and the standard ones of the scopes there are.
pub const CLAIMS: [&str; 12] =
    ["sub", "iss", "aud", "exp", "iat", "sid", "scope", "azp", "name", "picture", "given_name", "family_name"];

fn list(values: &[&str]) -> Option<Json> {
    Some(Json::Array(values.iter().map(|value| text(*value)).collect()))
}

/// `oidcServerMetadata`: both well-known addresses give it, since `openid` is a scope.
pub async fn discovery(cx: &mut Cx) -> Result<Reply, Stop> {
    let base = cx.app.auth.base();
    let at = |path: &str| Some(text(format!("{base}{path}")));
    let algorithms = ["EdDSA", "ES256", "ES512", "PS256", "RS256"];
    let signing = ["RS256", "RS384", "RS512", "PS256", "PS384", "PS512", "ES256", "ES384", "ES512", "EdDSA"];
    let confidential = ["client_secret_basic", "client_secret_post", "private_key_jwt"];
    let yes = Some(Json::Bool(true));
    let no = Some(Json::Bool(false));
    let metadata = object([
        ("scopes_supported", list(&SCOPES)),
        ("issuer", Some(text(issuer(&cx.app)))),
        ("authorization_endpoint", at("/oauth2/authorize")),
        ("token_endpoint", at("/oauth2/token")),
        ("jwks_uri", at("/jwks")),
        ("introspection_endpoint", at("/oauth2/introspect")),
        ("revocation_endpoint", at("/oauth2/revoke")),
        ("response_types_supported", list(&["code"])),
        ("response_modes_supported", list(&["query"])),
        ("grant_types_supported", list(&["authorization_code", "refresh_token"])),
        ("token_endpoint_auth_methods_supported", list(&confidential)),
        ("token_endpoint_auth_signing_alg_values_supported", list(&signing)),
        ("introspection_endpoint_auth_methods_supported", list(&confidential)),
        ("introspection_endpoint_auth_signing_alg_values_supported", list(&signing)),
        ("revocation_endpoint_auth_methods_supported", list(&confidential)),
        ("revocation_endpoint_auth_signing_alg_values_supported", list(&signing)),
        ("code_challenge_methods_supported", list(&["S256"])),
        ("authorization_response_iss_parameter_supported", yes.clone()),
        ("dpop_signing_alg_values_supported", list(&algorithms)),
        ("backchannel_logout_supported", yes.clone()),
        ("backchannel_logout_session_supported", yes.clone()),
        ("claims_supported", list(&CLAIMS)),
        ("claims_parameter_supported", yes),
        ("userinfo_endpoint", at("/oauth2/userinfo")),
        ("subject_types_supported", list(&["public"])),
        ("acr_values_supported", list(&["0"])),
        ("id_token_signing_alg_values_supported", list(&["EdDSA"])),
        ("end_session_endpoint", at("/oauth2/end-session")),
        ("request_parameter_supported", no.clone()),
        ("request_uri_parameter_supported", no),
        ("prompt_values_supported", list(&["login", "consent", "create", "select_account", "none"])),
    ]);
    cx.set_header(header::CACHE_CONTROL, "public, max-age=15, stale-while-revalidate=15, stale-if-error=86400");
    wire::ok(&metadata)
}

/// `[query.name] …` of a query that must have a text.
fn required_query(cx: &Cx, name: &str) -> Result<String, Stop> {
    match (cx.request.queries(name), cx.request.query(name)) {
        (1, Some(value)) => Ok(value.to_owned()),
        (count, _) => {
            let kind = if count == 0 { "undefined" } else { "array" };
            let text = format!("[query.{name}] Invalid input: expected string, received {kind}");
            Err(wire::refused(400, "VALIDATION_ERROR", &text))
        }
    }
}

fn not_found(description: &str) -> Stop {
    let body = object([("error_description", Some(text(description))), ("error", Some(text("not_found")))]);
    refuse(404, &body, &[])
}

/// `getClientPublicEndpoint`.
async fn told(cx: &Cx, client_id: &str) -> Result<Reply, Stop> {
    let Some(app) = client::get(&cx.app, client_id).await?.filter(|app| !app.disabled) else {
        return Err(not_found("client not found"));
    };
    let listed = |all: Vec<String>| Json::Array(all.into_iter().map(Json::String).collect());
    wire::ok(&object([
        ("client_id", Some(text(app.client_id))),
        ("client_name", app.name.map(Json::String)),
        ("client_uri", app.uri.map(Json::String)),
        ("logo_uri", app.icon.map(Json::String)),
        ("contacts", app.contacts.map(listed)),
        ("tos_uri", app.tos.map(Json::String)),
        ("policy_uri", app.policy.map(Json::String)),
        ("redirect_uris", Some(Json::Array(Vec::new()))),
    ]))
}

pub async fn public_client(cx: &mut Cx) -> Result<Reply, Stop> {
    ensure_apps(&cx.app).await?;
    let client_id = required_query(cx, "client_id")?;
    session::required(cx).await?;
    told(cx, &client_id).await
}

/// Before a sign-in: `allowPublicClientPrelogin` is off, so nobody is answered.
pub async fn public_client_prelogin(cx: &mut Cx) -> Result<Reply, Stop> {
    ensure_apps(&cx.app).await?;
    let mut checks = wire::Checks::object(&cx.request)?;
    checks.string(&cx.request, "client_id");
    checks.optional_string(&cx.request, "oauth_query");
    checks.done()?;
    Err(wire::empty(400))
}

const CONSENT: &str = r#"select id, "clientId", "userId", "referenceId", resources, "requestedUserInfoClaims", scopes,
    "createdAt", "updatedAt" from oauth_consent"#;

/// A consent as the adapter gives it back: the plugin's fields in its order, then the id. An empty column is null.
fn consent(row: &tokio_postgres::Row) -> Result<Json, Stop> {
    let one = |at: usize| row.try_get::<_, Option<String>>(at).map(|value| value.map_or(Json::Null, Json::String));
    let many = |at: usize| {
        row.try_get::<_, Option<Vec<String>>>(at)
            .map(|all| all.map_or(Json::Null, |all| Json::Array(all.into_iter().map(Json::String).collect())))
    };
    let at = |at: usize| row.try_get::<_, At>(at).map(|at| text(at.to_string()));
    Ok(object([
        ("clientId", Some(one(1)?)),
        ("userId", Some(one(2)?)),
        ("referenceId", Some(one(3)?)),
        ("resources", Some(many(4)?)),
        ("requestedUserInfoClaims", Some(many(5)?)),
        ("scopes", Some(many(6)?)),
        ("createdAt", Some(at(7)?)),
        ("updatedAt", Some(at(8)?)),
        ("id", Some(one(0)?)),
    ]))
}

/// The consent of `id`, if it is this member's.
async fn own_consent(cx: &Cx, id: &str, user_id: &str) -> Result<Json, Stop> {
    if id.is_empty() {
        return Err(not_found("missing id parameter"));
    }
    let sql = format!("{CONSENT} where id = $1");
    let Some(row) = cx.db.one("auth.oauth.consent.one", &sql, &[&id]).await? else {
        return Err(not_found("no consent"));
    };
    if row.try_get::<_, Option<String>>(2)?.as_deref() != Some(user_id) {
        return Err(wire::empty(401));
    }
    consent(&row)
}

pub async fn get_consent(cx: &mut Cx) -> Result<Reply, Stop> {
    ensure_apps(&cx.app).await?;
    let id = required_query(cx, "id")?;
    let signed = session::required(cx).await?;
    wire::ok(&own_consent(cx, &id, &signed.user.id).await?)
}

pub async fn get_consents(cx: &mut Cx) -> Result<Reply, Stop> {
    ensure_apps(&cx.app).await?;
    let signed = session::required(cx).await?;
    let sql = format!(r#"{CONSENT} where "userId" = $1 limit 100"#);
    let rows = cx.db.all("auth.oauth.consent.all", &sql, &[&signed.user.id]).await?;
    wire::ok(&Json::Array(rows.iter().map(consent).collect::<Result<_, _>>()?))
}

pub async fn delete_consent(cx: &mut Cx) -> Result<Reply, Stop> {
    ensure_apps(&cx.app).await?;
    let mut checks = wire::Checks::object(&cx.request)?;
    let id = checks.string(&cx.request, "id").to_owned();
    checks.done()?;
    let signed = session::required(cx).await?;
    own_consent(cx, &id, &signed.user.id).await?;
    cx.db.all("auth.oauth.consent.delete", "delete from oauth_consent where id = $1", &[&id]).await?;
    Ok(wire::bare(200, bytes::Bytes::new()))
}
