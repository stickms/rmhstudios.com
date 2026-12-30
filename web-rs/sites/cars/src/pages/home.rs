//! `/rmh-cars`: the wall of the coach-houses at night (`HomePage.tsx`).

use leptos::prelude::*;
use site_ui::i18n::use_t;

use super::parts::{cta, model_path, words};
use crate::data::{self, BODIES, js, metres, usd};

/// The widths of `door-<slug>.webp` (all 486 high), in the showroom's order.
const PLATE_PX: [u32; 7] = [821, 875, 918, 836, 933, 462, 1113];

/// How wide the body stands, or its rotor, with a hand's breadth (`coachworkBox`).
fn coachwork_width(body: &data::Body) -> f64 {
    let (mut x0, mut x1) = (-body.length / 2.0, body.length / 2.0);
    if let Some(rotor) = &body.rotor {
        let (x, _) = data::rotor_hub(body, rotor);
        x0 = x0.min(x - rotor.radius);
        x1 = x1.max(x + rotor.radius);
    }
    data::r3(x1 - x0 + 0.12 * 2.0)
}

fn leaf(side: &'static str, number: Option<usize>) -> impl IntoView {
    let straps = ["18%", "50%", "82%"]
        .map(|y| view! { <span class="mh-strap" style=format!("inset-block-start:{y}")></span> })
        .collect_view();
    view! {
        <span class=format!("mh-leaf mh-leaf-{side}")>
            {straps}
            {match number {
                Some(n) => view! { <span class="mh-painted">{n}</span> }.into_any(),
                None => view! { <span class="mh-ring"></span> }.into_any(),
            }}
        </span>
    }
}

const LANTERN: &str = r#"<path d="M2 6H34Q52 6 52 22V28" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round"></path><path d="M2 14Q20 14 34 6" fill="none" stroke="currentColor" stroke-width="2"></path><circle cx="52" cy="30" r="3" fill="currentColor"></circle><path d="M40 34H64L60 42H44Z" fill="currentColor"></path><path d="M44 42H60L63 80H41Z" class="mh-lantern-glass" stroke="currentColor" stroke-width="2.5"></path><path d="M52 48C48 56 49 64 52 70C55 64 56 56 52 48Z" class="mh-lantern-flame"></path><path d="M41 80H63L60 88H44Z" fill="currentColor"></path><path d="M52 42V80M46 42L44 80M58 42L60 80" stroke="currentColor" stroke-width="1.2" fill="none"></path>"#;

pub fn page() -> AnyView {
    let t = use_t("c-rmh-cars");
    // The first of equals, as `reduce` keeps it.
    let by = |key: fn(&data::Body) -> f64, lower: bool| {
        BODIES.iter().skip(1).fold(&BODIES[0], |a, b| {
            let keep = if lower { key(a) < key(b) } else { key(a) > key(b) };
            if keep { a } else { b }
        })
    };
    let shortest = by(|b| b.length, true);
    let longest = by(|b| b.length, false);
    let cheapest = by(|b| b.multiplier, true);
    let dearest = by(|b| b.multiplier, false);

    let doors = BODIES
        .iter()
        .enumerate()
        .map(|(i, body)| {
            let copy = words(body.slug);
            let after = t
                .with("home-door-from", "after {{ancestor}}", &[("ancestor", &copy.ancestor.to_lowercase())])
                .into_owned();
            view! {
                <li class="mh-door" data-model=body.slug style=format!("--dm:{};--dh:4", js(coachwork_width(body) + 1.5))>
                    <a class="mh-door-link" href=model_path(body.slug)>
                        <span class="mh-opening" aria-hidden="true">
                            <span class="mh-room">
                                <img
                                    class="mh-door-plate"
                                    src=format!("/images/rmh-cars/door-{}.webp", body.slug)
                                    width=PLATE_PX[i]
                                    height="486"
                                    alt=""
                                    decoding="async"
                                    loading=if i < 3 { "eager" } else { "lazy" }
                                />
                            </span>
                            {leaf("a", Some(i + 1))}
                            {leaf("b", None)}
                        </span>
                        <span class="mh-plaque">
                            <span class="mh-door-no" aria-hidden="true">{i + 1}</span>
                            <span class="mh-door-name">{body.name}</span>
                            <span class="mh-door-epithet">{copy.epithet}</span>
                            <span class="mh-door-meta">
                                <span dir="ltr">{metres(data::dimensions(body).length)}</span>
                                <span>{after}</span>
                            </span>
                        </span>
                    </a>
                </li>
            }
        })
        .collect_view();

    let lineage = BODIES
        .iter()
        .map(|body| {
            view! {
                <li>
                    <a class="mh-lineage-row" href=model_path(body.slug)>
                        <span class="mh-lineage-name">{body.name}</span>
                        <span class="mh-lineage-rule" aria-hidden="true"></span>
                        <span class="mh-lineage-ancestor">{words(body.slug).ancestor}</span>
                    </a>
                </li>
            }
        })
        .collect_view();

    let showroom = t
        .with(
            "home-showroom-body",
            "Every body is lofted from the same handful of cross-sections, from the {{short}} {{shortName}} to the {{long}} {{longName}}. Turn any of them in 3D, read its draught, and meet the carriage it descends from.",
            &[
                ("short", &metres(data::dimensions(shortest).length)),
                ("shortName", &shortest.name),
                ("long", &metres(data::dimensions(longest).length)),
                ("longName", &longest.name),
            ],
        )
        .into_owned();
    let equation = t
        .with(
            "home-tariff-equation",
            "({{base}} + {{perKm}} a km + {{perMin}} a minute) × the class",
            &[
                ("base", &usd(data::BASE_CENTS)),
                ("perKm", &usd(data::PER_KM_CENTS)),
                ("perMin", &usd(data::PER_MIN_CENTS)),
            ],
        )
        .into_owned();
    let minimum = t
        .with(
            "home-tariff-minimum",
            "Never less than {{min}}. The class runs from ×{{low}} for {{lowName}} to ×{{high}} for {{highName}}.",
            &[
                ("min", &usd(data::MINIMUM_CENTS)),
                ("low", &js(cheapest.multiplier)),
                ("lowName", &cheapest.name),
                ("high", &js(dearest.multiplier)),
                ("highName", &dearest.name),
            ],
        )
        .into_owned();
    let lede = format!(
        "{} {minimum}",
        t.s("home-tariff-lede", "The same sum prices every trip in every class. The class multiplies it; nothing else does: no surge, no booking fee.")
    );
    let days = data::REPORT_WINDOW_DAYS;
    let report_title =
        t.with("home-promise-report-title", "Report within {{days}} days", &[("days", &days)]).into_owned();
    let report_body = t
        .with(
            "home-promise-report-body",
            "Any accepted trip can be reported for {{days}} days after it ends. Moderators see its times, its pickup and drop-off names and its chat; never your coordinates.",
            &[("days", &days)],
        )
        .into_owned();

    // The first doors' pictures, asked for with the page as React asks.
    let preloads = BODIES[..3]
        .iter()
        .map(|body| view! { <link rel="preload" r#as="image" href=format!("/images/rmh-cars/door-{}.webp", body.slug) /> })
        .collect_view();

    view! {
        {preloads}
        <div class="rmhc-pg mh-index" data-pg="index">
            <div class="mh-run">
                <div class="mh-wall">
                    <div class="mh-brick mh-brick-dim" aria-hidden="true"></div>
                    <div class="mh-brick mh-brick-lit" aria-hidden="true"></div>
                    <header class="mh-fascia">
                        <h1 class="mh-fascia-name">{t.s("brand-name", "RMH Cars")}</h1>
                        <p class="mh-fascia-tag">
                            {t.s("home-tagline", "Seven coachbuilt bodies, and the rideshare that sends them to your door.")}
                        </p>
                        <svg class="mh-lantern" viewBox="0 0 64 96" aria-hidden="true" focusable="false" inner_html=LANTERN></svg>
                    </header>
                    <section class="mh-stage" aria-labelledby="mh-doors-h">
                        <h2 class="mh-sr" id="mh-doors-h">{t.s("home-doors-title", "The seven doors of the yard")}</h2>
                        <ol class="mh-doors">{doors}</ol>
                    </section>
                    <div class="mh-plinth">
                        <p class="mh-plinth-line">
                            {t.s("home-plinth-yard", "Seven bodies stand in the yard. Choose one and be collected.")}
                        </p>
                        {cta("/rmh-cars/ride", t.s("cta-ride", "Request a ride"), false)}
                    </div>
                    <div class="mh-pool" aria-hidden="true"></div>
                    <div class="mh-lamp" aria-hidden="true"></div>
                </div>
            </div>
            <div class="mh-after">
                <section class="mh-row" aria-labelledby="mh-houses-h">
                    <div class="mh-row-head">
                        <h2 class="mh-h2" id="mh-houses-h">{t.s("home-houses-title", "Two houses, one Mews")}</h2>
                    </div>
                    <div class="mh-row-body">
                        <p class="mh-lede">
                            {t.s("home-houses-lede", "The coach-house keeps the bodies; the yard sends them out. One side of the Mews is a showroom you can walk round. The other is a working rideshare with a map, a meter and a driver.")}
                        </p>
                        <div class="mh-two">
                            <div>
                                <h3 class="mh-h3">{t.s("home-showroom-title", "Seven bodies, one hull")}</h3>
                                <p>{showroom}</p>
                                <a class="mh-more" href="/rmh-cars/models">{t.s("cta-showroom", "Tour the showroom")}</a>
                            </div>
                            <div>
                                <h3 class="mh-h3">{t.s("home-yard-title", "A rideshare that runs")}</h3>
                                <p>
                                    {t.s("home-yard-body", "Set a pickup and a drop-off on OpenStreetMap, pick one of seven classes and see the fare before you book. A vetted driver claims the trip; you follow them on the map, chat while the trip is under way, and tip if they earned it.")}
                                </p>
                                <p class="mh-links">
                                    <a class="mh-more" href="/rmh-cars/ride">{t.s("cta-ride", "Request a ride")}</a>
                                    <a class="mh-more" href="/rmh-cars/drive">{t.s("cta-drive", "Drive with us")}</a>
                                </p>
                            </div>
                        </div>
                    </div>
                </section>
                <section class="mh-row" aria-labelledby="mh-tariff-h">
                    <div class="mh-row-head">
                        <h2 class="mh-h2" id="mh-tariff-h">{t.s("home-tariff-title", "Every fare, in one line")}</h2>
                    </div>
                    <div class="mh-row-body">
                        <p class="mh-equation" dir="auto">{equation}</p>
                        <p class="mh-lede">{lede}</p>
                        <a class="mh-more" href="/rmh-cars/fares">{t.s("home-tariff-cta", "Read the tariff")}</a>
                    </div>
                </section>
                <section class="mh-row" aria-labelledby="mh-promises-h">
                    <div class="mh-row-head">
                        <h2 class="mh-h2" id="mh-promises-h">{t.s("home-safety-title", "Three promises")}</h2>
                    </div>
                    <div class="mh-row-body">
                        <ol class="mh-promise-list">
                            <li>
                                <h3 class="mh-h3">{t.s("home-promise-chat-title", "The chat closes itself")}</h3>
                                <p>
                                    {t.s("home-promise-chat-body", "Rider and driver can message only while a trip is under way. The moment it ends, or either of you blocks the other, the chat is off.")}
                                </p>
                            </li>
                            <li>
                                <h3 class="mh-h3">{report_title}</h3>
                                <p>{report_body}</p>
                            </li>
                            <li>
                                <h3 class="mh-h3">{t.s("home-promise-block-title", "A block works both ways")}</h3>
                                <p>
                                    {t.s("home-promise-block-body", "Block someone and your requests never reach them, theirs never reach you, and any chat between you closes.")}
                                </p>
                            </li>
                        </ol>
                        <a class="mh-more" href="/rmh-cars/safety">{t.s("home-safety-cta", "How we keep trips safe")}</a>
                    </div>
                </section>
                <section class="mh-row" aria-labelledby="mh-close-h">
                    <div class="mh-row-head">
                        <h2 class="mh-h2" id="mh-close-h">{t.s("home-lineage-title", "A carriage behind every car")}</h2>
                    </div>
                    <div class="mh-row-body">
                        <ul class="mh-lineage">{lineage}</ul>
                        <a class="mh-more" href="/rmh-cars/heritage">{t.s("home-lineage-cta", "From coach-house to kerb")}</a>
                    </div>
                </section>
                <section class="mh-row mh-close" aria-labelledby="mh-coach-h">
                    <div class="mh-row-head">
                        <h2 class="mh-coach" id="mh-coach-h">{t.s("home-closing-line", "The coach is at the door.")}</h2>
                    </div>
                    <div class="mh-row-body">
                        <p class="mh-lede">
                            {t.s("home-closing-body", "Request a ride in any of the seven classes, or bring your own car and drive for the Mews.")}
                        </p>
                        <div class="mh-actions">
                            {cta("/rmh-cars/ride", t.s("cta-ride", "Request a ride"), false)}
                            {cta("/rmh-cars/drive", t.s("cta-drive", "Drive with us"), true)}
                        </div>
                    </div>
                </section>
            </div>
        </div>
    }
    .into_any()
}
