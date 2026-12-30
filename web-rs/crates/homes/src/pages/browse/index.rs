//! /homes, the county plat sheet (`components/homes/index/`): the map, and the legend sheet that is the search. The
//! address holds the whole search; the behaviour changes it and takes the redrawn parts from the server.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};
use site_ui::Address;
use site_ui::address::href;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};
use site_ui::pages::{Answers, Drawn, Head, drawn};
use site_ui::ui::button::{Size, Variant};

use super::format::{self, Listing, grouped};
use super::{CHECKBOX, SELECT_SM};
use crate::pages::shell;

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Found {
    listings: Vec<Listing>,
    total: u64,
    center: Option<Center>,
}

#[derive(Deserialize, Clone)]
pub struct Center {
    lat: f64,
    lng: f64,
    label: String,
}

/// The map's widget, as the build names it (`scripts/web-rs/bridge.ts`).
#[derive(Deserialize)]
pub struct Widget {
    pub src: Option<String>,
}

const PARAMS: [&str; 14] = [
    "location",
    "lat",
    "lng",
    "radiusKm",
    "type",
    "propertyTypes",
    "minPrice",
    "maxPrice",
    "minBeds",
    "minBaths",
    "pets",
    "reduced",
    "sort",
    "page",
];

fn query<'a>(address: &'a Address, skip: &[&str], extra: Option<(&'a str, &'a str)>) -> String {
    let mut pairs: Vec<(&str, Option<&str>)> =
        PARAMS.iter().filter(|name| !skip.contains(name)).map(|name| (*name, address.query(name))).collect();
    if let Some((name, value)) = extra {
        pairs.push((name, Some(value)));
    }
    href("/api/homes/listings", &pairs)
}

fn priced(address: &Address) -> bool {
    address.query("minPrice").is_some() || address.query("maxPrice").is_some()
}

pub fn asks(address: &Address) -> Vec<String> {
    let mut asks = vec![query(address, &[], None)];
    // The ruler's distribution is the same search without its price range.
    if priced(address) {
        asks.push(query(address, &["minPrice", "maxPrice", "page"], Some(("pageSize", "60"))));
    }
    asks
}

fn number(address: &Address, name: &str) -> Option<f64> {
    address.query(name)?.parse::<f64>().ok().filter(|n| n.is_finite())
}

/// The map's element. The widget reads it, and reads it again when an attribute changes.
pub fn plat(
    listings: &[(&Listing, usize)],
    center: Option<(f64, f64)>,
    active: &str,
    compact: bool,
) -> impl IntoView + use<> {
    let t = use_t("c-homes");
    let points: Vec<Value> = listings
        .iter()
        .map(|(l, lot)| {
            json!({
                "id": l.id, "lat": l.lat, "lng": l.lng, "price": l.price, "type": l.property_type,
                "beds": l.beds, "rent": l.listing_type == "RENT", "lot": lot,
            })
        })
        .collect();
    let words = json!({
        "month": t.s("pin-month", "a month"),
        "sale": t.s("pin-sale", "asking"),
        "lot": t.s("lot-n", "Lot {{n}}"),
        "bin": t.count("bin-label", "{{count}} homes, median {{price}}. Zoom in.", "{{count}} homes, median {{price}}. Zoom in.", 5).replacen('5', "{{count}}", 1),
    });
    let class = if compact { "ix-plat is-compact lp-plate-in" } else { "ix-plat" };
    view! {
        <div
            class=class
            data-homes-plat
            data-compact=compact.then_some("")
            data-points=Value::from(points).to_string()
            data-center=center.map(|(lat, lng)| json!({ "lat": lat, "lng": lng }).to_string())
            data-active=active.to_owned()
            data-inset="0"
            data-words=words.to_string()
        >
            <div class="ix-plat-wait"></div>
        </div>
    }
}

/// `FavoriteButton`, compact.
pub fn heart(id: &str, favorited: bool, on_media: bool) -> impl IntoView + use<> {
    let t = use_t("site");
    let (save, unsave) = (t.s("homes-save-listing", "Save listing"), t.s("homes-unsave-listing", "Remove from saved"));
    let class = if on_media {
        "grid size-11 place-items-center transition-colors duration-(--m1) rounded-full bg-site-media-scrim text-site-media-ink hover:bg-site-media-scrim-hover"
    } else {
        "grid size-11 place-items-center transition-colors duration-(--m1) rounded-site text-site-text-muted hover:bg-site-bg-subtle hover:text-site-text"
    };
    let fill = if favorited { "size-4 fill-site-danger text-site-danger" } else { "size-4" };
    view! {
        <button
            type="button"
            class=class
            data-heart=id.to_owned()
            data-save=save
            data-unsave=unsave
            data-failed=t.s("homes-save-failed", "Could not update your saved listings")
            aria-pressed=favorited.to_string()
            aria-label=if favorited { unsave } else { save }
        >
            {icon(Icon::Heart, fill)}
        </button>
    }
}

fn lot_row(l: &Listing, lot: usize) -> impl IntoView + use<> {
    let t = use_t("c-homes");
    let (letter, fill) = format::lot(&l.property_type);
    let facts = l.facts().join(" · ");
    let location = l.location();
    let price = format::price(l.price, &l.listing_type);
    let to = format!("/homes/listing/{}", l.id);
    let lot_n = t.with("lot-n", "Lot {{n}}", &[("n", &lot)]).into_owned();
    view! {
        <li class="ix-lot" data-lot-row=l.id.clone()>
            <span class="ix-lot-n" aria-hidden="true">{format!("{lot:02}")}</span>
            <a href=to.clone() class="ix-lot-link">
                <span class="ix-lot-price">
                    {price.clone()}
                    <span class=format!("ix-lot-code hm-lot-{fill}")>{letter}</span>
                </span>
                <span class="ix-lot-title">{l.title.clone()}</span>
                <span class="ix-lot-facts">{facts} " · " {format::type_label(&l.property_type)}</span>
                <span class="ix-lot-where">{if location.is_empty() { "—".to_owned() } else { location }}</span>
            </a>
            <div class="ix-lot-acts">
                {heart(&l.id, l.favorited, false)}
                <button type="button" class="ix-showmap" data-show=l.id.clone()>
                    {t.s("show-on-map", "Show on map")}
                    <span class="hm-vh">" " {lot_n.clone()}</span>
                </button>
            </div>
            <template data-plate>
                <div class="ix-plate" role="group" aria-label=t.s("plate-label", "Chosen lot")>
                    <p class="ix-plate-lot">{lot_n}</p>
                    <p class="ix-plate-line">
                        <b>{price}</b> " · " {format::beds(l.beds)} " · " {format::type_label(&l.property_type)}
                    </p>
                    <a href=to class="ix-action">
                        {t.s("open-lot", "Open this lot")} " " <span aria-hidden="true" class="hm-arw">"→"</span>
                    </a>
                    <button type="button" class="ix-plate-x" aria-label=t.s("plate-close", "Dismiss")>"×"</button>
                </div>
            </template>
        </li>
    }
}

/// `ListingCard`.
fn card(l: &Listing, now: i64) -> impl IntoView + use<> {
    let t = use_t("site");
    let prices = use_t("listing-prices");
    let cover = l.images.first().cloned();
    let location = l.location();
    let posted = format::posted_at(&l.created_at, now);
    let tenure =
        if l.listing_type == "RENT" { t.s("homes-tenure-rent", "Rent") } else { t.s("homes-tenure-sale", "Sale") };
    let mut facts = l.facts();
    if l.pets_allowed {
        facts.push(t.s("homes-fact-pets", "Pets OK").to_owned());
    }
    let n = facts.len();
    let facts = facts
        .into_iter()
        .enumerate()
        .map(|(i, fact)| {
            view! { <span class="whitespace-nowrap">{fact} {(i + 1 < n).then(|| view! { <span aria-hidden="true">" ·"</span> })}</span> }
        })
        .collect_view();
    let ai = cover.as_ref().is_some_and(|c| l.ai_images.contains(c));
    let alt = l.alt(0).unwrap_or(&l.title).to_owned();
    let reduced = l.reduced_by_cents.map(|cents| {
        let amount = format!("${}", grouped(cents / 100.0));
        view! { <p class="t-meta mt-0.5 whitespace-nowrap">{prices.with("reduced-amount", "Reduced {{amount}}", &[("amount", &amount)]).into_owned()}</p> }
    });
    view! {
        <article data-slot="homes-listing" data-layout="card" data-lot-row=l.id.clone() class="group relative min-w-0">
            <a href=format!("/homes/listing/{}", l.id) class="flex min-w-0 flex-col">
                <div class="relative shrink-0 overflow-hidden rounded-site border bg-site-bg-subtle transition-colors duration-(--m1) aspect-[3/2] w-full border-site-border group-hover:border-site-text">
                    {match cover {
                        Some(src) => view! { <img src=src alt=alt loading="lazy" class="h-full w-full object-cover" /> }.into_any(),
                        None => view! {
                            <div class="grid h-full w-full place-items-center text-site-text-muted">{icon(Icon::ImageOff, "size-7")}</div>
                        }.into_any(),
                    }}
                    {ai.then(|| view! {
                        <span class="absolute start-2 bottom-2 inline-flex items-center gap-1 rounded-site-sm bg-site-media-scrim-strong px-1.5 py-0.5 text-micro font-medium text-site-media-ink">
                            {icon(Icon::Sparkles, "size-3")}
                            {t.s("homes-ai-image", "AI")}
                        </span>
                    })}
                </div>
                <div class="min-w-0 flex-1 pt-2.5">
                    <div class="flex flex-wrap items-baseline gap-x-2 gap-y-0.5">
                        <span class="t-heading whitespace-nowrap">{format::price(l.price, &l.listing_type)}</span>
                        <span class="t-meta whitespace-nowrap">{tenure} " · " {format::type_label(&l.property_type)}</span>
                    </div>
                    {reduced}
                    <p class="t-body mt-1 line-clamp-2 font-medium break-words text-site-text">{l.title.clone()}</p>
                    <p class="t-body mt-1 flex flex-wrap gap-x-1.5 text-site-text-muted">{facts}</p>
                    <p class="t-meta mt-1.5 flex min-w-0 gap-x-1.5">
                        <span class="min-w-0 truncate">{if location.is_empty() { "—".to_owned() } else { location }}</span>
                        {(!posted.is_empty()).then(|| view! {
                            <span aria-hidden="true">"·"</span>
                            <span class="shrink-0 whitespace-nowrap">{posted}</span>
                        })}
                    </p>
                </div>
            </a>
            <div class="absolute end-1.5 top-1.5">{heart(&l.id, l.favorited, true)}</div>
        </article>
    }
}

/// `WatchButton`: what it will watch for, said here, sent by the behaviour.
fn watch(address: &Address, center: Option<&Center>) -> Option<impl IntoView + use<>> {
    shell::member().then(|| {
        let kind = address.query("type").filter(|k| matches!(*k, "RENT" | "SALE"));
        let types: Vec<&str> = address
            .query("propertyTypes")
            .unwrap_or_default()
            .split(',')
            .filter(|p| format::PROPERTY_TYPES.contains(p))
            .collect();
        let radius = number(address, "radiusKm").map_or(40.0, |r| r.floor().clamp(1.0, 400.0));
        let (min, max) = (number(address, "minPrice"), number(address, "maxPrice"));
        let (beds, baths) = (number(address, "minBeds"), number(address, "minBaths"));
        let pets = address.query("pets") == Some("1");
        let near = center.map(|c| c.label.split(',').next().unwrap_or_default().to_owned());
        let mut criteria = vec![
            match kind {
                Some("RENT") => "For rent",
                Some("SALE") => "For sale",
                _ => "Rentals & homes for sale",
            }
            .to_owned(),
        ];
        if !types.is_empty() {
            criteria.push(types.iter().map(|t| format::type_label(t)).collect::<Vec<_>>().join(", "));
        }
        if let Some(near) = &near {
            criteria.push(format!("Within {radius} km of {near}"));
        }
        if min.is_some() || max.is_some() {
            let min = min.map_or_else(|| "0".to_owned(), grouped);
            let max = max.map_or_else(|| "∞".to_owned(), grouped);
            criteria.push(format!("${min}–{max}"));
        }
        if let Some(beds) = beds {
            criteria.push(format!("{beds}+ beds"));
        }
        if let Some(baths) = baths {
            criteria.push(format!("{baths}+ baths"));
        }
        if pets {
            criteria.push("Pet-friendly".to_owned());
        }
        let input = json!({
            "listingType": kind,
            "propertyTypes": types,
            "locationLabel": center.map(|c| c.label.as_str()).or(address.query("location")),
            "lat": center.map(|c| c.lat),
            "lng": center.map(|c| c.lng),
            "radiusKm": center.map(|_| radius),
            "minPrice": min,
            "maxPrice": max,
            "minBeds": beds,
            "minBaths": baths,
            "petsRequired": pets,
        });
        let label = near.map_or_else(|| "New listings".to_owned(), |near| format!("Homes near {near}"));
        view! {
            <button
                type="button"
                data-slot="button"
                data-variant=Variant::Default.name()
                data-size=Size::Default.name()
                class=Variant::Default.class(Size::Default)
                data-watch=input.to_string()
                data-label=label
                data-criteria=json!(criteria).to_string()
            >
                {icon(Icon::Bell, "h-4 w-4")}
                <span class="hidden sm:inline">"Watch"</span>
                <span class="sr-only sm:hidden">"Watch"</span>
            </button>
        }
    })
}

fn facts(address: &Address, found: &Found) -> impl IntoView + use<> {
    let t = use_t("c-homes");
    let total = found.total;
    let noun = t.count("count-noun", "home", "homes", total as usize).into_owned();
    let near = found.center.as_ref().map(|c| {
        let place = c.label.split(',').next().unwrap_or_default().to_owned();
        format!(" {}", t.with("near", "near {{place}}", &[("place", &place)]))
    });
    view! {
        <div class="ix-facts">
            <p class="ix-count" aria-live="polite">
                <b>{grouped(total as f64)}</b>
                " "
                <span>{noun} {near}</span>
            </p>
            <p class="ix-median-fact" hidden>
                <span class="ix-label">{t.s("frame-median", "Median in view")}</span>
                " "
                <b></b>
            </p>
            <div class="ix-facts-end">
                {watch(address, found.center.as_ref())}
                <div class="ix-views" role="radiogroup" aria-label=t.s("view-label", "View")>
                    <button type="button" role="radio" aria-checked="true" data-view-to="map">{t.s("view-map", "Map")}</button>
                    <button type="button" role="radio" aria-checked="false" data-view-to="grid">{t.s("view-grid", "Grid view")}</button>
                </div>
            </div>
        </div>
    }
}

/// `PriceRuler`.
fn ruler(address: &Address, spread: &[Listing]) -> impl IntoView + use<> {
    let t = use_t("c-homes");
    let listing_type = address.query("type").unwrap_or("any");
    if !matches!(listing_type, "RENT" | "SALE") {
        return view! {
            <div class="ix-ruler ix-ruler-note">
                <span class="ix-label">{t.s("ruler-title", "Price")}</span>
                <p>{t.s("ruler-pick", "Rents and sale prices do not share a ruler. Choose Rent or Buy to set a price range.")}</p>
            </div>
        }
        .into_any();
    }
    let r = format::ruler(spread.iter().map(|l| l.price));
    let span = r.max - r.min;
    let flat = span <= 0.0;
    let lo = number(address, "minPrice").unwrap_or(r.min).max(r.min);
    let hi = number(address, "maxPrice").unwrap_or(r.max).min(r.max);
    let pct = |v: f64| if flat { 0.0 } else { (v - r.min) / span * 100.0 };
    let usd = |v: f64| format!("${}", grouped(v));
    let peak = r.bars.iter().copied().max().unwrap_or(0).max(1) as f64;
    let width = span / r.bars.len() as f64;
    let bars = r
        .bars
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let h = if *n == 0 { 0.0 } else { (*n as f64 / peak * 112.0).max(3.0) };
            let centre = r.min + width * (i as f64 + 0.5);
            let class = if centre >= lo && centre <= hi { "is-in" } else { "is-out" };
            view! { <rect x=(i * 10 + 1).to_string() y=(118.0 - h).to_string() width="8" height=h.to_string() class=class></rect> }
        })
        .collect_view();
    let word = if listing_type == "RENT" { t.s("ruler-per-month", "a month") } else { t.s("ruler-asking", "asking") };
    let out = if flat {
        "—".to_owned()
    } else {
        format!("{} – {}{}", usd(lo), usd(hi), if hi >= r.max { "+" } else { "" })
    };
    let w = r.bars.len() * 10;
    let handles = (!flat).then(|| {
        let handle = |which: &'static str, v: f64, label: &'static str| {
            view! {
                <button
                    type="button"
                    role="slider"
                    class="ix-handle"
                    data-which=which
                    style=format!("inset-inline-start:{}%", pct(v))
                    aria-orientation="horizontal"
                    aria-label=label
                    aria-valuemin=r.min.to_string()
                    aria-valuemax=r.max.to_string()
                    aria-valuenow=v.to_string()
                    aria-valuetext=format!("{} {word}", usd(v))
                ></button>
            }
        };
        view! {
            <span class="ix-shade" style=format!("inset-inline-start:{}%;inset-inline-end:{}%", pct(lo), 100.0 - pct(hi)) aria-hidden="true"></span>
            {handle("lo", lo, t.s("ruler-min", "Lowest price"))}
            {handle("hi", hi, t.s("ruler-max", "Highest price"))}
        }
    });
    view! {
        <div
            class="ix-ruler"
            data-flat=flat.then_some("true")
            data-min=r.min.to_string()
            data-max=r.max.to_string()
            data-step=r.step.to_string()
            data-word=word
            data-median-word=t.s("ruler-median", "median {{price}}")
        >
            <div class="ix-ruler-head">
                <span class="ix-label">{t.s("ruler-title", "Price")}</span>
                <output class="ix-ruler-out" aria-live="off">{out}</output>
            </div>
            <div class="ix-ruler-track">
                <svg viewBox=format!("0 0 {w} 120") preserveAspectRatio="none" aria-hidden="true" focusable="false">
                    {bars}
                    <line x1="0" x2=w.to_string() y1="118.5" y2="118.5" class="base"></line>
                </svg>
                {flat.then(|| view! { <p class="ix-ruler-flat">{t.s("ruler-flat", "No homes posted in this area yet")}</p> })}
                {handles}
            </div>
            <div class="ix-ruler-ends" aria-hidden="true">
                <span>{if flat { String::new() } else { format::compact_price(r.min) }}</span>
                <span>{if flat { String::new() } else { format!("{}+", format::compact_price(r.max)) }}</span>
            </div>
        </div>
    }
    .into_any()
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let found: Found = answers.found(0)?;
    let wide: Option<Found> = if priced(address) { Some(answers.found(1)?) } else { None };
    let widget = answers.found::<Widget>(answers.0.len().checked_sub(1)?).and_then(|w| w.src);
    let t = use_t("c-homes");
    let now = format::now();
    let listing_type = address.query("type").unwrap_or("any").to_owned();
    let location = address.query("location").unwrap_or_default().to_owned();
    let types = address.query("propertyTypes").unwrap_or_default().to_owned();
    let page = number(address, "page").map_or(1.0, |p| p.floor().clamp(1.0, 500.0)) as u64;
    let size = 24u64;
    let pages = found.total.div_ceil(size).max(1);
    let first = ((page - 1) * size) as usize;
    let radius = number(address, "radiusKm").map_or(40.0, |r| r.floor().clamp(1.0, 400.0));
    let numbered: Vec<(&Listing, usize)> =
        found.listings.iter().filter(|l| l.lat.is_finite()).enumerate().map(|(i, l)| (l, first + i + 1)).collect();
    let center = found.center.as_ref().map(|c| (c.lat, c.lng));

    let empty_title = t.s("empty-title", "No homes posted in this area yet");
    let empty_body = t.s("empty-body", "Be the first to post a home here, or widen the radius.");
    let lots = if found.listings.is_empty() {
        view! {
            <div class="ix-empty">
                <p class="ix-empty-h">{empty_title}</p>
                <p>{empty_body}</p>
                <a href=shell::post_link() class="ix-action">{t.s("post", "Post a listing")}</a>
            </div>
        }
        .into_any()
    } else {
        view! { <ol class="ix-lots">{found.listings.iter().enumerate().map(|(i, l)| lot_row(l, first + i + 1)).collect_view()}</ol> }
            .into_any()
    };
    let grid = if found.listings.is_empty() {
        view! {
            <div data-slot="empty-state" class="flex flex-col items-start gap-2 py-8">
                <p class="t-heading text-site-text">{empty_title}</p>
                <p class="t-body max-w-prose text-site-text-muted">{empty_body}</p>
            </div>
        }
        .into_any()
    } else {
        view! {
            <div
                data-slot="homes-list"
                data-layout="grid"
                class="grid grid-cols-[repeat(auto-fill,minmax(min(100%,240px),1fr))] gap-x-4 gap-y-6"
            >
                {found.listings.iter().map(|l| card(l, now)).collect_view()}
            </div>
        }
        .into_any()
    };
    let pager = (found.total > size).then(|| {
        view! {
            <nav class="ix-pager" aria-label=t.s("pager-label", "Pages of results")>
                <button type="button" disabled=page <= 1 data-page=(page.saturating_sub(1)).to_string()>
                    {icon(Icon::ChevronLeft, "")} " " {t.s("prev", "Prev")}
                </button>
                <span>{t.with("page-of", "Page {{page}} of {{total}}", &[("page", &page), ("total", &pages)]).into_owned()}</span>
                <button type="button" disabled=page >= pages data-page=(page + 1).to_string()>
                    {t.s("next", "Next")} " " {icon(Icon::ChevronRight, "")}
                </button>
            </nav>
        }
    });
    let segment = [("any", t.s("type-all", "All")), ("RENT", t.s("type-rent", "Rent")), ("SALE", t.s("type-buy", "Buy"))]
        .map(|(id, label)| {
            view! { <button type="button" role="radio" aria-checked=(listing_type == id).to_string() data-type=id>{label}</button> }
        })
        .collect_view();
    let chips = format::PROPERTY_TYPES
        .iter()
        .filter(|p| **p != "OTHER")
        .map(|kind| {
            let (letter, fill) = format::lot(kind);
            let on = types.split(',').any(|t| t == *kind);
            view! {
                <button type="button" class="ix-chip" aria-pressed=on.to_string() data-chip=*kind>
                    <i class=format!("hm-lot-{fill}") aria-hidden="true">{letter}</i>
                    {format::type_label(kind)}
                </button>
            }
        })
        .collect_view();
    let option =
        |value: String, label: String, selected: bool| view! { <option value=value selected=selected>{label}</option> };
    let min_beds = number(address, "minBeds");
    let beds_options = (0..5)
        .map(|b| {
            let label = if b == 0 {
                t.s("beds-studio", "Studio+").to_owned()
            } else {
                t.with("beds-min", "{{n}}+ beds", &[("n", &b)]).into_owned()
            };
            option(b.to_string(), label, min_beds == Some(b as f64))
        })
        .collect_view();
    let min_baths = number(address, "minBaths");
    let baths_options =
        (1..4).map(|b| option(b.to_string(), format!("{b}+"), min_baths == Some(b as f64))).collect_view();
    let sort = address.query("sort").unwrap_or("newest").to_owned();
    let sorts = [
        ("newest", t.s("sort-newest", "Newest")),
        ("price_asc", t.s("sort-price-asc", "Price: low to high")),
        ("price_desc", t.s("sort-price-desc", "Price: high to low")),
    ]
    .map(|(id, label)| option(id.to_owned(), label.to_owned(), sort == id))
    .collect_view();
    let chevron = || {
        icon(
            Icon::ChevronDown,
            "pointer-events-none absolute end-3 top-1/2 h-4 w-4 -translate-y-1/2 text-site-text-muted",
        )
    };
    let select = |param: &'static str, label: &'static str, any: Option<&'static str>, options: AnyView| {
        view! {
            <span class="relative block" data-slot="select-control">
                <select data-slot="select" data-param=param class=format!("{SELECT_SM} appearance-none pe-9") aria-label=label>
                    {any.map(|any| view! { <option value="">{any}</option> })}
                    {options}
                </select>
                {chevron()}
            </span>
        }
    };
    let check = |param: &'static str, label: &'static str| {
        view! {
            <label class="ix-check">
                <input type="checkbox" data-slot="checkbox" class=CHECKBOX data-param=param checked=address.query(param) == Some("1") />
                {label}
            </label>
        }
    };
    let spread = wide.as_ref().map_or(&found.listings, |w| &w.listings);
    let words = json!({
        "searching": t.s("searching", "Searching…"),
        "failed": use_t("site").s("homes-search-failed", "Search failed"),
        "radius": t.s("radius", "Radius: {{km}} km"),
    });
    let body = view! {
        <div class="hm-page hm-p-index ix" data-view="map" data-detent="half" data-homes-index data-words=words.to_string()>
            <aside class="ix-sheet" aria-label=t.s("sheet-label", "Search and results")>
                <div class="ix-grab-wrap">
                    <button
                        type="button"
                        class="ix-grab"
                        aria-expanded="true"
                        data-label=t.s("grab-label", "Results sheet: {{detent}}. Activate to change.")
                        aria-label=t.with("grab-label", "Results sheet: {{detent}}. Activate to change.", &[("detent", &"half")]).into_owned()
                    >
                        <span aria-hidden="true"></span>
                    </button>
                    <div class="ix-sheet-peek" data-swap="peek">{facts(address, &found)}</div>
                </div>
                <div class="ix-sheet-body">
                    <form class="ix-find" role="search" action="/homes">
                        <div class="ix-find-field">
                            <div class="relative w-full" data-location>
                                <div class="relative">
                                    {icon(Icon::Search, "pointer-events-none absolute start-3 top-1/2 h-4 w-4 -translate-y-1/2 text-site-text-muted")}
                                    <input
                                        data-slot="input"
                                        type="text"
                                        name="location"
                                        autocomplete="off"
                                        class=format!("{} h-11 ps-9 pe-9", super::INPUT)
                                        value=location.clone()
                                        aria-label="City, neighborhood, or ZIP"
                                        placeholder="City, neighborhood, or ZIP"
                                    />
                                    {location_clear(&location)}
                                </div>
                            </div>
                        </div>
                        <button type="submit" class="ix-find-go" aria-label=t.s("search", "Search")>{icon(Icon::Search, "")}</button>
                    </form>
                    <div class="ix-seg" role="radiogroup" aria-label=t.s("type-label", "Listing type")>{segment}</div>
                    <fieldset class="ix-legend">
                        <legend class="ix-label">{t.s("legend-title", "Built of")}</legend>
                        <div class="ix-legend-chips">{chips}</div>
                    </fieldset>
                    <div data-swap="ruler" style="display:contents">{ruler(address, spread)}</div>
                    <div class="ix-controls">
                        <label class="ix-field">
                            <span class="ix-label">{t.s("beds-label", "Bedrooms")}</span>
                            {select("minBeds", t.s("beds-label", "Bedrooms"), Some(t.s("beds-any", "Any beds")), beds_options.into_any())}
                        </label>
                        <label class="ix-field">
                            <span class="ix-label">{t.s("sort-label", "Sort")}</span>
                            {select("sort", t.s("sort-label", "Sort"), None, sorts.into_any())}
                        </label>
                    </div>
                    <details class="ix-more">
                        <summary>{t.s("more-filters", "More filters")}</summary>
                        <div class="ix-more-in">
                            <label class="ix-field">
                                <span class="ix-label">{t.s("baths-label", "Bathrooms")}</span>
                                {select("minBaths", t.s("baths-label", "Bathrooms"), Some(t.s("baths-any", "Any baths")), baths_options.into_any())}
                            </label>
                            <div class="ix-field">
                                <span class="ix-label" data-radius-label>{t.with("radius", "Radius: {{km}} km", &[("km", &radius)]).into_owned()}</span>
                                <input
                                    type="range"
                                    class="h-11 w-full cursor-pointer"
                                    style="accent-color:var(--site-accent)"
                                    min="2"
                                    max="200"
                                    step="1"
                                    value=radius.to_string()
                                    data-param="radiusKm"
                                    aria-label=t.s("radius-label", "Search radius")
                                />
                            </div>
                            {check("pets", t.s("pets-only", "Pet-friendly only"))}
                            {check("reduced", t.s("reduced-only", "Reduced in the last 30 days"))}
                        </div>
                    </details>
                    <div class="ix-lots-wrap">
                        <h2 class="ix-label ix-lots-h">{t.s("lots-title", "Lots")}</h2>
                        <div data-swap="lots" style="display:contents">{lots} {pager}</div>
                    </div>
                </div>
            </aside>
            <section
                class="ix-stage"
                data-map-label=t.s("map-label", "Map of homes")
                data-grid-label=t.s("grid-label", "Homes as a grid")
                aria-label=t.s("map-label", "Map of homes")
            >
                {plat(&numbered, center, "", false)}
                <div class="ix-gridpane" data-swap="grid" hidden>{grid}</div>
                <div class="ix-title" data-swap="title">{facts(address, &found)}</div>
            </section>
        </div>
        {widget.map(|src| view! { <script type="module" async src=src></script> })}
    }
    .into_any();
    let head = Head {
        title: "RMHHomes".to_owned(),
        description: "Rentals and houses posted by RMH members. Search, map, save, message the poster.".to_owned(),
        path: "/homes".to_owned(),
        ..Head::default()
    };
    drawn(shell::frame(body)).map(|d| d.with_head(head))
}

/// The field's own "Clear location", there while it holds text.
pub fn location_clear(value: &str) -> impl IntoView + use<> {
    view! {
        <button
            type="button"
            data-slot="button"
            data-variant="ghost"
            data-size="icon-sm"
            class=format!("{} absolute end-2.5 top-1/2 -translate-y-1/2", Variant::Ghost.class(Size::IconSm))
            aria-label="Clear location"
            title="Clear location"
            data-location-clear
            hidden=value.is_empty()
        >
            {icon(Icon::X, "")}
        </button>
    }
}
