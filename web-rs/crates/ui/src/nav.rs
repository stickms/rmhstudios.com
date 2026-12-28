//! The site's places (`lib/sidebar-nav.ts`, `components/shell/sections.ts`, `components/shell/foot-links.ts`).

use crate::i18n::T;
use crate::icons::Icon;
use crate::link::is_within;

pub struct Place {
    /// Stable: a member's saved sidebar names places by it.
    pub id: &'static str,
    pub href: &'static str,
    pub key: &'static str,
    pub label: &'static str,
    pub icon: Icon,
    /// Another address that is this place too.
    pub also: Option<&'static str>,
    pub access: Access,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Everyone,
    Members,
    Admins,
}

const fn place(id: &'static str, key: &'static str, label: &'static str, icon: Icon) -> Place {
    Place { id, href: id, key, label, icon, also: None, access: Access::Everyone }
}

/// Every place, in the order the globe carries them. The words are translated by {@link word}.
pub static PLACES: [Place; 14] = [
    place("/", "nav-home", "Home", Icon::Home),
    // The id stays `/search`: saved sidebars name it so.
    Place { href: "/explore", ..place("/search", "nav-explore", "Explore", Icon::Compass) },
    Place { access: Access::Members, ..place("/messages", "nav-inbox", "Inbox", Icon::Inbox) },
    place("/create", "nav-create", "Create", Icon::Wand2),
    Place { also: Some("/apps"), ..place("/games", "nav-games", "Games & Apps", Icon::Gamepad2) },
    place("/news", "nav-news", "News", Icon::Newspaper),
    place("/library", "nav-library", "Library", Icon::Library),
    place("/communities", "nav-communities", "Communities", Icon::Users),
    place("/store", "nav-store", "Store", Icon::ShoppingBag),
    place("/predictions", "nav-predictions", "Predictions", Icon::TrendingUp),
    place("/developer", "nav-developer", "Developer", Icon::Terminal),
    place("/services", "nav-services", "Services", Icon::LayoutGrid),
    place("/ventures", "nav-ventures-short", "Ventures", Icon::Rocket),
    Place { access: Access::Admins, ..place("/admin", "nav-admin", "Admin", Icon::ShieldCheck) },
];

/// The sidebar's groups while nobody has arranged their own: the four section words, then the places.
pub static SIDEBAR_GROUPS: [&[&str]; 4] = [
    &["/", "/messages", "/search", "/create"],
    &["/games", "/news", "/library", "/communities"],
    &["/store", "/predictions"],
    &["/developer", "/services", "/ventures"],
];

pub fn place_by_id(id: &str) -> Option<&'static Place> {
    PLACES.iter().find(|p| p.id == id)
}

impl Place {
    pub fn is_current(&self, path: &str) -> bool {
        is_within(path, self.href) || self.also.is_some_and(|href| is_within(path, href))
    }

    /// What the globe calls it. The home page is "Feed" there, as in the sidebar.
    pub fn globe_word(&self, t: T) -> &'static str {
        if self.href == "/" { Section::Feed.word(t) } else { self.word(t) }
    }

    fn word(&self, t: T) -> &'static str {
        t.s(self.key, self.label)
    }

    /// What the sidebar calls it: the four at the top say their section's word.
    pub fn sidebar_word(&self, t: T) -> &'static str {
        match self.id {
            "/" => Section::Feed.word(t),
            "/messages" => Section::Inbox.word(t),
            "/search" => Section::Explore.word(t),
            "/create" => Section::Create.word(t),
            _ => self.word(t),
        }
    }

    /// The section whose word this is in the sidebar, lit on every page of it.
    pub fn section(&self) -> Option<Section> {
        match self.id {
            "/" => Some(Section::Feed),
            "/messages" => Some(Section::Inbox),
            "/search" => Some(Section::Explore),
            "/create" => Some(Section::Create),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Feed,
    Inbox,
    Explore,
    Create,
    Games,
    You,
}

/// In the order a swipe on the docked globe steps through them.
pub const SECTIONS: [Section; 6] =
    [Section::Feed, Section::Inbox, Section::Explore, Section::Create, Section::Games, Section::You];

impl Section {
    fn paths(self) -> &'static [&'static str] {
        match self {
            Section::Feed => &["/"],
            Section::Inbox => &["/messages", "/notifications"],
            Section::Explore => &["/explore", "/search", "/tag", "/sections"],
            Section::Create => &["/create"],
            Section::Games => &["/games", "/apps"],
            Section::You => &["/u", "/settings", "/profile", "/login"],
        }
    }

    pub fn of(path: &str) -> Option<Section> {
        SECTIONS.into_iter().find(|s| s.paths().iter().any(|p| is_within(path, p)))
    }

    pub fn word(self, t: T) -> &'static str {
        match self {
            Section::Feed => t.s("shell-section-feed", "Feed"),
            Section::Inbox => t.s("shell-section-inbox", "Inbox"),
            Section::Explore => t.s("shell-section-explore", "Explore"),
            Section::Create => t.s("shell-section-create", "Create"),
            Section::Games => t.s("shell-section-games", "Games"),
            Section::You => t.s("shell-section-you", "You"),
        }
    }
}

/// The reference pages at the foot of the margin, with their words.
pub fn foot_links(t: T) -> [(&'static str, &'static str); 10] {
    [
        ("/tools", t.s("shell-foot-toolbox", "Toolbox")),
        ("/roadmap", t.s("shell-foot-roadmap", "Roadmap")),
        ("/help", t.s("shell-foot-help", "Help and feedback")),
        ("/site-history", t.s("shell-foot-site-history", "Site history")),
        ("/security", t.s("shell-foot-security", "Security")),
        ("/terms", t.s("shell-foot-terms", "Terms")),
        ("/privacy", t.s("shell-foot-privacy", "Privacy")),
        ("/cookies", t.s("shell-foot-cookies", "Cookies")),
        ("/copyright", t.s("shell-foot-copyright", "Copyright")),
        ("/credits", t.s("shell-foot-credits", "Credits")),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sidebar_place_exists() {
        for id in SIDEBAR_GROUPS.iter().copied().flatten() {
            assert!(place_by_id(id).is_some(), "{id}");
        }
    }

    #[test]
    fn a_page_belongs_to_its_section() {
        assert_eq!(Section::of("/notifications"), Some(Section::Inbox));
        assert_eq!(Section::of("/games/altair"), Some(Section::Games));
        assert_eq!(Section::of("/privacy"), None);
        assert!(place_by_id("/games").unwrap().is_current("/apps/rmhtype"));
    }
}
