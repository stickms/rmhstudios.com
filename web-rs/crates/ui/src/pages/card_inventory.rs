//! The inventory (`InventoryPage.tsx`, `GemsPanel.tsx`): a binder, the count of cards held set huge and each title's
//! set on a shelf of its own. And the player marketplace (`MarketplacePage.tsx`): a row of stalls, each price the
//! largest thing on it.

use leptos::prelude::*;
use serde::Deserialize;

use super::cards_common::{self as common, counted, primary};
use super::steam::{self, Frame, Sub};
use super::{Answers, Drawn, Head};
use crate::address::{Address, segment};
use crate::avatar;
use crate::calc::cards;
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::viewer::use_user;

const BUY_UNIT: i64 = 100;
const MAX_UNITS: i64 = 10;
const PACK_COST: i64 = 100;
const PACK_SIZE: i64 = 3;
const MAX_BADGE: i64 = 5;

/// GET /api/games/inventory.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Inventory {
    groups: Vec<Group>,
    total_cards: i64,
    gems: i64,
    coins: i64,
    pack_titles: Vec<PackTitle>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    game_id: String,
    title: String,
    hue: i64,
    cards: Vec<Stack>,
    badge_level: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stack {
    card_index: i64,
    foil: bool,
    count: i64,
}

#[derive(Deserialize)]
struct PackTitle {
    id: String,
    title: String,
}

pub fn inventory_asks(_: &Address) -> Vec<String> {
    vec!["/api/games/inventory".to_owned(), steam::SHELL_ASK.to_owned()]
}

fn gems_panel(t: T, data: &Inventory) -> AnyView {
    let options = (1..=MAX_UNITS)
        .map(|n| {
            let (gems, cost) = (n * BUY_UNIT, n * BUY_UNIT);
            let said = counted(t, "steam-gems-bought", "Bought {{n}} gem.", "Bought {{n}} gems.", gems);
            view! {
                <option value=n data-cost=cost data-said=said>
                    {t.with("steam-gems-option", "{{gems}} gems for {{coins}} coins", &[("gems", &gems), ("coins", &cost)])
                        .into_owned()}
                </option>
            }
        })
        .collect_view();
    let titles =
        data.pack_titles.iter().map(|p| view! { <option value=p.id.clone()>{p.title.clone()}</option> }).collect_view();
    let note = counted(
        t,
        "steam-gems-buy-note",
        "One coin per gem. You have {{n}} coin.",
        "One coin per gem. You have {{n}} coins.",
        data.coins,
    );
    view! {
        <section class="cx-gems" aria-labelledby="stm-gems-h">
            <h2 id="stm-gems-h" class="cx-h">{t.s("steam-gems", "Gems")}</h2>
            <p class="cx-figure cx-gemcount">{icon(Icon::Gem, "")} <b>{data.gems}</b></p>
            <form
                novalidate=""
                data-post="/api/games/gems/buy"
                data-int-field="units"
                data-coins=data.coins
                data-codes=common::gems_codes(t)
                data-fail=common::gems_fail(t)
            >
                <h3>{t.s("steam-gems-buy", "Buy gems")}</h3>
                <p class="mq-note">{note}</p>
                <label>
                    <span class="mq-sr">{t.s("steam-gems-units", "Hundreds of gems")}</span>
                    <select class="cx-field" name="units">{options}</select>
                </label>
                <button type="submit" data-slot="button" class=primary() disabled=data.coins < BUY_UNIT>
                    {t.s("steam-market-buy", "Buy")}
                </button>
            </form>
            <form
                novalidate=""
                data-post="/api/games/gems/pack"
                data-codes=common::gems_codes(t)
                data-fail=common::gems_fail(t)
                data-pack=t.s("steam-gems-opened", "Booster pack: {{cards}}")
                data-foil=t.s("steam-market-foil", "foil")
            >
                <h3>{t.s("steam-gems-pack", "Booster pack")}</h3>
                <p class="mq-note">
                    {t.with(
                        "steam-gems-pack-note",
                        "{{cost}} gems for {{n}} cards of a title you choose.",
                        &[("cost", &PACK_COST), ("n", &PACK_SIZE)],
                    )
                        .into_owned()}
                </p>
                <label>
                    <span class="mq-sr">{t.s("steam-gems-title", "Title")}</span>
                    <select class="cx-field" name="gameId">{titles}</select>
                </label>
                <button
                    type="submit"
                    data-slot="button"
                    class=primary()
                    disabled=data.gems < PACK_COST || data.pack_titles.is_empty()
                >
                    {t.s("steam-gems-open", "Open pack")}
                </button>
            </form>
        </section>
    }
    .into_any()
}

fn inventory_body(data: &Inventory) -> AnyView {
    let t = use_t("games-hub");
    let held = t.with("steam-inventory-total", "Cards held: {{n}}", &[("n", &data.total_cards)]).into_owned();
    let shelves = match data.groups.is_empty() {
        true => view! {
            <section class="cx-bare">
                <div class="cx-slots" aria-hidden="true">{(0..6).map(|_| view! { <i></i> }).collect_view()}</div>
                <p>{t.s("steam-inventory-empty", "No trading cards yet. Play a game for 30 minutes and a card will drop.")}</p>
                <a class="mq-text-btn" href=localized("/games")>{t.s("steam-back-to-library", "Back to the library")}</a>
            </section>
        }
        .into_any(),
        false => data
            .groups
            .iter()
            .enumerate()
            .map(|(g_at, g)| {
                let badge = match g.badge_level > 0 {
                    true => t
                        .with(
                            "steam-badge-level",
                            "Badge level {{level}} of {{max}}",
                            &[("level", &g.badge_level), ("max", &MAX_BADGE)],
                        )
                        .into_owned(),
                    false => t.s("steam-no-badge", "No badge yet").to_owned(),
                };
                let id = ["stm-inv-", &g.game_id].concat();
                let stacks = g
                    .cards
                    .iter()
                    .map(|c| {
                        let uid = format!("i{g_at}-{}{}", c.card_index, if c.foil { "f" } else { "" });
                        let art = cards::art(&g.game_id, &g.title, g.hue, c.card_index, c.foil, &uid);
                        view! {
                            <li class="cx-tile">
                                <span class="cx-face" inner_html=art></span>
                                {(c.count > 1).then(|| view! { <b class="cx-times">{format!("×{}", c.count)}</b> })}
                                {common::sell(&g.game_id, c.card_index, c.foil)}
                                {common::unpack(&g.game_id, c.card_index, c.foil)}
                            </li>
                        }
                    })
                    .collect_view();
                view! {
                    <section class="cx-shelf" aria-labelledby=id.clone()>
                        <h2 id=id.clone() class="cx-h">
                            <a href=localized(&["/games/", &segment(&g.game_id)].concat())>{g.title.clone()}</a>
                            <span class="cx-count">{badge}</span>
                        </h2>
                        <ul class="cx-wall">{stacks}</ul>
                    </section>
                }
            })
            .collect_view()
            .into_any(),
    };
    view! {
        <div class="cx-top">
            <p class="cx-figure">{held}</p>
            {gems_panel(t, data)}
        </div>
        {shelves}
    }
    .into_any()
}

fn head(title: &str, description: &str, path: &str) -> Head {
    Head {
        title: format!("{title} | RMH Studios"),
        description: description.to_owned(),
        path: path.to_owned(),
        hidden: true,
        no_canonical: true,
        ..Head::default()
    }
}

pub fn inventory(_: &Address, answers: &Answers) -> Option<Drawn> {
    // Signed out, React sends them to sign in and back.
    use_user()?;
    let data: Inventory = answers.found(0)?;
    let t = use_t("games-hub");
    let body = view! { <div data-cards="" data-part="/api/rs/card-inventory">{inventory_body(&data)}</div> }.into_any();
    let title = t.s("steam-inventory", "Inventory");
    let view = common::community("/games/inventory", Some(title), steam::pending(answers, 1), body);
    let head = head("Inventory", INVENTORY_ABOUT, "/games/inventory");
    Some(Drawn { view, head: Some(head), status: 200 })
}

pub const INVENTORY_ABOUT: &str = "Your trading cards, badges and gems, grouped by title.";

pub fn inventory_part(_: &Address, answers: &Answers) -> Option<Drawn> {
    use_user()?;
    super::drawn(inventory_body(&answers.found(0)?))
}

/// GET /api/market/listings.
#[derive(Deserialize)]
struct Listings {
    listings: Vec<Listing>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Listing {
    id: String,
    item_id: String,
    price_coins: i64,
    status: Option<String>,
    item: Option<Item>,
    seller: Seller,
}

#[derive(Deserialize)]
struct Item {
    name: String,
    rarity: String,
    data: Look,
}

#[derive(Default, Deserialize)]
struct Look {
    emoji: Option<String>,
    color: Option<String>,
    gradient: Option<String>,
}

#[derive(Deserialize)]
struct Seller {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

pub fn marketplace_asks(_: &Address) -> Vec<String> {
    vec!["/api/market/listings?sort=recent".to_owned()]
}

/// `RARITY_COLORS` of `lib/shop/catalog.ts`.
fn rarity_colour(rarity: &str) -> &'static str {
    match rarity {
        "uncommon" => "#22c55e",
        "rare" => "#3b82f6",
        "epic" => "#a855f7",
        "legendary" => "#f59e0b",
        "mythic" => "#ec4899",
        "exotic" => "#06b6d4",
        _ => "#9ca3af",
    }
}

fn swatch(look: &Look) -> AnyView {
    if let Some(emoji) = look.emoji.as_ref().filter(|e| !e.is_empty()) {
        return view! { <span class="cx-swatch" aria-hidden="true">{emoji.clone()}</span> }.into_any();
    }
    let ground = look.gradient.clone().or_else(|| look.color.clone()).unwrap_or_else(|| "var(--site-bg-subtle)".into());
    view! { <span class="cx-swatch" aria-hidden="true" style=format!("background:{ground}")></span> }.into_any()
}

fn stall(t: T, l: &Listing, viewer: Option<&str>) -> AnyView {
    let none = Look::default();
    let name = l.item.as_ref().map_or_else(|| l.item_id.clone(), |i| i.name.clone());
    let rarity = l.item.as_ref().map(|i| i.rarity.clone()).unwrap_or_default();
    let edge = format!("--rare:{}", rarity_colour(&rarity));
    let seller = l.seller.name.clone().or_else(|| l.seller.handle.clone()).unwrap_or_default();
    let to = ["/games/profile/", &segment(l.seller.handle.as_deref().unwrap_or(&l.seller.id))].concat();
    let face = avatar::html(l.seller.image.as_deref(), "", 32, "");
    let buy = match viewer {
        None => view! {
            <a data-slot="button" class=primary() href="/login?callbackURL=%2Fgames%2Fmarketplace">
                {t.s("steam-shop-signin", "Sign in to buy")}
            </a>
        }
        .into_any(),
        Some(viewer) if viewer == l.seller.id => view! {
            <span class="cx-yours">{t.s("steam-marketplace-yours", "Your listing")}</span>
        }
        .into_any(),
        Some(_) => {
            let label = t
                .count(
                    "steam-shop-buy-aria",
                    "Buy {{name}} for {{price}} coin",
                    "Buy {{name}} for {{price}} coins",
                    l.price_coins.unsigned_abs() as usize,
                )
                .replace("{{price}}", &l.price_coins.to_string())
                .replace("{{name}}", &name);
            view! {
                <button
                    type="button"
                    data-slot="button"
                    class=primary()
                    aria-label=label
                    data-post=["/api/market/listings/", &segment(&l.id), "/buy"].concat()
                    data-wait="15000"
                    data-held=t.s("steam-marketplace-held", "This listing is under review.")
                    data-ok=t.with("steam-marketplace-bought", "Bought {{name}}", &[("name", &name)]).into_owned()
                    data-fail=t.s("steam-shop-failed", "That purchase did not go through.")
                    data-takes=""
                >
                    {t.s("steam-market-buy", "Buy")}
                </button>
            }
            .into_any()
        }
    };
    let look = l.item.as_ref().map_or(&none, |i| &i.data);
    view! {
        <li class="cx-stall" style=edge>
            {swatch(look)}
            <p class="cx-price">
                {icon(Icon::Coins, "")} <b>{l.price_coins}</b>
            </p>
            <p class="cx-name" dir="auto">{name.clone()}</p>
            <p class="mq-note">{rarity}</p>
            <a class="cx-seller" href=localized(&to)>
                <span inner_html=face></span>
                <bdi>{seller}</bdi>
            </a>
            {buy}
        </li>
    }
    .into_any()
}

pub fn marketplace(address: &Address, answers: &Answers) -> Option<Drawn> {
    let data: Listings = answers.found(0)?;
    let t = use_t("games-hub");
    let viewer = use_user().map(|user| user.id);
    // React's page shows what is on sale: the endpoint also gives a seller their own listings held for review.
    let shown: Vec<_> = data.listings.iter().filter(|l| l.status.as_deref() != Some("HELD")).collect();
    let empty = t.s("steam-marketplace-empty", "Nothing is listed right now.");
    let stalls = shown.iter().map(|l| stall(t, l, viewer.as_deref())).collect_view();
    let body = view! {
        <p class="cx-lead">
            {t.s("steam-marketplace-sub", "Cosmetics other players are selling for coins. A tenth of each sale is burned.")}
        </p>
        <div data-cards="">
            <ul class="cx-stalls">{stalls}</ul>
            <div class="cx-bare" data-empty="" hidden=!shown.is_empty()>
                <div class="cx-slots" aria-hidden="true">{(0..4).map(|_| view! { <i></i> }).collect_view()}</div>
                <p>{empty}</p>
            </div>
        </div>
        <p>
            <a class="mq-text-btn" href=localized("/store?tab=market")>
                {t.s("steam-marketplace-sell", "Sell your own items on the main site")}
            </a>
        </p>
    }
    .into_any();
    let q = address.query("q").unwrap_or_default().to_owned();
    let title = t.s("steam-marketplace-title", "Player marketplace");
    let view = steam::frame(
        Frame {
            path: "/games/marketplace",
            title: Some(title),
            sub: Sub::Store { q },
            pending: steam::pending(answers, 1),
            class: "cx",
        },
        body,
    );
    let head = head(
        "Player marketplace",
        "Cosmetics other players are selling for coins. A tenth of each sale is burned.",
        "/games/marketplace",
    );
    Some(Drawn { view, head: Some(head), status: 200 })
}
