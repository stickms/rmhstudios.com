//! The games library (`app/routes/games/_library.tsx` and its index).
//!
//! It is its own frame (`components/steam/SteamShell.tsx`), not the site's. Every title is drawn, those a filter leaves
//! out as `hidden`, so that `browser/games.rs` filters what is there.

use std::sync::OnceLock;

use leptos::either::Either;
use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use super::games_member::{self as member, Library, Member};
use super::{Answers, Drawn, Head};
use crate::address::Address;
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::link::{current_path, localized};
use crate::viewer::{User, use_user};

const SITE: &str = "https://rmhstudios.com";
const FAVORITES: &str = "favorites";
/// How many titles the Recent Games shelf holds.
const SHELF: usize = 8;
pub const PLAY: [&str; 3] = ["keyboard", "touch", "gamepad"];
pub const ACCESS: [&str; 6] = ["no-flashing", "no-timed-input", "assists", "remappable", "colorblind", "subtitles"];

/// The library's titles, as the Vite build hands them over (`games()` in `scripts/web-rs/bridge.ts`): A to Z.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalogue {
    items: Vec<Title>,
    json_ld: Vec<Value>,
}

#[derive(Deserialize)]
struct Title {
    id: String,
    title: String,
    game: bool,
    /// Its page has an address per language.
    localized: bool,
    /// Its place in the catalog, the order Favorites lists it in.
    at: usize,
    words: String,
    play: Vec<String>,
    access: Vec<String>,
    /// Its art, as React draws it in the list and on the shelf.
    icon: String,
    capsule: String,
}

static CATALOGUE: OnceLock<Catalogue> = OnceLock::new();

/// Given once, when the server starts.
pub fn provide(catalogue: Catalogue) {
    let _ = CATALOGUE.set(catalogue);
}

fn catalogue() -> &'static Catalogue {
    CATALOGUE.get_or_init(Catalogue::default)
}

/// Whether `path` is the page of a title that has an address per language (`localizedPageOf`).
pub fn is_localized(path: &str) -> bool {
    let id = path.strip_prefix("/games/");
    id.is_some_and(|id| catalogue().items.iter().any(|title| title.localized && title.id == id))
}

/// The structured data with its links in the address's language, as React writes it.
fn in_language(value: &Value) -> Value {
    match value {
        Value::String(text) => match text.strip_prefix(SITE).filter(|path| path.starts_with('/')) {
            Some(path) => Value::String([SITE, &localized(path)].concat()),
            None => value.clone(),
        },
        Value::Array(list) => Value::Array(list.iter().map(in_language).collect()),
        Value::Object(map) => Value::Object(map.iter().map(|(k, v)| (k.clone(), in_language(v))).collect()),
        _ => value.clone(),
    }
}

/// What the address filters by (`validateSearch`): unknown values are dropped.
struct Query {
    /// `game`, `app`, or empty for both.
    kind: &'static str,
    play: Vec<&'static str>,
    access: Vec<&'static str>,
}

impl Query {
    fn of(address: &Address) -> Self {
        let chosen = |name, all: &[&'static str]| {
            let wanted: Vec<_> = address.query(name).unwrap_or_default().split(',').collect();
            all.iter().copied().filter(|option| wanted.contains(option)).collect()
        };
        let kind = ["game", "app"].into_iter().find(|kind| address.query("kind") == Some(kind));
        Query { kind: kind.unwrap_or(""), play: chosen("play", &PLAY), access: chosen("access", &ACCESS) }
    }

    fn filtering(&self) -> bool {
        !self.play.is_empty() || !self.access.is_empty()
    }

    fn keeps(&self, title: &Title) -> bool {
        let has = |wanted: &[&str], met: &[String]| wanted.iter().all(|option| met.iter().any(|m| m == option));
        (self.kind.is_empty() || (self.kind == "game") == title.game)
            && has(&self.play, &title.play)
            && has(&self.access, &title.access)
    }
}

/// The signed-in reader and what is theirs here.
type Signed = (User, Member);

pub fn games(address: &Address, answers: &Answers) -> Option<Drawn> {
    // `?sub=` is an old link that React sends on.
    if address.query("sub").is_some() {
        return None;
    }
    let signed: Option<Signed> = match use_user() {
        Some(user) => Some((user, answers.found::<Library>(0)?.member?)),
        None => None,
    };
    let view = view(&Query::of(address), signed.as_ref()).into_any();
    let (page, ..) = super::find("/games", None)?;
    let head = Head {
        title: page.title.to_owned(),
        description: page.description.to_owned(),
        path: "/games".to_owned(),
        json_ld: vec![Value::Array(catalogue().json_ld.iter().map(in_language).collect())],
        ..Head::default()
    };
    Some(Drawn { view, head: Some(head), status: 200 })
}

fn view(query: &Query, signed: Option<&Signed>) -> impl IntoView + use<> {
    let t = use_t("games-hub");
    let titles = &catalogue().items;
    view! {
        <div class="steam">
            {top_bar(t, signed).into_any()}
            <div class="stm-body">
                <div class="stm-lib">
                    {list(t, query, titles, signed).into_any()} <main class="stm-main">
                        {signed.and_then(|(_, mine)| member::notice(mine))}
                        <div class="stm-enter">{home(t, query, titles, signed).into_any()}</div>
                    </main>
                </div>
            </div>
            <footer class="stm-bottombar">
                <a href="/create/builds">
                    {icon(Icon::Plus, "")} {t.s("steam-add-game", "Add a Game")}
                </a>
                <a href="/settings/privacy">
                    {icon(Icon::Settings, "")} {t.s("steam-playtime-settings", "Playtime settings")}
                </a>
                <a href="/messages">
                    {icon(Icon::MessageSquare, "")} {t.s("steam-friends-chat", "Friends & Chat")}
                </a>
            </footer>
        </div>
    }
}

fn sign_in(t: T) -> impl IntoView {
    let to = format!("/login?callbackURL={}", current_path().replace('/', "%2F"));
    view! { <a href=to>{t.s("steam-sign-in", "Sign in")}</a> }
}

fn logo(label: Option<&'static str>) -> impl IntoView {
    view! {
        <a class="stm-logo" aria-label=label href=localized("/")>
            <img src="/favicon.svg" alt="" width="36" height="36" />
            <span>"RMH Studios"</span>
        </a>
    }
}

fn nav_links(t: T, pending: u32) -> impl IntoView {
    [
        ("/games/store", t.s("steam-nav-store", "Store")),
        ("/games", t.s("steam-nav-library", "Library")),
        ("/games/market", t.s("steam-nav-community", "Community")),
        ("/arcade", t.s("steam-nav-arcade", "Arcade")),
    ]
    .map(|(to, label)| {
        let here = (to == "/games").then_some("true");
        view! {
            <a
                data-tab-current=here
                aria-current=here.map(|_| "page")
                href=localized(to)
                data-status=here.map(|_| "active")
            >
                {label}
                {(to == "/games/market" && pending > 0).then(|| member::pending_badge(pending))}
            </a>
        }
    })
    .collect_view()
}

fn top_bar(t: T, signed: Option<&Signed>) -> impl IntoView + use<> {
    let user = signed.map(|(user, _)| user);
    let pending = signed.map_or(0, |(_, mine)| mine.pending_trades);
    let menu = t.s("steam-menu", "Menu");
    let close = t.s("steam-menu-close", "Close menu");
    let main = t.s("steam-nav", "Main");
    view! {
        <header class="stm-topbar">
            <button type="button" class="stm-burger" aria-expanded="false" aria-controls="stm-drawer" aria-label=menu>
                {icon(Icon::Menu, "")}
            </button>
            {logo(Some(t.s("steam-home", "RMH Studios home")))}
            <nav class="stm-nav" aria-label=main>
                {nav_links(t, pending).into_any()}
            </nav>
            <div class="stm-user">
                {match user {
                    Some(user) => member::user_link(user, None),
                    None => sign_in(t).into_any(),
                }}
            </div>
            // Phones: the row collapses into this drawer.
            <div id="stm-drawer" class="stm-drawer" data-open="false" inert="">
                <button type="button" class="stm-drawer-backdrop" tabindex="-1" aria-label=close></button>
                <nav class="stm-drawer-panel" aria-label=main>
                    <div class="stm-drawer-head">
                        {logo(None)}
                        <button type="button" class="stm-burger" aria-label=close>
                            {icon(Icon::X, "")}
                        </button>
                    </div>
                    {nav_links(t, pending).into_any()}
                    <hr />
                    {match user {
                        Some(user) => member::user_link(user, Some("stm-drawer-user")),
                        None => sign_in(t).into_any(),
                    }}
                    <a href="/settings/privacy">{t.s("steam-playtime-settings", "Playtime settings")}</a>
                    <a href="/messages">{t.s("steam-friends-chat", "Friends & Chat")}</a>
                </nav>
            </div>
        </header>
    }
}

/// The list on the left (`components/steam/LibraryList.tsx`). The words the browser needs ride on it.
fn list(t: T, query: &Query, titles: &'static [Title], signed: Option<&Signed>) -> impl IntoView + use<> {
    let a = use_t("game-access");
    let shown: Vec<bool> = titles.iter().map(|title| query.keeps(title)).collect();
    let matches = shown.iter().filter(|shown| **shown).count();
    let search = t.s("steam-search", "Search games and apps");
    let count = a.with("filter-count", "Matching titles: {{n}}", &[("n", &"%s")]);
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
    let clear = a.s("filter-clear", "Clear");
    let nothing = t.s("steam-empty", "Nothing matches that search.");
    let nothing_filtered = a.s("filter-empty", "No game claims all of those. Turn one off to see more.");
    let collections = signed.map_or(&[][..], |(_, mine)| &mine.collections);
    let favorites: Vec<&str> = collections
        .iter()
        .filter(|collection| collection.name == FAVORITES)
        .flat_map(|collection| collection.ids.iter().map(String::as_str))
        .collect();
    // A title with its place in the whole list, which the browser reorders by.
    let section = |key: String, label: &str, mut members: Vec<(usize, &'static Title)>, custom: bool| {
        if key == FAVORITES {
            members.sort_by_key(|(_, title)| title.at);
        }
        let count = members.iter().filter(|(index, _)| shown[*index]).count();
        let rows: Vec<_> = members
            .into_iter()
            .map(|(index, title)| row(t, index, title, shown[index], favorites.contains(&title.id.as_str())).into_any())
            .collect();
        let id = ["stm-sec-", &key].concat();
        view! {
            <section data-section=key data-custom=custom.then_some("") hidden={count == 0}>
                <h2>
                    <button type="button" class="stm-fold" aria-expanded="true" aria-controls=id.clone()>
                        {icon(Icon::Minus, "")}
                        {label.to_owned()}
                        " "
                        <span>"("{count}")"</span>
                    </button>
                </h2>
                <ul id=id>{rows}</ul>
            </section>
        }
        .into_any()
    };
    let chosen = |keep: &dyn Fn(&Title) -> bool| -> Vec<(usize, &'static Title)> {
        titles.iter().enumerate().filter(|(_, title)| keep(title)).collect()
    };
    let others = |game: bool| chosen(&|title| title.game == game && !favorites.contains(&title.id.as_str()));
    let custom = collections
        .iter()
        .filter(|collection| collection.name != FAVORITES)
        .map(|collection| {
            let members = chosen(&|title| collection.ids.contains(&title.id));
            // A collection with nothing the library knows is not listed.
            (!members.is_empty()).then(|| section(["c:", &collection.name].concat(), &collection.name, members, true))
        })
        .collect_view();
    let sections = view! {
        {section(
            FAVORITES.to_owned(),
            t.s("steam-section-favorites", "Favorites"),
            chosen(&|title| favorites.contains(&title.id.as_str())),
            false,
        )}
        {custom}
        {section("games".to_owned(), t.s("steam-section-games", "Games"), others(true), false)}
        {section("apps".to_owned(), t.s("steam-section-apps", "Apps"), others(false), false)}
    };
    view! {
        <nav
            class="stm-side"
            data-hide-on-phone="false"
            aria-label=t.s("steam-list-label", "Games and apps")
            data-member=signed.map(|_| "")
            data-add=t.with("steam-favorite", "Add {{title}} to favorites", &[("title", &"%s")])
            data-remove=t
                .with("steam-unfavorite", "Remove {{title}} from favorites", &[("title", &"%s")])
        >
            <div class="stm-side-head">
                <a class="stm-home-row active" aria-current="page" href=localized("/games") data-status="active">
                    {icon(Icon::House, "")}
                    {t.s("steam-library-home", "Home")}
                </a>
                <label class="stm-search">
                    {icon(Icon::Search, "")}
                    <span class="stm-sr">{search}</span>
                    <input type="search" class="field-bare" placeholder=search value="" />
                </label>
                <div class="stm-kinds" role="group" aria-label=t.s("steam-filter-label", "Show")>
                    {kinds
                        .map(|(kind, label)| {
                            view! {
                                <button type="button" data-kind=kind aria-pressed=(query.kind == kind).to_string()>
                                    {label}
                                </button>
                            }
                        })}
                </div>
                <div class="stm-access-filters">
                    {filter_menu(
                        "play",
                        a.s("filter-play-label", "Can be played with"),
                        &PLAY,
                        &play,
                        &query.play,
                        clear,
                    )
                        .into_any()}
                    {filter_menu(
                        "access",
                        a.s("filter-access-label", "Accessibility"),
                        &ACCESS,
                        &access,
                        &query.access,
                        clear,
                    )
                        .into_any()}
                    <p class="stm-sr" role="status" aria-live="polite" data-template=count.clone()>
                        {query.filtering().then(|| count.replace("%s", &matches.to_string()))}
                    </p>
                </div>
            </div>
            <div class="stm-list">
                {sections}
                <p class="stm-empty" hidden={matches > 0} data-search=nothing data-access=nothing_filtered>
                    {if query.filtering() { nothing_filtered } else { nothing }}
                </p>
            </div>
        </nav>
    }
}

fn filter_menu(
    name: &'static str,
    label: &'static str,
    options: &'static [&'static str],
    labels: &[&'static str],
    chosen: &[&str],
    clear: &'static str,
) -> impl IntoView + use<> {
    let count = chosen.len();
    view! {
        <details
            class="stm-collmenu stm-filtermenu"
            data-name=name
            data-clear=clear
            data-active=(count > 0).then_some("true")
        >
            <summary>
                <span>{label}</span>
                {(count > 0).then(|| view! { <span class="stm-filtermenu-count">{count}</span> })}
                <svg
                    xmlns="http://www.w3.org/2000/svg"
                    width="14"
                    height="14"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="2"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    class="lucide lucide-chevron-down"
                    aria-hidden="true"
                >
                    <path d="m6 9 6 6 6-6"></path>
                </svg>
            </summary>
            <div class="stm-collmenu-panel" role="group" aria-label=label>
                {options
                    .iter()
                    .zip(labels)
                    .map(|(&option, &label)| {
                        view! {
                            <label class="stm-collmenu-row">
                                <input type="checkbox" data-value=option checked=chosen.contains(&option) />
                                {label}
                            </label>
                        }
                    })
                    .collect_view()}
                {(count > 0)
                    .then(|| {
                        view! {
                            <button type="button" class="stm-btn stm-filtermenu-clear">
                                {clear}
                            </button>
                        }
                    })}
            </div>
        </details>
    }
}

fn row(t: T, index: usize, title: &'static Title, shown: bool, favorite: bool) -> impl IntoView + use<> {
    let label = match favorite {
        true => t.with("steam-unfavorite", "Remove {{title}} from favorites", &[("title", &title.title)]),
        false => t.with("steam-favorite", "Add {{title}} to favorites", &[("title", &title.title)]),
    };
    let to = ["/games/", &title.id].concat();
    view! {
        <li
            class="stm-row-wrap"
            hidden=!shown
            data-id=&*title.id
            data-i=index
            data-at=title.at
            data-game=title.game.then_some("")
            data-words=&*title.words
            data-play=title.play.join(" ")
            data-access=title.access.join(" ")
        >
            <a class="stm-row" href=localized(&to) inner_html=[&title.icon, "<span>", &escaped(&title.title), "</span>"].concat()></a>
            <button
                type="button"
                class="stm-fav"
                aria-pressed=favorite.to_string()
                aria-label=label
            >
                {icon(Icon::Star, "")}
            </button>
        </li>
    }
}

/// The library's Home (`components/steam/LibraryHomePage.tsx`): every title on two shelves.
fn home(t: T, query: &Query, titles: &'static [Title], signed: Option<&Signed>) -> impl IntoView + use<> {
    let shelf = |id: &'static str, kind: &'static str, label: &'static str| {
        let game = kind == "game";
        let items: Vec<_> = titles.iter().filter(|title| title.game == game).collect();
        let count = items.len();
        view! {
            <section aria-labelledby=id data-shelf=kind hidden=!query.kind.is_empty() && query.kind != kind>
                <h2 id=id class="stm-shelf-head">
                    {label}
                    " "
                    <span class="stm-count">"("{count}")"</span>
                </h2>
                <ul class="stm-capsules">
                    {items
                        .into_iter()
                        .map(|title| view! { <li>{capsule(title)}</li> }.into_any())
                        .collect_view()}
                </ul>
            </section>
        }
    };
    let mine = signed.map(|(_, mine)| mine);
    let recent = mine.map(|mine| recent_shelf(t, query, titles, &mine.recent_ids));
    let friends = mine.and_then(|mine| member::friends(mine.friends.as_ref()));
    // For the page React holds open while the next visit loads (`library-hints.ts`), and the browser to write down.
    let recents_hint = mine.map(|mine| flag(!mine.recent_ids.is_empty()));
    let follows_hint = mine.and_then(|mine| mine.friends.as_ref()).map(|friends| flag(friends.followed > 0));
    if titles.is_empty() {
        return Either::Left(view! { <h1 class="stm-sr">{t.s("steam-home-title", "Games and apps")}</h1> });
    }
    Either::Right(view! {
        <div data-has-recents=recents_hint data-follows=follows_hint>
            <h1 class="stm-sr">{t.s("steam-home-title", "Games and apps")}</h1>
            {recent}
            {friends}
            {shelf("stm-all-games", "game", t.s("steam-section-games", "Games"))}
            {shelf("stm-all-apps", "app", t.s("steam-section-apps", "Apps"))}
        </div>
    })
}

fn flag(on: bool) -> &'static str {
    if on { "1" } else { "0" }
}

fn capsule(title: &'static Title) -> impl IntoView {
    let inner = [&title.capsule, r#"<span class="stm-capsule-name">"#, &escaped(&title.title), "</span>"].concat();
    view! { <a class="stm-capsule" href=localized(&["/games/", &title.id].concat()) inner_html=inner></a> }
}

/// What a member played last, of the kind shown: eight of them. All they have are drawn, for the browser's filter.
fn recent_shelf(t: T, query: &Query, titles: &'static [Title], ids: &[String]) -> AnyView {
    let recent: Vec<&'static Title> = ids.iter().filter_map(|id| titles.iter().find(|t| t.id == *id)).collect();
    let mut left = SHELF;
    let items = recent
        .into_iter()
        .map(|title| {
            let of_kind = query.kind.is_empty() || (query.kind == "game") == title.game;
            let shown = of_kind && left > 0;
            left -= usize::from(shown);
            view! {
                <li hidden=!shown data-game=title.game.then_some("")>
                    {capsule(title)}
                </li>
            }
            .into_any()
        })
        .collect_view();
    view! {
        <section aria-labelledby="stm-recent" data-recent=SHELF hidden={left == SHELF}>
            <h2 id="stm-recent" class="stm-shelf-head">
                {t.s("steam-recent-games", "Recent Games")}
            </h2>
            <ul class="stm-capsules">{items}</ul>
        </section>
    }
    .into_any()
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title(game: bool, play: &[&str], access: &[&str]) -> Title {
        let own = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect();
        let empty = String::new;
        Title {
            id: empty(),
            title: empty(),
            game,
            localized: false,
            at: 0,
            words: empty(),
            play: own(play),
            access: own(access),
            icon: empty(),
            capsule: empty(),
        }
    }

    fn query(search: &str) -> Query {
        Query::of(&Address::matched("/games", "/games", Some(search)).unwrap())
    }

    /// `parseAccessParam` and `matchesAccess`: unknown values are dropped, and every chosen one must hold.
    #[test]
    fn the_address_filters_as_reacts_does() {
        let q = query("kind=nope&play=touch,keyboard,x&access=assists");
        assert_eq!((q.kind, q.play.clone(), q.access.clone()), ("", vec!["keyboard", "touch"], vec!["assists"]));
        assert!(q.keeps(&title(true, &["keyboard", "touch"], &["assists", "subtitles"])));
        assert!(!q.keeps(&title(true, &["keyboard"], &["assists"])));
        assert!(!q.keeps(&title(false, &[], &[])));
        assert!(query("kind=app").keeps(&title(false, &[], &[])));
        assert!(!query("kind=game").keeps(&title(false, &[], &[])));
        assert!(query("").keeps(&title(false, &[], &[])));
    }
}
