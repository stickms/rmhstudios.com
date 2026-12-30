//! `/rmh-cars/fares`: the tariff as a meter that prints its receipt (`FaresPage.tsx`).

use leptos::prelude::*;
use site_ui::i18n::use_t;

use super::parts::{Slider, Tab, Tabs, crown, cta, slider, tabs, trip_labels};
use crate::data::{self, BODIES, js, usd};

/// The meter as it starts, and as its reset leaves it.
const KM: u32 = 8;
const MINUTES: u32 = 18;
/// The worked payout: a $20.00 fare and a $3.00 tip.
const EXAMPLE: (f64, f64) = (2000.0, 300.0);

/// Seven polygons to a digit; the unlit stay faint so the structure reads.
const SEGMENTS: [(char, &str); 7] = [
    ('a', "M12 4L16 0H44L48 4L44 8H16Z"),
    ('g', "M12 50L16 46H44L48 50L44 54H16Z"),
    ('d', "M12 96L16 92H44L48 96L44 100H16Z"),
    ('b', "M52 6L56 10V44L52 48L48 44V10Z"),
    ('c', "M52 52L56 56V90L52 94L48 90V56Z"),
    ('f', "M8 6L12 10V44L8 48L4 44V10Z"),
    ('e', "M8 52L12 56V90L8 94L4 90V56Z"),
];

fn digit(value: Option<usize>) -> impl IntoView {
    let lit = value.map_or("", |v| data::SEGMENTS[v]);
    let segments = SEGMENTS
        .map(|(name, d)| {
            let class = if lit.contains(name) { "fr-seg fr-seg-on" } else { "fr-seg" };
            view! { <path d=d class=class data-seg=name.to_string()></path> }
        })
        .collect_view();
    view! { <svg viewBox="0 0 60 100" class="fr-digit" aria-hidden="true" focusable="false">{segments}</svg> }
}

/// One receipt line: its label, a dotted leader, the amount.
fn line(label: &'static str, note: Option<String>, amount: String, key: &'static str, strong: bool) -> impl IntoView {
    view! {
        <div class=if strong { "fr-line fr-line-strong" } else { "fr-line" } data-line=key>
            <dt>
                {label}
                {note.map(|note| view! { <span class="fr-line-note">{note}</span> })}
            </dt>
            <dd class="fr-lead" aria-hidden="true"></dd>
            <dd dir="ltr">{amount}</dd>
        </div>
    }
}

/// The payout of `payoutBreakdown`: fee, insurance, the driver's whole take.
fn payout(fare: f64, tip: f64) -> (f64, f64, f64) {
    let fee = data::round(fare * data::SERVICE_FEE_RATE);
    let insurance = (fare - fee).max(0.0).min(data::INSURANCE_MIN_CENTS.max(data::round(fare * data::INSURANCE_RATE)));
    (fee, insurance, (fare - fee - insurance).max(0.0) + tip)
}

fn percent(rate: f64) -> String {
    format!("{}%", js(data::round(rate * 100.0)))
}

pub fn page() -> AnyView {
    let t = use_t("c-rmh-cars");
    let name = BODIES[0].name;
    let multiplier = BODIES[0].multiplier;
    let r = data::reading(f64::from(KM), f64::from(MINUTES), multiplier);
    let reading_words = t.s("fares-meter-reading", "Fare {{amount}}");
    let reading = reading_words.replace("{{amount}}", &usd(r.total));
    let trip_words = t.s("fares-meter-trip", "{{km}} km, {{min}} min, {{name}}");
    let trip = trip_words
        .replace("{{km}}", &KM.to_string())
        .replace("{{min}}", &MINUTES.to_string())
        .replace("{{name}}", name);
    let digits = data::meter_digits(r.total)
        .into_iter()
        .enumerate()
        .map(|(i, d)| {
            view! {
                <span class="fr-cell">
                    {digit(d)}
                    {(i == 3).then(|| view! { <i class="fr-point"></i> })}
                </span>
            }
        })
        .collect_view();
    let km_words = t.s("estimator-km", "{{km}} km");
    let min_words = t.s("fares-min-value", "{{min}} min");
    let distance_note = t.s("fares-line-distance-note", "{{km}} km at {{rate}}");
    let time_note = t.s("fares-line-time-note", "{{min}} min at {{rate}}");
    let fill_note = |words: &str, key: &str, value: u32, rate: f64| {
        words.replace(key, &value.to_string()).replace("{{rate}}", &usd(rate))
    };
    let applied = t.s("fares-minimum-applied", "Minimum applied");
    let reset =
        t.with("fares-reset", "Reset to {{km}} km, {{min}} min", &[("km", &KM), ("min", &MINUTES)]).into_owned();

    let mut sorted: Vec<_> = BODIES.iter().collect();
    sorted.sort_by(|a, b| a.multiplier.total_cmp(&b.multiplier));
    let list = sorted.iter().map(|b| format!("{} ×{}", b.name, js(b.multiplier))).collect::<Vec<_>>().join(", ");
    let amount =
        |key: &'static str, english: &'static str, cents: f64| t.with(key, english, &[("v", &usd(cents))]).into_owned();
    let terms = [
        (
            "I",
            amount("tariff-flag-title", "Flag-fall: {{v}}", data::BASE_CENTS),
            t.s("tariff-flag-body", "Every fare starts from this base, however short the trip. The name comes from the taxi meter’s flag, lowered to start the count.").to_owned(),
        ),
        (
            "II",
            amount("tariff-distance-title", "Distance: {{v}} a kilometre", data::PER_KM_CENTS),
            t.s("tariff-distance-body", "Measured along the road route between your pickup and drop-off, not as the crow flies, from the same directions the map draws.").to_owned(),
        ),
        (
            "III",
            amount("tariff-time-title", "Time: {{v}} a minute", data::PER_MIN_CENTS),
            t.s("tariff-time-body", "The route’s expected driving time. A slow road costs a little more than a fast one of the same length, because it takes the driver longer.").to_owned(),
        ),
        (
            "IV",
            t.s("tariff-class-title", "Times the class").to_owned(),
            t.with("tariff-class-body", "The sum is multiplied by the class you choose: {{list}}.", &[("list", &list)]).into_owned(),
        ),
        (
            "V",
            amount("tariff-minimum-title", "Never below {{v}}", data::MINIMUM_CENTS),
            t.s("tariff-minimum-body", "A very short hop is rounded up to the minimum fare. That is the whole tariff: no surge pricing, no booking fee, no airport supplement.").to_owned(),
        ),
    ]
    .into_iter()
    .map(|(mark, title, body)| {
        view! {
            <li>
                <p class="fr-term-title">
                    <span class="fr-term-mark" aria-hidden="true">{mark}</span>
                    " "
                    {title}
                </p>
                <p class="fr-term-body">{body}</p>
            </li>
        }
    })
    .collect_view();

    let heads = trip_labels().map(|label| view! { <th scope="col">{label}</th> }).collect_view();
    let board = BODIES
        .iter()
        .map(|body| {
            let fares = data::SAMPLE_TRIPS
                .map(|(metres, seconds)| view! { <td dir="ltr">{usd(data::fare(metres, seconds, body.multiplier))}</td> })
                .collect_view();
            view! {
                <tr>
                    <th scope="row">{body.name}</th>
                    {fares}
                </tr>
            }
        })
        .collect_view();

    let (fee, insurance, driver) = payout(EXAMPLE.0, EXAMPLE.1);
    let least = payout(data::MINIMUM_CENTS, 0.0);
    let (fee_rate, insurance_rate) = (percent(data::SERVICE_FEE_RATE), percent(data::INSURANCE_RATE));
    let payout_lede = t
        .with(
            "fares-payout-lede",
            "RMH keeps {{fee}} as its service fee. {{ins}} of the fare, at least {{insMin}} a trip, pays for insurance and safety. The driver keeps the rest, and the whole tip.",
            &[("fee", &fee_rate), ("ins", &insurance_rate), ("insMin", &usd(data::INSURANCE_MIN_CENTS))],
        )
        .into_owned();
    let payout_minimum = t
        .with(
            "ledger-minimum",
            "On a minimum {{min}} fare the insurance floor applies: {{fee}} to RMH, {{ins}} to insurance, {{driver}} to the driver.",
            &[("min", &usd(data::MINIMUM_CENTS)), ("fee", &usd(least.0)), ("ins", &usd(least.1)), ("driver", &usd(least.2))],
        )
        .into_owned();
    let options = data::TIP_PERCENTS.map(percent).join(", ");
    let tips = t
        .with(
            "fares-tips-lede",
            "After a completed trip the rider is offered {{options}} of the fare, or any amount up to {{max}}. A tip is optional, and none of it is kept by RMH.",
            &[("options", &options), ("max", &usd(data::MAX_TIP_CENTS))],
        )
        .into_owned();
    let ledger = |label: String, amount: String, strong: bool| {
        view! {
            <div class=if strong { "fr-line fr-line-strong" } else { "fr-line" }>
                <dt>{label}</dt>
                <dd class="fr-lead" aria-hidden="true"></dd>
                <dd dir="ltr">{amount}</dd>
            </div>
        }
    };
    let flag = t.s("fares-line-flag", "Flag-fall");

    view! {
        <div class="rmhc-pg fr-page" data-pg="fares">
            <div class="fr-desk">
                <header class="fr-head">
                    <h1 class="fr-h1">{t.s("fares-h1", "RMH Cars hire tariff")}</h1>
                    <p class="fr-sum" dir="auto">
                        {t.with(
                            "fares-line",
                            "({{base}} + {{perKm}} a km + {{perMin}} a minute) × the class, never less than {{min}}. Shown before you book, charged after you arrive.",
                            &[("base", &usd(data::BASE_CENTS)), ("perKm", &usd(data::PER_KM_CENTS)), ("perMin", &usd(data::PER_MIN_CENTS)), ("min", &usd(data::MINIMUM_CENTS))],
                        ).into_owned()}
                    </p>
                </header>
                <section
                    class="fr-instrument"
                    aria-label=t.s("fares-meter-label", "Fare meter")
                    data-reading=reading_words
                    data-trip=trip_words
                    data-applied=applied
                    data-km=km_words
                    data-min=min_words
                    data-distance-note=distance_note
                    data-time-note=time_note
                    data-minimum-line=t.s("fares-line-minimum", "Minimum fare")
                >
                    <div class="fr-meter" role="img" aria-label=reading.clone()>
                        <span class="fr-dollar" aria-hidden="true">"$"</span>
                        <div class="fr-digits" dir="ltr" aria-hidden="true">{digits}</div>
                    </div>
                    <p class="fr-meter-status" aria-live="polite">
                        <span class="fr-sr">{format!("{reading}. ")}</span>
                        <span>{trip}</span>
                    </p>
                    <div class="fr-controls rmhc-site-tokens">
                        <div class="fr-control">
                            <label for="fr-km" class="fr-control-label">
                                {t.s("fares-km", "Distance")}
                                <output for="fr-km">{km_words.replace("{{km}}", &KM.to_string())}</output>
                            </label>
                            {slider(Slider { id: "fr-km", label: t.s("fares-km", "Distance"), min: 1, max: 40, value: KM })}
                        </div>
                        <div class="fr-control">
                            <label for="fr-min" class="fr-control-label">
                                {t.s("fares-minutes", "Driving time")}
                                <output for="fr-min">{min_words.replace("{{min}}", &MINUTES.to_string())}</output>
                            </label>
                            {slider(Slider { id: "fr-min", label: t.s("fares-minutes", "Driving time"), min: 1, max: 90, value: MINUTES })}
                        </div>
                        <div class="fr-control fr-control-wide">
                            <span class="fr-control-label">{t.s("estimator-class", "Class")}</span>
                            {tabs(Tabs {
                                name: "class",
                                label: t.s("estimator-class", "Class"),
                                tabs: BODIES.iter().map(|b| Tab { id: b.slug.to_owned(), label: b.name.to_owned() }).collect(),
                                chosen: 0,
                                panels: None,
                                class: "",
                            })}
                        </div>
                        <button
                            data-slot="button"
                            data-variant="default"
                            data-size="default"
                            class="relative inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-site border text-sm font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-4 [&_svg]:shrink-0 aria-invalid:border-site-danger border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle h-9 px-4 pointer-coarse:h-11 has-[>svg]:px-3 fr-reset"
                            disabled=true
                            type="button"
                        >
                            <span data-slot="button-label" class="contents">{reset}</span>
                        </button>
                    </div>
                </section>
                <article class="fr-strip rmhc-paper">
                    <header class="fr-strip-head">
                        {crown("fr-crown", false)}
                        <p class="fr-strip-title">{t.s("fares-strip-title", "Receipt")}</p>
                        <p>{t.s("fares-strip-sub", "Your trip, added up")}</p>
                    </header>
                    <dl class="fr-lines" aria-label=t.s("fares-trip-label", "Your trip, line by line") data-trip-lines="">
                        {line(flag, None, usd(r.flag), "flag", false)}
                        {line(t.s("fares-line-distance", "Distance"), Some(fill_note(distance_note, "{{km}}", KM, data::PER_KM_CENTS)), usd(r.distance), "distance", false)}
                        {line(t.s("fares-line-time", "Time"), Some(fill_note(time_note, "{{min}}", MINUTES, data::PER_MIN_CENTS)), usd(r.time), "time", false)}
                        {line(t.s("fares-line-subtotal", "Sum"), None, usd(r.subtotal), "subtotal", false)}
                        {line(t.s("fares-line-class", "Class"), Some(format!("{name} ×{}", js(multiplier))), usd(r.by_class), "class", false)}
                        {line(t.s("fares-line-total", "Total"), None, usd(r.total), "total", true)}
                    </dl>
                    <section class="fr-sec" aria-labelledby="fr-terms-h">
                        <h2 class="fr-h2" id="fr-terms-h">{t.s("tariff-chapters-label", "The fare, term by term")}</h2>
                        <ol class="fr-terms">{terms}</ol>
                    </section>
                    <section class="fr-sec" aria-labelledby="fr-board-h">
                        <h2 class="fr-h2" id="fr-board-h">{t.s("fares-table-title", "Every class, three trips")}</h2>
                        <p class="fr-note">{t.s("fares-table-lede", "Before tips. Real trips are priced from their own route.")}</p>
                        <div class="fr-table-scroll">
                            <table class="fr-table">
                                <caption class="fr-sr">{t.s("fares-table-caption", "Fares by class for three reference trips")}</caption>
                                <thead>
                                    <tr>
                                        <th scope="col">{t.s("col-class", "Class")}</th>
                                        {heads}
                                    </tr>
                                </thead>
                                <tbody>{board}</tbody>
                            </table>
                        </div>
                    </section>
                    <section class="fr-sec" aria-labelledby="fr-payout-h">
                        <h2 class="fr-h2" id="fr-payout-h">
                            {t.with("fares-payout-title", "Where a {{fare}} fare goes", &[("fare", &usd(EXAMPLE.0))]).into_owned()}
                        </h2>
                        <p class="fr-note">{payout_lede}</p>
                        <dl class="fr-lines">
                            {ledger(t.s("ledger-fare", "Fare paid by the rider").to_owned(), usd(EXAMPLE.0), false)}
                            {ledger(t.with("ledger-fee", "RMH service fee ({{fee}})", &[("fee", &fee_rate)]).into_owned(), format!("−{}", usd(fee)), false)}
                            {ledger(t.with("ledger-insurance", "Insurance and safety ({{ins}})", &[("ins", &insurance_rate)]).into_owned(), format!("−{}", usd(insurance)), false)}
                            {ledger(t.s("ledger-tip", "Tip, passed on in full").to_owned(), format!("+{}", usd(EXAMPLE.1)), false)}
                            {ledger(t.s("ledger-driver", "The driver takes home").to_owned(), usd(driver), true)}
                        </dl>
                        <p class="fr-note">{payout_minimum}</p>
                    </section>
                    <section class="fr-sec" aria-labelledby="fr-tips-h">
                        <h2 class="fr-h2" id="fr-tips-h">{t.s("fares-tips-title", "Tips")}</h2>
                        <p class="fr-note">{tips}</p>
                    </section>
                    <footer class="fr-strip-foot">
                        <p>{t.s("fares-closing", "Price your own route.")}</p>
                        <div class="fr-actions">
                            {cta("/rmh-cars/ride", t.s("cta-ride", "Request a ride"), false)}
                            {cta("/rmh-cars/rideshare", t.s("fares-estimator", "Try the estimator"), true)}
                        </div>
                    </footer>
                </article>
            </div>
        </div>
    }
    .into_any()
}
