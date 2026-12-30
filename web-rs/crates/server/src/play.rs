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
    ground: String,
    ink: String,
    preload: Vec<String>,
    css: String,
    cover: String,
    #[serde(skip)]
    script: Script,
    /// Other addresses the same page answers.
    #[serde(default)]
    pages: Vec<Page>,
    /// A hub of the game's own, in place of the site's.
    #[serde(default)]
    hub: Option<Value>,
    /// Where sign-in leads back to, where a signed-out reader is sent away.
    #[serde(default, rename = "signIn")]
    sign_in: Option<String>,
}

/// Another address of a game's page, with a head of its own.
#[derive(Deserialize)]
struct Page {
    /// `*` stands for one part of the path.
    at: String,
    head: String,
    /// Nobody is asked to sign in.
    #[serde(default)]
    open: bool,
    /// The site's hub, whatever the game's own is.
    #[serde(default, rename = "siteHub")]
    site_hub: bool,
}

fn matches(pattern: &str, path: &str) -> bool {
    let mut parts = path.split('/');
    let every = pattern
        .split('/')
        .all(|want| parts.next().is_some_and(|part| if want == "*" { !part.is_empty() } else { part == want }));
    every && parts.next().is_none()
}

impl Game {
    /// The other address `path` is, if it is not the game's first. The patterns are tried in the order they are written.
    fn page(&self, path: &str) -> Option<&Page> {
        if path == self.path { None } else { self.pages.iter().find(|page| matches(&page.at, path)) }
    }

    /// Where a signed-out reader of `path` is sent.
    pub fn sign_in(&self, path: &str) -> Option<String> {
        let back = self.sign_in.as_deref().filter(|_| !self.page(path).is_some_and(|page| page.open))?;
        Some(["/login?callbackURL=", &back.replace('/', "%2F")].concat())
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

    pub fn find(&self, path: &str) -> Option<&Game> {
        self.games.iter().find(|game| game.path == path || game.page(path).is_some())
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
        game: &Game,
        path: &str,
        language: &'static str,
        user: Option<&User>,
    ) -> Document {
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
        let other = game.page(path);
        let head = other.map_or(&game.head, |page| &page.head);
        let hub = match &game.hub {
            Some(own) if !other.is_some_and(|page| page.site_hub) => own.clone(),
            _ => json!(bridge.hub),
        };
        let mut html = String::with_capacity(head.len() + css.len() + cover.len() + 16 * 1024);
        let _ = write!(html, r#"<!DOCTYPE html><html lang="{}" dir="{}"><head>{head}"#, locale.code, locale.dir());
        for font in &game.preload {
            let _ = write!(
                html,
                r#"<link rel="preload" as="font" type="font/woff2" href="{font}" crossorigin="anonymous">"#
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
        let name = game.title["title"].as_str().unwrap_or(&game.id);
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
        let _ = write!(
            html,
            concat!(
                r#"<script type="application/json" id="play-seed">{seed}</script>"#,
                r#"<script type="module" src="{base}{js}"></script></body></html>"#,
            ),
            seed = block(&json!({ "user": user, "title": game.title, "hub": hub })),
            base = BASE,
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
              "css": ".a{}", "cover": "<i></i>" },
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

    #[test]
    fn a_game_has_a_document_of_its_own() {
        let games = games("document");
        assert!(games.find("/react").is_none(), "nothing was built of it");
        let game = games.find("/a-game").unwrap();
        let page = html(games.draw(for_tests(), game, "/a-game", "en", None));
        for part in [
            r#"<html lang="en" dir="ltr"><head><title>A game</title>"#,
            r#"<div id="play"><i></i></div>"#,
            r#"href="/assets/rs/g.wasm""#,
            r#"<script type="module" src="/assets/rs/g.js"></script>"#,
            r#""user":null"#,
            "@view-transition",
            "A &lt;/game&gt; crashed",
        ] {
            assert!(page.contains(part), "{part}");
        }
        // Nothing of the site's sheets or script.
        assert!(!page.contains("/assets/site.css") && !page.contains("data-rmh-site") && !page.contains("play-words"));
    }

    #[test]
    fn one_page_answers_several_addresses() {
        let page = |at: &str, open: bool| Page { at: at.into(), head: String::new(), open, site_hub: open };
        let mut game = games("addresses").games.remove(0);
        game.sign_in = Some("/a-game".into());
        game.pages = vec![page("/a-game/*", false), page("/pad/*", true)];
        let games = Games { games: vec![game], ..Games::default() };
        for path in ["/a-game", "/a-game/ABC", "/pad/x"] {
            assert!(games.find(path).is_some(), "{path}");
        }
        for path in ["/a-game/", "/a-game/a/b", "/pad", "/other"] {
            assert!(games.find(path).is_none(), "{path}");
        }
        let game = games.find("/a-game").unwrap();
        assert_eq!(game.sign_in("/a-game/ABC").as_deref(), Some("/login?callbackURL=%2Fa-game"));
        assert_eq!(game.sign_in("/pad/x"), None);
    }

    #[test]
    fn a_readers_name_and_words_stay_in_their_blocks() {
        let games = games("words");
        let user = User { id: "u1".into(), name: Some("</script><b>".into()), ..User::default() };
        let page = html(games.draw(for_tests(), games.find("/a-game").unwrap(), "/a-game", "es", Some(&user)));
        assert!(page.contains(r#""name":"\u003c/script>\u003cb>""#) && page.contains("Cargando&lt;/script&gt;"));
        assert!(page.contains(r#"id="play-words">{"shared":{"loading":"Cargando\u003c/script>"}}"#));
    }
}
