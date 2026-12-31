//! The power train as a one-line drawing you walk (`PowerPage.tsx`). Losing the utility and the pinned scroll are
//! `browser/brand_datacenter/`; the sheets of the other two feed states wait in `<template>`s for it.

use leptos::prelude::*;

use super::power_drawing::{Feed, segment};
use super::shared::{ROOT, campus_href, desk_href, frame, names, panel_head};
use crate::calc::brand_datacenter::{CAMPUSES, PUE_TARGET, percent, weighted};
use crate::i18n::use_t;

fn walk() -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let stations = [
        ("train-utility", t.s("pow-utility", "Utility"), t.s("pow-utility-desc", "Two feeds from separate substations on separate transmission paths at the four largest campuses; a single feed with a second ring connection at the two smallest.")),
        ("train-ups", t.s("pow-ups", "UPS"), t.s("pow-ups-desc", "Two independent 2N lithium-ion trains per hall, each holding the full load for eight minutes — long enough for the generators, and short enough that nobody is tempted to treat the battery as a plan.")),
        ("train-generation", t.s("pow-gen", "Generation"), t.s("pow-gen-desc", "N+1 diesel plant with 72 hours of fuel on site and two contracted resupply routes. Started under load monthly and run to full rated output twice a year.")),
        ("train-distribution", t.s("pow-dist", "Distribution"), t.s("pow-dist-desc", "A+B busway to every cabinet, metered per outlet, with the readings exposed in the portal and over the API at one-minute resolution.")),
    ];
    let sheets = stations
        .into_iter()
        .enumerate()
        .map(|(i, (id, label, body))| {
            view! {
                <article id=id class="pw-station" style=format!("--pw-i:{i}")>
                    <div class="pw-draw">
                        <svg class="pw-svg" viewBox="0 0 1000 560" aria-hidden="true">{segment(i, Feed::Live)}</svg>
                        <p class="pw-n">{format!("{:02}", i + 1)}</p>
                        <h3 class="pw-title">{label}</h3>
                        <p class="pw-note">{body}</p>
                    </div>
                </article>
            }
        })
        .collect_view();
    // The other states of each sheet, for the toggle.
    let spares = [("lost", Feed::Lost), ("gen", Feed::Gen)]
        .map(|(name, feed)| {
            (0..4)
                .map(|i| {
                    view! {
                        <template data-sheet=i data-feed=name>
                            <svg>{segment(i, feed)}</svg>
                        </template>
                    }
                })
                .collect_view()
        })
        .into_iter()
        .collect_view();
    let status = |live: &'static str, lost: &'static str, carried: &'static str| {
        view! { <li data-lost=lost data-gen=carried data-live=live>{live}</li> }
    };
    let dead = t.s("pow-st-a-dead", "A feed: dead, breaker open");
    view! {
        <section class="pw-walk" aria-labelledby="pw-s1">
            <div class="pw-walk-head">
                <h2 id="pw-s1" class="pw-h2">{t.s("pow-s1-heading", "From the substation to the PDU")}</h2>
                <p class="pw-lede">
                    {t.s("pow-s1-lede", "Every hall is fed by two independent paths from the utility to the cabinet, and each path is sized to carry the whole load on its own. Concurrent maintainability is the design goal: any component can be taken out for work with the hall still running on the other side.")}
                </p>
            </div>
            <div class="pw-scene" data-pin="off" data-feed="live">
                <div class="pw-stick">
                    <div class="pw-ctl">
                        <button
                            type="button"
                            class="pw-toggle"
                            aria-pressed="false"
                            data-lose=t.s("pow-lose", "Lose the utility")
                            data-restore=t.s("pow-restore", "Restore the utility")
                        >
                            <svg class="pw-toggle-sym" viewBox="0 0 24 24" aria-hidden="true">
                                <rect x="3" y="3" width="18" height="18"></rect>
                                <path d="M7 7L17 17M7 17L17 7"></path>
                            </svg>
                            {t.s("pow-lose", "Lose the utility")}
                        </button>
                        <ul class="pw-status" role="status" aria-live="polite">
                            {status(t.s("pow-st-a-live", "A feed: live"), dead, dead)}
                            {status(
                                t.s("pow-st-ups-live", "A UPS: charged, on standby"),
                                t.s("pow-st-ups-hold", "A UPS: holding the hall on battery, 8 minutes in hand"),
                                t.s("pow-st-ups-rest", "A UPS: relieved, recharging"),
                            )}
                            {status(
                                t.s("pow-st-gen-ready", "Generator A: ready"),
                                t.s("pow-st-gen-start", "Generator A: starting, takes the load in about 10 seconds"),
                                t.s("pow-st-gen-carry", "Generator A: carrying the hall"),
                            )}
                            <li>{t.s("pow-st-cab", "Cabinet: lit on the B path throughout")}</li>
                        </ul>
                    </div>
                    <p class="dc-label pw-pan" aria-hidden="true">
                        {t.s("pow-pan", "Drag the drawing sideways: the feeds run on to the right")}
                    </p>
                    <div
                        class="pw-view"
                        tabindex="0"
                        role="region"
                        aria-label=t.s("pow-region-label", "The one-line drawing of the power train, scrollable sideways")
                    >
                        <div class="pw-track">{sheets}</div>
                    </div>
                    <dl class="pw-tbh" aria-hidden="true">
                        <div class="pw-tbh-t">
                            <dt>{t.s("pow-tb-title", "MAIN POWER TRAIN, ONE-LINE")}</dt>
                        </div>
                        <div>
                            <dt>{t.s("pow-tb-sheet", "SHEET")}</dt>
                            <dd>"E-101 – E-104"</dd>
                        </div>
                        <div>
                            <dt>{t.s("pow-tb-scale", "SCALE")}</dt>
                            <dd>{t.s("pow-tb-scale-v", "NONE")}</dd>
                        </div>
                        <div>
                            <dt>{t.s("pow-tb-rev", "REV")}</dt>
                            <dd>"C"</dd>
                        </div>
                    </dl>
                </div>
                {spares}
            </div>
        </section>
    }
}

fn efficiency() -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let names = names();
    let mut ranked: Vec<usize> = (0..CAMPUSES.len()).collect();
    ranked.sort_by(|&a, &b| CAMPUSES[a].pue.total_cmp(&CAMPUSES[b].pue));
    let worst = ranked.last().copied();
    let rows = ranked
        .into_iter()
        .map(|i| {
            let c = &CAMPUSES[i];
            let flag = (Some(i) == worst).then(|| view! { <span class="pw-worst">{t.s("pow-worst", "worst")}</span> });
            view! {
                <li data-over=(c.pue > PUE_TARGET).then_some("true")>
                    <a href=campus_href(c.id) class="pw-pue-row">
                        <span class="pw-pue-name">
                            <span class="pw-mono">{c.code}</span>
                            " " {names[i]} {flag}
                        </span>
                        <span class="pw-pue-bar" data-dc-light="" aria-hidden="true">
                            <span class="dc-fill" style=format!("inline-size:{}%;--n:20", ((c.pue - 1.0) / 0.4) * 100.0)></span>
                        </span>
                        <span class="pw-mono pw-pue-v">{format!("{:.2}", c.pue)}</span>
                    </a>
                </li>
            }
        })
        .collect_view();
    let stat = |key: &'static str, value: String| {
        view! {
            <div>
                <dt>{key}</dt>
                <dd>{value}</dd>
            </div>
        }
    };
    let heat: u32 = CAMPUSES.iter().map(|c| c.heat_export_gwh).sum();
    view! {
        <section class="pw-eff" aria-labelledby="pw-s2">
            <div class="pw-eff-head">
                <h2 id="pw-s2" class="pw-h2">{t.s("pow-s2-heading", "PUE per campus, worst included")}</h2>
                <p class="pw-lede">
                    {t.s("pow-s2-lede", "Singapore is the outlier and stays on the list. A tropical hall running 40 kW cabinets on liquid will never post a Dublin number, and hiding it behind a fleet average would misrepresent both.")}
                </p>
                <dl class="pw-stats">
                    {stat(t.s("pow-stat-pue", "Fleet PUE"), format!("{:.2}", weighted(|c| c.pue)))}
                    {stat(t.s("pow-stat-renew", "Renewable"), format!("{}%", percent(weighted(|c| c.renewable))))}
                    {stat(t.s("pow-stat-wue", "Fleet WUE"), format!("{:.2}", weighted(|c| c.wue)))}
                    {stat(t.s("pow-stat-heat", "Heat exported"), format!("{heat} GWh"))}
                </dl>
            </div>
            <div>
                <ol class="pw-pue">{rows}</ol>
                <p class="pw-note-s">
                    {t.s("pow-s2-note-v3", "The bar is total facility power divided by IT load, measured at the utility intake and averaged over the trailing twelve months, drawn from 1.00 to a 1.40 floor. A shorter bar is a better ratio, and a campus above the 1.20 target is marked.")}
                </p>
            </div>
        </section>
    }
}

pub fn page() -> AnyView {
    let t = use_t("c-rmh-datacenter");
    let main = view! {
        <div class="pw-page">
            <div class="dc-stripe" aria-hidden="true"></div>
            <header class="pw-intro">
                {panel_head("power", None)}
                <h1 class="pw-h1">{t.s("pow-title-power", "Power")}</h1>
                <p class="pw-deck">{t.s("pow-description", "Where the watts go, published per campus with the worst one included.")}</p>
                <p class="pw-lede">
                    {t.s("pow-lede-power", "Two utility feeds, two UPS trains, two generator plants and two paths to every cabinet, either of which can fail on its own. Everything below is a trailing twelve-month figure, which means it includes the heat waves.")}
                </p>
            </header>
            {walk()}
            {efficiency()}
            <section class="pw-heat" aria-labelledby="pw-s4">
                <div>
                    <h2 id="pw-s4" class="pw-h2">{t.s("pow-s4-heading", "The heat has somewhere to go")}</h2>
                    <p class="pw-lede">
                        {t.s("pow-s4-lede", "A datacenter converts almost all of its electricity into low-grade heat. Rejecting that to the sky is the default; selling it into a district loop is better, and at Frankfurt it is what happens.")}
                    </p>
                </div>
                <dl class="pw-defs">
                    <div>
                        <dt>{t.s("pow-heat-fra", "Frankfurt · 42 °C out")}</dt>
                        <dd>{t.s("pow-heat-fra-desc", "Recovered water leaves FRA-03 into the municipal heating loop at 42 °C, roughly 14 GWh over the last twelve months — about 1,300 homes through a German winter.")}</dd>
                    </div>
                    <div>
                        <dt>{t.s("pow-heat-water", "Water, counted")}</dt>
                        <dd>{t.s("pow-heat-water-desc", "Fleet WUE is 0.31 L/kWh and Hillsboro is 0.21. Evaporative cooling trades water for electricity, so publishing PUE without WUE tells only the flattering half of that trade.")}</dd>
                    </div>
                    <div class="pw-links">
                        <a href=format!("{ROOT}/cooling") class="pw-link">{t.s("pow-to-cooling", "The three cooling loops, and the thermal window")}</a>
                        <a href=format!("{ROOT}/sustainability") class="pw-link">{t.s("pow-to-sustainability", "Where every campus buys its power")}</a>
                    </div>
                </dl>
            </section>
            <section class="pw-cta" aria-labelledby="pw-cta-h">
                <h2 id="pw-cta-h" class="pw-h2">{t.s("pow-cta-heading", "Your share of all of this, monthly")}</h2>
                <p class="pw-lede">
                    {t.s("pow-cta-body", "Customers get their own energy, water and carbon attribution against measured load rather than a floor-space ratio — the numbers a sustainability report can actually be built from.")}
                </p>
                <a href=desk_href("Sustainability reporting") class="pw-btn">{t.s("pow-cta-button", "Ask for a sample report")}</a>
            </section>
            <div class="dc-stripe" aria-hidden="true"></div>
        </div>
    };
    frame("power", &format!("{ROOT}/power"), main)
}
