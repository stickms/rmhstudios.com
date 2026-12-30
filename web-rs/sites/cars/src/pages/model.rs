//! `/rmh-cars/models/:model`: one body as its own poster (`ModelPage.tsx`).

use leptos::prelude::*;
use site_ui::i18n::use_t;

use super::parts::{
    Elevation, cta, elevation, eta, figure, model_path, stage_sheet, times, trip_labels, turntable, words,
};
use crate::data::{self, BODIES, js, metres};

pub fn page(i: usize) -> AnyView {
    let t = use_t("c-rmh-cars");
    let body = &BODIES[i];
    let copy = words(body.slug);
    let dims = data::dimensions(body);
    let name = body.name;
    let (prev, next) = (&BODIES[(i + BODIES.len() - 1) % BODIES.len()], &BODIES[(i + 1) % BODIES.len()]);
    let variant = match body.slug {
        "black" => "double",
        "xl" => "seats",
        "bike" => "narrow",
        "heli" => "vertical",
        _ => "plain",
    };
    let lines: Vec<&str> = name.split('-').filter(|line| !line.is_empty()).collect();
    let chars = lines.iter().map(|line| line.len()).fold(4, usize::max);
    let heli = dims.rotor.is_some();
    let seats = (variant == "seats").then(|| {
        view! {
            <span class="mp-seatmarks" aria-hidden="true">{(0..body.seats).map(|_| view! { <i></i> }).collect_view()}</span>
        }
    });
    let dim = |label: &'static str, value: String| {
        view! {
            <div>
                <dt>{label}</dt>
                <dd dir="ltr">{value}</dd>
            </div>
        }
    };
    let book = t.with("model-book", "Book {{name}}", &[("name", &name)]).into_owned();
    let fares = trip_labels()
        .into_iter()
        .zip(data::SAMPLE_TRIPS)
        .map(|(label, (metres_, seconds))| {
            view! {
                <tr>
                    <th scope="row">{label}</th>
                    <td dir="ltr">{data::usd(data::fare(metres_, seconds, body.multiplier))}</td>
                </tr>
            }
        })
        .collect_view();
    let neighbour = |other: &'static data::Body, class: &'static str, rel: &'static str, label: &'static str| {
        view! {
            <a class=class rel=rel href=model_path(other.slug)>
                <span class="mp-kicker">{label}</span>
                <span class="mp-neighbour-name">{other.name}</span>
                <span>{words(other.slug).epithet}</span>
            </a>
        }
    };

    view! {
        {stage_sheet()}
        <div class="rmhc-pg mp-page" data-pg="model" data-model=body.slug data-variant=variant style=format!("--mp-chars:{chars}")>
            <div class="mp-split">
                <header class="mp-head">
                    <p class="mp-kicker">{copy.epithet}</p>
                    <h1 class="mp-name" aria-label=name>
                        {lines.iter().map(|line| view! { <span class="mp-name-line" aria-hidden="true">{*line}</span> }).collect_view()}
                    </h1>
                    <p class="mp-tagline">{copy.tagline}</p>
                    <p class="mp-blurb">{copy.blurb}</p>
                    <div class="mp-plate" role="group" aria-label=t.s("mp-plate-label", "Maker’s plate")>
                        <p class="mp-plate-maker">{t.s("mp-plate-maker", "RMH Cars · The Mews")}</p>
                        <p class="mp-plate-name">{name}</p>
                        <dl class="mp-plate-grid">
                            {dim(t.s("dim-length", "Length"), metres(dims.length))}
                            <div>
                                <dt>{t.s("spec-seats", "Seats")}</dt>
                                <dd>{body.seats}{seats}</dd>
                            </div>
                            <div>
                                <dt>{t.s("spec-drivetrain", "Drivetrain")}</dt>
                                <dd>{copy.drivetrain}</dd>
                            </div>
                            <div>
                                <dt>{t.s("spec-livery", "Livery")}</dt>
                                <dd>{copy.livery}</dd>
                            </div>
                        </dl>
                    </div>
                    <div class="mp-actions">
                        {cta("/rmh-cars/ride", book.clone(), false)}
                        {cta("/rmh-cars/models", t.s("model-back", "Back to the showroom"), true)}
                    </div>
                </header>
                <aside class="mp-pane" aria-label=t.with("mp-pane-label", "{{name}} on the turntable", &[("name", &name)]).into_owned()>
                    {turntable(i, "mp-stage")}
                </aside>
                <div class="mp-body">
                    <section class="mp-sec" aria-labelledby="mp-draught-h">
                        <h2 class="mp-h2" id="mp-draught-h">{t.s("mp-draught-h", "The draught")}</h2>
                        {elevation(body, Elevation {
                            fleet: false,
                            dims: true,
                            title: Some(t.with("model-draught-title", "Side elevation of {{name}}, in metres", &[("name", &name)]).into_owned()),
                            class: "mp-draught",
                            stroke: 1.75,
                        })}
                        <dl class="mp-specs">
                            {dim(t.s("dim-length", "Length"), metres(dims.length))}
                            {dim(t.s("dim-width", "Width"), metres(dims.width))}
                            {dim(
                                if heli { t.s("dim-height-mast", "Height to the rotor hub") } else { t.s("dim-height", "Height") },
                                metres(dims.height),
                            )}
                            {dim(
                                if heli { t.s("dim-skids", "Skid spacing") } else { t.s("dim-wheelbase", "Wheelbase") },
                                metres(dims.wheelbase),
                            )}
                            {match dims.rotor {
                                Some(rotor) => dim(t.s("dim-rotor", "Rotor diameter"), metres(rotor)),
                                None => dim(t.s("dim-wheel", "Wheel diameter"), metres(dims.wheel)),
                            }}
                            <div>
                                <dt>{t.s("spec-pickup", "Typical pickup")}</dt>
                                <dd>{eta(&body.eta.0.to_string(), &body.eta.1.to_string())}</dd>
                            </div>
                            {dim(t.s("spec-multiplier", "Fare multiplier"), times(&js(body.multiplier)))}
                        </dl>
                    </section>
                    <section class="mp-sec" aria-labelledby="mp-fares-h">
                        <h2 class="mp-h2" id="mp-fares-h">{t.s("model-fares-title", "Three trips on the tariff")}</h2>
                        <p class="mp-lede">
                            {t.s("model-fares-lede", "Worked with the same sum the ride page uses, before any tip. Your fare is shown before you book.")}
                        </p>
                        <table class="mp-table">
                            <caption>
                                {t.with("model-fares-caption", "{{name}} fares for three reference trips", &[("name", &name)]).into_owned()}
                            </caption>
                            <thead>
                                <tr>
                                    <th scope="col">{t.s("col-trip", "Trip")}</th>
                                    <th scope="col">{t.s("col-fare", "Fare")}</th>
                                </tr>
                            </thead>
                            <tbody>{fares}</tbody>
                        </table>
                    </section>
                    <section class="mp-sec" aria-labelledby="mp-ancestry-h">
                        <p class="mp-kicker">{t.s("model-ancestry-kicker", "Descended from")}</p>
                        <h2 class="mp-h2" id="mp-ancestry-h">{copy.ancestor}</h2>
                        <p class="mp-lede">{copy.ancestry}</p>
                        <figure class="mp-fig">{figure(body.slug)}</figure>
                    </section>
                    <nav class="mp-neighbours" aria-label=t.s("model-neighbours", "More of the showroom")>
                        {neighbour(prev, "mp-neighbour", "prev", t.s("model-prev", "Previous door"))}
                        {neighbour(next, "mp-neighbour mp-neighbour-next", "next", t.s("model-next", "Next door"))}
                    </nav>
                    <footer class="mp-close">
                        <p class="mp-close-line">{t.with("model-closing", "{{name}} is in the yard.", &[("name", &name)]).into_owned()}</p>
                        <div class="mp-actions">
                            {cta("/rmh-cars/ride", book, false)}
                            {cta("/rmh-cars/drive", t.with("model-drive", "Drive {{name}}", &[("name", &name)]).into_owned(), true)}
                        </div>
                    </footer>
                </div>
            </div>
        </div>
    }
    .into_any()
}
