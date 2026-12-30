//! What is done on a build's issues (`pages/build_issues.rs`): the filters and the sort, "I see this too", closing,
//! hiding, reporting, the report form and the creator's status. After each the server draws the list again.

use std::cell::{Cell, RefCell};

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::de::IgnoredAny;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlSelectElement};

use super::builds::{agreed, attr, disable, opened, pressed, value};
use super::dom::{all, find, set_attr};
use super::{api, lazy, listen};
use crate::address::segment;
use crate::i18n::use_t;
use crate::islands::dialogs::Confirm;
use crate::islands::toast;

thread_local! {
    static FILTER: RefCell<String> = RefCell::new("all".into());
    static POPULAR: Cell<bool> = const { Cell::new(false) };
    static BUSY: Cell<bool> = const { Cell::new(false) };
    /// Counts the redraws, so that an older answer does not overwrite a newer one.
    static TURN: Cell<u32> = const { Cell::new(0) };
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-issues]") else { return };
    FILTER.set("all".into());
    POPULAR.set(false);
    let held = root.clone();
    listen(&root, "click", false, move |event| {
        if let Some(tab) = pressed(&event, "[data-filter]") {
            FILTER.set(attr(&tab, "data-filter"));
            for other in all::<Element>(&held, "[data-filter]") {
                set_attr(&other, "aria-selected", Some(if other == tab { "true" } else { "false" }));
            }
            redraw(held.clone());
        } else if let Some(button) = pressed(&event, "[data-bi]") {
            press(&held, button);
        }
    });
    let held = root.clone();
    listen(&root, "change", false, move |event| {
        if let Some(select) = pressed(&event, "[data-bi-sort]") {
            POPULAR.set(select.unchecked_ref::<HtmlSelectElement>().value() == "popular");
            redraw(held.clone());
        } else if let Some(form) = pressed(&event, "[data-bi-status]") {
            let status = value(&form, "status");
            for field in all::<Element>(&form, "[data-when]") {
                set_attr(&field, "hidden", (attr(&field, "data-when") != status).then_some(""));
            }
        }
    });
    let held = root.clone();
    listen(&root, "submit", false, move |event| {
        event.prevent_default();
        if let Some(form) = pressed(&event, "[data-bi-status]") {
            save_status(held.clone(), form);
        }
    });
}

fn at(root: &Element, cursor: Option<&str>) -> String {
    let filter = FILTER.with_borrow(Clone::clone);
    let sort = if POPULAR.get() { "popular" } else { "newest" };
    let mut to =
        ["/api/rs/build-issues?id=", &segment(&attr(root, "data-issues")), "&status=", &filter, "&sort=", sort]
            .concat();
    if let Some(cursor) = cursor {
        let from: String = js_sys::encode_uri_component(cursor).into();
        to = to + "&cursor=" + &from;
    }
    to
}

fn holder(html: &str) -> Option<Element> {
    let holder = document().create_element("div").ok()?;
    holder.set_inner_html(html);
    Some(holder)
}

/// The tabs' counts and the rows, as they are now. An unfolded row stays unfolded.
fn redraw(root: Element) {
    let turn = TURN.get() + 1;
    TURN.set(turn);
    spawn_local(async move {
        let answer = api::part(&at(&root, None)).await;
        if TURN.get() != turn {
            return;
        }
        let Some(list) = find::<Element>(&root, "[data-bi-list]") else { return };
        let Some(fresh) = answer.ok().and_then(|html| holder(&html)) else {
            let Some(said) = find::<Element>(&root, "[data-bi-said]") else { return };
            let esc = super::dom::esc;
            list.set_inner_html(
                &[
                    r#"<p role="alert" class="bd-error">"#,
                    &esc(&attr(&said, "data-load-failed")),
                    r#"</p><button type="button" data-slot="button" class="bd-step" data-bi="retry">"#,
                    &esc(&attr(&said, "data-retry")),
                    "</button>",
                ]
                .concat(),
            );
            return;
        };
        let open: Vec<String> = all::<Element>(&list, "details[open]")
            .iter()
            .filter_map(|d| d.parent_element())
            .map(|li| attr(&li, "data-issue"))
            .collect();
        if let Some(rows) = find::<Element>(&fresh, "[data-bi-list]") {
            list.set_inner_html(&rows.inner_html());
        }
        for id in open {
            if let Some(row) = find::<Element>(&list, &["[data-issue=\"", &id, "\"] > details"].concat()) {
                set_attr(&row, "open", Some(""));
            }
        }
        if let (Some(tabs), Some(new)) = (find::<Element>(&root, ".bi-tabs"), find::<Element>(&fresh, ".bi-tabs")) {
            for tab in all::<Element>(&new, "[data-filter]") {
                let filter = attr(&tab, "data-filter");
                let selector = ["[data-filter=", &filter, "]"].concat();
                let Some(count) = find::<Element>(&tab, "small") else { continue };
                if let Some(old) = find::<Element>(&tabs, &[&selector, " small"].concat()) {
                    old.set_text_content(count.text_content().as_deref());
                }
                if filter == "open"
                    && let Some(big) = find::<Element>(&root, "[data-open]")
                {
                    big.set_text_content(count.text_content().as_deref());
                }
            }
        }
    });
}

fn press(root: &Element, button: Element) {
    let act = attr(&button, "data-bi");
    let build = attr(root, "data-issues");
    let row = button.closest("[data-issue]").ok().flatten();
    let id = row.as_ref().map(|row| attr(row, "data-issue")).unwrap_or_default();
    let base = ["/api/builds/", &segment(&build), "/issues/", &segment(&id)].concat();
    let t = use_t("build-issues");
    let root = root.clone();
    match act.as_str() {
        "new" => form(root, None),
        "edit" => form(root, row),
        "retry" => redraw(root),
        "more" => more(root, button),
        "report" => spawn_local(async move {
            let _ = lazy::report("build-issue", id).await;
        }),
        "vote" => {
            if BUSY.replace(true) {
                return;
            }
            let voted = attr(&button, "aria-pressed") != "true";
            spawn_local(async move {
                let answer = api::send::<IgnoredAny>("PUT", &(base + "/vote"), &json!({ "voted": voted })).await;
                BUSY.set(false);
                if answer.is_err() {
                    toast::error(t.s("vote-failed", "Could not save that"));
                }
                redraw(root);
            });
        }
        "hide" | "unhide" => {
            let hidden = act == "hide";
            spawn_local(async move {
                if api::send::<IgnoredAny>("POST", &(base + "/hide"), &json!({ "hidden": hidden })).await.is_err() {
                    toast::error(t.s("hide-failed", "Could not change that"));
                }
                redraw(root);
            });
        }
        "close" => {
            let question = Confirm {
                title: t.s("close-title", "Close this issue?").to_owned(),
                description: Some(
                    t.s("close-body", "It stays in the list as closed. You cannot reopen it.").to_owned(),
                ),
                confirm_label: Some(t.s("close", "Close issue").to_owned()),
                ..Confirm::default()
            };
            spawn_local(async move {
                if !agreed(question).await {
                    return;
                }
                if api::act::<IgnoredAny>("POST", &(base + "/close")).await.is_err() {
                    toast::error(t.s("close-failed", "Could not close the issue"));
                }
                redraw(root);
            });
        }
        _ => {}
    }
}

fn more(root: Element, button: Element) {
    let cursor = attr(&button, "data-cursor");
    disable(&button, true);
    spawn_local(async move {
        let answer = api::part(&at(&root, Some(&cursor))).await;
        let Some(fresh) = answer.ok().and_then(|html| holder(&html)) else { return disable(&button, false) };
        let Some(list) = find::<Element>(&root, ".bi-list") else { return };
        for row in all::<Element>(&fresh, ".bi-list > li") {
            let _ = list.append_child(&row);
        }
        match find::<Element>(&fresh, "[data-bi=more]") {
            Some(next) => {
                let _ = button.replace_with_with_node_1(&next);
            }
            None => button.remove(),
        }
    });
}

fn save_status(root: Element, form: Element) {
    if BUSY.replace(true) {
        return;
    }
    let row = form.closest("[data-issue]").ok().flatten();
    let id = row.map(|row| attr(&row, "data-issue")).unwrap_or_default();
    let status = value(&form, "status");
    let mut body = json!({ "expected": attr(&form, "data-expected"), "status": status });
    let extra = match status.as_str() {
        "fixed" => Some(("fixedInId", value(&form, "fixedInId"))),
        "duplicate" => Some(("duplicateOfId", value(&form, "duplicateOfId"))),
        "wont_fix" => Some(("reason", value(&form, "reason").trim().to_owned())),
        _ => None,
    };
    if let Some((name, said)) = extra {
        if said.is_empty() {
            // A fix needs its release and a repeat its first: nothing is sent without.
            if name != "reason" {
                return BUSY.set(false);
            }
        } else {
            body[name] = Value::String(said);
        }
    }
    let build = attr(&root, "data-issues");
    spawn_local(async move {
        let t = use_t("build-issues");
        let to = ["/api/builds/", &segment(&build), "/issues/", &segment(&id), "/status"].concat();
        let sent = JsValue::from_str(&body.to_string());
        let answer = api::raw("POST", &to, Some(sent), &[("content-type", "application/json")], Some(15_000)).await;
        BUSY.set(false);
        match answer {
            Ok(said) if said.ok() => {
                toast::success(t.s("status-saved", "Status updated"));
            }
            Ok(said) if said.body["reason"] == "stale" => {
                toast::error(t.s("status-stale", "This issue changed while you were looking. The list was refreshed."));
            }
            _ => {
                toast::error(t.s("status-failed", "Could not update the status"));
            }
        }
        redraw(root);
    });
}

/// The report form, empty or filled from the row being edited.
fn form(root: Element, editing: Option<Element>) {
    let Some(template) = find::<Element>(&root, "[data-issue-form]") else { return };
    let html = template.inner_html();
    let build = attr(&root, "data-issues");
    spawn_local(async move {
        let Some(sheet) = opened(&html).await else { return };
        let content = sheet.content().clone();
        let issue = editing.as_ref().map(|row| attr(row, "data-issue"));
        if let Some(title) = find::<Element>(&content, "h2") {
            let words = attr(&title, if issue.is_some() { "data-edit" } else { "data-new" });
            title.set_text_content(Some(&words));
        }
        if let Some(send) = find::<Element>(&content, "[type=submit]") {
            let words = attr(&send, if issue.is_some() { "data-save" } else { "data-send" });
            send.set_text_content(Some(&words));
        }
        if let Some(row) = &editing {
            for (name, from) in [
                ("title", "data-title"),
                ("body", "data-body"),
                ("steps", "data-steps"),
                ("platform", "data-platform"),
                ("versionId", "data-version"),
            ] {
                let held = attr(row, from);
                if !held.is_empty() {
                    fill(&content, name, &held);
                }
            }
        }
        check(&content);
        let _ = lazy::dialog_on(sheet.clone(), "input", Box::new(|content, _| check(content))).await;
        let held = sheet.clone();
        let _ = lazy::dialog_on(
            sheet,
            "submit",
            Box::new(move |content, event: Event| {
                event.prevent_default();
                if BUSY.replace(true) {
                    return;
                }
                let mut body = json!({
                    "title": value(content, "title").trim(),
                    "body": value(content, "body").trim(),
                    "steps": value(content, "steps").trim(),
                    "platform": value(content, "platform"),
                });
                let version = value(content, "versionId");
                if !version.is_empty() {
                    body["versionId"] = Value::String(version);
                }
                let (method, to) = match &issue {
                    Some(id) => ("PATCH", ["/api/builds/", &segment(&build), "/issues/", &segment(id)].concat()),
                    None => ("POST", ["/api/builds/", &segment(&build), "/issues"].concat()),
                };
                let done = if issue.is_some() { "data-saved" } else { "data-sent" };
                let (held, root, content) = (held.clone(), root.clone(), content.clone());
                spawn_local(async move {
                    let sent = JsValue::from_str(&body.to_string());
                    let answer =
                        api::raw(method, &to, Some(sent), &[("content-type", "application/json")], Some(15_000)).await;
                    BUSY.set(false);
                    let Some(form) = find::<Element>(&content, "[data-bi-form]") else { return };
                    match answer {
                        Ok(said) if said.ok() => {
                            toast::success(attr(&form, done));
                            let _ = lazy::dialog_close(held).await;
                            redraw(root);
                        }
                        answer => {
                            let reason = answer.ok().and_then(|said| said.body["reason"].as_str().map(str::to_owned));
                            let name = match reason.as_deref() {
                                Some(r @ ("blocked" | "banned" | "daily-cap" | "closed" | "invalid")) => {
                                    ["data-", r].concat()
                                }
                                _ => "data-failed".to_owned(),
                            };
                            if let Some(line) = find::<Element>(&form, "[data-problem]") {
                                line.set_text_content(Some(&attr(&form, &name)));
                                set_attr(&line, "hidden", None);
                            }
                        }
                    }
                });
            }),
        )
        .await;
    });
}

fn fill(content: &Element, name: &str, held: &str) {
    let Some(field) = find::<Element>(content, &["[name=", name, "]"].concat()) else { return };
    if let Some(input) = field.dyn_ref::<web_sys::HtmlInputElement>() {
        input.set_value(held);
    } else if let Some(area) = field.dyn_ref::<web_sys::HtmlTextAreaElement>() {
        area.set_value(held);
    } else if let Some(select) = field.dyn_ref::<HtmlSelectElement>() {
        select.set_value(held);
    }
}

fn check(content: &Element) {
    let empty = value(content, "title").trim().is_empty() || value(content, "body").trim().is_empty();
    if let Some(send) = find::<Element>(content, "[type=submit]") {
        disable(&send, empty);
    }
}
