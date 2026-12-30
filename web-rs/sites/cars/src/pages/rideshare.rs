//! `/rmh-cars/rideshare`: the cab rank seen from above (`RidesharePage.tsx`).

use leptos::prelude::*;
use site_ui::i18n::use_t;

use super::parts::{
    Slider, cta, eta, model_path, number, plan, seat_count, slider, times, trip_labels, words,
};
use crate::data::{self, BODIES, Body};

const KM: u32 = 8;

fn seconds(km: u32) -> f64 {
    data::round(f64::from(km) / data::RANK_KMH * 3600.0)
}

/// What the kerb says of the chosen bay.
fn detail(body: &'static Body) -> impl IntoView {
    let t = use_t("c-rmh-cars");
    let copy = words(body.slug);
    let facts = format!(
        "{} · {}",
        eta(&number(f64::from(body.eta.0)), &number(f64::from(body.eta.1))),
        times(&number(body.multiplier))
    );
    let see = t.with("rideshare-see-model", "See the {{name}} in the showroom", &[("name", &body.name)]).into_owned();
    let trips = trip_labels()
        .into_iter()
        .zip(data::SAMPLE_TRIPS)
        .map(|(label, (metres, seconds))| {
            view! {
                <li>
                    <span class="rk-trip-label">{label}</span>
                    <span class="rk-trip-fare">{data::usd(data::fare(metres, seconds, body.multiplier))}</span>
                </li>
            }
        })
        .collect_view();
    view! {
        <div class="rk-detail-head">
            <h2 class="rk-h3">{body.name}</h2>
            <p class="rk-detail-tag">{copy.tagline}</p>
            <p class="rk-detail-blurb">{copy.blurb}</p>
            <p class="rk-detail-facts">{facts}</p>
            <a class="rk-more" href=model_path(body.slug)>{see}</a>
        </div>
        <ul class="rk-trips">{trips}</ul>
    }
}

pub fn page() -> AnyView {
    let t = use_t("c-rmh-cars");
    let steps = [
        (
            t.s("ride-step-map-title", "Map the trip"),
            t.s("ride-step-map-body", "Search OpenStreetMap for a pickup and a drop-off, use your current location, or pick a saved place. The route and its road distance appear on the map."),
        ),
        (
            t.s("ride-step-class-title", "Choose a class"),
            t.s("ride-step-class-body", "Each of the seven classes shows its fare for this route before you book. Leave a note for the driver, or schedule the ride from five minutes to thirty days ahead."),
        ),
        (
            t.s("ride-step-match-title", "A driver claims it"),
            t.s("ride-step-match-body", "Approved drivers who are online see open requests and accept one. From then on you see their car, their plate and their position on the map, updated as they drive."),
        ),
        (
            t.s("ride-step-tip-title", "Ride, rate, tip"),
            t.s("ride-step-tip-body", "The fare is charged after the trip. Rate each other out of five, and add a tip if it was earned: every cent of it goes to the driver."),
        ),
    ];
    let bays = BODIES
        .iter()
        .enumerate()
        .map(|(i, body)| {
            let on = i == 0;
            view! {
                <label class="rk-bay" data-on=if on { "yes" } else { "no" } data-model=body.slug style=format!("--bay:{i}")>
                    <input type="radio" name="rk-bay" value=body.slug checked=on class="rk-radio" />
                    <span class="rk-bay-box" aria-hidden="true">
                        <span class="rk-car">{plan(body, "rk-plan")}</span>
                    </span>
                    <span class="rk-bay-mark">
                        <span class="rk-bay-name">{body.name}</span>
                        <span class="rk-bay-fare">{data::usd(data::fare(f64::from(KM) * 1000.0, seconds(KM), body.multiplier))}</span>
                        <span class="rk-bay-seats">{seat_count(body.seats)}</span>
                        <span class="rk-bay-pick" aria-hidden="true">{if on { "▲" } else { "" }}</span>
                    </span>
                </label>
            }
        })
        .collect_view();
    let kept = BODIES
        .iter()
        .map(|body| view! { <template data-detail=body.slug>{detail(body)}</template> })
        .collect_view();
    let km_words = t.s("estimator-km", "{{km}} km");
    let legend = format!(
        "{}. {}",
        t.s("rideshare-classes-title", "A carriage for every trip"),
        t.s("rideshare-rank-lede", "Each bay is painted with its class’s fare for the trip on the meter. Pick a bay to bring its car to the kerb.")
    );
    let stops = steps
        .into_iter()
        .enumerate()
        .map(|(i, (title, body))| {
            view! {
                <li class="rk-stop">
                    <span class="rk-box" aria-hidden="true">{number((i + 1) as f64)}</span>
                    <h3 class="rk-h3">{title}</h3>
                    <p>{body}</p>
                </li>
            }
        })
        .collect_view();

    view! {
        <div class="rmhc-pg rk-page" data-pg="rideshare">
            <section class="rk-rank" aria-labelledby="rk-title">
                <header class="rk-intro rmhc-head">
                    <h1 class="rmhc-head-title" id="rk-title">{t.s("rideshare-title", "The hire coach")}</h1>
                    <p class="rk-line">
                        {t.s("rideshare-line", "A ride from any member of the community who drives for the Mews, priced before you book and tracked on the map until you arrive.")}
                    </p>
                    <div class="rk-actions">
                        {cta("/rmh-cars/ride", t.s("cta-ride", "Request a ride"), false)}
                        {cta("/rmh-cars/drive", t.s("cta-drive", "Drive with us"), true)}
                    </div>
                </header>
                <div class="rk-meter rmhc-site-tokens">
                    <label class="rk-meter-label" for="rk-km">{t.s("estimator-distance", "Trip distance")}</label>
                    <output class="rk-meter-km" for="rk-km" data-words=km_words>
                        {km_words.replace("{{km}}", &number(f64::from(KM)))}
                    </output>
                    {slider(Slider { id: "rk-km", label: t.s("estimator-distance", "Trip distance"), min: 1, max: 60, value: KM })}
                    <p class="rk-note">
                        {t.with("estimator-assumes", "Time is estimated at {{kmh}} km/h, a typical city average.", &[("kmh", &number(data::RANK_KMH))]).into_owned()}
                    </p>
                </div>
                <fieldset class="rk-bays">
                    <legend class="rk-sr">{legend}</legend>
                    {bays}
                </fieldset>
                <div class="rk-kerb" aria-hidden="true"></div>
                <div class="rk-detail" aria-live="polite">{detail(&BODIES[0])}</div>
                {kept}
            </section>
            <section class="rk-route" aria-labelledby="rk-how-h">
                <h2 class="rk-h2" id="rk-how-h">{t.s("rideshare-how-title", "How a trip runs")}</h2>
                <ol class="rk-road">
                    <li class="rk-cab" aria-hidden="true">{plan(&BODIES[0], "rk-plan")}</li>
                    {stops}
                </ol>
            </section>
            <footer class="rk-close">
                <p class="rk-close-line">{t.s("rideshare-closing", "Drive for the Mews.")}</p>
                <p class="rk-close-body">
                    {t.s("rideshare-closing-body", "Tell us about your car and your licence number. Once a reviewer approves you, go online and accept trips; you keep the fare less 20% and the insurance share, and every tip.")}
                </p>
                <div class="rk-actions">
                    {cta("/rmh-cars/drive", t.s("rideshare-apply", "Start your application"), false)}
                    {cta("/rmh-cars/ownership", t.s("rideshare-requirements", "What your car needs"), true)}
                </div>
            </footer>
        </div>
    }
    .into_any()
}
