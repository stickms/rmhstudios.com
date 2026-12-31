//! /rmh-research/authors/:authorId/works (`places/WorksPlace.tsx`): one researcher's papers, most cited or newest.

use serde::Deserialize;

use super::place::{Face, Place, State, place};
use super::types::Work;
use super::{Sheet, frame, home, kit, words};
use crate::address::{Address, href};
use crate::calc::research::{author_href, ids, paper_href};
use crate::pages::{Answers, Drawn, Head, drawn};

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct List {
    total: i64,
    per_page: i64,
    results: Vec<Work>,
    mode: String,
}

#[derive(Deserialize)]
struct Who {
    researcher: Name,
}

#[derive(Deserialize)]
struct Name {
    name: String,
}

fn read(address: &Address) -> (bool, i64) {
    let newest = address.query("sort") == Some("newest");
    let page = address.query("page").and_then(|p| p.parse().ok()).filter(|p| (2..=50).contains(p));
    (newest, page.unwrap_or(1))
}

pub fn asks(address: &Address) -> Vec<String> {
    let id = address.param("authorId");
    let (newest, page) = read(address);
    let sort = if newest { "newest" } else { "cited" };
    vec![
        href("/api/research/researcher", &[("id", Some(id))]),
        href(
            "/api/research/researcher/works",
            &[("id", Some(id)), ("page", Some(&page.to_string())), ("sort", Some(sort))],
        ),
    ]
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = words();
    let id = address.param("authorId");
    let (newest, page) = read(address);
    let record = author_href(id);
    let path = [&record, "/works"].concat();
    let at = |newest: bool, p: i64| {
        let page = (p > 1).then(|| p.to_string());
        href(&path, &[("sort", newest.then_some("newest")), ("page", page.as_deref())])
    };
    let name = answers.found::<Who>(0).map(|w| w.researcher.name).unwrap_or_default();
    let title = if name.is_empty() {
        t.s("pp-pl-works", "Papers").to_owned()
    } else {
        t.with("pp-pl-works-by", "Papers by {{name}}", &[("name", &name)]).into_owned()
    };
    let data: Option<List> = answers.found(1);
    let (per_page, total, top) =
        data.as_ref().map_or((20, 0, false), |d| (d.per_page.max(1), d.total, d.mode == "top"));
    let pages = if data.is_some() && !top { ((total + per_page - 1) / per_page).clamp(1, 50) } else { 1 };
    let range = |p: i64| {
        let (from, to) = ((p - 1) * per_page + 1, p * per_page);
        let to = if data.is_some() { to.min(total) } else { to };
        t.with("pp-pl-works-range", "Papers {{from}} to {{to}}", &[("from", &kit::fig(from)), ("to", &kit::fig(to))])
            .into_owned()
    };
    let papers: Vec<Face> = data
        .iter()
        .flat_map(|d| &d.results)
        .filter_map(|work| {
            let to = paper_href(&work.id, work.locations.landing_url.as_deref())?;
            // A paper with no work address leaves only for its landing page.
            (ids::is_work_address(&work.id) || to.starts_with("http")).then_some(())?;
            let title = match work.title.trim() {
                "" => t.s("rr-untitled", "Untitled").to_owned(),
                title => title.to_owned(),
            };
            Some(Face {
                href: to,
                title,
                kind: t.s("rr-kind-paper", "Paper").to_owned(),
                meta: home::byline(t, work),
                note: work.field.as_ref().map(|f| kit::field_name(t, f.id, &f.name)).unwrap_or_default(),
                current: false,
                role: "leaf",
            })
        })
        .collect();
    let (line, state) = if data.is_none() {
        (
            String::new(),
            State::Failed(t.s("pp-rs-works-failed", "The index did not answer, so the works are missing.").to_owned()),
        )
    } else if papers.is_empty() {
        (
            String::new(),
            State::Empty(t.s("pp-rs-works-none", "The index lists no works for this researcher.").to_owned()),
        )
    } else {
        let mut sheets: Vec<Face> = [(false, t.s("rr-sr-cited", "Most cited")), (true, t.s("rr-sr-newest", "Newest"))]
            .into_iter()
            .map(|(order, title)| Face {
                href: at(order, 1),
                title: title.to_owned(),
                kind: t.s("pp-sr-sort", "Sort").to_owned(),
                current: order == newest,
                role: "choice",
                ..Face::default()
            })
            .collect();
        sheets.extend(papers);
        let line = if top {
            t.s("pp-pl-works-top", "The ten most cited papers").to_owned()
        } else if total > 0 {
            t.with("pp-pl-works-count", "{{n}} papers", &[("n", &kit::fig(total))]).into_owned()
        } else {
            String::new()
        };
        (line, State::Ready(sheets))
    };
    let researcher = if name.is_empty() { t.s("pp-rs-kind", "Researcher").to_owned() } else { name };
    let prev = (page > 1).then(|| (at(newest, page - 1), range(page - 1)));
    let next = (data.is_some() && page < pages).then(|| (at(newest, page + 1), range(page + 1)));
    let head = Head {
        title: "A researcher's papers | RMH Research".to_owned(),
        description: "The papers of one researcher, most cited first.".to_owned(),
        path,
        noindex: true,
        ..Head::default()
    };
    let sheets = place(
        Place {
            title: title.clone(),
            kind: String::new(),
            label: title,
            line,
            state,
            back: vec![
                (record, researcher),
                ("/rmh-research/authors".to_owned(), t.s("pp-rg-title", "Researchers").to_owned()),
                ("/rmh-research".to_owned(), t.s("lk-crumb-home", "RMH Research").to_owned()),
            ],
            prev,
            next,
        },
        (),
    );
    drawn(frame(Sheet::new("works"), sheets)).map(|d| d.with_head(head))
}
