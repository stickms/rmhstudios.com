//! What a paper's page asks for when the reader reaches it, each costing the site's OpenAlex allowance: a list of
//! references or of citing papers, the counts per year and the related papers (`CitationPart`, `ByYear`,
//! `NeighboursPanel.tsx`).

use leptos::prelude::*;
use serde::Deserialize;

use super::types::Work;
use super::{kit, words};
use crate::address::{Address, href};
use crate::calc::research::search_for;
use crate::dates::{Day, Moment};
use crate::i18n::T;
use crate::pages::{Answers, Drawn, drawn};
use crate::viewer::use_user;

const FIRST_ROWS: usize = 10;
const MAX_PAGES: i64 = 50;
/// `COSCI_MEMBER_CREDITS_PER_DAY` and `COCITED_CITERS` (`lib/rmh-research/cosci.contract.ts`).
const CREDITS_PER_DAY: i64 = 30;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct List {
    total: i64,
    per_page: i64,
    results: Vec<Work>,
    mode: String,
    until: Option<String>,
}

fn work_id(at: &Address) -> Option<&str> {
    let id = at.query("id")?;
    crate::calc::research::ids::is_work_address(id).then_some(id)
}

/// A time of day, written in UTC here and in the reader's clock by the browser.
pub fn clock(until: Option<&str>) -> AnyView {
    let iso = until.and_then(Moment::read).map(|m| m.iso()).unwrap_or_default();
    let shown = iso.get(11..16).map_or_else(|| "00:00 UTC".to_owned(), |hm| [hm, " UTC"].concat());
    view! { <time datetime=iso.clone() data-rr-time=iso>{shown}</time> }.into_any()
}

fn timed(said: &str, until: Option<&str>) -> AnyView {
    view! { {kit::linkify(said, vec![clock(until)])} }.into_any()
}

fn source_error() -> AnyView {
    let t = words();
    view! {
        <div class="pp-failed" role="alert">
            {kit::stamp(true, t.s("pp-not-loaded", "Not loaded"))}
            <p>{t.s("rr-source-error", "The index did not answer. It is usually back within a minute.")}</p>
            <button type="button" class="pp-act" data-rr-again="">{t.s("rr-retry", "Try again")}</button>
        </div>
    }
    .into_any()
}

fn row(t: T, w: Work, extra: Vec<String>, year_and_venue: bool) -> impl IntoView {
    let title = if w.title.is_empty() { t.s("rr-untitled", "Untitled").to_owned() } else { w.title.clone() };
    let cited = t.with("rr-xrow-cited", "cited by {{n}}", &[("n", &kit::fig(w.cited_by))]).into_owned();
    let mut line = extra;
    if year_and_venue {
        line.extend(w.year.map(|y| y.to_string()));
        line.extend(w.venue.clone().filter(|v| !v.is_empty()));
    }
    line.push(cited);
    // A row with no address searches for its title.
    let to = Some(search_for(&title));
    let landing = w.locations.landing_url.clone();
    kit::paper_row(kit::PaperRow {
        id: w.id.clone(),
        landing,
        to,
        title,
        authors: w.authors.into_iter().map(|a| a.name).collect(),
        more_authors: w.more_authors,
        line: line.join(" · "),
        readable: w.locations.readable && w.id.starts_with('W'),
        ..kit::PaperRow::default()
    })
}

pub fn cites_asks(at: &Address) -> Vec<String> {
    let (Some(id), Some(dir)) = (work_id(at), at.query("dir").filter(|d| matches!(*d, "references" | "cited-by")))
    else {
        return Vec::new();
    };
    let page = at.query("page").and_then(|p| p.parse::<i64>().ok()).filter(|p| (2..=MAX_PAGES).contains(p));
    let page = page.map(|p| p.to_string());
    vec![href("/api/research/work/citations", &[("id", Some(id)), ("dir", Some(dir)), ("page", page.as_deref())])]
}

/// One list. Its first page is the whole part, with ten rows shown; a later page is its rows alone.
pub fn cites(at: &Address, answers: &Answers) -> Option<Drawn> {
    let t = words();
    let id = work_id(at)?.to_owned();
    let dir = at.query("dir")?.to_owned();
    let page = at.query("page").and_then(|p| p.parse::<i64>().ok()).unwrap_or(1);
    let Some(list) = answers.found::<List>(0) else { return drawn(source_error()) };
    let refs = dir == "references";
    if page > 1 {
        return drawn(list.results.into_iter().map(|w| row(t, w, Vec::new(), true)).collect_view());
    }
    if list.results.is_empty() {
        let said = if refs {
            t.s("rr-wk-no-refs", "The index lists no references for this paper.")
        } else {
            t.s("rr-wk-no-cites", "No citing papers in the index yet.")
        };
        return drawn(kit::empty(said, None));
    }
    let total = list.total;
    let n = kit::fig(total);
    let top = list.mode == "top";
    let note = if top {
        let said = if refs {
            t.with(
                "rr-rs-works-top",
                "The ten most cited papers. The full list returns after {{time}}.",
                &[("time", &"\u{e000}")],
            )
        } else {
            t.with(
                "rr-wk-cites-top",
                "The ten most cited citing papers. The full list returns after {{time}}.",
                &[("time", &"\u{e000}")],
            )
        };
        timed(&said, list.until.as_deref())
    } else if refs {
        t.with("rr-wk-refs-lede", "It cites {{n}} works. The most cited first.", &[("n", &n)]).into_owned().into_any()
    } else {
        t.with("rr-wk-cites-lede", "{{n}} works in the citations index. The most cited first.", &[("n", &n)])
            .into_owned()
            .into_any()
    };
    let count = list.results.len();
    let per = if list.per_page > 0 { list.per_page } else { count as i64 };
    let rows = list
        .results
        .into_iter()
        .enumerate()
        .map(|(i, w)| {
            view! {
                <div data-rr-more=(i >= FIRST_ROWS).then_some("") hidden={i >= FIRST_ROWS} style="display:contents">
                    {row(t, w, Vec::new(), true)}
                </div>
            }
        })
        .collect_view();
    let first = (!top && count > FIRST_ROWS).then(|| {
        view! { <button type="button" class="pp-act" data-rr-first-more="">{t.s("pp-wk-more", "Show more")}</button> }
    });
    let next = (!top && per < total).then(|| {
        let base = href("/api/rs/research-cites", &[("id", Some(&id)), ("dir", Some(&dir))]);
        let pages = ((total + per - 1) / per).min(MAX_PAGES);
        view! {
            <button type="button" class="pp-act" data-rr-next=base data-rr-page-at="2" data-rr-pages=pages hidden={count > FIRST_ROWS}>
                {t.s("pp-wk-more", "Show more")}
            </button>
        }
    });
    let label = if refs {
        t.with("pp-wk-part-refs", "References, {{n}}", &[("n", &n)])
    } else {
        t.with("pp-wk-part-cites", "Cited by, {{n}}", &[("n", &n)])
    };
    drawn(view! {
        <p class="pp-wk-note">{note}</p>
        <ul class="pp-rows" aria-label=label.into_owned()>{rows}</ul>
        {first}
        {next}
    })
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct YearCount {
    year: i64,
    count: i64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Time {
    mode: String,
    citing: Vec<YearCount>,
    references: Vec<YearCount>,
    until: Option<String>,
}

#[derive(Deserialize, Default)]
struct WorkAnswer {
    work: Work,
}

pub fn years_asks(at: &Address) -> Vec<String> {
    let Some(id) = work_id(at) else { return Vec::new() };
    vec![href("/api/research/work", &[("id", Some(id))]), href("/api/research/work/time", &[("id", Some(id))])]
}

/// References and citing works per publication year, each series on a scale of its own.
pub fn years(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = words();
    let published = answers.found::<WorkAnswer>(0).and_then(|w| w.work.year);
    let Some(time) = answers.found::<Time>(1) else {
        return drawn(view! {
            <p class="pp-wk-note">{t.s("rr-wk-time-failed", "OpenAlex did not answer. Nothing is cached for this question.")}</p>
        });
    };
    if time.mode != "full" {
        let said = match time.until.as_deref() {
            Some(until) if time.mode == "uncounted" => timed(
                &t.with(
                    "rr-wk-time-refused",
                    "OpenAlex is resting. It can be counted after {{time}}.",
                    &[("time", &"\u{e000}")],
                ),
                Some(until),
            ),
            _ => t.s("rr-wk-time-none", "No index counts the time of this record.").into_any(),
        };
        return drawn(view! { <p class="pp-wk-note">{said}</p> });
    }
    let mut years: std::collections::BTreeMap<i64, (i64, i64)> = std::collections::BTreeMap::new();
    for r in &time.references {
        years.entry(r.year).or_default().0 = r.count;
    }
    for c in &time.citing {
        years.entry(c.year).or_default().1 = c.count;
    }
    if let Some(year) = published {
        years.entry(year).or_default();
    }
    let series = |name: &str, pick: fn(&(i64, i64)) -> i64| kit::Series {
        name: name.to_owned(),
        values: years.iter().map(|(y, v)| (y.to_string(), pick(v), None)).collect(),
    };
    let both = vec![
        series(t.s("pp-wk-series-refs", "References"), |v| v.0),
        series(t.s("pp-wk-series-cites", "Cited by"), |v| v.1),
    ];
    let mark = published.map(|y| [&y.to_string(), ": ", t.s("pp-wk-published", "published")].concat());
    drawn(view! {
        {kit::bars_scaled(
            true,
            true,
            both,
            t.s("pp-wk-unit-years", "Works per year"),
            t.s("pp-wk-year-cap", "OpenAlex, works by publication year. Each series is on its own scale."),
            "rr-years-table",
            Some(t.s("pp-wk-year", "Year")),
        )}
        {mark.map(|m| view! { <p class="pp-bars-mark">{m}</p> })}
    })
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Signal {
    kind: String,
    n: i64,
    of: i64,
    among: i64,
    topic: String,
    field: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Explained {
    work: Work,
    signals: Vec<Signal>,
    saved: bool,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Status {
    openalex: String,
    until: Option<String>,
    asked: i64,
    resolved: i64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Seed {
    refs_known: bool,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Neighbours {
    seed: Seed,
    rows: Vec<Explained>,
    reason: Option<String>,
    among: Option<i64>,
    status: Status,
    read_at: String,
}

pub fn neighbours_asks(at: &Address) -> Vec<String> {
    let strand = at.query("strand").filter(|s| matches!(*s, "related" | "cocited"));
    let (Some(id), Some(strand)) = (work_id(at), strand) else { return Vec::new() };
    vec![href("/api/research/work/neighbours", &[("id", Some(id)), ("strand", Some(strand))])]
}

fn signal_word(t: T, s: &Signal) -> Option<String> {
    let said = match s.kind.as_str() {
        "related" => t.s("rr-sig-related", "OpenAlex lists it as related").to_owned(),
        "shared-refs" => t
            .with(
                "rr-sig-shared-refs",
                "References in common {{n}} of {{of}}",
                &[("n", &kit::fig(s.n)), ("of", &kit::fig(s.of))],
            )
            .into_owned(),
        "cites-seed" => t.s("rr-sig-cites-seed", "Cites this paper").to_owned(),
        "cited-by-seed" => t.s("rr-sig-cited-by-seed", "Cited by this paper").to_owned(),
        "cocited" => t
            .with(
                "rr-sig-cocited",
                "Cited alongside it by {{n}} of the {{among}} most cited papers that cite it",
                &[("n", &kit::fig(s.n)), ("among", &kit::fig(s.among))],
            )
            .into_owned(),
        "same-topic" => t.with("rr-sig-same-topic", "Same topic. {{topic}}", &[("topic", &s.topic)]).into_owned(),
        "other-field" => t.with("rr-sig-other-field", "Another field. {{field}}", &[("field", &s.field)]).into_owned(),
        "retracted" => t.s("rr-sig-retracted", "Retracted").to_owned(),
        _ => return None,
    };
    Some(said)
}

/// "Papers like this one", or those cited together with it, each with why it is listed. Members only.
pub fn neighbours(at: &Address, answers: &Answers) -> Option<Drawn> {
    let t = words();
    use_user()?;
    let cocited = at.query("strand") == Some("cocited");
    let Some(data) = answers.found::<Neighbours>(0) else { return drawn(source_error()) };
    // A paper OpenAlex does not hold has no part.
    if data.reason.as_deref() == Some("not-in-graph") {
        return drawn(view! { <span data-rr-no-part=""></span> });
    }
    let head = cocited.then(|| {
        view! {
            <h3 class="pp-wk-h3">{t.s("rr-nb-cocited-title", "Cited together with it")}</h3>
            <p class="pp-wk-note" dir="auto">
                {t.with("rr-nb-cocited-method", "Read from the reference lists of the {{among}} most cited papers that cite this one.", &[("among", &100)]).into_owned()}
            </p>
        }
    });
    if data.reason.as_deref() == Some("too-few-citers") {
        return drawn(view! {
            {head}
            <p class="pp-wk-note" dir="auto">{t.s("rr-nb-cocited-few", "Too few papers cite this one to compare what they cite.")}</p>
        });
    }
    let none = (data.reason.as_deref() == Some("none")).then(|| {
        if cocited {
            let among = kit::fig(data.among.unwrap_or(0));
            t.with(
                "rr-nb-cocited-none",
                "No paper is cited alongside it by two or more of the {{among}} most cited papers that cite it.",
                &[("among", &among)],
            )
            .into_owned()
        } else {
            t.s("rr-nb-none", "OpenAlex lists no related papers for this one.").to_owned()
        }
    });
    let no_refs = !cocited && !data.seed.refs_known && !data.rows.is_empty();
    let label = if cocited {
        t.s("rr-nb-cocited-title", "Cited together with it")
    } else {
        t.s("rr-nb-title", "Papers like this one")
    };
    let any = !data.rows.is_empty();
    let rows = data
        .rows
        .into_iter()
        .map(|r| {
            let mut said: Vec<String> = r.signals.iter().filter_map(|s| signal_word(t, s)).collect();
            if r.saved {
                said.push(t.s("rr-sig-saved", "In your library").to_owned());
            }
            row(t, r.work, said, false)
        })
        .collect_view();
    let status = data.status;
    let until = "\u{e000}";
    let reason = match status.openalex.as_str() {
        "shut" => Some(
            t.with(
                "rr-nb-shut",
                "The site's OpenAlex allowance for today is low, so lists wait until {{time}}.",
                &[("time", &until)],
            )
            .into_owned(),
        ),
        "lane-spent" => Some(
            t.with(
                "rr-nb-lane-spent",
                "Today's share of OpenAlex lists for these tools is spent. It resets at {{time}}.",
                &[("time", &until)],
            )
            .into_owned(),
        ),
        "member-spent" => Some(
            t.with(
                "rr-nb-member-spent",
                "You have used today's {{n}} OpenAlex lists. They reset at {{time}}.",
                &[("n", &CREDITS_PER_DAY), ("time", &until)],
            )
            .into_owned(),
        ),
        "partial" => Some(
            t.s("rr-nb-partial", "OpenAlex stopped answering part way, so this list is short. Ask again later.")
                .to_owned(),
        ),
        _ => None,
    };
    let reason = reason.map(|said| view! { " "<span>{timed(&said, status.until.as_deref())}</span> });
    let read_day = Moment::read(&data.read_at).map(|m| m.day(Day::Medium)).unwrap_or_default();
    let found = (status.asked > 0 && status.resolved < status.asked).then(|| {
        let said = t.with(
            "rr-nb-found",
            "{{resolved}} of {{asked}} found.",
            &[("resolved", &kit::fig(status.resolved)), ("asked", &kit::fig(status.asked))],
        );
        [" · ", &said].concat()
    });
    drawn(view! {
        {head}
        {any.then(|| view! { <ul class="pp-rows" aria-label=label>{rows}</ul> })}
        {none.map(|none| view! { <p class="pp-wk-note" dir="auto">{none}</p> })}
        {no_refs.then(|| view! {
            <p class="pp-wk-note" dir="auto">{t.s("rr-nb-no-refs", "OpenAlex holds no references for this paper, so the list rests on its text similarity alone.")}</p>
        })}
        <p class="pp-wk-note" dir="auto">
            {t.with("rr-nb-read", "OpenAlex, read {{day}}", &[("day", &read_day)]).into_owned()}
            {found}
            {reason}
        </p>
    })
}
