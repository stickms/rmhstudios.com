//! A page as a whole HTML document, and the headers it is sent with.

use std::collections::HashMap;
use std::fmt::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, RwLock};

use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use bytes::Bytes;
use http::{HeaderMap, HeaderValue, header};
use serde_json::json;
use sha2::{Digest, Sha256};
use site_ui::Page;
use site_ui::i18n::{Locale, URL_LOCALES};
use site_ui::pages::with_locale;
use site_ui::viewer::Viewer;
use time::OffsetDateTime;

use crate::bridge::Bridge;
use crate::client::{BASE, Entry};
use crate::proxy::{Fonts, ViewerPage};
use crate::visitor::Visitor;

const SITE: &str = "https://rmhstudios.com";

pub struct Document {
    pub html: Bytes,
    pub headers: HeaderMap,
    year: i32,
}

/// Every page drawn so far. A page is the same for each reader who gets it, so it is drawn once per language.
pub struct Documents {
    bridge: &'static Bridge,
    client: Option<Entry>,
    drawn: RwLock<HashMap<Key, Arc<Document>>>,
}

type Key = (&'static str, &'static str, Option<&'static str>);

impl Documents {
    pub fn new(bridge: &'static Bridge, client: Option<Entry>) -> Self {
        Self { bridge, client, drawn: RwLock::default() }
    }

    /// The page for one reader, never kept.
    pub fn personal(
        &self,
        page: &'static Page,
        language: &'static str,
        address: Option<&'static str>,
        viewer: ViewerPage,
    ) -> Option<Document> {
        self.draw(page, language, address, OffsetDateTime::now_utc().year(), Some(viewer))
    }

    fn draw(
        &self,
        page: &'static Page,
        language: &'static str,
        address: Option<&'static str>,
        year: i32,
        viewer: Option<ViewerPage>,
    ) -> Option<Document> {
        let locale = self.bridge.locale(language);
        catch_unwind(AssertUnwindSafe(|| draw(self.bridge, self.client.as_ref(), page, locale, address, year, viewer)))
            .ok()
    }

    /// `address` is the language the address names, and `language` the one to draw in. None if drawing it panicked
    /// (the message is on stderr), and then React draws it.
    pub fn get(
        &self,
        page: &'static Page,
        language: &'static str,
        address: Option<&'static str>,
    ) -> Option<Arc<Document>> {
        let year = OffsetDateTime::now_utc().year();
        let key = (page.path, language, address);
        if let Some(document) = self.drawn.read().unwrap_or_else(|e| e.into_inner()).get(&key)
            && document.year == year
        {
            return Some(document.clone());
        }
        let document = Arc::new(self.draw(page, language, address, year, None)?);
        self.drawn.write().unwrap_or_else(|e| e.into_inner()).insert(key, document.clone());
        Some(document)
    }
}

/// A signed-in reader's page (`AUTHENTICATED_CACHE_CONTROL` in `server/nitro/anon-html-cache.ts`).
pub const PERSONAL: &str = "private, no-cache, max-age=0, must-revalidate";

/// Who may keep a page, and for how long (`decideCacheControl` in `server/nitro/anon-html-cache.ts`).
pub fn cache_control(page: &Page, visitor: &Visitor, address: Option<&str>) -> &'static str {
    let shared = page.seo.is_some()
        && !visitor.data_saver
        && !visitor.private
        && (address.is_some() || visitor.language() == "en");
    if shared { "public, max-age=0, s-maxage=30, stale-while-revalidate=120" } else { "private, no-cache" }
}

fn draw(
    bridge: &'static Bridge,
    client: Option<&Entry>,
    page: &Page,
    locale: Locale,
    address: Option<&'static str>,
    year: i32,
    viewer: Option<ViewerPage>,
) -> Document {
    let (viewer, own) = match viewer {
        Some(ViewerPage { viewer, prepaint, fonts }) => (viewer, Some(Own { prepaint, fonts })),
        None => (Viewer::default(), None),
    };
    let body = page.body(locale, address, year, viewer);
    // A page with nothing to run loads no script at all.
    let client = client.filter(|_| body.contains("<leptos-island"));
    let mut html = String::with_capacity(body.len() + 32 * 1024);
    let _ = write!(html, r#"<!DOCTYPE html><html lang="{}" dir="{}""#, locale.code, locale.dir());
    for (slot, face) in own.iter().flat_map(|own| &own.fonts.chosen) {
        let _ = write!(html, r#" data-font-{slot}="{}""#, Escaped(face));
    }
    html.push_str("><head>");
    head(&mut html, bridge, page, locale, address, own.as_ref());
    if let Some(Entry { js, wasm }) = client {
        let _ = write!(
            html,
            concat!(
                r#"<link rel="modulepreload" href="{}{}">"#,
                r#"<link rel="preload" as="fetch" type="application/wasm" href="{}{}" crossorigin="anonymous">"#,
                "<style>leptos-island,leptos-children{{display:contents}}</style>",
            ),
            BASE, js, BASE, wasm
        );
    }
    let _ =
        write!(html, r#"</head><body class="font-body antialiased"><script>{}</script>{body}"#, bridge.prepaint.body);
    if let Some(Entry { js, .. }) = client {
        if let Some(words) = locale.island_words() {
            let words = words.replace('<', "\\u003c");
            let _ = write!(html, r#"<script type="application/json" id="rmh-words">{words}</script>"#);
        }
        let _ = write!(html, r#"<script type="module" src="{BASE}{js}"></script>"#);
    }
    html.push_str("</body></html>");

    let mut headers = HeaderMap::new();
    let mut set = |name: &'static str, value: &str| match HeaderValue::from_str(value) {
        Ok(value) => drop(headers.insert(name, value)),
        Err(_) => eprintln!("[rmh-web] not a header value for {name}: {value}"),
    };
    set("content-type", "text/html; charset=utf-8");
    set("content-language", locale.code);
    if own.is_none() {
        let digest = Sha256::digest(html.as_bytes());
        set("etag", &format!("\"{}\"", BASE64_URL_SAFE_NO_PAD.encode(&digest[..12])));
    }
    let font = own.as_ref().and_then(|own| own.fonts.preloads.first()).unwrap_or(&bridge.latin_font);
    set(
        "link",
        &format!(
            r#"<{}>; rel=preload; as=style, <{}>; rel=preload; as=font; type="font/woff2"; crossorigin"#,
            bridge.site_sheet, font
        ),
    );
    if address.is_none() {
        set("vary", "Accept-Language");
    }
    set("x-content-type-options", "nosniff");
    set("referrer-policy", "strict-origin-when-cross-origin");
    set("x-permitted-cross-domain-policies", "none");
    set("content-security-policy", &bridge.csp.enforced);
    set("content-security-policy-report-only", &bridge.csp.report_only);
    set("reporting-endpoints", &bridge.csp.reporting_endpoints);
    Document { html: html.into(), headers, year }
}

/// Whether the reader already has this document. Apache adds `-gzip` (or `-br`) to the tag of one it compressed.
pub fn is_fresh(document: &Document, request: &HeaderMap) -> bool {
    let tag = document.headers.get(header::ETAG).and_then(|v| v.to_str().ok()).unwrap_or_default();
    let tag = tag.trim_matches('"');
    request.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()).is_some_and(|sent| {
        sent.split(',').any(|one| {
            let one = one.trim().trim_start_matches("W/").trim_matches('"');
            one == tag || one.strip_suffix("-gzip").or_else(|| one.strip_suffix("-br")) == Some(tag)
        })
    })
}

/// What of the head is one reader's.
struct Own {
    prepaint: String,
    fonts: Fonts,
}

fn head(
    out: &mut String,
    bridge: &Bridge,
    page: &Page,
    locale: Locale,
    address: Option<&'static str>,
    own: Option<&Own>,
) {
    // An address that names no language has one head, in English, whatever language its reader gets.
    let head_locale = if address.is_some() { locale } else { Locale::ENGLISH };
    let (title, description) = page.words(head_locale.t("seo"));
    let url = match address {
        Some(code) => format!("{SITE}{}", with_locale(code, page.path)),
        None => format!("{SITE}{}", page.path),
    };
    let image = format!("{SITE}{}?v={}", page.card, bridge.card_version);

    out.push_str(r#"<meta charset="utf-8">"#);
    meta(out, "name", "viewport", "width=device-width, initial-scale=1, viewport-fit=cover");
    // The faces' sheets come right after the site's own, as the root route links them.
    let (site, rest) = bridge.css[page.route].split_at(1);
    let faces = own.map(|own| own.fonts.sheets.as_slice()).unwrap_or_default();
    for sheet in site.iter().chain(faces).chain(rest) {
        let _ = write!(out, r#"<link rel="stylesheet" href="{sheet}">"#);
    }
    let _ = write!(out, "<title>{}</title>", Escaped(title));
    for (kind, name, content) in [
        ("name", "description", description),
        ("property", "og:title", title),
        ("property", "og:description", description),
        ("property", "og:type", "website"),
        ("property", "og:url", &url),
        ("property", "og:image", &image),
        ("property", "og:image:width", "1200"),
        ("property", "og:image:height", "630"),
        // The picture is drawn from the English page, so its text is described in English.
        ("property", "og:image:alt", page.title),
        ("property", "og:site_name", "RMH Studios"),
        ("property", "og:locale", og_locale(address.unwrap_or("en"))),
        ("name", "twitter:card", "summary_large_image"),
        ("name", "twitter:title", title),
        ("name", "twitter:description", description),
        ("name", "twitter:image", &image),
        ("name", "twitter:image:alt", page.title),
    ] {
        meta(out, kind, name, content);
    }
    out.push_str(concat!(
        r#"<link rel="icon" type="image/svg+xml" href="/favicon.svg">"#,
        // Safari reads neither an SVG icon nor the manifest's: tabs, bookmarks and the Home Screen take these two.
        r#"<link rel="icon" type="image/png" sizes="32x32" href="/favicon-32.png">"#,
        r#"<link rel="apple-touch-icon" sizes="180x180" href="/apple-touch-icon.png">"#,
        r#"<link rel="manifest" href="/manifest.webmanifest">"#,
        r#"<link rel="search" type="application/opensearchdescription+xml" title="RMH Studios" href="/opensearch.xml">"#,
    ));
    let default = std::slice::from_ref(&bridge.latin_font);
    for font in own.map_or(default, |own| &own.fonts.preloads) {
        let _ =
            write!(out, r#"<link rel="preload" as="font" type="font/woff2" href="{font}" crossorigin="anonymous">"#);
    }
    let _ = write!(out, r#"<link rel="canonical" href="{url}">"#);
    if page.seo.is_some() {
        if let Some(code) = address {
            for other in std::iter::once("en").chain(URL_LOCALES).filter(|l| *l != code) {
                meta(out, "property", "og:locale:alternate", og_locale(other));
            }
        }
        let mut alternate = |language: &str, path: &str| {
            let _ = write!(out, r#"<link rel="alternate" hreflang="{language}" href="{SITE}{path}">"#);
        };
        alternate("en", page.path);
        for code in URL_LOCALES {
            alternate(code, &with_locale(code, page.path));
        }
        alternate("x-default", page.path);
    }
    let _ = write!(
        out,
        concat!(
            // The data must come before the script that reads it.
            r#"<script type="application/json" id="rmh-prepaint">{}</script><script>{}</script>"#,
            r#"<script type="application/ld+json">{}</script>"#
        ),
        own.map_or(&bridge.prepaint.config, |own| &own.prepaint),
        bridge.prepaint.head,
        bridge.json_ld
    );
    if let Some(code) = address {
        let node = json!({
            "@context": "https://schema.org",
            "@type": "WebPage",
            "@id": url,
            "url": url,
            "name": title,
            "description": description,
            "inLanguage": code,
            "isPartOf": { "@type": "WebSite", "url": SITE },
        });
        let node = node.to_string().replace('<', "\\u003c");
        let _ = write!(out, r#"<script type="application/ld+json">{node}</script>"#);
    }
    let _ = write!(
        out,
        concat!(
            r#"<script type="speculationrules">{}</script><style>{}</style>"#,
            "<noscript><style>[data-reveal],.reveal{{opacity:1!important;transform:none!important;",
            "filter:none!important}}.store-art__img{{opacity:1!important}}</style></noscript>"
        ),
        bridge.speculation_rules, bridge.view_transition_css
    );
}

fn meta(out: &mut String, kind: &str, name: &str, content: &str) {
    let _ = write!(out, r#"<meta {kind}="{name}" content="{}">"#, Escaped(content));
}

/// `og:locale` names a territory. Portuguese is Brazilian here and Chinese is Simplified.
fn og_locale(code: &str) -> &'static str {
    match code {
        "zh" => "zh_CN",
        "ar" => "ar_AR",
        "hi" => "hi_IN",
        "es" => "es_ES",
        "fr" => "fr_FR",
        "pt" => "pt_BR",
        "ru" => "ru_RU",
        "ja" => "ja_JP",
        _ => "en_US",
    }
}

/// Text made safe inside an element or a double-quoted attribute.
struct Escaped<'a>(&'a str);

impl std::fmt::Display for Escaped<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut rest = self.0;
        while let Some(at) = rest.find(['&', '<', '>', '"']) {
            f.write_str(&rest[..at])?;
            f.write_str(match rest.as_bytes()[at] {
                b'&' => "&amp;",
                b'<' => "&lt;",
                b'>' => "&gt;",
                _ => "&quot;",
            })?;
            rest = &rest[at + 1..];
        }
        f.write_str(rest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bridge::for_tests;
    use site_ui::find;

    fn html(path: &str, language: &'static str) -> String {
        let (page, address) = find(path).unwrap();
        let document = Documents::new(for_tests(), None).get(page, language, address).unwrap();
        String::from_utf8(document.html.to_vec()).unwrap()
    }

    #[test]
    fn an_address_in_a_language_describes_itself_in_it() {
        let html = html("/es/privacy", "es");
        assert!(html.starts_with(r#"<!DOCTYPE html><html lang="es" dir="ltr">"#));
        for part in [
            "<title>Privacidad | RMH Studios</title>",
            r#"<link rel="canonical" href="https://rmhstudios.com/es/privacy">"#,
            r#"<meta property="og:locale" content="es_ES">"#,
            r#"<link rel="alternate" hreflang="x-default" href="https://rmhstudios.com/privacy">"#,
            r#""inLanguage":"es""#,
            r#"href="/es/terms""#,
            r#"href="/roadmap""#,
        ] {
            assert!(html.contains(part), "{part}");
        }
    }

    #[test]
    fn a_reader_in_another_language_keeps_the_pages_own_address() {
        let html = html("/privacy", "es");
        assert!(html.contains(r#"lang="es""#) && html.contains("Privacidad"));
        assert!(html.contains("<title>Privacy Policy | RMH Studios</title>"));
        assert!(html.contains(r#"href="/terms""#) && !html.contains(r#"href="/es/terms""#));
    }

    #[test]
    fn a_member_gets_their_own_page_and_its_script() {
        let client = Entry { js: "site.js".into(), wasm: "site.wasm".into() };
        let documents = Documents::new(for_tests(), Some(client));
        let (page, address) = find("/es/privacy").unwrap();
        let personal = |user: &str| {
            let viewer = serde_json::from_str(&format!(
                r#"{{"user":{user},"layout":null,"prepaint":"{{\"seed\":1}}",
                    "fonts":{{"chosen":{{"main":"a\"b"}},"preloads":["/f.woff2"],"sheets":["/f.css"]}}}}"#
            ));
            documents.personal(page, "es", address, viewer.unwrap()).unwrap()
        };
        let text = |document: &Document| String::from_utf8(document.html.to_vec()).unwrap();

        let member = personal(r#"{"id":"u1","name":"Ada"}"#);
        let html = text(&member);
        for part in [
            r#" data-font-main="a&quot;b">"#,
            r#"<link rel="stylesheet" href="/f.css">"#,
            r#"{"seed":1}"#,
            r#"href="/f.woff2""#,
            r#"<script type="application/json" id="rmh-words">"#,
            r#"<script type="module" src="/assets/rs/site.js"></script>"#,
        ] {
            assert!(html.contains(part), "{part}");
        }
        assert!(!member.headers.contains_key("etag"));

        for html in [text(&personal("null")), text(&documents.get(page, "es", address).unwrap())] {
            assert!(!html.contains("/assets/rs/") && !html.contains("rmh-words"));
        }
    }

    #[test]
    fn only_what_everyone_would_get_is_shared() {
        let headers = |pairs: &[(&'static str, &'static str)]| -> HeaderMap {
            pairs.iter().map(|(k, v)| (http::HeaderName::from_static(k), HeaderValue::from_static(v))).collect()
        };
        let shared = |path: &str, pairs: &[_]| {
            let (page, address) = find(path).unwrap();
            cache_control(page, &Visitor::of(&headers(pairs)), address).starts_with("public")
        };
        assert!(shared("/privacy", &[]) && shared("/es/privacy", &[("accept-language", "fr")]));
        assert!(!shared("/privacy", &[("accept-language", "fr")]));
        assert!(!shared("/privacy", &[("save-data", "on")]) && !shared("/privacy", &[("cookie", "rmh-lang=en")]));
        assert!(!shared("/quotes", &[]));
    }

    #[test]
    fn a_kept_document_is_recognised_after_apache_compressed_it() {
        let document = Documents::new(for_tests(), None).get(find("/terms").unwrap().0, "en", None).unwrap();
        let tag = document.headers[header::ETAG].to_str().unwrap().trim_matches('"').to_owned();
        let sent = |value: String| {
            let headers = HeaderMap::from_iter([(header::IF_NONE_MATCH, HeaderValue::from_str(&value).unwrap())]);
            is_fresh(&document, &headers)
        };
        assert!(sent(format!("\"{tag}\"")) && sent(format!("W/\"{tag}\"")) && sent(format!("\"x\", \"{tag}-gzip\"")));
        assert!(!sent("\"other\"".into()));
    }

    #[test]
    fn text_cannot_leave_its_attribute() {
        assert_eq!(Escaped(r#"a "b" <c> & d"#).to_string(), "a &quot;b&quot; &lt;c&gt; &amp; d");
    }
}
