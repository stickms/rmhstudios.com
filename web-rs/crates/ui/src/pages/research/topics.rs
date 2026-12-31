//! /rmh-research/topics (`TopicsPage.tsx`, `places/TopicPlace.tsx`, `Watches.tsx`): the form that turns words into
//! picks, the papers on the picks as a list, and a member's weekly watches.

use leptos::prelude::*;
use serde::Deserialize;

use super::fields::next_midnight;
use super::place::{Face, Place, State, place};
use super::types::Work;
use super::{Sheet, frame, home, kit, words};
use crate::address::{Address, href};
use crate::calc::research::{ids, paper_href};
use crate::i18n::T;
use crate::pages::{Answers, Drawn, Head, drawn};
use crate::viewer::use_user;

const PATH: &str = "/rmh-research/topics";
const EXAMPLES: [&str; 3] = ["medieval trade", "constitutional review", "quantum error correction"];
/// `COSCI_MEMBER_CREDITS_PER_DAY`.
const MEMBER_LISTS: i64 = 30;

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct Pick {
    kind: String,
    id: String,
    name: String,
    works: i64,
    alias: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Matches {
    exact: Vec<Pick>,
    nearest: Vec<Pick>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Row {
    work: Work,
    saved: bool,
    cites_saved: i64,
}

#[derive(Deserialize)]
struct Narrow {
    drop: Pick,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct List {
    total: Option<i64>,
    rows: Vec<Row>,
    narrow: Option<Narrow>,
    status: String,
    until: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Topic {
    query: Option<String>,
    matches: Option<Matches>,
    picks: Vec<Pick>,
    missing: Vec<String>,
    list: Option<List>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Watch {
    id: String,
    picks: String,
    names: Vec<Pick>,
    email: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Watches {
    watches: Vec<Watch>,
    limit: Option<i64>,
}

/// The address's words, picks, order and page (`parseTopicSearch`).
#[derive(Default)]
struct Asked {
    q: Option<String>,
    pick: Option<String>,
    newest: bool,
    page: i64,
}

fn a_pick(part: &str) -> bool {
    let topic =
        part.strip_prefix('T').is_some_and(|d| (1..=6).contains(&d.len()) && d.bytes().all(|b| b.is_ascii_digit()));
    let keyword = (2..=80).contains(&part.len())
        && part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    topic || keyword
}

fn read(address: &Address) -> Asked {
    let q = address.query("q").map(|q| q.chars().take(120).collect::<String>().trim().to_owned());
    let pick = address.query("pick").filter(|p| p.split(',').count() <= 3 && p.split(',').all(a_pick));
    Asked {
        q: q.filter(|q| !q.is_empty()),
        pick: pick.map(str::to_owned),
        newest: address.query("order") == Some("newest"),
        page: address.query("page").and_then(|p| p.parse().ok()).filter(|p| (2..=4).contains(p)).unwrap_or(1),
    }
}

pub fn asks(address: &Address) -> Vec<String> {
    let asked = read(address);
    if asked.q.is_none() && asked.pick.is_none() {
        return Vec::new();
    }
    let order = if asked.newest { "newest" } else { "cited" };
    vec![href(
        "/api/research/topic",
        &[
            ("q", asked.q.as_deref()),
            ("pick", asked.pick.as_deref()),
            ("order", Some(order)),
            ("page", Some(&asked.page.to_string())),
        ],
    )]
}

pub fn member_asks(_: &Address) -> Vec<String> {
    vec!["/api/research/watches".to_owned()]
}

fn sign_in(address: &Address) -> String {
    href("/login", &[("callbackURL", Some(&address.whole()))])
}

fn kind_name(t: T, kind: &str) -> &'static str {
    if kind == "keyword" { t.s("rr-tp-keyword", "Keyword") } else { t.s("rr-tp-topic", "Topic") }
}

fn notice(sentence: &'static str, act: AnyView) -> AnyView {
    kit::notice(None, false, view! { <p dir="auto">{sentence}</p>{act} })
}

fn signed_out(t: T, address: &Address) -> AnyView {
    let fields = kit::act("/rmh-research/fields".to_owned(), t.s("rr-nav-fields", "Fields"), true);
    let enter = kit::act(sign_in(address), t.s("rr-sign-in", "Sign in"), false);
    view! {
        {kit::part(t.s("rr-nav-fields", "Fields"), "", false, notice(t.s("pp-pl-topics-by-field", "Every field lists its busiest topics. Pick a field, then a topic, to read its papers."), fields))}
        {kit::part(t.s("pp-tp-members", "Members"), "", false, notice(t.s("pp-tp-signed-out", "Sign in to list the papers OpenAlex files under a topic."), enter))}
    }
    .into_any()
}

/// The words' form: a plain GET, so it works with no script.
fn find(t: T, q: Option<&str>) -> impl IntoView + use<> {
    view! {
        <form class="pp-tp-find" role="search" action=PATH method="get">
            <div class="pp-field">
                <label class="pp-field-label" for="pp-tp-q">{t.s("rr-tp-find-label", "Words for a topic")}</label>
                <input
                    type="search"
                    id="pp-tp-q"
                    class="pp-field-input"
                    name="q"
                    value=q.unwrap_or_default().to_owned()
                    placeholder=t.s("rr-tp-find-hint", "judicial review, medieval trade, protein folding")
                    minlength="2"
                    maxlength="120"
                />
            </div>
            <button type="submit" class="pp-act">{t.s("rr-tp-find-go", "Find topics")}</button>
        </form>
    }
}

fn matches(t: T, data: &Topic, m: &Matches) -> AnyView {
    let rows = |list: &[Pick]| {
        let rows = list
            .iter()
            .map(|x| {
                let works = t.with("rr-tp-works", "{{n}} papers", &[("n", &kit::fig(x.works))]).into_owned();
                let also = x
                    .alias
                    .as_ref()
                    .map(|a| t.with("rr-tp-also", "also called {{alias}}", &[("alias", a)]).into_owned());
                view! {
                    <li class="pp-tp-match">
                        <label class="pp-check">
                            <input type="checkbox" class="pp-check-input" value=x.id.clone() />
                            <span class="pp-check-box" aria-hidden="true"></span>
                            <span class="pp-check-text">
                                <span class="pp-data">{kind_name(t, &x.kind)}</span>" "<bdi dir="auto">{x.name.clone()}</bdi>
                            </span>
                            <span class="pp-check-count">{works}</span>
                        </label>
                        {also.map(|also| view! { <p class="pp-note pp-tp-alias">{also}</p> })}
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="pp-tp-matches">{rows}</ul> }
    };
    let exact = if m.exact.is_empty() {
        let search = href("/rmh-research/search", &[("q", Some(data.query.as_deref().unwrap_or_default()))]);
        view! {
            <p class="pp-note" dir="auto">
                {t.s("rr-tp-no-exact", "OpenAlex has no keyword or topic named with all of these words.")}" "{kit::act(search, t.s("rr-tp-search-instead", "Search the open indexes instead"), false)}
            </p>
        }
        .into_any()
    } else {
        view! {
            <fieldset class="pp-tp-set">
                <legend class="pp-tp-legend">{t.s("rr-tp-exact-h", "Named with your words")}</legend>
                {rows(&m.exact)}
            </fieldset>
        }
        .into_any()
    };
    let near = (!m.nearest.is_empty()).then(|| {
        view! {
            <fieldset class="pp-tp-set">
                <legend class="pp-tp-legend">{t.s("pp-tp-near-h", "Near matches")}</legend>
                {rows(&m.nearest)}
            </fieldset>
        }
    });
    let acts = (!m.exact.is_empty() || !m.nearest.is_empty()).then(|| {
        view! {
            <div class="pp-tp-acts">
                <button type="submit" class="pp-act" data-primary="" disabled aria-disabled="true">{t.s("pp-tp-list", "List the papers")}</button>
                <p class="pp-note" dir="auto">{t.s("pp-tp-pick-note", "Up to three. A paper must carry each one.")}</p>
            </div>
        }
    });
    view! {
        <form class="pp-tp-choose" action=PATH method="get" data-rr-picks=data.query.clone().unwrap_or_default()>
            {exact}
            {near}
            {acts}
        </form>
    }
    .into_any()
}

/// A member's watches as rows (`WatchList`).
fn watch_rows(t: T, data: &Watches) -> AnyView {
    if data.watches.is_empty() {
        return kit::empty(t.s("pp-wt-empty", "Nothing watched yet. List the papers on a topic, then choose Watch weekly to have the new ones emailed once a week."), None);
    }
    let rows = data
        .watches
        .iter()
        .map(|w| {
            let names = w
                .names
                .iter()
                .enumerate()
                .map(|(i, p)| view! {
                    <span>
                        {(i > 0).then_some(" + ")}
                        <span class="pp-data">{kind_name(t, &p.kind)}</span>" "<bdi dir="auto">{p.name.clone()}</bdi>
                    </span>
                })
                .collect_view();
            let open = href(PATH, &[("pick", Some(&w.picks)), ("order", Some("newest"))]);
            let (state, toggle, said) = if w.email {
                (t.s("rr-wt-state-on", "By email each week"), t.s("rr-wt-pause", "Pause the email"), t.s("rr-wt-paused", "Its email is paused."))
            } else {
                (t.s("rr-wt-state-off", "Email paused"), t.s("rr-wt-resume", "Resume the email"), t.s("rr-wt-resumed", "Its email is on again."))
            };
            view! {
                <li>
                    <div>
                        <p class="pp-paper-title">{names}</p>
                        <p class="pp-row-typed" dir="auto">{state}</p>
                        <div class="pp-row-end">
                            {kit::act(open, t.s("pp-wt-open", "Open"), false)}
                            <button type="button" class="pp-act" data-rr-watch-email=w.id.clone() data-on=(!w.email).to_string() data-said=said>
                                {toggle}
                            </button>
                            <button type="button" class="pp-act" data-tone="stamp" data-rr-watch-remove=w.id.clone()>
                                {t.s("pp-wt-remove", "Remove")}
                            </button>
                        </div>
                    </div>
                </li>
            }
        })
        .collect_view();
    view! { <ul class="pp-rows" aria-label=t.s("pp-wt-list", "Your watches")>{rows}</ul> }.into_any()
}

/// The list and its live region, which the script fills again from `/api/rs/research-watches`.
fn watches(t: T, data: Option<Watches>) -> AnyView {
    view! {
        <div data-rr-watches="" data-failed=t.s("rr-wt-failed", "That did not change. Try again.")>
            <div data-rr-watches-body="">{data.map(|d| watch_rows(t, &d))}</div>
            <span class="pp-vh" aria-live="polite"></span>
        </div>
    }
    .into_any()
}

/// "Watch weekly" beside a list of papers.
fn control(t: T, key: &str, data: Option<&Watches>) -> AnyView {
    let watch = data.and_then(|d| d.watches.iter().find(|w| w.picks == key));
    let on = watch.is_some_and(|w| w.email);
    let limit = data.and_then(|d| d.limit).unwrap_or(10);
    let full = watch.is_none() && data.is_some_and(|d| d.watches.len() as i64 >= limit);
    let note = if on {
        t.s("pp-wt-on-note", "Its new papers come by email once a week.").to_owned()
    } else if full {
        t.with("rr-wt-full", "You watch {{n}} already. Stop one to watch this.", &[("n", &kit::fig(limit))])
            .into_owned()
    } else if watch.is_some() {
        t.s("rr-wt-paused-note", "Watched, with its email paused. Press to have it emailed again.").to_owned()
    } else {
        t.s("rr-wt-off-note", "Have the papers new to these picks emailed to you once a week.").to_owned()
    };
    view! {
        <div class="pp-watch" data-rr-watch=key.to_owned() data-id=watch.map(|w| w.id.clone())>
            <label class="pp-check">
                <input
                    type="checkbox"
                    class="pp-check-input"
                    checked=on
                    disabled=full
                    aria-describedby="pp-watch-note"
                />
                <span class="pp-check-box" aria-hidden="true"></span>
                <span class="pp-check-text">{t.s("rr-wt-watch", "Watch weekly")}</span>
            </label>
            <p id="pp-watch-note" class="pp-note" dir="auto">{note}</p>
        </div>
    }
    .into_any()
}

pub fn watches_part(_: &Address, answers: &Answers) -> Option<Drawn> {
    drawn(watch_rows(words(), &answers.found::<Watches>(0)?))
}

pub fn watch_part(address: &Address, answers: &Answers) -> Option<Drawn> {
    let data = answers.found::<Watches>(0)?;
    drawn(control(words(), address.query("key").unwrap_or_default(), Some(&data)))
}

fn form(t: T, address: &Address, asked: &Asked, answers: &Answers) -> AnyView {
    let placard = kit::record(kit::Record {
        kind: t.s("pp-tp-kind", "Topics").to_owned(),
        title: t.s("rr-tp-h", "Papers on a topic").to_owned(),
        ..kit::Record::default()
    });
    if use_user().is_none() {
        return kit::body((placard, signed_out(t, address)));
    }
    let examples = asked.q.is_none().then(|| {
        let links = EXAMPLES.map(|q| kit::act(href(PATH, &[("q", Some(q))]), q, false)).collect_view();
        view! { <div class="pp-tp-examples"><span class="pp-data">{t.s("rr-tp-examples", "For example")}</span>{links}</div> }
    });
    let words_part =
        kit::part(t.s("pp-tp-words", "Words"), "words", false, view! { {find(t, asked.q.as_deref())}{examples} });
    let rest = if asked.q.is_none() {
        let data: Option<Watches> = answers.found(0);
        kit::part(t.s("pp-tp-watches", "Your watches"), "watches", true, watches(t, data))
    } else {
        match answers.found::<Topic>(0) {
            None => kit::part(
                t.s("pp-tp-topics", "Topics"),
                "",
                false,
                kit::failed(t.s("pp-tp-failed", "OpenAlex did not answer, so the topics are missing.")),
            ),
            Some(data) => {
                let missing = (!data.missing.is_empty()).then(|| {
                    let ids = data.missing.join(", ");
                    let sentence = t
                        .with("rr-tp-missing", "OpenAlex holds no keyword or topic {{ids}}.", &[("ids", &ids)])
                        .into_owned();
                    let line = view! { <p class="pp-note" role="status" dir="auto">{sentence}</p> };
                    kit::part(t.s("pp-tp-missing-label", "Not found"), "", false, line)
                });
                let found = data
                    .matches
                    .as_ref()
                    .map(|m| kit::part(t.s("pp-tp-topics", "Topics"), "topics", false, matches(t, &data, m)));
                view! { {missing}{found} }.into_any()
            }
        }
    };
    kit::body((placard, words_part, rest))
}

fn at(pick: &str, newest: bool, page: i64) -> String {
    let page = (page > 1).then(|| page.to_string());
    href(PATH, &[("pick", Some(pick)), ("order", newest.then_some("newest")), ("page", page.as_deref())])
}

/// The papers carrying every pick, as a list.
fn list(t: T, address: &Address, asked: &Asked, pick: &str, answers: &Answers) -> AnyView {
    let member = use_user().is_some();
    let data: Option<Topic> = answers.found(0);
    let topics = t.s("rr-wk-topics", "Topics");
    let sheet = |title: String, state: State, line: String, prev, next| Place {
        title,
        kind: t.s("pp-tp-kind", "Topics").to_owned(),
        label: t.s("pp-tp-papers", "Papers").to_owned(),
        line,
        state,
        back: vec![
            ("/rmh-research/fields".to_owned(), t.s("rr-nav-fields", "Fields").to_owned()),
            ("/rmh-research".to_owned(), t.s("lk-crumb-home", "RMH Research").to_owned()),
        ],
        prev,
        next,
    };
    if !member {
        // A reader with no session is sent to the search for the picks' names, by the script.
        let named = data.as_ref().map(|d| d.picks.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(" "));
        if let Some(named) = named.filter(|n| !n.is_empty()) {
            let to = href("/rmh-research/search", &[("q", Some(&named)), ("sort", Some("cited"))]);
            let act = kit::act(to.clone(), named.clone(), false);
            let waiting = sheet(topics.to_owned(), State::Loading, String::new(), None, None);
            return view! { <div data-rr-to=to></div>{place(waiting, view! { <noscript>{act}</noscript> })} }
                .into_any();
        }
        let face = Face {
            href: sign_in(address),
            title: t.s("pp-tp-signed-out", "Sign in to list the papers OpenAlex files under a topic.").to_owned(),
            kind: topics.to_owned(),
            role: "leaf",
            ..Face::default()
        };
        return place(sheet(topics.to_owned(), State::Ready(vec![face]), String::new(), None, None), ());
    }
    let Some(data) = data else {
        let state =
            State::Failed(t.s("pp-tp-failed", "OpenAlex did not answer, so the topics are missing.").to_owned());
        return place(sheet(topics.to_owned(), state, String::new(), None, None), ());
    };
    let names: Vec<&str> = data.picks.iter().map(|p| p.name.trim()).filter(|n| !n.is_empty()).collect();
    let title = if names.is_empty() { topics.to_owned() } else { names.join(" + ") };
    let listed = data.list.as_ref();
    let empty = match listed {
        None if !data.missing.is_empty() => {
            let ids = data.missing.join(", ");
            Some(t.with("rr-tp-missing", "OpenAlex holds no keyword or topic {{ids}}.", &[("ids", &ids)]).into_owned())
        }
        None => Some(t.s("pp-tp-none", "No papers carry every pick.").to_owned()),
        Some(l) if l.status != "ok" => {
            let until = l.until.clone().unwrap_or_else(next_midnight);
            let time = "\u{e000}";
            Some(
                match l.status.as_str() {
                    "shut" => t.with(
                        "rr-nb-shut",
                        "The site's OpenAlex allowance for today is low, so lists wait until {{time}}.",
                        &[("time", &time)],
                    ),
                    "lane-spent" => t.with(
                        "rr-nb-lane-spent",
                        "Today's share of OpenAlex lists for these tools is spent. It resets at {{time}}.",
                        &[("time", &time)],
                    ),
                    _ => t.with(
                        "rr-nb-member-spent",
                        "You have used today's {{n}} OpenAlex lists. They reset at {{time}}.",
                        &[("n", &kit::fig(MEMBER_LISTS)), ("time", &time)],
                    ),
                }
                // The place's sentence is plain words: the time is written in UTC, which it says.
                .replace('\u{e000}', &[until.get(11..16).unwrap_or_default(), " UTC"].concat()),
            )
        }
        Some(l) if l.rows.is_empty() => Some(t.s("pp-tp-none", "No papers carry every pick.").to_owned()),
        Some(_) => None,
    };
    let key = {
        let mut ids: Vec<&str> = data.picks.iter().map(|p| p.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        ids.join(",")
    };
    let extra = {
        let watched: Option<Watches> = answers.found(1);
        let watching = (!key.is_empty()).then(|| {
            view! {
                <div
                    data-rr-watch-box=""
                    data-on-said=t.s("rr-wt-on-said", "Watched. New papers on these picks will come by email once a week.")
                    data-off-said=t.s("rr-wt-off-said", "No longer watched.")
                    data-failed=t.s("rr-wt-failed", "That did not change. Try again.")
                >
                    <div data-rr-watch-body="">{control(t, &key, watched.as_ref())}</div>
                    <span class="pp-vh" aria-live="polite"></span>
                </div>
            }
        });
        let narrow = listed.and_then(|l| Some((l, l.narrow.as_ref()?))).map(|(l, narrow)| {
            let without = data.picks.iter().filter(|p| p.id != narrow.drop.id).map(|p| p.id.as_str());
            let without = without.collect::<Vec<_>>().join(",");
            let without = if without.is_empty() { pick.to_owned() } else { without };
            let count = t
                .with("rr-tp-count", "{{n}} papers carry every pick.", &[("n", &kit::fig(l.total.unwrap_or(0)))])
                .into_owned();
            let drop = t.with("rr-tp-drop", "List without {{name}}", &[("name", &narrow.drop.name)]).into_owned();
            let act = kit::act(href(PATH, &[("pick", Some(&without))]), drop, false);
            kit::notice(None, false, view! { <p dir="auto">{count}" "{act}</p> })
        });
        kit::part(t.s("pp-tp-papers", "Papers"), "", false, view! { {watching}{narrow} })
    };
    if let Some(sentence) = empty {
        return place(sheet(title, State::Empty(sentence), String::new(), None, None), extra);
    }
    let Some(l) = listed else { return ().into_any() };
    let mut sheets: Vec<Face> =
        [(false, t.s("rr-tp-order-cited", "Most cited")), (true, t.s("rr-tp-order-newest", "Newest"))]
            .into_iter()
            .map(|(newest, title)| Face {
                href: at(pick, newest, 1),
                title: title.to_owned(),
                kind: t.s("pp-sr-sort", "Sort").to_owned(),
                current: newest == asked.newest,
                role: "choice",
                ..Face::default()
            })
            .collect();
    let mut seen: Vec<String> = Vec::new();
    for row in &l.rows {
        let w = &row.work;
        let Some(to) = paper_href(&w.id, w.locations.landing_url.as_deref()) else { continue };
        if !(ids::is_work_address(&w.id) || to.starts_with("http")) || seen.contains(&to) {
            continue;
        }
        seen.push(to.clone());
        let facts = [
            w.retracted.then(|| t.s("rr-row-retracted", "Retracted").to_owned()),
            Some(t.with("rr-xrow-cited", "cited by {{n}}", &[("n", &kit::fig(w.cited_by))]).into_owned()),
            w.locations.is_open_access.then(|| t.s("pp-open-access-line", "open access").to_owned()),
            row.saved.then(|| t.s("rr-tp-in-library", "In your library").to_owned()),
            (row.cites_saved > 0).then(|| {
                t.with("rr-tp-cites-saved", "Cites {{n}} of your saved papers", &[("n", &kit::fig(row.cites_saved))])
                    .into_owned()
            }),
        ];
        let title = match w.title.trim() {
            "" => t.s("rr-untitled", "Untitled").to_owned(),
            title => title.to_owned(),
        };
        sheets.push(Face {
            href: to,
            title,
            kind: t.s("rr-kind-paper", "Paper").to_owned(),
            meta: home::byline(t, w),
            note: facts.into_iter().flatten().collect::<Vec<_>>().join(" · "),
            current: false,
            role: "leaf",
        });
    }
    sheets.push(Face {
        href: PATH.to_owned(),
        title: topics.to_owned(),
        kind: t.s("rr-tp-topic", "Topic").to_owned(),
        role: "leaf",
        ..Face::default()
    });
    let total = l.total.unwrap_or(0);
    let pages = ((total + 24) / 25).min(4);
    let range = |p: i64| {
        let from = (p - 1) * 25 + 1;
        let to = l.total.unwrap_or(from).min(p * 25);
        t.with("pp-pl-topic-range", "Papers {{from}} to {{to}}", &[("from", &kit::fig(from)), ("to", &kit::fig(to))])
            .into_owned()
    };
    let line = t
        .with(
            "rr-tp-count",
            "{{n}} papers carry every pick.",
            &[("n", &kit::fig(l.total.unwrap_or(l.rows.len() as i64)))],
        )
        .into_owned();
    let page = asked.page;
    let prev = (page > 1).then(|| (at(pick, asked.newest, page - 1), range(page - 1)));
    let next = (page < pages).then(|| (at(pick, asked.newest, page + 1), range(page + 1)));
    place(sheet(title, State::Ready(sheets), line, prev, next), extra)
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = words();
    let asked = read(address);
    let page = match asked.pick.clone() {
        Some(pick) => list(t, address, &asked, &pick, answers),
        None => form(t, address, &asked, answers),
    };
    let head = Head {
        title: "Papers on a topic | RMH Research".to_owned(),
        description: "Find the papers OpenAlex files under a keyword or topic, in any field.".to_owned(),
        path: PATH.to_owned(),
        hidden: true,
        ..Head::default()
    };
    drawn(frame(Sheet::new("topic"), page)).map(|d| d.with_head(head))
}
