//! Where game files come from (formats/vpk.ts GameFileSystem). Reading is synchronous: a native server reads folders
//! and VPKs, and the browser fetches what a map needs into a [`MemorySource`] before it asks.

use std::collections::HashMap;
use std::sync::Arc;

/// A source of game files, named as the game names them ("materials/foo/bar.vmt").
pub trait AssetSource: Send + Sync {
    /// The file's bytes, or `None`. `path` is already through [`normalize_game_path`].
    fn read(&self, path: &str) -> Option<Arc<[u8]>>;

    fn exists(&self, path: &str) -> bool {
        self.read(path).is_some()
    }
}

/// Lower case, forward slashes, no leading "./" or "/", no doubled slashes.
pub fn normalize_game_path(path: &str) -> String {
    let p = path.replace('\\', "/").to_lowercase();
    let mut p = p.as_str();
    while let Some(rest) = p.strip_prefix("./") {
        p = rest;
    }
    let mut out = String::with_capacity(p.len());
    for c in p.trim_start_matches('/').chars() {
        if c != '/' || !out.ends_with('/') {
            out.push(c);
        }
    }
    out
}

/// Files already in memory (the browser, tests).
#[derive(Default)]
pub struct MemorySource(HashMap<String, Arc<[u8]>>);

impl MemorySource {
    pub fn insert(&mut self, path: &str, bytes: impl Into<Arc<[u8]>>) {
        self.0.insert(normalize_game_path(path), bytes.into());
    }
}

impl AssetSource for MemorySource {
    fn read(&self, path: &str) -> Option<Arc<[u8]>> {
        self.0.get(path).cloned()
    }
}

/// Searches its sources in order and takes the first hit, as gameinfo.txt's search paths do.
#[derive(Default)]
pub struct SearchPaths(pub Vec<Box<dyn AssetSource>>);

impl AssetSource for SearchPaths {
    fn read(&self, path: &str) -> Option<Arc<[u8]>> {
        self.0.iter().find_map(|s| s.read(path))
    }
}

/// Loose files under a folder.
#[cfg(not(target_arch = "wasm32"))]
pub struct DirSource(pub std::path::PathBuf);

#[cfg(not(target_arch = "wasm32"))]
impl AssetSource for DirSource {
    fn read(&self, path: &str) -> Option<Arc<[u8]>> {
        let outside = std::path::Path::new(path)
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir));
        if outside {
            return None;
        }
        std::fs::read(self.0.join(path)).ok().map(Into::into)
    }
}
