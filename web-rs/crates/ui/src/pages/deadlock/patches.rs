//! `/deadlock/patches` (`features/deadlock/ui/PatchesPage.tsx`).

use leptos::prelude::*;
use serde::Deserialize;

use super::{Kit, asking, kit, page, search, when};
use crate::i18n::use_t;
use crate::address::Address;
use crate::pages::{Answers, Drawn};

#[derive(Deserialize)]
struct Notes {
    notes: Vec<Note>,
}

#[derive(Deserialize, Clone)]
struct Note {
    id: String,
    title: String,
    date: f64,
    url: String,
    blocks: Vec<Block>,
}

#[derive(Deserialize, Clone, PartialEq, Debug)]
struct Block {
    /// `head`, `sub`, `item` or `text` (`lib/steam/news.ts`).
    kind: String,
    text: String,
}

fn is_line(block: &Block) -> bool {
    block.kind == "item" || block.kind == "text"
}

/// Each note cut to the lines that mention `term`, with the headings they sit under; notes with none are dropped
/// (`filterNotes`).
fn filtered(notes: Vec<Note>, term: &str) -> Vec<Note> {
    if term.is_empty() {
        return notes;
    }
    let needle = term.to_lowercase();
    notes
        .into_iter()
        .filter_map(|note| {
            let mut kept = Vec::new();
            let (mut head, mut sub) = (None, None);
            for block in &note.blocks {
                if block.kind == "head" {
                    head = Some(block);
                    sub = None;
                } else if block.kind == "sub" {
                    sub = Some(block);
                } else if block.text.to_lowercase().contains(&needle) {
                    kept.extend(head.take().cloned());
                    kept.extend(sub.take().cloned());
                    kept.push(block.clone());
                }
            }
            kept.iter().any(is_line).then(|| Note { blocks: kept, ..note })
        })
        .collect()
}

pub fn asks(_: &Address) -> Vec<String> {
    asking(["/api/deadlock/patches".to_owned()])
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let kit = kit(answers, 2)?;
    let found: Notes = answers.found(1)?;
    let t = use_t("deadlock");
    let term = search(address, "q").unwrap_or_default();
    let notes = filtered(found.notes, &term);
    let count = notes.len();
    let body = if notes.is_empty() {
        view! {
            <div class="dl-panel dl-empty">
                <h2>{t.s("patches-none", "No recent patch mentions that")}</h2>
            </div>
        }
        .into_any()
    } else {
        let found = (!term.is_empty()).then(|| {
            let lines: usize = notes.iter().map(|note| note.blocks.iter().filter(|b| is_line(b)).count()).sum();
            let said = t.with(
                "patches-found",
                "{{lines}} lines in {{patches}} patches mention “{{term}}”.",
                &[("lines", &lines), ("patches", &count), ("term", &term)],
            );
            view! { <p class="dl-scope" role="status">{said.into_owned()}</p> }
        });
        let all = !term.is_empty();
        let list = notes.into_iter().enumerate().map(|(at, note)| patch(&kit, note, all || at < 2)).collect_view();
        view! {
            {found}
            <ol class="dl-patches">{list}</ol>
        }
        .into_any()
    };
    let view = view! {
        <h1 class="dl-title">{t.s("patches-page-title", "Patch notes")}</h1>
        <form class="dl-form-row dl-meta-filters" method="get" action="/deadlock/patches" data-dl-live="">
            <div class="dl-field">
                <label class="dl-label" for="dl-patches-q">{t.s("patches-filter", "Only lines that mention")}</label>
                <input
                    id="dl-patches-q"
                    name="q"
                    class="dl-input"
                    type="search"
                    value=term.clone()
                    maxlength="60"
                    autocomplete="off"
                    placeholder=t.s("patches-filter-hint", "A hero, item or ability")
                />
            </div>
        </form>
        <div data-dl-results="">{body}</div>
    };
    page(&kit, address, view)
}

fn patch(kit: &Kit, note: Note, open: bool) -> impl IntoView + use<> {
    let t = use_t("deadlock");
    let changes = note.blocks.iter().filter(|block| block.kind == "item").count();
    let show = (!open).then(|| {
        view! {
            <button type="button" class="dl-btn dl-btn--quiet dl-btn--sm" aria-expanded="false" data-dl-open="">
                {t.with("patches-show", "Show {{n}} changes", &[("n", &changes)]).into_owned()}
            </button>
        }
    });
    view! {
        <li class="dl-panel dl-patch">
            <header class="dl-patch__head">
                <h2 class="dl-patch__title" id=format!("dl-patch-{}", note.id)>{note.title}</h2>
                <span class="dl-muted">{when(note.date, "date")}</span>
                <a class="dl-patch__link" href=note.url rel="noopener noreferrer" target="_blank">
                    {t.s("patches-on-steam", "On Steam")}
                </a>
            </header>
            {show}
            <div class="dl-patch__body" hidden=!open>{blocks(note.blocks)}</div>
        </li>
    }
}

/// Headings, lists and paragraphs: list lines that follow one another share one list.
fn blocks(blocks: Vec<Block>) -> Vec<AnyView> {
    let mut out = Vec::new();
    let mut list: Vec<String> = Vec::new();
    let flush = |list: &mut Vec<String>, out: &mut Vec<AnyView>| {
        if !list.is_empty() {
            let items = std::mem::take(list).into_iter().map(|line| view! { <li>{line}</li> }).collect_view();
            out.push(view! { <ul class="dl-patch__list">{items}</ul> }.into_any());
        }
    };
    for block in blocks {
        if block.kind == "item" {
            list.push(block.text);
            continue;
        }
        flush(&mut list, &mut out);
        out.push(match block.kind.as_str() {
            "head" => view! { <h3 class="dl-patch__h">{block.text}</h3> }.into_any(),
            "sub" => view! { <h4 class="dl-label dl-patch__sub">{block.text}</h4> }.into_any(),
            _ => view! { <p>{block.text}</p> }.into_any(),
        });
    }
    flush(&mut list, &mut out);
    out
}
