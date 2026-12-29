//! The Store's Cards and Products tabs (`components/market/ListingRows.tsx`): a drawer of rows, each opening the
//! thing's own page, where it is bought.

use leptos::prelude::*;
use serde::Deserialize;

use super::Answers;
use super::store::{Ctx, context, purse};
use crate::address::segment;
use crate::calc::html::esc;
use crate::i18n::use_t;

#[derive(Deserialize)]
struct Cards {
    groups: Vec<Group>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    game_id: String,
    card_index: i64,
    foil: bool,
    title: String,
    hue: i64,
    card_title: String,
    lowest_price: i64,
    count: i64,
}

#[derive(Deserialize)]
struct Products {
    products: Vec<Product>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Product {
    title: String,
    price_coins: i64,
    sales_count: i64,
    seller: Seller,
}

#[derive(Deserialize)]
struct Seller {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

struct Thing {
    href: String,
    title: String,
    detail: Option<String>,
    count: String,
    price: i64,
    /// The hue of its face: the game's, or the seller's own.
    hue: i64,
    /// A card's place in its set. A product has none, and its face carries the price.
    number: Option<i64>,
}

fn face(ctx: &Ctx, thing: &Thing) -> String {
    match thing.number {
        Some(n) => {
            [r#"<span class="store-plate" aria-hidden="true"><span>"#, &n.to_string(), "</span></span>"].concat()
        }
        None => [r#"<span class="store-plate"><span>"#, &ctx.amount(thing.price), "</span></span>"].concat(),
    }
}

/// One thing stands in front, huge, on its own colour; the others are tiles beside it.
fn drawer(ctx: &Ctx, tab: &'static str, things: Vec<Thing>, empty: &'static str) -> AnyView {
    let lead = things.first().map(|thing| {
        let (href, title, hue) = (thing.href.clone(), thing.title.clone(), thing.hue);
        view! {
            <a class="store-front store-front--link" href=href style=format!("--store-hue:{hue}")>
                <span class="store-front__price" inner_html=ctx.amount(thing.price)></span>
                <span class="store-front__name">{title}</span>
                <span>{thing.detail.clone()}</span>
                <span>{thing.count.clone()}</span>
                {thing.number.is_some().then(|| view! { <span class="store-front__face" inner_html=face(ctx, thing)></span> })}
            </a>
        }
    });
    let tiles: String = things
        .iter()
        .skip(1)
        .map(|thing| {
            [
                r#"<li><a class="store-tile" href=""#,
                &esc(&thing.href),
                r#"" style="--store-hue:"#,
                &thing.hue.to_string(),
                r#"">"#,
                &face(ctx, thing),
                r#"<span class="store-name">"#,
                &esc(&thing.title),
                "</span>",
                &thing
                    .detail
                    .as_deref()
                    .map_or_else(String::new, |d| [r#"<span class="store-legend">"#, &esc(d), "</span>"].concat()),
                r#"<span class="store-legend">"#,
                &esc(&thing.count),
                "</span>",
                &thing.number.map_or_else(String::new, |_| {
                    [r#"<span class="store-tag">"#, &ctx.amount(thing.price), "</span>"].concat()
                }),
                "</a></li>",
            ]
            .concat()
        })
        .collect();
    let none = things.is_empty();
    view! {
        <div class="store-body" data-tab=tab data-query=format!("tab={tab}")>
            <div class="store-top">{purse(ctx)}</div>
            {none
                .then(|| {
                    view! {
                        <div class="store-empty" data-slot="empty-state">
                            <p class="t-heading">{empty}</p>
                        </div>
                    }
                })}
            {(!none)
                .then(|| {
                    view! {
                        <div class="store-floor">
                            {lead}
                            <ul class="store-shelves" data-slot="listing-rows" inner_html=tiles></ul>
                        </div>
                    }
                })}
        </div>
    }
    .into_any()
}

pub(super) fn cards(answers: &Answers) -> Option<AnyView> {
    let (ctx, _) = context(answers)?;
    let found: Cards = answers.found(1)?;
    let t = use_t("site");
    let things = found
        .groups
        .into_iter()
        .map(|g| {
            let foil = if g.foil { "?foil=true" } else { "" };
            Thing {
                href: format!("/games/market/{}/{}{foil}", segment(&g.game_id), g.card_index),
                title: g.card_title,
                detail: Some(if g.foil {
                    t.with("store-cards-foil", "{{game}} · Foil", &[("game", &g.title)]).into_owned()
                } else {
                    g.title
                }),
                count: t.with("listing-rows-on-offer", "{{n}} on offer", &[("n", &g.count)]).into_owned(),
                price: g.lowest_price,
                hue: g.hue,
                number: Some(g.card_index + 1),
            }
        })
        .collect();
    Some(drawer(&ctx, "cards", things, t.s("store-cards-empty", "No trading cards are for sale right now.")))
}

pub(super) fn products(answers: &Answers) -> Option<AnyView> {
    let (ctx, _) = context(answers)?;
    let found: Products = answers.found(1)?;
    let t = use_t("site");
    let things = found
        .products
        .into_iter()
        .map(|p| {
            let hue = p.seller.id.bytes().fold(0, |at, b| (at * 31 + i64::from(b)) % 360);
            Thing {
                href: format!("/store/{}", segment(p.seller.handle.as_deref().unwrap_or(&p.seller.id))),
                number: None,
                title: p.title,
                detail: p.seller.name.or(p.seller.handle),
                count: t.with("listing-rows-sold", "{{n}} sold", &[("n", &p.sales_count)]).into_owned(),
                price: p.price_coins,
                hue,
            }
        })
        .collect();
    Some(drawer(&ctx, "products", things, t.s("store-products-empty", "No creator products are on sale right now.")))
}
