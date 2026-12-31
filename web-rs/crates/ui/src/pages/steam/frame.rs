//! The masthead, the sub-navs and the foot.

use leptos::prelude::*;

use super::super::games_member as member;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::viewer::use_user;

/// The row under the masthead.
pub enum Sub {
    None,
    /// The Store's: its sections and its search, holding what the address searches for.
    Store {
        q: String,
    },
    /// The Community's: inventory, trade offers, the market and the communities.
    Community,
}

pub struct Frame<'a> {
    /// The page's path without a language, `/games/market`. It decides which room and which link are current.
    pub path: &'a str,
    /// The page's `h1`, set as the masthead. None for a page that draws its own: the masthead then only names the way
    /// back to the library.
    pub title: Option<&'a str>,
    pub sub: Sub,
    /// Trade offers waiting for the reader ([`super::pending`]).
    pub pending: u32,
    /// The page's own class, on the outermost element beside `mq-page`.
    pub class: &'a str,
}

/// The room a path is in (`steamTabFor`), as the address its link goes to.
fn room(path: &str) -> &'static str {
    let is = |prefix: &str| path.starts_with(prefix);
    if ["/store", "/games/store", "/games/shop", "/games/membership", "/games/marketplace"].iter().any(|p| is(p)) {
        "/games/store"
    } else if path == "/arcade" || is("/arcade/") {
        "/arcade"
    } else if ["/games/profile", "/games/inventory", "/games/market", "/games/trades", "/games/hub"]
        .iter()
        .any(|p| is(p))
    {
        "/games/market"
    } else {
        "/games"
    }
}

/// The whole page: the masthead, its sub-nav, `body` and the foot.
pub fn frame(at: Frame<'_>, body: impl IntoView + 'static) -> AnyView {
    let t = use_t("games-hub");
    let home = t.s("steam-home-title", "Games and apps");
    let heading = match at.title {
        Some(title) => {
            let title = title.to_owned();
            view! { <h1 class="mq-title" style=crate::layout::poster(&title)>{title.clone()}</h1> }.into_any()
        }
        None => view! { <a class="mq-back" href=localized("/games")>{home}</a> }.into_any(),
    };
    let sub = match at.sub {
        Sub::None => None,
        Sub::Store { q } => Some(store_nav(at.path, q)),
        Sub::Community => Some(community_nav(at.path, at.pending)),
    };
    view! {
        <div data-slot="site-main-column" class=["mq-page w-full min-w-0 pb-dock ", at.class].concat()>
            // In the frame itself, so that every page of it has the palette with its first paint.
            <style>{include_str!("../../../sheets/steam_dark.css")}</style>
            // The page takes the margin's track: its search and account sit in the stem.
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <header class="mq-head">{heading} {rooms(at.path, at.pending)}</header>
            {sub}
            {body}
            {foot()}
        </div>
    }
    .into_any()
}

/// The rooms, and the signed-in reader's own name.
pub fn rooms(path: &str, pending: u32) -> AnyView {
    let t = use_t("games-hub");
    let here = room(path);
    let links = [
        ("/games/store", t.s("steam-nav-store", "Store")),
        ("/games", t.s("steam-nav-library", "Library")),
        ("/games/market", t.s("steam-nav-community", "Community")),
        ("/arcade", t.s("steam-nav-arcade", "Arcade")),
    ]
    .map(|(to, label)| {
        view! {
            <a aria-current=(to == here).then_some("page") href=localized(to)>
                {label}
                {(to == "/games/market" && pending > 0).then(|| member::pending_badge(pending))}
            </a>
        }
    })
    .collect_view();
    let user = use_user().map(|user| member::user_link(&user));
    view! {
        <nav class="mq-rooms" aria-label=t.s("steam-nav", "Main")>
            {links}
            {user}
        </nav>
    }
    .into_any()
}

fn store_nav(path: &str, q: String) -> AnyView {
    let t = use_t("games-hub");
    let links = [
        ("/games/store", t.s("steam-store-nav-catalog", "Games and apps")),
        ("/games/shop", t.s("steam-store-nav-shop", "Points shop")),
        ("/games/marketplace", t.s("steam-store-nav-market", "Marketplace")),
        ("/games/membership", t.s("steam-store-nav-membership", "Membership")),
    ]
    .map(|(to, label)| {
        view! { <a aria-current=(to == path).then_some("page") href=localized(to)>{label}</a> }
    })
    .collect_view();
    let search = t.s("steam-search-store", "Search the store");
    view! {
        <div class="mq-sub">
            <nav aria-label=t.s("steam-nav-store", "Store")>{links}</nav>
            // A plain form: the store reads `?q=` from its address.
            <form class="mq-find" role="search" method="get" action=localized("/games/store")>
                <label>
                    <span class="mq-sr">{search}</span>
                    <input type="search" name="q" class="field-bare" value=q placeholder=search />
                </label>
                <button type="submit" aria-label=t.s("steam-search-go", "Search")>
                    {icon(Icon::Search, "")}
                </button>
            </form>
        </div>
    }
    .into_any()
}

fn community_nav(path: &str, pending: u32) -> AnyView {
    let t = use_t("games-hub");
    let links = [
        ("/games/inventory", t.s("steam-inventory", "Inventory")),
        ("/games/trades", t.s("steam-trades", "Trade Offers")),
        ("/games/market", t.s("steam-market", "Community Market")),
        ("/communities", t.s("steam-nav-communities", "Communities")),
    ]
    .map(|(to, label)| {
        view! {
            <a aria-current=(to == path).then_some("page") href=localized(to)>
                {label}
                {(to == "/games/trades" && pending > 0).then(|| member::pending_badge(pending))}
            </a>
        }
    })
    .collect_view();
    view! {
        <div class="mq-sub">
            <nav aria-label=t.s("steam-community-nav", "Community")>{links}</nav>
        </div>
    }
    .into_any()
}

/// The bar at the foot.
pub fn foot() -> AnyView {
    let t = use_t("games-hub");
    view! {
        <footer class="mq-foot">
            <a href=localized("/create/builds")>
                {icon(Icon::Plus, "")} {t.s("steam-add-game", "Add a Game")}
            </a>
            <a href=localized("/settings/privacy")>
                {icon(Icon::Settings, "")} {t.s("steam-playtime-settings", "Playtime settings")}
            </a>
            <a href=localized("/messages")>
                {icon(Icon::MessageSquare, "")} {t.s("steam-friends-chat", "Friends & Chat")}
            </a>
        </footer>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::room;

    #[test]
    fn a_path_is_in_its_room() {
        assert_eq!(room("/games/shop"), "/games/store");
        assert_eq!(room("/games/hub/x/t/1"), "/games/market");
        assert_eq!(room("/games/snake/updates"), "/games");
        assert_eq!(room("/arcade"), "/arcade");
    }
}
