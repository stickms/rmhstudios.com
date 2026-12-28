//! The search and the kind filter of /credits (`components/credits/CreditsPage.tsx`). Rows that do not match leave the
//! page, as React takes them out, and come back in their order.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use web_sys::{Element, HtmlInputElement};

use super::dom::{all, find, set_attr};
use super::glide::glide;
use super::listen;
use super::margin::number;
use crate::calc::chips::{CHIP_OFF, CHIP_ON};
use crate::i18n::use_t;
use crate::icons::Icon;

struct Group {
    section: Element,
    list: Element,
    count: Option<Element>,
    /// Each row with its words, folded once someone searches.
    rows: Vec<(Element, RefCell<Option<String>>)>,
}

struct Page {
    groups: Vec<Group>,
    chips: Vec<Element>,
    records: Element,
    said: Element,
    field: HtmlInputElement,
    /// 0 is every kind, then one for each group.
    kind: Cell<usize>,
    empty: RefCell<Option<Element>>,
    clear: RefCell<Option<Element>>,
}

/// Lower case, accents off, so "ramon" finds "Ramón".
fn fold(text: &str) -> String {
    let marks = js_sys::RegExp::new("\\p{M}", "gu");
    let apart = js_sys::JsString::from(text).normalize("NFKD");
    String::from(apart.replace_by_pattern(&marks, "")).to_lowercase()
}

fn words(row: &Element) -> String {
    let text = |selector| find::<Element>(row, selector).and_then(|e| e.text_content()).unwrap_or_default();
    let name = text(".credits__name");
    let author = text(".credits__author");
    let licence = text(".credits__links bdi");
    fold(&[&name, " ", &author, " ", &licence].concat())
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector(".credits[data-slot=credits]") else { return };
    let (Some(records), Some(said), Some(field)) = (
        find::<Element>(&root, ".credits__records"),
        find::<Element>(&root, ".credits__count bdi"),
        find::<HtmlInputElement>(&root, ".credits__search-input"),
    ) else {
        return;
    };
    let groups = all::<Element>(&root, ".credits__group")
        .into_iter()
        .filter_map(|section| {
            Some(Group {
                list: find(&section, ".credits__list")?,
                count: find(&section, ".credits__group-count"),
                rows: all::<Element>(&section, ".credits__row")
                    .into_iter()
                    .map(|row| (row, RefCell::default()))
                    .collect(),
                section,
            })
        })
        .collect();
    let chips: Vec<Element> = all(&root, ".credits__kinds > button");
    let page = Rc::new(Page {
        groups,
        chips,
        records,
        said,
        field,
        kind: Cell::new(0),
        empty: RefCell::default(),
        clear: RefCell::default(),
    });
    for (at, chip) in page.chips.iter().enumerate() {
        let page = page.clone();
        listen(chip, "click", false, move |_| choose(&page, at));
    }
    let typed = page.clone();
    listen(&page.field, "input", false, move |_| {
        clear_button(&typed);
        show(&typed);
    });
    // What was typed before the script came.
    if !page.field.value().is_empty() {
        clear_button(&page);
        show(&page);
    }
}

fn choose(page: &Rc<Page>, at: usize) {
    let was = page.kind.replace(at);
    if was == at {
        return;
    }
    let (Some(old), Some(new)) = (page.chips.get(was), page.chips.get(at)) else { return };
    let Some(strip) = old.parent_element() else { return };
    glide(&strip, old, || {
        for (chip, on) in [(old, false), (new, true)] {
            set_attr(chip, "aria-pressed", Some(if on { "true" } else { "false" }));
            set_attr(chip, "class", Some(if on { CHIP_ON } else { CHIP_OFF }));
        }
        new.clone()
    });
    show(page);
}

/// The clear button is there only while there is text.
fn clear_button(page: &Rc<Page>) {
    let typed = !page.field.value().is_empty();
    let mut clear = page.clear.borrow_mut();
    if !typed {
        if let Some(button) = clear.take() {
            button.remove();
        }
        return;
    }
    if clear.is_some() {
        return;
    }
    let Ok(button) = document().create_element("button") else { return };
    for (name, value) in [
        ("type", "button"),
        (
            "class",
            "absolute end-1 top-1/2 grid size-9 -translate-y-1/2 place-items-center rounded-site text-site-text-muted hover:bg-site-bg-subtle hover:text-site-text pointer-coarse:size-11",
        ),
        ("aria-label", use_t("c-ui").s("clear-search", "Clear search")),
    ] {
        set_attr(&button, name, Some(value));
    }
    let (name, shapes) = const { Icon::X.data() };
    button.set_inner_html(
        &[
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" "#,
            r#"stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" "#,
            r#"class=""#,
            name,
            r#" h-3.5 w-3.5">"#,
            shapes,
            "</svg>",
        ]
        .concat(),
    );
    let cleared = page.clone();
    listen(&button, "click", false, move |_| {
        cleared.field.set_value("");
        clear_button(&cleared);
        show(&cleared);
    });
    if let Some(field) = page.field.parent_element() {
        let _ = field.append_child(&button);
    }
    *clear = Some(button);
}

fn show(page: &Page) {
    let query = fold(page.field.value().trim());
    let terms: Vec<&str> = query.split_whitespace().collect();
    let kind = page.kind.get();
    let mut shown = 0;
    for (at, group) in page.groups.iter().enumerate() {
        group.list.set_text_content(None);
        let mut here = 0;
        if kind == 0 || kind == at + 1 {
            for (row, folded) in &group.rows {
                let matches = terms.is_empty() || {
                    let mut folded = folded.borrow_mut();
                    let folded = folded.get_or_insert_with(|| words(row));
                    terms.iter().all(|term| folded.contains(term))
                };
                if matches {
                    let _ = group.list.append_child(row);
                    here += 1;
                }
            }
        }
        if let Some(count) = &group.count {
            count.set_text_content(Some(&number(here, false)));
        }
        if here == 0 {
            group.section.remove();
        } else {
            let _ = page.records.before_with_node_1(&group.section);
        }
        shown += here;
    }
    let t = use_t("pages");
    let count = t.count("credits-count", "{{n}} work", "{{n}} works", shown);
    page.said.set_text_content(Some(&count.replace("{{n}}", &number(shown, false))));
    let mut empty = page.empty.borrow_mut();
    if shown > 0 {
        if let Some(gone) = empty.take() {
            gone.remove();
        }
    } else if empty.is_none() {
        let Ok(state) = document().create_element("div") else { return };
        set_attr(&state, "data-slot", Some("empty-state"));
        set_attr(&state, "class", Some("flex flex-col items-start gap-2 py-8"));
        for (class, text) in [
            ("t-heading text-site-text", t.s("credits-empty-title", "No credits match")),
            (
                "t-body max-w-prose text-site-text-muted",
                t.s("credits-empty-body", "Try a shorter word, or a different kind of work."),
            ),
        ] {
            let Ok(line) = document().create_element("p") else { return };
            set_attr(&line, "class", Some(class));
            line.set_text_content(Some(text));
            let _ = state.append_child(&line);
        }
        let _ = page.records.before_with_node_1(&state);
        *empty = Some(state);
    }
}
