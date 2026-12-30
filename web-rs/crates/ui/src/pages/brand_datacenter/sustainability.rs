//! The long read on supply, heat and water (`SustainabilityPage.tsx`). Which chart the side panel shows as the
//! chapters pass is `browser/brand_datacenter/`.

use leptos::prelude::*;

use super::shared::{ROOT, campus_href, desk_href, frame, names, panel_head, supply_label};
use crate::calc::brand_datacenter::{CAMPUSES, percent, total_mw, weighted};
use crate::i18n::use_t;

const COLS: usize = 13;
const PITCH: usize = 30;
const HEAT_GWH: usize = 14;

/// One cell per contracted megawatt, grouped by campus, each the kind of its supply.
fn cells() -> Vec<&'static str> {
    let mut out = Vec::new();
    for c in &CAMPUSES {
        let green = (c.renewable * f64::from(c.megawatts)).round() as u32;
        for i in 0..c.megawatts {
            out.push(if i < green || c.supply != "solar-import" { c.supply } else { "grid" });
        }
    }
    out
}

fn waffle() -> AnyView {
    let t = use_t("c-rmh-datacenter");
    let all = cells();
    let rows = all.len().div_ceil(COLS);
    let squares = all
        .iter()
        .enumerate()
        .map(|(i, &kind)| {
            view! {
                <rect
                    class="su-cell dc-seg"
                    data-kind=kind
                    style=format!("--i:{i}")
                    x=(i % COLS) * PITCH + 2
                    y=(i / COLS) * PITCH + 2
                    width=PITCH - 5
                    height=PITCH - 5
                ></rect>
            }
        })
        .collect_view();
    let legend = ["wind-ppa", "solar-wind-ppa", "solar-import", "hydro", "spot-grid", "grid"]
        .into_iter()
        .filter_map(|kind| {
            let count = all.iter().filter(|&&k| k == kind).count();
            let label = if kind == "grid" {
                t.s("sus-cell-grid", "Grid power, not contracted green")
            } else {
                supply_label(kind)
            };
            (count > 0).then(|| {
                view! {
                    <li>
                        <svg viewBox="0 0 22 22" aria-hidden="true">
                            <rect class="su-cell" data-kind=kind x="1" y="1" width="20" height="20"></rect>
                        </svg>
                        <span>
                            <b>{format!("{count} MW")}</b>
                            " " {label}
                        </span>
                    </li>
                }
            })
        })
        .collect_view();
    view! {
        <div class="su-waffle-wrap">
            <svg
                class="su-waffle"
                data-dc-light=""
                style="--dc-step:8ms"
                viewBox=format!("0 0 {} {}", COLS * PITCH, rows * PITCH)
                role="img"
                aria-label=t.with("sus-waffle-alt", "{{n}} cells, one per contracted megawatt, coloured and patterned by where the power comes from.", &[("n", &all.len())])
            >
                {squares}
            </svg>
            <ul class="su-legend">{legend}</ul>
        </div>
    }
    .into_any()
}

fn heat_flow() -> AnyView {
    let t = use_t("c-rmh-datacenter");
    let bars = (0..HEAT_GWH)
        .map(|i| view! { <rect class="su-bar dc-seg" style=format!("--i:{i}") x=100 + i * 20 y="42" width="15" height="36"></rect> })
        .collect_view();
    let homes = (0..13)
        .map(|i| {
            let at = i * 36;
            view! { <path class="su-home" d=format!("M{} 112V100L{} 91L{} 100V112Z", 6 + at, 16 + at, 26 + at)></path> }
        })
        .collect_view();
    view! {
        <div class="su-heat">
            <p class="su-big">
                {HEAT_GWH} " " <span>"GWh"</span>
            </p>
            <svg
                class="su-flow"
                data-dc-light=""
                viewBox="0 0 480 120"
                role="img"
                aria-label=t.with("sus-flow-alt", "Frankfurt’s {{n}} GWh a year, drawn as {{n}} equal bars flowing from the hall into the municipal heating loop at 42 °C.", &[("n", &HEAT_GWH)])
            >
                <rect class="su-hall" x="2" y="30" width="86" height="60"></rect>
                <text x="45" y="64" text-anchor="middle" class="su-svgt">"FRA-03"</text>
                {bars}
                <path class="su-arrow" d="M392 60H414M404 50l12 10-12 10"></path>
                <text x="478" y="64" text-anchor="end" class="su-svgt">"42 °C"</text>
                <text x="100" y="26" class="su-svgt su-muted">{t.s("sus-flow-gwh", "one bar is 1 GWh")}</text>
                {homes}
            </svg>
            <p class="su-cap">{t.s("sus-homes", "One roof is about 100 homes. About 1,300 homes through a German winter.")}</p>
        </div>
    }
    .into_any()
}

fn wue_rail() -> AnyView {
    let t = use_t("c-rmh-datacenter");
    let mut sorted: Vec<usize> = (0..CAMPUSES.len()).collect();
    sorted.sort_by(|&a, &b| CAMPUSES[a].wue.total_cmp(&CAMPUSES[b].wue));
    let x = |v: f64| 24.0 + (v / 0.6) * 432.0;
    let fleet = weighted(|c| c.wue);
    let worst = sorted.last().copied().unwrap_or_default();
    let worst_v = format!("{:.2}", CAMPUSES[worst].wue);
    let ticks = [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6]
        .map(|v: f64| {
            view! {
                <g>
                    <path class="su-rail-tick" d=format!("M{} 89V101", x(v))></path>
                    <text class="su-svgt su-muted" x=x(v) y="124" text-anchor="middle">{format!("{v:.1}")}</text>
                </g>
            }
        })
        .into_iter()
        .collect_view();
    let dots = sorted
        .iter()
        .enumerate()
        .map(|(i, &n)| {
            let c = &CAMPUSES[n];
            let up = i % 2 == 0;
            let is_worst = n == worst;
            let word = is_worst.then(|| {
                view! {
                    <text class="su-svgt su-worst" x=x(c.wue) y=if up { 62 } else { 172 } text-anchor="end">
                        {format!("{} {:.2}", t.s("sus-worst", "worst"), c.wue)}
                    </text>
                }
            });
            view! {
                <g>
                    <circle
                        class="su-dot"
                        data-worst=is_worst.then_some("true")
                        cx=x(c.wue)
                        cy="95"
                        r=if is_worst { 9 } else { 7 }
                    ></circle>
                    <text class="su-svgt su-code" x=x(c.wue) y=if up { 78 } else { 152 } text-anchor="middle">{c.code}</text>
                    {word}
                </g>
            }
        })
        .collect_view();
    view! {
        <div class="su-wue">
            <p class="su-big">
                {format!("{fleet:.2}")} " " <span>"L/kWh"</span>
            </p>
            <svg
                class="su-rail"
                viewBox="0 0 480 190"
                role="img"
                aria-label=t.with("sus-rail-alt", "Water per kWh of IT load, per campus, on a rail from 0 to 0.6 litres. The worst is {{code}} at {{v}}.", &[("code", &CAMPUSES[worst].code), ("v", &worst_v)])
            >
                <path class="su-rail-line" d="M24 95H456"></path>
                {ticks}
                <path class="su-fleet" d=format!("M{} 62V128", x(fleet))></path>
                <text class="su-svgt" x=x(fleet) y="52" text-anchor="middle">{format!("{} {fleet:.2}", t.s("sus-fleet", "fleet"))}</text>
                {dots}
            </svg>
        </div>
    }
    .into_any()
}

fn three() -> AnyView {
    let t = use_t("c-rmh-datacenter");
    let sin = &CAMPUSES[2];
    let gru = &CAMPUSES[5];
    let limit = |big: String, words: &'static str| {
        view! {
            <li>
                <p class="su-big">{big}</p>
                <p>{words}</p>
            </li>
        }
    };
    view! {
        <ol class="su-three">
            {limit(format!("{}%", percent(gru.renewable)), t.s("sus-limit-gru", "São Paulo buys spot grid power. Brazil’s grid is mostly hydro, but we did not contract it, so it counts as 0% here."))}
            {limit(format!("{:.2}", sin.pue), t.s("sus-limit-sin", "Singapore is 70% renewable and carries the estate’s worst PUE, 1.28. There is not enough land on the island for more solar, and a tropical hall will not post a Dublin number."))}
            {limit("0".into(), t.s("sus-limit-offsets", "No offsets and no unbundled certificates are counted anywhere on this page. A figure that needs one to look good is printed without it."))}
        </ol>
    }
    .into_any()
}

fn chart(chapter: u32) -> AnyView {
    match chapter {
        1 => waffle(),
        2 => heat_flow(),
        3 => wue_rail(),
        _ => three(),
    }
}

fn chapter(
    n: u32,
    label: &'static str,
    heading: &'static str,
    quote: String,
    rest: impl IntoView + 'static,
) -> impl IntoView {
    let (id, labelled) = (format!("su-c{n}"), format!("su-c{n}"));
    view! {
        <section class="su-chapter" data-chapter=n aria-labelledby=labelled>
            <p class="dc-label su-no">{label}</p>
            <h2 id=id class="su-h2">{heading}</h2>
            <p class="su-quote">{quote}</p>
            <div class="su-inline">{chart(n)}</div>
            {rest.into_view()}
        </section>
    }
}

fn table() -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let names = names();
    let rows = CAMPUSES
        .iter()
        .enumerate()
        .map(|(i, c)| {
            view! {
                <tr>
                    <th scope="row">
                        <a href=campus_href(c.id) class="su-link">
                            <span class="su-mono">{c.code}</span>
                            " " {names[i]}
                        </a>
                    </th>
                    <td>{supply_label(c.supply)}</td>
                    <td class="is-num">{c.megawatts}</td>
                    <td class="is-num">{format!("{}%", percent(c.renewable))}</td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <div class="su-table-wrap">
            <table class="su-table">
                <caption>{t.s("sus-table-caption", "Power sourcing per campus")}</caption>
                <thead>
                    <tr>
                        <th scope="col">{t.s("cool-th-campus", "Campus")}</th>
                        <th scope="col">{t.s("campus-supply", "Power supply")}</th>
                        <th scope="col" class="is-num">{t.s("sus-th-mw", "MW")}</th>
                        <th scope="col" class="is-num">{t.s("campus-renewable", "Renewable share")}</th>
                    </tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
        </div>
    }
}

fn open() -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let heat: u32 = CAMPUSES.iter().map(|c| c.heat_export_gwh).sum();
    let figure = |key: &'static str, value: String, note: &'static str| {
        view! {
            <div>
                <dt>{key}</dt>
                <dd>{value}</dd>
                <dd class="su-note">{note}</dd>
            </div>
        }
    };
    view! {
        <header class="su-open">
            {panel_head("sustainability", None)}
            <p class="dc-label su-kicker su-kicker-q">{t.s("sus-open-kicker", "The number we would rather not print")}</p>
            <p class="su-zero" aria-hidden="true">"0%"</p>
            <p class="su-open-line">
                {t.s("sus-open-line", "That is the renewable share of São Paulo’s power. The other two are in chapter four.")}
            </p>
            <h1 class="su-h1">{t.s("sus-title", "Power we can name, heat that goes somewhere, water we count.")}</h1>
            <p class="su-lede">
                {t.s("sus-lede", "A datacenter’s footprint is mostly the electricity it buys and the water it evaporates. We publish both per campus, weighted by load, with the campus that flatters us least on the same page as the one that flatters us most.")}
            </p>
            <dl class="su-fleet-figs">
                {figure(t.s("pow-stat-renew", "Renewable"), format!("{}%", percent(weighted(|c| c.renewable))), t.s("pow-stat-renew-desc", "On PPAs, not unbundled certificates"))}
                {figure(t.s("pow-stat-pue", "Fleet PUE"), format!("{:.2}", weighted(|c| c.pue)), t.s("pow-stat-pue-desc", "Trailing twelve months, weighted by load"))}
                {figure(t.s("pow-stat-wue", "Fleet WUE"), format!("{:.2}", weighted(|c| c.wue)), t.s("pow-stat-wue-desc", "Litres of water per kWh of IT load"))}
                {figure(t.s("pow-stat-heat", "Heat exported"), format!("{heat} GWh"), t.s("pow-stat-heat-desc", "Into district heating, last twelve months"))}
            </dl>
        </header>
    }
}

pub fn page() -> AnyView {
    let t = use_t("c-rmh-datacenter");
    let renewable: f64 = CAMPUSES.iter().map(|c| c.renewable * f64::from(c.megawatts)).sum();
    let supply = t
        .with(
            "sus-supply-lede",
            "{{renewable}} of {{total}} contracted megawatts are bought on renewable power purchase agreements or a utility’s own hydro. The rest is grid power, and it is reported as grid power.",
            &[("renewable", &(renewable.round() as u32)), ("total", &total_mw())],
        )
        .into_owned();
    let heat = view! {
        <h3 class="su-h3">{t.s("pow-heat-fra", "Frankfurt · 42 °C out")}</h3>
        <p class="su-p">
            {t.s("pow-heat-fra-desc", "Recovered water leaves FRA-03 into the municipal heating loop at 42 °C, roughly 14 GWh over the last twelve months — about 1,300 homes through a German winter.")}
        </p>
    };
    let generators = view! {
        <h3 class="su-h3">{t.s("sus-gen-term", "Generators")}</h3>
        <p class="su-p">
            {t.s("sus-gen-desc", "Diesel plant is run monthly under load and twice a year at full output, which is real fuel burnt for a real reason. Those hours are in the carbon figure each customer receives, not left out of it.")}
        </p>
    };
    let panel = (1..=4u32)
        .map(|n| view! { <figure class="su-chart" data-active=(n == 1).to_string()>{chart(n)}</figure> })
        .collect_view();
    let main = view! {
        <div class="su-page">
            <svg class="su-defs" width="0" height="0" aria-hidden="true" focusable="false">
                <defs>
                    <pattern id="su-p-solar" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
                        <rect width="6" height="6" fill="#101214"></rect>
                        <rect width="2.6" height="6" fill="#ffb347"></rect>
                    </pattern>
                    <pattern id="su-p-grid" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
                        <rect width="6" height="6" fill="#101214"></rect>
                        <rect width="2" height="6" fill="#a3acb3"></rect>
                    </pattern>
                    <pattern id="su-p-spot" width="6" height="6" patternUnits="userSpaceOnUse">
                        <rect width="6" height="6" fill="#101214"></rect>
                        <path d="M0 0L6 6M6 0L0 6" stroke="#a3acb3" stroke-width="1.4"></path>
                    </pattern>
                </defs>
            </svg>
            {open()}
            <div class="su-grid">
                <div class="su-text">
                    {chapter(1, t.s("sus-ch-1", "Chapter one"), t.s("sus-supply-heading", "Where each campus buys its electricity"), supply, table())}
                    {chapter(
                        2,
                        t.s("sus-ch-2", "Chapter two"),
                        t.s("pow-s4-heading", "The heat has somewhere to go"),
                        t.s("pow-s4-lede", "A datacenter converts almost all of its electricity into low-grade heat. Rejecting that to the sky is the default; selling it into a district loop is better, and at Frankfurt it is what happens.").to_string(),
                        heat,
                    )}
                    {chapter(
                        3,
                        t.s("sus-ch-3", "Chapter three"),
                        t.s("pow-heat-water", "Water, counted"),
                        t.s("pow-heat-water-desc", "Fleet WUE is 0.31 L/kWh and Hillsboro is 0.21. Evaporative cooling trades water for electricity, so publishing PUE without WUE tells only the flattering half of that trade.").to_string(),
                        generators,
                    )}
                    {chapter(
                        4,
                        t.s("sus-ch-4", "Chapter four"),
                        t.s("sus-limits-heading", "The three numbers we would rather not print"),
                        t.s("sus-limits-kicker", "What we do not claim").to_string(),
                        (),
                    )}
                </div>
                <aside class="su-panel" aria-label=t.s("sus-panel", "Chart for the chapter you are reading")>{panel}</aside>
            </div>
            <footer class="su-cta">
                <h2 class="su-cta-h">{t.s("pow-cta-heading", "Your share of all of this, monthly")}</h2>
                <p class="su-lede">
                    {t.s("pow-cta-body", "Customers get their own energy, water and carbon attribution against measured load rather than a floor-space ratio — the numbers a sustainability report can actually be built from.")}
                </p>
                <div class="su-cta-row">
                    <a href=desk_href("Sustainability reporting") class="su-btn">{t.s("pow-cta-button", "Ask for a sample report")}</a>
                    <a href=format!("{ROOT}/cooling") class="su-link-u">{t.s("sus-to-cooling", "How each hall is cooled")}</a>
                </div>
            </footer>
        </div>
    };
    frame("sustainability", &format!("{ROOT}/sustainability"), main)
}
