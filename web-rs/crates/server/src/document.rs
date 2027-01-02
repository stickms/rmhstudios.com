//! A page as a whole HTML document, and the headers it is sent with.

use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, RwLock};

use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use bytes::Bytes;
use http::{HeaderMap, HeaderValue, StatusCode, header};
use serde_json::json;
use sha2::{Digest, Sha256};
use site_ui::ground;
use site_ui::i18n::with_locale;
use site_ui::i18n::{Locale, URL_LOCALES};
use site_ui::page::{Answers, Body, Head, Kept, Reader};
use site_ui::viewer::Viewer;
use site_ui::{Address, Page};
use time::OffsetDateTime;

use crate::bridge::Bridge;
use crate::client::{BASE, Entry};
use crate::critical::Classes;
use crate::play::{Found, Games};
use crate::proxy::{Fonts, ViewerPage};
use crate::visitor::Visitor;

const SITE: &str = "https://rmhstudios.com";

pub struct Document {
    pub html: Bytes,
    pub headers: HeaderMap,
    pub status: StatusCode,
    pub year: i32,
}

/// Draws pages, and keeps those that are the same for every reader who gets them.
pub struct Documents {
    bridge: &'static Bridge,
    client: Option<Entry>,
    drawn: RwLock<HashMap<Key, Arc<Document>>>,
    pub games: Games,
}

type Key = (&'static str, &'static str, Option<&'static str>, bool);

/// A page as asked for: where, in which language, and the language its address names.
pub struct Asked {
    pub page: &'static Page,
    pub address: Address,
    pub language: &'static str,
    pub named: Option<&'static str>,
    /// The browser holds the current stylesheets (`lib/critical-css/transform.ts`).
    pub has_css: bool,
    /// The reader saves data: smaller pictures (`pictures.rs`).
    pub saving: bool,
}

impl Documents {
    /// A list of `scripts/web-rs/data.ts`, for the browser's part to fetch when it first needs it: the catalogue the
    /// command palette searches, the emoji.
    pub fn table(&self, name: &str) -> Option<Bytes> {
        self.bridge.data_answers.get(name).map(|answer| Bytes::copy_from_slice(&answer.body))
    }

    /// What a refused request says in a language (`refusal.rs`).
    pub fn refusal(
        &self,
        language: &str,
        code: &str,
        said: &str,
        given: impl Fn(&str) -> Option<String>,
    ) -> Option<String> {
        crate::refusal::sentence(&self.bridge.refusals, self.bridge.locale(language), code, said, given)
    }

    pub fn new(bridge: &'static Bridge, client: Option<Entry>) -> Self {
        Self { bridge, client, drawn: RwLock::default(), games: Games::default() }
    }

    pub fn with_games(self, games: Games) -> Self {
        Self { games, ..self }
    }

    /// The page of a game, for one reader.
    pub fn game(
        &self,
        found: &Found<'_>,
        head: &str,
        path: &str,
        language: &'static str,
        viewer: Option<&Viewer>,
    ) -> Document {
        self.games.draw(self.bridge, found, head, path, language, viewer.and_then(|viewer| viewer.user.as_ref()))
    }

    /// The page the service worker keeps for when there is no network.
    pub fn offline(&self, language: &str) -> Document {
        let locale = self.bridge.locale(language);
        let card = [SITE, &self.bridge.card("/offline")].concat();
        let html = crate::standalone::offline(locale, &card);
        standalone(self.bridge, locale, html, StatusCode::OK, "private, no-cache")
    }

    /// The page of an address that has nothing, in the site's frame (404).
    pub fn missing(&self, path: &str, language: &'static str, viewer: Option<ViewerPage>) -> Option<Document> {
        let (page, address) = (&site_ui::page::NOWHERE, Address::at(path));
        let asked = Asked { page, address, language, named: None, has_css: true, saving: false };
        let mut document = self.draw(&asked, &Answers::default(), viewer)?;
        document.headers.remove(header::ETAG);
        Some(document)
    }

    /// In place of a page when the app does not answer.
    pub fn down(&self, language: &str) -> Document {
        let locale = self.bridge.locale(language);
        let html = crate::standalone::down(locale);
        let mut document = standalone(self.bridge, locale, html, StatusCode::SERVICE_UNAVAILABLE, "no-store");
        document.headers.insert(header::RETRY_AFTER, HeaderValue::from_static("5"));
        document
    }

    /// The site's policies, for an answer that is not a page (`affairs.rs`).
    pub fn csp(&self) -> &crate::bridge::Csp {
        &self.bridge.csp
    }

    /// The cookie of a browser that holds the current stylesheets.
    pub fn css_cookie(&self) -> &str {
        &self.bridge.css_cookie.value
    }

    /// The page from `answers`, for one reader if there is a `viewer`. None if it is React's to draw. An answer the app
    /// failed to give, or a drawing that panics (the message is on stderr), is [`Self::broken`].
    pub fn draw(&self, asked: &Asked, answers: &Answers, viewer: Option<ViewerPage>) -> Option<Document> {
        let year = OffsetDateTime::now_utc().year();
        let client = self.client.as_ref();
        let from = From::Answers(answers);
        let again = viewer.clone();
        match catch_unwind(AssertUnwindSafe(|| draw(self.bridge, client, asked, from, year, viewer))) {
            Ok(Some(document)) => Some(document),
            // A page gives up on an answer that failed, which is no reason to ask React.
            Ok(None) if answers.0.iter().any(|a| a.status >= 500 || a.status == 429) => self.broken(asked, again),
            Ok(None) => None,
            Err(_) => self.broken(asked, again),
        }
    }

    /// The page that says it could not be drawn (503). It is nobody's to keep.
    pub fn broken(&self, asked: &Asked, viewer: Option<ViewerPage>) -> Option<Document> {
        let year = OffsetDateTime::now_utc().year();
        let client = self.client.as_ref();
        let drawn = catch_unwind(AssertUnwindSafe(|| draw(self.bridge, client, asked, From::Nothing, year, viewer)));
        let mut document = drawn.ok()??;
        document.headers.remove(header::ETAG);
        Some(document)
    }

    /// The page before its answers are in. None for an address that has to wait for them.
    pub fn early(&self, asked: &Asked, viewer: Option<ViewerPage>) -> Option<Early> {
        let year = OffsetDateTime::now_utc().year();
        let client = self.client.as_ref();
        let from = From::Early;
        let drawn = catch_unwind(AssertUnwindSafe(|| draw(self.bridge, client, asked, from, year, viewer))).ok()??;
        let mut headers = drawn.headers;
        headers.remove(header::ETAG);
        let end = find(&drawn.html, b"</main>")?;
        Some(Early { start: drawn.html.slice(..end), end: drawn.html.slice(end..), headers })
    }

    /// What goes after [`Early::start`]: the page itself, from where its frame opens for it to the end. When there is no
    /// page, a word about it and the end of the early one.
    pub fn rest(&self, asked: &Asked, answers: Option<Answers>, viewer: Option<ViewerPage>, end: Bytes) -> Bytes {
        let page = answers.and_then(|answers| self.draw(asked, &answers, viewer.clone()));
        // A page that broke says so in its own words below: what goes here is the inside of one `<main>`.
        if let Some(html) = page.filter(|page| page.status != StatusCode::SERVICE_UNAVAILABLE).map(|page| page.html)
            && let Some(main) = find(&html, b"<main ")
            && let Some(open) = find(&html[main..], b">")
        {
            return html.slice(main + open + 1..);
        }
        let reader = Reader {
            locale: self.bridge.locale(asked.language),
            address: asked.named,
            year: OffsetDateTime::now_utc().year(),
            viewer: viewer.map(|page| page.viewer).unwrap_or_default(),
        };
        let said = asked.page.failed(&asked.address, reader).map(|body| body.html).unwrap_or_default();
        [said.as_bytes(), &end].concat().into()
    }

    /// A part of a page (`site_pages::PARTS`), for one reader.
    pub fn part(&self, asked: &Asked, answers: &Answers, viewer: Option<ViewerPage>) -> Option<(StatusCode, Bytes)> {
        let year = OffsetDateTime::now_utc().year();
        let viewer = viewer.map(|page| page.viewer).unwrap_or_default();
        let locale = self.bridge.locale(asked.language);
        let answers = with_data(self.bridge, asked.page, answers);
        let reader = Reader { locale, address: asked.named, year, viewer };
        let drawn = catch_unwind(AssertUnwindSafe(|| asked.page.part(&asked.address, &answers, reader)));
        let Body { mut html, status, .. } = drawn.ok()??;
        if asked.saving {
            html = crate::pictures::smaller(&html);
        }
        Some((StatusCode::from_u16(status).unwrap_or(StatusCode::OK), html.into()))
    }

    /// A page drawn from nothing but its own words, for everyone: drawn once per language and year.
    pub fn kept(&self, asked: &Asked) -> Option<Arc<Document>> {
        // One pattern has many addresses, and the document names its own (its canonical, where to go after signing in).
        // The first reader's must not be the next one's.
        if asked.page.path.contains("/:") || asked.address.has_query() {
            return Some(Arc::new(self.draw(asked, &Answers::default(), None)?));
        }
        let year = OffsetDateTime::now_utc().year();
        let key = (asked.page.path, asked.language, asked.named, asked.has_css);
        if let Some(document) = self.drawn.read().unwrap_or_else(|e| e.into_inner()).get(&key)
            && document.year == year
        {
            return Some(document.clone());
        }
        // It is everybody's, whatever this reader saves.
        let asked = Asked { saving: false, address: asked.address.clone(), ..*asked };
        let document = Arc::new(self.draw(&asked, &Answers::default(), None)?);
        if document.status == StatusCode::SERVICE_UNAVAILABLE {
            return Some(document);
        }
        self.drawn.write().unwrap_or_else(|e| e.into_inner()).insert(key, document.clone());
        Some(document)
    }
}

/// A page whose answers are still on their way, as far as it can be drawn: the browser gets `start`, and then either the
/// page itself or `end`.
pub struct Early {
    pub start: Bytes,
    pub end: Bytes,
    pub headers: HeaderMap,
}

fn find(html: &[u8], what: &[u8]) -> Option<usize> {
    html.windows(what.len()).position(|at| at == what)
}

/// A page nobody may store (`Head::unkept`).
pub const UNKEPT: &str = "private, no-store";

/// A signed-in reader's page (`AUTHENTICATED_CACHE_CONTROL` in `server/nitro/anon-html-cache.ts`).
pub const PERSONAL: &str = "private, no-cache, max-age=0, must-revalidate";

/// Who may keep a page, and for how long (`decideCacheControl` in `server/nitro/anon-html-cache.ts`).
pub fn cache_control(page: &Page, visitor: &Visitor, named: Option<&str>) -> &'static str {
    let everyones = !visitor.data_saver && !visitor.private && (named.is_some() || visitor.language() == "en");
    match page.kept {
        Kept::Shortly if everyones => "public, max-age=0, s-maxage=30, stale-while-revalidate=120",
        Kept::Article if everyones => "public, max-age=0, s-maxage=300, stale-while-revalidate=86400",
        _ => "private, no-cache",
    }
}

/// `answers` and, last, the list the build made for the page.
fn with_data<'a>(bridge: &Bridge, page: &Page, answers: &'a Answers) -> Cow<'a, Answers> {
    let Some(data) = page.data.and_then(|name| bridge.data_answers.get(name)) else { return Cow::Borrowed(answers) };
    Cow::Owned(Answers(answers.0.iter().chain([data]).cloned().collect()))
}

/// What a page is drawn from.
#[derive(Clone, Copy)]
enum From<'a> {
    Answers(&'a Answers),
    /// Before they are in.
    Early,
    /// They are not coming.
    Nothing,
}

fn draw(
    bridge: &'static Bridge,
    client: Option<&Entry>,
    asked: &Asked,
    from: From<'_>,
    year: i32,
    viewer: Option<ViewerPage>,
) -> Option<Document> {
    let (page, address, locale) = (asked.page, asked.named, bridge.locale(asked.language));
    let (viewer, own) = match viewer {
        Some(ViewerPage { viewer, prepaint, fonts }) => (viewer, Some(Own { prepaint, fonts })),
        None => (Viewer::default(), None),
    };
    let member = viewer.user.is_some();
    let scripted = page.script || member;
    let reader = Reader { locale, address, year, viewer };
    let Body { html: mut body, head: own_head, status } = match from {
        From::Answers(answers) => page.body(&asked.address, &with_data(bridge, page, answers), reader),
        From::Early => page.early(&asked.address, reader),
        From::Nothing => page.broken(&asked.address, reader),
    }?;
    if asked.saving {
        body = crate::pictures::smaller(&body);
    }
    // An address that names no language has one head, in English, whatever language its reader gets.
    let said = own_head.unwrap_or_else(|| page.head(&asked.address, address.map_or(Locale::ENGLISH, |_| locale)));
    let client = client.filter(|_| scripted);
    let mut html = String::with_capacity(body.len() + 32 * 1024);
    let _ = write!(html, r#"<!DOCTYPE html><html lang="{}" dir="{}""#, locale.code, locale.dir());
    for (slot, face) in own.iter().flat_map(|own| &own.fonts.chosen) {
        let _ = write!(html, r#" data-font-{slot}="{}""#, Escaped(face));
    }
    let ground = if page.bare { None } else { ground::of(page.path) };
    if let Some(ground) = &ground {
        let _ = write!(html, r#" data-set="{}""#, ground.set);
        if let Some((hue, chroma)) = said.ground {
            let _ = write!(html, r#" data-own-ground style="--own-h:{hue:.0};--own-c:{:.3}""#, chroma.min(0.14));
        }
    }
    html.push_str("><head>");
    let ground = ground.map(|ground| ground.markup()).unwrap_or_default();
    // A page that loads no script has nothing to say when its sheets are in, and keeps its links.
    let first_visit = client.is_some() && !asked.has_css && !bridge.inlined.is_empty();
    // What is still on its way may have any class.
    let whole = matches!(from, From::Answers(_));
    let picture = whole.then(|| first_picture(&body)).flatten();
    let classes = (first_visit && whole).then(|| Classes::of(&[FRAME, &ground, &body], &bridge.named));
    let styles = if first_visit { Styles::InPage(classes) } else { Styles::Linked };
    head(&mut html, bridge, page, &said, address, own.as_ref(), client, styles, picture, member);
    if let Some(Entry { js, wasm, needs, .. }) = client {
        let _ = write!(html, r#"<link rel="modulepreload" href="{BASE}{js}">"#);
        let mut files = vec![wasm];
        for file in page.parts.iter().filter_map(|part| needs.get(*part)).flatten() {
            if !files.contains(&file) {
                files.push(file);
            }
        }
        for file in files {
            let _ = write!(
                html,
                r#"<link rel="preload" as="fetch" type="application/wasm" href="{BASE}{file}" crossorigin="anonymous" fetchpriority="low">"#
            );
        }
        html.push_str("<style>leptos-island,leptos-children{display:contents}</style>");
    }
    if first_visit {
        let _ = write!(html, "<script data-rmh-css-cookie>{}</script>", bridge.css_cookie.script);
    }
    html.push_str("</head>");
    html.push_str(FRAME);
    // Calls reach a member on every page they have open. A page that is live for everyone asks for it too.
    if (member || page.hub)
        && let Some(hub) = &bridge.hub
    {
        let quoted = |text: &str| text.replace('&', "&amp;").replace('"', "&quot;");
        let _ = write!(html, r#" data-hub="{}" data-hub-protocol="{}""#, quoted(&hub.url), quoted(&hub.protocol));
    }
    let _ = write!(html, "><script>{}</script>", bridge.prepaint.body);
    // On every page, with or without the rest of the site's script. Before the page, which may still be on its way.
    if let Some(planet) = bridge.planet.as_ref().filter(|_| page.route != site_med::pages::SHEETS && !page.bare) {
        let _ = write!(html, r#"<script type="module" async data-rmh-planet src="{planet}"></script>"#);
    }
    html.push_str(&ground);
    html.push_str(&body);
    if let Some(Entry { js, .. }) = client {
        if let Some(words) = locale.island_words() {
            let words = words.replace('<', "\\u003c");
            let _ = write!(html, r#"<script type="application/json" id="rmh-words">{words}</script>"#);
        }
        let _ = write!(html, r#"<script type="module" data-rmh-site src="{BASE}{js}"></script>"#);
        if let Some(idle) = &bridge.idle {
            let _ = write!(html, r#"<script type="module" async fetchpriority="low" src="{idle}"></script>"#);
        }
    }
    if let Some(ad) = bridge.ad.as_ref().filter(|_| body.contains("data-ad-placement")) {
        let _ = write!(html, r#"<script type="module" async fetchpriority="low" src="{ad}"></script>"#);
    }
    html.push_str("</body></html>");

    let mut headers = headers(bridge, locale.code);
    let mut set = |name, value: &str| set(&mut headers, name, value);
    if own.is_none() {
        let digest = Sha256::digest(html.as_bytes());
        set("etag", &format!("\"{}\"", BASE64_URL_SAFE_NO_PAD.encode(&digest[..12])));
    }
    let font = match bridge.route_fonts.get(page.route).filter(|_| page.bare) {
        Some(fonts) => fonts.first(),
        None => Some(own.as_ref().and_then(|own| own.fonts.preloads.first()).unwrap_or(&bridge.latin_font)),
    };
    let mut link = String::new();
    // On a first visit the sheet is in the page, and its file is only for the next one.
    if !first_visit {
        let sheet = if page.bare { &bridge.css[page.route][0] } else { &bridge.site_sheet };
        let _ = write!(link, "<{sheet}>; rel=preload; as=style, ");
    }
    if let Some(font) = font {
        let _ = write!(link, r#"<{font}>; rel=preload; as=font; type="font/woff2"; crossorigin"#);
    }
    set("link", &link);
    if said.unkept {
        set("cache-control", UNKEPT);
    }
    if address.is_none() {
        set("vary", "Accept-Language");
    }
    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::OK);
    Some(Document { html: html.into(), headers, status, year })
}

fn set(headers: &mut HeaderMap, name: &'static str, value: &str) {
    match HeaderValue::from_str(value) {
        Ok(value) => drop(headers.insert(name, value)),
        Err(_) => eprintln!("[rmh-web] not a header value for {name}: {value}"),
    }
}

/// What every document is sent with.
pub fn headers(bridge: &Bridge, language: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    for (name, value) in [
        ("content-type", "text/html; charset=utf-8"),
        ("content-language", language),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "strict-origin-when-cross-origin"),
        ("x-permitted-cross-domain-policies", "none"),
        ("content-security-policy", &bridge.csp.enforced),
        ("content-security-policy-report-only", &bridge.csp.report_only),
        ("reporting-endpoints", &bridge.csp.reporting_endpoints),
    ] {
        set(&mut headers, name, value);
    }
    headers
}

/// The headers of a page that is whole in itself (`standalone.rs`): the site's own, and leave for its one script.
fn standalone(bridge: &Bridge, locale: Locale, html: String, status: StatusCode, cache: &'static str) -> Document {
    let with_script = |policy: &str| {
        policy.replacen("script-src ", &["script-src ", &crate::standalone::script_hash(), " "].concat(), 1)
    };
    let mut headers = HeaderMap::new();
    for (name, value) in [
        ("content-type", "text/html; charset=utf-8".to_owned()),
        ("content-language", locale.code.to_owned()),
        ("cache-control", cache.to_owned()),
        ("x-content-type-options", "nosniff".to_owned()),
        ("referrer-policy", "strict-origin-when-cross-origin".to_owned()),
        ("x-permitted-cross-domain-policies", "none".to_owned()),
        ("content-security-policy", with_script(&bridge.csp.enforced)),
        ("content-security-policy-report-only", with_script(&bridge.csp.report_only)),
        ("reporting-endpoints", bridge.csp.reporting_endpoints.clone()),
    ] {
        match HeaderValue::from_str(&value) {
            Ok(value) => drop(headers.insert(name, value)),
            Err(_) => eprintln!("[rmh-web] not a header value for {name}: {value}"),
        }
    }
    let year = OffsetDateTime::now_utc().year();
    Document { html: html.into(), headers, status, year }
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

/// A route and the frame may ask for the same sheet. It is sent once, where it came last: there it had the last word.
fn once<'a>(sheets: impl Iterator<Item = &'a String>) -> Vec<&'a String> {
    let mut kept: Vec<&String> = Vec::new();
    for sheet in sheets {
        kept.retain(|other| *other != sheet);
        kept.push(sheet);
    }
    kept
}

/// How a page gets its stylesheets.
enum Styles<'a> {
    Linked,
    /// A first visit: in the page, each whole or, for a page that is all here, the part that it can use.
    InPage(Option<Classes<'a>>),
}

/// The link that has the page's first picture on its way before the browser comes to it: of the first `<img>` that says
/// it matters most. It asks for the very same copies, or the picture would be fetched twice.
fn first_picture(body: &str) -> Option<String> {
    let mark = body.find(r#"fetchpriority="high""#)?;
    let start = body[..mark].rfind('<').filter(|at| body[*at..].starts_with("<img "))?;
    let of = |tag: &str, name: &str| {
        let (_, value) = tag.split_once(&[" ", name, "=\""].concat())?;
        value.split_once('"').map(|(value, _)| value.to_owned())
    };
    let tag = |at: usize| body[at..].split_once('>').map_or("", |(tag, _)| tag);
    let img = tag(start);
    // In a `<picture>` the browser takes the copies of the first source whose kind it knows.
    let inside = body[..start].rfind("<picture").filter(|open| !body[*open..start].contains("</picture"));
    let source = inside.and_then(|open| body[open..start].find("<source ").map(|at| tag(open + at)));
    if source.is_some_and(|source| source.contains(" media=")) {
        return None;
    }
    let (from, kind) = match source {
        Some(source) => (source, Some(of(source, "type")?)),
        None => (img, None),
    };
    let mut link = r#"<link rel="preload" as="image" fetchpriority="high""#.to_owned();
    let mut say = |name: &str, value: Option<String>| {
        if let Some(value) = value {
            link += &[" ", name, "=\"", &value, "\""].concat();
        }
    };
    let set = of(from, "srcset");
    // A browser that reads no candidates takes the address alone, and one that does not know the kind takes nothing.
    say("href", of(img, "src").filter(|_| kind.is_none()));
    say("imagesizes", of(from, "sizes").filter(|_| set.is_some()));
    say("imagesrcset", set);
    say("type", kind);
    say("referrerpolicy", of(img, "referrerpolicy"));
    link.push('>');
    Some(link)
}

const FRAME: &str = r#"<body class="font-body antialiased""#;

/// What of the head is one reader's.
struct Own {
    prepaint: String,
    fonts: Fonts,
}

fn head(
    out: &mut String,
    bridge: &Bridge,
    page: &Page,
    said: &Head,
    address: Option<&'static str>,
    own: Option<&Own>,
    client: Option<&Entry>,
    styles: Styles<'_>,
    picture: Option<String>,
    member: bool,
) {
    let (title, description) = (said.title.as_str(), said.description.as_str());
    let url = match address {
        Some(code) => format!("{SITE}{}", with_locale(code, &said.path)),
        None => format!("{SITE}{}", said.path),
    };
    let absolute = |url: &str| if url.starts_with('/') { format!("{SITE}{url}") } else { url.to_owned() };
    let (image, size, alt) = match &said.image {
        Some(image) => (absolute(&image.url), image.size, image.alt.as_deref()),
        None => (absolute(&bridge.card(&said.path)), Some((1200, 630)), said.image_alt.as_deref()),
    };
    // A card is drawn from the English page, so its text is described in English.
    let alt = alt.unwrap_or(if address.is_some() { page.title } else { title });

    out.push_str(r#"<meta charset="utf-8">"#);
    meta(out, "name", "viewport", "width=device-width, initial-scale=1, viewport-fit=cover");
    // The site has a dark theme of its own: nothing is to darken it (`lib/root-head.ts`).
    meta(out, "name", "color-scheme", "light dark");
    meta(out, "name", "darkreader-lock", "");
    // Ahead of the styles, which on a first visit are most of the page.
    out.extend(picture);
    // The faces' sheets come right after the site's own, as the root route links them.
    let (site, rest) = bridge.css[page.route].split_at(1);
    let faces = own.map(|own| own.fonts.sheets.as_slice()).unwrap_or_default();
    // The sheets of what the site's frame draws; a brand site has no such frame.
    let ours = if client.is_some() && !page.bare { bridge.scripted_sheets.as_slice() } else { &[] };
    let theirs = if member && !page.bare { bridge.member_sheets.as_slice() } else { &[] };
    for sheet in once(site.iter().chain(faces).chain(rest).chain(ours).chain(theirs)) {
        // On a first visit the sheet's text is in the page, so that nothing holds up the first paint, and the link only
        // fetches it for the next one.
        let _ = match (bridge.inlined.get(sheet), &styles) {
            (Some(css), Styles::InPage(classes)) => {
                let part = classes.as_ref().map(|classes| css.part(classes));
                // The script at the end of the head puts the whole sheet in place of a part (`cookieScript`).
                let mark = if part.is_some() { r#" data-rmh-part="""# } else { "" };
                let css = part.as_deref().unwrap_or_else(|| css.whole());
                write!(
                    out,
                    r#"<style data-rmh-css="{sheet}">{css}</style><link media="print" data-rmh-defer=""{mark} rel="stylesheet" href="{sheet}">"#
                )
            }
            _ => write!(out, r#"<link rel="stylesheet" href="{sheet}">"#),
        };
    }
    if let Some(sheet) = page.sheet {
        let _ = write!(out, "<style data-sheet>{}</style>", bridge.sheet(sheet));
    }
    let _ = write!(out, "<title>{}</title>", Escaped(title));
    let large = size.is_none_or(|(width, _)| width >= 600);
    let size = size.map(|(width, height)| (width.to_string(), height.to_string()));
    let (width, height) = size.as_ref().map_or(("", ""), |(width, height)| (width, height));
    for (kind, name, content) in [
        ("name", "description", description),
        ("property", "og:title", title),
        ("property", "og:description", description),
        ("property", "og:type", if said.kind.is_empty() { "website" } else { said.kind }),
        ("property", "og:url", &url),
        ("property", "og:image", &image),
        ("property", "og:image:width", width),
        ("property", "og:image:height", height),
        ("property", "og:image:alt", alt),
        ("property", "og:site_name", "RMH Studios"),
        ("property", "og:locale", og_locale(address.unwrap_or("en"))),
        ("name", "twitter:card", if large { "summary_large_image" } else { "summary" }),
        ("name", "twitter:title", title),
        ("name", "twitter:description", description),
        ("name", "twitter:image", &image),
        ("name", "twitter:image:alt", alt),
        ("name", "referrer", if said.no_referrer { "no-referrer" } else { "" }),
        (
            "name",
            "robots",
            if said.hidden {
                "noindex, follow"
            } else if said.noindex {
                "noindex"
            } else {
                ""
            },
        ),
    ] {
        if !content.is_empty() {
            meta(out, kind, name, content);
        }
    }
    out.push_str(concat!(
        r#"<link rel="icon" type="image/svg+xml" href="/favicon.svg">"#,
        // Safari reads neither an SVG icon nor the manifest's: tabs, bookmarks and the Home Screen take these two.
        r#"<link rel="icon" type="image/png" sizes="32x32" href="/favicon-32.png">"#,
        r#"<link rel="apple-touch-icon" sizes="180x180" href="/apple-touch-icon.png">"#,
    ));
    // Adaptive Intelligence has a mark of its own, which takes the site's place, and two faces more
    // (`app/routes/adaptive-intelligence.tsx`).
    let adaptive = page.path.starts_with("/adaptive-intelligence");
    if adaptive {
        out.push_str(concat!(
            r#"<link rel="icon" type="image/svg+xml" href="/brand/adaptive-intelligence-favicon.svg">"#,
            r#"<link rel="icon" type="image/png" sizes="32x32" href="/brand/adaptive-intelligence-favicon-32.png">"#,
            r#"<link rel="icon" type="image/png" sizes="16x16" href="/brand/adaptive-intelligence-favicon-16.png">"#,
            r#"<link rel="apple-touch-icon" href="/brand/adaptive-intelligence-apple-touch.png">"#,
        ));
    }
    for font in bridge.adaptive_fonts.iter().filter(|_| adaptive) {
        let _ =
            write!(out, r#"<link rel="preload" as="font" type="font/woff2" href="{font}" crossorigin="anonymous">"#);
    }
    if page.path.starts_with("/elections") {
        meta(out, "name", "theme-color", "#ebebe6");
        for font in &bridge.elections_fonts {
            let _ = write!(
                out,
                r#"<link rel="preload" as="font" type="font/woff2" href="{font}" crossorigin="anonymous">"#
            );
        }
    }
    if page.path.starts_with("/deadlock") {
        for font in &bridge.deadlock_fonts {
            let _ = write!(
                out,
                r#"<link rel="preload" as="font" type="font/woff2" href="{font}" crossorigin="anonymous">"#
            );
        }
    }
    out.push_str(concat!(
        r#"<link rel="manifest" href="/manifest.webmanifest">"#,
        r#"<link rel="search" type="application/opensearchdescription+xml" title="RMH Studios" href="/opensearch.xml">"#,
    ));
    let default = std::slice::from_ref(&bridge.latin_font);
    let fonts = match bridge.route_fonts.get(page.route).filter(|_| page.bare) {
        Some(fonts) => fonts.as_slice(),
        None => own.map_or(default, |own| &own.fonts.preloads),
    };
    for font in fonts {
        let _ =
            write!(out, r#"<link rel="preload" as="font" type="font/woff2" href="{font}" crossorigin="anonymous">"#);
    }
    // A set's title is large and bold: in another face for a moment, it would move what is under it.
    if own.is_none() && !page.bare && (page.sheet.is_some() || page.path == "/") {
        let font = &bridge.bold_font;
        let _ =
            write!(out, r#"<link rel="preload" as="font" type="font/woff2" href="{font}" crossorigin="anonymous">"#);
    }
    if let Some(path) = &said.canonical {
        let _ = write!(out, r#"<link rel="canonical" href="{SITE}{}">"#, Escaped(path));
    } else if !said.no_canonical {
        let _ = write!(out, r#"<link rel="canonical" href="{}">"#, Escaped(&url));
    }
    if let Some(at) = &said.published {
        meta(out, "property", "article:published_time", at);
    }
    if let Some((href, title)) = &said.oembed {
        let _ = write!(
            out,
            r#"<link rel="alternate" type="application/json+oembed" href="{}" title="{}">"#,
            Escaped(href),
            Escaped(title)
        );
    }
    if let Some((title, path)) = &said.feed {
        let _ = write!(
            out,
            r#"<link rel="alternate" type="application/rss+xml" title="{}" href="{SITE}{}">"#,
            Escaped(title),
            Escaped(path)
        );
    }
    if page.seo.is_some() && !said.alone {
        if let Some(code) = address {
            for other in std::iter::once("en").chain(URL_LOCALES).filter(|l| *l != code) {
                meta(out, "property", "og:locale:alternate", og_locale(other));
            }
        }
        let mut alternate = |language: &str, path: &str| {
            let _ = write!(out, r#"<link rel="alternate" hreflang="{language}" href="{SITE}{path}">"#);
        };
        alternate("en", &said.path);
        for code in URL_LOCALES {
            alternate(code, &with_locale(code, &said.path));
        }
        alternate("x-default", &said.path);
    }
    if let Some(planet) = bridge.planet.as_ref().filter(|_| page.route != site_med::pages::SHEETS && !page.bare) {
        let _ = write!(out, r#"<link rel="modulepreload" href="{planet}">"#);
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
        json_ld(out, &node);
    }
    for node in &said.json_ld {
        json_ld(out, node);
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

fn json_ld(out: &mut String, node: &serde_json::Value) {
    let node = node.to_string().replace('<', "\\u003c");
    let _ = write!(out, r#"<script type="application/ld+json">{node}</script>"#);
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
pub struct Escaped<'a>(pub &'a str);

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
    use site_pages::find;
    use site_ui::page::Answer;

    fn asked(path: &str, language: &'static str) -> Asked {
        let (page, address, named) = find(path, None).unwrap();
        Asked { page, address, language, named, has_css: true, saving: false }
    }

    fn html(path: &str, language: &'static str) -> String {
        let document = Documents::new(for_tests(), None).kept(&asked(path, language)).unwrap();
        String::from_utf8(document.html.to_vec()).unwrap()
    }

    #[test]
    fn an_address_in_a_language_describes_itself_in_it() {
        let html = html("/es/privacy", "es");
        assert!(html.starts_with(r#"<!DOCTYPE html><html lang="es" dir="ltr" data-set="paper">"#));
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
        let client = Entry { js: "site.js".into(), wasm: "site.wasm".into(), ..Entry::default() };
        let documents = Documents::new(for_tests(), Some(client));
        let asked = asked("/es/privacy", "es");
        let personal = |user: &str| {
            let viewer = serde_json::from_str(&format!(
                r#"{{"user":{user},"layout":null,"prepaint":"{{\"seed\":1}}",
                    "fonts":{{"chosen":{{"main":"a\"b"}},"preloads":["/f.woff2"],"sheets":["/f.css"]}}}}"#
            ));
            documents.draw(&asked, &Answers::default(), Some(viewer.unwrap())).unwrap()
        };
        let text = |document: &Document| String::from_utf8(document.html.to_vec()).unwrap();

        let member = personal(r#"{"id":"u1","name":"Ada"}"#);
        let html = text(&member);
        assert!(html.contains(r#"data-hub="https://hub.test/" data-hub-protocol="p1""#));
        for part in [
            r#" data-font-main="a&quot;b""#,
            r#"<link rel="stylesheet" href="/f.css">"#,
            r#"<link rel="stylesheet" href="/assets/Altimeter.css">"#,
            r#"{"seed":1}"#,
            r#"href="/f.woff2""#,
            r#"<script type="application/json" id="rmh-words">"#,
            r#"<script type="module" data-rmh-site src="/assets/rs/site.js"></script>"#,
            r#"src="/islands/idle.js"></script>"#,
        ] {
            assert!(html.contains(part), "{part}");
        }
        assert!(!member.headers.contains_key("etag"));

        for html in [text(&personal("null")), text(&documents.kept(&asked).unwrap())] {
            assert!(html.contains(r#"src="/islands/planet.js"></script>"#));
            // Before anything that is drawn, or a browser that darkens light pages has begun to.
            assert!(html.find(r#"<meta name="color-scheme" content="light dark">"#) < html.find("<link"));
            assert!(html.contains(r#"<meta name="color-scheme""#) && html.contains(r#"<meta name="darkreader-lock""#));
            assert!(!html.contains("/assets/rs/") && !html.contains("rmh-words") && !html.contains("Altimeter"));
        }
    }

    #[test]
    fn a_page_asks_early_for_the_parts_it_starts_with() {
        let client = Entry {
            js: "site.js".into(),
            wasm: "site.wasm".into(),
            needs: [("drawer", vec!["drawer.wasm", "shared.wasm"]), ("games", vec!["games.wasm"])]
                .map(|(part, files)| (part.to_owned(), files.into_iter().map(str::to_owned).collect()))
                .into(),
            ..Entry::default()
        };
        let hub = Answers(vec![Answer { status: 200, body: br#"{"sprite":"","entries":[]}"#.as_slice().into() }]);
        let document = Documents::new(for_tests(), Some(client)).draw(&asked("/ventures", "en"), &hub, None).unwrap();
        let html = String::from_utf8(document.html.to_vec()).unwrap();
        let preloaded = |file: &str| html.contains(&format!(r#"type="application/wasm" href="/assets/rs/{file}""#));
        assert!(preloaded("site.wasm") && preloaded("drawer.wasm") && preloaded("shared.wasm"));
        assert!(!preloaded("games.wasm"));
    }

    #[test]
    fn a_first_visit_has_its_styles_in_the_page() {
        let client = Entry { js: "site.js".into(), wasm: "site.wasm".into(), ..Entry::default() };
        let documents = Documents::new(for_tests(), Some(client));
        let front = r#"{"items":[],"total":0,"page":1,"pageSize":30}"#;
        let answers = Answers(vec![Answer { status: 200, body: front.as_bytes().into() }]);
        let html = |has_css| {
            let document = documents.draw(&Asked { has_css, ..asked("/news", "en") }, &answers, None).unwrap();
            String::from_utf8(document.html.to_vec()).unwrap()
        };
        let (first, next) = (html(false), html(true));
        assert!(first.contains(r#"<style data-rmh-css="/assets/site.css">a{}</style><link media="print" data-rmh-defer="" data-rmh-part="""#));
        assert!(first.contains("<script data-rmh-css-cookie>cookie()</script></head>"));
        assert!(next.contains(r#"<link rel="stylesheet" href="/assets/site.css">"#) && !next.contains("data-rmh-css"));
    }

    #[test]
    fn only_what_everyone_would_get_is_shared() {
        let headers = |pairs: &[(&'static str, &'static str)]| -> HeaderMap {
            pairs.iter().map(|(k, v)| (http::HeaderName::from_static(k), HeaderValue::from_static(v))).collect()
        };
        let shared = |path: &str, pairs: &[_]| {
            let asked = asked(path, "en");
            cache_control(asked.page, &Visitor::of(&headers(pairs)), asked.named).starts_with("public")
        };
        assert!(shared("/privacy", &[]) && shared("/es/privacy", &[("accept-language", "fr")]));
        assert!(!shared("/privacy", &[("accept-language", "fr")]));
        assert!(!shared("/privacy", &[("save-data", "on")]) && !shared("/privacy", &[("cookie", "rmh-lang=en")]));
        assert!(!shared("/quotes", &[]));
    }

    #[test]
    fn the_first_picture_is_asked_for_as_the_page_will_ask_for_it() {
        let plain =
            r#"<img src="/z"><img src="/a?w=1&amp;q=2" sizes="40vw" srcset="/a 1w" alt="" fetchpriority="high">"#;
        assert_eq!(
            first_picture(plain).unwrap(),
            r#"<link rel="preload" as="image" fetchpriority="high" href="/a?w=1&amp;q=2" imagesizes="40vw" imagesrcset="/a 1w">"#
        );
        for close in ["", "/"] {
            let source = format!(
                r#"<picture><source type="image/avif" srcset="/a.avif 1w" sizes="9vw"{close}><img alt="" fetchpriority="high" srcset="/a.webp 1w"></picture>"#
            );
            assert_eq!(
                first_picture(&source).unwrap(),
                r#"<link rel="preload" as="image" fetchpriority="high" imagesizes="9vw" imagesrcset="/a.avif 1w" type="image/avif">"#
            );
        }
        let after = r#"<picture><source type="a" srcset="/b 1w"><img></picture><img src="/a" fetchpriority="high">"#;
        assert_eq!(first_picture(after).unwrap(), r#"<link rel="preload" as="image" fetchpriority="high" href="/a">"#);
        assert_eq!(first_picture(r#"<img src="/a"><script fetchpriority="high">"#), None);
    }

    #[test]
    fn a_sheet_asked_for_twice_is_sent_once_where_it_came_last() {
        let sheets = ["site", "spine", "home", "dialog", "spine"].map(str::to_owned);
        assert_eq!(once(sheets.iter()), ["site", "home", "dialog", "spine"]);
    }

    #[test]
    fn a_kept_document_never_has_the_address_of_an_earlier_reader() {
        let documents = Documents::new(for_tests(), None);
        let text = |path: &str, query: Option<&str>| {
            let (page, address, named) = find(path, query).unwrap();
            let asked = Asked { page, address, language: "en", named, has_css: true, saving: false };
            String::from_utf8(documents.kept(&asked).unwrap().html.to_vec()).unwrap()
        };
        for path in ["/messages/", "/groups/"] {
            assert!(text(&[path, "first-one"].concat(), None).contains("first-one"));
            assert!(!text(&[path, "second"].concat(), None).contains("first-one"), "{path}");
        }
        let insights = |slug: &str| text(&["/create/builds/", slug, "/insights"].concat(), None);
        assert!(insights("first-one").contains("first-one") && !insights("second").contains("first-one"));
        let plain = text("/messages", None);
        text("/messages", Some("tab=notifications"));
        assert!(plain == text("/messages", None));
        assert!(!text("/privacy", Some("ref=first-one")).is_empty() && !text("/privacy", None).contains("first-one"));
    }

    #[test]
    fn a_kept_document_is_recognised_after_apache_compressed_it() {
        let document = Documents::new(for_tests(), None).kept(&asked("/terms", "en")).unwrap();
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

    #[test]
    fn an_answer_that_failed_is_said_and_not_left_to_react() {
        let documents = Documents::new(for_tests(), None);
        let failed = Answers(vec![Answer { status: 500, body: Default::default() }]);
        let document = documents.draw(&asked("/news", "en"), &failed, None).unwrap();
        assert_eq!(document.status, StatusCode::SERVICE_UNAVAILABLE);
        let html = String::from_utf8_lossy(&document.html);
        assert!(html.contains("Try again") && html.contains("noindex"));
        assert!(document.headers.get(header::ETAG).is_none());
    }

    #[test]
    fn an_address_with_nothing_has_the_sites_own_page() {
        let document = Documents::new(for_tests(), None).missing("/no-such-thing", "en", None).unwrap();
        assert_eq!(document.status, StatusCode::NOT_FOUND);
        let html = String::from_utf8_lossy(&document.html);
        assert!(html.contains("Nothing is at this address") && html.contains("noindex"));
        assert!(!html.contains(r#"rel="canonical""#));
    }
}
