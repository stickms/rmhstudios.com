//! `/deadlock/builds` (`features/deadlock/ui/BuildsPage.tsx`, `BuildCard.tsx`, `MemberBuildRow`).

use leptos::prelude::*;
use serde::Deserialize;

use super::{Kit, asking, chips, hero_select, kept, kit, page, search, search_number, with_when};
use crate::address::{Address, href, segment};
use crate::i18n::{Locale, use_t};
use crate::pages::{Answers, Drawn};

const SORTS: [&str; 3] = ["weekly", "favorites", "updated"];

/// `BUILD_LANGUAGES` (`engine/meta.ts`), and the site's languages that have one (`buildLanguageFor`).
const LANGUAGES: [&str; 18] = [
    "English",
    "German",
    "French",
    "Italian",
    "Korean",
    "SpanishSpain",
    "ChineseSimplified",
    "Russian",
    "Thai",
    "Japanese",
    "PortuguesePortugal",
    "Polish",
    "Czech",
    "Turkish",
    "PortugueseBrazil",
    "Ukrainian",
    "SpanishLatinAmerica",
    "Vietnamese",
];

pub fn language_of(locale: &str) -> &'static str {
    match locale {
        "fr" => "French",
        "es" => "SpanishSpain",
        "zh" => "ChineseSimplified",
        "ru" => "Russian",
        "ja" => "Japanese",
        "pt" => "PortugueseBrazil",
        _ => "English",
    }
}

#[derive(Deserialize)]
struct Page {
    builds: Vec<Build>,
    next: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Build {
    build_id: u64,
    hero_id: u32,
    name: String,
    description: Option<String>,
    updated_at: f64,
    favorites: Option<f64>,
    weekly_favorites: Option<f64>,
    phases: Vec<Phase>,
}

#[derive(Deserialize)]
struct Phase {
    name: String,
    note: Option<String>,
    items: Vec<PhaseItem>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PhaseItem {
    item_id: u64,
    note: Option<String>,
}

#[derive(Deserialize)]
struct Members {
    builds: Vec<MemberBuild>,
    next: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MemberBuild {
    slug: String,
    hero_id: u32,
    name: String,
    items: Vec<u64>,
    save_count: usize,
    owner_name: String,
    removed: bool,
    updated_at: f64,
}

/// What the address asks for.
struct Asked {
    members: bool,
    hero: Option<u32>,
    sort: &'static str,
    /// `None` is every language.
    lang: Option<&'static str>,
    q: Option<String>,
    start: u32,
}

impl Asked {
    fn of(address: &Address, locale: &str) -> Self {
        let members = address.query("source") == Some("members");
        let sort = address.query("sort");
        let sort = if members {
            if sort == Some("new") { "new" } else { "top" }
        } else {
            SORTS.into_iter().find(|of| sort == Some(*of)).unwrap_or(SORTS[0])
        };
        let lang = match address.query("lang") {
            Some("any") => None,
            asked => Some(LANGUAGES.into_iter().find(|of| asked == Some(*of)).unwrap_or_else(|| language_of(locale))),
        };
        let start = address.query("start").and_then(|n| n.parse().ok()).filter(|n| *n <= 1200).unwrap_or(0);
        Asked { members, hero: search_number(address, "hero"), sort, lang, q: search(address, "q"), start }
    }

    fn api(&self) -> String {
        let hero = self.hero.map(|hero| hero.to_string());
        let start = (self.start > 0).then(|| self.start.to_string());
        let path = if self.members { "/api/deadlock/community-builds" } else { "/api/deadlock/builds" };
        href(
            path,
            &[
                ("hero", hero.as_deref()),
                ("sort", Some(self.sort)),
                ("lang", (!self.members).then(|| self.lang.unwrap_or("any"))),
                ("q", self.q.as_deref()),
                ("start", start.as_deref()),
            ],
        )
    }
}

pub fn asks(address: &Address) -> Vec<String> {
    asking([Asked::of(address, "en").api()])
}

/// The asks of a page cannot know the reader's language, so the builds of a list the address names no language for are
/// English ones. A reader whose language has builds of its own is React's there.
pub fn right_language(address: &Address) -> bool {
    address.query("lang").is_some() || language_of(Locale::current().code) == "English"
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let kit = kit(answers, 2)?;
    let t = use_t("deadlock");
    let asked = Asked::of(address, "en");
    if !asked.members && !right_language(address) {
        return None;
    }
    let lede = if asked.members {
        t.s(
            "builds-members-lede",
            "Builds members of this site made public. Save one, copy it into your own builds, or take its share code.",
        )
    } else {
        t.s(
            "builds-page-lede",
            "The builds players publish in the game, phase by phase. Copy a build’s id to find it in the game’s own build browser.",
        )
    };
    let source = chips(
        address,
        t.s("builds-source-label", "Whose builds"),
        "source",
        &["sort", "lang"],
        vec![
            (None, t.s("builds-source-game", "From the game"), !asked.members),
            (Some("members"), t.s("builds-source-members", "From members"), asked.members),
        ],
    );
    let sort_label = t.s("builds-sort-label", "Sort builds by");
    let sorts = if asked.members {
        chips(
            address,
            sort_label,
            "sort",
            &[],
            vec![
                (None, t.s("builds-sort-saved", "Most saved"), asked.sort == "top"),
                (Some("new"), t.s("builds-sort-new", "Newest"), asked.sort == "new"),
            ],
        )
        .into_any()
    } else {
        let by = chips(
            address,
            sort_label,
            "sort",
            &[],
            vec![
                (None, t.s("builds-sort-weekly", "Popular this week"), asked.sort == "weekly"),
                (Some("favorites"), t.s("builds-sort-favorites", "Most favourited"), asked.sort == "favorites"),
                (Some("updated"), t.s("builds-sort-updated", "Recently updated"), asked.sort == "updated"),
            ],
        );
        let lang = chips(
            address,
            t.s("builds-lang-label", "Written in"),
            "lang",
            &[],
            vec![
                (None, t.s("builds-lang-mine", "Your language"), asked.lang.is_some()),
                (Some("any"), t.s("builds-lang-any", "Every language"), asked.lang.is_none()),
            ],
        );
        view! { {by} {lang} }.into_any()
    };
    let find = view! {
        <form method="get" action=address.path.to_string() style="display:contents" data-dl-live="">
            {kept(address, "q", &[])}
            <div class="dl-field">
                <label class="dl-label" for="dl-builds-q">{t.s("builds-search", "Build name")}</label>
                <input
                    id="dl-builds-q"
                    name="q"
                    class="dl-input"
                    type="search"
                    value=asked.q.clone().unwrap_or_default()
                    maxlength="60"
                    autocomplete="off"
                    placeholder=t.s("builds-search-hint", "Search by name")
                />
            </div>
        </form>
    };
    // Where the next page of this list is, as a page: its rows are taken from there (`browser/deadlock.rs`).
    let more = |next: u32| {
        let start = next.to_string();
        let mut query: Vec<(&str, Option<String>)> =
            ["source", "sort", "lang", "hero", "q"].iter().map(|key| (*key, search(address, key))).collect();
        query.push(("start", Some(start)));
        let query: Vec<(&str, Option<&str>)> = query.iter().map(|(key, value)| (*key, value.as_deref())).collect();
        let to = href(&address.path, &query);
        view! {
            <button type="button" class="dl-btn dl-builds__more" data-dl-more=to>
                {t.s("builds-more", "More builds")}
            </button>
        }
    };
    let none = t.s("builds-none", "No builds match");
    let list = if asked.members {
        let found: Members = answers.found(1)?;
        let empty = (asked.start == 0 && found.builds.is_empty()).then(|| {
            view! {
                <li class="dl-panel dl-empty">
                    <h2>{none}</h2>
                    <p>
                        {t.s("builds-members-none", "No member has made one public yet. Make one on My builds and set it to Public.")}
                    </p>
                </li>
            }
        });
        let rows = found.builds.into_iter().map(|build| member_row(&kit, build)).collect_view();
        let next = found.next.map(|next| view! { <li>{more(next)}</li> });
        view! { <ul class="dl-mblist" data-dl-list="">{empty} {rows} {next}</ul> }.into_any()
    } else {
        let found: Page = answers.found(1)?;
        let empty = (asked.start == 0 && found.builds.is_empty()).then(|| {
            view! {
                <div class="dl-panel dl-empty">
                    <h2>{none}</h2>
                    <p>{t.s("builds-none-hint-lang", "Try another hero, a shorter name or every language.")}</p>
                </div>
            }
        });
        let cards = found.builds.into_iter().map(|build| card(&kit, build, true)).collect_view();
        let next = found.next.map(more);
        view! { <div class="dl-builds" data-dl-list="">{empty} {cards} {next}</div> }.into_any()
    };
    let body = view! {
        <h1 class="dl-title">{t.s("builds-page-title", "Builds")}</h1>
        <p class="dl-lede">{lede}</p>
        {source}
        <div class="dl-meta-filters">
            {sorts}
            <div class="dl-form-row">
                {hero_select(&kit, address, "dl-builds-hero", t.s("builds-hero", "Hero"), asked.hero, t.s("builds-hero-all", "Every hero"))}
                {find}
            </div>
        </div>
        <div data-dl-results="">{list}</div>
    };
    page(&kit, address, body)
}

/// `BuildCard`: the first two phases, with the others there and hidden until asked for.
pub fn card(kit: &Kit, build: Build, show_hero: bool) -> impl IntoView + use<> {
    let t = use_t("deadlock");
    let count: usize = build.phases.iter().map(|phase| phase.items.len()).sum();
    let phases = build.phases.len();
    let listed = build
        .phases
        .into_iter()
        .enumerate()
        .map(|(at, phase)| {
            let name = match phase.name.is_empty() {
                true => t.with("build-phase", "Phase {{n}}", &[("n", &(at + 1))]).into_owned(),
                false => phase.name,
            };
            let items = phase
                .items
                .iter()
                .map(|item| view! { <li>{kit.item_icon(item.item_id, item.note.as_deref(), "md")}</li> })
                .collect_view();
            view! {
                <li class="dl-build__phase" hidden={at >= 2} data-dl-extra=(at >= 2).then_some("")>
                    <h4 class="dl-label">{name}</h4>
                    {phase.note.map(|note| view! { <p class="dl-build__note">{note}</p> })}
                    <ul class="dl-build__items">{items}</ul>
                </li>
            }
        })
        .collect_view();
    let all =
        t.with("build-more", "Show all {{phases}} phases, {{items}} items", &[("phases", &phases), ("items", &count)]);
    let fold = (phases > 2).then(|| {
        view! {
            <button
                type="button"
                class="dl-btn dl-btn--quiet dl-btn--sm"
                aria-expanded="false"
                data-dl-fold=t.s("build-less", "Show the first two phases")
            >
                {all.into_owned()}
            </button>
        }
    });
    let favourites = |n: Option<f64>, key: &str, english: &'static str| {
        n.map(|n| view! { <span>{t.with(key, english, &[("n", &kit.f.compact(n))]).into_owned()}</span> })
    };
    let weekly = favourites(build.weekly_favorites, "build-weekly-favs", "{{n}} favourites this week");
    let ever = favourites(build.favorites, "build-favorites", "{{n}} favourites");
    let updated = t.s("build-updated", "Updated {{when}}");
    let id = build.build_id;
    let copy = t.with("build-copy", "Copy build id {{id}}", &[("id", &id)]).into_owned();
    view! {
        <article class="dl-panel dl-build">
            <header class="dl-build__head">
                {show_hero.then(|| kit.hero_icon(build.hero_id, "md"))}
                <div class="dl-build__who">
                    <h3 class="dl-build__name">{build.name}</h3>
                    <p class="dl-build__meta">
                        {show_hero.then(|| view! { <span>{kit.hero_name(build.hero_id)}</span> })}
                        {weekly}
                        {ever}
                        <span>{with_when(updated, build.updated_at, "ago")}</span>
                    </p>
                </div>
                <button
                    type="button"
                    class="dl-btn dl-btn--quiet dl-btn--sm dl-build__id"
                    aria-label=copy
                    data-dl-copy=id
                    data-copied=t.s("build-copied", "Build id copied")
                    data-failed=t.with("build-copy-failed", "Could not copy. The id is {{id}}.", &[("id", &id)]).into_owned()
                >
                    {t.with("build-id", "ID {{id}}", &[("id", &id)]).into_owned()}
                </button>
            </header>
            {build.description.map(|said| view! { <p class="dl-build__desc">{said}</p> })}
            <ol class="dl-build__phases">{listed}</ol>
            {fold}
        </article>
    }
}

fn member_row(kit: &Kit, build: MemberBuild) -> impl IntoView + use<> {
    let t = use_t("deadlock");
    let items = (!build.items.is_empty()).then(|| {
        let icons = build.items.iter().map(|id| view! { <li>{kit.item_icon(*id, None, "sm")}</li> }).collect_view();
        view! {
            <ul class="dl-build__items dl-mbrow__items" aria-label=t.s("mb-first-items", "First items")>{icons}</ul>
        }
    });
    view! {
        <li class="dl-panel dl-mbrow">
            {kit.hero_icon(build.hero_id, "md")}
            <div class="dl-mbrow__body">
                <h3 class="dl-mbrow__name">
                    <a href=format!("/deadlock/b/{}", segment(&build.slug))>{build.name}</a>
                </h3>
                <p class="dl-build__meta">
                    <span>{kit.hero_name(build.hero_id)}</span>
                    <span>{t.with("mb-by", "by {{name}}", &[("name", &build.owner_name)]).into_owned()}</span>
                    <span>{t.count("mb-saves", "{{count}} save", "{{count}} saves", build.save_count).into_owned()}</span>
                    <span>{with_when(t.s("build-updated", "Updated {{when}}"), build.updated_at, "ago")}</span>
                    {build.removed.then(|| {
                        view! {
                            <span class="dl-mbrow__removed">{t.s("mb-removed-short", "Removed by a moderator")}</span>
                        }
                    })}
                </p>
            </div>
            {items}
        </li>
    }
}
