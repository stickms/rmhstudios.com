//! The `state` that ties a way out to another site to the way back (`state.mjs`, `oauth2/state.mjs`): a row that works
//! once and for ten minutes, and a cookie that only the browser which started has.

use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};

use super::super::session::{Signed, random_of};
use super::super::wire::{Cx, Stop, bare, redirect};
use super::super::{Config, secrets, verification};
use crate::js::{self, At, Json};

/// `generateRandomString`.
const LETTERS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-_";
const TEN_MINUTES: i64 = 600_000;

pub struct Make<'a> {
    /// `additionalData`: whatever it names of the fields below is written over.
    pub additional: &'a [(String, Json)],
    pub callback_url: Option<&'a str>,
    pub error_url: Option<&'a str>,
    pub new_user_url: Option<&'a str>,
    pub request_sign_up: Option<bool>,
    pub link: Option<Json>,
    /// `serverContext`, which the request's body cannot set.
    pub context: Option<Json>,
}

/// `generateState`: the state and the PKCE verifier.
pub async fn generate(cx: &mut Cx, make: Make<'_>) -> Result<(String, String), Stop> {
    let callback = make.callback_url.filter(|url| !url.is_empty()).map(str::to_owned);
    // `options.baseURL`, as the environment has it.
    let callback = callback
        .or_else(|| std::env::var("BETTER_AUTH_URL").ok().filter(|url| !url.is_empty()))
        .unwrap_or_else(|| cx.app.auth.site.clone());
    let verifier = random_of(LETTERS, 128);
    let state = random_of(LETTERS, 32);
    let text = |value: Option<&str>| value.map(|value| Json::String(value.to_owned()));
    let now = At::now();
    let mut fields: Vec<(String, Option<Json>)> =
        make.additional.iter().map(|(name, value)| (name.clone(), Some(value.clone()))).collect();
    for (name, value) in [
        ("callbackURL", text(Some(&callback))),
        ("codeVerifier", text(Some(&verifier))),
        ("errorURL", text(make.error_url)),
        ("newUserURL", text(make.new_user_url)),
        ("link", make.link),
        ("serverContext", make.context),
        ("expiresAt", Some(Json::Number((now.0 + TEN_MINUTES) as f64))),
        ("requestSignUp", make.request_sign_up.map(Json::Bool)),
        ("idTokenNonce", None),
        ("oauthState", text(Some(&state))),
    ] {
        match fields.iter_mut().find(|(known, _)| known == name) {
            Some(field) => field.1 = value,
            None => fields.push((name.to_owned(), value)),
        }
    }
    let data = Json::Object(fields.into_iter().filter_map(|(name, value)| Some((name, value?))).collect());
    cx.set_signed_cookie("state", &state, Some(300));
    let data = String::from_utf8_lossy(&js::stringify(&data)?).into_owned();
    verification::create(cx, &format!("auth-state:{state}"), &data, now.plus(TEN_MINUTES)).await?;
    Ok((state, verifier))
}

pub struct Link {
    pub user_id: String,
    /// The session that asked, sealed: the connection is refused if it has ended since.
    pub session_token: Option<String>,
}

pub struct State {
    pub callback_url: String,
    pub code_verifier: String,
    /// The error page asked for, or the site's own.
    pub error_url: String,
    pub new_user_url: Option<String>,
    pub link: Option<Link>,
}

/// `onAPIError.errorURL`.
pub fn error_page(config: &Config) -> String {
    format!("{}/error", config.base())
}

/// `appendQueryParams` with `error` and `error_description`.
pub fn with_error(to: &str, code: &str, description: Option<&str>) -> String {
    let mut params = url::form_urlencoded::Serializer::new(String::new());
    params.append_pair("error", code);
    if let Some(description) = description {
        params.append_pair("error_description", description);
    }
    let query = params.finish();
    const NOWHERE: &str = "https://better-auth.invalid";
    let relative = to.starts_with('/');
    let parsed = if relative {
        url::Url::parse(NOWHERE).and_then(|base| base.join(to))
    } else {
        url::Url::parse(to)
    };
    // Where to go was checked before it was kept, so both of these are a path of the site.
    let Ok(mut parsed) = parsed else { return "/".to_owned() };
    if relative && parsed.origin().ascii_serialization() != NOWHERE {
        return "/".to_owned();
    }
    let joined = match parsed.query().filter(|old| !old.is_empty()) {
        Some(old) if old.ends_with('&') => format!("{old}{query}"),
        Some(old) => format!("{old}&{query}"),
        None => query,
    };
    parsed.set_query(Some(&joined));
    let whole = parsed.to_string();
    match whole.strip_prefix(NOWHERE) {
        Some(path) if relative => path.to_owned(),
        _ => whole,
    }
}

/// What `stateDataSchema` takes of a kept value. None: Node's would fail to read it.
fn read(data: &Json, error_page: &str) -> Option<(State, f64, Option<String>)> {
    data.as_object()?;
    let text = |of: &Json, name: &str| of.get(name)?.as_str().map(str::to_owned);
    let optional = |name: &str| match data.get(name) {
        None => Some(None),
        Some(value) => value.as_str().map(|value| Some(value.to_owned())),
    };
    let link = match data.get("link") {
        None => None,
        Some(link) => {
            let user_id = match link.get("userId")? {
                Json::String(id) => id.clone(),
                // `z.coerce.string()`: nothing this site writes.
                _ => return None,
            };
            let session_token = match link.get("encryptedSessionToken") {
                None => None,
                Some(value) => Some(value.as_str()?.to_owned()),
            };
            // Kept for Node, and required by it; any address may be connected (`allowDifferentEmails`).
            link.get("email")?.as_str()?;
            Some(Link { user_id, session_token })
        }
    };
    if data.get("requestSignUp").is_some_and(|value| value.as_bool().is_none())
        || data.get("serverContext").is_some_and(|value| value.as_object().is_none())
    {
        return None;
    }
    optional("idTokenNonce")?;
    let error_url = optional("errorURL")?.filter(|url| !url.is_empty()).unwrap_or_else(|| error_page.to_owned());
    let state = State {
        callback_url: text(data, "callbackURL")?,
        code_verifier: text(data, "codeVerifier")?,
        error_url,
        new_user_url: optional("newUserURL")?,
        link,
    };
    Some((state, data.get("expiresAt")?.as_f64()?, optional("oauthState")?))
}

/// `parseState`: the kept value, once. Every refusal is a redirect to an error page.
pub async fn parse(cx: &mut Cx, value: &str) -> Result<State, Stop> {
    let page = error_page(&cx.app.auth);
    let refuse = |to: &str, code: &str| Stop::Said(Box::new(redirect(&with_error(to, code, None))));
    let name = format!("auth-state:{value}");
    let Some(row) = verification::find(cx, &name).await? else { return Err(refuse(&page, "state_mismatch")) };
    let data = Json::parse(row.value.as_bytes()).and_then(|data| read(&data, &page));
    let Some((state, expires, kept)) = data else { return Err(refuse(&page, "internal_server_error")) };
    if kept.is_some_and(|kept| kept != value)
        || cx.signed_cookie("state").filter(|cookie| !cookie.is_empty()).as_deref() != Some(value)
    {
        return Err(refuse(&state.error_url, "state_mismatch"));
    }
    cx.expire_cookie("state");
    // Of two at once one gets the row. (Node lets both go on to the provider.)
    let sql = "delete from verification where identifier = $1 returning id";
    if cx.db.all("auth.state.consume", sql, &[&name]).await?.is_empty() {
        return Err(refuse(&state.error_url, "state_mismatch"));
    }
    if expires < At::now().0 as f64 {
        return Err(refuse(&state.error_url, "state_mismatch"));
    }
    Ok(state)
}

/// `derivePurposeKey(secret, "oauth-link-session-token")`: one block of HKDF-SHA-256, in hex.
fn link_key(secret: &str) -> String {
    let mac = |key: &[u8], data: &[&[u8]]| {
        Hmac::<Sha256>::new_from_slice(key)
            .map(|mac| data.iter().fold(mac, |mac, part| mac.chain_update(part)).finalize().into_bytes().to_vec())
            .unwrap_or_default()
    };
    let extracted = mac(b"better-auth:oauth-encryption:v1", &[secret.as_bytes()]);
    secrets::hex(&mac(&extracted, &[b"better-auth:oauth-link-session-token:v1", &[1]]))
}

/// The `link` of a state: who is connecting, and for OAuth the session they ask from.
pub fn link_of(cx: &Cx, signed: &Signed, with_session: bool) -> Result<Json, Stop> {
    let mut fields = vec![
        ("userId".to_owned(), Json::String(signed.user.id.clone())),
        ("email".to_owned(), Json::String(signed.user.email.clone().unwrap_or_default())),
    ];
    if with_session {
        let sealed = secrets::encrypt(&link_key(&cx.app.auth.secret), &signed.session.token)?;
        fields.push(("encryptedSessionToken".to_owned(), Json::String(sealed)));
    }
    Ok(Json::Object(fields))
}

/// The session token sealed into a link.
pub fn link_session(secret: &str, sealed: &str) -> Option<String> {
    secrets::decrypt(&link_key(secret), sealed).ok().filter(|token| !token.is_empty())
}

/// The S256 challenge of a verifier.
pub fn challenge(verifier: &str) -> String {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// The hook of the OAuth provider on a body with `oauth_query` (somebody signing in on the way to another app): its
/// signature is checked, and what it asked for is what `/sign-in/social` keeps as `serverContext`.
pub fn oauth_query(cx: &Cx) -> Result<Option<Json>, Stop> {
    let Some(given) = cx.request.field("oauth_query").filter(|value| {
        !value.is_null() && value.as_bool() != Some(false) && value.as_str() != Some("") && value.as_f64() != Some(0.0)
    }) else {
        return Ok(None);
    };
    let refuse = || {
        let body = bytes::Bytes::from_static(br#"{"error":"invalid_signature"}"#);
        Stop::Said(Box::new(bare(400, body)))
    };
    let text = given.as_str().ok_or_else(refuse)?;
    let text = text.strip_prefix('?').unwrap_or(text);
    let pairs: Vec<(String, String)> = url::form_urlencoded::parse(text.as_bytes()).into_owned().collect();
    let first = |name: &str| pairs.iter().find(|(known, _)| known == name).map(|(_, value)| value.as_str());
    let form = |pairs: &[&(String, String)]| {
        url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs(pairs.iter().map(|(name, value)| (name, value)))
            .finish()
    };
    let mut signed: Vec<&(String, String)> = pairs.iter().filter(|(name, _)| name != "sig").collect();
    signed.sort_by(|a, b| {
        a.0.encode_utf16().cmp(b.0.encode_utf16()).then_with(|| a.1.encode_utf16().cmp(b.1.encode_utf16()))
    });
    let url_safe = |text: &str| text.trim_end_matches('=').replace('+', "-").replace('/', "_");
    let ours = url_safe(&cx.app.keys.signature(&form(&signed)));
    let theirs = first("sig").map(|sig| url_safe(&sig.replace(' ', "+")));
    let expires = first("exp").map_or(0.0, js::number);
    if pairs.iter().filter(|(name, _)| name == "sig").count() != 1
        || !theirs.is_some_and(|theirs| secrets::same(theirs.as_bytes(), ours.as_bytes()))
        || !(expires * 1000.0 >= At::now().0 as f64)
    {
        return Err(refuse());
    }
    let asked: Vec<&(String, String)> =
        pairs.iter().filter(|(name, _)| !["sig", "exp", "ba_iat", "ba_pl"].contains(&name.as_str())).collect();
    let mut context = vec![("query".to_owned(), Json::String(form(&asked)))];
    if let Some(at) = first("ba_iat").map(js::number).filter(|at| at.is_finite() && *at > 0.0) {
        context.push(("signedQueryIssuedAtMs".to_owned(), Json::Number(at.trunc())));
    }
    Ok(Some(Json::Object(context)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_is_put_on_an_address_as_node_puts_it() {
        let with = |to| with_error(to, "no_code", None);
        assert_eq!(with("/e"), "/e?error=no_code");
        assert_eq!(with("/e?a=1#top"), "/e?a=1&error=no_code#top");
        assert_eq!(with("/a/../e?"), "/e?error=no_code");
        assert_eq!(with("https://rmhstudios.com"), "https://rmhstudios.com/?error=no_code");
        assert_eq!(with_error("/e", "access_denied", Some("no thanks")), "/e?error=access_denied&error_description=no+thanks");
    }
}
