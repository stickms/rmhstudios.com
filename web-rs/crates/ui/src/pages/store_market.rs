//! The Store's Market tab (`components/market/`): what members sell each other, its filter and order, one listing's
//! dialog, the price history of one item and the Sell sheet.

use leptos::prelude::*;
use serde::Deserialize;

use super::Answers;
use super::store::{Ctx, Item, button, context, front, purse};
use crate::address::{Address, segment};
use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::ui::button::{Size, Variant};

#[derive(Deserialize)]
struct Browse {
    #[serde(default)]
    listings: Vec<Listing>,
    history: Option<History>,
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
struct Seller {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Deserialize)]
struct History {
    sales: Vec<Sale>,
    count: usize,
    low: Option<i64>,
    high: Option<i64>,
    average: Option<i64>,
}

#[derive(Deserialize)]
struct Sale {
    price: i64,
}

#[derive(Deserialize)]
struct Watch {
    level: String,
}

/// The order asked for, and the item the list is narrowed to (a catalogue id, which the ask's address takes as it is).
fn asked(address: &Address) -> (&'static str, Option<&str>) {
    let sort = match address.query("sort") {
        Some("price_asc") => "price_asc",
        Some("price_desc") => "price_desc",
        _ => "recent",
    };
    let item = address.query("item").filter(|id| {
        !id.is_empty() && id.len() <= 80 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    });
    (sort, item)
}

/// The newest listings, which name the items to filter by, and then what was asked for.
pub(super) fn asks(address: &Address) -> Vec<String> {
    let (sort, item) = asked(address);
    let mut asks = vec!["/api/market/listings?sort=recent".to_owned()];
    let item = item.map(|id| format!("&item={id}")).unwrap_or_default();
    asks.push(format!("/api/market/listings?sort={sort}{item}"));
    asks
}

pub(super) fn member_asks(address: &Address) -> Vec<String> {
    asked(address).1.map(|id| format!("/api/discovery/watch?kind=market&targetId={id}")).into_iter().collect()
}

fn seller_label(seller: &Seller, fallback: &str) -> String {
    match &seller.handle {
        Some(handle) => format!("@{handle}"),
        None => seller.name.clone().unwrap_or_else(|| fallback.to_owned()),
    }
}

/// One listing's slot and its dialog.
/// What a listing's dialog shows, and its slot on the shelf.
fn slot(ctx: &Ctx, listing: &Listing, filled: bool) -> (String, String) {
    let t = use_t("site");
    let own = ctx.user.as_ref().is_some_and(|u| u.id == listing.seller.id);
    let held = listing.status.as_deref() == Some("HELD");
    let short = if !ctx.signed_in || own { 0 } else { (listing.price_coins - ctx.balance).max(0) };
    let item = listing.item.as_ref();
    let name = item.map_or(listing.item_id.as_str(), |i| i.name.as_str());
    let fallback = t.s("market-seller", "Seller");
    let footer = if held {
        esc(t.s("market-under-review", "Under review"))
    } else if own {
        esc(t.s("market-your-listing", "Your listing"))
    } else {
        format!(r#"<span dir="ltr">{}</span>"#, esc(&seller_label(&listing.seller, fallback)))
    };

    let fact = |label: &str, value: &str| [r#"<div><dt>"#, &esc(label), "</dt><dd>", value, "</dd></div>"].concat();
    let mut facts = String::new();
    if let Some(item) = item {
        facts += &fact(t.s("market-fact-rarity", "Rarity"), &esc(ctx.rarity(&item.rarity)));
    }
    let seller = if own {
        esc(t.s("market-fact-seller-you", "You"))
    } else {
        format!(
            r#"<a class="store-link" href="/u/{}"><span dir="ltr">{}</span></a>"#,
            esc(&segment(listing.seller.handle.as_deref().unwrap_or(&listing.seller.id))),
            esc(&seller_label(&listing.seller, fallback)),
        )
    };
    facts += &fact(t.s("market-fact-seller", "Seller"), &seller);
    facts += &fact(t.s("market-fact-price", "Price"), &ctx.amount(listing.price_coins));
    if ctx.signed_in && !own {
        facts += &fact(t.s("market-fact-balance", "Your balance"), &ctx.amount(ctx.balance));
    }

    let note = if held && own {
        t.s(
            "market-under-review-hint",
            "A buy at this price was paused for a quick check. No coins moved. Cancel to get the item back now.",
        )
        .to_owned()
    } else if !ctx.signed_in {
        t.s("market-note-signin", "Sign in to buy this with coins.").to_owned()
    } else if short > 0 {
        let (key, english) = if short == 1 {
            ("market-note-short_one", "You need {{formatted}} more coin.")
        } else {
            ("market-note-short_other", "You need {{formatted}} more coins.")
        };
        t.with(key, english, &[("formatted", &ctx.figure(short))]).into_owned()
    } else {
        String::new()
    };

    let actions = if own {
        button("danger", Variant::Danger.class(Size::Default), "cancel", t.s("market-cancel-listing", "Cancel listing"))
    } else if !ctx.signed_in {
        format!(
            r#"<a data-slot="button" data-variant="primary" class="{}" href="/login">{}</a>"#,
            Variant::Primary.class(Size::Default),
            esc(t.s("market-sign-in", "Sign in")),
        )
    } else {
        let price = ctx.figure(listing.price_coins);
        let label = t.with("market-buy-for", "Buy for {{price}} coins", &[("price", &price)]);
        let buy = button("primary", Variant::Primary.class(Size::Default), "buy-listing", &label);
        if held || short > 0 { buy.replacen("<button ", "<button disabled ", 1) } else { buy }
    };

    let inner = |filled: bool| {
        [
            r#"<div class="store-head"><h2 data-dialog-title class="t-heading">"#,
            &esc(name),
            "</h2></div>",
            &item.map(|i| ctx.stage(i, filled)).unwrap_or_default(),
            r#"<dl class="store-facts">"#,
            &facts,
            "</dl>",
            &if note.is_empty() {
                String::new()
            } else {
                format!(r#"<p class="store-note t-body" aria-live="polite">{}</p>"#, esc(&note))
            },
            r#"<div class="store-actions">"#,
            &actions,
            "</div>",
        ]
        .concat()
    };
    let tile = [
        r#"<li><button type="button" class="store-slot" data-slot="product-tile" aria-haspopup="dialog" "#,
        if filled { r#"data-chosen="" aria-current="true" "# } else { "" },
        r#"data-listing=""#,
        &esc(&listing.id),
        r#""><span class="store-window" aria-hidden="true"><span class="store-good">"#,
        &item.map(|i| ctx.picture(i)).unwrap_or_default(),
        r#"</span></span><span class="store-name">"#,
        &esc(name),
        "</span>",
        &item.map(|i| ctx.rarity_mark(&i.rarity)).unwrap_or_default(),
        r#"<span class="store-tag">"#,
        &ctx.amount(listing.price_coins),
        r#"</span><span class="store-legend store-seller">"#,
        &footer,
        r#"</span></button><template>"#,
        &inner(false),
        "</template></li>",
    ]
    .concat();
    (tile, if filled { inner(true) } else { String::new() })
}

/// The recent sales of the item the list is narrowed to, with their line.
fn history(ctx: &Ctx, name: &str, history: Option<&History>) -> String {
    let t = use_t("site");
    let Some(h) = history.filter(|h| h.count > 0) else {
        let none = t.with("market-history-none", "{{name}} has no recorded sales yet.", &[("name", &name)]);
        return format!(r#"<p class="t-body store-muted">{}</p>"#, esc(&none));
    };
    let figure = |n: Option<i64>| n.map(|n| ctx.figure(n)).unwrap_or_default();
    let (low, high, average) = (figure(h.low), figure(h.high), figure(h.average));
    let (key, english) = if h.count == 1 {
        ("market-history-stats_one", "{{count}} sale · low {{low}} · avg {{avg}} · high {{high}}")
    } else {
        ("market-history-stats_other", "{{count}} sales · low {{low}} · avg {{avg}} · high {{high}}")
    };
    let stats = t.with(key, english, &[("count", &h.count), ("low", &low), ("high", &high), ("avg", &average)]);
    let heading = t.with("market-history-heading", "{{name}} · recent sales", &[("name", &name)]);
    let mut line = String::new();
    if h.sales.len() > 1 {
        let least = h.sales.iter().map(|s| s.price).min().unwrap_or_default();
        let span = (h.sales.iter().map(|s| s.price).max().unwrap_or_default() - least).max(1) as f64;
        let step = 160.0 / (h.sales.len() - 1) as f64;
        let points: String = h
            .sales
            .iter()
            .enumerate()
            .map(|(i, s)| format!("{:.1},{:.1} ", i as f64 * step, 36.0 - (s.price - least) as f64 / span * 36.0))
            .collect();
        line = format!(
            r#"<svg class="store-spark" width="160" height="36" viewBox="0 0 160 36" aria-hidden="true"><polyline points="{}" /></svg>"#,
            points.trim_end()
        );
    }
    format!(
        r#"<div><p class="t-body store-strong">{}</p><p class="t-meta">{}</p></div>{line}"#,
        esc(&heading),
        esc(&stats)
    )
}

/// The Sell sheet's body: what is owned, not worn and may be traded, each with its price.
fn sheet(ctx: &Ctx, owned: &[Item]) -> String {
    let t = use_t("site");
    let mut items: Vec<(&Item, i64)> = owned
        .iter()
        .filter(|i| i.owned && !i.equipped)
        .filter_map(|i| ctx.built.floors.get(&i.id).map(|floor| (i, *floor)))
        .collect();
    items.sort_by(|a, b| a.0.name.cmp(&b.0.name));
    let max = ctx.built.max_price;
    let rows: String = items
        .iter()
        .map(|(item, floor)| {
            let (key, english) = if max == 1 {
                ("market-price-bounds_one", "Enter a whole number between {{min}} and {{max}} coin")
            } else {
                ("market-price-bounds_other", "Enter a whole number between {{min}} and {{max}} coins")
            };
            let bounds = t.with(key, english, &[("min", floor), ("max", &ctx.figure(max))]);
            [
                r#"<li><span class="store-good" aria-hidden="true">"#,
                &ctx.picture(item),
                r#"</span><span class="store-row__what"><span class="store-row__title">"#,
                &esc(&item.name),
                r#"</span><span class="store-rarity">"#,
                &ctx.rarity_mark(&item.rarity),
                r#"<span>"#,
                &esc(&t.with("market-price-floor", "from {{min}}", &[("min", &ctx.figure(*floor))])),
                r#"</span></span></span><form novalidate data-item=""#,
                &esc(&item.id),
                r#"" data-name=""#,
                &esc(&item.name),
                r#"" data-min=""#,
                &floor.to_string(),
                r#"" data-max=""#,
                &max.to_string(),
                r#"" data-bounds=""#,
                &esc(&bounds),
                r#"" data-listed=""#,
                &esc(&t.with("market-listed-item", "Listed {{name}}", &[("name", &item.name)])),
                r#"" data-failed=""#,
                &esc(t.s("market-list-failed", "Couldn't list that item")),
                r#""><input class="store-select" data-slot="input" type="number" inputmode="numeric" step="1" min=""#,
                &floor.to_string(),
                r#"" max=""#,
                &max.to_string(),
                r#"" placeholder=""#,
                &esc(t.s("market-price-placeholder", "Coins")),
                r#"" aria-label=""#,
                &esc(&t.with("market-price-label", "Price for {{name}}", &[("name", &item.name)])),
                r#""><button type="submit" data-slot="button" class=""#,
                Variant::Default.class(Size::Default),
                r#"" data-variant="default">"#,
                &esc(t.s("market-list-action", "List")),
                "</button></form></li>",
            ]
            .concat()
        })
        .collect();
    let empty = [
        r#"<div class="store-empty" data-sell-empty><p class="t-heading">"#,
        &esc(t.s("market-sell-empty-title", "Nothing to sell")),
        r#"</p><p class="t-body">"#,
        &esc(t.s(
            "market-sell-empty-desc",
            "You have no unequipped, tradable cosmetics. Buy name colors, frames, badges or flair in the shop, then list them here.",
        )),
        "</p></div>",
    ]
    .concat();
    [
        r#"<div class="store-head"><h2 data-dialog-title class="t-heading">"#,
        &esc(t.s("market-sell-title", "Sell an item")),
        r#"</h2><p data-dialog-description class="t-body">"#,
        &esc(t.s("market-sell-fee", "A 10% fee is burned on every sale.")),
        r#"</p></div><ul class="store-sell">"#,
        &rows,
        "</ul>",
        &if items.is_empty() { empty } else { empty.replacen("data-sell-empty", "data-sell-empty hidden", 1) },
    ]
    .concat()
}

pub(super) fn market(address: &Address, answers: &Answers) -> Option<AnyView> {
    let (ctx, owned) = context(answers)?;
    let all: Browse = answers.found(1)?;
    let found: Browse = answers.found(2)?;
    let watch: Option<Watch> = (answers.0.len() > 4).then(|| answers.found(3)).flatten();
    let (sort, item) = asked(address);
    let t = use_t("site");
    let w = use_t("f-discovery");

    let mut options: Vec<(&str, &str)> = Vec::new();
    for l in &all.listings {
        if !options.iter().any(|(id, _)| *id == l.item_id) {
            options.push((&l.item_id, l.item.as_ref().map_or(&l.item_id, |i| &i.name)));
        }
    }
    options.sort_by_key(|(_, name)| name.to_lowercase());
    let name = item.map(|id| options.iter().find(|(o, _)| *o == id).map_or(id, |(_, name)| name));
    let filter = options
        .iter()
        .map(|(id, name)| {
            view! {
                <option value=id.to_string() selected=item == Some(*id)>
                    {name.to_string()}
                </option>
            }
        })
        .collect_view();
    let (slots, standing): (Vec<String>, Vec<String>) =
        found.listings.iter().enumerate().map(|(n, l)| slot(&ctx, l, n == 0)).unzip();
    let slots = slots.concat();
    let first = found
        .listings
        .first()
        .zip(standing.into_iter().next())
        .map(|(l, inner)| front(&l.id, "", &ctx.amount(l.price_coins), &inner, ()));
    let none = found.listings.is_empty();
    let sell = || {
        view! {
            <button type="button" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Default) data-act="sell">
                {t.s("market-sell-item", "Sell an item")}
            </button>
        }
    };
    let option = |value: &'static str, label: &'static str| {
        view! {
            <option value=value selected=sort == value>
                {label}
            </option>
        }
    };
    let level = watch.map(|watch| {
        let option = |value: &'static str, label: &'static str| {
            view! {
                <option value=value selected=watch.level == value>
                    {label}
                </option>
            }
        };
        view! {
            <select
                class="store-select"
                data-slot="select"
                data-watch=item.unwrap_or_default().to_owned()
                data-was=watch.level.clone()
                data-failed=w.s("watch-failed", "Could not change your watch setting.")
                aria-label=w.s("watch-label", "Watch level")
            >
                {option("nothing", w.s("watch-nothing", "Not watching"))}
                {option("important", w.s("watch-important", "Important only"))}
                {option("all", w.s("watch-all", "Everything"))}
            </select>
        }
    });
    let query = format!("tab=market&sort={sort}{}", item.map(|id| format!("&item={id}")).unwrap_or_default());

    Some(
        view! {
            <div
                class="store-body store-body--wide"
                data-tab="market"
                data-query=query
                data-bought=t.s("market-bought-item", "Bought {{name}}")
                data-held=t.s("market-held", "This listing is under review.")
                data-buy-failed=t.s("market-buy-failed", "Purchase failed")
                data-canceled=t.s("market-canceled", "Listing canceled")
                data-cancel-failed=t.s("market-cancel-failed", "Couldn't cancel")
            >
                <div class="store-top">{purse(&ctx)} {ctx.signed_in.then(sell)}</div>
                <div class="store-floor">
                {first}
                <div class="store-cabinet">
                    <div class="store-controls" data-slot="page-controls">
                        <select class="store-select" data-slot="select" data-item="" aria-label=t.s("market-filter-item", "Filter by item")>
                            <option value="">{t.s("market-all-items", "All items")}</option>
                            {filter}
                        </select>
                        <select class="store-select" data-slot="select" data-order="" aria-label=t.s("market-sort", "Sort listings")>
                            {option("recent", t.s("market-sort-recent", "Newest"))}
                            {option("price_asc", t.s("market-sort-price-asc", "Price: low to high"))}
                            {option("price_desc", t.s("market-sort-price-desc", "Price: high to low"))}
                        </select>
                    </div>
                    {name
                        .map(|name| {
                            view! {
                                <div class="store-history">
                                    <div class="store-sales" inner_html=history(&ctx, name, found.history.as_ref())></div>
                                    {level}
                                </div>
                            }
                        })}
                    <div class="store-glass">
                        {(!none).then(|| view! { <ul class="store-shelves" inner_html=slots></ul> })}
                        {none
                            .then(|| {
                                view! {
                                    <div class="store-empty">
                                        <p class="t-heading">{t.s("market-empty-title", "No listings yet")}</p>
                                        <p class="t-body">
                                            {t
                                                .s(
                                                    "market-empty-text",
                                                    "Nothing is for sale right now. If you own a tradable cosmetic, list it.",
                                                )}
                                        </p>
                                        {ctx.signed_in.then(sell)}
                                    </div>
                                }
                            })}
                    </div>
                </div>
                </div>
                {ctx.signed_in.then(|| view! { <template class="store-sheet" inner_html=sheet(&ctx, &owned)></template> })}
            </div>
        }
        .into_any(),
    )
}
