//! /rmh-research/reports (`places/ReportsPlace.tsx`): the reports as a list, and the contents a long report has
//! (`ReportContents.tsx`).

use leptos::prelude::*;

use super::place::{Face, Place, State, place};
use super::{Sheet, frame, kit, words};
use crate::address::Address;
use crate::pages::{Answers, Drawn, drawn};

/// The placard's act: down to the contents part.
pub fn contents_act() -> AnyView {
    let t = words();
    kit::act("#contents".to_owned(), t.s("pp-contents", "Contents"), false)
}

/// The report's own parts, each a link to it: `(id, label)`.
pub fn contents(items: &[(&'static str, &'static str)]) -> AnyView {
    let t = words();
    let rows = items
        .iter()
        .enumerate()
        .map(|(i, (id, label))| {
            view! {
                <li>
                    <span class="pp-row-n">{kit::fig(i as i64 + 1)}</span>
                    <div>{kit::act(["#", id].concat(), *label, false)}</div>
                </li>
            }
        })
        .collect_view();
    kit::part(
        t.s("pp-contents", "Contents"),
        "contents",
        true,
        view! { <ol class="pp-rows pp-rows--numbered">{rows}</ol> },
    )
}

pub fn draw(_: &Address, _: &Answers) -> Option<Drawn> {
    let t = words();
    let title = t.s("pp-nav-reports", "Reports");
    let leaf = |href: &str, kind: &str, title: &str| Face {
        href: href.to_owned(),
        kind: kind.to_owned(),
        title: title.to_owned(),
        role: "leaf",
        ..Face::default()
    };
    let report = t.s("rr-silo-kind-report", "Report");
    let way = |href: &str, title: &str| (href.to_owned(), title.to_owned());
    let list = vec![
        leaf("/rmh-research/psychology", report, t.s("rr-nav-psychology", "Psychology")),
        leaf("/rmh-research/reports/feature-leak", report, t.s("rr-foot-leak", "The feature leak")),
        leaf("/rmh-research/reports/optimization", report, t.s("rr-foot-speed", "Speed and optimization")),
        leaf(
            "/rmh-research/sources",
            t.s("rr-foot-sources", "Sources"),
            t.s("pp-foot-sources-credits", "Sources and credits"),
        ),
    ];
    drawn(frame(
        Sheet::new("reports"),
        place(
            Place {
                title: title.to_owned(),
                kind: String::new(),
                label: title.to_owned(),
                line: t.s("pp-pl-reports-line", "Three reports, and the sources they stand on").to_owned(),
                state: State::Ready(list),
                back: vec![way("/rmh-research", t.s("lk-crumb-home", "RMH Research"))],
                prev: Some(way("/rmh-research/authors", t.s("pp-nav-register", "Researchers"))),
                next: Some(way("/rmh-research/read", t.s("pp-nav-reader", "Free to read"))),
            },
            (),
        ),
    ))
}
