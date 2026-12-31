//! The notices on a member's kept papers (`LibraryNotices.tsx`), a part the library asks for once it has drawn. Each
//! paper with one is also named for the browser to mark on its row (`data-rr-flag`).

use leptos::prelude::*;
use serde::Deserialize;

use super::{kit, words};
use crate::address::Address;
use crate::calc::research::paper_href;
use crate::i18n::T;
use crate::pages::{Answers, Drawn, drawn};
use crate::viewer::use_user;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Notices {
    items: Vec<Paper>,
    with_doi: i64,
    asked: i64,
    resolved: i64,
    capped: bool,
    status: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Paper {
    work_id: String,
    title: String,
    group: Option<String>,
    notices: Vec<Notice>,
}

#[derive(Deserialize)]
struct Notice {
    kind: String,
    #[serde(default)]
    label: String,
}

pub fn asks(_: &Address) -> Vec<String> {
    vec!["/api/research/library/notices".to_owned()]
}

/// The group a kind of notice falls in (`groupOf`).
fn group(kind: &str) -> &'static str {
    match kind {
        "retraction" | "partial-retraction" | "withdrawal" | "removal" => "withdrawn",
        "expression-of-concern" => "concern",
        "correction" | "erratum" | "addendum" => "corrected",
        _ => "other",
    }
}

/// The word of the latest notice of the most severe group, or of the latest one.
fn lead(t: T, paper: &Paper) -> Option<String> {
    let severe = paper.group.as_deref().and_then(|g| paper.notices.iter().rev().find(|n| group(&n.kind) == g));
    let notice = severe.or_else(|| paper.notices.last())?;
    let word = match notice.kind.as_str() {
        "retraction" => t.s("rr-nc-kind-retraction", "Retraction"),
        "partial-retraction" => t.s("rr-nc-kind-partial", "Partial retraction"),
        "withdrawal" => t.s("rr-nc-kind-withdrawal", "Withdrawal"),
        "removal" => t.s("rr-nc-kind-removal", "Removal"),
        "expression-of-concern" => t.s("rr-nc-kind-concern", "Expression of concern"),
        "correction" => t.s("rr-nc-kind-correction", "Correction"),
        "erratum" => t.s("rr-nc-kind-erratum", "Erratum"),
        "addendum" => t.s("rr-nc-kind-addendum", "Addendum"),
        "reinstatement" => t.s("rr-nc-kind-reinstatement", "Reinstatement"),
        "new-version" => t.s("rr-nc-kind-new-version", "New version"),
        _ if !notice.label.is_empty() => return Some(notice.label.clone()),
        _ => t.s("rr-nc-kind-other", "Notice"),
    };
    Some(word.to_owned())
}

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    use_user()?;
    let t = words();
    let down = || {
        view! {
            <p class="pp-lib-note" role="status" dir="auto">
                {t.s("rr-lbn-down", "Crossref did not answer, so notices were not checked.")}
            </p>
        }
    };
    let Some(data) = answers.found::<Notices>(0) else { return drawn(down()) };
    let list = (!data.items.is_empty()).then(|| {
        let notices = data
            .items
            .iter()
            .filter_map(|paper| {
                let word = lead(t, paper)?;
                let flag = word.clone();
                let withdrawn = paper.group.as_deref() == Some("withdrawn");
                let to = paper_href(&paper.work_id, None);
                let title = view! { <bdi dir="auto">{paper.title.clone()}</bdi> };
                let name = match to.clone() {
                    Some(to) => view! { <a class="pp-lib-link" href=to>{title}</a> }.into_any(),
                    None => view! { <span class="pp-lib-link">{title}</span> }.into_any(),
                };
                Some(view! {
                    <div class="pp-notice" data-tone=if withdrawn { "stamp" } else { "ink" } role="note">
                        <div
                            class="pp-notice-stamp"
                            data-rr-flag=flag
                            data-href=to
                        >
                            {kit::stamp(withdrawn, word)}
                        </div>
                        <p>{name}</p>
                    </div>
                })
            })
            .collect_view();
        kit::part(
            t.s("pp-lib-notices", "Notices"),
            "",
            false,
            view! {
                {notices}
                <p class="pp-lib-note">{t.s("rr-lbn-source", "From Crossref, which carries Retraction Watch records.")}</p>
            },
        )
    });
    let basis = if data.status == "down" {
        Some(down().into_any())
    } else {
        (data.with_doi > 0).then(|| {
            let mut said = if data.capped {
                t.with(
                    "rr-lbn-checked-capped",
                    "Checked for notices: the {{checked}} most recently touched of your {{withDoi}} saved papers that have a DOI.",
                    &[("checked", &kit::fig(data.asked)), ("withDoi", &kit::fig(data.with_doi))],
                )
            } else {
                t.with(
                    "rr-lbn-checked",
                    "Checked {{checked}} of your {{withDoi}} saved papers that have a DOI.",
                    &[("checked", &kit::fig(data.resolved)), ("withDoi", &kit::fig(data.with_doi))],
                )
            }
            .into_owned();
            if data.status == "partial" {
                said.push(' ');
                said.push_str(&t.with("rr-lbn-partial", "Crossref answered for {{resolved}} of {{asked}}.", &[
                    ("resolved", &kit::fig(data.resolved)),
                    ("asked", &kit::fig(data.asked)),
                ]));
            }
            view! { <p class="pp-lib-note" dir="auto">{said}</p> }.into_any()
        })
    };
    drawn(view! { {list} {basis} })
}
