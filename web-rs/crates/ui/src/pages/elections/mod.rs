//! RMH Elections (`app/routes/elections.tsx`, `components/elections/site/`): a microsite with its own bar, menu and
//! footer, outside the site's frame (`chrome.rs`). `browser/elections.rs` keeps its count live.
//!
//! Drawn here: `/elections/calendar`, `/elections/methodology` and the not-found page. The other pages are React's, and
//! so is every address with `?room=`: the Briefing Room opens over a page and is React's.

mod calendar_page;
mod chrome;
mod lost;
mod methodology;

use leptos::prelude::*;

use super::{Answers, Drawn, Head, Image, drawn};
use crate::address::{Address, href};
use crate::calc::elections::{self as calc, Board, calendar};
use crate::dates::Moment;
use crate::i18n::Locale;

/// `?cycle=` as React's router reads it: its own links write a year in quotes (`?cycle=%222028%22`).
pub fn carried(address: &Address) -> Option<String> {
    let raw = address.query("cycle")?;
    let value = serde_json::from_str::<String>(raw).unwrap_or_else(|_| raw.to_owned());
    (!value.is_empty() && value.chars().count() <= 10).then_some(value)
}

/// The election day the address names, when it names one. Anything else is the current one, as the React loader reads it.
fn named(address: &Address) -> Option<calendar::Cycle> {
    calendar::parse_day(&carried(address)?)
}

pub fn asks(address: &Address) -> Vec<String> {
    let param = named(address).map(|cycle| cycle.param());
    vec![href("/api/elections", &[("cycle", param.as_deref())])]
}

/// What every page of the microsite is drawn from.
pub struct Live {
    pub cycle: calendar::Cycle,
    pub options: Vec<calendar::Cycle>,
    pub board: Board,
    /// [`calc::print`] of the snapshot.
    pub print: String,
    pub phase: String,
    /// The app's clock when it answered, in ms.
    pub now: i64,
    /// `?cycle=` as the address has it, which the microsite's links keep.
    pub carried: Option<String>,
    /// Where the build put the headline face.
    pub font: String,
}

#[derive(serde::Deserialize)]
struct Built {
    font: String,
}

fn live(address: &Address, answers: &Answers) -> Option<Live> {
    // A Briefing Room is opened over the page by React.
    if address.query("room").is_some() {
        return None;
    }
    let response: calc::Response = answers.found(0)?;
    let now = Moment::read(&response.server_time)?.ms();
    // The build's list is the last answer.
    let built: Built = answers.found(answers.0.len().checked_sub(1)?)?;
    Some(Live {
        font: built.font,
        board: Board::of(&response),
        print: calc::print(&response.snapshot),
        options: calendar::cycle_options(now),
        cycle: response.cycle,
        phase: response.phase,
        now,
        carried: carried(address),
    })
}

/// The head of a sub-page (`app/routes/elections/$section.tsx`). Titles and descriptions are share cards, in English.
fn head(live: &Live, section: &str, title: &str, description: &str) -> Head {
    // A new address every five minutes, so that a crawler sees a moving board (`lib/elections/site-head.ts`).
    let bucket = live.now / 300_000;
    let cycle = live.cycle.param();
    Head {
        title: format!("{title} | RMH Elections"),
        description: description.to_owned(),
        path: format!("/elections/{section}"),
        image: Some(Image {
            url: format!("/api/og/elections?cycle={cycle}&v={bucket}&section={section}"),
            size: Some((1200, 630)),
            alt: Some(title.to_owned()),
        }),
        ..Head::default()
    }
}

/// `{ year: 'numeric', month: 'short', day: 'numeric' }` of the election day in the page's language.
fn day_of(date: &str) -> String {
    let Some(moment) = Moment::read(&format!("{date}T12:00:00Z")) else { return date.to_owned() };
    let number = |from: usize, to: usize| date.get(from..to).and_then(|n| n.parse::<u32>().ok()).unwrap_or_default();
    let (year, month, day) = (number(0, 4), number(5, 7), number(8, 10));
    // In two of the languages `dateStyle: 'medium'`, which the build hands over, is digits, and the short month is not.
    match Locale::current().code {
        "ja" => format!("{year}年{month}月{day}日"),
        "ar" => {
            const MONTHS: [&str; 12] = [
                "يناير",
                "فبراير",
                "مارس",
                "أبريل",
                "مايو",
                "يونيو",
                "يوليو",
                "أغسطس",
                "سبتمبر",
                "أكتوبر",
                "نوفمبر",
                "ديسمبر",
            ];
            format!("{day} {} {year}", MONTHS[(month.clamp(1, 12) - 1) as usize])
        }
        _ => moment.day(crate::dates::Day::Medium),
    }
}

/// The line every page opens with (`site/EditionHead.tsx`).
fn edition_head(live: &Live, page: &'static str) -> impl IntoView + use<> {
    view! {
        <p class="pg-ed">
            <span data-lbl="true">
                <bdi>{live.cycle.title.clone()}</bdi>
                " · "
                <bdi>{page}</bdi>
            </span>
            <bdi class="pg-num">{day_of(&live.cycle.date)}</bdi>
        </p>
    }
}

/// The pages under `/elections` that React still draws.
const REACT: [&str; 7] = ["map", "races", "ballot", "forecast", "leagues", "newswire", "watch"];

pub fn not_found(address: &Address, _: &Answers) -> Option<Drawn> {
    let section = address.param("section");
    if REACT.contains(&section) || chrome::SECTIONS.contains(&section) || address.query("room").is_some() {
        return None;
    }
    let carried = carried(address);
    let body = lost::body(&address.path, carried.as_deref());
    let head = Head { title: "Not found | RMH Elections".to_owned(), no_canonical: true, ..Head::default() };
    drawn(chrome::frame(None, carried.as_deref(), "", body)).map(|drawn| drawn.with_head(head).with_status(404))
}

/// The year's election days, asked for once the snapshot has said which year is shown.
pub fn calendar_then(_: &Address, answers: &Answers) -> Vec<String> {
    let year = answers.found::<calc::Response>(0).map(|response| response.cycle.year.to_string());
    year.map(|year| href("/api/elections/calendar", &[("year", Some(&year))])).into_iter().collect()
}

pub fn calendar(address: &Address, answers: &Answers) -> Option<Drawn> {
    let live = live(address, answers)?;
    let response: calc::Response = answers.found(0)?;
    let head = head(
        &live,
        "calendar",
        "Poll Closings & Calendar",
        "When the last polls close in every state, Eastern time, and every primary, runoff and special election of the year.",
    );
    // Its own answer is not the page: without it the page says the calendar is unavailable.
    let days = (answers.0.len() > 2).then(|| answers.found(1)).flatten();
    let body = calendar_page::body(&live, &response.snapshot, days);
    drawn(chrome::frame(Some(&live), live.carried.as_deref(), "calendar", body)).map(|drawn| drawn.with_head(head))
}

pub fn methodology(address: &Address, answers: &Answers) -> Option<Drawn> {
    let live = live(address, answers)?;
    let head = head(
        &live,
        "methodology",
        "Methodology",
        "Where the numbers come from, how often they refresh, what a call means, how swing and the predictor grade are computed.",
    );
    let body = methodology::body(&live);
    drawn(chrome::frame(Some(&live), live.carried.as_deref(), "methodology", body)).map(|drawn| drawn.with_head(head))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cycle_is_read_with_or_without_the_routers_quotes() {
        for (query, ask) in [
            ("", "/api/elections"),
            ("cycle=2028", "/api/elections?cycle=2028"),
            ("cycle=%222028%22", "/api/elections?cycle=2028"),
            ("cycle=2026-11-03", "/api/elections?cycle=2026"),
            ("cycle=2025-11-04", "/api/elections?cycle=2025-11-04"),
            ("cycle=nonsense", "/api/elections"),
        ] {
            let address = Address::matched("/elections/methodology", "/elections/methodology", Some(query)).unwrap();
            assert_eq!(asks(&address), [ask], "{query}");
        }
    }
}
