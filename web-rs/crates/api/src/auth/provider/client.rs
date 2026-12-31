//! An app of `oauth_client` as the provider reads it (`getClient`), and how a request says which app it is
//! (`extractClientCredentials`, `validateClientCredentials`).

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};

use super::{bad, challenged, equal, hashed};
use crate::App;
use crate::auth::wire::{Cx, Stop};
use crate::js;

pub struct Client {
    pub client_id: String,
    pub secret: Option<String>,
    pub disabled: bool,
    pub skip_consent: bool,
    pub enable_end_session: bool,
    pub backchannel: bool,
    pub scopes: Option<Vec<String>>,
    pub redirect_uris: Vec<String>,
    pub post_logout_redirect_uris: Vec<String>,
    pub grant_types: Vec<String>,
    pub auth_method: Option<String>,
    pub application_type: Option<String>,
    pub require_pkce: bool,
    pub dpop_bound: bool,
    pub name: Option<String>,
    pub uri: Option<String>,
    pub icon: Option<String>,
    pub contacts: Option<Vec<String>>,
    pub tos: Option<String>,
    pub policy: Option<String>,
}

impl Client {
    /// `clientAllowsGrant`.
    pub fn allows(&self, grant: &str) -> bool {
        if self.grant_types.is_empty() {
            return matches!(grant, "authorization_code" | "refresh_token");
        }
        self.grant_types.iter().any(|known| known == grant)
            || (grant == "refresh_token" && self.grant_types.iter().any(|known| known == "authorization_code"))
    }

    pub fn is_web(&self) -> bool {
        self.application_type.as_deref() == Some("web")
    }

    /// `validateClientScopes`.
    pub fn check_scopes<'a>(&self, mut asked: impl Iterator<Item = &'a str>) -> Result<(), Stop> {
        let Some(scopes) = &self.scopes else { return Ok(()) };
        match asked.find(|scope| !scopes.iter().any(|known| known == scope)) {
            Some(scope) => Err(bad(400, &format!("client does not allow scope {scope}"), "invalid_scope")),
            None => Ok(()),
        }
    }
}

pub async fn get(app: &App, client_id: &str) -> Result<Option<Client>, Stop> {
    if client_id.is_empty() || !client_id.bytes().all(|b| (0x20..=0x7e).contains(&b)) {
        return Ok(None);
    }
    let sql = r#"select "clientId", "clientSecret", disabled, "skipConsent", "enableEndSession", "backchannelLogoutUri",
            null, scopes, "redirectUris", "postLogoutRedirectUris", "grantTypes", "tokenEndpointAuthMethod",
            "applicationType", "requirePKCE", "dpopBoundAccessTokens", name, uri, icon, contacts, tos, policy,
            null, "clientDiscoveryId", metadata->>'dpop_bound_access_tokens'
        from oauth_client where "clientId" = $1 limit 1"#;
    let Some(row) = app.db.one("auth.oauth.client", sql, &[&client_id]).await? else { return Ok(None) };
    // A client found by discovery: there is no discovery.
    if row.try_get::<_, Option<String>>(22)?.is_some_and(|id| !id.is_empty()) {
        return Ok(None);
    }
    let list = |at: usize| row.try_get::<_, Option<Vec<String>>>(at).map(Option::unwrap_or_default);
    let flag = |at: usize| row.try_get::<_, Option<bool>>(at).map(|value| value.unwrap_or_default());
    Ok(Some(Client {
        client_id: row.try_get(0)?,
        secret: row.try_get::<_, Option<String>>(1)?.filter(|secret| !secret.is_empty()),
        disabled: flag(2)?,
        skip_consent: flag(3)?,
        enable_end_session: flag(4)?,
        backchannel: row.try_get::<_, Option<String>>(5)?.is_some_and(|uri| !uri.is_empty()),
        scopes: row.try_get(7)?,
        redirect_uris: list(8)?,
        post_logout_redirect_uris: list(9)?,
        grant_types: list(10)?,
        auth_method: row.try_get(11)?,
        application_type: row.try_get(12)?,
        require_pkce: row.try_get::<_, Option<bool>>(13)?.unwrap_or(true),
        dpop_bound: flag(14)? || row.try_get::<_, Option<String>>(23)?.as_deref() == Some("true"),
        name: row.try_get(15)?,
        uri: row.try_get(16)?,
        icon: row.try_get(17)?,
        contacts: row.try_get(18)?,
        tos: row.try_get(19)?,
        policy: row.try_get(20)?,
    }))
}

const BASIC: &str = "Basic realm=\"oauth\"";

/// What a request says of which app sends it.
#[derive(Default)]
pub struct Credentials {
    pub client_id: Option<String>,
    pub secret: Option<String>,
    /// `client_secret_basic`, `client_secret_post` or `none`.
    pub method: Option<&'static str>,
}

/// `throwInvalidClient`.
fn invalid_client(description: &str, challenge: Option<&str>) -> Stop {
    match challenge {
        Some(challenge) => challenged(401, description, "invalid_client", challenge),
        None => bad(400, description, "invalid_client"),
    }
}

/// `formUrlDecode`.
fn decoded(value: &str) -> String {
    js::search_params(&format!("v={value}")).into_iter().next().map(|(_, value)| value).unwrap_or_default()
}

/// `decodeBasicCredentials`.
fn basic(header: &str) -> Option<(String, String)> {
    let encoded = header.get(5..)?.trim_start_matches(' ');
    let bytes = STANDARD.decode(encoded).ok().or_else(|| URL_SAFE_NO_PAD.decode(encoded).ok())?;
    let text = String::from_utf8_lossy(&bytes);
    let (id, secret) = text.split_once(':')?;
    (!id.is_empty() && !secret.is_empty()).then(|| (decoded(id), decoded(secret)))
}

/// `extractClientCredentials`: the form is read as it was sent, since a name must not be there twice.
pub fn credentials(cx: &Cx) -> Result<Credentials, Stop> {
    let request = &cx.request;
    let repeated = |description: String| bad(400, &description, "invalid_request");
    let form = url::form_urlencoded::parse(&cx.raw).into_owned().collect::<Vec<_>>();
    let read = |name: &str| -> Result<Option<String>, Stop> {
        let values: Vec<&String> =
            form.iter().filter(|(known, value)| known == name && !value.is_empty()).map(|(_, value)| value).collect();
        if values.len() > 1 {
            return Err(repeated(format!("{name} must not be repeated")));
        }
        Ok(values.first().map(|value| (*value).clone()))
    };
    let client_id = read("client_id")?;
    let secret = read("client_secret")?;
    let assertion = read("client_assertion")?;
    let assertion_type = read("client_assertion_type")?;
    let authorization = request.header("authorization").filter(|value| !value.is_empty());
    let asserted = assertion.is_some() || assertion_type.is_some();
    if (authorization.is_some() && (secret.is_some() || asserted)) || (secret.is_some() && asserted) {
        return Err(repeated("A request must use only one client authentication method".to_owned()));
    }
    if asserted {
        if assertion.is_none() || assertion_type.is_none() {
            let text = "client_assertion and client_assertion_type must both be provided";
            return Err(bad(400, text, "invalid_client"));
        }
        // No app of this site signs assertions.
        return Err(bad(400, "unsupported client_assertion_type", "invalid_client"));
    }
    if let Some(header) = authorization {
        if header.get(..6).is_some_and(|start| start.eq_ignore_ascii_case("basic ")) {
            let Some((id, secret)) = basic(&header) else {
                return Err(challenged(401, "invalid authorization header format", "invalid_client", BASIC));
            };
            return Ok(Credentials { client_id: Some(id), secret: Some(secret), method: Some("client_secret_basic") });
        }
        let token = |c: char| c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c);
        let scheme = header.split(js::is_space).next().unwrap_or_default();
        if scheme.is_empty() || !scheme.chars().all(token) {
            return Err(bad_authorization());
        }
        let challenge = if scheme.eq_ignore_ascii_case("basic") { BASIC } else { scheme };
        return Err(invalid_client("unsupported authorization scheme", Some(challenge)));
    }
    Ok(match (client_id, secret) {
        (Some(id), Some(secret)) => {
            Credentials { client_id: Some(id), secret: Some(secret), method: Some("client_secret_post") }
        }
        (Some(id), None) => Credentials { client_id: Some(id), secret: None, method: Some("none") },
        (None, _) => Credentials::default(),
    })
}

fn bad_authorization() -> Stop {
    super::refuse(
        400,
        &super::object([
            ("error", Some(super::text("invalid_request"))),
            ("error_description", Some(super::text("Invalid authorization header format"))),
        ]),
        &[],
    )
}

/// `validateClientCredentials`.
pub async fn validate(
    app: &App,
    client_id: &str,
    secret: Option<&str>,
    method: Option<&'static str>,
    grant: Option<&str>,
) -> Result<Client, Stop> {
    let challenge = (method == Some("client_secret_basic")).then_some(BASIC);
    let Some(client) = get(app, client_id).await? else {
        return Err(invalid_client("client not found", challenge));
    };
    if client.disabled {
        return Err(invalid_client("client is disabled", challenge));
    }
    let registered = client.auth_method.as_deref().unwrap_or("client_secret_basic");
    if let Some(method) = method
        && registered != method
    {
        let text = format!("client registered for {registered} cannot use {method}");
        return Err(invalid_client(&text, challenge));
    }
    if registered == "private_key_jwt" {
        let text = "client registered for private_key_jwt must use client_assertion";
        return Err(bad(400, text, "invalid_client"));
    }
    if client.auth_method.as_deref() != Some("none") && secret.is_none() {
        return Err(invalid_client("client secret must be provided", challenge));
    }
    if let Some(secret) = secret {
        let Some(stored) = &client.secret else {
            return Err(invalid_client("public client, client secret should not be received", challenge));
        };
        if !equal(&hashed(secret), stored) {
            return Err(invalid_client("invalid client_secret", challenge));
        }
    }
    if let Some(grant) = grant
        && !client.allows(grant)
    {
        let text = format!("client is not authorized to use grant type {grant}");
        return Err(bad(400, &text, "unauthorized_client"));
    }
    Ok(client)
}
