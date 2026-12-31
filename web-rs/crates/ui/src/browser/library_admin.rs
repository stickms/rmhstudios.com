//! An admin's controls over the books of /library (`components/library/LibraryEditControls.tsx` and the dragging of
//! `app/routes/_site/library/index.tsx`): edit, move up and down or drag, curate, hide, delete. The server draws the
//! buttons under each card and the words for the dialogs.

use std::cell::RefCell;
use std::rc::Rc;

use leptos::prelude::*;
use serde::de::IgnoredAny;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{DragEvent, Element, Event, HtmlInputElement, HtmlTextAreaElement};

use super::dom::{all, esc, find, focus, set_attr};
use super::{api, lazy, library, listen};
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::dialogs::Confirm;
use crate::islands::toast;
use crate::ui::button::{DEFAULT, PRIMARY, html};

const CARD: &str = "li.lbc-card[data-id]";

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-library][data-admin]") else { return };
    let heard = root.clone();
    listen(&root, "click", false, move |event| click(&heard, &event));
    // Where a book stands is known when its controls are opened.
    listen(&root, "toggle", true, |event| {
        let Some(details) = target(&event).filter(|at| at.class_list().contains("lbc-admin")) else { return };
        let Ok(Some(card)) = details.closest(CARD) else { return };
        for (act, back) in [("book-up", true), ("book-down", false)] {
            if let Some(button) = find::<Element>(&details, &["[data-do=", act, "]"].concat()) {
                set_attr(&button, "disabled", beside(&card, back).is_none().then_some(""));
            }
        }
    });
    listen(&root, "contextmenu", false, |event| {
        let Some(card) = target(&event).and_then(|at| at.closest(CARD).ok().flatten()) else { return };
        let Some(details) = find::<Element>(&card, ".lbc-admin") else { return };
        event.prevent_default();
        set_attr(&details, "open", Some(""));
        if let Some(first) = find::<Element>(&details, "button:not([disabled])") {
            focus(&first);
        }
    });
    drag(&root);
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()
}

/// The book before or after `card` on its shelf, those a search hides aside.
fn beside(card: &Element, back: bool) -> Option<Element> {
    let next = |at: &Element| if back { at.previous_element_sibling() } else { at.next_element_sibling() };
    let mut at = next(card);
    while let Some(other) = at {
        if other.has_attribute("data-id") && !other.has_attribute("hidden") {
            return Some(other);
        }
        at = next(&other);
    }
    None
}

fn word(root: &Element, name: &str) -> String {
    find::<Element>(root, "[data-no-books]").and_then(|at| at.get_attribute(name)).unwrap_or_default()
}

fn path(id: &str) -> String {
    ["/api/admin/library/", &crate::address::segment(id)].concat()
}

/// Says where every book stands now; a refusal puts the shelves back as the server has them.
fn keep_order(root: &Element) {
    let ids: Vec<String> = all::<Element>(root, CARD).iter().filter_map(|c| c.get_attribute("data-id")).collect();
    let root = root.clone();
    leptos::task::spawn_local(async move {
        if api::send::<IgnoredAny>("POST", "/api/admin/library/reorder", &json!({ "ids": ids })).await.is_err() {
            library::redraw_books(&root).await;
        }
    });
}

fn click(root: &Element, event: &Event) {
    let Some(button) = target(event).and_then(|at| at.closest("button[data-do^=book-]").ok().flatten()) else { return };
    let Ok(Some(card)) = button.closest(CARD) else { return };
    let (Some(id), Some(act)) = (card.get_attribute("data-id"), button.get_attribute("data-do")) else { return };
    match act.as_str() {
        "book-up" | "book-down" => {
            let back = act == "book-up";
            let Some(other) = beside(&card, back) else { return };
            let moved = if back { other.before_with_node_1(&card) } else { other.after_with_node_1(&card) };
            if moved.is_ok() {
                // Moving it took the focus away.
                set_attr(&button, "disabled", beside(&card, back).is_none().then_some(""));
                focus(&button);
                keep_order(root);
            }
        }
        "book-edit" => edit(root.clone(), &card, id),
        "book-curate" => patch(root.clone(), id, json!({ "official": !card.has_attribute("data-curated") })),
        "book-hide" => patch(root.clone(), id, json!({ "hidden": !card.has_attribute("data-hidden") })),
        "book-delete" => {
            let root = root.clone();
            let question = Confirm {
                title: word(&root, "data-delete"),
                confirm_label: Some(word(&root, "data-delete-label")),
                danger: true,
                ..Confirm::default()
            };
            leptos::task::spawn_local(async move {
                let Ok(asked) = lazy::confirm(question).await else { return };
                if !asked.await {
                    return;
                }
                match api::act::<IgnoredAny>("DELETE", &path(&id)).await {
                    Ok(_) => library::redraw_books(&root).await,
                    Err(error) => {
                        toast::error(error.message.unwrap_or_else(|| word(&root, "data-delete-failed")));
                    }
                }
            });
        }
        _ => {}
    }
}

fn patch(root: Element, id: String, change: Value) {
    leptos::task::spawn_local(async move {
        match api::send::<IgnoredAny>("PATCH", &path(&id), &change).await {
            Ok(_) => library::redraw_books(&root).await,
            Err(error) => {
                toast::error(error.message.unwrap_or_else(|| word(&root, "data-failed")));
            }
        }
    });
}

/// "Edit metadata": the title, the description and whether it is curated.
fn edit(root: Element, card: &Element, id: String) {
    let word = |name: &str| esc(&word(&root, name));
    let field = |label: &str, inner: String| {
        ["<label class=\"grid gap-2 text-sm font-medium\">", label, &inner, "</label>"].concat()
    };
    let title = card.get_attribute("data-title").unwrap_or_default();
    let title = [
        "<input data-slot=\"input\" data-autofocus name=\"title\" maxlength=\"200\" class=\"h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text\" value=\"",
        &esc(&title),
        "\">",
    ]
    .concat();
    let about = [
        "<textarea data-slot=\"textarea\" name=\"about\" maxlength=\"1000\" rows=\"3\" class=\"w-full rounded-site border border-site-border bg-site-surface px-3 py-2 text-base sm:text-sm text-site-text\">",
        &esc(&card.get_attribute("data-about").unwrap_or_default()),
        "</textarea>",
    ]
    .concat();
    let checked = if card.has_attribute("data-curated") { " checked" } else { "" };
    let body = [
        "<form class=\"grid gap-5\"><div class=\"",
        dialog::HEADER,
        "\"><h2 data-dialog-title class=\"t-heading\">",
        &word("data-edit"),
        "</h2></div>",
        &field(&word("data-label-title"), title),
        &field(&word("data-label-about"), about),
        "<label class=\"flex min-h-11 items-center gap-3 text-sm\"><input type=\"checkbox\" data-slot=\"checkbox\" name=\"curated\"",
        checked,
        ">",
        &word("data-curated-label"),
        "</label><p class=\"text-sm text-site-danger\" role=\"alert\" data-error hidden></p><div class=\"",
        dialog::FOOTER,
        "\">",
        &html("default", "default", DEFAULT, "dismiss", &self::word(&root, "data-cancel")).replace("<button ", "<button type=\"button\" "),
        &html("primary", "default", PRIMARY, "save", &self::word(&root, "data-save")),
        "</div></form>",
    ]
    .concat();
    let Some(open) = Dialog::open(Look { described: false, ..Look::new(dialog::SM_LG) }, &body, || {}) else { return };
    let content = open.content().clone();
    let saving = Rc::new(RefCell::new(false));
    open.on("input", |content, _| {
        let empty = find::<HtmlInputElement>(content, "[name=title]").is_some_and(|at| at.value().trim().is_empty());
        if let Some(save) = find::<Element>(content, "[data-act=save]") {
            set_attr(&save, "disabled", empty.then_some(""));
        }
    });
    let dialog = open.clone();
    listen(&content, "submit", false, move |event| {
        event.prevent_default();
        let content = dialog.content().clone();
        let value = |name: &str| find::<HtmlInputElement>(&content, name).map(|at| at.value()).unwrap_or_default();
        let title = value("[name=title]").trim().to_owned();
        let about = find::<HtmlTextAreaElement>(&content, "[name=about]").map(|at| at.value()).unwrap_or_default();
        let curated = find::<HtmlInputElement>(&content, "[name=curated]").is_some_and(|at| at.checked());
        let said = |text: &str| {
            if let Some(at) = find::<Element>(&content, "[data-error]") {
                at.set_text_content(Some(text));
                set_attr(&at, "hidden", text.is_empty().then_some(""));
            }
        };
        if title.is_empty() {
            said(&self::word(&root, "data-required"));
            return;
        }
        if saving.replace(true) {
            return;
        }
        said("");
        let button = find::<Element>(&content, "[data-act=save]");
        let label = |name: &str, disabled: bool| {
            if let Some(button) = &button {
                button.set_text_content(Some(&self::word(&root, name)));
                set_attr(button, "disabled", disabled.then_some(""));
            }
        };
        label("data-saving", true);
        let (root, dialog, saving, id) = (root.clone(), dialog.clone(), saving.clone(), id.clone());
        let change = json!({ "title": title, "description": about.trim(), "official": curated });
        leptos::task::spawn_local(async move {
            match api::send::<IgnoredAny>("PATCH", &path(&id), &change).await {
                Ok(_) => {
                    dialog.close();
                    library::redraw_books(&root).await;
                }
                Err(error) => {
                    saving.replace(false);
                    let content = dialog.content();
                    if let Some(at) = find::<Element>(content, "[data-error]") {
                        at.set_text_content(Some(&error.message.unwrap_or_else(|| self::word(&root, "data-failed"))));
                        set_attr(&at, "hidden", None);
                    }
                    if let Some(button) = find::<Element>(content, "[data-act=save]") {
                        button.set_text_content(Some(&self::word(&root, "data-save")));
                        set_attr(&button, "disabled", None);
                    }
                }
            }
        });
    });
}

/// Dragging a card onto another of its shelf puts it there.
fn drag(root: &Element) {
    let held: Rc<RefCell<Option<Element>>> = Rc::default();
    let card = |event: &Event| target(event)?.closest(CARD).ok().flatten();
    let taken = held.clone();
    listen(root, "dragstart", false, move |event| {
        let Some(card) = card(&event) else { return };
        // Firefox starts a drag only with something in it.
        if let Some(data) = event.unchecked_ref::<DragEvent>().data_transfer() {
            let _ = data.set_data("text/plain", &card.get_attribute("data-id").unwrap_or_default());
        }
        set_attr(&card, "data-dragging", Some(""));
        taken.replace(Some(card));
    });
    let taken = held.clone();
    let whole = root.clone();
    listen(root, "dragover", false, move |event| {
        let held = taken.borrow();
        let (Some(held), Some(over)) = (held.as_ref(), card(&event)) else { return };
        if held.parent_element() != over.parent_element() {
            return;
        }
        event.prevent_default();
        for other in all::<Element>(&whole, "[data-over]") {
            set_attr(&other, "data-over", None);
        }
        if *held != over {
            set_attr(&over, "data-over", Some(""));
        }
    });
    let taken = held.clone();
    let whole = root.clone();
    listen(root, "drop", false, move |event| {
        let held = taken.borrow().clone();
        let (Some(held), Some(over)) = (held, card(&event)) else { return };
        if held == over || held.parent_element() != over.parent_element() {
            return;
        }
        event.prevent_default();
        // Going down the shelf it lands after, going up before: where the other was, either way.
        let down = held.compare_document_position(&over) & web_sys::Node::DOCUMENT_POSITION_FOLLOWING != 0;
        let moved = if down { over.after_with_node_1(&held) } else { over.before_with_node_1(&held) };
        if moved.is_ok() {
            keep_order(&whole);
        }
    });
    let whole = root.clone();
    listen(root, "dragend", false, move |_| {
        held.replace(None);
        for card in all::<Element>(&whole, "[data-over], [data-dragging]") {
            set_attr(&card, "data-over", None);
            set_attr(&card, "data-dragging", None);
        }
    });
}
