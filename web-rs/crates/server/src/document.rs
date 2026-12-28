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
use time::OffsetDateTime;

use crate::bridge::Bridge;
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
    drawn: RwLock<HashMap<Key, Arc<Document>>>,
}

type Key = (&'static str, &'static str, Option<&'static str>);

impl Documents {
    pub fn new(bridge: &'static Bridge) -> Self {
        Self { bridge, drawn: RwLock::default() }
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
        let draw = AssertUnwindSafe(|| draw(self.bridge, page, self.bridge.locale(language), address, year));
        let document = Arc::new(catch_unwind(draw).ok()?);
        self.drawn.write().unwrap_or_else(|e| e.into_inner()).insert(key, document.clone());
        Some(document)
    }
}

/// Who may keep a page, and for how long (`decideCacheControl` in `server/nitro/anon-html-cache.ts`).
pub fn cache_control(page: &Page, visitor: &Visitor, address: Option<&str>) -> &'static str {
    let shared = page.seo.is_some()
        && !visitor.data_saver
        && !visitor.private
        && (address.is_some() || visitor.language() == "en");
    if shared { "public, max-age=0, s-maxage=30, stale-while-revalidate=120" } else { "private, no-cache" }
}

fn draw(bridge: &'static Bridge, page: &Page, locale: Locale, address: Option<&'static str>, year: i32) -> Document {
    let body = page.body(locale, address, year);
    let mut html = String::with_capacity(body.len() + 32 * 1024);
    let _ = write!(html, r#"<!DOCTYPE html><html lang="{}" dir="{}"><head>"#, locale.code, locale.dir());
    head(&mut html, bridge, page, locale, address);
    let _ = write!(
        html,
        r#"</head><body class="font-body antialiased"><script>{}</script>{body}</body></html>"#,
        bridge.prepaint.body
    );

    let digest = Sha256::digest(html.as_bytes());
    let mut headers = HeaderMap::new();
    let mut set = |name: &'static str, value: &str| match HeaderValue::from_str(value) {
        Ok(value) => drop(headers.insert(name, value)),
        Err(_) => eprintln!("[rmh-web] not a header value for {name}: {value}"),
    };
    set("content-type", "text/html; charset=utf-8");
    set("content-language", locale.code);
    set("etag", &format!("\"{}\"", BASE64_URL_SAFE_NO_PAD.encode(&digest[..12])));
    set(
        "link",
        &format!(
            r#"<{}>; rel=preload; as=style, <{}>; rel=preload; as=font; type="font/woff2"; crossorigin"#,
            bridge.site_sheet, bridge.latin_font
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

fn head(out: &mut String, bridge: &Bridge, page: &Page, locale: Locale, address: Option<&'static str>) {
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
    for sheet in &bridge.css[page.route] {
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
    let _ = write!(
        out,
        r#"<link rel="preload" as="font" type="font/woff2" href="{}" crossorigin="anonymous"><link rel="canonical" href="{url}">"#,
        bridge.latin_font
    );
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
        bridge.prepaint.config, bridge.prepaint.head, bridge.json_ld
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
        let document = Documents::new(for_tests()).get(page, language, address).unwrap();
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
        let document = Documents::new(for_tests()).get(find("/terms").unwrap().0, "en", None).unwrap();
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
