//! The games and apps of the catalog, which more than the library draws: their names, their art, and which of their pages
//! have an address in every language.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;
use serde_json::Value;

use crate::calc::html::esc;

/// The library's titles, as the Vite build hands them over (`games()` in `scripts/web-rs/bridge.ts`): A to Z.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalogue {
    pub items: Vec<Title>,
    pub json_ld: Vec<Value>,
    /// What each title's own page draws with React's components (`titlePages()` in the bridge).
    #[serde(default)]
    pages: HashMap<String, TitlePages>,
    /// Each achievement's badge, locked and unlocked.
    #[serde(default)]
    badges: HashMap<String, [String; 2]>,
}

#[derive(Default, Deserialize)]
pub struct TitlePages {
    pub hero: String,
    /// Each card of the set: missing, held, and held in foil alone.
    pub cards: Vec<[String; 3]>,
}

pub fn title_art(id: &str) -> Option<&'static TitlePages> {
    catalogue().pages.get(id)
}

pub fn badge(id: &str, unlocked: bool) -> &'static str {
    catalogue().badges.get(id).map_or("", |states| &states[usize::from(unlocked)])
}

#[derive(Deserialize)]
pub struct Title {
    pub id: String,
    pub title: String,
    pub game: bool,
    /// Its page has an address per language.
    pub localized: bool,
    /// Its place in the catalog, the order Favorites lists it in.
    pub at: usize,
    pub words: String,
    pub play: Vec<String>,
    pub access: Vec<String>,
    /// Its art, as React draws it on a shelf.
    pub capsule: String,
    /// Where it is played, or where its newest version is downloaded from.
    #[serde(default)]
    pub href: String,
    /// It is downloaded and not played here.
    #[serde(default)]
    pub get: bool,
    #[serde(default)]
    pub about: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub genre: Vec<String>,
    /// The stem its key art's variants share, their widths, and the hue the stage is lit in.
    #[serde(default)]
    pub art: String,
    #[serde(default)]
    pub widths: String,
    #[serde(default)]
    pub hue: u32,
}

static CATALOGUE: OnceLock<Catalogue> = OnceLock::new();

/// Given once, when the server starts.
pub fn provide(catalogue: Catalogue) {
    let _ = CATALOGUE.set(catalogue);
}

pub fn catalogue() -> &'static Catalogue {
    CATALOGUE.get_or_init(Catalogue::default)
}

/// A title's card art, as React draws it on a shelf; its name in type when it has no picture (`.mq-type`).
pub fn capsule_of(id: &str) -> Option<String> {
    catalogue().items.iter().find(|title| title.id == id).map(art)
}

/// Every title, A to Z.
pub fn titles() -> &'static [Title] {
    &catalogue().items
}

/// What the catalog calls a title.
pub fn title_of(id: &str) -> Option<&'static str> {
    catalogue().items.iter().find(|title| title.id == id).map(|title| title.title.as_str())
}

/// The stem and widths of a title's key art, as the build made them.
pub fn art_of(id: &str) -> Option<(&'static str, &'static str)> {
    let title = catalogue().items.iter().find(|title| title.id == id && !title.art.is_empty())?;
    Some((title.art.as_str(), title.widths.as_str()))
}

/// The games a build may be made for: their ids and names.
pub fn made_for() -> Vec<(&'static str, &'static str)> {
    catalogue().items.iter().filter(|t| t.game).map(|t| (t.id.as_str(), t.title.as_str())).collect()
}

/// Whether `path` is the page of a title that has an address per language (`localizedPageOf`).
pub fn is_localized(path: &str) -> bool {
    let id = path.strip_prefix("/games/");
    id.is_some_and(|id| catalogue().items.iter().any(|title| title.localized && title.id == id))
}

/// A title with no art is set in type: its name, a word to a line, on a ground of its own colour.
pub fn art(title: &Title) -> String {
    if title.capsule.contains("<img") {
        return title.capsule.clone();
    }
    let hue = title.id.bytes().fold(0_u32, |hue, byte| (hue * 31 + u32::from(byte)) % 360);
    let words: String = title.title.split_whitespace().map(|word| ["<b>", &esc(word), "</b>"].concat()).collect();
    [r#"<span class="mq-type" aria-hidden="true" style="--h:"#, &hue.to_string(), r#"">"#, &words, "</span>"].concat()
}
