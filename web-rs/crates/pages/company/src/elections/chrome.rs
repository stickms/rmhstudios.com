//! The microsite's bar, menu and footer (`site/Layout.tsx`). The words that change with the count are handed to
//! `browser/elections.rs` as JSON on the root, with what it has to start from.

use leptos::prelude::*;
use serde_json::json;

use super::Live;
use crate::address::href;
use crate::calc::elections::{self as calc, Words};
use crate::dates::Moment;
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::shell::cookie::CookieNotice;
use crate::viewer::scripted;

/// The pages under `/elections`, in the bar's order (`lib/elections/site.ts`). The overview is apart.
pub const SECTIONS: [&str; 9] =
    ["map", "races", "ballot", "forecast", "leagues", "calendar", "newswire", "watch", "methodology"];

pub fn label(t: T, section: &str) -> &'static str {
    match section {
        "map" => t.s("site.nav.map", "Map"),
        "races" => t.s("site.nav.races", "Races"),
        "ballot" => t.s("site.nav.ballot", "Ballot"),
        "forecast" => t.s("site.nav.forecast", "Forecast"),
        "leagues" => t.s("site.nav.leagues", "Leagues"),
        "calendar" => t.s("site.nav.calendar", "Calendar"),
        "newswire" => t.s("site.nav.newswire", "Newswire"),
        "watch" => t.s("site.nav.watch", "Watch"),
        "methodology" => t.s("site.nav.methodology", "Method"),
        _ => t.s("site.nav.overview", "Overview"),
    }
}

/// A link to a page of the microsite that keeps `?cycle=`, marked as React's router marks it: the overview's address
/// begins every other, so its links are always the current page.
pub fn link<V: IntoView + 'static>(
    carried: Option<&str>,
    section: Option<&'static str>,
    current: &str,
    class: &'static str,
    children: V,
) -> impl IntoView + use<V> {
    let path = section.map_or_else(|| "/elections".to_owned(), |s| format!("/elections/{s}"));
    let to = href(&path, &[("cycle", carried)]);
    let active = section.is_none_or(|s| s == current);
    let class = match (class, active) {
        ("", false) => None,
        ("", true) => Some("active".to_owned()),
        (class, false) => Some(class.to_owned()),
        (class, true) => Some(format!("{class} active")),
    };
    view! {
        <a
            href=to
            class=class
            aria-current=active.then_some("page")
            data-status=active.then_some("active")
            data-el-page=section.unwrap_or("overview")
        >
            {children}
        </a>
    }
}

fn words() -> Words {
    let t = use_t("c-elections");
    let s = |key: &str, english: &'static str| t.s(key, english).to_owned();
    Words {
        lamp_live: s("bar.lamp.live", "LIVE {{called}}/{{total}} called"),
        lamp_final: s("bar.lamp.final", "FINAL {{called}}/{{total}} called"),
        lamp_open: s("bar.lamp.open", "OPEN IN {{days}}d"),
        lamp_none: s("bar.lamp.none", "NO COUNT YET"),
        called: s("menu.called", "{{called}}/{{total}} called"),
        no_count: s("menu.noCount", "No count yet"),
        counting: s("menu.counting", "{{n}} counting, {{f}} flipped"),
        races: s("menu.races", "Every contest, closest first"),
        next_close: s("menu.nextClose", "next close {{time}} ET"),
        calendar: s("menu.calendar", "Poll closings and election days"),
        sources: s("foot.sources", "Sources: {{list}}."),
    }
}

fn tally_mark() -> impl IntoView {
    view! {
        <svg width="20" height="20" viewBox="0 0 20 20" aria-hidden="true" focusable="false" class="el-tally-mark">
            <path
                d="M3 3v14M7 3v14M11 3v14M15 3v14M1.5 14l17-8"
                fill="none"
                stroke="currentColor"
                stroke-width="1.8"
                stroke-linecap="square"
            />
        </svg>
    }
}

/// The whole microsite around `body`, the page at `current`. Without `live` it is the bare frame of the pages that have
/// no count (not found): no switcher, no Briefing Room, no lamp.
pub fn frame<V: IntoView + 'static>(
    live: Option<&Live>,
    carried: Option<&str>,
    current: &'static str,
    body: V,
) -> impl IntoView + use<V> {
    let t = use_t("c-elections");
    let words = words();
    let board = live.and_then(|live| live.board.has_data().then_some(&live.board));
    let now_iso = Moment::from_ms(live.map_or(0, |live| live.now)).iso();
    let [called, races, calendar_line] = calc::menu_lines(board, &now_iso, &words);
    let config = live.map_or_else(String::new, |live| {
        json!({
            "param": live.cycle.param(),
            "date": live.cycle.date,
            "phase": live.phase,
            "now": live.now,
            "print": live.print,
            "board": live.board,
            "words": words,
        })
        .to_string()
    });

    let tools = live.map(|live| tools(live, &words));
    let nav = SECTIONS
        .into_iter()
        .enumerate()
        .map(|(i, s)| {
            let name = view! { <b aria-hidden="true">{format!("{:02}", i + 1)}</b> " " {label(t, s)} };
            view! { <li>{link(carried, Some(s), current, "", name)}</li> }
        })
        .collect_view();

    let rows = std::iter::once(None)
        .chain(SECTIONS.into_iter().map(Some))
        .enumerate()
        .map(|(i, section)| {
            let (status, slot) = match section {
                None | Some("map") => (called.clone(), Some("called")),
                Some("races") => (races.clone(), Some("races")),
                Some("calendar") => (calendar_line.clone(), Some("calendar")),
                Some("ballot") => (t.s("menu.ballot", "Measures and down-ballot seats").to_owned(), None),
                Some("forecast") => (t.s("menu.forecast", "Paint your map, get graded").to_owned(), None),
                Some("leagues") => (t.s("menu.leagues", "A code, your friends, one table").to_owned(), None),
                Some("newswire") => (t.s("menu.newswire", "Calls, flips and the wires").to_owned(), None),
                Some("watch") => (t.s("menu.watch", "Streams and the Briefing Room").to_owned(), None),
                _ => (t.s("menu.method", "Where every number comes from").to_owned(), None),
            };
            let row = view! {
                <b aria-hidden="true">{format!("{i:02}")}</b>
                <span class="el-menu__name">{label(t, section.unwrap_or("overview"))}</span>
                <span class="el-menu__stat" data-el-stat=slot>{status}</span>
            };
            view! { <li>{link(carried, section, current, "", row)}</li> }
        })
        .collect_view();

    let foot_pages = std::iter::once(None)
        .chain(SECTIONS.into_iter().map(Some))
        .map(|section| {
            view! { <li>{link(carried, section, current, "", label(t, section.unwrap_or("overview")))}</li> }
        })
        .collect_view();

    let data = t
        .s(
            "foot.data",
            "Results, ratings and race calls come from a free public results feed and can lag or differ from official state tallies. Calls are projections, not certifications. Always check your state’s election office for official results.",
        )
        .to_owned();
    let providers = calc::sources(board, &words);
    let downloads = live.map(|live| {
        let hidden = !live.board.has_data();
        let param = live.cycle.param();
        let csv = href("/api/elections/races.csv", &[("cycle", Some(&param))]);
        let public = href("/api/elections/public", &[("cycle", Some(&param))]);
        view! {
            <li data-el-download hidden=hidden>
                <a href=csv download="">{t.s("foot.csv", "Download every race as CSV")}</a>
            </li>
            <li data-el-download hidden=hidden>
                <a href=public>{t.s("foot.json", "JSON summary")}</a>
            </li>
        }
    });
    let brand = view! { {tally_mark()} <span>{t.s("site.brandFull", "RMH Elections")}</span> };

    let preload = live.map(|live| {
        leptos::html::link()
            .attr("rel", "preload")
            .attr("as", "font")
            .attr("type", "font/woff2")
            .attr("href", live.font.clone())
            .attr("crossorigin", "anonymous")
    });
    view! {
        // The bar and every headline are set in it, and it is only used if it is there for the first paint.
        {preload}
        <div class="el-root" data-el=config>
            <a class="el-skip" href="#main">{t.s("site.skip", "Skip to content")}</a>
            <header class="el-cb">
                <div class="el-cb__in">
                    {link(carried, None, current, "el-cb__brand", brand)}
                    <nav class="el-cb__nav" aria-label=t.s("bar.nav", "Sections")>
                        <ol>{nav}</ol>
                    </nav>
                    <div class="el-cb__tools">
                        {tools}
                        <button type="button" class="el-cb__menu" aria-expanded="false" aria-controls="el-menu">
                            <span data-el-icon="open">{icon(Icon::Menu, "size-5")}</span>
                            <span data-el-icon="close" hidden>{icon(Icon::X, "size-5")}</span>
                            <span class="el-sr">{t.s("site.menu", "Menu")}</span>
                        </button>
                    </div>
                </div>
            </header>
            <div id="el-menu" class="el-menu" hidden>
                <p class="el-menu__title">{t.s("site.menuTitle2", "Nine pages, one count")}</p>
                <ol class="el-menu__list">{rows}</ol>
            </div>
            <main id="main">{body}</main>
            <footer class="el-foot">
                <div class="el-foot__in">
                    <p class="el-foot__data">
                        {data}
                        <span data-el-sources>{providers}</span>
                    </p>
                    <nav aria-label=t.s("site.foot.pages", "All pages")>
                        <ul class="el-foot__links">{foot_pages}</ul>
                    </nav>
                    <ul class="el-foot__links el-foot__links--meta">
                        {downloads}
                        <li>
                            {t.s("foot.vote", "Need to vote or check your registration?")} " "
                            <a href="https://vote.gov" target="_blank" rel="noopener noreferrer">"vote.gov"</a>
                        </li>
                        <li><a href="/">{t.s("site.foot.home", "← RMH Studios")}</a></li>
                    </ul>
                </div>
            </footer>
        </div>
        {scripted().then(|| view! { <CookieNotice /> })}
    }
}

/// The switcher, the Briefing Room button and the count lamp.
fn tools(live: &Live, words: &Words) -> impl IntoView + use<> {
    let t = use_t("c-elections");
    let board = live.board.has_data().then_some(&live.board);
    let (lamp, lit) = if live.phase == "upcoming" && !live.board.has_data() {
        (words.lamp_open.replace("{{days}}", "--"), false)
    } else {
        calc::lamp(board, &live.cycle.date, &live.phase, live.now, words)
    };
    let mut cycles = live.options.clone();
    if !live.cycle.general() {
        cycles.insert(0, live.cycle.clone());
    }
    let selected = live.cycle.param();
    let cycles = cycles
        .into_iter()
        .map(|c| {
            let value = c.param();
            let chosen = value == selected;
            view! { <option value=value selected=chosen>{c.short_title}</option> }
        })
        .collect_view();

    view! {
        <label class="el-sr" for="el-cycle">{t.s("bar.cycle", "Election")}</label>
        <select id="el-cycle" class="el-cb__select">{cycles}</select>
        <button type="button" class="el-cb__room">
            {icon(Icon::MonitorPlay, "size-3.5")}
            <span>{t.s("bar.briefing", "Briefing Room")}</span>
        </button>
        <p class="el-lamp" data-on=lit.then_some("")>
            <i aria-hidden="true"></i>
            <span>{lamp}</span>
        </p>
    }
}
