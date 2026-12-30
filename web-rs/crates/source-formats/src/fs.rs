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

/// Lower case, forward slashes, no leading slash.
pub fn normalize_game_path(path: &str) -> String {
    let p = path.replace('\\', "/").to_lowercase();
    p.split('/').filter(|s| !s.is_empty() && *s != ".").collect::<Vec<_>>().join("/")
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
        if path.split('/').any(|s| s == "..") {
            return None;
        }
        std::fs::read(self.0.join(path)).ok().map(Into::into)
    }
}
