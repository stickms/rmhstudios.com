//! One campus as a dossier (`CampusPage.tsx`, `CampusDrawings.tsx`, `campus/HallModel.tsx`). The model is the SVG
//! React shows without WebGL; turning it is `browser/brand_datacenter/`.

use leptos::prelude::*;

use super::shared::{
    ROOT, accent, campus_href, cooling_label, cooling_lines, current, descriptions, desk_href, floors, frame, names,
    panel_head, supply_label,
};
use crate::address::Address;
use crate::calc::brand_datacenter::{
    CAMPUSES, Campus, HOME_PITCH, HOME_YAW, PUE_TARGET, code_stretch, model, percent, pue_fraction, racks, rtt,
    wireframe,
};
use crate::i18n::use_t;
use crate::pages::page::{Drawn, Head, drawn};

/// The names a campus page is headed with in search results, which are not translated.
const TITLES: [&str; 6] = [
    "Ashburn, Virginia",
    "Dublin, Ireland",
    "Singapore",
    "Frankfurt, Germany",
    "Hillsboro, Oregon",
    "São Paulo, Brazil",
];

pub fn draw(address: &Address) -> Option<Drawn> {
    let id = address.param("campus");
    let i = CAMPUSES.iter().position(|c| c.id == id)?;
    let name = TITLES[i];
    let path = campus_href(CAMPUSES[i].id);
    let head = Head {
        title: format!("{name} — RMH Datacenter"),
        description: format!(
            "The {name} campus of RMH Datacenter: its hall, contracted power, PUE, cooling, power sourcing, carriers, committed capacity and latency to the other five campuses."
        ),
        path: path.clone(),
        ..Head::default()
    };
    Some(drawn(frame("campus", &path, page(i)))?.with_head(head))
}

fn hall_model(c: &'static Campus, label: String) -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let wf = wireframe(&c.hall, HOME_YAW, HOME_PITCH, 4, 4);
    let lines = model(c, &wf);
    let [x, y, w, h] = lines.view;
    let wires = wf
        .wires
        .iter()
        .map(|wire| {
            let points = wire.points.iter().map(|(x, y)| format!("{x:.1},{y:.1}")).collect::<Vec<_>>().join(" ");
            view! {
                <polyline points=points fill="none" class="cm-wire" stroke-opacity=format!("{:.2}", 0.35 + 0.5 * wire.depth)></polyline>
            }
        })
        .collect_view();
    let rows = lines
        .racks
        .iter()
        .map(|&[(ax, ay), (bx, by), (ex, ey)]| {
            view! {
                <g>
                    <line x1=bx y1=by x2=ex y2=ey class="cm-rack-dim"></line>
                    <line x1=ax y1=ay x2=bx y2=by class="cm-rack-lit"></line>
                </g>
            }
        })
        .collect_view();
    let fibres = lines
        .fibres
        .iter()
        .map(|points| {
            let points = points.iter().map(|(x, y)| format!("{x:.1},{y:.1}")).collect::<Vec<_>>().join(" ");
            view! { <polyline points=points fill="none" class="cm-fibre"></polyline> }
        })
        .collect_view();
    view! {
        <figure class="cm-model" data-live="false">
            <div
                class="cm-stage"
                tabindex="0"
                role="group"
                aria-roledescription=t.s("campus-model-role", "orbitable model")
                aria-label=label
                data-campus=c.id
            >
                <svg class="cm-svg" viewBox=format!("{x:.1} {y:.1} {w:.1} {h:.1}") aria-hidden="true">
                    {wires}
                    {rows}
                    {fibres}
                </svg>
            </div>
            <div class="cm-controls">
                <button type="button" class="cm-btn" data-turn="left" aria-label=t.s("campus-turn-left", "Turn the model left")>"◂"</button>
                <button type="button" class="cm-btn" data-turn="home">{t.s("campus-reset", "Reset view")}</button>
                <button type="button" class="cm-btn" data-turn="right" aria-label=t.s("campus-turn-right", "Turn the model right")>"▸"</button>
            </div>
        </figure>
    }
}

/// The PUE on a half dial from 1.00 to the 1.40 floor, with the 1.20 target ticked.
fn dial(pue: f64, label: &'static str, target: &'static str) -> impl IntoView {
    const R: f64 = 78.0;
    let at = |f: f64, r: f64| {
        let a = std::f64::consts::PI * (1.0 - f);
        (100.0 + a.cos() * r, 100.0 - a.sin() * r)
    };
    let f = pue_fraction(pue);
    let (nx, ny) = at(f, R - 10.0);
    let target_f = pue_fraction(PUE_TARGET);
    let (t0x, t0y) = at(target_f, R - 14.0);
    let (t1x, t1y) = at(target_f, R + 8.0);
    let (sx, sy) = at(0.0, R);
    let (ex, ey) = at(1.0, R);
    let (px, py) = at(f, R);
    view! {
        <figure class="cm-dial">
            <svg viewBox="0 0 200 120" role="img" aria-label=format!("{label} {pue:.2}")>
                <path d=format!("M{sx} {sy}A{R} {R} 0 0 1 {ex} {ey}") class="cm-dial-track"></path>
                <path d=format!("M{sx} {sy}A{R} {R} 0 0 1 {px} {py}") class="cm-dial-fill"></path>
                <line x1=t0x y1=t0y x2=t1x y2=t1y class="cm-dial-tick"></line>
                <line x1="100" y1="100" x2=nx y2=ny class="cm-dial-needle"></line>
                <circle cx="100" cy="100" r="4" class="cm-dial-hub"></circle>
                <text x=sx y="116" text-anchor="middle" class="cm-dial-n">"1.00"</text>
                <text x=ex y="116" text-anchor="middle" class="cm-dial-n">"1.40"</text>
                <text x=(t0x + t1x) / 2.0 y=t1y - 6.0 text-anchor="middle" class="cm-dial-n">{format!("{PUE_TARGET:.2}")}</text>
            </svg>
            <figcaption>
                <span class="cm-dial-v">{format!("{pue:.2}")}</span>
                " " {label} " "
                <span class="cm-dial-t">{target}</span>
            </figcaption>
        </figure>
    }
}

/* The drawings (`CampusDrawings.tsx`). */

fn rack_count(lit: u32, total: u32, label: String) -> impl IntoView {
    const COLS: u32 = 40;
    const P: u32 = 9;
    let rows = total.div_ceil(COLS);
    let ticks = (0..total)
        .map(|i| {
            view! {
                <rect
                    class=if i < lit { "cm-tick is-lit" } else { "cm-tick" }
                    x=(i % COLS) * P + 1
                    y=(i / COLS) * P + 1
                    width=P - 3
                    height=P - 2
                ></rect>
            }
        })
        .collect_view();
    view! {
        <figure class="cm-fig">
            <svg viewBox=format!("0 0 {} {}", COLS * P, rows * P) role="img" aria-label=format!("{label}: {lit} / {total}")>
                {ticks}
            </svg>
            <figcaption class="cm-mono">
                <span>{label}</span>
                <span>{format!("{lit} / {total}")}</span>
            </figcaption>
        </figure>
    }
}

fn renewable_scale(share: f64, label: &'static str, grid: &'static str) -> impl IntoView {
    let pct = percent(share);
    let fill = (share > 0.0)
        .then(|| view! { <rect class="cm-green-fill" x="1" y="1" width=318.0 * share height="30"></rect> });
    let rest =
        (share <= 0.0).then(|| view! { <text class="cm-grid-word" x="160" y="22" text-anchor="middle">{grid}</text> });
    view! {
        <figure class="cm-fig">
            <svg viewBox="0 0 320 44" role="img" aria-label=format!("{label}: {pct}%")>
                <defs>
                    <pattern id="cm-hatch" width="8" height="8" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
                        <line x1="0" y1="0" x2="0" y2="8" class="cm-hatch-line"></line>
                    </pattern>
                </defs>
                <rect class="cm-grid-fill" x="1" y="1" width="318" height="30" fill="url(#cm-hatch)"></rect>
                {fill}
                <rect class="cm-frame" x="1" y="1" width="318" height="30"></rect>
                {rest}
                <path class="cm-ticks" d="M80.5 31V38M160.5 31V38M240.5 31V38"></path>
            </svg>
            <figcaption class="cm-mono">
                <span>{label}</span>
                <span>{format!("{pct}%")}</span>
            </figcaption>
        </figure>
    }
}

fn pue_scale(pue: f64, label: &'static str) -> impl IntoView {
    let target = format!("{PUE_TARGET:.2}");
    let x = 16.0 + pue_fraction(pue) * 288.0;
    let tx = 16.0 + pue_fraction(PUE_TARGET) * 288.0;
    let ticks = [1.0, 1.1, 1.3, 1.4]
        .map(|v: f64| {
            let x = 16.0 + pue_fraction(v) * 288.0;
            view! {
                <g class="cm-ticks">
                    <path d=format!("M{x} 20V34")></path>
                    <text class="cm-svg-n" x=x y="50" text-anchor="middle">{format!("{v:.2}")}</text>
                </g>
            }
        })
        .into_iter()
        .collect_view();
    view! {
        <figure class="cm-fig">
            <svg viewBox="0 0 320 58" role="img" aria-label=format!("{label}: {pue:.2}, {target}")>
                <path class="cm-rail" d="M16 27H304"></path>
                <path class="cm-rail-fill" d=format!("M16 27H{x}")></path>
                {ticks}
                <path class="cm-target" d=format!("M{tx} 14V40")></path>
                <text class="cm-svg-n is-target" x=tx y="11" text-anchor="middle">{target.clone()}</text>
                <path class="cm-now" d=format!("M{x} 17l8 10-8 10-8-10Z")></path>
            </svg>
            <figcaption class="cm-mono">
                <span>{label}</span>
                <span>{format!("{pue:.2}")}</span>
            </figcaption>
        </figure>
    }
}

/// A small drawing of how the hall is cooled, one per design.
fn motif(kind: &'static str) -> impl IntoView {
    let class = format!("cm-motif cm-motif-{kind}");
    let body = match kind {
        "rdhx" => view! {
            <rect x="14" y="14" width="52" height="92"></rect>
            <rect x="66" y="14" width="14" height="92" class="cm-motif-fill"></rect>
            <path d="M16 30H60M16 46H60M16 62H60M16 78H60M16 94H60"></path>
            <path d="M84 30H112M104 24l8 6-8 6" class="cm-flow"></path>
            <path d="M84 90H112M92 84l-8 6 8 6" class="cm-flow"></path>
        }
        .into_any(),
        "free" => view! {
            <path d="M8 34C28 34 28 22 48 22M8 58C32 58 36 46 62 46M8 82C32 82 36 70 62 70" class="cm-flow"></path>
            <path d="M44 16l8 6-8 6M58 40l8 6-8 6M58 64l8 6-8 6"></path>
            <rect x="78" y="14" width="34" height="92"></rect>
            <path d="M78 36H112M78 58H112M78 80H112"></path>
        }
        .into_any(),
        "dlc" => view! {
            <rect x="34" y="34" width="52" height="52"></rect>
            <rect x="48" y="48" width="24" height="24" class="cm-motif-fill"></rect>
            <path d="M34 46H14V106H60M86 74H106V14H60" class="cm-flow"></path>
            <path d="M54 100l8 6-8 6M66 8l-8 6 8 6"></path>
        }
        .into_any(),
        "adiabatic" => view! {
            <path d="M14 82H106M24 82V44H96V82"></path>
            <path d="M34 82V44M46 82V44M58 82V44M70 82V44M82 82V44"></path>
            <path d="M42 16l-4 10 4 5 4-5ZM66 16l-4 10 4 5 4-5Z"></path>
            <path d="M106 66H116M116 66V104H80M88 98l-8 6 8 6" class="cm-flow"></path>
        }
        .into_any(),
        "evaporative" => view! {
            <path d="M22 26H98L86 96H34Z"></path>
            <path d="M32 46H88M36 62H84M40 78H80" class="cm-motif-fill-line"></path>
            <path d="M46 6v14M60 4v16M74 6v14" class="cm-flow"></path>
        }
        .into_any(),
        _ => view! {
            <circle cx="60" cy="60" r="34"></circle>
            <circle cx="60" cy="60" r="18" class="cm-motif-fill"></circle>
            <path d="M94 60H112V100H26V60" class="cm-flow"></path>
            <path d="M32 66l-6-8-6 8"></path>
        }
        .into_any(),
    };
    view! {
        <svg class=class viewBox="0 0 120 120" aria-hidden="true">
            {body}
        </svg>
    }
}

fn row(key: &'static str, value: impl IntoView + 'static, mono: bool) -> impl IntoView {
    view! {
        <div>
            <dt>{key}</dt>
            <dd class=mono.then_some("cm-mono")>{value.into_view()}</dd>
        </div>
    }
}

fn stat(key: &'static str, value: String) -> impl IntoView {
    view! {
        <div>
            <dt>{key}</dt>
            <dd>{value}</dd>
        </div>
    }
}

fn section(n: u32, title: &'static str, body: impl IntoView + 'static) -> impl IntoView {
    let (id, labelled) = (format!("cm-s{n}"), format!("cm-s{n}"));
    view! {
        <section class="cm-sec" aria-labelledby=labelled>
            <h2 id=id class="cm-h2">
                <span class="cm-n">{n}</span>
                " " {title}
            </h2>
            {body.into_view()}
        </section>
    }
}

fn pager(i: usize, label: &'static str, class: &'static str) -> impl IntoView {
    view! {
        <a href=campus_href(CAMPUSES[i].id) class=class>
            <span class="dc-label cm-kicker">{label}</span>
            <span class="cm-pager-name">{names()[i]}</span>
        </a>
    }
}

fn page(i: usize) -> AnyView {
    let t = use_t("c-rmh-datacenter");
    let c = &CAMPUSES[i];
    let names = names();
    let name = names[i];
    let count = CAMPUSES.len();
    let (prev, next) = ((i + count - 1) % count, (i + 1) % count);
    let layout = racks(c);
    let pct = percent(c.committed);
    let hall_label = t
        .with(
            "fac-hall-label",
            "{{code}}: a hall {{length}} m long, {{width}} m across and {{height}} m to the roof.",
            &[("code", &c.code), ("length", &c.hall.length), ("width", &c.hall.width), ("height", &c.hall.height)],
        )
        .into_owned();
    let stretch = code_stretch(&c.hall);
    let facilities = format!("{ROOT}/facilities");
    let on_facilities = current(&campus_href(c.id), &facilities);
    let mut latency: Vec<(usize, u32)> = (0..count).filter_map(|x| Some((x, rtt(i, x)?))).collect();
    latency.sort_by_key(|&(_, ms)| ms);
    let latency = latency
        .into_iter()
        .map(|(x, ms)| {
            let other = &CAMPUSES[x];
            let width = (f64::from(ms) / 330.0 * 100.0).min(100.0);
            view! {
                <li style=format!("--cm-c:{}", accent(other.id))>
                    <a href=campus_href(other.id) class="cm-lat-row">
                        <span class="cm-mono cm-lat-code">{other.code}</span>
                        <span class="cm-lat-name">{names[x]}</span>
                        <span class="cm-lat-bar" data-dc-light="" aria-hidden="true">
                            <span class="dc-fill" style=format!("inline-size:{width}%;--n:20")></span>
                        </span>
                        <span class="cm-mono cm-lat-ms">{t.with("campus-ms", "{{ms}} ms", &[("ms", &ms)])}</span>
                    </a>
                </li>
            }
        })
        .collect_view();
    let supply = supply_label(c.supply);
    let supply = if c.renewable == 0.0 {
        view! {
            <span class="cm-grid-badge">{supply} " · " {t.s("campus-grid-badge", "not renewable")}</span>
        }
        .into_any()
    } else {
        supply.into_any()
    };
    let heat = (c.heat_export_gwh > 0).then(|| {
        view! {
            <p class="cm-heat">
                <svg viewBox="0 0 48 24" aria-hidden="true">
                    <path d="M2 12H40M40 12l-9-8M40 12l-9 8"></path>
                </svg>
                {t.with("campus-heat-export", "{{gwh}} GWh of heat exported into the district loop last year", &[("gwh", &c.heat_export_gwh)])}
            </p>
        }
    });
    let floor = view! {
        <p class="cm-body">{floors()[i]}</p>
        <dl class="cm-spec">
            {row(t.s("campus-opened", "Opened"), c.opened, true)}
            {row(t.s("spec-tier", "Design standard"), c.tier, false)}
            {row(t.s("campus-landbank", "Land banked"), format!("{} MW", c.land_bank_mw), true)}
            {row(t.s("spec-certs", "Attestations"), c.certs, false)}
            {row(t.s("spec-access", "Access"), t.s("spec-access-value", "Five layers, mantrap, biometric at the cage, escorted remote hands 24/7"), false)}
        </dl>
        {rack_count(layout.lit, layout.total, t.with("campus-rc-label", "Cabinets committed, {{pct}}%", &[("pct", &pct)]).into_owned())}
    };
    let power = view! {
        <dl class="cm-spec">
            {row(t.s("campus-supply", "Power supply"), supply, false)}
            {row(t.s("campus-wue", "WUE (TTM)"), format!("{:.2} L/kWh", c.wue), true)}
        </dl>
        {renewable_scale(c.renewable, t.s("campus-renewable", "Renewable share"), t.s("campus-grid-word", "GRID"))}
        {pue_scale(c.pue, t.s("campus-efficiency", "Efficiency against a 1.40 floor"))}
        {heat}
    };
    let cooling = view! {
        <div class="cm-cool">
            {motif(c.cooling)}
            <div>
                <p class="cm-cool-name">{cooling_label(c.cooling)}</p>
                <p class="cm-body">{cooling_lines()[i]}</p>
            </div>
        </div>
    };
    let carriers = view! {
        <p class="cm-body">
            {t.with("campus-carriers-line", "{{n}} carriers bring fibre into the meet-me room. The model shows one line for each.", &[("n", &c.carriers)])}
        </p>
    };
    let lat = view! {
        <p class="cm-body">{t.s("campus-latency-lede", "Median round trip over the backbone, from the 90-day sample on the Network page.")}</p>
        <ol class="cm-latency">{latency}</ol>
    };
    let readout = t
        .with(
            "campus-readout",
            "{{lit}} of {{total}} cabinets lit, {{pct}}% committed · {{carriers}} fibre entries",
            &[("lit", &layout.lit), ("total", &layout.total), ("pct", &pct), ("carriers", &c.carriers)],
        )
        .into_owned();
    let target = if c.pue > PUE_TARGET {
        t.s("campus-pue-over", "Above the 1.20 target, and published anyway")
    } else {
        t.s("campus-pue-under", "Inside the 1.20 target")
    };
    view! {
        <div class="cm-page" style=format!("--dcp-accent:{}", accent(c.id))>
            <div class="cm-left">
                <div class="cm-left-in">
                    {hall_model(c, hall_label)}
                    <p class="cm-readout cm-mono">{readout}</p>
                    {dial(c.pue, t.s("spec-pue", "PUE (TTM)"), target)}
                </div>
            </div>
            <div class="cm-right">
                <header class="cm-head">
                    {panel_head("campus", Some(c.code))}
                    <p class="dc-label cm-kicker">
                        <a
                            href=facilities
                            class=if on_facilities { "cm-link active" } else { "cm-link" }
                            aria-current=on_facilities.then_some("page")
                            data-status=on_facilities.then_some("active")
                        >
                            {t.s("fac-title", "Facilities")}
                        </a>
                        " · " {c.region}
                    </p>
                    <h1 class="cm-code" style=format!("font-stretch:{stretch}%;--cm-s:{}", f64::from(stretch) / 100.0)>{c.code}</h1>
                    <p class="cm-name">{name}</p>
                    <p class="cm-lede">{descriptions()[i]}</p>
                    <dl class="cm-stats">
                        {stat(t.s("fac-stat-power", "Contracted"), format!("{} MW", c.megawatts))}
                        {stat(t.s("fac-stat-halls", "Halls"), c.halls.to_string())}
                        {stat(t.s("spec-pue", "PUE (TTM)"), format!("{:.2}", c.pue))}
                        {stat(t.s("campus-stat-carriers", "Carriers"), c.carriers.to_string())}
                    </dl>
                </header>
                {section(1, t.s("campus-d1", "Floor"), floor)}
                {section(2, t.s("campus-d2", "Power"), power)}
                {section(3, t.s("spec-cooling", "Cooling"), cooling)}
                {section(4, t.s("campus-d4", "Carriers"), carriers)}
                {section(5, t.s("net-s1-kicker", "Latency"), lat)}
                <nav class="cm-pager" aria-label=t.s("campus-pager-label", "Other campuses")>
                    {pager(prev, t.s("campus-prev", "Previous campus"), "cm-pager-link")}
                    {pager(next, t.s("campus-next", "Next campus"), "cm-pager-link is-next")}
                </nav>
                <section class="cm-cta" aria-labelledby="cm-cta-h">
                    <h2 id="cm-cta-h" class="cm-h2">
                        {t.with("campus-cta-heading", "Walk {{name}} before you sign for it", &[("name", &name)])}
                    </h2>
                    <p class="cm-body">
                        {t.s("fac-cta-body", "Tours run on weekday mornings at every campus, escorted by the engineer who runs that floor rather than by a salesperson.")}
                    </p>
                    <div class="cm-actions">
                        <a href=desk_href("Site tour") class="cm-btn-link is-solid">{t.s("book-a-tour", "Book a tour")}</a>
                        <a href=format!("{ROOT}/contact") class="cm-btn-link">{t.s("request-capacity", "Request capacity")}</a>
                    </div>
                </section>
            </div>
        </div>
    }
    .into_any()
}
