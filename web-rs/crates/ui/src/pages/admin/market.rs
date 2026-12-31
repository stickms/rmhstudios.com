//! /admin/market (`market.tsx`): listings held after a buy far above the usual price, released or cancelled.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::super::{Answers, Drawn};
use super::desk::{self, Act, Frame};
use crate::address::{Address, segment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};

#[derive(Deserialize)]
struct Held {
    listings: Vec<Listing>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Listing {
    id: String,
    item_id: String,
    price_coins: f64,
    created_at: String,
    item: Option<Item>,
    seller: Seller,
    median_coins: Option<f64>,
    recent_sales: u64,
}

#[derive(Deserialize)]
struct Item {
    name: String,
}

#[derive(Deserialize)]
struct Seller {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

pub(in super::super) fn member_asks(_: &Address) -> Vec<String> {
    desk::asks(["/api/admin/market".to_owned()])
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let body = match answers.found::<Held>(1) {
        None => desk::empty(t.s("market-review-load-failed", "Couldn't load held listings")),
        Some(held) if held.listings.is_empty() => {
            desk::empty(t.s("market-review-empty", "No listings are held for review."))
        }
        Some(held) => {
            let rows = held.listings.into_iter().map(row).collect_view();
            view! { <ul class="dk-rows" data-stale="">{rows}</ul> }.into_any()
        }
    };
    let frame = Frame::of("/admin/market").title(t.s("market-review-title", "Marketplace Review")).about(t.s(
        "market-review-description",
        "Listings held after a buy at 10× or more of the 30-day median price. No coins moved.",
    ));
    desk::page(address, answers, frame, body)
}

fn row(listing: Listing) -> AnyView {
    let t = use_t("admin");
    let to = ["/api/admin/market/", &segment(&listing.id)].concat();
    let name = listing.item.map_or(listing.item_id, |item| item.name);
    let seller =
        listing.seller.handle.or(listing.seller.name).unwrap_or_else(|| listing.seller.id.chars().take(6).collect());
    let listed = t.s("market-review-listed", "listed {{when}}");
    let listed = listed.split_once("{{when}}").unwrap_or((listed, ""));
    let median = match listing.median_coins {
        None => t.s("market-review-no-median", "No sales of this item in the last 30 days").to_owned(),
        Some(median) => t
            .with(
                "market-review-median",
                "30-day median {{median}} coins over {{sales}} sales",
                &[("median", &desk::decimal(median.round())), ("sales", &listing.recent_sales)],
            )
            .into_owned(),
    };
    view! {
        <li>
            <div class="dk-rows__what">
                <p class="dk-line">
                    <b dir="auto">{name}</b>
                    <span class="dk-badge" data-tone="plain">
                        {icon(Icon::Coins, "h-4 w-4")}
                        {desk::decimal(listing.price_coins)}
                    </span>
                </p>
                <p class="dk-line dk-note">
                    <span>"@" {seller}</span>
                    <span>{listed.0} {desk::when(&listing.created_at)} {listed.1}</span>
                </p>
                <p class="dk-note">{median}</p>
            </div>
            <div class="dk-rows__do">
                {Act::post(t.s("market-review-release", "Release to sale"), to.clone())
                    .body(json!({ "action": "release" }))
                    .done(t.s("market-review-released", "Listing is back on sale"))
                    .view()}
                {Act::post(t.s("market-review-cancel", "Cancel listing"), to)
                    .body(json!({ "action": "cancel" }))
                    .done(t.s("market-review-canceled", "Listing canceled, item returned"))
                    .danger()
                    .view()}
            </div>
        </li>
    }
    .into_any()
}
