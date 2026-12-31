//! RMH Deadlock (`features/deadlock/ui`): the tracker's own frame and what its pages share. The markup carries the React
//! pages' classes, so `deadlock.css` styles both; the build links that sheet and Valve's faces to these addresses
//! (`scripts/web-rs/bridge.ts`). Filters are forms that ask for the page again, so each one works before any script;
//! sorting, filtering a table and showing more are `browser/deadlock.rs`.
//!
//! `/deadlock` itself, a player's record and the pages a member writes on are still React's (docs/web-rs.md).

pub mod board;
pub mod builds;
pub mod hero;
pub mod heroes;
pub mod items;
pub mod leaderboard;
pub mod patches;
pub mod roster;

use std::collections::HashMap;

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, Image, drawn};
use crate::address::{Address, href};
use crate::calc::deadlock::Numbers;
use crate::dates::{Day, Moment};
use crate::i18n::{Locale, T, use_t};
use crate::viewer::Viewer;

const ASSETS: &str = "/api/deadlock/assets";

/// What every page of the tracker asks for first, and then what is its own.
fn asking(more: impl IntoIterator<Item = String>) -> Vec<String> {
    std::iter::once(ASSETS.to_owned()).chain(more).collect()
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Assets {
    heroes: HashMap<u32, Hero>,
    ranks: Vec<Rank>,
    items: HashMap<u64, Item>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Hero {
    id: u32,
    name: String,
    small: Option<String>,
    card: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Rank {
    tier: i64,
    name: String,
    images: Vec<Option<String>>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Item {
    name: String,
    image: Option<String>,
    slot: Option<String>,
    cost: Option<f64>,
}

/// What the build knows (`scripts/web-rs/deadlock.ts`).
#[derive(Deserialize)]
struct Built {
    card: String,
    #[serde(default)]
    fonts: Vec<String>,
    numbers: HashMap<String, Numbers>,
}

/// What a page is drawn with: the game's assets, the reader's numbers and words.
pub struct Kit {
    pub assets: Assets,
    pub f: Numbers,
    pub t: T,
    /// The version of the tracker's own share cards.
    card: String,
    /// Valve's two faces.
    fonts: Vec<String>,
}

/// The kit of a page whose first ask is the assets, and whose build list comes after its `asks` answers.
pub fn kit(answers: &Answers, asks: usize) -> Option<Kit> {
    let assets = answers.found(0)?;
    let mut built: Built = answers.found(asks)?;
    let code = Locale::current().code;
    let f = built.numbers.remove(code).or_else(|| built.numbers.remove("en")).unwrap_or_default();
    Some(Kit { assets, f, t: use_t("deadlock"), card: built.card, fonts: built.fonts })
}

impl Kit {
    pub fn hero_name(&self, id: u32) -> String {
        match self.assets.heroes.get(&id) {
            Some(hero) => hero.name.clone(),
            None => self.t.with("hero-unknown", "Hero {{id}}", &[("id", &id)]).into_owned(),
        }
    }

    /// `HeroIcon`; `size` is `sm`, `md` or `lg`.
    pub fn hero_icon(&self, id: u32, size: &str) -> impl IntoView + use<> {
        let class = if size == "md" { "dl-hero-icon".to_owned() } else { format!("dl-hero-icon dl-hero-icon--{size}") };
        match self.assets.heroes.get(&id).and_then(|hero| Some((hero.small.clone()?, hero.name.clone()))) {
            Some((src, name)) => {
                view! { <img class=class src=src alt=name.clone() title=name loading="lazy" decoding="async" /> }
                    .into_any()
            }
            None => view! { <span class=class aria-hidden="true"></span> }.into_any(),
        }
    }

    /// Every hero, by name.
    pub fn heroes(&self) -> Vec<&Hero> {
        let mut heroes: Vec<&Hero> = self.assets.heroes.values().collect();
        heroes.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.id.cmp(&b.id)));
        heroes
    }

    pub fn item_name(&self, id: u64) -> String {
        match self.assets.items.get(&id).filter(|item| !item.name.is_empty()) {
            Some(item) => item.name.clone(),
            None => self.t.with("item-unknown", "Item {{id}}", &[("id", &id)]).into_owned(),
        }
    }

    /// `ItemIcon`.
    pub fn item_icon(&self, id: u64, note: Option<&str>, size: &str) -> impl IntoView + use<> {
        let item = self.assets.items.get(&id);
        let name = self.item_name(id);
        let slot = item.and_then(|item| item.slot.as_deref()).map(|slot| format!(" dl-item--{slot}"));
        let class = format!("dl-item dl-item--{size}{}", slot.unwrap_or_default());
        match item.and_then(|item| item.image.clone()) {
            Some(src) => {
                let label = match note.filter(|note| !note.is_empty()) {
                    Some(note) => format!("{name}: {note}"),
                    None => name,
                };
                view! { <img class=class src=src alt=label.clone() title=label loading="lazy" decoding="async" /> }
                    .into_any()
            }
            None => {
                let start: String = name.chars().take(2).collect();
                view! { <span class=format!("{class} dl-item--blank")>{start}</span> }.into_any()
            }
        }
    }

    /// `RankBadge`.
    pub fn rank_badge(&self, badge: Option<i64>) -> impl IntoView + use<> {
        let known = badge.filter(|badge| *badge != 0).and_then(|badge| {
            let rank = self.assets.ranks.iter().find(|rank| rank.tier == badge / 10)?;
            let sub = badge % 10;
            let name = if sub == 0 { rank.name.clone() } else { format!("{} {sub}", rank.name) };
            let image = rank.images.get(sub as usize).cloned().flatten();
            Some((name, image.or_else(|| rank.images.first().cloned().flatten())))
        });
        match known {
            Some((name, image)) => view! {
                <span class="dl-rank">
                    {image.map(|src| view! { <img src=src alt="" loading="lazy" decoding="async" /> })}
                    <span>{name}</span>
                </span>
            }
            .into_any(),
            None => view! { <span class="dl-rank dl-muted">{self.t.s("rank-none", "Unranked")}</span> }.into_any(),
        }
    }

    /// `WinRate`: the number, and a bar drawn out from the even line.
    pub fn win_rate(&self, rate: f64, games: f64, base: f64) -> impl IntoView + use<> {
        let delta = rate - base;
        let reach = (delta.abs() / 0.08).min(1.0) * 50.0;
        let up = delta >= 0.0;
        let side = if up { "inset-inline-start" } else { "inset-inline-end" };
        let bar = format!("{side}:50%;inline-size:{reach}%");
        let thin = (games < 1000.0).then(|| {
            let why = self.t.s("meta-thin", "Under a thousand games, so read it with care");
            view! { <abbr class="dl-thin" title=why>{self.t.s("meta-thin-mark", "few")}</abbr> }
        });
        view! {
            <span class="dl-wr">
                <span class={if up { "dl-win" } else { "dl-loss" }}>{self.f.pct(rate, 1)}</span>
                <span class="dl-wr__track" aria-hidden="true">
                    <i class={if up { "dl-wr__up" } else { "dl-wr__down" }} style=bar></i>
                </span>
                {thin}
            </span>
        }
    }
}

/// A Steam picture, or the name's initial when there is none or it fails to load (`browser/deadlock.rs`).
pub fn avatar(src: Option<&str>, name: &str, size: &str) -> impl IntoView + use<> {
    let class = if size == "md" { "dl-avatar".to_owned() } else { format!("dl-avatar dl-avatar--{size}") };
    let initial: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
    match src {
        Some(src) => view! {
            <img class=class src=src.to_owned() alt="" loading="lazy" decoding="async" data-dl-initial=initial />
        }
        .into_any(),
        None => {
            view! { <span class=format!("{class} dl-avatar--blank") aria-hidden="true">{initial}</span> }.into_any()
        }
    }
}

/// A moment, drawn as its UTC day until the browser writes it in the reader's zone and words (`browser/deadlock.rs`):
/// `date`, `time` for a day with its hour, or `ago`.
pub fn when(unix: f64, kind: &'static str) -> impl IntoView {
    let at = Moment::from_ms((unix * 1000.0) as i64);
    view! { <time datetime=at.iso() data-dl-when=kind>{at.day(Day::Medium)}</time> }
}

/// A sentence with one `{{when}}` in it, as markup: the words before it, the moment, the words after it.
pub fn with_when(sentence: &str, unix: f64, kind: &'static str) -> impl IntoView + use<> {
    let (before, after) = sentence.split_once("{{when}}").unwrap_or((sentence, ""));
    view! { {before.to_owned()} {when(unix, kind)} {after.to_owned()} }
}

pub fn mode_name(t: T, mode: i64) -> &'static str {
    match mode {
        4 => t.s("mode-ranked", "Ranked"),
        1 => t.s("mode-unranked", "Unranked"),
        2 => t.s("mode-private", "Private lobby"),
        3 => t.s("mode-bots", "Bots"),
        8 => t.s("mode-placement", "Placement"),
        7 => t.s("mode-labs", "Hero Labs"),
        _ => t.s("mode-other", "Other"),
    }
}

pub fn is_admin() -> bool {
    use_context::<StoredValue<Viewer>>()
        .is_some_and(|viewer| viewer.with_value(|viewer| viewer.user.as_ref().is_some_and(|user| user.is_admin)))
}

/// The keys a filtered page keeps in its address (`metaSearch`).
const SEARCH: [&str; 8] = ["rank", "window", "hero", "sort", "q", "region", "lang", "source"];

/// What the address asks for under one of them, cut as `metaSearch` cuts it.
pub fn search(address: &Address, name: &str) -> Option<String> {
    address.query(name).map(|value| value.chars().take(60).collect())
}

pub fn search_number(address: &Address, name: &str) -> Option<u32> {
    address.query(name)?.parse().ok().filter(|n| (1..=100_000).contains(n))
}

/// The hidden fields of a form that changes `name` and keeps the rest of the address, without `dropped`.
pub fn kept(address: &Address, name: &str, dropped: &[&str]) -> impl IntoView + use<> {
    SEARCH
        .iter()
        .filter(|key| **key != name && !dropped.contains(key))
        .filter_map(|key| Some((*key, search(address, key)?)))
        .map(|(key, value)| view! { <input type="hidden" name=key value=value /> })
        .collect_view()
}

/// A row of chips that choose `name`: a form, so that each is a real press. A choice of `None` is the default and leaves
/// the address clean.
pub fn chips(
    address: &Address,
    label: &str,
    name: &'static str,
    dropped: &[&str],
    choices: Vec<(Option<&'static str>, &str, bool)>,
) -> impl IntoView + use<> {
    let buttons = choices
        .into_iter()
        .map(|(value, text, pressed)| {
            view! {
                <button
                    type="submit"
                    class="dl-chip"
                    name=value.map(|_| name)
                    value=value
                    aria-pressed={if pressed { "true" } else { "false" }}
                >
                    {text.to_owned()}
                </button>
            }
        })
        .collect_view();
    view! {
        <form method="get" action=address.path.to_string()>
            {kept(address, name, dropped)}
            <div class="dl-chips" role="group" aria-label=label.to_owned()>{buttons}</div>
        </form>
    }
}

/// `HeroSelect`: choosing sends its form (`browser/deadlock.rs`).
pub fn hero_select(
    kit: &Kit,
    address: &Address,
    id: &'static str,
    label: &str,
    value: Option<u32>,
    all: &str,
) -> impl IntoView + use<> {
    let options = kit
        .heroes()
        .into_iter()
        .map(|hero| {
            view! { <option value=hero.id selected={value == Some(hero.id)}>{hero.name.clone()}</option> }
        })
        .collect_view();
    view! {
        <form method="get" action=address.path.to_string() style="display:contents">
            {kept(address, "hero", &[])}
            <div class="dl-field">
                <label class="dl-label" for=id>{label.to_owned()}</label>
                <select id=id name="hero" class="dl-select" data-dl-submit="">
                    <option value="">{all.to_owned()}</option>
                    {options}
                </select>
            </div>
            <noscript><button type="submit" class="dl-btn dl-btn--sm">{label.to_owned()}</button></noscript>
        </form>
    }
}

pub const RANKS: [&str; 4] = ["all", "emissary", "oracle", "ascendant"];
pub const WINDOWS: [&str; 3] = ["patch", "week", "month"];

/// The rank bracket and window the address asks for (`metaFilters`).
#[derive(Clone, Copy)]
pub struct Filters {
    pub rank: &'static str,
    pub window: &'static str,
}

impl Filters {
    pub fn of(address: &Address) -> Self {
        let one = |name, of: &[&'static str]| {
            of.iter().find(|value| address.query(name) == Some(**value)).copied().unwrap_or(of[0])
        };
        Filters { rank: one("rank", &RANKS), window: one("window", &WINDOWS) }
    }

    pub fn query(self) -> String {
        format!("rank={}&window={}", self.rank, self.window)
    }

    /// `path`, with this choice where it is not the default.
    pub fn at(self, path: &str) -> String {
        href(
            path,
            &[
                ("rank", (self.rank != "all").then_some(self.rank)),
                ("window", (self.window != "patch").then_some(self.window)),
            ],
        )
    }
}

/// `MetaFilterBar`.
pub fn filter_bar(kit: &Kit, address: &Address) -> impl IntoView + use<> {
    let (t, chosen) = (kit.t, Filters::of(address));
    let ranks = [
        t.s("meta-rank-all", "Every rank"),
        t.s("meta-rank-emissary", "Emissary and up"),
        t.s("meta-rank-oracle", "Oracle and up"),
        t.s("meta-rank-ascendant", "Ascendant and up"),
    ];
    let windows = [
        t.s("meta-window-patch", "Since the patch"),
        t.s("meta-window-week", "7 days"),
        t.s("meta-window-month", "30 days"),
    ];
    let choices = |values: &[&'static str], names: &[&'static str], on: &str| {
        values
            .iter()
            .zip(names)
            .enumerate()
            .map(|(at, (value, name))| ((at > 0).then_some(*value), *name, *value == on))
            .collect::<Vec<_>>()
    };
    view! {
        <div class="dl-meta-filters">
            {chips(address, t.s("meta-rank-label", "Rank of the match"), "rank", &[], choices(&RANKS, &ranks, chosen.rank))}
            {chips(address, t.s("meta-window-label", "Games from"), "window", &[], choices(&WINDOWS, &windows, chosen.window))}
        </div>
    }
}

/// What every game-wide page says about where its figures come from.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scope {
    since: f64,
    matches: f64,
}

pub fn scope_line(kit: &Kit, scope: &Scope) -> impl IntoView + use<> {
    let sentence = kit.t.with(
        "meta-scope",
        "Over {{matches}} matchmade 6v6 matches since {{date}}, every player in them counted.",
        &[("matches", &kit.f.compact(scope.matches)), ("date", &"{{when}}")],
    );
    view! { <p class="dl-scope">{with_when(&sentence, scope.since, "date")}</p> }
}

/// The tabs, in order.
const NAV: [(&str, &str, &str); 9] = [
    ("/deadlock", "nav-stack", "The Stack"),
    ("/deadlock/stack", "nav-members", "Members"),
    ("/deadlock/heroes", "nav-heroes", "Heroes"),
    ("/deadlock/items", "nav-items", "Items"),
    ("/deadlock/builds", "nav-builds", "Builds"),
    ("/deadlock/my-builds", "nav-my-builds", "My builds"),
    ("/deadlock/ask", "nav-ask", "Ask"),
    ("/deadlock/leaderboard", "nav-leaderboard", "Leaderboard"),
    ("/deadlock/patches", "nav-patches", "Patches"),
];

/// `DeadlockApp`: the header with the wordmark, the nav and the player lookup, and the footer that credits the data.
pub fn frame(kit: &Kit, address: &Address, body: AnyView) -> impl IntoView + use<> {
    let t = kit.t;
    let path: &str = &address.path;
    let under = |base: &str| path == base || path.strip_prefix(base).is_some_and(|rest| rest.starts_with('/'));
    let tabs = NAV
        .iter()
        .map(|(to, key, english)| {
            let current = match *to {
                "/deadlock" | "/deadlock/stack" => path == *to,
                _ => under(to),
            };
            view! { <a href=*to aria-current=current.then_some("page")>{t.s(key, english)}</a> }
        })
        .collect_view();
    // The card frame's two masks are beside the heroes' art, wherever the app says that is (the CDN in production).
    let art = kit
        .assets
        .heroes
        .values()
        .find_map(|hero| hero.card.as_deref()?.split_once("/heroes/").map(|(base, _)| base.to_owned()));
    let masks = art.map(|art| {
        format!(
            "--dl-frame-backer:url(\"{art}/frame/card-backer.webp\");--dl-frame-border:url(\"{art}/frame/card-border.webp\")"
        )
    });
    let home = t.s("home-label-rmhlock", "RMHLOCK, the stack");
    let fonts = kit
        .fonts
        .iter()
        .map(|font| view! { <link rel="preload" r#as="font" type="font/woff2" href=font.clone() crossorigin="anonymous" /> })
        .collect_view();
    view! {
        {fonts}
        <div class="app-theme dl-app" data-app-theme="dark" data-tier="app" data-fluid-press-scope="true">
            <div class="app-page dl-page" style=masks data-dl="">
                <a class="dl-skip" href="#main-content">{t.s("skip", "Skip to content")}</a>
                <header class="dl-header">
                    <div class="dl-wrap dl-header__row">
                        <a href="/deadlock" class="dl-mark" aria-label=home>
                            <span class="dl-mark__name">{t.s("wordmark", "RMHLOCK")}</span>
                        </a>
                        <div class="dl-header__end">{lookup_box(t)}</div>
                    </div>
                    <nav class="dl-wrap dl-nav" aria-label=t.s("nav-label", "Tracker")>{tabs}</nav>
                </header>
                <main id="main-content" class="dl-wrap dl-main">{body}</main>
                <footer class="dl-footer">
                    <div class="dl-wrap">
                        <p>
                            {t.s("footer-data", "Match data from the community Deadlock API, read every 15 minutes and kept by RMH Studios.")}
                            " "
                            <a href="https://deadlock-api.com" rel="noopener noreferrer" target="_blank">"deadlock-api.com"</a>
                        </p>
                        <p>{t.s("footer-valve", "Deadlock and its heroes, ranks and items belong to Valve. RMH Studios is not affiliated with Valve.")}</p>
                    </div>
                </footer>
            </div>
        </div>
    }
}

/// `LookupBox`, as far as it is markup; the looking up is `browser/deadlock.rs`, which reads its words from here.
fn lookup_box(t: T) -> impl IntoView {
    view! {
        <div
            class="dl-lookup"
            data-dl-lookup=""
            data-none=t.s("lookup-none", "No player by that name. Try their Steam profile link.")
            data-results=t.s("lookup-results", "Players found")
            data-stack=t.s("tag-stack", "RMH Stack")
            data-games=t.s("lookup-games", "{{n}} games in 30 days")
            data-account=t.s("lookup-id", "Account {{id}}")
        >
            <form role="search">
                <label class="dl-visually-hidden" for="dl-lookup-q">{t.s("lookup-label", "Look up a player")}</label>
                <input
                    id="dl-lookup-q"
                    class="dl-input"
                    type="search"
                    placeholder=t.s("lookup-placeholder", "Steam link, ID or name")
                    autocomplete="off"
                    spellcheck="false"
                />
            </form>
        </div>
    }
}

/// A page under the frame, its head as its React route writes it.
pub fn page(kit: &Kit, address: &Address, body: impl IntoView + 'static) -> Option<Drawn> {
    drawn(frame(kit, address, body.into_any()))
}

/// The same, with a head that depends on what it was drawn from. `card` is a share card of the tracker's own.
pub fn headed(
    kit: &Kit,
    address: &Address,
    body: impl IntoView + 'static,
    title: String,
    description: String,
    card: Option<(&str, &str, &str)>,
) -> Option<Drawn> {
    let image = card.map(|(kind, id, alt)| Image {
        url: format!("/api/og/{kind}/{id}?v={}", kit.card),
        size: Some((1200, 630)),
        alt: Some(alt.to_owned()),
    });
    let head = Head { title, description, path: address.path.to_string(), image, ..Head::default() };
    Some(page(kit, address, body)?.with_head(head))
}
