//! A post's edit history (`components/feed/EditHistory.tsx`), for the dialog "edited" opens: each version as what
//! changed from the one before it (`lib/feed/word-diff.ts`). Every change says so three ways: the element, a line
//! through or under, and a colour.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn};
use crate::address::{Address, segment};
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::ui::{EmptyState, RelativeTime};

/// Past this many changed words on either side the post was rewritten, and is shown as one for the other.
const LIMIT: usize = 600;

#[derive(Deserialize)]
struct Version {
    content: String,
    at: String,
}

#[derive(Deserialize)]
struct History {
    versions: Vec<Version>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Op {
    Same,
    Added,
    Removed,
}

/// Words and the spaces between them, each its own piece, so a changed line break does not rewrite the line.
fn pieces(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut space = None;
    for (at, letter) in text.char_indices() {
        let is = letter.is_whitespace();
        if space.is_some_and(|was| was != is) {
            out.push(&text[start..at]);
            start = at;
        }
        space = Some(is);
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

fn add(out: &mut Vec<(Op, String)>, op: Op, text: &str) {
    match out.last_mut() {
        _ if text.is_empty() => {}
        Some((last, run)) if *last == op => run.push_str(text),
        _ => out.push((op, text.to_owned())),
    }
}

/// What turns `before` into `after`, word by word.
fn diff(before: &str, after: &str) -> Vec<(Op, String)> {
    let (a, b) = (pieces(before), pieces(after));
    let start = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let end = a[start..].iter().rev().zip(b[start..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (mid_a, mid_b) = (&a[start..a.len() - end], &b[start..b.len() - end]);
    let mut out = Vec::new();
    add(&mut out, Op::Same, &a[..start].concat());
    let (n, m) = (mid_a.len(), mid_b.len());
    if n > LIMIT || m > LIMIT {
        add(&mut out, Op::Removed, &mid_a.concat());
        add(&mut out, Op::Added, &mid_b.concat());
    } else {
        // The longest run of pieces both have, from each place to the end.
        let width = m + 1;
        let mut table = vec![0_u32; (n + 1) * width];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                table[i * width + j] = if mid_a[i] == mid_b[j] {
                    table[(i + 1) * width + j + 1] + 1
                } else {
                    table[(i + 1) * width + j].max(table[i * width + j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < n && j < m {
            if mid_a[i] == mid_b[j] {
                add(&mut out, Op::Same, mid_a[i]);
                (i, j) = (i + 1, j + 1);
            } else if table[(i + 1) * width + j] >= table[i * width + j + 1] {
                add(&mut out, Op::Removed, mid_a[i]);
                i += 1;
            } else {
                add(&mut out, Op::Added, mid_b[j]);
                j += 1;
            }
        }
        add(&mut out, Op::Removed, &mid_a[i..].concat());
        add(&mut out, Op::Added, &mid_b[j..].concat());
    }
    add(&mut out, Op::Same, &a[a.len() - end..].concat());
    out
}

fn words(parts: &[(Op, String)], of: Op) -> usize {
    parts.iter().filter(|(op, _)| *op == of).map(|(_, run)| run.split_whitespace().count()).sum()
}

fn version(previous: Option<&Version>, version: &Version, current: bool) -> impl IntoView + use<> {
    let t = use_t("feed");
    let parts = previous.map(|previous| diff(&previous.content, &version.content)).unwrap_or_default();
    let name = match previous {
        None => t.s("edit-history-original", "Original"),
        Some(_) if current => t.s("edit-history-current", "Current version"),
        Some(_) => t.s("edit-history-revision", "Revision"),
    };
    let (added, removed) = (words(&parts, Op::Added), words(&parts, Op::Removed));
    let stat = (added > 0 || removed > 0).then(|| {
        let said =
            t.with("edit-history-stat", "+{{added}} / −{{removed}} words", &[("added", &added), ("removed", &removed)]);
        view! { <span class="font-mono">{said.into_owned()}</span> }
    });
    let text = if previous.is_none() {
        view! { <span>{version.content.clone()}</span> }.into_any()
    } else {
        parts
            .into_iter()
            .map(|(op, run)| match op {
                Op::Same => view! { <span>{run}</span> }.into_any(),
                Op::Added => view! {
                    <ins class="bg-site-success/15 text-site-success underline decoration-2 underline-offset-2">
                        <span class="sr-only">{t.s("edit-history-added", "added:")} " "</span>
                        {run}
                    </ins>
                }
                .into_any(),
                Op::Removed => view! {
                    <del class="bg-site-danger/10 text-site-danger line-through">
                        <span class="sr-only">{t.s("edit-history-removed", "removed:")} " "</span>
                        {run}
                    </del>
                }
                .into_any(),
            })
            .collect_view()
            .into_any()
    };
    view! {
        <li class="surface-field rounded-site px-4 py-3">
            <div class="mb-2 flex flex-wrap items-baseline gap-x-2 gap-y-1 text-xs text-site-text-muted">
                <span class="font-semibold text-site-text">{name}</span>
                {Moment::read(&version.at).map(|at| view! { <RelativeTime at=at /> })}
                {stat}
            </div>
            <p dir="auto" class="text-body leading-relaxed break-words whitespace-pre-wrap text-site-text">
                {text}
            </p>
        </li>
    }
}

pub fn asks(address: &Address) -> Vec<String> {
    vec![["/api/rmharks/", &segment(address.query("id").unwrap_or_default()), "/history"].concat()]
}

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let Some(history) = answers.found::<History>(0) else {
        let t = use_t("feed");
        return super::drawn(view! {
            <EmptyState
                title=t.s("edit-history-unavailable", "History unavailable")
                description=t
                    .s("edit-history-unavailable-detail", "This post has no readable history right now.")
                    .to_owned()
            />
        });
    };
    let total = history.versions.len();
    let list = history
        .versions
        .iter()
        .enumerate()
        .map(|(i, one)| version(i.checked_sub(1).and_then(|p| history.versions.get(p)), one, i + 1 == total))
        .collect_view();
    super::drawn(view! { <ol class="space-y-2">{list}</ol> })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(before: &str, after: &str) -> Vec<(Op, String)> {
        diff(before, after)
    }

    #[test]
    fn a_changed_word_is_taken_out_and_put_in() {
        let parts = said("the cat sat down", "the dog sat down");
        let expected = [(Op::Same, "the "), (Op::Removed, "cat"), (Op::Added, "dog"), (Op::Same, " sat down")];
        assert_eq!(parts, expected.map(|(op, run)| (op, run.to_owned())));
        assert_eq!((words(&parts, Op::Added), words(&parts, Op::Removed)), (1, 1));
    }

    #[test]
    fn the_parts_put_both_texts_back_together() {
        for (before, after) in [("", "new"), ("old", ""), ("a  b\nc", "a b\nc d"), ("é ü 漢", "é 漢 ü"), ("x", "x")]
        {
            let parts = said(before, after);
            let join = |without| parts.iter().filter(|p| p.0 != without).map(|p| p.1.as_str()).collect::<String>();
            assert_eq!((join(Op::Added), join(Op::Removed)), (before.to_owned(), after.to_owned()));
        }
    }
}
