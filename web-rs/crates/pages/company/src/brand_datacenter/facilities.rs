//! The estate as six plan sheets drawn at one scale (`FacilitiesPage.tsx`). Ordering them and drawing them in is
//! `browser/brand_datacenter/`.

use leptos::prelude::*;

use super::shared::{
    ROOT, accent, campus_href, cooling_label, descriptions, desk_href, frame, names, panel_head, supply_label,
};
use crate::calc::brand_datacenter::{
    CAMPUSES, Campus, HOME_PITCH, HOME_YAW, ROW_FILL, ROW_PITCH_M, WireKind, percent, racks, total_mw, wireframe,
};
use crate::i18n::use_t;

const SHEET_W: f64 = 130.0;
const PLAN_TOP: f64 = 9.0;
const ISO_BOTTOM: f64 = 100.0;

fn drawing(c: &'static Campus, label: String) -> impl IntoView {
    let wf = wireframe(&c.hall, HOME_YAW, HOME_PITCH, 4, 4);
    let height: f64 = (wf.height * 10.0).round() / 10.0;
    let (iso_w, iso_h) = (wf.width * wf.scale, height * wf.scale);
    let hatch = format!("h{}", c.id);
    let fill = format!("url(#{hatch})");
    let rows = racks(c).rows;
    let run = c.hall.length * ROW_FILL;
    let x = (c.hall.length - run) / 2.0;
    let y0 = (c.hall.width - f64::from(rows - 1) * ROW_PITCH_M) / 2.0;
    let plan = (0..rows)
        .map(|i| {
            let y = y0 + f64::from(i) * ROW_PITCH_M - 0.7;
            view! {
                <g>
                    <rect class="fs-row fs-line" x=x y=y width=run height="1.4" pathLength="1"></rect>
                    <rect class="fs-fill" x=x y=y width=run * c.committed height="1.4" fill=fill.clone()></rect>
                </g>
            }
        })
        .collect_view();
    let stroke = format!("{:.2}", 0.75 / wf.scale);
    let wires = wf
        .wires
        .iter()
        .map(|wire| {
            let points = wire.points.iter().map(|(x, y)| format!("{x:.1},{y:.1}")).collect::<Vec<_>>().join(" ");
            let opacity = if wire.kind == WireKind::Major { 1.0 } else { 0.7 + 0.3 * wire.depth };
            view! {
                <polyline
                    class="fs-line fs-iso"
                    pathLength="1"
                    points=points
                    fill="none"
                    stroke-width=stroke.clone()
                    stroke-opacity=format!("{opacity:.2}")
                ></polyline>
            }
        })
        .collect_view();
    let (length, width) = (c.hall.length, c.hall.width);
    view! {
        <svg class="fs-draw" viewBox="0 0 130 104" role="img" aria-label=label>
            <defs>
                <pattern id=hatch width="1.6" height="1.6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
                    <line x1="0" y1="0" x2="0" y2="1.6" class="fs-hatch"></line>
                </pattern>
            </defs>
            <g transform=format!("translate({} {PLAN_TOP})", (SHEET_W - length) / 2.0)>
                <rect class="fs-wall fs-line" x="0" y="0" width=length height=width pathLength="1"></rect>
                {plan}
                <text class="fs-dim" x=length / 2.0 y=width + 5.0 text-anchor="middle">
                    {format!("{length} m")}
                </text>
                <text
                    class="fs-dim"
                    x="-2.4"
                    y=width / 2.0
                    text-anchor="middle"
                    transform=format!("rotate(-90 -2.4 {})", width / 2.0)
                >
                    {format!("{width} m")}
                </text>
            </g>
            <svg
                x=(SHEET_W - iso_w) / 2.0
                y=ISO_BOTTOM - iso_h
                width=iso_w
                height=iso_h
                viewBox=format!("0 0 {} {height}", wf.width)
                overflow="visible"
            >
                {wires}
            </svg>
        </svg>
    }
}

fn sheet(i: usize) -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let c = &CAMPUSES[i];
    let name = names()[i];
    let n = format!("{:02}", i + 1);
    let of = format!("{:02}", CAMPUSES.len());
    let pct = percent(c.committed);
    let label = t
        .with(
            "fac-hall-label",
            "{{code}}: a hall {{length}} m long, {{width}} m across and {{height}} m to the roof.",
            &[("code", &c.code), ("length", &c.hall.length), ("width", &c.hall.width), ("height", &c.hall.height)],
        )
        .into_owned();
    let cell = |key: &'static str, value: String| {
        view! {
            <span class="fs-cell">
                <span class="fs-k">{key}</span>
                <span class="fs-v">{value}</span>
            </span>
        }
    };
    let spec = |key: &'static str, value: String| {
        view! {
            <span class="fs-row-spec">
                <span class="fs-k">{key}</span>
                <span>{value}</span>
            </span>
        }
    };
    view! {
        <li
            id=c.id
            class="fs-sheet"
            data-campus=c.id
            data-draw="drawn"
            data-size=c.megawatts
            data-pue=c.pue
            data-opened=c.opened
            data-committed=pct
            style=format!("--fs-accent:{}", accent(c.id))
        >
            <a
                href=campus_href(c.id)
                class="fs-link"
                aria-label=t.with("fac-open-campus", "Open the {{name}} campus", &[("name", &name)])
            >
                <span class="fs-head">
                    <span class="fs-sheetno">{t.with("fac-sheet-n", "Sheet {{n}} / {{of}}", &[("n", &n), ("of", &of)])}</span>
                    <span class="fs-region">{c.region}</span>
                </span>
                <span class="fs-title">{c.code}</span>
                <span class="fs-city">{name}</span>
                <span class="fs-art">
                    {drawing(c, label)}
                    <span class="fs-stamp" aria-hidden="true">
                        {t.with("fac-stamp", "Committed {{pct}}%", &[("pct", &pct)])}
                    </span>
                </span>
                <span class="fs-block">
                    {cell(t.s("spec-power", "Contracted power"), format!("{} MW", c.megawatts))}
                    {cell(t.s("spec-pue", "PUE (TTM)"), format!("{:.2}", c.pue))}
                    {cell(t.s("campus-opened", "Opened"), c.opened.to_string())}
                    {cell(t.s("spec-halls", "Halls"), c.halls.to_string())}
                </span>
                <span class="fs-more">
                    <span class="fs-more-in">
                        {spec(t.s("spec-tier", "Design standard"), c.tier.into())}
                        {spec(t.s("spec-cooling", "Cooling"), cooling_label(c.cooling).into())}
                        {spec(t.s("campus-supply", "Power supply"), supply_label(c.supply).into())}
                        {spec(t.s("campus-stat-carriers", "Carriers"), c.carriers.to_string())}
                        {spec(t.s("spec-certs", "Attestations"), c.certs.into())}
                        <span class="fs-desc">{descriptions()[i]}</span>
                    </span>
                </span>
            </a>
        </li>
    }
}

fn section_view(labels: [&'static str; 5]) -> impl IntoView {
    let bands = labels
        .into_iter()
        .enumerate()
        .map(|(i, label)| {
            let inset = i * 52;
            view! {
                <g transform=format!("translate(0 {})", 8 + i * 44)>
                    <rect class="fs-band fs-line" x=inset y="0" width=600 - inset * 2 height="40" pathLength="1"></rect>
                    <line class="fs-door" x1="300" y1="-4" x2="300" y2="40"></line>
                    <text class="fs-band-n" x=inset + 14 y="25">{format!("0{}", i + 1)}</text>
                    <text class="fs-band-t" x="300" y="25" text-anchor="middle">{label}</text>
                </g>
            }
        })
        .collect_view();
    view! {
        <svg class="fs-section" viewBox="0 0 600 236" aria-hidden="true">
            {bands}
        </svg>
    }
}

fn security() -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let layer = |code: &'static str, name: &'static str, desc: &'static str| {
        view! {
            <li>
                <span class="fs-layer-code">{code}</span>
                <h3>{name}</h3>
                <p>{desc}</p>
            </li>
        }
    };
    let bands = [
        t.s("fac-band-perimeter", "Perimeter"),
        t.s("fac-band-building", "Building"),
        t.s("fac-band-hall", "Hall"),
        t.s("fac-band-cage", "Cage"),
        t.s("fac-band-cabinet", "Cabinet"),
    ];
    view! {
        <section class="fs-security" aria-labelledby="fs-sec-h">
            <div class="fs-sec-copy">
                <h2 id="fs-sec-h" class="fs-h2">{t.s("fac-sec-heading", "Five layers between the road and your cage")}</h2>
                <ol class="fs-layers">
                    {layer("L1 · L2", t.s("sec-perimeter-name", "Perimeter and lobby"), t.s("sec-perimeter-desc", "Anti-ram fencing, vehicle traps and a staffed lobby where every visit is against a named ticket raised at least 24 hours ahead."))}
                    {layer("L3", t.s("sec-mantrap-name", "Mantrap"), t.s("sec-mantrap-desc", "A single-occupancy interlock with weight and badge agreement — the door behind you closes before the one in front opens, and tailgating is a physical impossibility rather than a policy."))}
                    {layer("L4 · L5", t.s("sec-cage-name", "Hall and cage"), t.s("sec-cage-desc", "Biometric at the hall door and again at your cage, with a 90-day retained camera record covering every aisle and a per-cabinet electronic lock log you can export."))}
                </ol>
                <p class="fs-note">{t.s("spec-access-value", "Five layers, mantrap, biometric at the cage, escorted remote hands 24/7")}</p>
            </div>
            <figure class="fs-fig">
                {section_view(bands)}
                <figcaption>{t.s("fac-section-caption", "Section through the site, road at the top, your cabinet at the bottom.")}</figcaption>
            </figure>
        </section>
    }
}

pub fn page() -> AnyView {
    let t = use_t("c-rmh-datacenter");
    let halls: u32 = CAMPUSES.iter().map(|c| c.halls).sum();
    let land: u32 = CAMPUSES.iter().map(|c| c.land_bank_mw).sum();
    let stat = |key: &'static str, value: String| {
        view! {
            <div>
                <dt>{key}</dt>
                <dd>{value}</dd>
            </div>
        }
    };
    let sorts = [
        ("size", t.s("fac-sort-size", "Size")),
        ("pue", t.s("fac-sort-pue", "PUE")),
        ("opened", t.s("fac-sort-opened", "Opened")),
        ("committed", t.s("fac-sort-committed", "Committed")),
    ];
    let rail = sorts
        .map(|(key, label)| {
            view! {
                <button type="button" class="fs-sort" data-sort=key aria-pressed=(key == "size").to_string()>
                    {label}
                </button>
            }
        })
        .into_iter()
        .collect_view();
    // By size, the order they arrive in.
    let mut order: Vec<usize> = (0..CAMPUSES.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(CAMPUSES[i].megawatts));
    let sheets = order.into_iter().map(sheet).collect_view();
    let main = view! {
        <div class="fs-page">
            <header class="fs-drawer">
                {panel_head("facilities", None)}
                <h1 class="fs-h1">{t.s("fac-title", "Facilities")}</h1>
                <p class="fs-lede">{t.s("fac-description", "Six campuses we own — halls, power, cooling and committed capacity.")}</p>
                <dl class="fs-label-line">
                    {stat(t.s("fac-stat-sites", "Campuses"), CAMPUSES.len().to_string())}
                    {stat(t.s("fac-stat-halls", "Halls"), halls.to_string())}
                    {stat(t.s("fac-stat-power", "Contracted"), format!("{} MW", total_mw()))}
                    {stat(t.s("fac-stat-expansion", "Land banked"), format!("{land} MW"))}
                </dl>
            </header>
            <div class="fs-body">
                <div class="fs-rail" role="group" aria-label=t.s("fac-sort-label", "Order the sheets by")>
                    <span class="fs-rail-k" aria-hidden="true">{t.s("fac-sort-label", "Order the sheets by")}</span>
                    {rail}
                    <p class="fs-scale">{t.s("fac-scale", "Every sheet is drawn at the same scale, 1:1000.")}</p>
                </div>
                <ol class="fs-grid">{sheets}</ol>
            </div>
            {security()}
            <section class="fs-cta" aria-labelledby="fs-cta-h">
                <h2 id="fs-cta-h" class="fs-h2">{t.s("fac-cta-heading", "Walk the hall before you sign for it")}</h2>
                <p class="fs-cta-body">
                    {t.s("fac-cta-body", "Tours run on weekday mornings at every campus, escorted by the engineer who runs that floor rather than by a salesperson.")}
                </p>
                <div class="fs-actions">
                    <a href=desk_href("Site tour") class="fs-btn is-solid">{t.s("book-a-tour", "Book a tour")}</a>
                    <a href=format!("{ROOT}/tour") class="fs-btn">{t.s("fac-tour-online", "Take the tour from here first")}</a>
                </div>
            </section>
        </div>
    };
    frame("facilities", &format!("{ROOT}/facilities"), main)
}
