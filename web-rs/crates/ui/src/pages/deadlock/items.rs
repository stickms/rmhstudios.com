//! `/deadlock/items` (`features/deadlock/ui/ItemsPage.tsx`), and the item table a hero's page has too.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Filters, Kit, Scope, asking, filter_bar, hero_select, kit, page, scope_line, search_number};
use crate::address::Address;
use crate::i18n::use_t;
use crate::pages::{Answers, Drawn};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Board {
    #[serde(flatten)]
    scope: Scope,
    base_win_rate: f64,
    items: Vec<Row>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    item_id: u64,
    games: f64,
    win_rate: f64,
    pick_rate: f64,
    buy_minute: f64,
}

pub fn asks(address: &Address) -> Vec<String> {
    let hero = search_number(address, "hero").map(|hero| format!("&hero={hero}")).unwrap_or_default();
    asking([format!("/api/deadlock/items?{}{hero}", Filters::of(address).query())])
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let kit = kit(answers, 2)?;
    let board: Board = answers.found(1)?;
    let t = use_t("deadlock");
    let hero = search_number(address, "hero");
    let base = hero.map(|hero| {
        let said = t.with(
            "items-base",
            "{{hero}} wins {{rate}} of games here; each item’s bar reads against that.",
            &[("hero", &kit.hero_name(hero)), ("rate", &kit.f.pct(board.base_win_rate, 1))],
        );
        view! { <p class="dl-scope">{said.into_owned()}</p> }
    });
    let pick = t.s("items-pick-hero", "Pick a hero to see their items against their own win rate.");
    let body = view! {
        <h1 class="dl-title">{t.s("items-page-title", "Items")}</h1>
        <p class="dl-lede">{pick}</p>
        {filter_bar(&kit, address)}
        <div class="dl-form-row dl-meta-hero">
            {hero_select(&kit, address, "dl-items-hero", t.s("items-hero", "Hero"), hero, t.s("items-hero-all", "Every hero"))}
        </div>
        {scope_line(&kit, &board.scope)}
        {base}
        {table(&kit, board.items, board.base_win_rate, 40)}
    };
    page(&kit, address, body)
}

/// `ItemTable`: the `cap` most picked, with every other row there and hidden until asked for.
pub fn table(kit: &Kit, mut rows: Vec<Row>, base: f64, cap: usize) -> impl IntoView + use<> {
    let (t, f) = (use_t("deadlock"), &kit.f);
    rows.sort_by(|a, b| b.pick_rate.total_cmp(&a.pick_rate));
    let count = rows.len();
    let slots = [
        ("all", t.s("slot-all", "All")),
        ("weapon", t.s("slot-weapon", "Weapon")),
        ("vitality", t.s("slot-vitality", "Vitality")),
        ("spirit", t.s("slot-spirit", "Spirit")),
    ]
    .into_iter()
    .enumerate()
    .map(|(at, (slot, name))| {
        view! {
            <button type="button" class="dl-chip" aria-pressed={if at == 0 { "true" } else { "false" }} data-dl-slot=slot>
                {name}
            </button>
        }
    })
    .collect_view();
    let heads = [
        ("pickRate", t.s("col-pickrate", "Pick %")),
        ("winRate", t.s("col-winrate", "Win %")),
        ("buyMinute", t.s("col-bought", "Bought at")),
        ("games", t.s("col-games", "Games")),
    ]
    .into_iter()
    .enumerate()
    .map(|(at, (key, label))| {
        view! {
            <th scope="col" aria-sort=(at == 0).then_some("descending")>
                <button
                    type="button"
                    class="dl-sort"
                    aria-pressed={if at == 0 { "true" } else { "false" }}
                    data-dl-sort=key
                    data-dl-up=(key == "buyMinute").then_some("")
                >
                    {label}
                </button>
            </th>
        }
    })
    .collect_view();
    let body = rows
        .into_iter()
        .enumerate()
        .map(|(at, i)| {
            let item = kit.assets.items.get(&i.item_id);
            let by = format!("{},{},{},{}", i.pick_rate, i.win_rate, i.buy_minute, i.games);
            let minute = t.with("minute-mark", "{{m}} min", &[("m", &f.int(i.buy_minute))]).into_owned();
            view! {
                <tr data-dl-row=by data-slot=item.and_then(|item| item.slot.clone()) hidden={at >= cap}>
                    <td>
                        <span class="dl-who">
                            {kit.item_icon(i.item_id, None, "sm")}
                            <span>{item.map(|item| item.name.clone())}</span>
                        </span>
                    </td>
                    <td class="dl-num">{f.pct(i.pick_rate, 1)}</td>
                    <td class="dl-num">{kit.win_rate(i.win_rate, i.games, base)}</td>
                    <td class="dl-num">{minute}</td>
                    <td class="dl-num">{f.compact(i.games)}</td>
                    <td class="dl-num dl-muted">
                        {item.and_then(|item| item.cost).map_or_else(|| "-".to_owned(), |cost| f.int(cost))}
                    </td>
                </tr>
            }
        })
        .collect_view();
    // The button's two words. The browser hides it when the chosen kind has no more than the cap.
    let fewer = t.with("items-fewer", "Show the top {{n}}", &[("n", &cap)]).into_owned();
    let all = t.s("items-all", "Show all {{n}} items");
    let first = all.replace("{{n}}", &count.to_string());
    let more = (count > cap).then(|| {
        view! {
            <button
                type="button"
                class="dl-btn dl-btn--quiet dl-more"
                aria-expanded="false"
                data-dl-all=all
                data-dl-fewer=fewer
            >
                {first}
            </button>
        }
    });
    view! {
        <div data-dl-table="" data-dl-cap=cap>
            <div class="dl-chips" role="group" aria-label=t.s("slot-label", "Item kind")>{slots}</div>
            <div class="dl-table-wrap">
                <table class="dl-table dl-table--meta">
                    <caption class="dl-visually-hidden">{t.s("items-caption", "Items, sorted by the chosen column.")}</caption>
                    <thead>
                        <tr>
                            <th scope="col">{t.s("col-item", "Item")}</th>
                            {heads}
                            <th scope="col">{t.s("col-cost", "Cost")}</th>
                        </tr>
                    </thead>
                    <tbody>{body}</tbody>
                </table>
            </div>
            {more}
        </div>
    }
}
