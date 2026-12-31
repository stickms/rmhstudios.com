//! `lib/rebar-rutabaga/pages.ts`: the site's pages, with the figure, the splash colours and the menu picture of each.

use super::menu::COURSES;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PageKey {
    Index,
    Menu,
    Kitchen,
    Cellar,
    House,
    Rooms,
    PrivateDining,
    Reservations,
    Visit,
}

impl PageKey {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Index => "index",
            Self::Menu => "menu",
            Self::Kitchen => "kitchen",
            Self::Cellar => "cellar",
            Self::House => "house",
            Self::Rooms => "rooms",
            Self::PrivateDining => "private-dining",
            Self::Reservations => "reservations",
            Self::Visit => "visit",
        }
    }
}

/// The figure each page is drawn from, as a glyph in the menu overlay.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PageGlyph {
    Candle,
    Disc,
    Docket,
    Bottle,
    Hook,
    Plan,
    Setting,
    Tally,
    Arrow,
}

/// Three colours a wipe floods with, bottom layer first.
pub type WipeInks = [&'static str; 3];

#[derive(Clone, Copy, Debug)]
pub struct PageEntry {
    pub key: PageKey,
    pub path: &'static str,
    pub glyph: PageGlyph,
    /// The torn-paper splash that covers the screen on the way to this page.
    pub wipe: WipeInks,
    /// The chrome's cut-out picture for this page in the menu overlay.
    pub pic: &'static str,
}

const fn entry(key: PageKey, path: &'static str, glyph: PageGlyph, wipe: WipeInks, pic: &'static str) -> PageEntry {
    PageEntry { key, path, glyph, wipe, pic }
}

pub const PAGE_GROUNDS: [PageEntry; 9] = [
    entry(PageKey::Index, "/rebar-rutabaga", PageGlyph::Candle, ["#ff3b1f", "#14e0c8", "#ffe14d"], "lamp"),
    entry(PageKey::Menu, "/rebar-rutabaga/menu", PageGlyph::Disc, ["#ff2fa0", "#1d2bff", "#c8ff2e"], "radiolaria"),
    entry(
        PageKey::Kitchen,
        "/rebar-rutabaga/kitchen",
        PageGlyph::Docket,
        ["#ff8a00", "#00a86b", "#ff3df2"],
        "kochi-fish",
    ),
    entry(
        PageKey::Cellar,
        "/rebar-rutabaga/cellar",
        PageGlyph::Bottle,
        ["#6b00ff", "#ff5a36", "#a6ff00"],
        "alabastron",
    ),
    entry(PageKey::House, "/rebar-rutabaga/house", PageGlyph::Hook, ["#00b3ff", "#ff0054", "#ffd400"], "foundry"),
    entry(PageKey::Rooms, "/rebar-rutabaga/rooms", PageGlyph::Plan, ["#00ff9c", "#ff4f00", "#3a00c9"], "heart"),
    entry(
        PageKey::PrivateDining,
        "/rebar-rutabaga/private-dining",
        PageGlyph::Setting,
        ["#d4007a", "#ffe600", "#0047ff"],
        "decanter",
    ),
    entry(
        PageKey::Reservations,
        "/rebar-rutabaga/reservations",
        PageGlyph::Tally,
        ["#ff1744", "#2bff88", "#2200aa"],
        "turtle-bell",
    ),
    entry(PageKey::Visit, "/rebar-rutabaga/visit", PageGlyph::Arrow, ["#0099ff", "#ff7700", "#e6ff00"], "map-1866"),
];

/// A course page floods in its own colours, apart from the menu's.
pub const COURSE_WIPE: WipeInks = ["#ff00c8", "#00ffd5", "#ff9900"];
/// An address the site does not have floods in the pinball machine's colours.
pub const STATUS_WIPE: WipeInks = ["#2d1bff", "#ff2bd6", "#fff200"];

fn trim(path: &str) -> &str {
    let path = path.trim_end_matches('/');
    if path.is_empty() { "/" } else { path }
}

fn course_slug(path: &str) -> Option<&str> {
    path.strip_prefix("/rebar-rutabaga/menu/").filter(|slug| !slug.is_empty() && !slug.contains('/'))
}

/// The colours of the wipe on the way to `path`.
pub fn wipe_inks_for(path: &str) -> WipeInks {
    let path = trim(path);
    if course_slug(path).is_some() {
        return COURSE_WIPE;
    }
    PAGE_GROUNDS.iter().find(|page| page.path == path).map_or(STATUS_WIPE, |page| page.wipe)
}

/// The folder under `public/rebar-rutabaga/collage/` that holds the pictures of the page at `path`.
pub fn collage_key_for(path: &str) -> String {
    let path = trim(path);
    if let Some(slug) = course_slug(path) {
        let known = COURSES.iter().any(|course| course.id == slug);
        return if known { format!("course/{slug}") } else { "status".to_string() };
    }
    match PAGE_GROUNDS.iter().find(|page| page.path == path).map(|page| page.key) {
        Some(PageKey::PrivateDining) => "private".to_string(),
        Some(key) => key.as_str().to_string(),
        None => "status".to_string(),
    }
}
