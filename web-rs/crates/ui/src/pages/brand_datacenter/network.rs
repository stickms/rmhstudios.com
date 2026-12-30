//! The backbone as a transit diagram, with a trip planner (`NetworkPage.tsx`). The server draws it with no trip
//! chosen; choosing is `browser/brand_datacenter/`, which takes its words from the attributes written here.

use leptos::prelude::*;

use super::shared::{ROOT, desk_href, frame, names, panel_head};
use crate::calc::brand_datacenter::{CAMPUSES, map, rtt};
use crate::i18n::use_t;

const LAND: &str = include_str!("land.txt");
/// The colour of each line, A to E, and the marking that tells it apart without colour.
const LINES: [(&str, &str, &str); 5] = [
    ("A", "#7be0e0", ""),
    ("B", "#5fe0a0", "dash"),
    ("C", "#ffd166", "dot"),
    ("D", "#ff8f6b", "dash"),
    ("E", "#e08bd0", "dot"),
];

fn diagram(layout: &'static map::Layout, name: &'static str, cities: [&'static str; 6]) -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let land = (name == "wide").then(|| view! { <path class="nw-land" d=LAND aria-hidden="true"></path> });
    let lines = LINES
        .iter()
        .zip(&layout.trunk)
        .map(|(&(_, colour, mark), &(_, _, path, _))| {
            let marked = (!mark.is_empty())
                .then(|| view! { <path class="nw-line-mark" data-mark=mark d=map::path(path)></path> });
            view! {
                <g>
                    <path class="nw-line" d=map::path(path) stroke=colour></path>
                    {marked}
                </g>
            }
        })
        .collect_view();
    let tags = LINES
        .iter()
        .zip(&layout.trunk)
        .map(|(&(id, colour, _), &(a, b, _, (x, y)))| {
            view! {
                <g transform=format!("translate({x} {y})")>
                    <rect class="nw-tag-box" x="-44" y="-17" width="88" height="34" stroke=colour></rect>
                    <text class="nw-tag-id" x="-30" y="6">{id}</text>
                    <text class="nw-tag-ms" x="34" y="6" text-anchor="end">{rtt(a, b)}</text>
                </g>
            }
        })
        .collect_view();
    let stations = CAMPUSES
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let (x, y) = layout.station[i];
            let (dx, dy, anchor) = layout.name[i];
            view! {
                <g
                    class="nw-station"
                    role="button"
                    tabindex="0"
                    aria-pressed="false"
                    aria-label=format!("{} {}", c.code, cities[i])
                    data-site=i
                >
                    <circle class="nw-hit" cx=x cy=y r="30"></circle>
                    <circle class="nw-dot" cx=x cy=y r="12"></circle>
                    <text class="nw-name" x=x + dx y=y + dy text-anchor=anchor>{cities[i]}</text>
                    <text class="nw-code" x=x + dx y=y + dy + 21 text-anchor=anchor>{c.code}</text>
                </g>
            }
        })
        .collect_view();
    view! {
        <svg
            class="nw-svg"
            data-layout=name
            viewBox=layout.view_box
            role="group"
            aria-label=t.s("net-map-label", "The backbone as a transit diagram: six campus stations on five coloured trunk lines, with the round trip in milliseconds on each line.")
        >
            {land}
            <g class="nw-lines">{lines}</g>
            <g class="nw-tags" aria-hidden="true">{tags}</g>
            {stations}
        </svg>
    }
}

fn select(id: &'static str, label: &'static str, cities: [&'static str; 6]) -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let options = CAMPUSES
        .iter()
        .zip(cities)
        .enumerate()
        .map(|(i, (c, city))| view! { <option value=i>{format!("{} {city}", c.code)}</option> })
        .collect_view();
    view! {
        <label for=id>{label}</label>
        <select id=id class="nw-select">
            <option value="">{t.s("net-trip-any", "Choose a campus")}</option>
            {options}
        </select>
    }
}

fn board() -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let cities = names().map(|name| name.split([',', '،']).next().unwrap_or(name).trim());
    let pick = t.s("net-trip-pick", "Choose two stations on the diagram, or use the lists.");
    let vars: [(&str, &dyn std::fmt::Display); 5] =
        [("a", &"%a%"), ("b", &"%b%"), ("ms", &"%ms%"), ("via", &"%via%"), ("direct", &"%direct%")];
    view! {
        <section class="nw-board" aria-label=t.s("net-board-label", "Backbone diagram and trip planner")>
            <div class="nw-plate">
                {diagram(&map::WIDE, "wide", cities)}
                {diagram(&map::TALL, "tall", cities)}
                <ul class="nw-key" aria-label=t.s("net-key", "Key")>
                    <li>
                        <b>"400G"</b>
                        " " {t.s("net-stat-backbone-desc", "Between campuses, diverse paths")}
                    </li>
                    <li>
                        <b>"640+"</b>
                        " " {t.with("net-stat-peers-desc-v2", "Settlement-free, {{n}} exchanges", &[("n", &9)])}
                    </li>
                    <li>
                        <b>"4"</b>
                        " " {t.s("net-stat-transit-desc", "Providers, so none holds a route")}
                    </li>
                    <li>
                        <b>"18 Tbps"</b>
                        " " {t.s("net-stat-scrub-desc", "Mitigation capacity, always on")}
                    </li>
                    <li class="nw-key-unit">{t.s("net-key-unit", "Figures on the lines: median round trip, ms")}</li>
                </ul>
            </div>
            <aside class="nw-trip" aria-labelledby="nw-trip-h">
                <h2 id="nw-trip-h" class="nw-h2">{t.s("net-trip-title", "Plan a trip")}</h2>
                <div class="nw-sel">
                    {select("nw-from", t.s("net-matrix-from", "From"), cities)}
                    {select("nw-to", t.s("net-trip-to", "To"), cities)}
                </div>
                <div
                    class="nw-result"
                    role="status"
                    aria-live="polite"
                    data-via=t.with("net-trip-via", "{{a}} to {{b}}: {{ms}} ms through {{via}}. The direct pair is {{direct}} ms.", &vars)
                    data-direct=t.with("net-trip-direct", "{{a}} to {{b}}: {{ms}} ms, direct.", &vars)
                    data-pick-to=t.with("net-trip-pick-to", "From {{a}}. Choose where to.", &vars)
                    data-pick=pick
                    data-here=t.with("net-here", "From {{a}}", &vars)
                    data-relay=t.s("net-via-flag", "by relay")
                    data-note=t.s("net-via-note", "↷ marks a trip quicker by relay than direct.")
                >
                    <p class="nw-summary">{pick}</p>
                </div>
            </aside>
        </section>
    }
}

fn matrix() -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let head = CAMPUSES.iter().map(|c| view! { <th scope="col">{c.code}</th> }).collect_view();
    let rows = (0..CAMPUSES.len())
        .map(|a| {
            let cells = (0..CAMPUSES.len())
                .map(|b| view! { <td>{rtt(a, b).map_or_else(|| "—".to_string(), |ms| ms.to_string())}</td> })
                .collect_view();
            view! {
                <tr>
                    <th scope="row">{CAMPUSES[a].code}</th>
                    {cells}
                </tr>
            }
        })
        .collect_view();
    let caption = t.s("net-matrix-caption", "Median round-trip time, milliseconds · 90-day sample");
    // The five shortest links that join all six campuses (`trunks()`).
    let list =
        "DUB-02 FRA-03 21 ms, ASH-01 PDX-01 61 ms, ASH-01 DUB-02 68 ms, ASH-01 GRU-01 118 ms, FRA-03 SIN-01 162 ms";
    view! {
        <section class="nw-sec nw-lines-sec" aria-labelledby="nw-s1">
            <h2 id="nw-s1" class="nw-h2">{t.s("net-s1-heading", "The matrix, measured rather than modelled")}</h2>
            <p class="nw-text">
                {t.s("net-s1-lede", "Median round trip between campuses over the backbone, sampled every minute for the last ninety days. These are the numbers a replication design should be built against — not great-circle distance divided by the speed of light in glass.")}
            </p>
            <p class="nw-text">
                {t.with("net-trunks-note", "The five lines are the five shortest links that join all six campuses: {{list}}.", &[("list", &list)])}
            </p>
            <details class="nw-details">
                <summary>{t.s("net-table-toggle", "Read it as a table")}</summary>
                <div class="nw-table-wrap">
                    <table class="nw-table">
                        <caption
                            data-plain=caption
                            data-lit=t.with("net-matrix-caption-lit", "Median round-trip time, milliseconds · 90-day sample · {{code}} lit", &[("code", &"%code%")])
                        >
                            {caption}
                        </caption>
                        <thead>
                            <tr>
                                <th scope="col">{t.s("net-matrix-from", "From")}</th>
                                {head}
                            </tr>
                        </thead>
                        <tbody>{rows}</tbody>
                    </table>
                </div>
            </details>
        </section>
    }
}

pub fn page() -> AnyView {
    let t = use_t("c-rmh-datacenter");
    let routes = [
        ("1", t.s("net-c1-name", "Blended IP transit"), t.s("net-c1-desc", "Four upstreams and 640+ settlement-free peers, blended by a route optimiser that prefers the shortest measured path rather than the cheapest one. Commit by the gigabit, burst to 95th percentile.")),
        ("2", t.s("net-c2-name", "Cloud on-ramps"), t.s("net-c2-desc", "Direct private circuits into the major public clouds from every campus, provisioned in a day, so a hybrid estate is a VLAN rather than a VPN over the open internet.")),
        ("3", t.s("net-c3-name", "Cross-connects"), t.s("net-c3-desc", "Single-mode fibre to any other tenant or carrier in the building for a one-time install fee. No recurring rent, and the patch is documented in your portal with both ends named.")),
        ("4", t.s("net-c4-name", "Bring your own AS"), t.s("net-c4-desc", "Announce your own prefixes over our ports, or land your own carriers in your own cage. Buying space here does not oblige you to buy bandwidth here.")),
    ]
    .map(|(id, name, desc)| {
        view! {
            <li>
                <span class="nw-bullet" aria-hidden="true">{id}</span>
                <h3 class="nw-h3">{name}</h3>
                <p class="nw-text">{desc}</p>
            </li>
        }
    })
    .into_iter()
    .collect_view();
    let ddos = [
        (t.s("net-ddos-capacity", "Capacity"), t.s("net-ddos-capacity-desc", "18 Tbps of scrubbing across six centres, sized against the largest attack seen on the internet rather than the largest we have taken.")),
        (t.s("net-ddos-detect", "Detection"), t.s("net-ddos-detect-desc", "Flow telemetry sampled at every border, with automatic diversion inside 10 seconds of a signature crossing threshold.")),
        (t.s("net-ddos-l7", "Application layer"), t.s("net-ddos-l7-desc", "Optional reverse proxy with rate limiting and bot scoring, for the attacks that arrive as valid requests at a plausible rate.")),
        (t.s("net-ddos-report", "Afterwards"), t.s("net-ddos-report-desc", "A written incident report within one working day, including what got through, not only what was stopped.")),
    ]
    .map(|(term, body)| {
        view! {
            <div>
                <dt>{term}</dt>
                <dd>{body}</dd>
            </div>
        }
    })
    .into_iter()
    .collect_view();
    let main = view! {
        <div class="nw-page">
            <header class="nw-head">
                {panel_head("network", None)}
                <h1 class="nw-h1">{t.s("net-description", "One autonomous system across six campuses, and the latency between them.")}</h1>
                <p class="nw-lede">
                    {t.s("net-lede", "The campuses are not six unrelated facilities that happen to share a logo. They sit on one autonomous system with lit fibre between them, so traffic between two RMH halls never touches the public internet and is never billed as egress.")}
                </p>
            </header>
            {board()}
            {matrix()}
            <section class="nw-sec nw-service" aria-labelledby="nw-s2">
                <h2 id="nw-s2" class="nw-h2">{t.s("net-s2-heading", "How traffic actually leaves the building")}</h2>
                <ol class="nw-routes">{routes}</ol>
            </section>
            <section class="nw-sec nw-alerts" aria-labelledby="nw-s3">
                <h2 id="nw-s3" class="nw-h2">{t.s("net-s3-heading", "Mitigation that is on before the page loads")}</h2>
                <p class="nw-text">
                    {t.s("net-s3-lede", "Volumetric scrubbing is always in path rather than triggered by a support ticket, because a mitigation that starts after a human notices has already missed the first four minutes.")}
                </p>
                <dl class="nw-dl">{ddos}</dl>
            </section>
            <footer class="nw-peer">
                <h2 class="nw-h2">{t.s("net-cta-heading", "Open peering policy")}</h2>
                <p class="nw-text">
                    {t.s("net-cta-body", "We peer with anyone at any exchange we are on, with no ratio requirement and no minimum traffic. Send a note and a PeeringDB entry and it will be up within a week.")}
                </p>
                <div class="nw-peer-row">
                    <a href=desk_href("Peering") class="nw-btn">{t.s("net-cta-button", "Ask about peering")}</a>
                    <a class="nw-mail nw-mono" href="mailto:peering@rmhdatacenter.com">"peering@rmhdatacenter.com"</a>
                </div>
            </footer>
        </div>
    };
    frame("network", &format!("{ROOT}/network"), main)
}
