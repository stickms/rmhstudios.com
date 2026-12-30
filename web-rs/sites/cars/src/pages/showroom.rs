//! `/rmh-cars/models`: the drawing office and the model room (`ShowroomPage.tsx`).

use leptos::prelude::*;
use site_ui::i18n::use_t;

use super::parts::{
    Elevation, Tab, Tabs, cta, elevation, eta, flat_car, model_path, number, plate, stage_sheet, switch, tabs, times,
    turntable, words,
};
use crate::data::{self, BODIES, Body, js, metres};

const ZONES: [&str; 7] = ["A", "B", "C", "D", "E", "F", "G"];
const AXES: [&str; 4] = ["length", "seats", "pickup", "fare"];

fn value(body: &Body, axis: &str) -> f64 {
    match axis {
        "length" => body.length,
        "seats" => body.seats as f64,
        "pickup" => f64::from(body.eta.0 + body.eta.1) / 2.0,
        _ => body.multiplier,
    }
}

/// Where each body stands when the sheet is sorted by `axis`, and how long its bar is.
fn sorted(axis: &str) -> Vec<(usize, f64)> {
    let mut order: Vec<usize> = (0..BODIES.len()).collect();
    order.sort_by(|&a, &b| value(&BODIES[a], axis).total_cmp(&value(&BODIES[b], axis)).then(a.cmp(&b)));
    let max = BODIES.iter().fold(0.0_f64, |m, body| m.max(value(body, axis)));
    BODIES
        .iter()
        .enumerate()
        .map(|(i, body)| (order.iter().position(|&o| o == i).unwrap_or_default(), value(body, axis) / max))
        .collect()
}

fn figure_text(body: &Body, axis: &str) -> String {
    let t = use_t("c-rmh-cars");
    match axis {
        "length" => metres(data::dimensions(body).length),
        "seats" => t
            .count("fact-seat-count", "{{n}} seat", "{{n}} seats", body.seats)
            .replace("{{n}}", &number(body.seats as f64)),
        "pickup" => eta(&body.eta.0.to_string(), &body.eta.1.to_string()),
        _ => times(&js(body.multiplier)),
    }
}

fn label(body: &Body) -> String {
    use_t("c-rmh-cars")
        .count(
            "sheet-body-label-count",
            "{{name}}, {{length}}, {{seats}} seat: view the model",
            "{{name}}, {{length}}, {{seats}} seats: view the model",
            body.seats,
        )
        .replace("{{name}}", body.name)
        .replace("{{length}}", &metres(data::dimensions(body).length))
        .replace("{{seats}}", &number(body.seats as f64))
}

fn name_link(body: &Body) -> impl IntoView {
    view! {
        <a class="ms-name" aria-label=label(body) href=model_path(body.slug)>
            <span class="ms-name-main">{body.name}</span>
            <span class="ms-name-epithet">{words(body.slug).epithet}</span>
        </a>
    }
}

/// What the title block says of one body.
fn block(body: &'static Body) -> impl IntoView {
    let t = use_t("c-rmh-cars");
    let dims = data::dimensions(body);
    let copy = words(body.slug);
    let open = t.with("showroom-open", "Open the {{name}} door", &[("name", &body.name)]).into_owned();
    view! {
        <p class="ms-block-h">{t.s("showroom-block-h", "Title block")}</p>
        <p class="ms-block-name">{body.name}</p>
        <p class="ms-block-epithet">{copy.epithet}</p>
        <p class="ms-block-blurb">{copy.blurb}</p>
        <dl class="ms-block-grid">
            <div>
                <dt>{t.s("dim-length", "Length")}</dt>
                <dd dir="ltr">{metres(dims.length)}</dd>
            </div>
            <div>
                <dt>{t.s("dim-width", "Width")}</dt>
                <dd dir="ltr">{metres(dims.width)}</dd>
            </div>
            <div>
                <dt>{t.s("dim-height", "Height")}</dt>
                <dd dir="ltr">{metres(dims.height)}</dd>
            </div>
            <div>
                <dt>{t.s("spec-seats", "Seats")}</dt>
                <dd>{body.seats}</dd>
            </div>
            <div>
                <dt>{t.s("spec-pickup", "Typical pickup")}</dt>
                <dd>{eta(&body.eta.0.to_string(), &body.eta.1.to_string())}</dd>
            </div>
            <div>
                <dt>{t.s("spec-multiplier", "Fare multiplier")}</dt>
                <dd dir="ltr">{times(&js(body.multiplier))}</dd>
            </div>
        </dl>
        <a class="rmhc-cta rmhc-cta-line" href=model_path(body.slug)>{open}</a>
    }
}

pub fn page() -> AnyView {
    let t = use_t("c-rmh-cars");
    let sorts: Vec<_> = AXES.iter().map(|axis| sorted(axis)).collect();
    let labels = [
        t.s("sort-length", "Length"),
        t.s("sort-seats", "Seats"),
        t.s("sort-pickup", "Pickup"),
        t.s("sort-fare", "Fare"),
    ];
    let rows = BODIES
        .iter()
        .enumerate()
        .map(|(i, body)| {
            let (rank, bar) = sorts[0][i];
            // What the row says on each axis, in the strip's order: rank, bar, figure.
            let said: Vec<_> =
                AXES.iter().enumerate().map(|(a, axis)| (sorts[a][i].0, js(sorts[a][i].1), figure_text(body, axis))).collect();
            let said = lines_of(&said);
            view! {
                <li class="ms-row" data-model=body.slug data-said=said style=format!("--ms-i:{rank};--ms-bar:{}", js(bar))>
                    <span class="ms-zone" aria-hidden="true">{ZONES[rank]}</span>
                    {elevation(body, Elevation { fleet: true, dims: true, title: None, class: "ms-car", stroke: 1.5 })}
                    {name_link(body)}
                    <span class="ms-figure">
                        <span class="ms-bar" aria-hidden="true"></span>
                        <span class="ms-value" dir="ltr">{figure_text(body, AXES[0])}</span>
                    </span>
                </li>
            }
        })
        .collect_view();
    let stack = BODIES
        .iter()
        .map(|body| {
            elevation(body, Elevation { fleet: true, dims: false, title: None, class: "ms-overlay-car", stroke: 1.5 })
        })
        .collect_view();
    let legend = BODIES.iter().map(|body| view! { <li>{name_link(body)}</li> }).collect_view();
    let (mut short, mut long) = (f64::INFINITY, 0.0_f64);
    for body in &BODIES {
        short = short.min(data::dimensions(body).length);
        long = long.max(data::dimensions(body).length);
    }
    let sheet_note = t
        .with(
            "showroom-sheet-note",
            "Drawn from the hull sections. The shortest body is {{short}} long and the longest {{long}}.",
            &[("short", &metres(short)), ("long", &metres(long))],
        )
        .into_owned();
    let picks = BODIES
        .iter()
        .enumerate()
        .map(|(i, body)| {
            let on = i == 0;
            let p = plate(body);
            view! {
                <button
                    type="button"
                    role="radio"
                    aria-checked=on.to_string()
                    class="ms-pick"
                    data-slug=body.slug
                    data-description=p.description
                    data-plate=p.plate
                    data-flat=p.flat
                    data-left=p.left
                    data-right=p.right
                >
                    <span class="ms-pick-tick" aria-hidden="true">{if on { "■" } else { "□" }}</span>
                    {body.name}
                </button>
            }
        })
        .collect_view();
    // What the script puts in when another body is picked: its title block and its flat drawing.
    let kept = BODIES
        .iter()
        .map(|body| {
            view! {
                <template data-block=body.slug>{block(body)}</template>
                <template data-flat-car=body.slug>{flat_car(body, plate(body).description)}</template>
            }
        })
        .collect_view();

    view! {
        {stage_sheet()}
        <div class="rmhc-pg ms-page" data-pg="models">
            <div class="ms-wrap">
                <header class="ms-head rmhc-head">
                    <h1 class="rmhc-head-title">{t.s("showroom-sheet-title", "The showroom")}</h1>
                    <p class="ms-lede rmhc-lede">
                        {t.s("showroom-line", "Every vehicle the rideshare dispatches is drawn from the same few cross-sections down its centreline. Turn one on the turntable, then open its door for the full draught.")}
                    </p>
                </header>
                <section class="ms-sheet" aria-labelledby="ms-sheet-h">
                    <div class="ms-zones" aria-hidden="true">
                        {ZONES.map(|z| view! { <span>{z}</span> }).collect_view()}
                    </div>
                    <div class="ms-controls rmhc-site-tokens">
                        <h2 class="ms-h2" id="ms-sheet-h">{t.s("showroom-sheet-h", "Seven bodies, one hull, one scale")}</h2>
                        {tabs(Tabs {
                            name: "sort",
                            label: t.s("sort-label", "Sort the sheet by"),
                            tabs: AXES.iter().zip(labels).map(|(id, label)| Tab { id: (*id).to_owned(), label: label.to_owned() }).collect(),
                            chosen: 0,
                            panels: None,
                            class: "ms-tabs",
                        })}
                        <label class="ms-overlay-toggle">
                            {switch(t.s("overlay-label", "Overlay at one scale"))}
                            <span>{t.s("overlay-label", "Overlay at one scale")}</span>
                        </label>
                    </div>
                    <ol class="ms-rows" style="--ms-n:7">{rows}</ol>
                    <template data-overlay="">
                        <div class="ms-overlay">
                            <div class="ms-overlay-stack" aria-hidden="true">{stack}</div>
                            <p class="ms-note">
                                {t.s("overlay-note", "All seven on one ground line, drawn in metres: one hull, seven bodies.")}
                            </p>
                            <ul class="ms-legend">{legend}</ul>
                        </div>
                    </template>
                    <p class="ms-sheetnote">{sheet_note}</p>
                </section>
                <section class="ms-room" aria-labelledby="ms-room-h">
                    <div class="ms-room-main rmhc-site-tokens">
                        <h2 class="ms-h2" id="ms-room-h">{t.s("showroom-picker", "On the turntable")}</h2>
                        <div role="radiogroup" aria-labelledby="ms-room-h" class="ms-picker">{picks}</div>
                        {turntable(0, "ms-stage")}
                    </div>
                    <div class="ms-block" aria-live="polite">{block(&BODIES[0])}</div>
                    {kept}
                </section>
                <footer class="ms-close">
                    <p class="ms-close-line">{t.s("showroom-closing", "Seen enough coachwork? Ride in it.")}</p>
                    <p>{t.s("showroom-closing-body", "Every class in the showroom can be booked from the ride page.")}</p>
                    <div class="ms-close-actions">
                        {cta("/rmh-cars/ride", t.s("cta-ride", "Request a ride"), false)}
                        {cta("/rmh-cars/fares", t.s("home-tariff-cta", "Read the tariff"), true)}
                    </div>
                </footer>
            </div>
        </div>
    }
    .into_any()
}

/// One row's figures as the script reads them: a line per axis, `rank`, `bar` and the figure, tab-separated.
fn lines_of(said: &[(usize, String, String)]) -> String {
    said.iter().map(|(rank, bar, figure)| format!("{rank}\t{bar}\t{figure}")).collect::<Vec<_>>().join("\n")
}
