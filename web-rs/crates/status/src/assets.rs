//! What the pages carry in them: the stylesheets, the two scripts and the one font (style.go, script.go, embed.go).
//! The files in `assets/` are go-services' own text; `tests/assets.rs` holds them to it while the Go code stands.

use std::sync::LazyLock;

use regex::Regex;
use sha2::{Digest, Sha256};

pub const FONT: &[u8] = include_bytes!("../assets/rcb-latin.woff2");
pub const FIELD_JS: &str = include_str!("../assets/field.js");
pub const PAGE_JS_SOURCE: &str = include_str!("../assets/page.js");
pub const BOOT_JS: &str = include_str!("../assets/boot.js");
pub const EMBED_JS: &str = include_str!("../assets/embed.js");
pub const EMBED_CSS: &str = include_str!("../assets/embed.css");
pub const STYLE_CORE: &str = include_str!("../assets/core.css");
pub const STYLE_HOME: &str = include_str!("../assets/home.css");
pub const STYLE_STATION: &str = include_str!("../assets/station.css");
pub const STYLE_PAGES: &str = include_str!("../assets/pages.css");
pub const STYLE_PREFS: &str = include_str!("../assets/prefs.css");

fn regex(pattern: &str) -> Regex {
    match Regex::new(pattern) {
        Ok(r) => r,
        Err(e) => unreachable!("a fixed pattern: {e}"),
    }
}

/// Drops the comments that have a line to themselves, and indentation.
pub fn minify_js(source: &str) -> String {
    regex(r"(?m)^[\t\n\x0C\r ]*(?:/\*(?s:.*?)\*/[\t\n\x0C\r ]*)?").replace_all(source, "").into_owned()
}

/// Drops comments and the space around braces, semicolons and commas.
pub fn minify_css(source: &str) -> String {
    let s = regex(r"(?s)/\*.*?\*/").replace_all(source, "");
    let s = regex(r"[\t\n\x0C\r ]+").replace_all(&s, " ");
    let s = regex(r"[\t\n\x0C\r ]*([{};,])[\t\n\x0C\r ]*").replace_all(&s, "$1");
    format!("{}\n", s.trim())
}

pub fn short_hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().take(5).map(|b| format!("{b:02x}")).collect()
}

pub struct Asset {
    pub path: String,
    pub body: Vec<u8>,
    pub content_type: &'static str,
    pub etag: String,
}

fn asset(prefix: &str, suffix: &str, body: Vec<u8>, content_type: &'static str) -> Asset {
    let hash = short_hash(&body);
    Asset { path: format!("/_/{prefix}-{hash}.{suffix}"), etag: format!("\"{hash}\""), body, content_type }
}

pub static FONT_ASSET: LazyLock<Asset> = LazyLock::new(|| asset("rcb", "woff2", FONT.to_vec(), "font/woff2"));

pub static SCRIPT_ASSET: LazyLock<Asset> = LazyLock::new(|| {
    let script = minify_js(&format!("{FIELD_JS}{PAGE_JS_SOURCE}"));
    asset("page", "js", script.into_bytes(), "text/javascript; charset=utf-8")
});

fn font_face() -> String {
    format!(
        "@font-face{{font-family:\"Radio Canada Big\";src:url({}) format(\"woff2\");font-weight:400 700;font-style:normal;font-display:swap}}@font-face{{font-family:\"RCB fallback\";src:local(\"Arial\"),local(\"Helvetica Neue\"),local(\"Segoe UI\");size-adjust:97%;ascent-override:93%;descent-override:24%}}\n",
        FONT_ASSET.path
    )
}

fn sheet(part: &str) -> String {
    minify_css(&format!("{}{STYLE_CORE}{part}{STYLE_PREFS}", font_face()))
}

static HOME_CSS: LazyLock<String> = LazyLock::new(|| sheet(STYLE_HOME));
static STATION_CSS: LazyLock<String> = LazyLock::new(|| sheet(STYLE_STATION));
static PAGES_CSS: LazyLock<String> = LazyLock::new(|| sheet(STYLE_PAGES));

/// The stylesheet a surface inlines.
pub fn css_for(surface: &str) -> &'static str {
    match surface {
        "home" => &HOME_CSS,
        "station" => &STATION_CSS,
        _ => &PAGES_CSS,
    }
}
