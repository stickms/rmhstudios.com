//! The speed tab of /admin/insights (`components/admin/insights/SpeedTab.tsx`): how fast each page was for the people
//! who opened it, over `?days=` and on one `?device=`.

use leptos::prelude::*;
use serde::Deserialize;

use super::super::Answers;
use super::desk::{self, Tone};
use crate::address::{Address, href};
use crate::i18n::use_t;

const DAYS: [&str; 4] = ["1", "7", "28", "90"];
const DEVICES: [&str; 4] = ["all", "mobile", "tablet", "desktop"];

#[derive(Deserialize)]
struct Speeds {
    since: Option<String>,
    pages: Vec<Page>,
}

#[derive(Deserialize)]
struct Page {
    route: String,
    loads: u64,
    lcp: Option<Vital>,
    inp: Option<Vital>,
    cls: Option<Vital>,
    ttfb: Option<Vital>,
}

#[derive(Deserialize)]
struct Vital {
    p75: f64,
    budget: f64,
    slow: bool,
}

fn days_of(address: &Address) -> &'static str {
    DAYS.into_iter().find(|days| address.query("days") == Some(days)).unwrap_or("7")
}

fn device_of(address: &Address) -> &'static str {
    DEVICES.into_iter().find(|device| address.query("device") == Some(device)).unwrap_or("all")
}

pub fn asks(address: &Address) -> String {
    href("/api/admin/insights/speed", &[("days", Some(days_of(address))), ("device", Some(device_of(address)))])
}

/// Set left to right by itself: in Arabic the unit would go before the figure.
fn time(ms: f64) -> String {
    let said = if ms < 1000.0 { format!("{ms:.0} ms") } else { format!("{:.1} s", ms / 1000.0) };
    ["\u{2066}", &said, "\u{2069}"].concat()
}

fn figure(vital: Option<&Vital>, said: fn(f64) -> String) -> AnyView {
    let t = use_t("f-ops");
    let Some(vital) = vital else {
        // Sorts below every figure.
        return view! { <td data-num="" data-v="-1"><span class="dk-note">{t.s("speed-none", "No data")}</span></td> }
            .into_any();
    };
    let value = said(vital.p75);
    let shown = if vital.slow {
        let over = t.with("speed-over", "over {{budget}}", &[("budget", &said(vital.budget))]).into_owned();
        view! { {desk::badge(value, Tone::Bad)} " " <span class="dk-note">{over}</span> }.into_any()
    } else {
        value.into_any()
    };
    view! { <td data-num="" data-v=vital.p75.to_string()>{shown}</td> }.into_any()
}

pub fn draw(here: &'static str, address: &Address, answers: &Answers) -> AnyView {
    let t = use_t("f-ops");
    let (days, device) = (days_of(address), device_of(address));
    let periods = DAYS
        .map(|d| {
            let said = match d {
                "1" => t.s("speed-today", "Today").to_owned(),
                d => {
                    let days = d.parse().unwrap_or_default();
                    t.count("speed-last-days", "Last {{count}} day", "Last {{count}} days", days).into_owned()
                }
            };
            (d.to_owned(), said)
        })
        .into();
    let devices = [
        ("all", t.s("speed-device-all", "All devices")),
        ("mobile", t.s("speed-device-mobile", "Phones")),
        ("tablet", t.s("speed-device-tablet", "Tablets")),
        ("desktop", t.s("speed-device-desktop", "Desktops")),
    ]
    .map(|(value, said)| (value.to_owned(), said.to_owned()))
    .into();
    let found = answers.found::<Speeds>(1);
    let since = found.as_ref().and_then(|of| of.since.as_ref());
    let since = since.map(|date| t.with("dead-since", "Counting since {{date}}.", &[("date", date)]).into_owned());
    let filters = view! {
        {desk::field(t.s("speed-days", "Period"), desk::select("days", days, periods))}
        {desk::field(t.s("speed-device", "Device"), desk::select("device", device, devices))}
    };
    let head = view! {
        <p class="dk-note">
            {t.s("speed-intro", "Measured in visitors’ browsers. Three visits in four were this fast or faster. A figure over the page’s budget says so.")}
            " " {since}
        </p>
        {desk::filters(here, vec![("tab", "speed".to_owned())], filters)}
    };
    let body = match found {
        None => desk::empty(t.s("speed-failed", "Could not load page speed.")),
        Some(of) if of.pages.is_empty() => desk::empty(t.s("speed-empty", "No visits measured in this period.")),
        Some(of) => {
            let columns = vec![
                desk::col(t.s("speed-col-page", "Page")),
                desk::num_col(t.s("speed-col-loads", "Loads")),
                desk::num_col(t.s("speed-col-lcp", "Main content shown")),
                desk::num_col(t.s("speed-col-inp", "Answer to a tap")),
                desk::num_col(t.s("speed-col-cls", "Layout shift")),
                desk::num_col(t.s("speed-col-ttfb", "Server answer")),
            ];
            let rows = of
                .pages
                .iter()
                .map(|page| {
                    view! {
                        <tr>
                            {desk::cell(view! { <code dir="ltr">{page.route.clone()}</code> })}
                            {desk::num_cell(page.loads as f64)}
                            {figure(page.lcp.as_ref(), time)}
                            {figure(page.inp.as_ref(), time)}
                            {figure(page.cls.as_ref(), desk::decimal)}
                            {figure(page.ttfb.as_ref(), time)}
                        </tr>
                    }
                    .into_any()
                })
                .collect();
            desk::table(t.s("speed-table-label", "Speed by page"), columns, rows)
        }
    };
    view! { {head} {body} }.into_any()
}
