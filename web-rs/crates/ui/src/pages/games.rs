//! Games and apps: a picture house at night. A marquee over the wall of posters sets the chosen title's name letter by
//! letter, and the search and filters are its ticket window. React's page is `app/routes/games/_library.tsx`.
//!
//! Every title is drawn, those a filter leaves out as `hidden`, so that `browser/games.rs` filters what is there.

use std::collections::HashMap;
use std::sync::OnceLock;

use leptos::either::Either;
use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use super::games_member::{self as member, Library, Member};
use super::{Answers, Drawn, Head, steam};
use crate::address::Address;
use crate::calc::html::esc;
use crate::calc::marquee;
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::viewer::{User, use_user};

const SITE: &str = "https://rmhstudios.com";
pub(super) const FAVORITES: &str = "favorites";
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
    /// What each title's own page draws with React's components (`titlePages()` in the bridge).
    #[serde(default)]
    pages: HashMap<String, TitlePages>,
    /// Each achievement's badge, locked and unlocked.
    #[serde(default)]
    badges: HashMap<String, [String; 2]>,
}

#[derive(Default, Deserialize)]
pub(super) struct TitlePages {
    pub(super) hero: String,
    /// Each card of the set: missing, held, and held in foil alone.
    pub(super) cards: Vec<[String; 3]>,
}

pub(super) fn title_art(id: &str) -> Option<&'static TitlePages> {
    catalogue().pages.get(id)
}

pub(super) fn badge(id: &str, unlocked: bool) -> &'static str {
    catalogue().badges.get(id).map_or("", |states| &states[usize::from(unlocked)])
}

#[derive(Deserialize)]
pub(super) struct Title {
    pub(super) id: String,
    pub(super) title: String,
    pub(super) game: bool,
    /// Its page has an address per language.
    pub(super) localized: bool,
    /// Its place in the catalog, the order Favorites lists it in.
    pub(super) at: usize,
    pub(super) words: String,
    pub(super) play: Vec<String>,
    pub(super) access: Vec<String>,
    /// Its art, as React draws it on a shelf.
    pub(super) capsule: String,
    /// Where it is played, or where its newest version is downloaded from.
    #[serde(default)]
    pub(super) href: String,
    /// It is downloaded and not played here.
    #[serde(default)]
    pub(super) get: bool,
    #[serde(default)]
    pub(super) about: String,
    #[serde(default)]
    pub(super) status: String,
    #[serde(default)]
    pub(super) genre: Vec<String>,
    /// The stem its key art's variants share, their widths, and the hue the stage is lit in.
    #[serde(default)]
    pub(super) art: String,
    #[serde(default)]
    pub(super) widths: String,
    #[serde(default)]
    pub(super) hue: u32,
}

static CATALOGUE: OnceLock<Catalogue> = OnceLock::new();

/// Given once, when the server starts.
pub fn provide(catalogue: Catalogue) {
    let _ = CATALOGUE.set(catalogue);
}

fn catalogue() -> &'static Catalogue {
    CATALOGUE.get_or_init(Catalogue::default)
}

/// A title's card art, as React draws it on a shelf; its name in type when it has no picture (`.mq-type`).
pub(super) fn capsule_of(id: &str) -> Option<String> {
    catalogue().items.iter().find(|title| title.id == id).map(art)
}

/// Every title, A to Z.
pub(super) fn titles() -> &'static [Title] {
    &catalogue().items
}

/// What the catalog calls a title.
pub fn title_of(id: &str) -> Option<&'static str> {
    catalogue().items.iter().find(|title| title.id == id).map(|title| title.title.as_str())
}

/// The stem and widths of a title's key art, as the build made them.
pub(super) fn art_of(id: &str) -> Option<(&'static str, &'static str)> {
    let title = catalogue().items.iter().find(|title| title.id == id && !title.art.is_empty())?;
    Some((title.art.as_str(), title.widths.as_str()))
}

/// The games a build may be made for: their ids and names.
pub(super) fn made_for() -> Vec<(&'static str, &'static str)> {
    catalogue().items.iter().filter(|t| t.game).map(|t| (t.id.as_str(), t.title.as_str())).collect()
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
pub(super) struct Query {
    /// `game`, `app`, or empty for both.
    pub(super) kind: &'static str,
    pub(super) play: Vec<&'static str>,
    pub(super) access: Vec<&'static str>,
}

impl Query {
    pub(super) fn of(address: &Address) -> Self {
        let chosen = |name, all: &[&'static str]| {
            let wanted: Vec<_> = address.query(name).unwrap_or_default().split(',').collect();
            all.iter().copied().filter(|option| wanted.contains(option)).collect()
        };
        let kind = ["game", "app"].into_iter().find(|kind| address.query("kind") == Some(kind));
        Query { kind: kind.unwrap_or(""), play: chosen("play", &PLAY), access: chosen("access", &ACCESS) }
    }

    pub(super) fn filtering(&self) -> bool {
        !self.play.is_empty() || !self.access.is_empty()
    }

    pub(super) fn keeps(&self, title: &Title) -> bool {
        let has = |wanted: &[&str], met: &[String]| wanted.iter().all(|option| met.iter().any(|m| m == option));
        (self.kind.is_empty() || (self.kind == "game") == title.game)
            && has(&self.play, &title.play)
            && has(&self.access, &title.access)
    }
}

/// The signed-in reader and what is theirs here.
type Signed = (User, Member);

pub fn games(address: &Address, answers: &Answers) -> Option<Drawn> {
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

/// What a member played last is on the stage, and otherwise the catalog's first title.
fn on_stage(signed: Option<&Signed>) -> Option<&'static Title> {
    let titles = &catalogue().items;
    let played = signed.and_then(|(_, mine)| mine.recent_ids.iter().find_map(|id| titles.iter().find(|t| t.id == *id)));
    played.or_else(|| titles.iter().min_by_key(|title| title.at))
}

fn view(query: &Query, signed: Option<&Signed>) -> impl IntoView + use<> {
    let t = use_t("games-hub");
    let titles = &catalogue().items;
    let featured = on_stage(signed);
    let hue = featured.map(|title| ["--h:", &title.hue.to_string()].concat());
    view! {
        <div data-slot="site-main-column" class="mq-page w-full min-w-0 pb-dock" style=hue>
            // The page takes the margin's track: its search and account sit in the stem.
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <header class="mq-head">
                <h1 class="mq-title" style=crate::layout::poster(t.s("steam-home-title", "Games and apps"))>{t.s("steam-home-title", "Games and apps")}</h1>
                {steam::rooms("/games", signed.map_or(0, |(_, mine)| mine.pending_trades))}
            </header>
            {featured.map(|title| stage(t, title).into_any())}
            {ticket_window(t, query, titles).into_any()}
            {signed.and_then(|(_, mine)| member::notice(mine))}
            {wall(t, query, titles, featured.map(|title| title.id.as_str()), signed).into_any()}
            {steam::foot()}
        </div>
    }
}

/// What a title is, in a line: its badge and what kind of thing it is.
fn facts(title: &Title) -> String {
    let status = (!title.status.is_empty()).then_some(title.status.as_str());
    status.into_iter().chain(title.genre.iter().map(String::as_str)).collect::<Vec<_>>().join(" · ")
}

/// The mark's six petals: the stage's lamp.
fn lamp() -> impl IntoView {
    let petals: String = (0..6)
        .map(|i| {
            let turn = (i * 60).to_string();
            [
                r#"<ellipse cx="12" cy="6" rx="2.6" ry="5" style="--i:"#,
                &i.to_string(),
                r#"" transform="rotate("#,
                &turn,
                r#" 12 12)"/>"#,
            ]
            .concat()
        })
        .collect();
    view! { <svg class="mq-lamp" viewBox="0 0 24 24" aria-hidden="true" inner_html=petals></svg> }
}

/// The stage, and the slim bar that stands in for it once the wall has scrolled it away. The words the browser needs to
/// put another title on it ride on it.
fn stage(t: T, title: &'static Title) -> impl IntoView + use<> {
    let play = t.with("marquee-play-title", "Play {{title}}", &[("title", &"%s")]);
    let open = t.with("marquee-open-title", "Open {{title}}", &[("title", &"%s")]);
    let get = t.with("marquee-get-title", "Download {{title}}", &[("title", &"%s")]);
    let (word, said) = match (title.get, title.game) {
        (true, _) => (t.s("marquee-get", "Download"), &get),
        (_, true) => (t.s("marquee-play", "Play"), &play),
        _ => (t.s("marquee-open", "Open"), &open),
    };
    let said = said.replace("%s", &title.title);
    let go = move || {
        view! {
            <a class="mq-go" href=title.href.clone() aria-label=said.clone()>
                {word}
            </a>
        }
    };
    let art = marquee::key_art(&title.art, &title.widths);
    view! {
        <section
            class="mq-canopy"
            aria-label=t.s("marquee-label", "On the marquee")
            data-play=play
            data-open=open
            data-get=get
            data-play-word=t.s("marquee-play", "Play")
            data-open-word=t.s("marquee-open", "Open")
            data-get-word=t.s("marquee-get", "Download")
        >
            <div class="mq-arts" aria-hidden="true" inner_html=["<span class=\"mq-art mq-on\">", &art, "</span>"].concat()></div>
            {lamp()}
            // The letters are a picture of the name, which is said below.
            <div class="mq-board" dir="ltr" aria-hidden="true" inner_html=marquee::letters(&title.title)></div>
            <div class="mq-under">
                <div class="mq-says">
                    <p class="mq-facts">
                        <b class="mq-sr">{title.title.clone()}</b>
                        <span dir="auto">{facts(title)}</span>
                    </p>
                    <p class="mq-about" dir="auto">{title.about.clone()}</p>
                </div>
                {go()}
            </div>
        </section>
        <div class="mq-slim-hold">
            <div class="mq-slim">
                <b class="mq-slim-name" dir="auto">{title.title.clone()}</b>
                {go()}
            </div>
        </div>
    }
}

/// Search and filters.
fn ticket_window(t: T, query: &Query, titles: &[Title]) -> impl IntoView + use<> {
    let a = use_t("game-access");
    let matches = titles.iter().filter(|title| query.keeps(title)).count();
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
    view! {
        <div class="mq-window" role="search">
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
            {filter_menu("play", a.s("filter-play-label", "Can be played with"), &PLAY, &play, &query.play, clear)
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
            <p class="mq-count" role="status" aria-live="polite" data-template=count.clone()>
                {query.filtering().then(|| count.replace("%s", &matches.to_string()))}
            </p>
        </div>
    }
}

pub(super) fn filter_menu(
    name: &'static str,
    label: &'static str,
    options: &'static [&'static str],
    labels: &[&'static str],
    chosen: &[&str],
    clear: &'static str,
) -> impl IntoView + use<> {
    let count = chosen.len();
    view! {
        <details class="mq-menu" data-name=name data-clear=clear data-active=(count > 0).then_some("true")>
            <summary>
                {icon(if name == "play" { Icon::Gamepad2 } else { Icon::Accessibility }, "mq-menu-icon")}
                <span class="mq-menu-label">{label}</span>
                {(count > 0).then(|| view! { <span class="mq-menu-count">{count}</span> })}
                {icon(Icon::ChevronDown, "mq-menu-chevron")}
            </summary>
            <div class="mq-panel" role="group" aria-label=label>
                {options
                    .iter()
                    .zip(labels)
                    .map(|(&option, &label)| {
                        view! {
                            <label>
                                <input type="checkbox" data-value=option checked=chosen.contains(&option) />
                                {label}
                            </label>
                        }
                    })
                    .collect_view()}
                {(count > 0)
                    .then(|| {
                        view! {
                            <button type="button" class="mq-clear">
                                {clear}
                            </button>
                        }
                    })}
            </div>
        </details>
    }
}

/// A title with its place in the whole list, which the browser orders by.
type Placed = (usize, &'static Title);

/// Every title: what was played, what is kept, then all of them by kind.
fn wall(
    t: T,
    query: &Query,
    titles: &'static [Title],
    on: Option<&str>,
    signed: Option<&Signed>,
) -> impl IntoView + use<> {
    let a = use_t("game-access");
    let mine = signed.map(|(_, mine)| mine);
    let collections = mine.map_or(&[][..], |mine| &mine.collections);
    let favorites: Vec<&str> = collections
        .iter()
        .filter(|collection| collection.name == FAVORITES)
        .flat_map(|collection| collection.ids.iter().map(String::as_str))
        .collect();
    let chosen = |keep: &dyn Fn(&Title) -> bool| -> Vec<Placed> {
        titles.iter().enumerate().filter(|(_, title)| keep(title)).collect()
    };
    // `lit` is the one section whose poster of the title on the marquee has its light on.
    let section = |key: &str, label: &str, members: Vec<Placed>, lit: Option<&str>, most: usize| {
        let mut left = most;
        let mut count = 0;
        let posters: String = members
            .iter()
            .map(|&(index, title)| {
                let shown = query.keeps(title) && left > 0;
                left -= usize::from(shown);
                count += usize::from(shown);
                poster(t, index, title, shown, favorites.contains(&title.id.as_str()), lit == Some(title.id.as_str()))
            })
            .collect();
        let recent = key == "recent";
        let custom = key.starts_with("c:");
        let id = ["mq-sec-", key].concat();
        view! {
            <section
                data-section=key.to_owned()
                data-custom=custom.then_some("")
                data-most=recent.then_some(most)
                hidden={count == 0}
            >
                <h2>
                    {if recent {
                        Either::Left(label.to_owned())
                    } else {
                        Either::Right(
                            view! {
                                <button type="button" class="mq-fold" aria-expanded="true" aria-controls=id.clone()>
                                    {icon(Icon::Minus, "")}
                                    {label.to_owned()}
                                    " "
                                    <span>"("{count}")"</span>
                                </button>
                            },
                        )
                    }}
                </h2>
                <ul class="mq-wall" id=id inner_html=posters></ul>
            </section>
        }
        .into_any()
    };
    let recent = mine.map(|mine| {
        let played =
            mine.recent_ids.iter().filter_map(|id| titles.iter().enumerate().find(|(_, title)| title.id == *id));
        section("recent", t.s("marquee-now", "Now showing"), played.collect(), None, SHELF)
    });
    let friends = mine.and_then(|mine| member::friends(mine.friends.as_ref()));
    let mut kept = chosen(&|title| favorites.contains(&title.id.as_str()));
    kept.sort_by_key(|(_, title)| title.at);
    let custom = collections
        .iter()
        .filter(|collection| collection.name != FAVORITES)
        .map(|collection| {
            let members = chosen(&|title| collection.ids.contains(&title.id));
            // A collection with nothing the library knows is not listed.
            (!members.is_empty())
                .then(|| section(&["c:", &collection.name].concat(), &collection.name, members, None, usize::MAX))
        })
        .collect_view();
    let matches = titles.iter().any(|title| query.keeps(title));
    let nothing = t.s("steam-empty", "Nothing matches that search.");
    let nothing_filtered = a.s("filter-empty", "No game claims all of those. Turn one off to see more.");
    // For the page React holds open while the next visit loads (`library-hints.ts`), and the browser to write down.
    let recents_hint = mine.map(|mine| flag(!mine.recent_ids.is_empty()));
    let follows_hint = mine.and_then(|mine| mine.friends.as_ref()).map(|friends| flag(friends.followed > 0));
    view! {
        <div
            class="mq-hall"
            data-member=signed.map(|_| "")
            data-has-recents=recents_hint
            data-follows=follows_hint
            data-add=t.with("steam-favorite", "Add {{title}} to favorites", &[("title", &"%s")])
            data-remove=t.with("steam-unfavorite", "Remove {{title}} from favorites", &[("title", &"%s")])
        >
            {recent}
            {friends}
            {section("favorites", t.s("steam-section-favorites", "Favorites"), kept, None, usize::MAX)}
            {custom}
            {section("games", t.s("steam-section-games", "Games"), chosen(&|title| title.game), on, usize::MAX)}
            {section("apps", t.s("steam-section-apps", "Apps"), chosen(&|title| !title.game), on, usize::MAX)}
            <p class="mq-empty" hidden=matches data-search=nothing data-access=nothing_filtered>
                {if query.filtering() { nothing_filtered } else { nothing }}
            </p>
        </div>
    }
}

fn flag(on: bool) -> &'static str {
    if on { "1" } else { "0" }
}

/// A title with no art is set in type: its name, a word to a line, on a ground of its own colour.
pub(super) fn art(title: &Title) -> String {
    if title.capsule.contains("<img") {
        return title.capsule.clone();
    }
    let hue = title.id.bytes().fold(0_u32, |hue, byte| (hue * 31 + u32::from(byte)) % 360);
    let words: String = title.title.split_whitespace().map(|word| ["<b>", &esc(word), "</b>"].concat()).collect();
    [r#"<span class="mq-type" aria-hidden="true" style="--h:"#, &hue.to_string(), r#"">"#, &words, "</span>"].concat()
}

/// One poster in its frame, as markup: a wall of them is one string.
fn poster(t: T, index: usize, title: &Title, shown: bool, favorite: bool, lit: bool) -> String {
    let label = match favorite {
        true => t.with("steam-unfavorite", "Remove {{title}} from favorites", &[("title", &title.title)]),
        false => t.with("steam-favorite", "Add {{title}} to favorites", &[("title", &title.title)]),
    };
    let name = esc(&title.title);
    let flags = [
        if title.game { " data-game" } else { "" },
        if title.get { " data-get" } else { "" },
        if shown { "" } else { " hidden" },
        if lit { " data-on" } else { "" },
    ]
    .concat();
    [
        r#"<li class="mq-poster" data-id=""#,
        &esc(&title.id),
        r#"" data-i=""#,
        &index.to_string(),
        r#"" data-at=""#,
        &title.at.to_string(),
        r#"" data-words=""#,
        &esc(&title.words),
        r#"" data-play=""#,
        &title.play.join(" "),
        r#"" data-access=""#,
        &title.access.join(" "),
        r#"" data-facts=""#,
        &esc(&facts(title)),
        r#"" data-about=""#,
        &esc(&title.about),
        r#"" data-href=""#,
        &esc(&title.href),
        r#"" data-art=""#,
        &esc(&title.art),
        r#"" data-widths=""#,
        &esc(&title.widths),
        r#"" data-h=""#,
        &title.hue.to_string(),
        r#"""#,
        &flags,
        r#"><a class="mq-sheet" href=""#,
        &esc(&localized(&["/games/", &title.id].concat())),
        r#""><span class="mq-frame">"#,
        &art(title),
        r#"</span><span class="mq-name">"#,
        &name,
        r#"</span></a><button type="button" class="mq-fav" aria-pressed=""#,
        if favorite { "true" } else { "false" },
        r#"" aria-label=""#,
        &esc(&label),
        r#"">"#,
        &crate::icons::markup(Icon::Star, ""),
        "</button></li>",
    ]
    .concat()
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
            capsule: empty(),
            href: empty(),
            get: false,
            about: empty(),
            status: empty(),
            genre: Vec::new(),
            art: empty(),
            widths: empty(),
            hue: 0,
        }
    }

    fn query(search: &str) -> Query {
        Query::of(&Address::matched("/games", "/games", Some(search)).unwrap())
    }

    #[test]
    fn a_title_with_no_art_is_set_in_its_name() {
        let mut bare = title(true, &[], &[]);
        bare.title = "Night <Shift>".to_owned();
        let drawn = art(&bare);
        assert!(drawn.contains("<b>Night</b><b>&lt;Shift&gt;</b>"));
        bare.capsule = r#"<img src="x">"#.to_owned();
        assert_eq!(art(&bare), bare.capsule);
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
