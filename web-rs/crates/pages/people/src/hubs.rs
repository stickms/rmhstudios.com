//! /services and /ventures (`components/hubs/`). Each drawing and wordmark is the React component's own markup, taken
//! by the build (`scripts/web-rs/data.ts`); the words and the frame are drawn here.

use leptos::prelude::*;
use leptos::tachys::html::InertElement;
use serde::Deserialize;

use super::{Answers, Drawn, drawn};
use crate::address::Address;
use crate::i18n::{T, use_t};
use crate::layout::PageLayout;
use crate::link::Link;

#[derive(Deserialize)]
struct Hub {
    sprite: String,
    entries: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    id: String,
    chip: String,
    href: String,
    name: String,
    /// `<Wordmark>`, one element.
    wordmark: String,
    /// The thing on the table, or the print in the folder.
    art: String,
}

/// A service's verb and its line. Spelled out per id, so that each key is a literal.
fn service(t: T, feed: T, id: &str) -> Option<(&'static str, &'static str)> {
    Some(match id {
        "homes" => (
            t.s("services-verb-homes", "Find a home"),
            t.s("services-homes-desc-v2", "A housing marketplace of member-posted rentals and houses, with real listings gathered from across the web, all on one map."),
        ),
        "rmhladder" => (
            // A non-breaking hyphen (U+2011): the line never breaks inside "early-career".
            t.s("services-verb-ladder-v2", "Find an early‑career job"),
            t.s("services-ladder-desc", "Discover verified internships, new-grad programs, and early-career roles pulled straight from official company job boards."),
        ),
        "rideshare" => (
            t.s("services-verb-rideshare", "Get a ride, or drive one"),
            t.s("services-rideshare-desc-v2", "Request a ride or sign up to drive with RMH Rideshare. Map your trip and choose the ride class that fits."),
        ),
        "restaurant" => (
            t.s("services-verb-restaurant", "Book a table"),
            t.s("services-restaurant-desc-v2", "A molecular-gastronomy restaurant in a decommissioned Göteborg rebar foundry. Nine spherified courses, read off a glass globe you turn with a finger."),
        ),
        "medschools" => (
            t.s("services-verb-medschools", "Check a med school"),
            feed.s("services-medschools-desc", "Med school application cycles by school: reported interview invites and decisions, past cycles and interview questions."),
        ),
        "cars" => (
            t.s("services-verb-cars", "Look at a car"),
            t.s("services-cars-desc-v2", "The fleet behind RMH Rideshare. Every model in 3D, to turn and look over."),
        ),
        "fashion" => (
            t.s("services-verb-fashion", "Dress a figure"),
            t.s("services-fashion-desc", "A 3D wardrobe built around a figure you design."),
        ),
        "rmexchange" => (
            t.s("services-verb-rmexchange", "Trade with play money"),
            t.s("services-rmexchange-desc", "A simulated stock and crypto exchange. Twenty parody stocks and three RMH coins trade on a live order book, from the screen or from code."),
        ),
        _ => return None,
    })
}

/// A venture's line and the two pages its sheets lead to.
fn venture(t: T, id: &str) -> Option<(&'static str, [(&'static str, &'static str); 2])> {
    Some(match id {
        "rmh-capital" => (
            t.s("ventures-capital-desc-v2", "The investment arm of RMH Studios. Long-horizon capital placed behind the operators, technology and infrastructure the group builds around."),
            [
                ("/rmh-capital/deals", t.s("ventures-sheet-deals", "Deals")),
                ("/rmh-capital/insights", t.s("ventures-sheet-insights", "Insights")),
            ],
        ),
        "rmh-datacenter" => (
            t.s("ventures-datacenter-desc-v2", "The infrastructure arm. Six owned campuses, 148 MW of contracted power and a private backbone between them, sold as colocation, bare metal and liquid-cooled accelerated compute."),
            [
                ("/rmh-datacenter/facilities", t.s("ventures-sheet-campuses", "Campuses")),
                ("/rmh-datacenter/tour", t.s("ventures-sheet-tour", "Tour")),
            ],
        ),
        "rmh-pmc" => (
            t.s("ventures-pmc-desc-v2", "The private security arm. Operators, an intelligence cell and a logistics tail, held under a single chain of command."),
            [
                ("/rmh-pmc/operations", t.s("ventures-sheet-operations", "Operations")),
                ("/rmh-pmc/careers", t.s("ventures-sheet-careers", "Careers")),
            ],
        ),
        "rmh-research" => (
            // Non-breaking hyphens (U+2011): "r-index" never breaks across a line.
            t.s("ventures-research-desc-v3", "A research co-scientist for any field. Look up any paper or researcher, read and cite it, and measure how far a result travelled with the r‑index."),
            [
                ("/rmh-research/search", t.s("ventures-sheet-papers", "Search papers")),
                ("/rmh-research/r-index", t.s("ventures-sheet-rindex", "The r‑index")),
            ],
        ),
        "adaptive-intelligence" => (
            t.s("ventures-ai-desc-v2", "The applied AI arm. Its work shows up across the platform, from the feed to the tools that build pages and games."),
            [
                ("/adaptive-intelligence/simulations", t.s("ventures-sheet-simulations", "Simulations")),
                ("/adaptive-intelligence/lab", t.s("ventures-sheet-lab", "Lab")),
            ],
        ),
        "deeplink" => (
            t.s("ventures-deeplink-desc-v2", "The neurotechnology arm of RMH Studios. It builds the interface between people and the systems the group makes."),
            [
                ("/deeplink/atlas", t.s("ventures-sheet-atlas", "Atlas")),
                ("/deeplink/glossary", t.s("ventures-sheet-glossary", "Glossary")),
            ],
        ),
        "elections" => (
            t.s("ventures-elections-desc-v2", "The election desk. Live results and a map for each race, forecasts you can make yourself, and leagues to compare them with friends."),
            [
                ("/elections/map", t.s("ventures-sheet-map", "Map")),
                ("/elections/forecast", t.s("ventures-sheet-forecast", "Forecast")),
            ],
        ),
        _ => return None,
    })
}

fn arrow(class: &'static str) -> impl IntoView {
    view! {
        <span class=class aria-hidden="true">
            "→"
        </span>
    }
}

pub fn services(_: &Address, answers: &Answers) -> Option<Drawn> {
    let Hub { sprite, entries } = answers.found(0)?;
    let (t, feed) = (use_t("site"), use_t("feed"));
    let entries = entries
        .into_iter()
        .filter_map(|entry| {
            let (verb, line) = service(t, feed, &entry.id)?;
            let [verb_id, name_id, line_id] = ["hs-v-", "hs-n-", "hs-d-"].map(|start| [start, &entry.id].concat());
            let named = [&verb_id, " ", &name_id].concat();
            Some(view! {
                <li id=entry.id class="hs-item">
                    <div class="hs-thing" data-chip=entry.chip aria-hidden="true" inner_html=entry.art></div>
                    <div class="hs-text">
                        <h2 class="hs-verb">
                            <Link
                                to=entry.href
                                class="hub-link"
                                {..}
                                aria-labelledby=named
                                aria-describedby=line_id.clone()
                            >
                                <bdi id=verb_id>{verb}</bdi>
                                {arrow("hs-arrow")}
                                <span id=name_id class="hub-vh">
                                    {entry.name}
                                </span>
                            </Link>
                        </h2>
                        <p id=line_id class="hs-desc">
                            <bdi>{line}</bdi>
                        </p>
                    </div>
                </li>
            })
        })
        .collect_view();
    drawn(view! {
        <PageLayout title=feed.s("nav-services", "Services") wide=true>
            <div class="hs" data-hub="services">
                {InertElement::new(sprite)}
                <ol class="hs-table">{entries}</ol>
            </div>
        </PageLayout>
    })
}

/// The drawer of /ventures, which `browser/drawer.rs` turns.
pub fn ventures(_: &Address, answers: &Answers) -> Option<Drawn> {
    let Hub { sprite, entries } = answers.found(0)?;
    let (t, feed) = (use_t("site"), use_t("feed"));
    let lip = entries
        .iter()
        .enumerate()
        .map(|(at, entry)| {
            view! {
                <a
                    href=["#", &entry.id].concat()
                    class="hv-mini"
                    data-chip=entry.chip.clone()
                    aria-label=entry.name.clone()
                    aria-current=(at == 0).then_some("true")
                >
                    <svg viewBox="0 0 30 24" aria-hidden="true" focusable="false">
                        <path d="M1.5 5.5a3 3 0 0 1 3-3h6.2c1 0 1.6.4 2.1 1.1l1 1.4h11.7a3 3 0 0 1 3 3v11.5a3 3 0 0 1-3 3h-21a3 3 0 0 1-3-3z" />
                    </svg>
                </a>
            }
        })
        .collect_view();
    let folders = entries
        .into_iter()
        .enumerate()
        .map(|(at, entry)| {
            let style = format!("--i:{at};--d:{at};--s:{}", at % 4);
            let (chip, id) = (entry.chip.clone(), entry.id.clone());
            view! {
                <li class="hv-item" data-chip=chip data-d=at.to_string() style=style>
                    <span id=id class="hv-mark"></span>
                    {folder(t, entry)}
                </li>
            }
        })
        .collect_view();
    drawn(view! {
        <PageLayout title=feed.s("nav-ventures", "RMH Ventures")>
            <div class="hv" data-hub="ventures">
                {InertElement::new(sprite)}
                <div class="hv-stage">
                    <ol class="hv-drawer">{folders}</ol>
                    <nav class="hv-lip" aria-label=t.s("ventures-drawer", "Folders")>
                        {lip}
                    </nav>
                </div>
            </div>
        </PageLayout>
    })
}

fn folder(t: T, entry: Entry) -> Option<impl IntoView> {
    let (line, sheets) = venture(t, &entry.id)?;
    let line_id = ["hv-desc-", &entry.id].concat();
    let ear = |class: &'static str| {
        view! {
            <svg class=class viewBox="0 0 22 36" preserveAspectRatio="none" focusable="false">
                <path d="M0 36C9 36 9 1 22 1V36Z" class="hv-ear__fill" />
                <path d="M0 36C9 36 9 .5 22 .5" class="hv-ear__line" />
            </svg>
        }
    };
    let sheets = sheets
        .into_iter()
        .enumerate()
        .map(|(at, (to, label))| {
            view! {
                <Link to=to class="hv-paper hv-paper--sheet" {..} data-n=at.to_string()>
                    <span class="hv-paper__head">
                        <bdi>{label}</bdi>
                        {arrow("hv-arrow")}
                    </span>
                </Link>
            }
        })
        .collect_view();
    Some(view! {
        <div class="hv-folder">
            <div class="hv-back" aria-hidden="true"></div>
            // The part of a folder that shows when it stands further back: a press on it brings that folder forward.
            // The drawer's front (.hv-lip) is the same list for a keyboard and a screen reader.
            <a href=["#", &entry.id].concat() class="hv-tab" tabindex="-1" aria-hidden="true">
                {ear("hv-ear")}
                <span class="hv-tab__face" inner_html=entry.wordmark.clone()></span>
                {ear("hv-ear hv-ear--end")}
            </a>
            <div class="hv-front">
                <h2 class="hv-name" inner_html=entry.wordmark></h2>
                <p id=line_id.clone() class="hv-desc">
                    <bdi>{line}</bdi>
                </p>
                <Link to=entry.href class="hub-link hv-open" {..} aria-describedby=line_id>
                    {t.with("ventures-open", "Open {{name}}", &[("name", &entry.name)])}
                    {arrow("hv-arrow")}
                </Link>
            </div>
            <div class="hv-paper hv-paper--print" aria-hidden="true">
                <div class="hv-print" inner_html=entry.art></div>
            </div>
            {sheets}
        </div>
    })
}
