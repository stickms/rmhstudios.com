//! The chrome every page shares (`chrome.tsx`, `Layout.tsx`), and the campuses' words.

use leptos::prelude::*;

use crate::calc::brand_datacenter::{CAMPUSES, percent};
use crate::i18n::{Locale, use_t};

pub const ROOT: &str = "/rmh-datacenter";

/// The campuses' names, in the order of [`CAMPUSES`].
pub fn names() -> [&'static str; 6] {
    let t = use_t("c-rmh-datacenter");
    [
        t.s("fac-ash-name", "Ashburn, Virginia"),
        t.s("fac-dub-name", "Dublin, Ireland"),
        t.s("fac-sin-name", "Singapore"),
        t.s("fac-fra-name", "Frankfurt, Germany"),
        t.s("fac-pdx-name", "Hillsboro, Oregon"),
        t.s("fac-gru-name", "São Paulo, Brazil"),
    ]
}

/// The one-line cooling of each campus.
pub fn cooling_lines() -> [&'static str; 6] {
    let t = use_t("c-rmh-datacenter");
    [
        t.s("fac-ash-cooling", "Rear-door heat exchangers, N+2 chillers"),
        t.s("fac-dub-cooling", "Indirect free cooling, 8,400 h/year"),
        t.s("fac-sin-cooling", "Direct-to-chip liquid, 40 kW racks"),
        t.s("fac-fra-cooling", "Adiabatic, with district heat export"),
        t.s("fac-pdx-cooling", "Evaporative, WUE 0.21 L/kWh"),
        t.s("fac-gru-cooling", "Chilled water, N+1"),
    ]
}

pub fn descriptions() -> [&'static str; 6] {
    let t = use_t("c-rmh-datacenter");
    [
        t.s("fac-ash-desc", "The anchor campus, and the one the rest of the estate is measured against. Four halls on a 62 MW utility feed, two substations on separate transmission paths, and the densest peering fabric we touch anywhere — fourteen carriers enter the building through two diverse conduits."),
        t.s("fac-dub-desc", "The European landing point and the most efficient hall we run: Irish ambient means indirect free cooling for all but a few hundred hours a year, and the supply is 100% renewable on a fifteen-year wind PPA. Data stays in the EU by contract as well as by geography."),
        t.s("fac-sin-desc", "The APAC hall, liquid cooled end to end because at 30 °C ambient with 80% humidity air is the expensive coolant. It carries the worst PUE in the estate and the best watts-per-rack, which is the trade tropical density actually makes."),
        t.s("fac-fra-desc", "Continental Europe’s interconnection point, and the campus that exports its waste heat: recovered water leaves the building at 42 °C into a district heating loop that serves about 1,300 homes over a winter."),
        t.s("fac-pdx-desc", "The west-coast site, on hydro supply and the transpacific cable landings. Smaller than the others on purpose: it exists so a US customer can hold a second copy of their estate on a different grid interconnection without leaving the country."),
        t.s("fac-gru-desc", "The newest campus, opened to serve South American latency rather than to chase capacity. Two halls, room on the land for four more, and the only site in the estate where we still buy grid power on a spot contract."),
    ]
}

pub fn floors() -> [&'static str; 6] {
    let t = use_t("c-rmh-datacenter");
    [
        t.s("fac-ash-floor", "Hall 4 is the accelerator hall: twelve rows of liquid-ready cabinets on manifolds that were plumbed before the first customer signed. The meet-me room sits on the ground floor between the two conduit entries, so no cross-connect climbs a riser."),
        t.s("fac-dub-floor", "The air handlers are the size of the hall beside them, because moving a lot of mild air slowly costs less than chilling a little of it. The compressors that back them up ran for 312 hours in the last twelve months."),
        t.s("fac-sin-floor", "Eighteen metres to the roof, the tallest hall we own, so the coolant distribution units and the manifolds run overhead and the floor stays clear for cabinets. Every row has its own CDU and its own leak detection loop."),
        t.s("fac-fra-floor", "Eighteen carriers land here, more than at Ashburn, because Frankfurt is where Europe’s networks meet. The heat exchanger plant that feeds the district loop sits in the old loading bay and has its own meter the city reads."),
        t.s("fac-pdx-floor", "Two halls and land for six more. Most of the floor is the warm standby side of customers whose primary is in Ashburn, so its busiest days are the rehearsed failovers, twice a year per customer."),
        t.s("fac-gru-floor", "Opened in 2024 with chilled water because the local maintenance market knows it well; the second phase is designed for liquid. It is the campus with the most room, and it is priced to fill."),
    ]
}

pub fn supply_label(supply: &str) -> &'static str {
    let t = use_t("c-rmh-datacenter");
    match supply {
        "solar-wind-ppa" => t.s("supply-solar-wind", "Solar and wind PPAs"),
        "wind-ppa" => t.s("supply-wind", "Wind PPA"),
        "hydro" => t.s("supply-hydro", "Hydro, on a utility green tariff"),
        "solar-import" => t.s("supply-solar-import", "Regional solar PPA, grid for the rest"),
        _ => t.s("supply-spot", "Grid power on a spot contract"),
    }
}

pub fn cooling_label(cooling: &str) -> &'static str {
    let t = use_t("c-rmh-datacenter");
    match cooling {
        "rdhx" => t.s("cooling-rdhx", "Rear-door heat exchangers"),
        "free" => t.s("cooling-free", "Indirect free cooling"),
        "dlc" => t.s("cooling-dlc", "Direct-to-chip liquid"),
        "adiabatic" => t.s("cooling-adiabatic", "Adiabatic, with heat export"),
        "evaporative" => t.s("cooling-evaporative", "Evaporative"),
        _ => t.s("cooling-chilled", "Chilled water"),
    }
}

/// The campus's accent, as theme.css names it.
pub fn accent(id: &str) -> String {
    format!("var(--dcb-c-{})", id.get(..3).unwrap_or(id))
}

pub fn campus_href(id: &str) -> String {
    format!("{ROOT}/facilities/{id}")
}

/// The contact desk with one already chosen (`?intent=`).
pub fn desk_href(intent: &str) -> String {
    crate::address::href(&format!("{ROOT}/contact"), &[("intent", Some(intent))])
}

/// A whole number with the thousands marks of the page's language, as `Intl.NumberFormat` writes them.
pub fn grouped(n: u32) -> String {
    let mark = match Locale::current().code {
        "es" if n < 10_000 => "",
        "es" | "pt" => ".",
        "fr" => "\u{202f}",
        "ru" => "\u{a0}",
        _ => ",",
    };
    let digits = n.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push_str(mark);
        }
        out.push(digit);
    }
    out
}

/// Ten segments lit for a 0 to 1 ratio, printed as a number beside it.
pub fn led_bar(ratio: f64, class: &'static str) -> impl IntoView {
    let lit = (ratio.clamp(0.0, 1.0) * 10.0).round() as u32;
    let class = if class.is_empty() { "dc-led dcb-led".to_string() } else { format!("dc-led dcb-led {class}") };
    view! {
        <span class=class data-dc-light="" aria-hidden="true">
            {(0..10u32)
                .map(|i| view! { <i class="dc-seg" style=format!("--i:{i}") data-on=(i < lit).to_string()></i> })
                .collect_view()}
        </span>
    }
}

/// The head every page opens with: which page, and where its figures come from.
pub fn panel_head(id: &str, suffix: Option<&str>) -> impl IntoView + use<> {
    let t = use_t("c-rmh-datacenter");
    let (page, source) = match id {
        "home" => (t.s("head-page-home", "Overview"), t.s("head-src-home", "Source: campus metering · TTM to 2026-11")),
        "facilities" => (
            t.s("head-page-facilities", "Facilities"),
            t.s("head-src-facilities", "Source: campus metering · TTM to 2026-11"),
        ),
        "campus" => {
            (t.s("head-page-campus", "Facilities"), t.s("head-src-campus", "Source: campus metering · TTM to 2026-11"))
        }
        "power" => {
            (t.s("head-page-power", "Power"), t.s("head-src-power", "Source: utility intake meters · TTM to 2026-11"))
        }
        "cooling" => {
            (t.s("head-page-cooling", "Cooling"), t.s("head-src-cooling", "Source: hall loop sensors · TTM to 2026-11"))
        }
        "network" => (
            t.s("head-page-network", "Network"),
            t.s("head-src-network", "Source: round-trip probes · median, 2026-11"),
        ),
        "platform" => (
            t.s("head-page-platform", "Platform"),
            t.s("head-src-platform", "Source: product specifications · rev. 2026-12"),
        ),
        "sla" => (t.s("head-page-sla", "Service levels"), t.s("head-src-sla", "Source: facility metering · monthly")),
        "sustainability" => (
            t.s("head-page-sustainability", "Sustainability"),
            t.s("head-src-sustainability", "Source: supply contracts and meters · TTM to 2026-11"),
        ),
        "tour" => {
            (t.s("head-page-tour", "Hall tour"), t.s("head-src-tour", "Source: site survey · eight doors, 2026-11"))
        }
        _ => (t.s("head-page-contact", "Contact"), t.s("head-src-contact", "Source: desk response times · schedule 1")),
    };
    let name = match suffix {
        Some(suffix) => format!("{page} / {suffix}"),
        None => page.to_string(),
    };
    view! {
        <p class="dc-head dc-label">
            <span>{t.s("head-root", "RMH Datacenter")} " / " <b>{name}</b></span>
            <span>{source}</span>
        </p>
    }
}

/// Whether the router would call a link to `to` current on `path`: itself, or anything under it.
pub fn current(path: &str, to: &str) -> bool {
    path.strip_prefix(to).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// A link as the React router writes it, marked when it leads to where the reader is.
pub fn link<C: IntoView + 'static>(path: &str, to: String, class: &'static str, children: C) -> impl IntoView + use<C> {
    let on = current(path, to.split(['?', '#']).next().unwrap_or_default());
    let class = match (on, class.is_empty()) {
        (false, true) => None,
        (false, false) => Some(class.to_string()),
        (true, true) => Some("active".to_string()),
        (true, false) => Some(format!("{class} active")),
    };
    view! {
        <a href=to class=class aria-current=on.then_some("page") data-status=on.then_some("active")>
            {children}
        </a>
    }
}

fn bar_nav() -> [(&'static str, &'static str); 8] {
    let t = use_t("c-rmh-datacenter");
    [
        ("facilities", t.s("fac-title", "Facilities")),
        ("power", t.s("tab-power", "Power")),
        ("cooling", t.s("nav-cooling", "Cooling")),
        ("network", t.s("tab-network", "Network")),
        ("platform", t.s("tab-platform", "Platform")),
        ("sla", t.s("nav-sla", "Service levels")),
        ("sustainability", t.s("nav-sustainability", "Sustainability")),
        ("tour", t.s("nav-tour", "Hall tour")),
    ]
}

fn menu(path: &str) -> impl IntoView + use<> {
    let t = use_t("c-rmh-datacenter");
    let names = names();
    let mut pages = vec![(ROOT.to_string(), t.s("tab-overview", "Overview"))];
    pages.extend(bar_nav().map(|(slug, label)| (format!("{ROOT}/{slug}"), label)));
    pages.push((format!("{ROOT}/contact"), t.s("tab-contact", "Contact")));
    let ports = CAMPUSES
        .iter()
        .zip(names)
        .map(|(c, name)| {
            let href = campus_href(c.id);
            let on = current(path, &href);
            view! {
                <a
                    href=href
                    class=if on { "dcb-port active" } else { "dcb-port" }
                    aria-current=on.then_some("page")
                    data-status=on.then_some("active")
                    style=format!("--dcb-campus:{}", accent(c.id))
                >
                    <span class="dcb-port-code">{c.code}</span>
                    <span class="dcb-port-name">{name}</span>
                    {led_bar(c.committed, "")}
                    <span class="dcb-port-num">{format!("{}%", percent(c.committed))}</span>
                </a>
            }
        })
        .collect_view();
    let items = pages
        .into_iter()
        .enumerate()
        .map(|(i, (to, label))| {
            link(
                path,
                to,
                "dcb-port dcb-port-page",
                view! {
                    <span class="dcb-port-code">{format!("{:02}", i + 1)}</span>
                    <span class="dcb-port-name">{label}</span>
                },
            )
        })
        .collect_view();
    view! {
        <div id="dcb-menu" class="dcb-menu" data-open="false" hidden>
            <div class="dcb-panel">
                <p class="dcb-label">{t.s("menu-campus-ports", "Campus ports: committed capacity")}</p>
                <nav class="dcb-ports dcb-ports-campus" aria-label=t.s("nav-campuses", "Campuses")>
                    {ports}
                </nav>
                <p class="dcb-label">{t.s("menu-page-ports", "Page ports")}</p>
                <nav class="dcb-ports dcb-ports-page" aria-label=t.s("nav-menu-label", "Menu")>
                    {items}
                    <span class="dcb-port dcb-port-blank" aria-hidden="true"></span>
                    <span class="dcb-port dcb-port-blank" aria-hidden="true"></span>
                </nav>
                <div class="dcb-run" aria-hidden="true"></div>
                {link(path, format!("{ROOT}/contact"), "dcb-request dcb-request-menu", t.s("request-capacity", "Request capacity"))}
            </div>
        </div>
    }
}

fn nav(path: &str) -> impl IntoView + use<> {
    let t = use_t("c-rmh-datacenter");
    let links = bar_nav()
        .map(|(slug, label)| link(path, format!("{ROOT}/{slug}"), "dcb-link", label))
        .into_iter()
        .collect_view();
    let home_on = current(path, ROOT);
    view! {
        <header class="dcb-bar">
            <a
                class=if home_on { "dcb-brand active" } else { "dcb-brand" }
                href=ROOT
                aria-current=home_on.then_some("page")
                data-status=home_on.then_some("active")
                aria-label=t.s("home-label", "RMH Datacenter home")
            >
                <svg class="dcb-mark" viewBox="0 0 28 20" aria-hidden="true" focusable="false">
                    <rect x="1" y="1" width="26" height="18" rx="1"></rect>
                    <circle cx="5" cy="5" r="1.4"></circle>
                    <circle cx="5" cy="15" r="1.4"></circle>
                    <circle cx="23" cy="5" r="1.4"></circle>
                    <circle cx="23" cy="15" r="1.4"></circle>
                    <path d="M9 6h10M9 10h10M9 14h10"></path>
                </svg>
                <span class="dcb-word">
                    <b>"RMH"</b>
                    <span>"DATACENTER"</span>
                </span>
            </a>
            <nav class="dcb-links" aria-label=t.s("nav-primary-label", "Primary")>
                {links}
            </nav>
            <div class="dcb-end">
                {link(path, format!("{ROOT}/contact"), "dcb-request", t.s("request-capacity", "Request capacity"))}
                <button
                    type="button"
                    class="dcb-toggle"
                    aria-expanded="false"
                    aria-controls="dcb-menu"
                    data-close=t.s("close-menu", "Close")
                    data-menu=t.s("open-menu", "Menu")
                >
                    {t.s("open-menu", "Menu")}
                </button>
            </div>
        </header>
        {menu(path)}
    }
}

fn footer(path: &str) -> impl IntoView + use<> {
    let t = use_t("c-rmh-datacenter");
    let ports = CAMPUSES
        .iter()
        .zip(names())
        .map(|(c, name)| {
            let href = campus_href(c.id);
            let on = current(path, &href);
            view! {
                <a
                    href=href
                    class=if on { "dcb-port dcb-port-foot active" } else { "dcb-port dcb-port-foot" }
                    aria-current=on.then_some("page")
                    data-status=on.then_some("active")
                    style=format!("--dcb-campus:{}", accent(c.id))
                >
                    <span class="dcb-port-code">{c.code}</span>
                    <span class="dcb-port-name">{name}</span>
                </a>
            }
        })
        .collect_view();
    let desk = |label: &'static str, mail: &'static str| {
        view! {
            <li>
                <span>{label}</span>
                <a href=format!("mailto:{mail}")>{mail}</a>
            </li>
        }
    };
    view! {
        <footer class="dcb-foot">
            <div class="dcb-foot-in">
                <nav class="dcb-foot-ports" aria-label=t.s("footer-estate", "The estate")>
                    {ports}
                </nav>
                <div class="dcb-desks">
                    <h2 class="dcb-label">{t.s("con-desks", "Desks")}</h2>
                    <ul>
                        {desk(t.s("con-desk-capacity", "Capacity"), "capacity@rmhdatacenter.com")}
                        {desk(t.s("con-desk-noc", "NOC (24/7)"), "noc@rmhdatacenter.com")}
                        {desk(t.s("con-desk-peering", "Peering"), "peering@rmhdatacenter.com")}
                        {desk(t.s("con-desk-abuse", "Abuse"), "abuse@rmhdatacenter.com")}
                    </ul>
                </div>
                <div class="dcb-foot-base">
                    <span>{t.s("copyright", "© 2026 RMH Datacenter · An RMH Studios company")}</span>
                    <a href="/privacy">{t.s("footer-privacy", "Privacy")}</a>
                    <a href="/terms">{t.s("footer-terms", "Terms")}</a>
                    <a href="/">{t.s("back-to-studios", "← RMH Studios")}</a>
                </div>
            </div>
        </footer>
    }
}

/// The site's frame around one page: `dcp` is whose palette is in force, `path` where the reader is.
pub fn frame(dcp: &'static str, path: &str, main: impl IntoView + 'static) -> AnyView {
    let t = use_t("c-rmh-datacenter");
    view! {
        <div class="rmhdc-root" data-dcp=dcp>
            <a class="dcb-skip" href="#main">
                {t.s("skip-to-content", "Skip to content")}
            </a>
            {nav(path)}
            <main id="main">{main.into_any()}</main>
            {footer(path)}
        </div>
    }
    .into_any()
}
