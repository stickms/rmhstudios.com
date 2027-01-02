//! Addresses that only send a reader on: React's `LEGACY_REDIRECTS` (`lib/route/legacy-redirects.ts`), the table of
//! `/deeplink/:page` (`lib/deeplink/site.ts`) and the routes under `app/routes/` that are nothing but a redirect.
//! `scripts/web-rs/__tests__/web-rs.test.ts` holds the two tables to React's.

use site_ui::address::{Address, href};

/// Old address, new address. For good (301), and nothing of the old one's query goes along.
const MOVED: &[(&str, &str)] = &[
    ("/bookmarks", "/saves?tab=saved"),
    ("/lists", "/feeds?tab=lists"),
    ("/wishlist", "/saves?tab=wishlist"),
    ("/shop", "/store?tab=shop"),
    ("/market", "/store?tab=market"),
    ("/pricing", "/store?tab=membership"),
    ("/events", "/communities?tab=events"),
    ("/schedule", "/calendar"),
    ("/game-night", "/calendar#game-night"),
    ("/spaces", "/communities?tab=spaces"),
    ("/notifications", "/messages?tab=notifications"),
    ("/leaderboard", "/compete?tab=leaderboard"),
    ("/playlists", "/library?view=playlists"),
    ("/blog", "/library"),
    ("/homes/saved", "/homes/manage?tab=saved"),
    ("/homes/watches", "/homes/manage?tab=alerts"),
    ("/admin/library-quota", "/admin/library?tab=appeals"),
    ("/admin/library-storage", "/admin/library?tab=storage"),
    ("/achievements", "/progress?tab=achievements"),
    ("/recap", "/progress?tab=week"),
    ("/wrapped", "/progress?tab=year"),
    ("/today", "/progress?tab=today"),
    ("/ranked", "/compete?tab=ranked"),
    ("/tournaments", "/compete?tab=tournaments"),
    ("/speedruns", "/compete?tab=speedruns"),
    ("/wager", "/compete?tab=wagers"),
    ("/daily-mutator", "/daily?tab=mutator"),
    ("/connections", "/daily?tab=connections"),
    ("/games/daily", "/store?tab=daily"),
    ("/settings/account-status", "/settings/security#account-status"),
    ("/settings/calendar", "/settings/notifications#calendar"),
    ("/settings/circle", "/settings/privacy#close-friends"),
    ("/studio/themes", "/settings/themes"),
    ("/toolbox", "/tools"),
    ("/tools/image", "/tools/compress"),
    ("/apps", "/games?kind=app"),
    ("/builds", "/games"),
    ("/user-builds", "/games"),
    ("/v", "/create"),
    ("/personas", "/create/personas"),
    ("/creator-studio", "/create/earnings"),
    ("/alexdebtcounter", "/kaikaidebtcounter"),
    ("/sohumbum2", "/sohumtracker"),
    ("/lights-out", "/daily/lights-out"),
    ("/covid", "/rmh-research/reports/feature-leak"),
    ("/optimization", "/rmh-research/reports/optimization"),
    ("/pf2ecal", "/rmhcharacters"),
    ("/changelog", "/site-history#changes"),
    ("/breaches", "/security#breaches"),
    ("/user-builds/manage", "/create/builds/manage"),
    ("/games/community", "/communities"),
    ("/games/communities", "/communities"),
    ("/services/cars", "/rmh-cars/models"),
    ("/rideshare", "/rmh-cars/rideshare"),
    ("/rideshare/ride", "/rmh-cars/ride"),
    ("/rideshare/drive", "/rmh-cars/drive"),
];

const DEEPLINK: &[(&str, &str)] = &[
    ("foundation-models", "/deeplink/co-scientist"),
    ("ai-for-science", "/deeplink/co-scientist"),
    ("agents-rl", "/deeplink/capabilities/closed-loop-simulation"),
    ("mathematics", "/deeplink/methods"),
    ("safety-alignment", "/deeplink/ethics"),
    ("frontier-safety", "/deeplink/ethics"),
    ("alignment", "/deeplink/ethics"),
    ("life-sciences", "/deeplink"),
    ("energy-climate", "/deeplink"),
    ("clinic", "/deeplink"),
];

/// Explore's views (`EXPLORE_TAB_IDS`), without the one a bare address shows.
const VIEWS: [&str; 9] = ["games", "apps", "people", "communities", "tags", "library", "writing", "posts", "sections"];

/// The status and address `path` sends a reader on to, if it is one of these.
pub(super) fn moved(path: &str, query: Option<&str>) -> Option<(u16, String)> {
    let path = if path.len() > 1 { path.trim_end_matches('/') } else { path };
    if let Some((_, to)) = MOVED.iter().find(|(from, _)| *from == path) {
        return Some((301, (*to).to_owned()));
    }
    let asked = Address::matched("/", "/", query)?;
    let kept = |name: &str| asked.query(name);
    let one = |prefix: &str| path.strip_prefix(prefix).filter(|rest| !rest.is_empty() && !rest.contains('/'));
    let for_good = |to: &str| Some((301, to.to_owned()));
    match path {
        "/search" => {
            let tab = kept("tab").and_then(|tab| match tab {
                "places" => Some("games"),
                "builds" => Some("apps"),
                "blog" => Some("writing"),
                tab => VIEWS.into_iter().find(|view| *view == tab),
            });
            Some((307, href("/explore", &[("q", kept("q")), ("tab", tab)])))
        }
        "/reading" => {
            let tab = kept("tab").filter(|tab| ["highlights", "notebook", "shelves", "challenge"].contains(tab));
            Some((307, href("/library", &[("view", Some("reading")), ("tab", Some(tab.unwrap_or("highlights")))])))
        }
        // Invites that Industrial Messiah 0.5.5 and 0.5.6 hand out, and where typing a code was.
        "/im/join" => for_good("/join"),
        "/services/rebar-rutabaga" => for_good("/rebar-rutabaga"),
        "/rmh-pmc/operators" => for_good("/rmh-pmc/careers"),
        "/rmh-pmc/intelligence" => for_good("/rmh-pmc/capabilities/intelligence"),
        "/rmh-pmc/newsroom" => for_good("/rmh-pmc/operations"),
        "/rmh-capital/governance" => for_good("/rmh-capital/team"),
        "/rmh-capital/strategy" => for_good("/rmh-capital/platform"),
        "/rmh-research/credits" => for_good("/rmh-research/sources#credits"),
        "/rmh-research/archive" => {
            let q = kept("q").map(|q| q.chars().take(300).collect::<String>());
            Some((301, href("/rmh-research/search", &[("q", q.as_deref())])))
        }
        _ => {
            if let Some(id) = one("/profile/") {
                Some((307, ["/u/", id].concat()))
            } else if let Some(date) = one("/sohumbum2/") {
                Some((307, ["/sohumtracker/", date].concat()))
            } else if let Some(slug) = one("/games/groups/") {
                Some((301, ["/c/", slug].concat()))
            } else if let Some(code) = one("/im/join/") {
                Some((301, ["/join/", code].concat()))
            } else {
                let page = one("/deeplink/")?;
                DEEPLINK.iter().find(|(from, _)| *from == page).map(|(_, to)| (301, (*to).to_owned()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::moved;

    fn at(path: &str, query: &str) -> Option<(u16, String)> {
        moved(path, Some(query).filter(|q| !q.is_empty()))
    }

    #[test]
    fn old_addresses_lead_to_the_new_ones() {
        assert_eq!(at("/blog", "x=1"), Some((301, "/library".into())));
        assert_eq!(at("/blog/", ""), Some((301, "/library".into())));
        assert_eq!(at("/search", ""), Some((307, "/explore".into())));
        assert_eq!(at("/search", "q=a+b&tab=blog"), Some((307, "/explore?q=a+b&tab=writing".into())));
        assert_eq!(at("/reading", "tab=shelves"), Some((307, "/library?view=reading&tab=shelves".into())));
        assert_eq!(at("/profile/abc", ""), Some((307, "/u/abc".into())));
        assert_eq!(at("/deeplink/clinic", ""), Some((301, "/deeplink".into())));
        assert_eq!(at("/im/join", "x=1"), Some((301, "/join".into())));
        assert_eq!(at("/im/join/AB12-CD34", ""), Some((301, "/join/AB12-CD34".into())));
    }

    #[test]
    fn nothing_else_is_sent_anywhere() {
        for path in ["/", "/library", "/profile", "/profile/a/b", "/deeplink/ethics", "//evil.example"] {
            assert_eq!(at(path, ""), None, "{path}");
        }
    }
}
