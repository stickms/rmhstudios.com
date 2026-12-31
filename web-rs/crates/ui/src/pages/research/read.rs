//! /rmh-research/read, "Free to read" (`places/ReadPlace.tsx`, `read-place.ts`): a sheet that opens a PDF of one's own,
//! then the pulse's papers that the site's reader can open. `?own=1`, the reader for a file from the device, is
//! React's, and so is the reader of a paper (`/rmh-research/read/$paperId`): pdf.js, the highlights and the key
//! passages are drawn by one program there.

use serde::Deserialize;

use super::place::{Face, Place, State, place};
use super::types::Work;
use super::{Sheet, frame, kit, words};
use crate::address::Address;
use crate::calc::research::reader_href;
use crate::layout::early;
use crate::pages::{Answers, Drawn, drawn};

/// As many as a place of the wall holds, less the sheet that opens a file.
const HELD: usize = 39;

#[derive(Deserialize, Default)]
#[serde(default)]
struct Pulse {
    results: Vec<Work>,
    mode: String,
}

pub fn asks(_: &Address) -> Vec<String> {
    vec!["/api/research/pulse".to_owned()]
}

pub fn draw(at: &Address, answers: &Answers) -> Option<Drawn> {
    if matches!(at.query("own"), Some("1" | "\"1\"")) {
        return None;
    }
    let t = words();
    let waiting = early();
    let pulse: Pulse = if waiting { Pulse::default() } else { answers.found(0)? };
    let title = t.s("pp-nav-reader", "Free to read");
    let top = pulse.mode == "top";
    let mut seen: Vec<&str> = Vec::new();
    let papers: Vec<Face> = pulse
        .results
        .iter()
        .filter(|_| !top)
        .filter(|work| work.locations.readable)
        .filter_map(|work| {
            let to = reader_href(&work.id)?;
            (!seen.contains(&work.id.as_str())).then_some(())?;
            seen.push(&work.id);
            Some(Face {
                href: to,
                title: match work.title.trim() {
                    "" => t.s("rr-untitled", "Untitled").to_owned(),
                    title => title.to_owned(),
                },
                kind: t.s("rr-kind-paper", "Paper").to_owned(),
                meta: super::home::byline(t, work),
                note: work.field.as_ref().map(|f| kit::field_name(t, f.id, &f.name)).unwrap_or_default(),
                role: "leaf",
                ..Face::default()
            })
        })
        .take(HELD)
        .collect();
    let own = Face {
        href: "/rmh-research/read?own=1".to_owned(),
        title: t.s("rr-rd-local-title", "Read a PDF you have").to_owned(),
        kind: t.s("pp-rd-kind-reader", "Reader").to_owned(),
        role: "leaf",
        ..Face::default()
    };
    let state = if waiting { State::Loading } else { State::Ready(std::iter::once(own).chain(papers).collect()) };
    let failed = top.then(|| {
        let sentence = t.s("pp-fu-failed", "The index did not answer.");
        kit::part(t.s("pp-lib-papers", "Papers"), "", false, kit::failed(sentence))
    });
    let body = place(
        Place {
            title: title.to_owned(),
            kind: String::new(),
            label: title.to_owned(),
            line: t.s("pp-silo-line-reader", "Papers you can read here").to_owned(),
            state,
            back: vec![("/rmh-research".to_owned(), t.s("lk-crumb-home", "RMH Research").to_owned())],
            prev: Some(("/rmh-research/reports".to_owned(), t.s("pp-nav-reports", "Reports").to_owned())),
            next: Some(("/rmh-research/library".to_owned(), t.s("rr-nav-library", "Library").to_owned())),
        },
        failed,
    );
    drawn(frame(Sheet::new("reader"), body))
}
