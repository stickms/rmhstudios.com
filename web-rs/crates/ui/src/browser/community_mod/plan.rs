//! Starting a read-along (`ReadAlongStart.tsx`): a book of the library, its parts, a start day, a weekday and a time.
//! The form and its words are the server's template.

use std::cell::RefCell;
use std::rc::Rc;

use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::json;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlTemplateElement};

use super::threads::{browser_zone, time_known, zone_known};
use super::{Tool, attr, closest, disable, name_days, opened, redraw, request, set_value, show, value_of};
use crate::address::segment;
use crate::browser::api;
use crate::browser::dom::{self, all, esc, find, focus, set_attr};
use crate::calc::community_mod::{Part, Problem, parts_problem};
use crate::islands::dialog::{self, Dialog};
use crate::islands::toast;

#[derive(Deserialize, Clone)]
struct Book {
    slug: String,
    title: String,
    pages: u32,
}

#[derive(Deserialize)]
struct Books {
    books: Vec<Book>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Draft {
    label: String,
    start_page: u32,
    end_page: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Plan {
    has_toc: bool,
    parts: Vec<Draft>,
    max_parts: u32,
}

#[derive(Default)]
struct State {
    books: Vec<Book>,
    book: Option<Book>,
    max: u32,
    /// Which search or plan is the latest, so a slower, older one is dropped.
    turn: u32,
}

#[derive(Clone)]
struct Form {
    tool: Tool,
    dialog: Dialog,
    words: HtmlTemplateElement,
    state: Rc<RefCell<State>>,
}

impl Form {
    fn part(&self, selector: &str) -> Option<Element> {
        find(self.dialog.content(), selector)
    }

    fn word(&self, name: &str) -> String {
        self.words.get_attribute(name).unwrap_or_default()
    }

    fn say(&self, words: &str) {
        if let Some(line) = self.part("[data-error]") {
            line.set_text_content(Some(words));
            set_attr(&line, "hidden", words.is_empty().then_some(""));
        }
    }
}

/// `YYYY-MM-DD` of tomorrow in the reader's calendar, and its weekday.
fn tomorrow() -> (String, u32) {
    let day = js_sys::Date::new_0();
    day.set_date(day.get_date() + 1);
    let two = |n: u32| if n < 10 { ["0", &n.to_string()].concat() } else { n.to_string() };
    let text = [day.get_full_year().to_string(), two(day.get_month() + 1), two(day.get_date())].join("-");
    (text, day.get_day())
}

pub(super) fn open(tool: &Tool) {
    let Some(words) = find::<HtmlTemplateElement>(&tool.root, "template[data-read-form]") else { return };
    let tool = tool.clone();
    spawn_local(async move {
        let Some(dialog) = opened(dialog::SM_LG, words.inner_html()).await else { return };
        let form = Form { tool, dialog: dialog.clone(), words, state: Rc::default() };
        name_days(dialog.content());
        let (day, weekday) = tomorrow();
        for (name, value) in [("day", day), ("weekday", weekday.to_string()), ("zone", browser_zone())] {
            if let Some(input) = form.part(&["[name=", name, "]"].concat()) {
                set_value(&input, &value);
            }
        }
        let held = form.clone();
        dialog.on("click", move |_, event| press(&held, &event));
        let held = form.clone();
        dialog.on("submit", move |_, event| {
            event.prevent_default();
            search(&held);
        });
        let held = form.clone();
        dialog.on("change", move |_, event| {
            let target = event.target().and_then(|t| t.dyn_into::<Element>().ok());
            if target.is_some_and(|t| t.get_attribute("name").as_deref() == Some("count")) {
                let count = value_of(held.dialog.content(), "[name=count]").parse::<u32>().unwrap_or(0);
                if count >= 2 && count <= held.state.borrow().max {
                    plan(&held, Some(count));
                }
            }
        });
        search(&form);
    });
}

fn search(form: &Form) {
    let turn = {
        let mut state = form.state.borrow_mut();
        state.turn += 1;
        state.turn
    };
    let query = value_of(form.dialog.content(), "[name=q]").trim().to_owned();
    let form = form.clone();
    spawn_local(async move {
        let mut path = form.tool.api("/read-alongs/books");
        if !query.is_empty() {
            path = [&path, "?q=", &segment(&query)].concat();
        }
        let found = api::get::<Books>(&path).await;
        if form.state.borrow().turn != turn {
            return;
        }
        let (Some(list), Some(note)) = (form.part("[data-books]"), form.part("[data-books-note]")) else { return };
        let books = match found {
            Ok(found) => found.books,
            Err(_) => {
                list.set_inner_html("");
                note.set_text_content(Some(&form.word("data-books-failed")));
                return;
            }
        };
        let rows: String = books
            .iter()
            .map(|book| {
                let pages = form.word("data-pages").replace("{{n}}", &book.pages.to_string());
                [
                    r#"<li><button type="button" class="md-book" data-book-slug=""#,
                    &esc(&book.slug),
                    r#""><span dir="auto">"#,
                    &esc(&book.title),
                    r#"</span><span class="t-meta">"#,
                    &esc(&pages),
                    "</span></button></li>",
                ]
                .concat()
            })
            .collect();
        list.set_inner_html(&rows);
        let none = if books.is_empty() { form.word("data-books-empty") } else { String::new() };
        note.set_text_content(Some(&none));
        form.state.borrow_mut().books = books;
    });
}

/// Shows the book chosen, or the search again.
fn choose(form: &Form, book: Option<Book>) {
    let content = form.dialog.content();
    show(content, "[data-chosen]", book.is_some());
    show(content, "[data-choose]", book.is_none());
    show(content, "[data-plan]", book.is_some());
    form.say("");
    if let Some(start) = form.part("[data-act=start]") {
        disable(&start, true);
    }
    if let Some(title) = form.part("[data-book]") {
        title.set_text_content(book.as_ref().map(|b| b.title.as_str()));
    }
    let chosen = book.is_some();
    form.state.borrow_mut().book = book;
    if chosen {
        plan(form, None);
    }
}

/// The suggested parts: choosing another count starts from the suggestion again.
fn plan(form: &Form, count: Option<u32>) {
    let (turn, slug) = {
        let mut state = form.state.borrow_mut();
        state.turn += 1;
        let Some(book) = &state.book else { return };
        (state.turn, book.slug.clone())
    };
    let mut path = [&form.tool.api("/read-alongs/plan?doc="), segment(&slug).as_str()].concat();
    path = [&path, "&word=", &segment(&form.word("data-part-word"))].concat();
    if let Some(count) = count {
        path = [&path, "&parts=", &count.to_string()].concat();
    }
    if let Some(list) = form.part("[data-parts]") {
        list.set_inner_html(r#"<li class="md-still"></li><li class="md-still"></li>"#);
    }
    if let Some(start) = form.part("[data-act=start]") {
        disable(&start, true);
    }
    let form = form.clone();
    spawn_local(async move {
        let found = api::get::<Plan>(&path).await;
        if form.state.borrow().turn != turn {
            return;
        }
        let (Some(list), Some(from)) = (form.part("[data-parts]"), form.part("[data-from]")) else { return };
        let Ok(plan) = found else {
            list.set_inner_html("");
            form.say(&form.word("data-plan-failed"));
            return;
        };
        form.state.borrow_mut().max = plan.max_parts;
        from.set_text_content(Some(&form.word(if plan.has_toc { "data-toc" } else { "data-equal" })));
        if let Some(input) = form.part("[name=count]") {
            set_attr(&input, "max", Some(&plan.max_parts.to_string()));
            set_value(&input, &plan.parts.len().to_string());
        }
        let rows: String = plan.parts.iter().enumerate().map(|(at, part)| row(&form, at + 1, part)).collect();
        list.set_inner_html(&rows);
        if let Some(start) = form.part("[data-act=start]") {
            disable(&start, false);
        }
    });
}

fn row(form: &Form, n: usize, part: &Draft) -> String {
    let word = |name: &str| esc(&form.word(name).replace("{{n}}", &n.to_string()));
    let page = |name: &str, label: &str, value: u32| {
        [
            r#"<label class="md-label">"#,
            &word(label),
            r#"<input data-slot="input" class="md-field" type="number" min="1" "#,
            name,
            r#" value=""#,
            &value.to_string(),
            r#""></label>"#,
        ]
        .concat()
    };
    [
        r#"<li class="md-row" data-part><label class="md-label">"#,
        &word("data-part-label"),
        r#"<input data-slot="input" class="md-field" data-label dir="auto" maxlength="70" value=""#,
        &esc(&part.label),
        r#""></label><div class="md-two">"#,
        &page("data-start", "data-part-start", part.start_page),
        &page("data-end", "data-part-end", part.end_page),
        "</div></li>",
    ]
    .concat()
}

fn parts(form: &Form) -> Vec<Part> {
    all::<Element>(form.dialog.content(), "[data-part]")
        .iter()
        .map(|row| {
            (
                value_of(row, "[data-label]").trim().to_owned(),
                value_of(row, "[data-start]").parse().ok(),
                value_of(row, "[data-end]").parse().ok(),
            )
        })
        .collect()
}

fn press(form: &Form, event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    if let Some(row) = closest(&target, "[data-book-slug]") {
        let slug = attr(&row, "data-book-slug");
        let book = form.state.borrow().books.iter().find(|b| b.slug == slug).cloned();
        choose(form, book);
        if let Some(change) = form.part("[data-act=change-book]") {
            focus(&change);
        }
        return;
    }
    match dom::act(event).as_deref() {
        Some("change-book") => {
            choose(form, None);
            if let Some(field) = form.part("[name=q]") {
                focus(&field);
            }
        }
        Some("start") => start(form),
        _ => {}
    }
}

fn start(form: &Form) {
    let Some(button) = form.part("[data-act=start]") else { return };
    let Some(book) = form.state.borrow().book.clone() else { return };
    if button.has_attribute("disabled") {
        return;
    }
    form.say("");
    let parts = parts(form);
    if let Some(problem) = parts_problem(&parts, book.pages) {
        return form.say(&form.word(match problem {
            Problem::Count => "data-bad-count",
            Problem::Label => "data-bad-label",
            Problem::Range => "data-bad-range",
            Problem::Order => "data-bad-order",
        }));
    }
    let content = form.dialog.content();
    let (day, time, zone) =
        (value_of(content, "[name=day]"), value_of(content, "[name=time]"), value_of(content, "[name=zone]"));
    if !time_known(&time) {
        return form.say(&form.word("data-no-time"));
    }
    if !zone_known(zone.trim()) {
        return form.say(&form.word("data-no-zone"));
    }
    if day.is_empty() {
        return form.say(&form.word("data-no-day"));
    }
    let parts: Vec<_> = parts
        .into_iter()
        .map(|(label, start, end)| json!({ "label": label, "startPage": start, "endPage": end }))
        .collect();
    let body = json!({
        "docSlug": book.slug,
        "startDay": day,
        "weekday": value_of(content, "[name=weekday]").parse::<u8>().unwrap_or(1),
        "time": time,
        "timeZone": zone.trim(),
        "parts": parts,
    });
    disable(&button, true);
    let form = form.clone();
    spawn_local(async move {
        match request("POST", &form.tool.api("/read-alongs"), Some(body)).await {
            Ok(_) => {
                toast::success(form.word("data-started"));
                form.dialog.close();
                redraw(&form.tool).await;
            }
            Err(refused) => {
                disable(&button, false);
                let fallback = form.word("data-fail");
                form.say(refused.coded().unwrap_or(&fallback));
            }
        }
    });
}
