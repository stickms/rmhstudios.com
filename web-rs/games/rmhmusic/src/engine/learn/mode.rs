//! `learn/mode.ts`: light or dark.

kit::names!(Mode { Light = "light", Dark = "dark" });

pub const MODE_STORAGE_KEY: &str = "rmhmusic-mode";

/// A stored choice wins (`{"dark":true}`), anything else follows the system.
pub fn resolve_mode(stored: Option<&str>, prefers_dark: bool) -> Mode {
    #[derive(serde::Deserialize)]
    struct Stored {
        dark: bool,
    }
    let dark = stored.and_then(|text| kit::json::read::<Stored>(text)).map_or(prefers_dark, |s| s.dark);
    if dark { Mode::Dark } else { Mode::Light }
}

pub fn serialize_mode(mode: Mode) -> String {
    format!("{{\"dark\":{}}}", mode == Mode::Dark)
}
