//! Whose page may post here and where a browser may be sent (`api/middlewares/origin-check.mjs`,
//! `auth/trusted-origins.mjs`). The patterns of this site are whole origins, which `Config` makes sure of.

use super::Config;
use super::wire::{Request, Stop, refused};
use crate::js::Json;

/// `new URL(url).origin === pattern`, for http and https.
fn is_of(config: &Config, url: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url) else { return false };
    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }
    let origin = parsed.origin().ascii_serialization();
    config.trusted.contains(&origin)
}

/// `isSafeRelativeURL`.
fn is_safe_path(url: &str) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or(url).to_ascii_lowercase();
    url.starts_with('/')
        && !url.starts_with("//")
        && !url.contains('\\')
        && !url.chars().any(|c| c <= '\u{1f}' || ('\u{7f}'..='\u{9f}').contains(&c))
        && !path.contains("%2f")
        && !path.contains("%5c")
}

/// `isTrustedOrigin(url, { allowRelativePaths: true })`: where a browser may be sent.
pub fn may_go(config: &Config, url: &str) -> bool {
    if url.starts_with('/') { is_safe_path(url) } else { is_of(config, url) }
}

/// The refusal for a redirect target under the name `label`.
pub fn refusal_of(label: &str) -> Stop {
    let (code, name) = match label {
        "redirectURL" => ("INVALID_REDIRECT_URL", "redirectURL"),
        "errorCallbackURL" => ("INVALID_ERROR_CALLBACK_URL", "errorCallbackURL"),
        "newUserCallbackURL" => ("INVALID_NEW_USER_CALLBACK_URL", "newUserCallbackURL"),
        _ => ("INVALID_CALLBACK_URL", "callbackURL"),
    };
    refused(403, code, &format!("Invalid {name}"))
}

/// `originCheck(getValue)`, on a handler that is asked with `GET`: `callbackURL` of the query or of a link.
pub fn require_may_go(config: &Config, url: &str, label: &str) -> Result<(), Stop> {
    if url.is_empty() || may_go(config, url) { Ok(()) } else { Err(refusal_of(label)) }
}

/// `validateOrigin`: the page that posted is one of ours. `force`: even without a cookie.
fn origin(config: &Config, request: &Request, force: bool) -> Result<(), Stop> {
    if !force && !request.headers.contains_key("cookie") {
        return Ok(());
    }
    let named = request.header("origin").filter(|value| !value.is_empty());
    let given = named.clone().or_else(|| request.header("referer")).unwrap_or_default();
    // A page that hides its origin but is this one by the browser's word: the address that was asked.
    let asked = (named.as_deref() == Some("null")
        && request.header("sec-fetch-site").as_deref() == Some("same-origin"))
    .then(|| request.header("host").map(|host| format!("http://{host}")))
    .flatten();
    let given = asked.unwrap_or(given);
    if given.is_empty() || given == "null" {
        return Err(refused(403, "MISSING_OR_NULL_ORIGIN", "Missing or null Origin"));
    }
    if !is_of(config, &given) {
        return Err(refused(403, "INVALID_ORIGIN", "Invalid origin"));
    }
    Ok(())
}

/// A value JavaScript takes for one: what is empty, zero or false is not looked at.
fn looked(value: Option<&Json>) -> Option<&Json> {
    value.filter(|value| {
        !value.is_null() && value.as_bool() != Some(false) && value.as_str() != Some("") && value.as_f64() != Some(0.0)
    })
}

/// `originCheckMiddleware`, on every request that is no `GET`.
pub fn check(config: &Config, request: &Request) -> Result<(), Stop> {
    origin(config, request, false)?;
    let check = |value: Option<&Json>, label: &str| {
        let Some(value) = looked(value) else { return Ok(()) };
        let Some(url) = value.as_str() else {
            return Err(super::wire::said(400, Some(&format!("Invalid {label}: expected a string")), None));
        };
        if may_go(config, url) { Ok(()) } else { Err(refusal_of(label)) }
    };
    // `body?.callbackURL || query?.callbackURL`.
    match looked(request.field("callbackURL")) {
        Some(value) => check(Some(value), "callbackURL")?,
        None => {
            if let Some(url) = request.query("callbackURL") {
                require_may_go(config, url, "callbackURL")?;
            }
        }
    }
    check(request.field("redirectTo"), "redirectURL")?;
    check(request.field("errorCallbackURL"), "errorCallbackURL")?;
    check(request.field("newUserCallbackURL"), "newUserCallbackURL")?;
    Ok(())
}

/// `formCsrfMiddleware`: a sign-in or a sign-up without a cookie must still not be another site's doing.
pub fn check_form(config: &Config, request: &Request) -> Result<(), Stop> {
    if request.headers.contains_key("cookie") {
        return origin(config, request, false);
    }
    let fetch = |name: &str| request.header(name).filter(|value| !value.trim().is_empty());
    let (site, mode, dest) = (fetch("sec-fetch-site"), fetch("sec-fetch-mode"), fetch("sec-fetch-dest"));
    if site.is_some() || mode.is_some() || dest.is_some() {
        if site.as_deref() == Some("cross-site") && mode.as_deref() == Some("navigate") {
            let text = "Cross-site navigation login blocked. This request appears to be a CSRF attack.";
            return Err(refused(403, "CROSS_SITE_NAVIGATION_LOGIN_BLOCKED", text));
        }
        return origin(config, request, true);
    }
    if ["origin", "referer"].iter().any(|name| request.header(name).is_some_and(|value| !value.is_empty())) {
        return origin(config, request, true);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_browser_is_sent_to_our_pages_alone() {
        let config = Config {
            trusted: vec!["https://rmhstudios.com".to_owned()],
            ..Config::from_environment("s", "https://rmhstudios.com").unwrap()
        };
        for url in ["/", "/login?x=%2F", "https://rmhstudios.com/a", "https://RMHSTUDIOS.com:443/a"] {
            assert!(may_go(&config, url), "{url}");
        }
        for url in [
            "//evil.test",
            "/\\evil.test",
            "/%2fevil.test",
            "/a\n",
            "evil.test",
            "https://evil.test",
            "https://rmhstudios.com.evil.test",
            "https://rmhstudios.com@evil.test",
            "http://rmhstudios.com",
            "javascript:alert(1)",
        ] {
            assert!(!may_go(&config, url), "{url}");
        }
    }
}
