//! What stands behind a page: one colour over the whole window and the page's own look at the space all pages share
//! (`fibres.rs`, `sheets/ground.css`, docs/design/epoch.md). The drawing is in the document itself, so it is never late
//! and asks for nothing.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use crate::fibres::{self, View};

pub const SHEET: &str = include_str!("../sheets/ground.css");

/// A page's ground: the name its colour goes by in `sheets/ground.css`, and where it looks at the space from.
pub struct Ground {
    pub set: &'static str,
    pub view: View,
}

/// Every set's view, which the browser has too (`lib/planet/space/sets.ts`): outer, inner, xw, yw, zw, tilt, yaw, size, x, y,
/// span, phase (`fibres::View`). The place each gives most room is the end side, under the page's title: the page of 1600 by
/// 1000 covers the window and keeps that side; a phone sees its last 460.
static VIEWS: LazyLock<BTreeMap<String, View>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../lib/planet/space/views.json")).expect("views.json: a view a set")
});

/// The ground of the page at `path`, as `pages::PAGES` writes it. None for a page with a frame of its own.
pub fn of(path: &str) -> Option<Ground> {
    let first = path.split('/').nth(1).unwrap_or_default();
    let set = match (first, path) {
        ("", _) => "home",
        ("admin", _) => "admin",
        ("games", "/games/store" | "/games/store/:gameId") => "shop-front",
        ("games", _) => "games",
        ("news", _) => "news",
        ("blog", _) => "blog",
        ("library", _) => "library",
        ("communities" | "c", _) => "communities",
        ("store", _) => "store",
        ("study", "/study/browse") => "study-browse",
        ("study", "/study/stats") => "study-stats",
        ("study", "/study/review") => "study-review",
        ("study", "/study/:deckId/practice") => "study-practice",
        ("study", _) => "study",
        ("rings", _) => "rings",
        ("spaces", _) => "spaces",
        ("connections", _) => "connections",
        ("feeds" | "lists", _) => "feeds",
        ("saves", _) => "saves",
        ("series", _) => "series",
        ("predictions", _) => "predictions",
        ("compete", _) => "compete",
        ("wager", _) => "wager",
        ("jams", _) => "jams",
        ("tournaments", _) => "tournament",
        ("calendar", _) => "calendar",
        ("when", _) => "when",
        ("office-hours", _) => "office-hours",
        ("qotd", _) => "qotd",
        ("photo-of-the-day", _) => "photo-of-the-day",
        ("create" | "analytics" | "drafts" | "builds", _) => "create",
        ("messages" | "groups" | "personas", _) => "inbox",
        ("tools", _) => "tools",
        ("wallet", _) => "wallet",
        ("progress", _) => "progress",
        ("lights-out", _) => "lights-out",
        ("canvas", _) => "canvas",
        ("marathon", _) => "marathon",
        ("hunt", _) => "hunt",
        ("services", _) => "services",
        ("ventures", _) => "ventures",
        ("developer", _) => "developer",
        ("u", "/u/:userid") | ("follows", _) => "profile",
        ("u" | "thread" | "moments", _) => "post",
        ("tag", _) => "tag",
        ("explore", _) => "explore",
        ("privacy" | "terms" | "cookies" | "copyright", _) => "paper",
        ("credits", _) => "credits",
        ("museum", _) => "museum",
        ("security", _) => "security",
        ("history", _) => "history",
        ("quotes", _) => "quotes",
        ("roadmap", _) => "roadmap",
        ("sections", _) => "sections",
        ("out" | "not-found", _) => "out",
        ("site-history", _) => "strata",
        ("help", _) => "help",
        ("safety", _) => "rope",
        ("translate", _) => "stones",
        ("settings" | "trash", _) => "settings",
        ("share", _) => "create",
        ("advent", _) => "advent",
        ("exchange", _) => "exchange",
        ("emoji-packs" | "rmhbox-packs", _) => "packs",
        ("rmexchange", _) => "trade",
        ("login" | "reset-password" | "oauth" | "account", _) => "door",
        _ => return None,
    };
    Some(Ground { set, view: *VIEWS.get(set)? })
}

impl Ground {
    pub fn markup(&self) -> String {
        format!(
            r#"<div class="set-ground" aria-hidden="true" style="--x:{};--y:{}">{}</div>"#,
            self.view[8],
            self.view[9],
            fibres::draw(self.set, &self.view)
        )
    }
}
