//! The packs and the engine's files (`engine/game-pack.json`, `engine/engine.json`), and where a pack may write.

use std::collections::BTreeMap;

use serde::Deserialize;

pub const ENGINE_BASE: &str = "/balatro/engine/";
pub const PACK_BASE: &str = "/api/balatro/pack/";
pub const GAME_DIR: &str = "/Balatro";
pub const SAVE_ROOT: &str = "/home/web_user/love";
pub const SAVE_DIR: &str = "/home/web_user/love/Balatro";
/// localStorage key the multiplayer session sets while the player holds a seat in a running match.
pub const MP_REJOIN_HINT_KEY: &str = "rmh-balatro-mp-rejoin";
pub const ROTATE_HINT_KEY: &str = "rmh-balatro-rotate-hint";
pub const CACHE_DB: &str = "rmh-balatro";
pub const CACHE_STORE: &str = "packs";

/// Where a boot is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Download,
    Unpack,
    Start,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PackInfo {
    pub file: String,
    pub bytes: f64,
    pub sha256: String,
}

impl PackInfo {
    /// What the ready marker of a mounted pack says.
    pub fn version(&self) -> &str {
        self.sha256.get(..12).unwrap_or(&self.sha256)
    }
}

#[derive(Debug, Deserialize)]
pub struct Packs {
    pub version: String,
    pub core: PackInfo,
    pub audio: PackInfo,
    #[serde(default)]
    pub mp: Option<PackInfo>,
    #[serde(default)]
    pub release: Option<PackInfo>,
}

pub fn packs() -> Option<Packs> {
    kit::json::read(include_str!("../../../../../features/balatro/engine/game-pack.json"))
}

#[derive(Deserialize)]
struct EngineFile {
    sha256: String,
}

/// An engine file's address, versioned by its hash: the edge caches these paths for hours.
pub fn engine_url(name: &str) -> String {
    let files: Option<BTreeMap<String, EngineFile>> =
        kit::json::read(include_str!("../../../../../features/balatro/engine/engine.json"));
    match files.as_ref().and_then(|files| files.get(name)) {
        Some(info) => [ENGINE_BASE, name, "?v=", info.sha256.get(..12).unwrap_or(&info.sha256)].concat(),
        None => [ENGINE_BASE, name].concat(),
    }
}

/// Where a multiplayer pack's entry is written, or None to refuse it: only under an `rmh_mp/` directory, so a pack can
/// never replace a game file or reach outside /Balatro.
pub fn mp_pack_path(name: &str) -> Option<String> {
    let allowed = |b: u8| b.is_ascii_alphanumeric() || b"_-./".contains(&b);
    if name.is_empty() || !name.bytes().all(allowed) || name.starts_with('/') || name.ends_with('/') {
        return None;
    }
    let parts: Vec<&str> = name.split('/').collect();
    let dirs = parts.get(..parts.len() - 1).unwrap_or_default();
    if parts.iter().any(|p| matches!(*p, "" | "." | "..")) || !dirs.contains(&"rmh_mp") {
        return None;
    }
    Some([GAME_DIR, "/", name].concat())
}

/// Where a mounted optional pack's marker lives.
pub fn optional_pack_marker(kind: &str) -> String {
    ["/rmh/mp/packs/", kind].concat()
}

/// main.lua with the platform layer required first, on the same line.
pub fn patch_main(source: &str) -> String {
    ["require \"rmh_web\"; ", source].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_packs_and_the_engine_are_the_typescripts() {
        let packs = packs().unwrap();
        assert!(packs.core.file.starts_with("core-") && packs.audio.file.starts_with("audio-"));
        assert!(packs.mp.is_some() && packs.release.is_some());
        assert!(engine_url("love.wasm").starts_with("/balatro/engine/love.wasm?v="));
        assert_eq!(engine_url("other"), "/balatro/engine/other");
    }

    #[test]
    fn a_pack_writes_under_rmh_mp_alone() {
        assert_eq!(mp_pack_path("rmh_mp/a.lua"), Some("/Balatro/rmh_mp/a.lua".into()));
        assert!(mp_pack_path("resources/textures/2x/rmh_mp/x.png").is_some());
        for no in ["main.lua", "rmh_mp", "/rmh_mp/a", "rmh_mp/", "rmh_mp/../main.lua", "rmh_mp//a", "rmh_mp/a b", ""] {
            assert_eq!(mp_pack_path(no), None, "{no}");
        }
        assert_eq!(patch_main("x()"), "require \"rmh_web\"; x()");
    }
}
