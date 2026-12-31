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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_in_the_frame_has_a_ground_of_its_own_colour() {
        let sheet = SHEET;
        // The document's alone: a control with a `data-set` of its own is no page.
        assert!(sheet.contains(":where(html,.space-ink)[data-set]{"));
        for page in crate::pages::PAGES.iter().filter(|page| !page.bare) {
            let ground = of(page.path).unwrap_or_else(|| panic!("{} has no ground", page.path));
            assert!(sheet.contains(&["[data-set='", ground.set, "']"].concat()), "{} has no colour", ground.set);
            // Its colour is one of the theme's, so another theme gives another ground: never a hue written here.
            let rule =
                sheet.split(&["[data-set='", ground.set, "']{"].concat()).nth(1).and_then(|r| r.split('}').next());
            let rule = rule.unwrap_or_else(|| panic!("{} has no rule", ground.set));
            for part in rule.split(';') {
                let own = part.starts_with("--set-glow:var(--site-glow-")
                    || part.starts_with("--set-turn:")
                    || part.starts_with("--set-c:");
                assert!(own, "{}: {part}", ground.set);
                let turn = part.strip_prefix("--set-turn:").map_or(0, |n| n.parse::<i32>().unwrap());
                assert!(turn.abs() <= 30, "{} is turned out of its theme's colour", ground.set);
            }
            let drawing = ground.markup();
            // It goes out with every page.
            assert!(drawing.len() < 12_000, "{}: {} bytes", ground.set, drawing.len());
            // Three sheets, or it does not turn against itself.
            assert_eq!(drawing.matches("<svg ").count(), 3, "{}", ground.set);
        }
    }
    /// In a page the surface is glass, and words in it were a grey nobody could read on the dark mark they stand on.
    #[test]
    fn no_words_are_made_of_glass() {
        for page in crate::pages::PAGES {
            let sheet: String = page.sheet.unwrap_or_default().split_whitespace().collect();
            for rule in ["{color:var(--site-surface)", ";color:var(--site-surface)"] {
                assert!(!sheet.contains(rule), "{}: use --on-surface for words", page.path);
            }
        }
    }
}
