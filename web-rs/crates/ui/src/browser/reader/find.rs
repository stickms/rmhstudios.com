//! Find in book (`components/library/FindPanel.tsx`): a panel beside the book, a sheet on a narrow screen. Text is
//! read a part at a time and kept, so a long book is searched without freezing and a later search is at once.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use web_sys::{Element, HtmlInputElement, KeyboardEvent};

use super::{Reader, js};
use crate::browser::dom::{self, all, find as within, set_attr};
use crate::calc::html::esc;
use crate::calc::reader::find::{self as search, Range};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::ui::button::{Size, Variant};
use crate::ui::history::{switch_class, thumb_class};

const MIN_QUERY: usize = 2;
const DEBOUNCE: Duration = Duration::from_millis(200);
/// Rows drawn at once; Next and Previous still step through every match.
const MAX_ROWS: usize = 300;

#[derive(Default)]
pub struct Find {
    /// Kept while closed, with its query and results.
    panel: RefCell<Option<Element>>,
    open: Cell<bool>,
    /// Raised by every new search; an older one stops at its next part.
    generation: Cell<u32>,
    timer: Cell<Option<TimeoutHandle>>,
    hits: RefCell<Vec<(u32, Range)>>,
    active: Cell<Option<usize>>,
    match_case: Cell<bool>,
    whole_words: Cell<bool>,
}

/// Decomposed, without its marks, and in lower case unless the case matters.
fn folder(match_case: bool) -> impl Fn(char) -> String {
    let marks = js_sys::RegExp::new(r"\p{M}", "gu");
    move |c: char| {
        if c.is_ascii() {
            return if match_case { c.to_string() } else { c.to_ascii_lowercase().to_string() };
        }
        let text = js_sys::JsString::from(c.to_string());
        let plain = String::from(text.normalize("NFKD").replace_by_pattern(&marks, ""));
        if match_case { plain } else { plain.to_lowercase() }
    }
}

impl Find {
    pub fn is_open(&self) -> bool {
        self.open.get()
    }

    /// True when it was open.
    pub fn close(&self, reader: &Rc<Reader>) -> bool {
        if !self.open.replace(false) {
            return false;
        }
        if let Some(panel) = self.panel.borrow().as_ref() {
            set_attr(panel, "hidden", Some(""));
        }
        reader.unmark();
        if let Ok(Some(button)) = reader.root.query_selector("[data-do=find], [data-menu=more]") {
            dom::focus(&button);
        }
        true
    }

    pub fn open(&self, reader: &Rc<Reader>) {
        if self.panel.borrow().is_none() {
            let Some(panel) = dom::build(&self.html()) else { return };
            let _ = reader.root.append_child(&panel);
            *self.panel.borrow_mut() = Some(panel);
        }
        self.open.set(true);
        let panel = self.panel.borrow().clone();
        if let Some(panel) = panel {
            set_attr(&panel, "hidden", None);
            if let Some(input) = within::<HtmlInputElement>(&panel, "input[type=search]") {
                let _ = input.focus();
                input.select();
            }
        }
    }

    fn html(&self) -> String {
        let t = use_t("find-in-book");
        let title = esc(t.s("panel-title", "Find in book"));
        let icon = |attrs: &str, label: &str, glyph| {
            format!(
                r#"<button type="button" data-slot="button" data-variant="ghost" data-size="icon-sm" class="{}" aria-label="{}" {attrs}>{}</button>"#,
                Variant::Ghost.class(Size::IconSm),
                esc(label),
                markup(glyph, "size-4")
            )
        };
        let switch = |which: &str, label: &str| {
            format!(
                r#"<label class="flex items-center gap-2"><button type="button" role="switch" data-slot="switch" aria-checked="false" data-find-switch="{which}" aria-label="{0}" class="{1}"><span aria-hidden="true" class="{2}"></span></button>{0}</label>"#,
                esc(label),
                switch_class(false),
                thumb_class(false),
            )
        };
        let search_label = esc(t.s("search-label", "Search this book"));
        format!(
            r#"<aside class="rd-find" data-find aria-label="{title}"><div class="flex items-center justify-between"><h2 class="t-heading">{title}</h2>{}</div><form role="search" aria-label="{search_label}" class="flex flex-col gap-3"><div class="flex items-center gap-2"><input type="search" dir="auto" class="rd-input" placeholder="{}" aria-label="{search_label}" autocomplete="off" spellcheck="false" enterkeyhint="search">{}{}</div><div class="flex flex-wrap items-center gap-x-4 gap-y-2 text-sm text-site-text-muted">{}{}</div></form><p class="t-meta" data-progress></p><p role="status" aria-live="polite" class="t-label" data-status></p><ol class="rd-results" aria-label="{}"></ol><p class="t-meta" data-truncated></p></aside>"#,
            icon(r#"data-do="find-close""#, t.s("close", "Close find"), Icon::X),
            title,
            icon(
                r#"data-find-step="-1" aria-keyshortcuts="Shift+Enter" disabled"#,
                t.s("previous", "Previous match"),
                Icon::ChevronUp
            ),
            icon(
                r#"data-find-step="1" aria-keyshortcuts="Enter" disabled"#,
                t.s("next", "Next match"),
                Icon::ChevronDown
            ),
            switch("case", t.s("match-case", "Match case")),
            switch("words", t.s("whole-words", "Whole words")),
            esc(t.s("results", "Results")),
        )
    }

    fn part(&self, selector: &str) -> Option<Element> {
        within(self.panel.borrow().as_ref()?, selector)
    }

    fn say(&self, selector: &str, text: &str) {
        if let Some(line) = self.part(selector) {
            line.set_text_content(Some(text));
        }
    }

    pub fn typed(&self, reader: &Rc<Reader>, _input: &HtmlInputElement) {
        self.again(reader);
    }

    /// Begins the search over, after a moment.
    fn again(&self, reader: &Rc<Reader>) {
        let generation = self.generation.get() + 1;
        self.generation.set(generation);
        if let Some(timer) = self.timer.take() {
            timer.clear();
        }
        self.hits.borrow_mut().clear();
        self.active.set(None);
        if let Some(list) = self.part(".rd-results") {
            list.set_inner_html("");
        }
        for line in ["[data-progress]", "[data-status]", "[data-truncated]"] {
            self.say(line, "");
        }
        self.enable_steps();
        let Some(panel) = self.panel.borrow().clone() else { return };
        let Some(input) = within::<HtmlInputElement>(&panel, "input[type=search]") else { return };
        let query = input.value().trim().to_owned();
        if query.encode_utf16().count() < MIN_QUERY {
            if !query.is_empty() {
                self.say("[data-status]", use_t("find-in-book").s("too-short", "Type at least 2 characters"));
            }
            return;
        }
        let reader = reader.clone();
        let later = move || spawn_local(run(reader, query, generation));
        self.timer.set(set_timeout_with_handle(later, DEBOUNCE).ok());
    }

    fn enable_steps(&self) {
        let none = self.hits.borrow().is_empty();
        if let Some(panel) = self.panel.borrow().as_ref() {
            for button in all::<Element>(panel, "[data-find-step]") {
                set_attr(&button, "disabled", none.then_some(""));
            }
        }
    }

    fn choose(&self, reader: &Rc<Reader>, at: usize) {
        let Some((unit, range)) = self.hits.borrow().get(at).copied() else { return };
        self.active.set(Some(at));
        if let Some(panel) = self.panel.borrow().as_ref() {
            for row in all::<Element>(panel, "[data-hit][aria-current]") {
                let _ = row.remove_attribute("aria-current");
            }
            if let Some(row) = within::<Element>(panel, &format!("[data-hit=\"{at}\"]")) {
                let _ = row.set_attribute("aria-current", "true");
                let block = js::object(&[("block", "nearest".into())]);
                let _ = js::call(&row, "scrollIntoView", &[block]);
            }
        }
        reader.go(reader.page_of_unit(unit));
        reader.mark(unit, range);
    }

    fn step(&self, reader: &Rc<Reader>, delta: i64) {
        let count = self.hits.borrow().len();
        if count == 0 {
            return;
        }
        let next = match self.active.get() {
            None if delta > 0 => 0,
            None => count - 1,
            Some(at) => (at as i64 + delta).rem_euclid(count as i64) as usize,
        };
        self.choose(reader, next);
    }

    pub fn pressed(&self, reader: &Rc<Reader>, from: &Element) {
        let Some(control) = from.closest("button").ok().flatten() else { return };
        if let Some(step) = control.get_attribute("data-find-step").and_then(|s| s.parse().ok()) {
            self.step(reader, step);
        } else if let Some(at) = control.get_attribute("data-hit").and_then(|s| s.parse().ok()) {
            self.choose(reader, at);
        } else if let Some(which) = control.get_attribute("data-find-switch") {
            let flag = if which == "case" { &self.match_case } else { &self.whole_words };
            let on = !flag.get();
            flag.set(on);
            let _ = control.set_attribute("aria-checked", if on { "true" } else { "false" });
            control.set_class_name(&switch_class(on));
            if let Some(thumb) = control.first_element_child() {
                thumb.set_class_name(thumb_class(on));
            }
            self.again(reader);
        }
    }

    pub fn key(&self, reader: &Rc<Reader>, from: &Element, key: &KeyboardEvent) {
        if from.matches("[data-find] input[type=search]").unwrap_or(false) && key.key() == "Enter" {
            key.prevent_default();
            self.step(reader, if key.shift_key() { -1 } else { 1 });
        }
    }

    fn row(&self, text: &str, unit: u32, ranges: &[Range], first: usize, pdf: bool) -> String {
        let t = use_t("find-in-book");
        let label = if pdf {
            t.with("page-n", "Page {{n}}", &[("n", &unit)])
        } else {
            t.with("chapter-n", "Chapter {{n}}", &[("n", &unit)])
        };
        let room = MAX_ROWS.saturating_sub(first);
        let rows: String = ranges
            .iter()
            .take(room)
            .enumerate()
            .map(|(i, range)| {
                let cut = search::snippet(text, *range);
                format!(
                    r#"<li><button type="button" dir="auto" class="rd-hit t-body" data-hit="{}">{}{}<mark class="rounded-site-sm bg-site-text px-0.5 text-site-bg">{}</mark>{}{}</button></li>"#,
                    first + i,
                    if cut.cut_before { "… " } else { "" },
                    esc(&cut.before),
                    esc(&cut.hit),
                    esc(&cut.after),
                    if cut.cut_after { " …" } else { "" },
                )
            })
            .collect();
        format!(
            r#"<li class="border-b border-site-border py-2"><p class="t-label mb-1">{}</p><ul>{rows}</ul></li>"#,
            esc(&label)
        )
    }
}

async fn run(reader: Rc<Reader>, query: String, generation: u32) {
    let find = &reader.find;
    let stale = || reader.find.generation.get() != generation;
    let t = use_t("find-in-book");
    let pdf = reader.is_pdf();
    let total = reader.units();
    let fold = folder(find.match_case.get());
    let prepared = search::prepare(&query, &fold);
    let (mut matches, mut units, mut searchable) = (0usize, 0usize, false);
    let mut since = js::now();
    for unit in 1..=total {
        if stale() {
            return;
        }
        let text = reader.unit_text(unit).await;
        // The main thread is given back between parts.
        if js::now() - since >= 12.0 {
            js::sleep(0).await;
            since = js::now();
        }
        if stale() {
            return;
        }
        searchable |= search::has_text(&text);
        let ranges = search::find(&search::normalise(&text, &fold), &prepared, find.whole_words.get());
        if !ranges.is_empty() {
            let first = find.hits.borrow().len();
            matches += ranges.len();
            units += 1;
            find.hits.borrow_mut().extend(ranges.iter().map(|r| (unit, *r)));
            if first < MAX_ROWS
                && let Some(list) = find.part(".rd-results")
            {
                let _ = list.insert_adjacent_html("beforeend", &find.row(&text, unit, &ranges, first, pdf));
            }
            if first == 0 {
                find.enable_steps();
                find.choose(&reader, 0);
            }
        }
        let progress = if pdf {
            t.with("searching-page", "Searching page {{done}} of {{total}}", &[("done", &unit), ("total", &total)])
        } else {
            t.with(
                "searching-chapter",
                "Searching chapter {{done}} of {{total}}",
                &[("done", &unit), ("total", &total)],
            )
        };
        find.say("[data-progress]", &progress);
    }
    find.say("[data-progress]", "");
    let status = if !searchable {
        t.s("no-text", "This document has no searchable text").to_owned()
    } else if matches == 0 {
        t.s("no-matches", "No matches").to_owned()
    } else {
        let found = t.count("matches", "{{count}} match", "{{count}} matches", matches);
        let places = if pdf {
            t.count("pages", "{{count}} page", "{{count}} pages", units)
        } else {
            t.count("chapters", "{{count}} chapter", "{{count}} chapters", units)
        };
        t.with("summary", "{{matches}} on {{places}}", &[("matches", &found), ("places", &places)]).into_owned()
    };
    find.say("[data-status]", &status);
    if matches > MAX_ROWS {
        let text = t.with(
            "truncated",
            "Showing the first {{shown}} of {{total}} matches. Next and Previous still reach every one.",
            &[("shown", &MAX_ROWS), ("total", &matches)],
        );
        find.say("[data-truncated]", &text);
    }
}
