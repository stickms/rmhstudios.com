//! The library's list beside a title's pages (`LibraryFrame.tsx`, `LibraryList.tsx`): Home, a search, the kind and
//! access filters, then Favorites, the member's collections, games and apps. It carries the games page's own marks, so
//! `browser/games.rs` searches, filters, folds and keeps favorites here as it does there.

use leptos::prelude::*;

use super::super::games::{self, FAVORITES, Query, Title};
use super::super::games_member::{self as member, Member};
use super::{Frame, Sub, frame};
use crate::address::Address;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;

/// The frame of a page under one title: the list, the playtime notice and `body`. The page's `h1` is in `body`.
pub fn shelved(address: &Address, mine: Option<&Member>, id: &str, class: &str, body: AnyView) -> AnyView {
    let t = use_t("games-hub");
    let path = address.path.to_string();
    let inner = view! {
        <div class="tt-lib">
            {list(address, mine, id)}
            <div class="tt-main">
                {mine.and_then(member::notice)}
                <a class="tt-back" href=localized("/games")>
                    {icon(Icon::ArrowLeft, "tt-flip")} {t.s("steam-back-library", "Library")}
                </a>
                {body}
            </div>
        </div>
    };
    let pending = mine.map_or(0, |mine| mine.pending_trades);
    frame(Frame { path: &path, title: None, sub: Sub::None, pending, class }, inner)
}

fn list(address: &Address, mine: Option<&Member>, active: &str) -> AnyView {
    let t = use_t("games-hub");
    let a = use_t("game-access");
    let query = Query::of(address);
    let titles = games::titles();
    let collections = mine.map_or(&[][..], |mine| &mine.collections);
    let favorites: Vec<&str> =
        collections.iter().filter(|c| c.name == FAVORITES).flat_map(|c| c.ids.iter().map(String::as_str)).collect();
    let row = |title: &'static Title| row(&query, title, favorites.contains(&title.id.as_str()), title.id == active);
    let section = |key: String, label: String, members: Vec<&'static Title>| {
        let count = members.iter().filter(|title| query.keeps(title)).count();
        let id = ["tt-sec-", &key].concat();
        let rows = members.into_iter().map(row).collect_view();
        view! {
            <section data-section=key hidden={count == 0}>
                <h2>
                    <button type="button" class="mq-fold" aria-expanded="true" aria-controls=id.clone()>
                        {icon(Icon::Minus, "")}
                        {label}
                        " "
                        <span>"("{count}")"</span>
                    </button>
                </h2>
                <ul id=id>{rows}</ul>
            </section>
        }
        .into_any()
    };
    let chosen = |keep: &dyn Fn(&Title) -> bool| titles.iter().filter(|title| keep(title)).collect::<Vec<_>>();
    let mut kept = chosen(&|title| favorites.contains(&title.id.as_str()));
    kept.sort_by_key(|title| title.at);
    let custom = collections
        .iter()
        .filter(|c| c.name != FAVORITES)
        .map(|c| {
            let members = chosen(&|title| c.ids.contains(&title.id));
            (!members.is_empty()).then(|| section(["c:", &c.name].concat(), c.name.clone(), members))
        })
        .collect_view();
    let search = t.s("steam-search", "Search games and apps");
    let clear = a.s("filter-clear", "Clear");
    let count = a.with("filter-count", "Matching titles: {{n}}", &[("n", &"%s")]);
    let matches = titles.iter().filter(|title| query.keeps(title)).count();
    let kinds = [
        ("", t.s("steam-filter-all", "All")),
        ("game", t.s("steam-filter-games", "Games")),
        ("app", t.s("steam-filter-apps", "Apps")),
    ];
    let play = [
        a.s("filter-play-keyboard", "Keyboard only"),
        a.s("filter-play-touch", "Touch"),
        a.s("filter-play-gamepad", "Gamepad"),
    ];
    let access = [
        a.s("filter-access-no-flashing", "No flashing"),
        a.s("filter-access-no-timed-input", "No timed input"),
        a.s("filter-access-assists", "Assists"),
        a.s("filter-access-remappable", "Remappable controls"),
        a.s("filter-access-colorblind", "Colour-blind safe"),
        a.s("filter-access-subtitles", "Subtitles"),
    ];
    let nothing = t.s("steam-empty", "Nothing matches that search.");
    let nothing_filtered = a.s("filter-empty", "No game claims all of those. Turn one off to see more.");
    view! {
        <nav
            class="tt-side mq-hall"
            aria-label=t.s("steam-list-label", "Games and apps")
            data-member=mine.map(|_| "")
            data-add=t.with("steam-favorite", "Add {{title}} to favorites", &[("title", &"%s")])
            data-remove=t.with("steam-unfavorite", "Remove {{title}} from favorites", &[("title", &"%s")])
        >
            <a class="tt-home" href=localized("/games")>
                {icon(Icon::Home, "")} {t.s("steam-library-home", "Home")}
            </a>
            <label class="mq-search">
                {icon(Icon::Search, "")}
                <span class="mq-sr">{search}</span>
                <input type="search" class="field-bare" placeholder=search value="" />
            </label>
            <div class="mq-stubs" role="group" aria-label=t.s("steam-filter-label", "Show")>
                {kinds
                    .map(|(kind, label)| {
                        view! {
                            <button type="button" data-kind=kind aria-pressed=(query.kind == kind).to_string()>
                                {label}
                            </button>
                        }
                    })}
            </div>
            <div class="tt-filters">
                {games::filter_menu(
                    "play",
                    a.s("filter-play-label", "Can be played with"),
                    &games::PLAY,
                    &play,
                    &query.play,
                    clear,
                )
                    .into_any()}
                {games::filter_menu(
                    "access",
                    a.s("filter-access-label", "Accessibility"),
                    &games::ACCESS,
                    &access,
                    &query.access,
                    clear,
                )
                    .into_any()}
            </div>
            <p class="mq-count" role="status" aria-live="polite" data-template=count.clone()>
                {query.filtering().then(|| count.replace("%s", &matches.to_string()))}
            </p>
            <div class="tt-rows">
                {section("favorites".to_owned(), t.s("steam-section-favorites", "Favorites").to_owned(), kept)}
                {custom}
                {section("games".to_owned(), t.s("steam-section-games", "Games").to_owned(), chosen(&|t| t.game))}
                {section("apps".to_owned(), t.s("steam-section-apps", "Apps").to_owned(), chosen(&|t| !t.game))}
                <p class="mq-empty" hidden={matches > 0} data-search=nothing data-access=nothing_filtered>
                    {if query.filtering() { nothing_filtered } else { nothing }}
                </p>
            </div>
        </nav>
    }
    .into_any()
}

fn row(query: &Query, title: &'static Title, favorite: bool, here: bool) -> AnyView {
    let t = use_t("games-hub");
    let label = match favorite {
        true => t.with("steam-unfavorite", "Remove {{title}} from favorites", &[("title", &title.title)]),
        false => t.with("steam-favorite", "Add {{title}} to favorites", &[("title", &title.title)]),
    };
    view! {
        <li
            data-id=title.id.clone()
            data-at=title.at.to_string()
            data-words=title.words.clone()
            data-play=title.play.join(" ")
            data-access=title.access.join(" ")
            data-game=title.game.then_some("")
            hidden=!query.keeps(title)
        >
            <a href=localized(&["/games/", &title.id].concat()) aria-current=here.then_some("page")>
                <span class="tt-ic" aria-hidden="true" inner_html=games::art(title)></span>
                <span class="mq-name">{title.title.clone()}</span>
            </a>
            <button type="button" class="mq-fav" aria-pressed=favorite.to_string() aria-label=label.into_owned()>
                {icon(Icon::Star, "")}
            </button>
        </li>
    }
    .into_any()
}
