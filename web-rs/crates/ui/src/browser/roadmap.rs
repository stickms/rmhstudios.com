//! The request board of /roadmap: filter, sort, search, vote, file a request, and an admin's answer. The rows are asked
//! for as they were drawn (`/api/rs/roadmap-board`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::json;
use wasm_bindgen::JsCast;
use web_sys::{
    Element, Event, HtmlButtonElement, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement, UrlSearchParams,
};

use super::dom::{self, esc, find, set_attr};
use super::{api, lazy, listen};
use crate::calc::roadmap::{BODY, NoteProblem, TITLE, length, note_problem};
use crate::i18n::use_t;
use crate::islands::dialog::{self, Look};
use crate::islands::toast;
use crate::ui::button::{DEFAULT, GHOST};

#[derive(Default)]
struct State {
    status: RefCell<String>,
    /// The newest asking; an older answer is dropped.
    asked: Cell<u32>,
    typing: Cell<u32>,
    /// What was typed into a request that was not filed.
    draft: RefCell<(String, String)>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Voted {
    request_id: String,
    vote_count: i64,
    has_voted: bool,
}

#[derive(Deserialize)]
struct Filed {
    id: String,
}

pub fn attach() {
    let Ok(Some(board)) = document().query_selector("[data-rm-board]") else { return };
    let state = Rc::new(State::default());

    let (held, known) = (board.clone(), state.clone());
    listen(&board, "click", false, move |event| click(&held, &known, &event));

    let (held, known) = (board.clone(), state.clone());
    listen(&board, "input", false, move |event| {
        let Some(field) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if let Some(form) = field.closest("form.rm-admin").ok().flatten() {
            check(&form);
        } else if field.get_attribute("name").as_deref() == Some("q") {
            // One asking for a word typed, not one for each key.
            let turn = known.typing.get() + 1;
            known.typing.set(turn);
            let (held, known) = (held.clone(), known.clone());
            set_timeout(
                move || {
                    if known.typing.get() == turn {
                        load(&held, &known, None);
                    }
                },
                Duration::from_millis(250),
            );
        }
    });

    let (held, known) = (board.clone(), state.clone());
    listen(&board, "change", false, move |event| {
        let Some(field) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if let Some(form) = field.closest("form.rm-admin").ok().flatten() {
            check(&form);
        } else if field.get_attribute("name").as_deref() == Some("sort") {
            load(&held, &known, None);
        }
    });

    let held = board.clone();
    listen(&board, "submit", false, move |event| {
        event.prevent_default();
        let Some(form) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        save(&held, form);
    });
}

fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

fn value(root: &Element, selector: &str) -> String {
    let Some(field) = find::<Element>(root, selector) else { return String::new() };
    if let Some(input) = field.dyn_ref::<HtmlInputElement>() {
        input.value()
    } else if let Some(area) = field.dyn_ref::<HtmlTextAreaElement>() {
        area.value()
    } else {
        field.dyn_ref::<HtmlSelectElement>().map(HtmlSelectElement::value).unwrap_or_default()
    }
}

/// The server's own words, or `fallback` when there are none.
fn words(error: api::ApiError, fallback: &str) -> String {
    error.message.filter(|said| !said.is_empty() && error.status != 0).unwrap_or_else(|| fallback.to_owned())
}

fn card(board: &Element, id: &str) -> Option<Element> {
    dom::all::<Element>(board, "li.rm-req").into_iter().find(|row| attr(row, "data-id") == id)
}

fn click(board: &Element, state: &Rc<State>, event: &Event) {
    let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let pressed = |selector: &str| at.closest(selector).ok().flatten();
    if let Some(chip) = pressed("[data-filter]") {
        *state.status.borrow_mut() = attr(&chip, "data-filter");
        load(board, state, None);
    } else if let Some(button) = pressed("[data-vote]") {
        vote(board, button);
    } else if pressed("[data-new]").is_some() {
        compose(board.clone(), state.clone());
    } else if let Some(button) = pressed("[data-manage]") {
        open_panel(&button, true);
    } else if let Some(button) = pressed("form.rm-admin [data-close]")
        && let Some(manage) = button.closest("li").ok().flatten().and_then(|row| find::<Element>(&row, "[data-manage]"))
    {
        open_panel(&manage, false);
    }
}

fn open_panel(manage: &Element, open: bool) {
    let Some(row) = manage.closest("li").ok().flatten() else { return };
    let Some(form) = find::<Element>(&row, "form.rm-admin") else { return };
    set_attr(&form, "hidden", (!open).then_some(""));
    set_attr(manage, "hidden", open.then_some(""));
    set_attr(manage, "aria-expanded", Some(if open { "true" } else { "false" }));
    if open {
        check(&form);
        if let Some(select) = find::<web_sys::HtmlElement>(&form, "select") {
            dom::focus(&select);
        }
    } else if let Some(manage) = manage.dyn_ref::<web_sys::HtmlElement>() {
        dom::focus(manage);
    }
}

/// Says why an answer cannot be saved yet, and holds Save until it can.
fn check(form: &Element) {
    let t = use_t("c-roadmap");
    let problem = note_problem(&value(form, "[name=status]"), &value(form, "[name=note]"));
    let said = match problem {
        Some(NoteProblem::Required) => {
            t.s("request-note-required", "Shipped and declined requests need an official reply.")
        }
        Some(NoteProblem::TooShort) => t.s("request-note-too-short", "That reply is too short to explain anything."),
        Some(NoteProblem::TooLong) => t.s("request-note-too-long", "That reply is too long."),
        None => "",
    };
    if let Some(line) = find::<Element>(form, ".rm-admin__problem") {
        line.set_text_content(Some(said));
    }
    if let Some(save) = find::<HtmlButtonElement>(form, "[type=submit]") {
        save.set_disabled(problem.is_some());
    }
}

/// The strip and rows for what is chosen now.
fn load(board: &Element, state: &Rc<State>, first: Option<String>) {
    let Some(results) = find::<Element>(board, ".rm-results") else { return };
    let Ok(query) = UrlSearchParams::new() else { return };
    let status = state.status.borrow().clone();
    let typed = value(board, "[name=q]");
    for (name, value) in [("status", status.as_str()), ("sort", &value(board, "[name=sort]")), ("q", typed.trim())] {
        if !value.is_empty() {
            query.append(name, value);
        }
    }
    if let Some(first) = &first {
        query.append("first", first);
    }
    let turn = state.asked.get() + 1;
    state.asked.set(turn);
    set_attr(&results, "aria-busy", Some("true"));
    let state = state.clone();
    spawn_local(async move {
        let path = ["/api/rs/roadmap-board?", &String::from(query.to_string())].concat();
        let answer = api::part(&path).await;
        if state.asked.get() != turn {
            return;
        }
        set_attr(&results, "aria-busy", None);
        // Offline, the last good rows stay.
        let Ok(html) = answer else { return };
        let focused = document()
            .active_element()
            .filter(|at| results.contains(Some(at)))
            .and_then(|at| at.get_attribute("data-filter"));
        results.set_inner_html(&html);
        if let Some(filter) = focused
            && let Some(chip) = dom::all::<web_sys::HtmlElement>(&results, "[data-filter]")
                .into_iter()
                .find(|chip| chip.get_attribute("data-filter").as_deref() == Some(filter.as_str()))
        {
            dom::focus(&chip);
        }
    });
}

fn vote(board: &Element, button: Element) {
    let t = use_t("c-roadmap");
    if !board.has_attribute("data-signed-in") {
        toast::error(t.s("request-sign-in", "Sign in to vote on requests"));
        return;
    }
    let Some(row) = button.closest("li").ok().flatten() else { return };
    if button.has_attribute("aria-busy") {
        return;
    }
    set_attr(&button, "aria-busy", Some("true"));
    let id = String::from(js_sys::encode_uri_component(&attr(&row, "data-id")));
    let board = board.clone();
    spawn_local(async move {
        let answer = api::act::<Voted>("POST", &["/api/requests/", &id, "/vote"].concat()).await;
        set_attr(&button, "aria-busy", None);
        match answer {
            Ok(voted) => {
                // A vote on a merged duplicate lands on the one it was merged into.
                let Some(button) = card(&board, &voted.request_id).and_then(|row| find::<Element>(&row, "[data-vote]"))
                else {
                    return;
                };
                set_attr(&button, "aria-pressed", Some(if voted.has_voted { "true" } else { "false" }));
                let label = if voted.has_voted { "data-say-unvote" } else { "data-say-vote" };
                set_attr(&button, "aria-label", Some(&attr(&board, label)));
                if let Some(count) = find::<Element>(&button, "span") {
                    count.set_text_content(Some(&voted.vote_count.to_string()));
                }
            }
            Err(error) => {
                toast::error(words(error, t.s("request-vote-failed", "Could not vote")));
            }
        }
    });
}

fn save(board: &Element, form: Element) {
    let t = use_t("c-roadmap");
    let Some(row) = form.closest("li").ok().flatten() else { return };
    let status = value(&form, "[name=status]");
    let note = value(&form, "[name=note]");
    if form.has_attribute("data-busy") || note_problem(&status, &note).is_some() {
        return;
    }
    set_attr(&form, "data-busy", Some("1"));
    let id = attr(&row, "data-id");
    let board = board.clone();
    spawn_local(async move {
        let path = ["/api/requests/", &String::from(js_sys::encode_uri_component(&id))].concat();
        let note = Some(note.trim()).filter(|note| !note.is_empty());
        let answer = api::send::<IgnoredAny>("PATCH", &path, &json!({ "status": status, "officialNote": note })).await;
        match answer {
            Ok(_) => {
                toast::success(t.s("request-saved", "Request updated"));
                let part = ["/api/rs/roadmap-board?one=", &String::from(js_sys::encode_uri_component(&id))].concat();
                if let Ok(html) = api::part(&part).await
                    && let Some(row) = card(&board, &id)
                {
                    row.set_outer_html(&html);
                }
            }
            Err(error) => {
                set_attr(&form, "data-busy", None);
                toast::error(words(error, t.s("request-save-failed", "Could not save")));
            }
        }
    });
}

/// "Request a feature", in the site's dialog.
fn compose(board: Element, state: Rc<State>) {
    let t = use_t("c-roadmap");
    let (title, body) = state.draft.borrow().clone();
    let heading = esc(t.s("request-new-title", "Request a feature"));
    let line = esc(t.s(
        "request-new-description",
        "Search the board first — voting on an existing request counts for more than a duplicate.",
    ));
    let max_title = TITLE.1.to_string();
    let max_body = BODY.1.to_string();
    let html = [
        r#"<form class="rm-new" novalidate><h2 data-dialog-title>"#,
        &heading,
        r#"</h2><p data-dialog-description>"#,
        &line,
        r#"</p><input data-slot="input" data-autofocus name="title" dir="auto" maxlength=""#,
        &max_title,
        r#"" value=""#,
        &esc(&title),
        r#"" placeholder=""#,
        &esc(t.s("request-title-placeholder", "One sentence: what do you want?")),
        r#"" aria-label=""#,
        &esc(t.s("request-title-label", "Request title")),
        r#""><textarea data-slot="textarea" name="body" rows="6" dir="auto" maxlength=""#,
        &max_body,
        r#"" placeholder=""#,
        &esc(t.s("request-body-placeholder", "What are you trying to do, and what stops you today?")),
        r#"" aria-label=""#,
        &esc(t.s("request-body-label", "Request details")),
        r#"">"#,
        &esc(&body),
        r#"</textarea><div class=""#,
        dialog::FOOTER,
        r#"">"#,
        &crate::ui::button::html("ghost", "default", GHOST, "dismiss", t.s("request-cancel", "Cancel")),
        &crate::ui::button::html("default", "default", DEFAULT, "file", t.s("request-submit", "File request")),
        "</div></form>",
    ]
    .concat();
    spawn_local(async move {
        let look = Look { fullscreen: true, ..Look::new(dialog::SHEET_LG) };
        let Ok(Some(open)) = lazy::dialog(look, html, Box::new(|| {})).await else { return };
        let content = open.content().clone();
        ready(&content);
        let held = state.clone();
        let typed = Box::new(move |content: &Element, _: Event| {
            *held.draft.borrow_mut() = (value(content, "[name=title]"), value(content, "[name=body]"));
            ready(content);
        });
        if lazy::dialog_on(open.clone(), "input", typed).await.is_err() {
            return;
        }
        let dialog = open.clone();
        let pressed = Box::new(move |content: &Element, event: Event| {
            if dom::act(&event).as_deref() == Some("file") {
                file(content.clone(), dialog.clone(), board.clone(), state.clone());
            }
        });
        let _ = lazy::dialog_on(open, "click", pressed).await;
    });
}

fn fits(content: &Element) -> Option<(String, String)> {
    let title = value(content, "[name=title]");
    let body = value(content, "[name=body]");
    (length(&title) >= TITLE.0 && length(&body) >= BODY.0).then(|| (title.trim().to_owned(), body.trim().to_owned()))
}

/// File request is pressable only once both fields say enough.
fn ready(content: &Element) {
    if let Some(button) = find::<HtmlButtonElement>(content, "[data-act=file]") {
        button.set_disabled(fits(content).is_none() || content.has_attribute("data-busy"));
    }
}

fn file(content: Element, open: crate::islands::dialog::Dialog, board: Element, state: Rc<State>) {
    let t = use_t("c-roadmap");
    let Some((title, body)) = fits(&content) else { return };
    if content.has_attribute("data-busy") {
        return;
    }
    set_attr(&content, "data-busy", Some("1"));
    ready(&content);
    spawn_local(async move {
        let answer = api::send::<Filed>("POST", "/api/requests", &json!({ "title": title, "body": body })).await;
        set_attr(&content, "data-busy", None);
        match answer {
            Ok(filed) => {
                *state.draft.borrow_mut() = Default::default();
                let _ = lazy::dialog_close(open).await;
                toast::success(t.s("request-created", "Request filed"));
                load(&board, &state, Some(filed.id));
            }
            Err(error) => {
                ready(&content);
                toast::error(words(error, t.s("request-create-failed", "Could not file that request")));
            }
        }
    });
}
