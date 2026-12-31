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
    /// Only a member is drawn it: a visitor, and anyone whose session is gone, is Node's to send to sign in.
    #[serde(default)]
    pub member: bool,
    /// The game's other addresses, each with a head of its own.
    #[serde(default)]
    pages: Vec<Page>,
    /// A head for every address one segment under `path` that is none of the above (a room's).
    #[serde(default)]
    under: Option<String>,
    /// A head for every address one segment under each of these (a party's, under `party`).
    #[serde(default)]
    folders: Vec<Page>,
    /// The hub the game plays on, when it is not the site's.
    #[serde(default)]
    hub: Option<Value>,
    /// Scripts that a page under `under` (a room's) loads before the game's.
    #[serde(default)]
    scripts: Vec<String>,
    css: String,
    cover: String,
    #[serde(skip)]
    script: Script,
}

#[derive(Deserialize)]
struct Page {
    path: String,
    head: String,
}

impl Game {
    /// The head of the page at `path`, if it is one of this game's.
    fn head_at(&self, path: &str) -> Option<&str> {
        if path == self.path {
            return Some(&self.head);
        }
        self.pages.iter().find(|page| page.path == path).map(|page| page.head.as_str())
    }

    /// The head of an address one segment under the game's, where it has such pages.
    fn head_under(&self, path: &str) -> Option<&str> {
        let folder = path.rsplit_once('/').filter(|(_, last)| !last.is_empty()).map(|(folder, _)| folder);
        if let Some(found) = self.folders.iter().find(|page| Some(page.path.as_str()) == folder) {
            return Some(&found.head);
        }
        let rest = path.strip_prefix(&self.path)?.strip_prefix('/')?;
        self.under.as_deref().filter(|_| !rest.is_empty() && !rest.contains('/'))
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

    pub fn find(&self, path: &str) -> Option<(&Game, &str)> {
        // An address that is named goes before one that is only under another game's.
        let named = self.games.iter().find_map(|game| Some((game, game.head_at(path)?)));
        named.or_else(|| self.games.iter().find_map(|game| Some((game, game.head_under(path)?))))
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
        (game, head): (&Game, &str),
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
            game.path,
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
        // Module scripts run in the order they stand: the game finds what they set up.
        let room = game.under.as_deref() == Some(head);
        for script in game.scripts.iter().filter(|_| room) {
            let _ = write!(html, r#"<script type="module" src="{script}"></script>"#);
        }
        let _ = write!(
            html,
            concat!(
                r#"<script type="application/json" id="play-seed">{seed}</script>"#,
                r#"<script type="module" src="{base}{js}"></script></body></html>"#,
            ),
            seed = block(&match &game.hub {
                Some(hub) => json!({ "user": user, "title": game.title, "hub": hub }),
                None => json!({ "user": user, "title": game.title, "hub": bridge.hub }),
            }),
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
              "css": ".a{}", "cover": "<i></i>", "under": "<title>Room</title>",
              "pages": [{ "path": "/a-game/more", "head": "<title>More</title>" }],
              "folders": [{ "path": "/a-game/party", "head": "<title>Party</title>" }] },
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
        for (path, head) in [
            ("/a-game/more", Some("<title>More</title>")),
            ("/a-game/ABC123", Some("<title>Room</title>")),
            ("/a-game/party/ABC123", Some("<title>Party</title>")),
        ] {
            assert_eq!(games.find(path).map(|(_, head)| head), head, "{path}");
        }
        assert!(games.find("/a-game/").is_none() && games.find("/a-game/a/b").is_none());
        assert!(games.find("/a-game/party/").is_none());
        let page = html(games.draw(for_tests(), game, "en", None));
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
    fn a_readers_name_and_words_stay_in_their_blocks() {
        let games = games("words");
        let user = User { id: "u1".into(), name: Some("</script><b>".into()), ..User::default() };
        let page = html(games.draw(for_tests(), games.find("/a-game").unwrap(), "es", Some(&user)));
        assert!(page.contains(r#""name":"\u003c/script>\u003cb>""#) && page.contains("Cargando&lt;/script&gt;"));
        assert!(page.contains(r#"id="play-words">{"shared":{"loading":"Cargando\u003c/script>"}}"#));
    }
}
