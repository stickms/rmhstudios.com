//! `/deadlock/leaderboard` (`features/deadlock/ui/LeaderboardPage.tsx`).

use std::collections::BTreeMap;

use leptos::prelude::*;
use serde::Deserialize;

use super::{Kit, asking, chips, hero_select, kit, page, search_number};
use crate::address::{Address, href};
use crate::i18n::use_t;
use crate::pages::{Answers, Drawn};

const REGIONS: [&str; 5] = ["NAmerica", "Europe", "Asia", "SAmerica", "Oceania"];
/// Rows shown at first, and added by a press.
const STEP: usize = 100;

#[derive(Deserialize)]
struct Board {
    entries: Vec<Entry>,
    ranks: Vec<Share>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    rank: u32,
    name: String,
    top_heroes: Vec<u32>,
    stack_account_id: Option<u32>,
    stack_name: Option<String>,
}

#[derive(Deserialize)]
struct Share {
    badge: i64,
    players: f64,
}

fn region(address: &Address) -> &'static str {
    REGIONS.into_iter().find(|region| address.query("region") == Some(*region)).unwrap_or(REGIONS[0])
}

pub fn asks(address: &Address) -> Vec<String> {
    let hero = search_number(address, "hero").map(|hero| format!("&hero={hero}")).unwrap_or_default();
    asking([format!("/api/deadlock/leaderboard?region={}{hero}", region(address))])
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let kit = kit(answers, 2)?;
    let board: Board = answers.found(1)?;
    let (t, f) = (use_t("deadlock"), &kit.f);
    let (region, hero) = (region(address), search_number(address, "hero"));
    let names = [
        t.s("region-na", "North America"),
        t.s("region-eu", "Europe"),
        t.s("region-asia", "Asia"),
        t.s("region-sa", "South America"),
        t.s("region-oce", "Oceania"),
    ];
    let region_name = REGIONS.iter().zip(names).find(|(of, _)| **of == region).map_or("", |(_, name)| name);
    let choices = REGIONS
        .iter()
        .zip(names)
        .enumerate()
        .map(|(at, (value, name))| ((at > 0).then_some(*value), name, *value == region))
        .collect();
    let on_stack: Vec<String> = board
        .entries
        .iter()
        .filter_map(|e| Some(format!("{} ({})", e.stack_name.as_ref()?, f.int(e.rank.into()))))
        .collect();
    let stack = if on_stack.is_empty() {
        t.s("leaderboard-no-stack", "No one on the stack is on this board yet.").to_owned()
    } else {
        let names = on_stack.join(", ");
        t.with("leaderboard-stack", "From the stack, {{names}} may be on this board.", &[("names", &names)])
            .into_owned()
    };
    let body = view! {
        <h1 class="dl-title">{t.s("leaderboard-page-title", "Leaderboard")}</h1>
        <p class="dl-lede">{t.s("leaderboard-rail", "A brass rail marks a player who may be on the stack.")}</p>
        <div class="dl-meta-filters">
            {chips(address, t.s("region-label", "Region"), "region", &[], choices)}
            <div class="dl-form-row">
                {hero_select(&kit, address, "dl-lb-hero", t.s("leaderboard-hero", "Hero"), hero, t.s("leaderboard-hero-all", "Every hero"))}
            </div>
        </div>
        <p class="dl-scope">{stack}</p>
        {spread(&kit, &board.ranks)}
        <h2 class="dl-h2 dl-section" id="dl-board">
            {t.s("leaderboard-board", "The board")}
            <small>{region_name}</small>
        </h2>
        <div data-dl-results="">{entries(&kit, address, board.entries, region_name, hero)}</div>
    };
    page(&kit, address, body)
}

fn entries(
    kit: &Kit,
    address: &Address,
    entries: Vec<Entry>,
    region: &str,
    hero: Option<u32>,
) -> impl IntoView + use<> {
    let (t, f) = (use_t("deadlock"), &kit.f);
    if entries.is_empty() {
        return view! {
            <div class="dl-panel dl-empty">
                <h2>{t.s("leaderboard-empty", "This board is empty")}</h2>
            </div>
        }
        .into_any();
    }
    let total = entries.len();
    let count = address.query("show").and_then(|n| n.parse().ok()).unwrap_or(STEP).clamp(STEP, total.max(STEP));
    let scope = hero.map_or_else(|| t.s("leaderboard-every", "every hero").to_owned(), |hero| kit.hero_name(hero));
    let caption = t.with(
        "leaderboard-caption",
        "{{region}} leaderboard, {{scope}}, best first.",
        &[("region", &region), ("scope", &scope)],
    );
    let rows = entries
        .into_iter()
        .take(count)
        .map(|e| {
            let player = match e.stack_account_id {
                Some(account) => {
                    let stack = e.stack_name.unwrap_or_default();
                    let tag = if stack.to_lowercase() == e.name.to_lowercase() {
                        t.s("tag-stack", "RMH Stack").to_owned()
                    } else {
                        t.with("leaderboard-maybe", "Maybe {{name}}", &[("name", &stack)]).into_owned()
                    };
                    view! {
                        <a class="dl-who" href=format!("/deadlock/player/{account}")>
                            {e.name}
                            <span class="dl-tag dl-tag--brass">{tag}</span>
                        </a>
                    }
                    .into_any()
                }
                None => view! { <span class="dl-who">{e.name}</span> }.into_any(),
            };
            let heroes = e.top_heroes.iter().map(|id| kit.hero_icon(*id, "sm")).collect_view();
            view! {
                <tr class=e.stack_account_id.map(|_| "dl-row--stack")>
                    <td class="dl-num">{f.int(e.rank.into())}</td>
                    <td class="dl-start">{player}</td>
                    <td class="dl-start"><span class="dl-heroes-inline">{heroes}</span></td>
                </tr>
            }
        })
        .collect_view();
    let more = (total > count).then(|| {
        let show = (count + STEP).to_string();
        let hero = hero.map(|hero| hero.to_string());
        let to = href(
            &address.path,
            &[("region", address.query("region")), ("hero", hero.as_deref()), ("show", Some(&show))],
        );
        let said = t.with(
            "leaderboard-more",
            "Show {{n}} more of {{total}}",
            &[("n", &STEP.min(total - count)), ("total", &f.int(total as f64))],
        );
        view! {
            <button type="button" class="dl-btn dl-btn--quiet dl-more" data-dl-swap=to>{said.into_owned()}</button>
        }
    });
    view! {
        <div class="dl-table-wrap">
            <table class="dl-table dl-table--meta">
                <caption class="dl-visually-hidden">{caption.into_owned()}</caption>
                <thead>
                    <tr>
                        <th scope="col">{t.s("col-rank-pos", "Place")}</th>
                        <th scope="col" class="dl-start">{t.s("col-player", "Player")}</th>
                        <th scope="col" class="dl-start">{t.s("col-top-heroes", "Top heroes")}</th>
                    </tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
        </div>
        {more}
    }
    .into_any()
}

/// Players per rank over the last 30 days, a bar per rank, Initiate up.
fn spread(kit: &Kit, shares: &[Share]) -> impl IntoView + use<> {
    let (t, f) = (use_t("deadlock"), &kit.f);
    if shares.is_empty() {
        return None;
    }
    let mut tiers = BTreeMap::new();
    for share in shares {
        *tiers.entry(share.badge / 10).or_insert(0.0) += share.players;
    }
    let total: f64 = tiers.values().sum();
    let max = tiers.values().fold(1.0_f64, |max, n| max.max(*n));
    let caption = t.with("spread-caption", "Share of {{n}} ranked players at each rank.", &[("n", &f.int(total))]);
    let rows = tiers
        .into_iter()
        .map(|(tier, n)| {
            let rank = kit.assets.ranks.iter().find(|rank| rank.tier == tier);
            let image = rank.and_then(|rank| rank.images.iter().take(2).find_map(Clone::clone));
            let name = rank.map_or_else(
                || t.with("rank-tier", "Rank {{n}}", &[("n", &tier)]).into_owned(),
                |rank| rank.name.clone(),
            );
            view! {
                <li class="dl-bars__row">
                    <span class="dl-bars__name dl-spread__name">
                        {image.map(|src| view! { <img src=src alt="" loading="lazy" decoding="async" /> })}
                        {name}
                    </span>
                    <span class="dl-bars__track" aria-hidden="true">
                        <i style=format!("inline-size:{}%", n / max * 100.0)></i>
                    </span>
                    <span class="dl-bars__value">{f.pct(n / total, 1)}</span>
                </li>
            }
        })
        .collect_view();
    Some(view! {
        <section class="dl-section" aria-labelledby="dl-rank-spread">
            <h2 class="dl-h2" id="dl-rank-spread">
                {t.s("spread-title", "Where players stand")}
                <small>{t.s("spread-sub", "Players by rank, last 30 days")}</small>
            </h2>
            <figure class="dl-bars">
                <figcaption class="dl-visually-hidden">{caption.into_owned()}</figcaption>
                <ol>{rows}</ol>
            </figure>
        </section>
    })
}
