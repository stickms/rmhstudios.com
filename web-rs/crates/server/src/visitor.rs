//! What a request says about its reader: the cookies and headers that decide which page they get and who may keep it.

use http::{HeaderMap, header};
use site_ui::i18n::URL_LOCALES;

#[derive(Debug, Default, PartialEq)]
pub struct Visitor<'a> {
    /// They may be signed in: the app says whether the cookie still names anyone.
    pub session: bool,
    /// They chose fonts of their own on this device.
    pub fonts: bool,
    pub data_saver: bool,
    /// Their browser cannot run the compiled code, so React answers the ways in (`withoutCode`, `client/pages.js`).
    pub plain: bool,
    /// The stylesheets this browser says it holds: the whole cookie (`rmh-css=…`).
    css: Option<&'a str>,
    /// The language they picked on the site (`rmh-lang`).
    chosen: Option<&'a str>,
    /// A cookie that changes the document: it must not be kept for anyone else.
    pub private: bool,
    accepts: Option<&'a str>,
}

impl<'a> Visitor<'a> {
    pub fn of(headers: &'a HeaderMap) -> Self {
        let text = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
        let mut visitor = Visitor {
            data_saver: text("save-data").is_some_and(|v| v.trim().eq_ignore_ascii_case("on")),
            accepts: text("accept-language"),
            ..Visitor::default()
        };
        for value in headers.get_all(header::COOKIE) {
            let Ok(value) = value.to_str() else {
                visitor.session = true;
                continue;
            };
            // Anywhere in the header, as `server/nitro/anon-html-cache.ts` looks: the names carry prefixes.
            visitor.session |= ["session_token", "session_data"].iter().any(|name| value.contains(name));
            visitor.fonts |= value.contains("rmh-fonts=");
            visitor.private |= ["rmh-lang=", "rmh-css="].iter().any(|name| value.contains(name));
            visitor.css = visitor.css.or(value.split(';').map(str::trim).find(|pair| pair.starts_with("rmh-css=")));
            for (name, value) in value.split(';').filter_map(|pair| pair.trim().split_once('=')) {
                match (name, value.trim()) {
                    ("rmh-lang", code) => visitor.chosen = Some(code),
                    ("rmh-react", "1") => visitor.plain = true,
                    ("rmh-data-saver", "on") => visitor.data_saver = true,
                    ("rmh-data-saver", "off") => visitor.data_saver = false,
                    _ => {}
                }
            }
        }
        visitor
    }

    /// Whether this browser holds the current stylesheets, whose cookie is `current`.
    pub fn has_css(&self, current: &str) -> bool {
        self.css == Some(current)
    }

    /// The language of a page whose address names none (`lib/i18n/resolve.ts`): the one they picked, else the first
    /// their browser asks for that the site has.
    pub fn language(&self) -> &'static str {
        self.chosen.and_then(known).or_else(|| self.asked_for()).unwrap_or("en")
    }

    fn asked_for(&self) -> Option<&'static str> {
        self.accepts?.split(',').find_map(|part| {
            let tag = part.split(';').next()?.trim();
            known(&tag.split('-').next()?.to_ascii_lowercase())
        })
    }
}

fn known(code: &str) -> Option<&'static str> {
    if code == "en" { Some("en") } else { URL_LOCALES.into_iter().find(|c| *c == code) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(pairs: &[(&'static str, &'static str)]) -> HeaderMap {
        pairs.iter().map(|(k, v)| (http::HeaderName::from_static(k), http::HeaderValue::from_static(v))).collect()
    }

    #[test]
    fn a_session_is_seen_under_any_name() {
        for cookie in ["better-auth.session_token=x", "a=1; __Secure-better-auth.session_data=x"] {
            assert!(Visitor::of(&headers(&[("cookie", cookie)])).session, "{cookie}");
        }
        let visitor = headers(&[("cookie", "rmh-theme=dark; rmh-fonts=inter")]);
        assert!(!Visitor::of(&visitor).session && Visitor::of(&visitor).fonts && !Visitor::of(&visitor).plain);
        assert!(Visitor::of(&headers(&[("cookie", "a=1; rmh-react=1")])).plain);
    }

    #[test]
    fn the_chosen_language_wins_then_the_browsers() {
        let language = |pairs: &[_]| Visitor::of(&headers(pairs)).language();
        assert_eq!(language(&[("accept-language", "de-DE,de;q=0.9,pt-BR;q=0.8,en;q=0.7")]), "pt");
        assert_eq!(language(&[("accept-language", "en-GB,es;q=0.9")]), "en");
        assert_eq!(language(&[("cookie", "rmh-lang=ja"), ("accept-language", "es")]), "ja");
        assert_eq!(language(&[("cookie", "rmh-lang=xx"), ("accept-language", "es")]), "es");
        assert_eq!(language(&[]), "en");
    }

    #[test]
    fn the_data_saver_setting_beats_the_browsers_header() {
        let saver = |pairs: &[_]| Visitor::of(&headers(pairs)).data_saver;
        assert!(saver(&[("save-data", "on")]) && saver(&[("cookie", "rmh-data-saver=on")]));
        assert!(!saver(&[("save-data", "on"), ("cookie", "rmh-data-saver=off")]));
    }
}
