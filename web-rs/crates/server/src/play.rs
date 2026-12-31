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
    ground: String,
    ink: String,
    preload: Vec<String>,
    css: String,
    cover: String,
    /// Only a member is drawn this page; anybody else is React's, which sends them to sign in.
    #[serde(default)]
    members: bool,
    /// The addresses drawn, for one that is many pages: each with a head of its own. Empty for one that is `path` alone.
    #[serde(default)]
    pages: Vec<SubPage>,
    #[serde(skip)]
    script: Script,
}

/// One address of a game with several. A `$` segment of `path` stands for any one segment.
#[derive(Deserialize)]
struct SubPage {
    path: String,
    head: String,
    /// React's after all: an address a later `$` one would take (`songs/import` before `songs/$songId`).
    #[serde(default)]
    react: bool,
    /// Whether this address alone is for members, when it differs from the game's.
    #[serde(default)]
    members: Option<bool>,
    /// For the page of a shared link: `head` is that of a link that is gone, and this makes a live one's.
    #[serde(default)]
    share: Option<Share>,
}

/// The first that fits: a fixed address goes before a `$` one.
fn address<'a>(pages: &'a [SubPage], path: &str) -> Option<&'a SubPage> {
    pages.iter().find(|page| fits(&page.path, path)).filter(|page| !page.react)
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

/// The game drawn at an address, with what is that address's own.
pub struct Found<'a> {
    pub game: &'a Game,
    pub head: &'a str,
    /// Only a member is drawn it.
    pub members: bool,
    pub share: Option<&'a Share>,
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

    /// The game drawn at `path`.
    pub fn find(&self, path: &str) -> Option<Found<'_>> {
        self.games.iter().find_map(|game| {
            if game.pages.is_empty() {
                let found = Found { game, head: &game.head, members: game.members, share: None };
                return (game.path == path).then_some(found);
            }
            let page = address(&game.pages, path)?;
            let members = page.members.unwrap_or(game.members);
            Some(Found { game, head: &page.head, members, share: page.share.as_ref() })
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
        (game, head): (&Game, &str),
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
            seed = block(&json!({ "user": user, "title": game.title, "hub": bridge.hub })),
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
        let found = games.find("/a-game").unwrap();
        assert!(!found.members);
        let page = html(games.draw(for_tests(), (found.game, found.head), "/a-game", "en", None));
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
        let found = games.find("/a-game").unwrap();
        let page = html(games.draw(for_tests(), (found.game, found.head), "/a-game", "es", Some(&user)));
        assert!(page.contains(r#""name":"\u003c/script>\u003cb>""#) && page.contains("Cargando&lt;/script&gt;"));
        assert!(page.contains(r#"id="play-words">{"shared":{"loading":"Cargando\u003c/script>"}}"#));
    }

    #[test]
    fn an_address_left_to_react_is_not_taken_by_a_later_pattern() {
        let page =
            |path: &str, react| SubPage { path: path.into(), head: String::new(), react, members: None, share: None };
        let pages = [page("/a/import", true), page("/a/$id", false)];
        assert!(address(&pages, "/a/import").is_none());
        assert!(address(&pages, "/a/x1").is_some_and(|p| p.path == "/a/$id"));
    }

    #[test]
    fn a_page_may_say_for_itself_whether_it_is_for_members() {
        let page = |path: &str, members| SubPage {
            path: path.into(),
            head: String::new(),
            react: false,
            members,
            share: None,
        };
        let game = Game {
            id: "a".into(),
            path: "/a".into(),
            head: String::new(),
            title: Value::Null,
            namespaces: Vec::new(),
            ground: String::new(),
            ink: String::new(),
            preload: Vec::new(),
            css: String::new(),
            cover: String::new(),
            members: true,
            pages: vec![page("/a", None), page("/a/r/$token", Some(false))],
            script: Script::default(),
        };
        let games = Games { games: vec![game], ..Games::default() };
        assert!(games.find("/a").is_some_and(|found| found.members));
        assert!(games.find("/a/r/x").is_some_and(|found| !found.members));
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
