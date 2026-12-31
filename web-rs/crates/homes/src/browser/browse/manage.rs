//! The key cabinet: a key taken off its hook opens its card in the dialog, and saved homes are clipped to compare.

use std::cell::RefCell;
use std::rc::Rc;

use leptos::prelude::*;
use serde_json::{Value, json};
use site_ui::browser::{api, dom};
use site_ui::islands::{dialogs, toast};
use web_sys::{Element, HtmlDialogElement};

use super::{
    attr, checked, common, confirmed_over, encoded, failed, here, lower_toasts, on, pressed, raise_toasts, set_hidden,
    set_text, swap, word, words,
};

const MAX: usize = 4;

struct Cabinet {
    root: Element,
    words: Value,
    dialog: HtmlDialogElement,
    /// The key whose card is up.
    open: RefCell<String>,
    picked: RefCell<Vec<String>>,
}

impl Cabinet {
    fn key(&self, key: &str) -> Option<Element> {
        dom::find(&self.root, &format!("li[data-key=\"{key}\"]"))
    }

    /// Focus to a key's own button. A redrawn row has a new one, which the dialog cannot return focus to.
    fn focus_key(&self, key: &str) {
        if let Some(tag) = self.key(key).and_then(|slot| dom::find::<Element>(&slot, ".km-tag")) {
            dom::focus(&tag);
        }
    }

    fn fill(&self) {
        let key = self.open.borrow().clone();
        let Some(slot) = self.key(&key) else {
            self.dialog.close();
            return;
        };
        let _ = slot.set_attribute("data-off", "true");
        let Some(template) = dom::find::<web_sys::HtmlTemplateElement>(&slot, "[data-card]") else { return };
        let Some(body) = dom::find::<Element>(&self.dialog, "[data-card-body]") else { return };
        body.set_inner_html(&template.inner_html());
        let _ = self.dialog.set_attribute("aria-label", &attr(&slot, "data-title"));
    }

    fn hang(&self) {
        let key = self.open.take();
        if let Some(slot) = self.key(&key) {
            dom::set_attr(&slot, "data-off", None);
        }
        if let Some(body) = dom::find::<Element>(&self.dialog, "[data-card-body]") {
            body.set_inner_html("");
        }
    }

    fn compare(&self) {
        let there: Vec<String> =
            dom::all::<Element>(&self.root, "[data-clip]").iter().map(|c| attr(c, "data-clip")).collect();
        self.picked.borrow_mut().retain(|id| there.contains(id));
        let picked = self.picked.borrow().clone();
        for clip in dom::all::<Element>(&self.root, "[data-clip]") {
            let on = picked.contains(&attr(&clip, "data-clip"));
            let _ = js_sys::Reflect::set(&clip, &"checked".into(), &on.into());
            dom::set_attr(&clip, "disabled", (!on && picked.len() >= MAX).then_some(""));
        }
        let enough = picked.len() >= 2;
        let said = if enough {
            word(&self.words, "count").replace("{{count}}", &picked.len().to_string()).replace("{{max}}", "4")
        } else {
            word(&self.words, "hint")
        };
        set_text(&self.root, "[data-compare-said]", &said);
        if let Some(go) = dom::find::<Element>(&self.root, "[data-compare-go]") {
            set_hidden(&go, !enough);
            go.set_text_content(Some(&word(&self.words, "compare").replace("{{count}}", &picked.len().to_string())));
            let _ = go.set_attribute("href", &format!("/homes/compare?ids={}", encoded(&picked.join(","))));
        }
        super::show(&self.root, "[data-compare-off]", !enough);
    }

    /// The rows as the server draws them now, and the open card from them.
    fn redraw(self: &Rc<Self>) {
        let at = self.clone();
        leptos::task::spawn_local(async move {
            if let Some(served) = dom::served(&here()).await {
                let held = document()
                    .active_element()
                    .filter(|e| e.class_list().contains("km-tag"))
                    .and_then(|e| e.closest("li[data-key]").ok().flatten())
                    .map(|slot| attr(&slot, "data-key"));
                swap(&at.root, &served, &["rows"]);
                if let Some(key) = held {
                    at.focus_key(&key);
                }
                at.compare();
                if !at.open.borrow().is_empty() {
                    at.fill();
                }
            }
        });
    }

    /// Sends a change to what a key stands for, then redraws.
    fn change(
        self: &Rc<Self>,
        method: &'static str,
        path: String,
        body: Option<Value>,
        done: Option<String>,
        not: String,
        close: bool,
    ) {
        let at = self.clone();
        leptos::task::spawn_local(async move {
            let answer = match &body {
                Some(body) => api::send::<Value>(method, &path, body).await,
                None => api::act::<Value>(method, &path).await,
            };
            match answer {
                Ok(_) => {
                    if let Some(done) = done {
                        toast::success(done);
                        raise_toasts();
                    }
                    if close {
                        at.dialog.close();
                    }
                    at.redraw();
                }
                Err(error) => failed(&error, &not),
            }
        });
    }
}

pub fn run(root: Element) {
    let Some(dialog) = dom::find::<HtmlDialogElement>(&root, "dialog.km-card") else { return };
    let at = Rc::new(Cabinet {
        words: words(&root, "data-words"),
        root: root.clone(),
        dialog: dialog.clone(),
        open: RefCell::default(),
        picked: RefCell::default(),
    });
    let gone = at.clone();
    common::run(
        &root,
        Rc::new(move |_, saved| {
            if !saved {
                gone.dialog.close();
            }
        }),
    );
    let closed = at.clone();
    on(&dialog, "close", move |_| {
        lower_toasts();
        if closed.dialog.has_attribute("data-asking") {
            return;
        }
        let key = closed.open.borrow().clone();
        let saved = key.starts_with("saved:");
        closed.hang();
        closed.focus_key(&key);
        // A note or the price switch may have changed on the card: the key and its template are drawn again.
        if saved {
            closed.redraw();
        }
    });
    let ticked = at.clone();
    on(&root, "change", move |event| {
        let Some(clip) = pressed(&event, "[data-clip]") else { return };
        let id = attr(&clip, "data-clip");
        {
            let mut picked = ticked.picked.borrow_mut();
            picked.retain(|had| *had != id);
            if checked(&clip) && picked.len() < MAX {
                picked.push(id);
            }
        }
        ticked.compare();
    });
    let cabinet = at.clone();
    on(&root, "click", move |event| {
        let words = &cabinet.words;
        let key = cabinet.open.borrow().clone();
        let id = key.split_once(':').map(|(_, id)| id.to_owned()).unwrap_or_default();
        let listing = format!("/api/homes/listings/{}", encoded(&id));
        if let Some(tag) = pressed(&event, ".km-tag") {
            let Ok(Some(slot)) = tag.closest("li[data-key]") else { return };
            *cabinet.open.borrow_mut() = attr(&slot, "data-key");
            cabinet.fill();
            let _ = cabinet.dialog.show_modal();
        } else if pressed(&event, ".km-hang").is_some() {
            cabinet.dialog.close();
        } else if let Some(plate) = pressed(&event, "[data-tab]") {
            let tab = attr(&plate, "data-tab");
            for other in dom::all::<Element>(&cabinet.root, "[data-tab]") {
                let lit = other == plate;
                dom::set_attr(&other, "aria-current", lit.then_some("true"));
                if let Ok(Some(row)) = other.closest(".km-row") {
                    let _ = row.class_list().toggle_with_force("is-lit", lit);
                }
            }
            if let Ok(history) = window().history() {
                let path =
                    if tab == "listings" { "/homes/manage".to_owned() } else { format!("/homes/manage?tab={tab}") };
                let _ = history.replace_state_with_url(&super::null(), "", Some(&path));
            }
            if let Ok(Some(row)) = plate.closest(".km-row") {
                let options = web_sys::ScrollIntoViewOptions::new();
                options.set_block(web_sys::ScrollLogicalPosition::Nearest);
                row.scroll_into_view_with_scroll_into_view_options(&options);
            }
        } else if pressed(&event, "[data-retry]").is_some() {
            cabinet.redraw();
        } else if let Some(button) = pressed(&event, "[data-set-status]") {
            let status = attr(&button, "data-set-status");
            let done = word(words, "marked").replace("{{status}}", &status.to_lowercase());
            cabinet.change(
                "PATCH",
                listing,
                Some(json!({ "status": status })),
                Some(done),
                word(words, "errStatus"),
                false,
            );
        } else if let Some(button) = pressed(&event, "[data-delete-listing]") {
            let cabinet = cabinet.clone();
            leptos::task::spawn_local(async move {
                let title = word(&cabinet.words, "deleteTitle");
                if confirmed_over(&button, dialogs::Confirm { title, danger: true, ..Default::default() }).await {
                    let (done, not) = (word(&cabinet.words, "deleted"), word(&cabinet.words, "errDelete"));
                    cabinet.change("DELETE", listing, None, Some(done), not, true);
                }
            });
        } else if let Some(button) = pressed(&event, "[data-watch-toggle]") {
            let active = button.get_attribute("aria-pressed").as_deref() != Some("true");
            let done = word(words, if active { "alertOn" } else { "alertOff" });
            let body = json!({ "id": id, "active": active });
            cabinet.change(
                "PATCH",
                "/api/homes/watches".to_owned(),
                Some(body),
                Some(done),
                word(words, "alertErr"),
                false,
            );
        } else if pressed(&event, "[data-watch-delete]").is_some() {
            let path = format!("/api/homes/watches?id={}", encoded(&id));
            cabinet.change("DELETE", path, None, None, word(words, "alertDelErr"), true);
        }
    });
}
