//! `/deadlock/heroes/:heroId` (`features/deadlock/ui/HeroPage.tsx`).

use leptos::prelude::*;
use serde::Deserialize;

use super::{Filters, Kit, Scope, asking, builds, filter_bar, headed, items, kit, scope_line};
use crate::address::{Address, href, segment};
use crate::i18n::use_t;
use crate::pages::{Answers, Drawn};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Detail {
    #[serde(flatten)]
    scope: Scope,
    hero: Option<Figures>,
    win_rank: Option<u32>,
    hero_count: u32,
    good_against: Vec<Matchup>,
    bad_against: Vec<Matchup>,
    best_with: Vec<Matchup>,
    items: Vec<items::Row>,
    abilities: Vec<Ability>,
    ability_paths: Vec<Path>,
    changes: Vec<Change>,
    stack: Vec<OnHero>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Figures {
    games: f64,
    win_rate: f64,
    pick_rate: f64,
    kills: f64,
    deaths: f64,
    assists: f64,
    kda: f64,
    souls: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Matchup {
    hero_id: u32,
    games: f64,
    win_rate: f64,
}

#[derive(Deserialize)]
struct Ability {
    id: u64,
    name: String,
    image: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Path {
    order: Vec<u64>,
    games: f64,
    win_rate: f64,
}

#[derive(Deserialize)]
struct Change {
    title: String,
    date: f64,
    lines: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OnHero {
    account_id: u32,
    name: String,
    games: u32,
    wins: u32,
}

/// An id as the endpoint takes one.
fn id(address: &Address) -> Option<u32> {
    let id = address.param("heroId");
    ((1..=6).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())).then(|| id.parse().ok()).flatten()
}

pub fn asks(address: &Address) -> Vec<String> {
    let id = id(address).unwrap_or(0);
    asking([
        format!("/api/deadlock/heroes/{id}?{}", Filters::of(address).query()),
        format!("/api/deadlock/builds?hero={id}&sort=weekly&lang=English"),
    ])
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let kit = kit(answers, 3)?;
    let hero = id(address)?;
    let detail: Detail = answers.found(1)?;
    // This week's builds are read apart from the figures, and a page without them is whole.
    let popular: Vec<builds::Build> = answers
        .found::<serde_json::Value>(2)
        .and_then(|mut page| serde_json::from_value(page["builds"].take()).ok())
        .unwrap_or_default();
    // Only English builds were asked for (`builds::right_language`); the hero's page names no language.
    if !popular.is_empty() && builds::language_of(crate::i18n::Locale::current().code) != "English" {
        return None;
    }
    let t = use_t("deadlock");
    let known = kit.assets.heroes.get(&hero);
    let name = known.map(|known| known.name.clone());
    let filters = Filters::of(address);
    let art = known.and_then(|known| known.card.clone()).map(|card| {
        view! {
            <span class="dl-portrait dl-hero-head__art" aria-hidden="true">
                <img src=card alt="" width="120" height="194" decoding="async" />
            </span>
        }
    });
    let back = href("/deadlock/heroes", &[("rank", (filters.rank != "all").then_some(filters.rank))]);
    let body = view! {
        <div class="dl-hero-head">
            {art}
            <div>
                <h1 class="dl-title">{name.clone().unwrap_or_else(|| t.s("hero-page-unknown", "Hero").to_owned())}</h1>
                <p class="dl-lede">
                    <a href=back>{t.s("hero-page-back", "Every hero")}</a>
                </p>
            </div>
        </div>
        {filter_bar(&kit, address)}
        {scope_line(&kit, &detail.scope)}
        {figures(&kit, &detail)}
        {matchups(&kit, filters, &detail)}
        {abilities(&kit, detail.abilities, detail.ability_paths)}
        {(!detail.items.is_empty()).then(|| {
            let base = detail.hero.as_ref().map_or(0.5, |h| h.win_rate);
            view! {
                <section class="dl-section" aria-labelledby="dl-hero-items">
                    <h2 class="dl-h2" id="dl-hero-items">
                        {t.s("hero-items-title", "Items")}
                        <small>{t.s("hero-items-sub", "Win rates against the hero’s own")}</small>
                    </h2>
                    {items::table(&kit, detail.items.clone(), base, 12)}
                </section>
            }
        })}
        {builds_section(&kit, hero, popular)}
        {changes(&kit, hero, detail.changes)}
        {stack(&kit, hero, detail.stack)}
    };
    let title = format!("{} | RMH Deadlock", name.as_deref().unwrap_or("Hero"));
    let description = format!(
        "{} in Deadlock: win rate, matchups, items, ability order and builds.",
        name.as_deref().unwrap_or("A hero")
    );
    headed(&kit, address, body, title, description, None)
}

fn figures(kit: &Kit, detail: &Detail) -> impl IntoView + use<> {
    let (t, f) = (use_t("deadlock"), &kit.f);
    let Some(h) = &detail.hero else {
        return view! { <p class="dl-panel dl-muted">{t.s("hero-no-games", "No games on this hero in this rank and window.")}</p> }
            .into_any();
    };
    let figure = |label: &'static str, value: String, sub: Option<String>, tone: Option<&str>| {
        let class = tone.map_or_else(|| "dl-figure".to_owned(), |tone| format!("dl-figure dl-figure--{tone}"));
        view! {
            <div class=class>
                <dt class="dl-label">{label}</dt>
                <dd class="dl-figure__value">{value}</dd>
                {sub.map(|sub| view! { <dd class="dl-figure__sub">{sub}</dd> })}
            </div>
        }
    };
    let rank = detail.win_rank.filter(|rank| *rank > 0).map(|rank| {
        t.with("hero-rank-of", "{{n}} of {{of}} heroes", &[("n", &rank), ("of", &detail.hero_count)]).into_owned()
    });
    let kda = format!("{} / {} / {}", f.dec(h.kills, 1), f.dec(h.deaths, 1), f.dec(h.assists, 1));
    view! {
        <dl class="dl-figures" aria-label=t.s("hero-figures", "Across the game")>
            {figure(t.s("fig-winrate", "Win rate"), f.pct(h.win_rate, 1), rank, Some("lead"))}
            {figure(t.s("fig-pickrate", "Pick rate"), f.pct(h.pick_rate, 1), None, None)}
            {figure(t.s("fig-kda", "KDA"), f.dec(h.kda, 2), Some(kda), None)}
            {figure(t.s("fig-souls-game", "Souls a game"), f.compact(h.souls), None, Some("souls"))}
            {figure(t.s("fig-games", "Games"), f.compact(h.games), None, None)}
        </dl>
    }
    .into_any()
}

fn matchups(kit: &Kit, filters: Filters, detail: &Detail) -> impl IntoView + use<> {
    let t = use_t("deadlock");
    let list = |title: &'static str, hint: &'static str, list: &[Matchup]| {
        let body = if list.is_empty() {
            view! { <p class="dl-muted">{t.s("matchups-none", "Too few games to say.")}</p> }.into_any()
        } else {
            let rows = list
                .iter()
                .map(|m| {
                    let to = filters.at(&format!("/deadlock/heroes/{}", m.hero_id));
                    let games = t.with("n-games", "{{n}} games", &[("n", &kit.f.compact(m.games))]).into_owned();
                    view! {
                        <li>
                            <a class="dl-who" href=to>{kit.hero_icon(m.hero_id, "sm")} {kit.hero_name(m.hero_id)}</a>
                            <span class="dl-num dl-muted">{games}</span>
                            <span class="dl-num">{kit.win_rate(m.win_rate, m.games, 0.5)}</span>
                        </li>
                    }
                })
                .collect_view();
            view! { <ol class="dl-matchups">{rows}</ol> }.into_any()
        };
        view! {
            <div class="dl-panel">
                <h3 class="dl-matchups__title">{title}</h3>
                <p class="dl-visually-hidden">{hint}</p>
                {body}
            </div>
        }
    };
    view! {
        <section class="dl-section" aria-labelledby="dl-matchups">
            <h2 class="dl-h2" id="dl-matchups">
                {t.s("matchups-title", "Matchups")}
                <small>{t.s("matchups-sub", "Win rate in games with both heroes")}</small>
            </h2>
            <div class="dl-grid dl-grid--three">
                {list(t.s("matchups-good", "Beats"), t.s("matchups-good-hint", "Wins most often against"), &detail.good_against)}
                {list(t.s("matchups-bad", "Struggles against"), t.s("matchups-bad-hint", "Wins least often against"), &detail.bad_against)}
                {list(t.s("matchups-with", "Best with"), t.s("matchups-with-hint", "Wins most often beside"), &detail.best_with)}
            </div>
        </section>
    }
}

/// The most played ability paths as grids, one shown at a time (`browser/deadlock.rs`).
fn abilities(kit: &Kit, abilities: Vec<Ability>, paths: Vec<Path>) -> impl IntoView + use<> {
    let (t, f) = (use_t("deadlock"), &kit.f);
    if paths.is_empty() || abilities.is_empty() {
        return None;
    }
    let chips = (paths.len() > 1).then(|| {
        let chips = paths
            .iter()
            .enumerate()
            .map(|(at, p)| {
                let said = t.with(
                    "abilities-path",
                    "Path {{n}}, {{games}} games, {{rate}} won",
                    &[("n", &(at + 1)), ("games", &f.compact(p.games)), ("rate", &f.pct(p.win_rate, 1))],
                );
                view! {
                    <button type="button" class="dl-chip" aria-pressed={if at == 0 { "true" } else { "false" }} data-dl-path=at>
                        {said.into_owned()}
                    </button>
                }
            })
            .collect_view();
        view! { <div class="dl-chips" role="group" aria-label=t.s("abilities-paths", "Ability paths")>{chips}</div> }
    });
    let points = paths[0].order.len();
    let tables = paths
        .iter()
        .enumerate()
        .map(|(at, path)| {
            let caption = t.with(
                "abilities-caption",
                "Which ability each point goes into, in order, over {{games}} games with {{rate}} won.",
                &[("games", &f.int(path.games)), ("rate", &f.pct(path.win_rate, 1))],
            );
            let numbers = (1..=path.order.len())
                .map(|n| view! { <th scope="col" class="dl-abilities__n">{n}</th> })
                .collect_view();
            let rows = abilities
                .iter()
                .map(|a| {
                    let cells = path
                        .order
                        .iter()
                        .enumerate()
                        .map(|(i, id)| {
                            let on = *id == a.id;
                            view! { <td class=on.then_some("dl-abilities__on")>{on.then_some(i + 1)}</td> }
                        })
                        .collect_view();
                    let image = a.image.clone().map(|src| {
                        view! { <img class="dl-ability-icon" src=src alt="" loading="lazy" decoding="async" /> }
                    });
                    view! {
                        <tr>
                            <th scope="row"><span class="dl-who">{image} {a.name.clone()}</span></th>
                            {cells}
                        </tr>
                    }
                })
                .collect_view();
            view! {
                <div class="dl-table-wrap" hidden={at > 0} data-dl-grid=at>
                    <table class="dl-table dl-abilities">
                        <caption class="dl-visually-hidden">{caption.into_owned()}</caption>
                        <thead>
                            <tr>
                                <th scope="col">{t.s("col-ability", "Ability")}</th>
                                {numbers}
                            </tr>
                        </thead>
                        <tbody>{rows}</tbody>
                    </table>
                </div>
            }
        })
        .collect_view();
    let sub = t.with("abilities-sub", "The first {{n}} points, as the most played paths spend them", &[("n", &points)]);
    Some(view! {
        <section class="dl-section" aria-labelledby="dl-abilities" data-dl-paths="">
            <h2 class="dl-h2" id="dl-abilities">
                {t.s("abilities-title", "Ability order")}
                <small>{sub.into_owned()}</small>
            </h2>
            {chips}
            {tables}
        </section>
    })
}

fn builds_section(kit: &Kit, hero: u32, popular: Vec<builds::Build>) -> impl IntoView + use<> {
    let t = use_t("deadlock");
    (!popular.is_empty()).then(|| {
        let every = t.with("hero-builds-all", "Every {{hero}} build", &[("hero", &kit.hero_name(hero))]).into_owned();
        let cards = popular.into_iter().take(4).map(|build| builds::card(kit, build, false)).collect_view();
        view! {
            <section class="dl-section" aria-labelledby="dl-hero-builds">
                <h2 class="dl-h2" id="dl-hero-builds">
                    {t.s("hero-builds-title", "Popular builds")}
                    <a class="dl-h2__link" href=format!("/deadlock/builds?hero={hero}")>{every}</a>
                </h2>
                <div class="dl-builds dl-builds--two">{cards}</div>
            </section>
        }
    })
}

fn changes(kit: &Kit, hero: u32, changes: Vec<Change>) -> impl IntoView + use<> {
    let t = use_t("deadlock");
    (!changes.is_empty()).then(|| {
        let notes = format!("/deadlock/patches?q={}", segment(&kit.hero_name(hero)));
        let list = changes
            .into_iter()
            .map(|c| {
                let lines = c.lines.into_iter().map(|line| view! { <li>{line}</li> }).collect_view();
                view! {
                    <li class="dl-panel">
                        <h3 class="dl-changes__title">
                            {c.title} " " <span class="dl-muted">{super::when(c.date, "date")}</span>
                        </h3>
                        <ul>{lines}</ul>
                    </li>
                }
            })
            .collect_view();
        view! {
            <section class="dl-section" aria-labelledby="dl-hero-changes">
                <h2 class="dl-h2" id="dl-hero-changes">
                    {t.s("hero-changes-title", "Recent changes")}
                    <a class="dl-h2__link" href=notes>{t.s("hero-changes-all", "Patch notes")}</a>
                </h2>
                <ol class="dl-changes">{list}</ol>
            </section>
        }
    })
}

fn stack(kit: &Kit, hero: u32, stack: Vec<OnHero>) -> impl IntoView + use<> {
    let t = use_t("deadlock");
    (!stack.is_empty()).then(|| {
        let title = t.with("hero-stack-title", "The stack on {{hero}}", &[("hero", &kit.hero_name(hero))]).into_owned();
        let rows = stack
            .into_iter()
            .map(|m| {
                let games = t.with("n-games", "{{n}} games", &[("n", &m.games)]).into_owned();
                let rate = if m.games > 0 { f64::from(m.wins) / f64::from(m.games) } else { 0.0 };
                view! {
                    <li>
                        <a class="dl-who" href=format!("/deadlock/player/{}", m.account_id)>{m.name}</a>
                        <span class="dl-num dl-muted">{games}</span>
                        <span class="dl-num">
                            <span class={if m.wins * 2 >= m.games { "dl-win" } else { "dl-loss" }}>{kit.f.pct(rate, 0)}</span>
                        </span>
                    </li>
                }
            })
            .collect_view();
        view! {
            <section class="dl-section" aria-labelledby="dl-hero-stack">
                <h2 class="dl-h2" id="dl-hero-stack">
                    {title}
                    <small>{t.s("hero-stack-sub", "Matchmade games, all time")}</small>
                </h2>
                <ul class="dl-matchups dl-matchups--stack">{rows}</ul>
            </section>
        }
    })
}
