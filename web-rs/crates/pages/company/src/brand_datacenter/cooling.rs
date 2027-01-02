//! A thermal camera on one hall (`CoolingPage.tsx`), painted by the plain CSS grid: the WebGL shimmer is not drawn.
//! Choosing a design and reading a rack is `browser/brand_datacenter/`.

use leptos::prelude::*;

use super::shared::{ROOT, campus_href, cooling_label, cooling_lines, desk_href, frame, names, panel_head};
use crate::calc::brand_datacenter::{
    ASHRAE_HIGH_C, ASHRAE_LOW_C, CAMPUSES, HALL_RACKS, HALL_ROWS, IRON_STOPS, hall_summary, hottest, inlet,
    iron_fraction, iron_rgb, percent, rack_kw, thermal_band, weighted,
};
use crate::i18n::use_t;

const BANDS: [&str; 4] = ["cool", "warm", "hot", "over"];

fn camera() -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let mode = 0;
    let at = hottest(mode);
    let spot = inlet(mode, at.0, at.1);
    let (max, in_envelope) = hall_summary(mode);
    let modes = [
        (t.s("cool-mode-open", "Open aisles, raised floor"), t.s("cool-mode-open-desc", "Cold air up through the tiles at 18 °C and nothing to stop the exhaust wrapping round the row ends. The two 40 kW accelerator rows cook their own inlets.")),
        (t.s("cool-mode-rdhx", "Contained, rear-door exchangers"), t.s("cool-mode-rdhx-desc", "Hot aisle containment and a water coil on the back of every cabinet: 85% of the heat is caught where it is made, so supply can run at 22 °C.")),
        (t.s("cool-mode-dlc", "Direct-to-chip liquid"), t.s("cool-mode-dlc-desc", "Cold plates take the die heat straight into water. The air only carries what is left — memory, drives, power supplies — so it can be supplied at 24 °C.")),
    ];
    let bands = [
        t.s("cool-band-cool", "Up to 22.5 °C").to_string(),
        t.with("cool-band-warm", "To {{high}} °C, inside the envelope", &[("high", &ASHRAE_HIGH_C)]).into_owned(),
        t.s("cool-band-hot", "To 32 °C").to_string(),
        t.s("cool-band-over", "Above 32 °C").to_string(),
    ];
    let buttons = modes
        .into_iter()
        .enumerate()
        .map(|(i, (name, desc))| {
            view! {
                <button type="button" class="co-mode" aria-pressed=(i == mode).to_string() data-mode=i data-desc=desc>
                    <span class="co-mode-n">{i + 1}</span>
                    {name}
                </button>
            }
        })
        .collect_view();
    let cell_words = t
        .with(
            "co-cell",
            "Row {{r}}, rack {{c}}: {{temp}} °C, {{kw}} kW",
            &[("r", &"%r%"), ("c", &"%c%"), ("temp", &"%temp%"), ("kw", &"%kw%")],
        )
        .into_owned();
    let rows = (0..HALL_ROWS)
        .map(|r| {
            let cells = (0..HALL_RACKS)
                .map(|c| {
                    let temp = inlet(mode, r, c);
                    let kw = rack_kw(r, c);
                    let mut class = format!("co-cell is-{}", BANDS[thermal_band(temp)]);
                    if kw >= 40 {
                        class.push_str(" is-dense");
                    }
                    if at == (r, c) {
                        class.push_str(" is-spot");
                    }
                    let [red, green, blue] = iron_rgb(temp);
                    let shown = format!("{temp:.1}");
                    let label = t.with(
                        "co-cell",
                        "Row {{r}}, rack {{c}}: {{temp}} °C, {{kw}} kW",
                        &[("r", &(r + 1)), ("c", &(c + 1)), ("temp", &shown), ("kw", &kw)],
                    );
                    view! {
                        <div
                            role="gridcell"
                            tabindex=if (r, c) == (2, 0) { "0" } else { "-1" }
                            class=class
                            style=format!("--r:{r};--c:{c};--iron:rgb({red} {green} {blue})")
                            data-r=r
                            data-c=c
                            aria-label=label
                        >
                            <span class="co-fig" aria-hidden="true">{shown}</span>
                        </div>
                    }
                })
                .collect_view();
            view! { <div role="row" class="co-row">{cells}</div> }
        })
        .collect_view();
    let stops = IRON_STOPS
        .iter()
        .enumerate()
        .map(|(i, s)| format!("rgb({} {} {}) {}%", s[0], s[1], s[2], i * 25))
        .collect::<Vec<_>>()
        .join(", ");
    let low = iron_fraction(ASHRAE_LOW_C) * 100.0;
    let high = iron_fraction(ASHRAE_HIGH_C) * 100.0;
    let env = (iron_fraction(ASHRAE_HIGH_C) - iron_fraction(ASHRAE_LOW_C)) * 100.0;
    view! {
        <div class="co-cam" data-gl="off">
            <canvas class="co-canvas" aria-hidden="true"></canvas>
            <div class="co-modes" role="group" aria-label=t.s("cool-window-modes", "Cooling design")>{buttons}</div>
            <div
                class="co-grid"
                role="grid"
                aria-label=t.s("cool-window-label", "Rack inlet temperature, °C, by row and rack")
                data-cell=cell_words
            >
                {rows}
            </div>
            <div class="co-osd">
                <dl class="co-read">
                    <div>
                        <dt>{t.s("cool-max", "Hottest inlet")}</dt>
                        <dd>{format!("{max:.1} °C")}</dd>
                    </div>
                    <div>
                        <dt>{t.s("cool-envelope", "Racks inside ASHRAE 18–27 °C")}</dt>
                        <dd>{format!("{}%", percent(in_envelope))}</dd>
                    </div>
                </dl>
                <div
                    class="co-scale"
                    role="img"
                    aria-label=t.s("co-scale-alt", "Colour scale, 16 to 44 °C, with the 18 to 27 °C envelope marked")
                >
                    <span class="co-bar" style=format!("background:linear-gradient(to right, {stops})")></span>
                    <span class="co-env" style=format!("inset-inline-start:{low}%;inline-size:{env}%")></span>
                    <span class="co-tick" style=format!("inset-inline-start:{}%", iron_fraction(spot) * 100.0)></span>
                    <span class="co-sc co-sc-b" style=format!("inset-inline-start:{low}%")>{ASHRAE_LOW_C}</span>
                    <span class="co-sc co-sc-c" style=format!("inset-inline-start:{high}%")>{ASHRAE_HIGH_C}</span>
                    <span class="co-sc co-sc-d">"44 °C"</span>
                </div>
                <p class="co-spot" aria-live="polite">
                    <span
                        class="co-spot-id"
                        data-words=t.with("co-spot-id", "Row {{r}} · rack {{c}}", &[("r", &"%r%"), ("c", &"%c%")])
                    >
                        {t.with("co-spot-id", "Row {{r}} · rack {{c}}", &[("r", &(at.0 + 1)), ("c", &(at.1 + 1))])}
                    </span>
                    <span class="co-spot-t">{format!("{spot:.1} °C")}</span>
                    <span class="co-spot-kw" data-words=t.with("co-spot-kw", "{{kw}} kW", &[("kw", &"%kw%")])>
                        {t.with("co-spot-kw", "{{kw}} kW", &[("kw", &rack_kw(at.0, at.1))])}
                    </span>
                    <span class="co-spot-band" data-bands=bands.join("|")>{bands[thermal_band(spot)].clone()}</span>
                </p>
            </div>
            <p class="co-desc" aria-live="polite">{modes[mode].1}</p>
        </div>
    }
}

pub fn page() -> AnyView {
    let t = use_t("c-rmh-datacenter");
    let names = names();
    let loops = [
        ("C-01", t.s("pow-cool-free", "Indirect free cooling"), t.s("pow-cool-free-desc", "Dublin and Hillsboro. Outside air cools a sealed internal loop through a heat exchanger, so the hall never breathes what is outside it. 8,400 usable hours a year in Dublin.")),
        ("C-02", t.s("pow-cool-rdhx", "Rear-door heat exchangers"), t.s("pow-cool-rdhx-desc", "Ashburn and Frankfurt. Water at the back of the cabinet catches the heat where it is made, which keeps the hall itself at a working temperature for the people in it.")),
        ("C-03", t.s("pow-cool-dlc", "Direct-to-chip liquid"), t.s("pow-cool-dlc-desc", "Singapore throughout, and the accelerator halls everywhere else. Cold plates on the die, a CDU per row, and a dry-cooler loop that never touches the building chillers.")),
    ]
    .map(|(code, name, desc)| {
        view! {
            <li>
                <span class="co-code">{code}</span>
                <h2 class="co-h3">{name}</h2>
                <p>{desc}</p>
            </li>
        }
    })
    .into_iter()
    .collect_view();
    let cards = CAMPUSES
        .iter()
        .enumerate()
        .map(|(i, c)| {
            view! {
                <li class="co-card">
                    <a href=campus_href(c.id) class="co-card-link">
                        <span class="co-card-code">{c.code}</span>
                        <span class="co-card-name">{names[i]}</span>
                    </a>
                    <p class="co-card-cool">{cooling_label(c.cooling)}</p>
                    <p class="co-card-note">{cooling_lines()[i]}</p>
                    <dl class="co-card-fig">
                        <div>
                            <dt>{t.s("cool-th-pue", "PUE")}</dt>
                            <dd>{format!("{:.2}", c.pue)}</dd>
                        </div>
                        <div>
                            <dt>{t.s("cool-th-wue", "WUE, L/kWh")}</dt>
                            <dd>{format!("{:.2}", c.wue)}</dd>
                        </div>
                    </dl>
                </li>
            }
        })
        .collect_view();
    let main = view! {
        <div class="co-page">
            <header class="co-head">
                {panel_head("cooling", None)}
                <h1 class="co-h1">{t.s("pow-s3-heading", "Three loops, chosen by climate")}</h1>
                <p class="co-lede">
                    {t.s("pow-s3-lede", "There is no single right cooling design; there is a right one for the ambient outside the wall. Each campus was built for its own climate rather than to a group standard.")}
                </p>
            </header>
            <section class="co-stage" aria-labelledby="co-cam-h">
                <h2 id="co-cam-h" class="co-sr">{t.s("cool-window-heading", "One hall, glazed by inlet temperature")}</h2>
                {camera()}
                <p class="co-caption">
                    {t.with(
                        "cool-window-caption",
                        "An illustrative first-order model, not telemetry: inlet = supply + 0.45 °C per uncaptured kW, 35% worse at row ends where exhaust wraps round. Rows 3 and 4 are 40 kW accelerator rows; the rest draw 8–14 kW. ASHRAE recommends {{low}}–{{high}} °C at the inlet.",
                        &[("low", &ASHRAE_LOW_C), ("high", &ASHRAE_HIGH_C)],
                    )}
                </p>
            </section>
            <section class="co-loops">
                <ol class="co-loop-list">{loops}</ol>
            </section>
            <section class="co-campuses">
                <h2 class="co-h2">{t.s("cool-campus-heading", "What each building was built around")}</h2>
                <ul class="co-cards">{cards}</ul>
                <p class="co-fleet">
                    <span class="co-fleet-fig">{format!("{:.2}", weighted(|c| c.wue))}</span>
                    <span>
                        <strong>{t.s("cool-fleet", "Fleet, weighted by load")}</strong>
                        " · " {t.s("cool-th-wue", "WUE, L/kWh")}
                    </span>
                </p>
                <p class="co-note">
                    {t.s("pow-heat-water-desc", "Fleet WUE is 0.31 L/kWh and Hillsboro is 0.21. Evaporative cooling trades water for electricity, so publishing PUE without WUE tells only the flattering half of that trade.")}
                </p>
            </section>
            <footer class="co-cta">
                <h2 class="co-cta-h">{t.s("cool-cta-heading", "Bring the 40 kW cabinet; we have the manifold")}</h2>
                <p class="co-lede">
                    {t.s("con-a2", "Standard density, two to three weeks from signature at any campus with committed capacity below 85%. Liquid-cooled rows are quoted individually because the manifold work is real.")}
                </p>
                <div class="co-cta-row">
                    <a href=desk_href("Accelerated compute") class="co-btn">{t.s("cool-cta-button", "Quote a liquid-cooled row")}</a>
                    <a href=format!("{ROOT}/power") class="co-link-u">{t.s("read-the-power-file", "How the power train is built")}</a>
                </div>
            </footer>
        </div>
    };
    frame("cooling", &format!("{ROOT}/cooling"), main)
}
