//! `/games/$id/guides/$guide/history`: the earlier versions of a guide, for its author and admins
//! (`GuideHistory.tsx`). A row is a link to `?rev=`; the comparison is drawn here, against the current text or the
//! next version (`&with=next`), by the same line diff. `browser/titles.rs` changes it in place and restores.
//!
//! React answers whoever may not read it, as it answers a guide that is not there.

use leptos::prelude::*;
use serde::Deserialize;

use super::super::games_member::Library;
use super::super::{Answers, Drawn, Head};
use super::shelved;
use crate::address::{Address, href, segment};
use crate::calc::toolbox::words::{Op, diff_lines, split_lines, summarise};
use crate::dates::{Day, Moment};
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::link::localized;

/// `GUIDE_DIFF_MAX_CHARS` and `GUIDE_DIFF_MAX_MIDDLE_LINES`.
const MOST_CHARS: usize = 200_000;
const MOST_LINES: usize = 2_500;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Guide {
    id: String,
    title: String,
    body: String,
    can_restore: bool,
}

#[derive(Deserialize)]
struct Revisions {
    revisions: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: String,
    note: Option<String>,
    created_at: String,
    delta: i64,
}

#[derive(Deserialize)]
struct Version {
    body: String,
}

fn base(address: &Address) -> String {
    ["/api/guides/", &segment(address.param("guideId"))].concat()
}

pub fn member_asks(address: &Address) -> Vec<String> {
    let (game, guide) = (segment(address.param("gameId")), segment(address.param("guideId")));
    vec![
        "/api/games/library".to_owned(),
        ["/api/games/guide-history/", &game, "/", &guide].concat(),
        [&base(address), "/revisions"].concat(),
    ]
}

/// The version chosen, and the one after it when that is what it is compared with.
pub fn then(address: &Address, answers: &Answers) -> Vec<String> {
    let (Some(list), Some(chosen)) = (answers.found::<Revisions>(2), address.query("rev")) else { return Vec::new() };
    let Some(at) = list.revisions.iter().position(|r| r.id == chosen) else { return Vec::new() };
    let one = |row: &Row| [&base(address), "/revisions/", &segment(&row.id)].concat();
    let newer = (address.query("with") == Some("next") && at > 0).then(|| list.revisions.get(at - 1)).flatten();
    list.revisions.get(at).into_iter().chain(newer).map(one).collect()
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let id = address.param("gameId");
    let member = answers.found::<Library>(0)?.member;
    let guide: Guide = answers.found(1)?;
    let list: Revisions = answers.found(2)?;
    let t = use_t("guide-history");
    let path = address.path.to_string();
    let title = t.with("page-title", "History of {{title}}", &[("title", &guide.title)]).into_owned();
    let chosen = address.query("rev").and_then(|id| list.revisions.iter().position(|r| r.id == id));
    let next = address.query("with") == Some("next");
    let body = match list.revisions.is_empty() {
        true => view! {
            <div class="tt-empty">
                <h2>{t.s("empty-title", "No earlier versions")}</h2>
                <p>{t.s("empty-body", "A version is kept each time the text of this guide changes.")}</p>
            </div>
        }
        .into_any(),
        false => {
            let rows = list
                .revisions
                .iter()
                .enumerate()
                .map(|(at, row)| {
                    let active = chosen == Some(at);
                    let to = href(&localized(&path), &[("rev", (!active).then_some(row.id.as_str()))]);
                    let when = Moment::read(&row.created_at).map(|at| at.day(Day::Medium));
                    let change = match row.delta {
                        n if n > 0 => format!("+{n}"),
                        n if n < 0 => format!("−{}", n.unsigned_abs()),
                        _ => "0".to_owned(),
                    };
                    let open = active.then(|| {
                        let before: Option<Version> = answers.found(3);
                        // Above the newest edit there is only the current text.
                        let after = match next && at > 0 {
                            true => answers.found::<Version>(4).map(|v| v.body),
                            false => Some(guide.body.clone()),
                        };
                        let mode = |with: Option<&str>, label: &'static str, on: bool| {
                            let to = href(&localized(&path), &[("rev", Some(row.id.as_str())), ("with", with)]);
                            view! { <a class="tt-btn" data-swap href=to aria-current=on.then_some("true")>{label}</a> }
                        };
                        view! {
                            <div class="tt-compare">
                                <div class="tt-row" role="group" aria-label=t.s("compare-label", "Compare with")>
                                    {mode(None, t.s("compare-current", "Against the current text"), !next)}
                                    {mode(Some("next"), t.s("compare-next", "Against the next version"), next)}
                                    {guide
                                        .can_restore
                                        .then(|| {
                                            view! {
                                                <button
                                                    type="button"
                                                    class="tt-btn tt-go tt-end"
                                                    data-restore=row.id.clone()
                                                    data-guide=guide.id.clone()
                                                    data-title=t.s("restore-confirm-title", "Restore this version?")
                                                    data-body=t
                                                        .s(
                                                            "restore-confirm-body",
                                                            "It becomes the current text. The text it replaces stays in the history.",
                                                        )
                                                >
                                                    {t.s("restore", "Restore this version")}
                                                </button>
                                            }
                                        })}
                                </div>
                                {diff(t, before.map(|v| v.body), after)}
                            </div>
                        }
                    });
                    view! {
                        <li>
                            <a class="tt-rev" data-swap href=to aria-current=active.then_some("true")>
                                <span>
                                    <b dir="auto">
                                        {row.note.clone().unwrap_or_else(|| t.s("no-note", "No note").to_owned())}
                                    </b>
                                    <time class="tt-note" datetime=row.created_at.clone() data-full>{when}</time>
                                </span>
                                <span class="tt-note">
                                    {t.with("size-change", "{{change}} characters", &[("change", &change)]).into_owned()}
                                </span>
                            </a>
                            {open}
                        </li>
                    }
                })
                .collect_view();
            view! {
                <p class="tt-note">
                    {t.s("intro", "Each row is an edit. Open one to see the text as it was before that edit.")}
                </p>
                <ul class="tt-revs">{rows}</ul>
            }
            .into_any()
        }
    };
    let view = view! {
        <section class="tt-pane" data-title=id.to_owned()>
            <a class="tt-up" href=localized(&["/games/", id, "/guides/", &guide.id].concat())>
                {icon(Icon::ArrowLeft, "tt-flip")} {use_t("games-hub").s("steam-back", "Back")}
            </a>
            <h1 class="tt-head" style=crate::layout::poster(&title) dir="auto">{title.clone()}</h1>
            <div
                data-zone="history"
                data-restored=t.s("restored", "Version restored")
                data-failed=t.s("restore-failed", "Could not restore that version")
                data-ok=t.s("restore", "Restore this version")
            >
                {body}
            </div>
        </section>
    }
    .into_any();
    // A private page: never indexed, and nothing of the guide in its head.
    let head = Head {
        title: "Guide history | RMH Studios".to_owned(),
        path,
        noindex: true,
        no_canonical: true,
        ..Head::default()
    };
    let view = shelved(address, member.as_ref(), id, "tt-page", view);
    Some(Drawn { view, head: Some(head), status: 200 })
}

/// A line of the comparison, or a run of unchanged ones left out.
#[derive(Debug, PartialEq)]
enum Entry {
    Line(Op, String),
    Gap(usize),
}

/// The lines that differ, two of those around them, and how many are left out (`collapseUnchanged`). None over the
/// size the browser gives up at.
fn compare(before: &str, after: &str) -> Option<(Vec<Entry>, usize, usize)> {
    if before.encode_utf16().count() > MOST_CHARS || after.encode_utf16().count() > MOST_CHARS {
        return None;
    }
    let (a, b) = (split_lines(before), split_lines(after));
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (mid_a, mid_b) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    if mid_a.len() + mid_b.len() > MOST_LINES {
        return None;
    }
    let middle = diff_lines(mid_a, mid_b, false, false);
    let (added, removed, _) = summarise(&middle);
    let equal = |text: &String| (Op::Equal, text.clone());
    let lines: Vec<(Op, String)> = a[..head]
        .iter()
        .map(equal)
        .chain(middle.into_iter().map(|line| (line.op, line.text)))
        .chain(a[a.len() - tail..].iter().map(equal))
        .collect();
    let mut keep = vec![false; lines.len()];
    for (i, (op, _)) in lines.iter().enumerate() {
        if *op != Op::Equal {
            let to = (i + 2).min(lines.len() - 1);
            keep[i.saturating_sub(2)..=to].fill(true);
        }
    }
    let mut out = Vec::new();
    let mut hidden = 0;
    for (kept, (op, text)) in keep.into_iter().zip(lines) {
        if !kept {
            hidden += 1;
            continue;
        }
        if hidden > 0 {
            out.push(Entry::Gap(hidden));
            hidden = 0;
        }
        out.push(Entry::Line(op, text));
    }
    if hidden > 0 {
        out.push(Entry::Gap(hidden));
    }
    Some((out, added, removed))
}

fn diff(t: T, before: Option<String>, after: Option<String>) -> AnyView {
    let said = |class: &'static str, words: &'static str| view! { <p class=class>{words}</p> }.into_any();
    let (Some(before), Some(after)) = (before, after) else {
        return said("tt-note tt-bad", t.s("version-failed", "Could not load that version"));
    };
    let Some((entries, added, removed)) = compare(&before, &after) else {
        return said("tt-note", t.s("too-long", "Too long to compare"));
    };
    if added == 0 && removed == 0 {
        return said("tt-note", t.s("identical", "No differences"));
    }
    let summary =
        t.with("diff-summary", "{{added}} added, {{removed}} removed", &[("added", &added), ("removed", &removed)]);
    let lines = entries
        .into_iter()
        .map(|entry| match entry {
            Entry::Gap(n) => {
                let words = t.with("unchanged-lines", "{{lines}} unchanged lines", &[("lines", &n)]).into_owned();
                view! { <li class="tt-gap">{words}</li> }.into_any()
            }
            Entry::Line(op, text) => {
                let (kind, mark, word) = match op {
                    Op::Insert => ("add", "+", t.s("line-added", "Added line")),
                    Op::Delete => ("del", "−", t.s("line-removed", "Removed line")),
                    Op::Equal => ("same", " ", t.s("line-unchanged", "Unchanged line")),
                };
                view! {
                    <li data-op=kind>
                        <span aria-hidden="true">{mark}</span>
                        <span class="mq-sr">{word}</span>
                        <span dir="auto">{text}</span>
                    </li>
                }
                .into_any()
            }
        })
        .collect_view();
    view! {
        <div>
            <p class="tt-note">{summary.into_owned()}</p>
            <ol class="tt-diff">{lines}</ol>
        </div>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::{Entry, Op, compare};

    #[test]
    fn a_long_unchanged_run_is_left_out() {
        let before = "a\nb\nc\nd\ne\nf\ng";
        let after = "a\nb\nc\nd\ne\nf\nG";
        let (entries, added, removed) = compare(before, after).unwrap_or_default();
        assert_eq!((added, removed), (1, 1));
        assert_eq!(entries.first(), Some(&Entry::Gap(4)));
        assert_eq!(entries.last(), Some(&Entry::Line(Op::Insert, "G".to_owned())));
    }
}
