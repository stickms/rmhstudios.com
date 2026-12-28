//! The site's places (`lib/sidebar-nav.ts`, `components/shell/sections.ts`, `components/shell/foot-links.ts`).

use crate::i18n::T;
use crate::icons::Icon;
use crate::link::is_within;
use crate::viewer::SidebarPref;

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

/// In the sidebar only once a member pins it (Settings → Layout), and never on the globe.
pub static TOOLBOX: Place = place("/tools", "nav-toolbox", "Toolbox", Icon::Wrench);

pub fn place_by_id(id: &str) -> Option<&'static Place> {
    PLACES.iter().chain([&TOOLBOX]).find(|p| p.id == id)
}

/// Whether a saved sidebar may name this place. Admin is never arranged.
pub fn is_arrangeable(id: &str) -> bool {
    place_by_id(id).is_some_and(|p| p.access != Access::Admins)
}

/// Whether it may be hidden: Feed is always there, and a pinned place is unpinned instead.
pub fn is_hideable(id: &str) -> bool {
    id != "/" && id != TOOLBOX.id && is_arrangeable(id)
}

/// A group of the desktop sidebar.
pub struct Group {
    /// The member's name for it, or empty.
    pub name: String,
    pub places: Vec<&'static Place>,
}

/// The sidebar's groups as this member arranged them (`sidebarSegments`): their own groups, or the four words and then
/// the places in three, in their order. A place in no group joins the last, so nothing new vanishes.
pub fn sidebar_segments(pref: &SidebarPref) -> Vec<Group> {
    let pinned = pref.pinned.iter().any(|id| id == TOOLBOX.id);
    let mut left: Vec<&'static Place> =
        PLACES.iter().filter(|p| p.access != Access::Admins).chain(pinned.then_some(&TOOLBOX)).collect();
    let mut groups: Vec<Group> = if pref.segments.is_empty() {
        let [words, clusters @ ..] = SIDEBAR_GROUPS;
        let mut groups = vec![Group { name: String::new(), places: take(&mut left, words) }];
        // The places in the order they are listed: the globe's, with the Toolbox after Developer.
        let mut places: Vec<&'static Place> = left.clone();
        if pinned {
            places.pop();
            let after = places.iter().position(|p| p.id == "/developer").map_or(places.len(), |i| i + 1);
            places.insert(after, &TOOLBOX);
        }
        let at = |id: &str| pref.order.iter().position(|o| o == id);
        places.sort_by_key(|p| at(p.id).unwrap_or(usize::MAX));
        // Games leads the places unless they have placed it themselves.
        if let Some(games) = places.iter().position(|p| p.id == "/games")
            && at("/games").is_none()
        {
            places[..=games].rotate_right(1);
        }
        let mut sorted: [Vec<&'static Place>; 3] = Default::default();
        for place in places {
            let cluster = clusters.iter().position(|ids| ids.contains(&place.id)).unwrap_or(2);
            sorted[cluster].push(place);
            left.retain(|p| p.id != place.id);
        }
        groups.extend(sorted.map(|places| Group { name: String::new(), places }));
        groups
    } else {
        pref.segments
            .iter()
            .map(|segment| Group { name: segment.name.clone(), places: take(&mut left, &segment.items) })
            .collect()
    };
    if let Some(last) = groups.last_mut() {
        last.places.append(&mut left);
    }
    for group in &mut groups {
        group.places.retain(|p| !pref.hidden.iter().any(|id| id == p.id));
    }
    groups
}

/// The places named by `ids` that are still unplaced, in that order.
fn take(left: &mut Vec<&'static Place>, ids: &[impl AsRef<str>]) -> Vec<&'static Place> {
    ids.iter().filter_map(|id| left.iter().position(|p| p.id == id.as_ref()).map(|i| left.remove(i))).collect()
}

/// The groups as one reader sees them: without the places that need an account or that they excluded themselves from,
/// and with Admin closing the last group for an admin.
pub fn stem_groups(pref: &SidebarPref, member: bool, admin: bool, risk_hidden: bool) -> Vec<Group> {
    let mut groups = sidebar_segments(pref);
    for group in &mut groups {
        group.places.retain(|p| {
            // A section word is always shown: signed out, Inbox leads to sign-in.
            (p.access != Access::Members || member || p.section().is_some())
                && !(risk_hidden && is_risk_surface(p.href))
        });
    }
    groups.retain(|g| !g.places.is_empty());
    if admin {
        let admins = PLACES.iter().filter(|p| p.access == Access::Admins);
        match groups.last_mut() {
            Some(last) => last.places.extend(admins),
            None => groups.push(Group { name: String::new(), places: admins.collect() }),
        }
    }
    groups
}

/// A page that stakes coins (`lib/economy/risk-surfaces.ts`).
pub fn is_risk_surface(href: &str) -> bool {
    is_within(href, "/predictions") || is_within(href, "/wager")
}

impl Place {
    pub fn is_current(&self, path: &str) -> bool {
        is_within(path, self.href) || self.also.is_some_and(|href| is_within(path, href))
    }

    /// What the globe calls it. The home page is "Feed" there, as in the sidebar.
    pub fn globe_word(&self, t: T) -> &'static str {
        if self.href == "/" { Section::Feed.word(t) } else { self.word(t) }
    }

    pub fn word(&self, t: T) -> &'static str {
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
    use serde_json::json;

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

    fn pref(raw: serde_json::Value) -> SidebarPref {
        SidebarPref::of(&raw)
    }

    fn ids(groups: &[Group]) -> Vec<Vec<&'static str>> {
        groups.iter().map(|g| g.places.iter().map(|p| p.id).collect()).collect()
    }

    fn places(raw: serde_json::Value) -> Vec<&'static str> {
        ids(&sidebar_segments(&pref(raw)))[1..].concat()
    }

    #[test]
    fn by_default_the_words_then_the_places_in_three() {
        assert_eq!(ids(&sidebar_segments(&SidebarPref::default())), SIDEBAR_GROUPS.map(<[_]>::to_vec));
    }

    #[test]
    fn a_saved_order_is_applied_within_each_cluster_and_games_leads_until_placed() {
        let saved = json!({ "order": ["/store", "/library", "/communities"], "hidden": ["/communities"] });
        assert_eq!(
            places(saved),
            ["/games", "/library", "/news", "/store", "/predictions", "/developer", "/services", "/ventures"]
        );
        assert_eq!(places(json!({ "order": ["/news", "/games"] }))[..2], ["/news", "/games"]);
        assert_eq!(places(json!({ "order": ["/ventures", "/developer"] }))[6..8], ["/ventures", "/developer"]);
    }

    #[test]
    fn a_pinned_place_follows_developer_unless_they_ordered_it() {
        let listed = places(json!({ "pinned": ["/tools"] }));
        assert_eq!(listed[listed.len() - 4..], ["/developer", "/tools", "/services", "/ventures"]);
        assert!(!places(json!({ "order": ["/tools"] })).contains(&"/tools"));
        let ordered = places(json!({ "pinned": ["/tools"], "order": ["/tools", "/developer"] }));
        assert_eq!(ordered[ordered.len() - 4..][..2], ["/tools", "/developer"]);
    }

    #[test]
    fn their_own_groups_and_any_place_left_out_joins_the_last() {
        let groups = sidebar_segments(&pref(json!({
            "hidden": ["/news"],
            "pinned": ["/tools"],
            "segments": [
                { "name": "", "items": ["/search", "/tools", "/"] },
                { "name": "Play", "items": ["/games", "/news"] },
            ],
        })));
        assert_eq!(ids(&groups)[0], ["/search", "/tools", "/"]);
        assert_eq!(groups[1].name, "Play");
        let last = &ids(&groups)[1];
        assert_eq!(last[..3], ["/games", "/messages", "/create"]);
        assert!(last.contains(&"/ventures") && !last.contains(&"/news") && !last.contains(&"/admin"));
    }

    #[test]
    fn each_reader_sees_what_is_theirs() {
        let none = SidebarPref::default();
        let all = |member, admin, risk| ids(&stem_groups(&none, member, admin, risk)).concat();
        assert!(all(false, false, false).contains(&"/messages"));
        assert!(!all(true, false, false).contains(&"/admin"));
        assert_eq!(all(true, true, false).last(), Some(&"/admin"));
        assert!(!all(true, false, true).contains(&"/predictions"));
        // An emptied group draws nothing.
        let trade = pref(json!({ "hidden": ["/store"] }));
        assert_eq!(stem_groups(&trade, true, false, true).len(), 3);
    }
}
