//! The files the browser runs a page's islands from (`scripts/web-rs/client.mjs`), kept in memory and served under
//! `/assets/rs/`, where the site's other hashed files are. The hash in a name lets a browser and Cloudflare keep it for
//! good (`deploy/apply-cloudflare-cache-rules.sh`).

use std::collections::HashMap;
use std::path::Path;

use bytes::Bytes;
use http::{HeaderMap, HeaderValue, Response, header};
use http_body_util::{Either, Full};
use serde::Deserialize;

use crate::Body;
use crate::play::Script;

pub const BASE: &str = "/assets/rs/";
const SCRIPT: &str = "text/javascript; charset=utf-8";
const WASM: &str = "application/wasm";

/// What a page with islands loads.
#[derive(Deserialize, Clone, Default)]
pub struct Entry {
    pub js: String,
    pub wasm: String,
    /// More WebAssembly, which the script asks for by itself.
    #[serde(default)]
    pub parts: Vec<String>,
    /// The files that each part of `ui/src/browser/lazy.rs` is in: its own, and those it shares with others.
    #[serde(default)]
    pub needs: HashMap<String, Vec<String>>,
}

pub struct Client {
    pub entry: Entry,
    /// The games there are (`scripts/web-rs/games.mjs`), by id.
    pub games: HashMap<String, Script>,
    /// The brand sites' scripts (`scripts/web-rs/sites.mjs`), by site.
    pub sites: HashMap<String, Script>,
    files: HashMap<String, File>,
}

struct File {
    kind: &'static str,
    plain: Bytes,
    brotli: Option<Bytes>,
}

impl Client {
    pub fn load(folder: &Path) -> Result<Self, String> {
        let read = |name: &str| {
            let path = folder.join(name);
            std::fs::read(&path).map(Bytes::from).map_err(|e| format!("{}: {e}", path.display()))
        };
        let entry: Entry = serde_json::from_slice(&read("entry.json")?).map_err(|e| format!("entry.json: {e}"))?;
        let mut files = HashMap::new();
        let parts = entry.parts.iter().map(|name| (name, WASM));
        for (name, kind) in [(&entry.js, SCRIPT), (&entry.wasm, WASM)].into_iter().chain(parts) {
            files.insert(name.clone(), File { kind, plain: read(name)?, brotli: read(&format!("{name}.br")).ok() });
        }
        // The brand sites' own, likewise.
        let mut sites: HashMap<String, Script> = match read("sites/sites.json") {
            Ok(list) => serde_json::from_slice(&list).map_err(|e| format!("sites.json: {e}"))?,
            Err(_) => HashMap::new(),
        };
        for site in sites.values_mut() {
            for (name, kind) in [(&mut site.js, SCRIPT), (&mut site.wasm, WASM)] {
                *name = ["sites/", name].concat();
                files.insert(name.clone(), File { kind, plain: read(name)?, brotli: read(&format!("{name}.br")).ok() });
            }
        }
        // The games' own, on a build that has them.
        let mut games: HashMap<String, Script> = match read("games/games.json") {
            Ok(list) => serde_json::from_slice(&list).map_err(|e| format!("games.json: {e}"))?,
            Err(_) => HashMap::new(),
        };
        for game in games.values_mut() {
            for (name, kind) in [(&mut game.js, SCRIPT), (&mut game.wasm, WASM)] {
                *name = ["games/", name].concat();
                files.insert(name.clone(), File { kind, plain: read(name)?, brotli: read(&format!("{name}.br")).ok() });
            }
        }
        Ok(Self { entry, games, sites, files })
    }

    /// Serves these files too: what the games' sheets name, and their libraries' scripts. A script's `.br` beside it
    /// is its Brotli form, not a file of its own.
    pub fn add(&mut self, files: impl Iterator<Item = (String, Bytes)>) {
        let (small, files): (HashMap<_, _>, Vec<_>) = {
            let mut small = HashMap::new();
            let mut plain = Vec::new();
            for (name, bytes) in files {
                match name.strip_suffix(".br") {
                    Some(of) => {
                        small.insert(of.to_owned(), bytes);
                    }
                    None => plain.push((name, bytes)),
                }
            }
            (small, plain)
        };
        self.files.extend(files.into_iter().map(|(name, plain)| {
            let kind = match name.rsplit('.').next() {
                Some("js") => SCRIPT,
                Some("woff2") => "font/woff2",
                Some("webp") => "image/webp",
                Some("png") => "image/png",
                Some("svg") => "image/svg+xml",
                _ => "application/octet-stream",
            };
            let brotli = small.get(&name).cloned();
            (name, File { kind, plain, brotli })
        }));
    }

    pub fn answer(&self, name: &str, request: &HeaderMap) -> Option<Response<Body>> {
        let file = self.files.get(name)?;
        let accepts = |value: &HeaderValue| {
            value
                .to_str()
                .is_ok_and(|v| v.split(',').any(|one| one.split(';').next().is_some_and(|c| c.trim() == "br")))
        };
        let brotli = file.brotli.as_ref().filter(|_| request.get_all(header::ACCEPT_ENCODING).iter().any(accepts));
        let mut response = Response::new(Either::Left(Full::new(brotli.unwrap_or(&file.plain).clone())));
        let headers = response.headers_mut();
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(file.kind));
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=31536000, immutable"));
        headers.insert(header::VARY, HeaderValue::from_static("Accept-Encoding"));
        headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
        if brotli.is_some() {
            headers.insert(header::CONTENT_ENCODING, HeaderValue::from_static("br"));
        }
        Some(response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_sent_as_the_browser_can_read_it() {
        let folder = std::env::temp_dir().join(format!("rmh-web-client-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for (name, text) in
            [("entry.json", r#"{"js":"a.js","wasm":"a.wasm"}"#), ("a.js", "js"), ("a.js.br", "br"), ("a.wasm", "wasm")]
        {
            std::fs::write(folder.join(name), text).unwrap();
        }
        let client = Client::load(&folder);
        std::fs::remove_dir_all(&folder).unwrap();
        let client = client.unwrap();

        let asks = |accepts: &'static str| {
            HeaderMap::from_iter([(header::ACCEPT_ENCODING, HeaderValue::from_static(accepts))])
        };
        let encoding = |name: &str, accepts: &'static str| {
            let answer = client.answer(name, &asks(accepts)).unwrap();
            answer.headers().get(header::CONTENT_ENCODING).map(|v| v.to_str().unwrap().to_owned())
        };
        assert_eq!(encoding("a.js", "gzip, br;q=1.0").as_deref(), Some("br"));
        assert_eq!(encoding("a.js", "gzip"), None);
        assert_eq!(encoding("a.wasm", "br"), None);
        assert!(client.answer("entry.json", &asks("br")).is_none() && client.answer("../a.js", &asks("br")).is_none());
    }
}
