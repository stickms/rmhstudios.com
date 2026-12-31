//! The page of a full-screen game in Rust (docs/rust-games.md): its own document, with the game's sheet, its first
//! screen's cover, the reader's words and who they are. `scripts/web-rs/play.ts` leaves what it is made of beside
//! `web-rs.json`, and `scripts/web-rs/games.mjs` the game itself. A game that lacks either is React's.

use std::collections::HashMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use bytes::Bytes;
use http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use site_ui::viewer::User;

use crate::bridge::Bridge;
use crate::client::BASE;
use crate::document::{Document, Escaped, headers};
use crate::share::Share;

/// A game as `play.json` has it.
#[derive(Deserialize)]
pub struct Game {
    id: String,
    path: String,
    /// The head's tags, the same as on its React page.
    head: String,
    /// What the recents keep of it.
    title: Value,
    namespaces: Vec<String>,
    /// Where the heavy files of `public/` are served from, when that is a CDN (`assetSource` in `play.ts`).
    #[serde(default)]
    assets: Value,
    ground: String,
    ink: String,
    preload: Vec<String>,
    css: String,
    cover: String,
    /// Only a member is drawn this page; anybody else is React's, which sends them to sign in.
    #[serde(default)]
    members: bool,
    /// Except at an address that carries a share link under this name (`/studio?share=`).
    #[serde(default)]
    unless: Option<String>,
    /// React draws it when the address has this `name=value`.
    #[serde(default)]
    react_query: Option<String>,
    /// A hub of the game's own, in place of the site's.
    #[serde(default)]
    hub: Option<Value>,
    /// Scripts of the page's own, which run before the game's.
    #[serde(default)]
    before: Vec<String>,
    /// The addresses drawn, for one that is many pages: each with a head of its own. Empty for one that is `path` alone.
    #[serde(default)]
    pages: Vec<SubPage>,
    #[serde(skip)]
    script: Script,
}

/// One address of a game with several. A `$` segment of `path` stands for any one segment.
#[derive(Default, Deserialize)]
#[serde(default)]
struct SubPage {
    path: String,
    head: String,
    /// What the recents keep of it, if it is a title of its own.
    title: Value,
    /// React's after all: an address a later `$` one would take (`songs/import` before `songs/$songId`).
    react: bool,
    /// Whether this address alone is for members, when it differs from the game's.
    members: Option<bool>,
    /// For the page of a shared link: `head` is that of a link that is gone, and this makes a live one's.
    share: Option<Share>,
    /// It is on the site's hub, though the game has its own.
    site_hub: bool,
    /// Its own colours, for one that does not look like the game's other pages. It has no cover then.
    look: Option<Look>,
}

#[derive(Deserialize)]
struct Look {
    ground: String,
    ink: String,
}

/// A game drawn at an address, with what is that address's own.
pub struct Found<'a> {
    game: &'a Game,
    pub head: &'a str,
    title: &'a Value,
    /// Only a member is drawn it.
    pub members: bool,
    pub share: Option<&'a Share>,
    hub: Option<&'a Value>,
    look: Option<&'a Look>,
}

/// The first that fits: a fixed address goes before a `$` one.
fn address<'a>(pages: &'a [SubPage], path: &str) -> Option<&'a SubPage> {
    pages.iter().find(|page| fits(&page.path, path)).filter(|page| !page.react)
}

/// Whether the address carries a share link under `name`. Never more open than the React route: one of that name,
/// written plainly, of 22 base64url characters that do not read as a number (the router would take that as one).
fn shared(query: Option<&str>, name: &str) -> bool {
    let mut given = query.unwrap_or_default().split('&').filter_map(|pair| pair.strip_prefix(name));
    let (Some(first), None) = (given.next(), given.next()) else { return false };
    first.strip_prefix('=').is_some_and(|token| {
        token.len() == 22
            && token.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            && token.parse::<f64>().is_err()
    })
}

fn fits(pattern: &str, path: &str) -> bool {
    let (mut pattern, mut path) = (pattern.split('/'), path.split('/'));
    loop {
        match (pattern.next(), path.next()) {
            (None, None) => return true,
            (Some(a), Some(b)) if a == b || a.starts_with('$') && !b.is_empty() => {}
            _ => return false,
        }
    }
}

/// Its files under `/assets/rs/`.
#[derive(Clone, Default, Deserialize)]
pub struct Script {
    pub js: String,
    pub wasm: String,
}

/// None where a language has no such catalog.
type Words = Option<Arc<Value>>;

#[derive(Default)]
pub struct Games {
    folder: PathBuf,
    games: Vec<Game>,
    /// A namespace in a language, as the page carries it. Read when somebody first asks for it.
    words: RwLock<HashMap<(String, &'static str), Words>>,
}

impl Games {
    /// The games there are pages for, of those `scripts` names. None at all on a build without them.
    pub fn load(folder: PathBuf, scripts: &HashMap<String, Script>) -> Result<Self, String> {
        let file = folder.join("play.json");
        let mut games: Vec<Game> = match std::fs::read(&file) {
            Ok(text) => serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", file.display()))?,
            Err(_) => Vec::new(),
        };
        games.retain_mut(|game| {
            game.script = scripts.get(&game.id).cloned().unwrap_or_default();
            !game.script.js.is_empty()
        });
        Ok(Self { folder, games, words: RwLock::default() })
    }

    /// The game drawn at an address.
    pub fn find(&self, path: &str, query: Option<&str>) -> Option<Found<'_>> {
        let has = |pair: &str| query.is_some_and(|query| query.split('&').any(|one| one == pair));
        self.games.iter().filter(|game| !game.react_query.as_deref().is_some_and(has)).find_map(|game| {
            let members = game.members && !game.unless.as_deref().is_some_and(|name| shared(query, name));
            let hub = game.hub.as_ref();
            if game.pages.is_empty() {
                let found = Found { game, head: &game.head, title: &game.title, members, share: None, hub, look: None };
                return (game.path == path).then_some(found);
            }
            let page = address(&game.pages, path)?;
            Some(Found {
                game,
                head: &page.head,
                title: &page.title,
                members: page.members.unwrap_or(members),
                share: page.share.as_ref(),
                hub: hub.filter(|_| !page.site_hub),
                look: page.look.as_ref(),
            })
        })
    }

    /// The faces and pictures the sheets name, for `client.rs` to serve.
    pub fn files(folder: &Path) -> impl Iterator<Item = (String, Bytes)> {
        std::fs::read_dir(folder.join("files")).into_iter().flatten().flatten().filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            Some((["play/", &name].concat(), std::fs::read(entry.path()).ok()?.into()))
        })
    }

    fn words(&self, namespace: &str, language: &'static str) -> Words {
        let key = (namespace.to_owned(), language);
        if let Some(words) = self.words.read().unwrap_or_else(|e| e.into_inner()).get(&key) {
            return words.clone();
        }
        let file = self.folder.join("words").join(language).join(format!("{namespace}.json"));
        let read = std::fs::read(file).ok().and_then(|text| serde_json::from_slice::<Value>(&text).ok());
        // Only what is a word: a list or a group is no single text.
        let words = read.map(|mut words| {
            if let Some(words) = words.as_object_mut() {
                words.retain(|_, word| word.is_string());
            }
            Arc::new(words)
        });
        self.words.write().unwrap_or_else(|e| e.into_inner()).insert(key, words.clone());
        words
    }

    /// The page for one reader, in their language. It is never kept.
    pub fn draw(
        &self,
        bridge: &'static Bridge,
        found: &Found<'_>,
        head: &str,
        path: &str,
        language: &'static str,
        user: Option<&User>,
    ) -> Document {
        let Found { game, title, hub, .. } = *found;
        let words: serde_json::Map<String, Value> = game
            .namespaces
            .iter()
            .filter_map(|namespace| Some((namespace.clone(), self.words(namespace, language)?.as_ref().clone())))
            .collect();
        let shared = |key: &str, english: &'static str| {
            let own = words.get("shared").and_then(|shared| shared[key].as_str());
            own.filter(|word| !word.is_empty()).unwrap_or(english).to_owned()
        };
        let user = user.map(|u| json!({ "id": u.id, "name": u.name, "handle": u.handle, "image": u.image }));
        // `<` would let a word end its block.
        let block = |value: &Value| value.to_string().replace('<', "\\u003c");
        let locale = bridge.locale(language);
        let Script { js, wasm } = &game.script;
        let Game { css, cover, ground, ink, .. } = game;
        let (cover, ground, ink) = match found.look {
            Some(look) => ("", &look.ground, &look.ink),
            None => (cover.as_str(), ground, ink),
        };
        let mut html = String::with_capacity(head.len() + css.len() + cover.len() + 16 * 1024);
        let _ = write!(html, r#"<!DOCTYPE html><html lang="{}" dir="{}"><head>{head}"#, locale.code, locale.dir());
        for font in &game.preload {
            let _ = write!(
                html,
                r#"<link rel="preload" as="font" type="font/{}" href="{font}" crossorigin="anonymous">"#,
                font.rsplit('.').next().unwrap_or("woff2"),
            );
        }
        let _ = write!(
            html,
            concat!(
                r#"<link rel="modulepreload" href="{base}{js}">"#,
                r#"<link rel="preload" as="fetch" type="application/wasm" href="{base}{wasm}" crossorigin="anonymous">"#,
                "<style data-play>html,body{{background:{ground}!important;color:{ink}}}{css}</style><style>{moves}</style>",
                r#"<script type="speculationrules">{rules}</script></head><body><script>{prepaint}</script>"#,
                r#"<div id="play">{cover}</div>"#,
            ),
            base = BASE,
            js = js,
            wasm = wasm,
            ground = ground,
            ink = ink,
            css = css,
            moves = bridge.view_transition_css,
            rules = bridge.speculation_rules,
            prepaint = bridge.prepaint.body,
            cover = cover,
        );
        let ways = format!(
            r#"<p class="play-ways"><a href="{}">{}</a><a href="/games">{}</a></p>"#,
            Escaped(path),
            Escaped(&shared("try-again", "Try Again")),
            Escaped(&shared("back-to-games", "Back to games")),
        );
        let name = title["title"].as_str().unwrap_or(&game.id);
        let _ = write!(
            html,
            concat!(
                r#"<div id="play-wait" class="play-wait" role="status"><div class="play-turn"></div><p>{loading}</p>"#,
                r#"<div class="play-late"><p>{slow}</p>{ways}</div></div>"#,
                r#"<template id="play-broken"><div class="play-wait" role="alert"><p>{broken}</p>{ways}</div></template>"#,
            ),
            loading = Escaped(&shared("loading", "Loading…")),
            slow = Escaped(&shared("game-slow", "This is taking longer than it should.")),
            broken = Escaped(&shared("game-crashed-named", "{{gameName}} crashed").replace("{{gameName}}", name)),
            ways = ways,
        );
        if !words.is_empty() {
            let _ =
                write!(html, r#"<script type="application/json" id="play-words">{}</script>"#, block(&words.into()));
        }
        // Module scripts run in the order they stand: the game finds what these set up.
        let mut before = String::new();
        for script in &game.before {
            let _ = write!(before, r#"<script type="module" src="{script}"></script>"#);
        }
        let hub = hub.map_or_else(|| json!(bridge.hub), Value::clone);
        let _ = write!(
            html,
            concat!(
                r#"<script type="application/json" id="play-seed">{seed}</script>{before}"#,
                r#"<script type="module" src="{base}{js}"></script></body></html>"#,
            ),
            seed = block(&json!({ "user": user, "title": title, "hub": hub, "assets": game.assets })),
            base = BASE,
            before = before,
            js = js,
        );
        Document { headers: headers(bridge, locale.code), html: html.into(), status: StatusCode::OK, year: 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bridge::for_tests;

    fn games(test: &str) -> Games {
        let folder = std::env::temp_dir().join(format!("rmh-web-play-{}-{test}", std::process::id()));
        std::fs::create_dir_all(folder.join("words/es")).unwrap();
        let game = json!([
            { "id": "a-game", "path": "/a-game", "head": "<title>A game</title>", "title": { "title": "A </game>" },
              "namespaces": ["c-a-game", "shared"], "ground": "#000", "ink": "#fff", "preload": ["/f.woff2"],
              "css": ".a{}", "cover": "<i></i>", "assets": { "base": "https://cdn.test", "versions": {} } },
            { "id": "react", "path": "/react", "head": "", "title": null, "namespaces": [], "ground": "", "ink": "",
              "preload": [], "css": "", "cover": "" }
        ]);
        std::fs::write(folder.join("play.json"), game.to_string()).unwrap();
        std::fs::write(folder.join("words/es/shared.json"), r#"{"loading":"Cargando</script>","some":["x"]}"#).unwrap();
        let scripts = HashMap::from([("a-game".to_owned(), Script { js: "g.js".into(), wasm: "g.wasm".into() })]);
        let games = Games::load(folder.clone(), &scripts).unwrap();
        games.words("shared", "es");
        std::fs::remove_dir_all(folder).unwrap();
        games
    }

    fn html(document: Document) -> String {
        String::from_utf8(document.html.to_vec()).unwrap()
    }

    fn page(games: &Games, path: &str, language: &'static str, user: Option<&User>) -> String {
        let found = games.find(path, None).unwrap();
        html(games.draw(for_tests(), &found, found.head, path, language, user))
    }

    #[test]
    fn a_game_has_a_document_of_its_own() {
        let games = games("document");
        assert!(games.find("/react", None).is_none(), "nothing was built of it");
        assert!(!games.find("/a-game", None).unwrap().members);
        let page = page(&games, "/a-game", "en", None);
        for part in [
            r#"<html lang="en" dir="ltr"><head><title>A game</title>"#,
            r#"<div id="play"><i></i></div>"#,
            r#"href="/assets/rs/g.wasm""#,
            r#"<script type="module" src="/assets/rs/g.js"></script>"#,
            r#""user":null"#,
            r#""assets":{"base":"https://cdn.test","versions":{}}"#,
            "@view-transition",
            "A &lt;/game&gt; crashed",
        ] {
            assert!(page.contains(part), "{part}");
        }
        // Nothing of the site's sheets or script.
        assert!(!page.contains("/assets/site.css") && !page.contains("data-rmh-site") && !page.contains("play-words"));
    }

    #[test]
    fn a_readers_name_and_words_stay_in_their_blocks() {
        let games = games("words");
        let user = User { id: "u1".into(), name: Some("</script><b>".into()), ..User::default() };
        let page = page(&games, "/a-game", "es", Some(&user));
        assert!(page.contains(r#""name":"\u003c/script>\u003cb>""#) && page.contains("Cargando&lt;/script&gt;"));
        assert!(page.contains(r#"id="play-words">{"shared":{"loading":"Cargando\u003c/script>"}}"#));
    }

    fn alone(game: Value) -> Games {
        let mut all = json!({ "id": "a", "path": "/a", "head": "", "title": null, "namespaces": [], "ground": "",
            "ink": "", "preload": [], "css": "", "cover": "" });
        let own = game.as_object().unwrap().clone();
        all.as_object_mut().unwrap().extend(own);
        Games { games: vec![serde_json::from_value(all).unwrap()], ..Games::default() }
    }

    #[test]
    fn each_address_has_what_is_its_own() {
        let games = alone(json!({ "members": true, "hub": { "url": "https://own.test", "protocol": "1" }, "pages": [
            { "path": "/a", "head": "<title>All</title>" },
            { "path": "/a/import", "react": true },
            { "path": "/a/$id", "head": "<title>One</title>" },
            { "path": "/phone/$code", "members": false, "site_hub": true },
            { "path": "/discord", "members": false, "look": { "ground": "#123456", "ink": "#fff" } },
        ]}));
        let find = |path| games.find(path, None);
        assert!(find("/a").is_some_and(|found| found.members && found.hub.is_some()));
        assert!(find("/a/x1").is_some_and(|found| found.head == "<title>One</title>"));
        // A later pattern does not take an address that is left to React.
        assert!(find("/a/import").is_none() && find("/a/").is_none() && find("/b").is_none());
        assert!(find("/phone/X").is_some_and(|found| !found.members && found.hub.is_none()));
        assert!(page(&games, "/a/x1", "en", None).contains(r#""url":"https://own.test""#));
        assert!(page(&games, "/discord", "en", None).contains("background:#123456!important"));
    }

    #[test]
    fn a_members_page_is_left_to_node_without_a_share_link() {
        let games = alone(json!({ "members": true, "unless": "share" }));
        let open = |query: Option<&str>| !games.find("/a", query).unwrap().members;
        assert!(open(Some("share=abcDEF123_-abcDEF12345")) && open(Some("x=1&share=abcDEF123_-abcDEF12345")));
        for refused in [
            None,
            Some(""),
            Some("share="),
            Some("share=short"),
            Some("share=abcDEF123_-abcDEF1234!"),
            Some("share=1234567890123456789012"),
            Some("share=123456789012345678e123"),
            Some("shared=abcDEF123_-abcDEF12345"),
            Some("share=abcDEF123_-abcDEF12345&share=abcDEF123_-abcDEF12345"),
            Some("share=abcDEF123_-abcDEF12345&share"),
        ] {
            assert!(!open(refused), "{refused:?}");
        }
    }

    #[test]
    fn an_address_may_be_reacts_by_what_it_asks() {
        let games = alone(json!({ "react_query": "tab=old" }));
        assert!(games.find("/a", Some("tab=new")).is_some() && games.find("/a", Some("x=1&tab=old")).is_none());
    }

    #[test]
    fn a_page_has_its_own_scripts_before_the_games() {
        let games = alone(json!({ "before": ["/own.js"] }));
        let page = page(&games, "/a", "en", None);
        assert!(page.contains(r#"<script type="module" src="/own.js"></script><script type="module""#));
    }

    #[test]
    fn an_address_fits_its_pattern() {
        assert!(fits("/a/b", "/a/b"));
        assert!(fits("/a/lesson/$id", "/a/lesson/first"));
        assert!(!fits("/a/lesson/$id", "/a/lesson/"));
        assert!(!fits("/a/lesson/$id", "/a/lesson/first/more"));
        assert!(!fits("/a", "/a/b"));
    }
}
