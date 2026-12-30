//! `/rmh-cars/ownership`: the service book, a tab to each of its four pages (`OwnershipPage.tsx`).

use leptos::prelude::*;
use site_ui::i18n::use_t;

use super::parts::{Tab, Tabs, crown, cta, eta, number, tabs, times};
use crate::data::{self, BODIES};

const KINDS: [&str; 5] = ["petrol", "hybrid", "electric", "ebike", "heli"];
/// The sorter as it opens.
const SEATS: usize = 4;
const KIND: &str = "petrol";
/// The rough edge of the stamps' ink.
const INK: &str = r#"<filter id="ow-ink" x="-10%" y="-10%" width="120%" height="120%"><feTurbulence type="fractalNoise" baseFrequency="0.05" numOctaves="2" seed="4" result="n"></feTurbulence><feDisplacementMap in="SourceGraphic" in2="n" scale="2.6"></feDisplacementMap></filter>"#;

fn expects(slug: &str) -> &'static str {
    let t = use_t("c-rmh-cars");
    match slug {
        "x" => t.s("expects-x", "Any sound four-door or five-door car."),
        "comfort" => t.s("expects-comfort", "A newer saloon with generous rear legroom."),
        "black" => t.s("expects-black", "A premium saloon in a dark colour, kept immaculate."),
        "green" => t.s("expects-green", "A hybrid or fully electric car."),
        "xl" => t.s("expects-xl", "An SUV or van with six passenger seats."),
        "bike" => t.s("expects-bike", "An e-bike or e-scooter for one rider."),
        _ => t.s("expects-heli", "A light helicopter, with its operator’s certificates."),
    }
}

fn numbered(items: Vec<String>, blank: bool) -> impl IntoView {
    items
        .into_iter()
        .enumerate()
        .map(|(i, item)| {
            view! {
                <li>
                    <span class="ow-fieldno" aria-hidden="true">{number((i + 1) as f64)}</span>
                    <span class="ow-fieldq">{item}</span>
                    {blank.then(|| view! { <span class="ow-blank" aria-hidden="true"></span> })}
                </li>
            }
        })
        .collect_view()
}

pub fn page() -> AnyView {
    let t = use_t("c-rmh-cars");
    let keep = data::round((1.0 - data::SERVICE_FEE_RATE - data::INSURANCE_RATE) * 100.0);
    let pages = [
        ("apply", t.s("own-apply-kicker", "The application")),
        ("class", t.s("own-class-kicker", "Which class")),
        ("dash", t.s("own-tab-dash", "Once approved")),
        ("care", t.s("own-tab-care", "The care calendar")),
    ];
    let seat_tabs = [1, 4, 6]
        .map(|n| Tab {
            id: n.to_string(),
            label: t.count("own-seat-count", "{{n}} seat", "{{n}} seats", n).replace("{{n}}", &number(n as f64)),
        })
        .into_iter()
        .collect();
    let kinds = [
        t.s("own-kind-petrol", "Petrol car"),
        t.s("own-kind-hybrid", "Hybrid car"),
        t.s("own-kind-electric", "Electric car"),
        t.s("own-kind-ebike", "E-bike or e-scooter"),
        t.s("own-kind-heli", "Light helicopter"),
    ];
    let fields = vec![
        t.s("own-apply-1", "Make, model and colour, as they appear on the car’s registration.").to_owned(),
        t.s("own-apply-2", "The model year, 1980 or later.").to_owned(),
        t.s("own-apply-3", "The licence plate, up to 16 characters.").to_owned(),
        t.s("own-apply-4", "Passenger seats, from one to eight.").to_owned(),
        t.s("own-apply-5", "Your driver’s licence number, seen only by the reviewer.").to_owned(),
        t.s("own-apply-6", "The class you will drive. A reviewer checks the car fits it.").to_owned(),
    ];
    let dash = vec![
        t.s("own-dash-1", "Go online or offline with one switch. Offline, no new requests reach you.").to_owned(),
        t.s("own-dash-2", "Open requests refresh every six seconds, each with its pickup, drop-off, distance, time and your estimated pay.").to_owned(),
        t.s("own-dash-3", "Scheduled rides appear in the list from an hour before their pickup time.").to_owned(),
        t.with("own-dash-4", "You keep about {{keep}}% of every fare after the service fee and the insurance share, and all of every tip. The earnings panel adds up this week and all time, fee by fee, with your recent trips and your rating.", &[("keep", &number(keep))]).into_owned(),
    ];
    let care = [
        (
            t.s("ow-stamp-shift", "Shift"),
            t.s("care-daily", "Before each shift"),
            t.s("care-daily-body", "Walk round the car: lights and indicators working, no new damage, tyres look evenly inflated, the cabin clean and the seat belts all latching."),
        ),
        (
            t.s("ow-stamp-week", "Week"),
            t.s("care-weekly", "Every week"),
            t.s("care-weekly-body", "Check tyre pressures cold against the placard in the driver’s door jamb, top up screen wash, and look at the oil and coolant levels on level ground."),
        ),
        (
            t.s("ow-stamp-month", "Month"),
            t.s("care-monthly", "Every month"),
            t.s("care-monthly-body", "Measure tread depth across each tyre; the legal minimum is 1.6 mm in the UK and EU and 2/32 of an inch in most US states, and a working car should be re-shod well before either."),
        ),
        (
            t.s("ow-stamp-service", "Service"),
            t.s("care-service", "At the service interval"),
            t.s("care-service-body", "Follow the maker’s schedule by distance or time, whichever comes first. A car driven for hire covers a private car’s year in months, so the distance limit usually arrives first."),
        ),
    ];
    let boxes = care
        .into_iter()
        .enumerate()
        .map(|(i, (stamp, when, what))| {
            view! {
                <li class="ow-box" style=format!("--i:{i}")>
                    <span class="ow-stamp" aria-hidden="true">
                        <span class="ow-stamp-no">{["I", "II", "III", "IV"][i]}</span>
                        <span class="ow-stamp-word">{stamp}</span>
                    </span>
                    <h3 class="ow-h3">{when}</h3>
                    <p>{what}</p>
                </li>
            }
        })
        .collect_view();
    let fits = t.s("own-fits", "Fits");
    let fits_not = t.s("own-fits-not", "Does not fit");
    let rows = BODIES
        .iter()
        .map(|body| {
            let ok = data::fits(body.slug, body.seats, KIND, SEATS);
            view! {
                <tr data-fit=if ok { "yes" } else { "no" } data-slug=body.slug>
                    <th scope="row">{body.name}</th>
                    <td>{number(body.seats as f64)}</td>
                    <td>{expects(body.slug)}</td>
                    <td dir="ltr">{times(&number(body.multiplier))}</td>
                    <td>{eta(&number(f64::from(body.eta.0)), &number(f64::from(body.eta.1)))}</td>
                    <td class="ow-fit">
                        <span aria-hidden="true" class="ow-fit-mark">{if ok { "✓" } else { "✗" }}</span>
                        {if ok { fits } else { fits_not }}
                    </td>
                </tr>
            }
        })
        .collect_view();
    let apply = t.s("rideshare-apply", "Start your application");
    let seats_label = t.s("own-sorter-seats", "Passenger seats in your vehicle");
    let kind_label = t.s("own-sorter-kind", "What it is");
    let panel = |id: &'static str, hidden: bool, inside: AnyView| {
        view! {
            <section
                role="tabpanel"
                id=format!("ow-panel-{id}")
                aria-labelledby=format!("ow-tab-{id}")
                hidden=hidden
                class="ow-pagebody"
            >
                {inside}
            </section>
        }
    };

    let apply_page = view! {
        <h2 class="ow-h2">{t.s("own-apply-title", "What we ask about your car")}</h2>
        <div class="ow-form">
            <header class="ow-form-head">
                {crown("ow-crest", true)}
                <div>
                    <p class="ow-form-kind">{t.s("own-form-kind", "Licence to work a coach")}</p>
                    <p class="ow-form-no">{t.s("own-form-no", "Form MW-1 · Royal Mews, RMH Cars")}</p>
                </div>
            </header>
            <ol class="ow-fields">{numbered(fields, true)}</ol>
            <footer class="ow-form-foot">
                <div class="ow-sig">
                    <span class="ow-sig-line" aria-hidden="true"></span>
                    <span>{t.s("own-form-sign", "Signature of the driver")}</span>
                </div>
                <div class="ow-sig">
                    <span class="ow-sig-line" aria-hidden="true"></span>
                    <span>{t.s("own-form-reviewer", "Reviewer’s initials")}</span>
                    <span class="ow-approved" aria-hidden="true" style="--ow-ink:url(#ow-ink)">
                        {t.s("own-stamp-approved", "Approved")}
                    </span>
                </div>
            </footer>
        </div>
    }
    .into_any();
    let class_page = view! {
        <h2 class="ow-h2">{t.s("own-class-title", "Match your car to a class")}</h2>
        <p class="ow-lede">{t.s("own-class-lede", "Riders choose a class and expect what it promises. Pick the one your car keeps.")}</p>
        <div class="ow-sorter ow-paper">
            <div class="ow-sorter-row">
                <p class="ow-sorter-label" id="ow-seats-l">{seats_label}</p>
                {tabs(Tabs { name: "seats", label: seats_label, tabs: seat_tabs, chosen: 1, panels: None, class: "" })}
            </div>
            <div class="ow-sorter-row">
                <p class="ow-sorter-label">{kind_label}</p>
                {tabs(Tabs {
                    name: "kind",
                    label: kind_label,
                    tabs: KINDS.iter().zip(kinds).map(|(id, label)| Tab { id: (*id).to_owned(), label: label.to_owned() }).collect(),
                    chosen: 0,
                    panels: None,
                    class: "",
                })}
            </div>
        </div>
        <div class="ow-table-scroll">
            <table class="ow-table" data-fits=fits data-fits-not=fits_not>
                <caption>{t.s("own-class-caption", "Seats and the kind of car each class expects")}</caption>
                <thead>
                    <tr>
                        <th scope="col">{t.s("col-class", "Class")}</th>
                        <th scope="col">{t.s("col-seats", "Seats")}</th>
                        <th scope="col">{t.s("col-expects", "Expects")}</th>
                        <th scope="col">{t.s("own-col-fare", "Fare")}</th>
                        <th scope="col">{t.s("own-col-pickup", "Pickup")}</th>
                        <th scope="col">{t.s("own-col-fit", "Your car")}</th>
                    </tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
        </div>
        <p class="ow-note">{t.s("own-sorter-note", "A reviewer checks the car itself: its age, its condition and, for Black, its colour.")}</p>
    }
    .into_any();
    let dash_page = view! {
        <h2 class="ow-h2">{t.s("own-dash-title", "Once you are approved")}</h2>
        <ol class="ow-fields ow-fields-plain">{numbered(dash, false)}</ol>
    }
    .into_any();
    let care_page = view! {
        <h2 class="ow-h2">{t.s("own-care-title", "The care calendar")}</h2>
        <p class="ow-lede">
            {t.s("own-care-lede", "General practice for a car in daily hire work. Your maker’s handbook and your local rules come first.")}
        </p>
        <ol class="ow-calendar" style="--ow-ink:url(#ow-ink)">{boxes}</ol>
    }
    .into_any();

    view! {
        <div class="rmhc-pg ow-page" data-pg="ownership">
            <header class="ow-head rmhc-head">
                <h1 class="rmhc-head-title">{t.s("ownership-title", "Keeping a coach")}</h1>
                <p class="ow-line">
                    {t.s("ownership-line-v2", "The car that carries a rider is the driver’s own. This is what it takes to bring one into the Mews and keep it there.")}
                </p>
                <div class="ow-actions">{cta("/rmh-cars/drive", apply, false)}</div>
            </header>
            <div class="ow-book">
                <div class="ow-tabs rmhc-site-tokens">
                    {tabs(Tabs {
                        name: "book",
                        label: t.s("own-tabs-label", "The pages of the service book"),
                        tabs: pages.into_iter().map(|(id, label)| Tab { id: id.to_owned(), label: label.to_owned() }).collect(),
                        chosen: 0,
                        panels: Some("ow"),
                        class: "",
                    })}
                </div>
                <div class="ow-leaf rmhc-paper">
                    <svg class="ow-ink-defs" width="0" height="0" aria-hidden="true" focusable="false" inner_html=INK></svg>
                    {panel("apply", false, apply_page)}
                    {panel("class", true, class_page)}
                    {panel("dash", true, dash_page)}
                    {panel("care", true, care_page)}
                </div>
            </div>
            <footer class="ow-close">
                <p class="ow-close-line">{t.s("own-closing", "Bring your car into the Mews.")}</p>
                <div class="ow-actions">
                    {cta("/rmh-cars/drive", apply, false)}
                    {cta("/rmh-cars/fares", t.s("own-closing-fares", "See what a trip pays"), true)}
                </div>
            </footer>
        </div>
    }
    .into_any()
}
