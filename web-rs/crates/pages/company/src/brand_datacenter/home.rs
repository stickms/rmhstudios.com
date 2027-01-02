//! The overview (`HomePage.tsx`): the estate from orbit. The globe itself is not drawn; its poster stays, which is
//! what React shows without WebGL. The stops are followed by `browser/brand_datacenter/`.

use leptos::prelude::*;

use super::shared::{ROOT, campus_href, cooling_lines, frame, grouped, led_bar, names, panel_head};
use crate::calc::brand_datacenter::{CAMPUSES, altitude_km, percent, total_mw, weighted};
use crate::i18n::use_t;

/// Each campus's code on the two stills of the orbit view (`posterPoint`, percent of the picture).
const PINS_WIDE: [(&str, &str, &str); 5] = [
    ("ASH-01", "53.98%", "35.79%"),
    ("DUB-02", "75.26%", "26.69%"),
    ("FRA-03", "79%", "27.29%"),
    ("PDX-01", "50.75%", "24.57%"),
    ("GRU-01", "63.55%", "83.69%"),
];
const PINS_TALL: [(&str, &str, &str); 5] = [
    ("ASH-01", "21.46%", "21.82%"),
    ("DUB-02", "68.12%", "16.57%"),
    ("FRA-03", "76.58%", "16.79%"),
    ("PDX-01", "12.52%", "14.6%"),
    ("GRU-01", "42.28%", "49.81%"),
];

fn pins(points: [(&'static str, &'static str, &'static str); 5]) -> impl IntoView {
    view! {
        <svg class="ix-pins" aria-hidden="true" focusable="false">
            {points
                .map(|(code, x, y)| view! { <text x=x y=y dx="16" dy="-14">{code}</text> })
                .into_iter()
                .collect_view()}
        </svg>
    }
}

#[derive(Clone, Copy)]
enum Stop {
    Orbit,
    /// Its place in [`CAMPUSES`].
    Campus(usize),
    Story(&'static str),
}

const STOPS: [Stop; 11] = [
    Stop::Orbit,
    Stop::Campus(0),
    Stop::Story("floor"),
    Stop::Campus(1),
    Stop::Story("power"),
    Stop::Campus(3),
    Stop::Story("cooling"),
    Stop::Campus(2),
    Stop::Story("network"),
    Stop::Campus(4),
    Stop::Campus(5),
];

fn hero() -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    view! {
        <div class="ix-hero">
            <p class="ix-numeral" aria-hidden="true">
                {total_mw()}
                <span>" MW"</span>
            </p>
            <div class="ix-hero-copy">
                {panel_head("home", None)}
                <h1>{t.s("hero-heading", "Floor space, power and a network that is already there.")}</h1>
                <p class="ix-lede">
                    {t.s("hero-lede", "RMH Datacenter is the infrastructure arm of RMH Studios. We build and run the halls the rest of the group sits in — six owned campuses, a private backbone between all of them — and we sell the space, the power and the cooling we did not use.")}
                </p>
                <dl class="ix-figures">
                    <div>
                        <dt>{t.s("stat-sites-label", "Campuses")}</dt>
                        <dd>{CAMPUSES.len()}</dd>
                    </div>
                    <div>
                        <dt>{t.s("stat-power-label", "Contracted")}</dt>
                        <dd>{format!("{} MW", total_mw())}</dd>
                    </div>
                    <div>
                        <dt>{t.s("stat-pue-label", "Fleet PUE")}</dt>
                        <dd>{format!("{:.2}", weighted(|c| c.pue))}</dd>
                    </div>
                    <div>
                        <dt>{t.s("stat-uptime-label", "Committed")}</dt>
                        <dd>"99.999%"</dd>
                    </div>
                </dl>
                <p class="ix-actions">
                    <a href=format!("{ROOT}/platform") class="ix-btn is-solid">{t.s("see-the-platform", "See the platform")}</a>
                    <a href=format!("{ROOT}/contact") class="ix-btn">{t.s("request-capacity", "Request capacity")}</a>
                </p>
            </div>
        </div>
    }
}

fn card(i: usize) -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let c = &CAMPUSES[i];
    let name = names()[i];
    view! {
        <div class="ix-card">
            <p class="ix-code">{format!("{} · {}", c.code, c.region)}</p>
            <h2>{name}</h2>
            <p class="ix-mw">
                {c.megawatts}
                <span>" MW"</span>
            </p>
            <dl class="ix-data">
                <div>
                    <dt>{t.s("fac-stat-halls", "Halls")}</dt>
                    <dd>{c.halls}</dd>
                </div>
                <div>
                    <dt>{t.s("spec-pue", "PUE (TTM)")}</dt>
                    <dd>{format!("{:.2}", c.pue)}</dd>
                </div>
                <div>
                    <dt>{t.s("meter-committed", "Committed")}</dt>
                    <dd>{format!("{}%", percent(c.committed))}</dd>
                </div>
            </dl>
            {led_bar(c.committed, "ix-led")}
            <p class="ix-cooling">{cooling_lines()[i]}</p>
            <a href=campus_href(c.id) class="ix-open">
                {t.with("home-open-campus", "Open {{name}}", &[("name", &name)])}
            </a>
        </div>
    }
}

fn story(id: &str) -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let (heading, body, to, cta) = match id {
        "floor" => (
            t.s("s01-heading", "We were the first tenant, so the hall is built like one"),
            t.s("s01-lede", "Most colocation is a landlord business: someone builds the shell, and the people running workloads inside it are somebody else. Every RMH hall was specified by the team that had to run a platform in it — which is why the power density, the cross-connect fees and the change-window policy all look like they were written by a tenant."),
            "tour",
            t.s("home-nave-tour", "Walk the hall"),
        ),
        "power" => (
            t.s("home-nave-power-heading", "Two of everything, each able to carry the hall alone"),
            t.s("home-nave-power-body", "Two utility feeds, two lithium-ion UPS trains holding the full load for eight minutes, an N+1 generator plant with 72 hours of fuel on site, and an A+B busway to every cabinet metered per outlet."),
            "power",
            t.s("read-the-power-file", "How the power train is built"),
        ),
        "cooling" => (
            t.s("pow-s3-heading", "Three loops, chosen by climate"),
            t.s("pow-s3-lede", "There is no single right cooling design; there is a right one for the ambient outside the wall. Each campus was built for its own climate rather than to a group standard."),
            "cooling",
            t.s("home-nave-cool-cta", "See the thermal window"),
        ),
        _ => (
            t.s("home-nave-net-heading", "Six campuses on one autonomous system"),
            t.s("net-lede", "The campuses are not six unrelated facilities that happen to share a logo. They sit on one autonomous system with lit fibre between them, so traffic between two RMH halls never touches the public internet and is never billed as egress."),
            "network",
            t.s("home-nave-net-cta", "Read the latency matrix"),
        ),
    };
    let points = (id == "floor").then(|| {
        view! {
            <ul class="ix-points">
                <li>{t.s("s01-f1", "Racks sold at the density they can actually draw")}</li>
                <li>{t.s("s01-f2", "Cross-connects are a one-time fee, never a monthly rent")}</li>
                <li>{t.s("s01-f3", "Maintenance windows published a quarter ahead")}</li>
                <li>{t.s("s01-f4", "The same change calendar we schedule our own migrations against")}</li>
            </ul>
        }
    });
    view! {
        <div class="ix-card ix-story">
            <h2>{heading}</h2>
            <p class="ix-body">{body}</p>
            {points}
            <a href=format!("{ROOT}/{to}") class="ix-open">{cta}</a>
        </div>
    }
}

fn scene() -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let stops = STOPS
        .iter()
        .enumerate()
        .map(|(i, stop)| {
            let (id, kind, content) = match *stop {
                Stop::Orbit => (None, "orbit", hero().into_any()),
                Stop::Campus(n) => (Some(CAMPUSES[n].id), "campus", card(n).into_any()),
                Stop::Story(id) => (None, "story", story(id).into_any()),
            };
            view! {
                <li id=id class="ix-stage" data-kind=kind data-on=(i == 0).to_string()>
                    {content}
                </li>
            }
        })
        .collect_view();
    let ticks = STOPS
        .iter()
        .enumerate()
        .map(|(i, stop)| {
            let kind = match stop {
                Stop::Orbit => "orbit",
                Stop::Campus(_) => "campus",
                Stop::Story(_) => "story",
            };
            view! { <li data-on=(i == 0).to_string() data-kind=kind></li> }
        })
        .collect_view();
    view! {
        <section
            class="ix-scene"
            aria-label=t.s("home-scene-label", "The estate from orbit, descending campus by campus")
            data-still="false"
            data-globe="off"
        >
            <div class="ix-track" style=format!("--ix-n:{}", STOPS.len())>
                <div class="ix-stick">
                    <div class="ix-canvas">
                        <div class="ix-cover">
                            <picture>
                                <source
                                    media="(max-width: 760px)"
                                    srcset="/rmh-datacenter/index-night-tall.webp"
                                    width="560"
                                    height="1200"
                                />
                                <img
                                    class="ix-poster"
                                    src="/rmh-datacenter/index-night-wide.webp"
                                    width="1600"
                                    height="900"
                                    alt=t.s("home-poster-alt", "The Earth at night from orbit, lit by city lights, with the estate’s campuses ringed over North America and Europe.")
                                    fetchpriority="high"
                                    decoding="async"
                                />
                            </picture>
                            <div class="ix-pins-wide">{pins(PINS_WIDE)}</div>
                            <div class="ix-pins-tall">{pins(PINS_TALL)}</div>
                        </div>
                    </div>
                    <ol class="ix-stages">{stops}</ol>
                    <div class="ix-ruler" aria-hidden="true">
                        <span class="ix-alt">
                            {t.s("home-altitude", "ALT")} " " <b>{grouped(altitude_km(4.2))}</b> " km"
                        </span>
                        <ul>{ticks}</ul>
                    </div>
                </div>
            </div>
        </section>
    }
}

fn ways() -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let ways = [
        (
            "colocation",
            "PL-01",
            t.s("home-pl-colo-name", "Colocation"),
            t.s("home-pl-colo-desc", "Locked cages, full racks and half racks on a raised floor, with A+B feeds, metered PDUs and your own hands on your own hardware."),
        ),
        (
            "bare-metal",
            "PL-02",
            t.s("home-pl-metal-name", "Bare metal"),
            t.s("home-pl-metal-desc", "Dedicated servers provisioned in minutes, with no hypervisor between your workload and the silicon it was sized for."),
        ),
        (
            "accelerated",
            "PL-03",
            t.s("home-pl-gpu-name", "Accelerated compute"),
            t.s("home-pl-gpu-desc", "Direct-to-chip liquid cooled GPU halls built for training runs that would trip a 6 kW rack, sold by the node or by the pod."),
        ),
        (
            "storage",
            "PL-04",
            t.s("home-pl-storage-name", "Storage"),
            t.s("home-pl-storage-desc", "NVMe block, S3-compatible object and tape archive in the same building as your compute, so a restore is a cross-connect rather than an egress bill."),
        ),
        (
            "resilience",
            "PL-05",
            t.s("home-pl-dr-name", "Resilience"),
            t.s("home-pl-dr-desc", "A warm second site on another grid and another fibre path, with a failover you are contractually required to rehearse twice a year."),
        ),
    ];
    let items = ways
        .map(|(id, code, name, desc)| {
            view! {
                <li>
                    <a href=format!("{ROOT}/platform#{id}") class="ix-way">
                        <span class="ix-way-code">{code}</span>
                        <span class="ix-way-name">{name}</span>
                        <span class="ix-way-desc">{desc}</span>
                    </a>
                </li>
            }
        })
        .into_iter()
        .collect_view();
    view! {
        <section class="ix-ways" aria-labelledby="ix-ways-h">
            <h2 id="ix-ways-h">{t.s("s02-heading", "Five ways to take delivery of the same building")}</h2>
            <ul>{items}</ul>
            <p class="ix-ways-cta">
                <span>
                    <b>{t.s("cta-heading", "Tell us the load, not the product name")}</b>
                    {t.s("cta-body", "Kilowatts, cabinets, where your users are and what you have to be compliant with. We will come back with the halls that fit and the ones that do not.")}
                </span>
                <a href=format!("{ROOT}/contact") class="ix-btn is-solid">{t.s("request-capacity", "Request capacity")}</a>
            </p>
        </section>
    }
}

pub fn page() -> AnyView {
    frame("index", ROOT, view! { {scene()} {ways()} })
}
