//! `/deadlock/heroes` (`features/deadlock/ui/HeroesPage.tsx`).

use leptos::prelude::*;
use serde::Deserialize;

use super::{Filters, Kit, Scope, asking, filter_bar, kit, page, scope_line};
use crate::address::Address;
use crate::i18n::use_t;
use crate::pages::{Answers, Drawn};

#[derive(Deserialize)]
struct Board {
    #[serde(flatten)]
    scope: Scope,
    heroes: Vec<Row>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    hero_id: u32,
    games: f64,
    win_rate: f64,
    pick_rate: f64,
    kills: f64,
    deaths: f64,
    assists: f64,
    kda: f64,
    souls: f64,
    damage: f64,
}

pub fn asks(address: &Address) -> Vec<String> {
    asking([format!("/api/deadlock/heroes?{}", Filters::of(address).query())])
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let kit = kit(answers, 2)?;
    let board: Board = answers.found(1)?;
    let t = use_t("deadlock");
    let body = view! {
        <h1 class="dl-title">{t.s("heroes-page-title", "Heroes")}</h1>
        <p class="dl-lede">{t.s("heroes-scope", "Every hero across Deadlock, not just on the stack.")}</p>
        {filter_bar(&kit, address)}
        {scope_line(&kit, &board.scope)}
        {table(&kit, Filters::of(address), board.heroes)}
    };
    page(&kit, address, body)
}

fn table(kit: &Kit, filters: Filters, mut rows: Vec<Row>) -> impl IntoView + use<> {
    let (t, f) = (use_t("deadlock"), &kit.f);
    rows.sort_by(|a, b| b.win_rate.total_cmp(&a.win_rate));
    let columns = [
        ("winRate", t.s("col-winrate", "Win %")),
        ("pickRate", t.s("col-pickrate", "Pick %")),
        ("kda", t.s("col-kda", "KDA")),
        ("souls", t.s("col-souls-game", "Souls")),
        ("damage", t.s("col-dmg-game", "Damage")),
        ("games", t.s("col-games", "Games")),
    ];
    let heads = columns
        .into_iter()
        .enumerate()
        .map(|(at, (key, label))| {
            view! {
                <th scope="col" aria-sort=(at == 0).then_some("descending")>
                    <button type="button" class="dl-sort" aria-pressed={if at == 0 { "true" } else { "false" }} data-dl-sort=key>
                        {label}
                    </button>
                </th>
            }
        })
        .collect_view();
    let rows = rows
        .into_iter()
        .map(|h| {
            // What a press on a column sorts by, in the columns' order.
            let by = format!("{},{},{},{},{},{}", h.win_rate, h.pick_rate, h.kda, h.souls, h.damage, h.games);
            let to = filters.at(&format!("/deadlock/heroes/{}", h.hero_id));
            view! {
                <tr data-dl-row=by>
                    <td>
                        <a class="dl-who" href=to>{kit.hero_icon(h.hero_id, "sm")} {kit.hero_name(h.hero_id)}</a>
                    </td>
                    <td class="dl-num">{kit.win_rate(h.win_rate, h.games, 0.5)}</td>
                    <td class="dl-num">{f.pct(h.pick_rate, 1)}</td>
                    <td class="dl-num">{f.dec(h.kda, 2)}</td>
                    <td class="dl-num">{f.compact(h.souls)}</td>
                    <td class="dl-num">{f.compact(h.damage)}</td>
                    <td class="dl-num">{f.compact(h.games)}</td>
                    <td class="dl-num dl-muted">
                        {format!("{} / {} / {}", f.dec(h.kills, 1), f.dec(h.deaths, 1), f.dec(h.assists, 1))}
                    </td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <div class="dl-table-wrap" data-dl-table="">
            <table class="dl-table dl-table--meta">
                <caption class="dl-visually-hidden">
                    {t.s("heroes-meta-caption", "Every hero, sorted by the chosen column. Souls and damage are per game.")}
                </caption>
                <thead>
                    <tr>
                        <th scope="col">{t.s("col-hero", "Hero")}</th>
                        {heads}
                        <th scope="col">{t.s("col-kda-avg", "K / D / A")}</th>
                    </tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
        </div>
    }
}
