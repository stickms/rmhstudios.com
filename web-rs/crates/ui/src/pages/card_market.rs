//! The community market (`MarketPage.tsx`) and one card's market (`CardMarketPage.tsx`): the cards stand large with
//! their price under them in figures as large, and a card's own page sets the card beside its name, its figures, its
//! price history and both sides of the book.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::cards_common::{self as common, counted, plain, primary};
use super::steam;
use super::{Answers, Drawn, Head};
use crate::address::{Address, segment};
use crate::calc::cards::{self, Day, PRICE_MAX, PRICE_MIN};
use crate::i18n::{T, use_t};
use crate::link::localized;

/// GET /api/games/market.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Market {
    groups: Vec<Group>,
    mine: Vec<Listed>,
    signed_in: bool,
    balance: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    game_id: String,
    title: String,
    hue: i64,
    card_index: i64,
    foil: bool,
    lowest_price: i64,
    count: i64,
    buy_listing_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    id: String,
    game_id: String,
    title: String,
    hue: i64,
    card_index: i64,
    foil: bool,
    price_coins: i64,
}

/// GET /api/games/market/card/$gameId/$cardIndex.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Card {
    game_id: String,
    title: String,
    hue: i64,
    card_index: i64,
    foil: bool,
    signed_in: bool,
    balance: Option<i64>,
    held: i64,
    listings: Vec<Offer>,
    orders: Vec<Bid>,
    my_order: Option<MyOrder>,
    history: Vec<Day>,
    summary: Option<Summary>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Offer {
    id: String,
    price_coins: i64,
    mine: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Bid {
    price_coins: i64,
    mine: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MyOrder {
    id: String,
    price_coins: i64,
}

#[derive(Deserialize)]
struct Summary {
    median: f64,
    low: f64,
    high: f64,
    volume: f64,
}

pub fn market_asks(_: &Address) -> Vec<String> {
    vec!["/api/games/market".to_owned()]
}

pub fn shell_asks(_: &Address) -> Vec<String> {
    vec![steam::SHELL_ASK.to_owned()]
}

fn coins(t: T, n: i64) -> String {
    counted(t, "steam-market-price", "{{n}} coin", "{{n}} coins", n)
}

fn foil_suffix(t: T, foil: bool) -> String {
    match foil {
        true => format!(" ({})", t.s("steam-market-foil", "foil")),
        false => String::new(),
    }
}

/// The reader's coins, the largest figure on the page after nothing.
fn purse(t: T, balance: Option<i64>) -> Option<AnyView> {
    let n = balance?;
    let words = counted(t, "steam-market-balance", "{{n}} coin", "{{n}} coins", n);
    Some(view! { <p class="cx-purse">{words}</p> }.into_any())
}

fn market_body(data: &Market) -> AnyView {
    let t = use_t("games-hub");
    let mine = (!data.mine.is_empty()).then(|| {
        let rows = data
            .mine
            .iter()
            .enumerate()
            .map(|(at, l)| {
                let art = cards::art(&l.game_id, &l.title, l.hue, l.card_index, l.foil, &format!("m{at}"));
                view! {
                    <li>
                        <span class="cx-thumb" inner_html=art></span>
                        <span class="cx-who">
                            <b>{cards::card_name(&l.game_id, l.card_index)}</b>
                            <span class="mq-note"><bdi>{l.title.clone()}</bdi> " · " {coins(t, l.price_coins)}</span>
                        </span>
                        <button
                            type="button"
                            data-slot="button"
                            class=plain()
                            data-post="/api/games/market/cancel"
                            data-body=json!({"listingId": l.id}).to_string()
                            data-ok=t.s("steam-market-canceled", "Listing removed. The card is back in your inventory.")
                        >
                            {t.s("steam-market-cancel", "Cancel")}
                        </button>
                    </li>
                }
            })
            .collect_view();
        view! {
            <section class="cx-panel" aria-labelledby="stm-my-listings">
                <h2 id="stm-my-listings" class="cx-h">
                    {t.s("steam-my-listings", "Your listings")} <span class="cx-count">{data.mine.len()}</span>
                </h2>
                <ul class="cx-mine">{rows}</ul>
            </section>
        }
    });
    let mut titles: Vec<(&str, &str)> = Vec::new();
    for g in &data.groups {
        if !titles.iter().any(|(id, _)| *id == g.game_id) {
            titles.push((&g.game_id, &g.title));
        }
    }
    let options = titles
        .iter()
        .map(|(id, title)| view! { <option value=id.to_string()>{title.to_string()}</option> })
        .collect_view();
    let empty = t.s("steam-market-empty", "Nothing is for sale yet. List a card from your inventory.");
    let tiles = data
        .groups
        .iter()
        .enumerate()
        .map(|(at, g)| {
            let art = cards::art(&g.game_id, &g.title, g.hue, g.card_index, g.foil, &format!("s{at}"));
            let to = format!(
                "/games/market/{}/{}{}",
                segment(&g.game_id),
                g.card_index,
                if g.foil { "?foil=true" } else { "" }
            );
            let name = [cards::card_name(&g.game_id, g.card_index), &foil_suffix(t, g.foil)].concat();
            let buy = match data.signed_in {
                true => view! {
                    <button
                        type="button"
                        data-slot="button"
                        class=primary()
                        data-post="/api/games/market/buy"
                        data-body=json!({"listingId": g.buy_listing_id}).to_string()
                        data-ok=t.s("steam-market-bought", "Purchased. The card is in your inventory.")
                    >
                        {t.s("steam-market-buy", "Buy")}
                    </button>
                }
                .into_any(),
                false => view! {
                    <a data-slot="button" class=primary() href="/login?callbackURL=%2Fgames%2Fmarket">
                        {t.s("steam-sign-in", "Sign in")}
                    </a>
                }
                .into_any(),
            };
            view! {
                <li class="cx-tile" data-game=g.game_id.clone()>
                    <a class="cx-face" href=localized(&to) tabindex="-1" aria-hidden="true" inner_html=art></a>
                    <p class="cx-price">
                        {counted(t, "steam-market-from", "From {{n}} coin", "From {{n}} coins", g.lowest_price)}
                    </p>
                    <a class="cx-name" href=localized(&to)>{name}</a>
                    <p class="mq-note">
                        <bdi>{g.title.clone()}</bdi> " · "
                        {t.with("steam-market-qty", "For sale: {{n}}", &[("n", &g.count)]).into_owned()}
                    </p>
                    {buy}
                </li>
            }
        })
        .collect_view();
    let shelf = match data.groups.is_empty() {
        // Nothing listed: six places the size of a card, and the way to fill one.
        true => view! {
            <div class="cx-bare">
                <div class="cx-slots" aria-hidden="true">{(0..6).map(|_| view! { <i></i> }).collect_view()}</div>
                <p>{empty}</p>
            </div>
        }
        .into_any(),
        false => view! {
            <ul class="cx-wall">{tiles}</ul>
            <p class="cx-none" hidden=true>{empty}</p>
        }
        .into_any(),
    };
    view! {
        <div class="cx-lead">
            {purse(t, data.balance)}
            <p>{t.s("steam-market-blurb", "Buy and sell trading cards with RMH coins. A 10% fee is burned on every sale.")}</p>
        </div>
        {mine}
        <section aria-labelledby="stm-for-sale">
            <div class="cx-bar">
                <h2 id="stm-for-sale" class="cx-h">{t.s("steam-market-for-sale", "For sale")}</h2>
                <label>
                    <span class="mq-sr">{t.s("steam-market-filter", "Filter by title")}</span>
                    <select class="cx-field" data-filter="">
                        <option value="">{t.s("steam-market-all", "All titles")}</option>
                        {options}
                    </select>
                </label>
            </div>
            {shelf}
        </section>
        <p>
            <a class="mq-text-btn" href=localized("/games/inventory")>{t.s("steam-view-inventory", "Inventory")}</a>
        </p>
    }
    .into_any()
}

/// The part a press answers in.
fn live(part: String, t: T, body: AnyView) -> AnyView {
    view! {
        <div data-cards="" data-part=part data-codes=common::market_codes(t) data-fail=common::market_fail(t)>
            {body}
        </div>
    }
    .into_any()
}

fn head(title: &str, description: String, path: String) -> Head {
    Head {
        title: format!("{title} | RMH Studios"),
        description,
        path,
        hidden: true,
        no_canonical: true,
        ..Head::default()
    }
}

pub fn market(_: &Address, answers: &Answers) -> Option<Drawn> {
    let data: Market = answers.found(0)?;
    let t = use_t("games-hub");
    let body = live("/api/rs/card-market".to_owned(), t, market_body(&data));
    let title = t.s("steam-market", "Community Market");
    let view = common::community("/games/market", Some(title), steam::pending(answers, 1), body);
    let head = head(
        "Community Market",
        "Buy and sell trading cards with RMH coins. A 10% fee is burned on every sale.".to_owned(),
        "/games/market".to_owned(),
    );
    Some(Drawn { view, head: Some(head), status: 200 })
}

pub fn market_part(_: &Address, answers: &Answers) -> Option<Drawn> {
    super::drawn(market_body(&answers.found(0)?))
}

/// The card an address names.
fn card_ask(game: &str, index: &str, foil: bool) -> String {
    ["/api/games/market/card/", &segment(game), "/", &segment(index), if foil { "?foil=true" } else { "" }].concat()
}

/// `validateSearch`: `foil` is `true` or `1`.
fn foil_of(address: &Address) -> bool {
    matches!(address.query("foil"), Some("true" | "1"))
}

pub fn card_asks(address: &Address) -> Vec<String> {
    vec![card_ask(address.param("game"), address.param("card"), foil_of(address))]
}

pub fn card_part_asks(address: &Address) -> Vec<String> {
    let q = |name| address.query(name).unwrap_or_default();
    vec![card_ask(q("game"), q("card"), foil_of(address))]
}

fn card_body(data: &Card) -> AnyView {
    let t = use_t("games-hub");
    let name = [cards::card_name(&data.game_id, data.card_index), &foil_suffix(t, data.foil)].concat();
    let art = cards::art(&data.game_id, &data.title, data.hue, data.card_index, data.foil, "c");
    let stats = data.summary.as_ref().map(|s| {
        let stat = |key, english, n: f64| {
            view! { <div><dt>{t.s(key, english)}</dt><dd>{n.to_string()}</dd></div> }
        };
        view! {
            <dl class="cx-stats">
                {stat("steam-price-median", "Median", s.median)}
                {stat("steam-price-low", "Low", s.low)}
                {stat("steam-price-high", "High", s.high)}
                {stat("steam-price-volume", "Sold (30 days)", s.volume)}
            </dl>
        }
    });
    let chart = match cards::range(&data.history) {
        Some((lo, hi)) => {
            let label = t
                .with(
                    "steam-chart-label",
                    "Daily average price, last 30 days: low {{lo}}, high {{hi}} coins",
                    &[("lo", &lo), ("hi", &hi)],
                )
                .into_owned();
            view! { <div dir="ltr" inner_html=cards::chart(&data.history, &label, lo, hi)></div> }.into_any()
        }
        None => {
            view! { <p class="cx-quiet">{t.s("steam-chart-empty", "No sales in the last 30 days.")}</p> }.into_any()
        }
    };
    let yours = || view! { <span class="mq-note">{t.s("steam-cm-yours", "Yours")}</span> };
    let listings = match data.listings.is_empty() {
        true => {
            view! { <p class="cx-quiet">{t.s("steam-cm-no-listings", "Nobody is selling this card right now.")}</p> }
                .into_any()
        }
        false => {
            let rows = data
                .listings
                .iter()
                .map(|l| {
                    let action = if l.mine {
                        Some(yours().into_any())
                    } else if data.signed_in {
                        Some(
                            view! {
                                <button
                                    type="button"
                                    data-slot="button"
                                    class=primary()
                                    data-post="/api/games/market/buy"
                                    data-body=json!({"listingId": l.id}).to_string()
                                    data-ok=t.s("steam-market-bought", "Purchased. The card is in your inventory.")
                                >
                                    {t.s("steam-market-buy", "Buy")}
                                </button>
                            }
                            .into_any(),
                        )
                    } else {
                        None
                    };
                    view! { <li><b>{coins(t, l.price_coins)}</b> {action}</li> }
                })
                .collect_view();
            view! { <ul class="cx-book">{rows}</ul> }.into_any()
        }
    };
    let bids = match data.orders.is_empty() {
        true => view! { <p class="cx-quiet">{t.s("steam-cm-no-orders", "No one is bidding.")}</p> }.into_any(),
        false => {
            let rows = data
                .orders
                .iter()
                .map(|o| {
                    let words = counted(t, "steam-cm-bid", "Up to {{n}} coin", "Up to {{n}} coins", o.price_coins);
                    view! { <li><b>{words}</b> {o.mine.then(yours)}</li> }
                })
                .collect_view();
            view! { <ul class="cx-book">{rows}</ul> }.into_any()
        }
    };
    let order = data.signed_in.then(|| match &data.my_order {
        Some(order) => view! {
            <div class="cx-row cx-my">
                <span>
                    {counted(
                        t,
                        "steam-cm-my-order",
                        "Your order: up to {{n}} coin",
                        "Your order: up to {{n}} coins",
                        order.price_coins,
                    )}
                </span>
                <button
                    type="button"
                    data-slot="button"
                    class=plain()
                    data-post="/api/games/market/order-cancel"
                    data-body=json!({"orderId": order.id}).to_string()
                    data-ok=t.s("steam-cm-order-canceled", "Buy order canceled.")
                >
                    {t.s("steam-market-cancel", "Cancel")}
                </button>
            </div>
        }
        .into_any(),
        None => view! {
            <form
                class="cx-bid"
                novalidate=""
                data-post="/api/games/market/order"
                data-body=json!({"gameId": data.game_id, "cardIndex": data.card_index, "foil": data.foil}).to_string()
                data-price="priceCoins"
                data-ok=t.s("steam-cm-order-placed", "Buy order placed.")
                data-flag="filled"
                data-flag-ok=t.s("steam-cm-order-filled", "Bought. The card is in your inventory.")
            >
                <label>
                    <span>{t.s("steam-cm-your-bid", "Your highest price")}</span>
                    <input
                        class="cx-field"
                        type="number"
                        inputmode="numeric"
                        name="price"
                        min=PRICE_MIN
                        max=PRICE_MAX
                        step="1"
                    />
                </label>
                <button type="submit" data-slot="button" class=primary() disabled=true>
                    {t.s("steam-cm-place-order", "Place buy order")}
                </button>
                <p class="mq-note">
                    {t.s(
                        "steam-cm-order-note",
                        "No coins are held. It buys at the seller’s price when one is at or below yours, if you can pay.",
                    )}
                </p>
            </form>
        }
        .into_any(),
    });
    let sell = (data.held > 0).then(|| {
        view! {
            <section class="cx-panel" aria-labelledby="stm-cm-sell">
                <h2 id="stm-cm-sell" class="cx-h">
                    {t.with("steam-cm-sell", "You hold {{n}}", &[("n", &data.held)]).into_owned()}
                </h2>
                {common::sell(&data.game_id, data.card_index, data.foil)}
            </section>
        }
    });
    view! {
        <p>
            <a class="mq-text-btn" href=localized("/games/market")>
                {t.s("steam-market-back", "Back to the Community Market")}
            </a>
        </p>
        <header class="cx-hero">
            <div class="cx-big" inner_html=art></div>
            <div>
                <h1 class="cx-title" dir="auto">{name}</h1>
                <p>
                    <a class="mq-text-btn" href=localized(&["/games/", &segment(&data.game_id)].concat())>
                        {data.title.clone()}
                    </a>
                </p>
                {purse(t, data.balance)}
                {stats}
            </div>
        </header>
        <section class="cx-panel" aria-labelledby="stm-cm-history">
            <h2 id="stm-cm-history" class="cx-h">{t.s("steam-price-history", "Price history")}</h2>
            {chart}
        </section>
        <div class="cx-cols">
            <section class="cx-panel" aria-labelledby="stm-cm-listings">
                <h2 id="stm-cm-listings" class="cx-h">
                    {t.s("steam-market-for-sale", "For sale")} <span class="cx-count">{data.listings.len()}</span>
                </h2>
                {listings}
            </section>
            <section class="cx-panel" aria-labelledby="stm-cm-orders">
                <h2 id="stm-cm-orders" class="cx-h">
                    {t.s("steam-cm-orders", "Buy orders")} <span class="cx-count">{data.orders.len()}</span>
                </h2>
                {bids}
                {order}
            </section>
        </div>
        {sell}
    }
    .into_any()
}

pub fn card(address: &Address, answers: &Answers) -> Option<Drawn> {
    // A card that is not there is React's, which says so.
    let data: Card = answers.found(0)?;
    let t = use_t("games-hub");
    let part = [
        "/api/rs/card-one?game=",
        &segment(&data.game_id),
        "&card=",
        &data.card_index.to_string(),
        if data.foil { "&foil=true" } else { "" },
    ]
    .concat();
    let path = address.path.to_string();
    let title = format!("{} · {}", cards::card_name(&data.game_id, data.card_index), data.title);
    let description = format!("The Community Market for {title}: price history, listings and buy orders.");
    let view = common::community(&path, None, steam::pending(answers, 1), live(part, t, card_body(&data)));
    Some(Drawn { view, head: Some(head(&title, description, path)), status: 200 })
}

pub fn card_part(_: &Address, answers: &Answers) -> Option<Drawn> {
    super::drawn(card_body(&answers.found(0)?))
}
