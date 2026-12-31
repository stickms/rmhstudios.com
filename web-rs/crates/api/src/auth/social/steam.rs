//! Sign in with Steam, which is OpenID 2.0 (`lib/auth/steam.server.ts`, `lib/auth/steam-openid.ts`).

use http::Method;
use serde::Serialize;

use super::super::session;
use super::super::wire::{self, Checks, Cx, Stop, invalid, ok, said};
use super::found;
use super::link;
use super::providers::{Info, Tokens, fetch};
use super::state;
use crate::js::{self, Json};
use crate::reply::Reply;

const ENDPOINT: &str = "https://steamcommunity.com/openid/login";
const OPENID_NS: &str = "http://specs.openid.net/auth/2.0";
const SELECT: &str = "http://specs.openid.net/auth/2.0/identifier_select";
/// Fields the assertion must have signed: anything unsigned could be swapped.
const REQUIRED_SIGNED: [&str; 6] =
    ["op_endpoint", "claimed_id", "identity", "return_to", "response_nonce", "assoc_handle"];

fn off() -> Stop {
    said(404, Some("Steam sign-in is not enabled."), None)
}

fn return_to(cx: &Cx, state: &str) -> String {
    format!("{}/steam/callback?state={}", cx.app.auth.base(), js::encode_component(state))
}

/// `buildSteamLoginUrl`.
fn login_url(return_to: &str, realm: &str) -> String {
    let query = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs([
            ("openid.ns", OPENID_NS),
            ("openid.mode", "checkid_setup"),
            ("openid.return_to", return_to),
            ("openid.realm", realm),
            ("openid.identity", SELECT),
            ("openid.claimed_id", SELECT),
        ])
        .finish();
    format!("{ENDPOINT}?{query}")
}

/// Both ways out: `/sign-in/steam` and `/link/steam`.
async fn send_off(cx: &mut Cx, linking: bool) -> Result<Reply, Stop> {
    let mut checks = Checks::object(&cx.request)?;
    let callback = checks.optional_string(&cx.request, "callbackURL").map(str::to_owned);
    let error = checks.optional_string(&cx.request, "errorCallbackURL").map(str::to_owned);
    let new_user =
        if linking { None } else { checks.optional_string(&cx.request, "newUserCallbackURL").map(str::to_owned) };
    checks.done()?;
    if cx.app.auth.steam_key.is_none() {
        return Err(off());
    }
    let link = if linking {
        // The row, which the recent sign-in rule has just read; asked again only where it found none.
        let signed = match cx.session.clone() {
            Some(signed) => signed,
            None => session::current(cx, true).await?.ok_or_else(|| wire::empty(401))?,
        };
        Some(state::link_of(cx, &signed, false)?)
    } else {
        None
    };
    let made = state::Make {
        additional: &[],
        callback_url: callback.as_deref(),
        error_url: error.as_deref(),
        new_user_url: new_user.as_deref(),
        request_sign_up: None,
        link,
        context: None,
    };
    let (value, _) = state::generate(cx, made).await?;
    #[derive(Serialize)]
    struct Url {
        url: String,
        redirect: bool,
    }
    ok(&Url { url: login_url(&return_to(cx, &value), &cx.app.auth.site), redirect: true })
}

pub async fn sign_in(cx: &mut Cx) -> Result<Reply, Stop> {
    send_off(cx, false).await
}

pub async fn link(cx: &mut Cx) -> Result<Reply, Stop> {
    send_off(cx, true).await
}

#[derive(Debug, PartialEq)]
pub struct Assertion {
    /// SteamID64, 17 digits.
    pub steam_id: String,
    /// What is posted back to Steam to have it say whether it made this.
    pub verification: String,
}

/// `parseSteamAssertion`. The error is the code for the error page.
pub fn assertion(params: &[(String, String)], expected: &str) -> Result<Assertion, &'static str> {
    const BAD: &str = "steam_invalid_assertion";
    let get = |key: &str| {
        let name = format!("openid.{key}");
        params.iter().find(|(known, _)| *known == name).map(|(_, value)| value.as_str())
    };
    if get("mode") == Some("cancel") {
        return Err("access_denied");
    }
    if get("ns") != Some(OPENID_NS)
        || get("mode") != Some("id_res")
        || get("sig").is_none_or(str::is_empty)
        || get("op_endpoint") != Some(ENDPOINT)
        || get("return_to") != Some(expected)
    {
        return Err(BAD);
    }
    let claimed = get("claimed_id").ok_or(BAD)?;
    let steam_id = claimed.strip_prefix("https://steamcommunity.com/openid/id/").ok_or(BAD)?;
    if steam_id.len() != 17 || !steam_id.bytes().all(|b| b.is_ascii_digit()) || get("identity") != Some(claimed) {
        return Err(BAD);
    }
    let signed: Vec<&str> = get("signed").unwrap_or_default().split(',').collect();
    if !REQUIRED_SIGNED.iter().all(|field| signed.contains(field)) {
        return Err(BAD);
    }
    // Every `openid.*` field goes back as it came but for the mode.
    let verification = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(params.iter().filter(|(name, _)| name.starts_with("openid.")).map(|(name, value)| {
            (name.as_str(), if name == "openid.mode" { "check_authentication" } else { value.as_str() })
        }))
        .finish();
    Ok(Assertion { steam_id: steam_id.to_owned(), verification })
}

/// `isValidVerificationResponse`: only an exact `is_valid:true` counts.
pub fn is_valid(body: &str) -> bool {
    let (mut ns, mut valid) = (false, false);
    for line in body.split('\n') {
        let Some((key, value)) = line.split_once(':') else { continue };
        match js::trim(key) {
            "ns" => ns = js::trim(value) == OPENID_NS,
            "is_valid" => valid = js::trim(value) == "true",
            _ => {}
        }
    }
    ns && valid
}

/// `verifyWithSteam`.
async fn verified(body: String) -> bool {
    let headers = [("content-type", "application/x-www-form-urlencoded;charset=UTF-8")];
    match fetch(Method::POST, ENDPOINT, &headers, Some(body)).await {
        Ok((status, body)) => (200..300).contains(&status) && is_valid(&String::from_utf8_lossy(&body)),
        Err(_) => false,
    }
}

/// `fetchSteamProfile`: the name and the picture, or nothing.
async fn profile(key: &str, steam_id: &str) -> Option<(String, Option<String>)> {
    let query = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs([("key", key), ("steamids", steam_id)])
        .finish();
    let url = format!("https://api.steampowered.com/ISteamUser/GetPlayerSummaries/v2/?{query}");
    let (status, body) = fetch(Method::GET, &url, &[], None).await.ok()?;
    if !(200..300).contains(&status) {
        return None;
    }
    let body = Json::parse(&body)?;
    let players = body.get("response")?.get("players")?.as_array()?;
    let player = players.iter().find(|player| player.get("steamid").and_then(Json::as_str) == Some(steam_id))?;
    let name = js::trim(player.get("personaname")?.as_str()?);
    if name.is_empty() {
        return None;
    }
    let image = player.get("avatarfull").and_then(Json::as_str).filter(|url| url.starts_with("https://"));
    Some((js::head(name, 64).to_owned(), image.map(str::to_owned)))
}

/// `new URL(errorURL, baseURL)` with `searchParams.set('error', code)`.
fn failed(cx: &Cx, to: &str, code: &str) -> Reply {
    let Ok(mut url) = url::Url::parse(&cx.app.auth.base()).and_then(|base| base.join(to)) else {
        return found("/");
    };
    let mut pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
    match pairs.iter().position(|(name, _)| name == "error") {
        Some(at) => {
            pairs[at].1 = code.to_owned();
            let mut place = 0;
            pairs.retain(|(name, _)| {
                place += 1;
                name != "error" || place == at + 1
            });
        }
        None => pairs.push(("error".to_owned(), code.to_owned())),
    }
    let query = url::form_urlencoded::Serializer::new(String::new()).extend_pairs(pairs).finish();
    url.set_query(Some(&query));
    found(url.as_str())
}

pub async fn callback(cx: &mut Cx) -> Result<Reply, Stop> {
    let mut issues: Vec<(String, String)> = Vec::new();
    for (name, _) in &cx.request.query {
        let at = format!("query.{name}");
        if cx.request.queries(name) > 1 && !issues.iter().any(|(known, _)| *known == at) {
            issues.push((at, "Invalid input: expected string, received array".to_owned()));
        }
    }
    if !issues.is_empty() {
        return Err(invalid(&issues));
    }
    let Some(key) = cx.app.auth.steam_key.clone() else { return Err(off()) };
    let value = cx.request.query("state").unwrap_or_default().to_owned();
    if value.is_empty() {
        let to = state::with_error(&state::error_page(&cx.app.auth), "state_not_found", None);
        return Ok(found(&to));
    }
    let state = state::parse(cx, &value).await?;
    let made = match assertion(&cx.request.query, &return_to(cx, &value)) {
        Ok(made) => made,
        Err(code) => return Ok(failed(cx, &state.error_url, code)),
    };
    if !verified(made.verification).await {
        return Ok(failed(cx, &state.error_url, "steam_verification_failed"));
    }
    let id = made.steam_id;
    let account = link::Account { provider: "steam", account_id: id.clone(), tokens: Tokens::default() };
    if let Some(link) = &state.link {
        // No tokens, no address to confirm: the state is bound to the browser of the member who asked.
        return Ok(match link::attach(cx, &link.user_id, &account).await? {
            Ok(()) => found(&state.callback_url),
            Err(code) => failed(cx, &state.error_url, code),
        });
    }
    let known = profile(&key, &id).await;
    // `overrideUserInfo`: never with the name that stands in when Steam would not say.
    let refresh = known.is_some();
    let (name, image) = known.unwrap_or_else(|| ("Steam user".to_owned(), None));
    let info = Info {
        id: Some(id.clone()),
        name,
        // `placeholderEmail`: Steam shares none, and this one can never join an account by itself.
        email: Some(format!("{id}@steam.placeholder.invalid")),
        email_verified: false,
        image: Some(image),
        user: Json::Null,
        data: Json::Null,
    };
    match link::sign_in(cx, &info, &account, refresh).await? {
        Ok(done) => {
            session::set_cookies(cx, &done.session, &done.user, None)?;
            let to = done.registered.then_some(state.new_user_url.as_deref()).flatten().filter(|url| !url.is_empty());
            Ok(found(to.unwrap_or(&state.callback_url)))
        }
        Err(code) => Ok(failed(cx, &state.error_url, code)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RETURN_TO: &str = "https://rmhstudios.com/api/auth/steam/callback?state=abc123";
    const CLAIMED: &str = "https://steamcommunity.com/openid/id/76561197960287930";

    fn made(change: &[(&str, &str)]) -> Vec<(String, String)> {
        let mut all: Vec<(String, String)> = [
            ("state", "abc123"),
            ("openid.ns", OPENID_NS),
            ("openid.mode", "id_res"),
            ("openid.op_endpoint", ENDPOINT),
            ("openid.claimed_id", CLAIMED),
            ("openid.identity", CLAIMED),
            ("openid.return_to", RETURN_TO),
            ("openid.response_nonce", "n"),
            ("openid.assoc_handle", "1234567890"),
            ("openid.signed", "signed,op_endpoint,claimed_id,identity,return_to,response_nonce,assoc_handle"),
            ("openid.sig", "c2lnbmF0dXJl"),
        ]
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .to_vec();
        for (name, value) in change {
            all.retain(|(known, _)| known != name);
            if !value.is_empty() {
                all.push(((*name).to_owned(), (*value).to_owned()));
            }
        }
        all
    }

    #[test]
    fn an_assertion_is_taken_only_when_it_is_of_this_flow() {
        let good = assertion(&made(&[]), RETURN_TO).unwrap();
        assert_eq!(good.steam_id, "76561197960287930");
        assert!(good.verification.contains("openid.mode=check_authentication"));
        assert!(!good.verification.contains("state=abc123&"));
        assert_eq!(assertion(&made(&[("openid.mode", "cancel")]), RETURN_TO), Err("access_denied"));
        for change in [
            ("openid.ns", "x"),
            ("openid.mode", "checkid_setup"),
            ("openid.sig", ""),
            ("openid.op_endpoint", "https://evil.test/openid/login"),
            ("openid.return_to", "https://rmhstudios.com/api/auth/steam/callback?state=other"),
            ("openid.claimed_id", "https://evil.test/openid/id/76561197960287930"),
            ("openid.claimed_id", "https://steamcommunity.com/openid/id/765611979602879301"),
            ("openid.identity", "https://steamcommunity.com/openid/id/76561197960287931"),
            ("openid.signed", "op_endpoint,claimed_id,identity,return_to,response_nonce"),
        ] {
            assert_eq!(assertion(&made(&[change]), RETURN_TO), Err("steam_invalid_assertion"), "{change:?}");
        }
    }

    #[test]
    fn steam_must_say_yes_in_so_many_words() {
        assert!(is_valid(&format!("ns:{OPENID_NS}\nis_valid:true\n")));
        for body in ["is_valid:true\n", &format!("ns:{OPENID_NS}\nis_valid:false\n"), "", "ns:x\nis_valid:true"] {
            assert!(!is_valid(body), "{body:?}");
        }
    }
}
