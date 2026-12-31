//! Keep and "Your copy" (`SaveControl.tsx`): signed in, the account's library; signed out, this browser, in the list
//! React writes (`rr-kept`), entry by entry, so nothing another build wrote is lost.

use std::cell::Cell;
use std::rc::Rc;

use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlInputElement, HtmlTextAreaElement, KeyboardEvent};

use super::super::dom::{all, find, focus, set_attr};
use super::super::{api, listen, storage};
use crate::address::href;
use crate::calc::research::library::{KEPT_KEY, keeps, tidy_tags, without};

const ITEM: &str = "/api/research/library/item";

#[derive(Deserialize)]
struct Item {
    item: Shelf,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Shelf {
    status: String,
    tags: Vec<String>,
    note: String,
    highlights: i64,
}

struct Keeper {
    page: Element,
    member: bool,
    box_: HtmlInputElement,
    id: String,
    busy: Cell<bool>,
}

fn stored() -> Value {
    storage::read_json::<Value>(KEPT_KEY)
        .filter(|v| v.get("v").and_then(Value::as_i64) == Some(1))
        .unwrap_or_else(|| json!({"v": 1, "d": []}))
}

pub fn attach(page: &Element) {
    let Some(box_) = find::<HtmlInputElement>(page, "[data-rr-keep]") else { return };
    let keeper = Rc::new(Keeper {
        page: page.clone(),
        member: page.has_attribute("data-rr-member"),
        id: box_.get_attribute("data-rr-keep").unwrap_or_default(),
        box_,
        busy: Cell::new(false),
    });
    if !keeper.member {
        restore(&keeper);
    }
    let held = keeper.clone();
    listen(&keeper.box_, "change", false, move |_| toggle(held.clone()));
    shelf(&keeper);
}

impl Keeper {
    fn shelf(&self) -> Option<Element> {
        find::<Element>(&self.page, "[data-rr-shelf]")
    }

    fn word(&self, name: &str) -> String {
        self.box_.get_attribute(name).unwrap_or_default()
    }

    fn say(&self, words: &str, trouble: bool) {
        if let Some(said) = find::<Element>(&self.page, "[data-rr-keep-said]") {
            said.set_text_content(Some(words));
        }
        if let Some(line) = find::<Element>(&self.page, "[data-rr-keep-trouble]") {
            line.set_text_content(Some(if trouble { words } else { "" }));
        }
    }

    /// The box, its word and "Your copy" say whether the paper is kept.
    fn show(&self, kept: bool) {
        self.box_.set_checked(kept);
        if let Some(text) = self.box_.parent_element().and_then(|l| find::<Element>(&l, ".pp-check-text")) {
            text.set_text_content(Some(&self.word(if kept { "data-kept-word" } else { "data-keep-word" })));
        }
        if let Some(copy) = find::<Element>(&self.page, "[data-rr-your-copy]") {
            set_attr(&copy, "hidden", (!kept).then_some(""));
        }
    }

    /// Writes the account's shelf, or a new one, into the fields.
    fn fill(&self, shelf: &Shelf) {
        let Some(holder) = self.shelf() else { return };
        let status = if shelf.status.is_empty() { "to_read" } else { &shelf.status };
        for radio in all::<HtmlInputElement>(&holder, "input[name=rr-shelf-status]") {
            radio.set_checked(radio.value() == status);
        }
        if let Some(note) = find::<HtmlTextAreaElement>(&holder, "[data-rr-note]") {
            note.set_value(&shelf.note);
        }
        draw_tags(&holder, &shelf.tags);
        set_attr(&self.box_, "data-highlights", Some(&shelf.highlights.to_string()));
    }
}

fn draw_tags(holder: &Element, tags: &[String]) {
    let Some(list) = find::<Element>(holder, "[data-rr-tags]") else { return };
    let html: String = tags
        .iter()
        .map(|tag| {
            let tag = super::esc(tag);
            [
                "<label class=\"pp-check\"><input type=\"checkbox\" class=\"pp-check-input\" checked data-rr-tag=\"", &tag,
                "\"><span class=\"pp-check-box\" aria-hidden=\"true\"></span><span class=\"pp-check-text\"><bdi dir=\"auto\">",
                &tag, "</bdi></span></label>",
            ]
            .concat()
        })
        .collect();
    list.set_inner_html(&html);
}

fn tags_of(holder: &Element) -> Vec<String> {
    all::<HtmlInputElement>(holder, "[data-rr-tag]")
        .iter()
        .filter(|t| t.checked())
        .filter_map(|t| t.get_attribute("data-rr-tag"))
        .collect()
}

/// A paper this browser keeps is shown as kept, with its shelf.
fn restore(keeper: &Keeper) {
    let Some(keep) = keeps(&stored()).into_iter().find(|k| k.id == keeper.id) else { return };
    keeper.show(true);
    keeper.fill(&Shelf { status: keep.status.to_owned(), tags: keep.tags, note: keep.note, highlights: 0 });
}

fn toggle(keeper: Rc<Keeper>) {
    // The box says what was so until the answer comes.
    let wanted = keeper.box_.checked();
    keeper.box_.set_checked(!wanted);
    if keeper.busy.get() {
        return;
    }
    keeper.say("", false);
    if !keeper.member {
        return browser_toggle(&keeper, wanted);
    }
    if !wanted && keeper.word("data-highlights").parse::<i64>().unwrap_or(0) > 0 {
        return ask(&keeper);
    }
    account(keeper, wanted);
}

fn account(keeper: Rc<Keeper>, keep: bool) {
    keeper.busy.set(true);
    set_attr(&keeper.box_, "aria-busy", Some("true"));
    spawn_local(async move {
        let done = if keep {
            api::send::<Item>("POST", "/api/research/library", &json!({ "id": keeper.id })).await.map(|a| Some(a.item))
        } else {
            api::act::<Value>("DELETE", &href(ITEM, &[("id", Some(&keeper.id))])).await.map(|_| None)
        };
        keeper.busy.set(false);
        set_attr(&keeper.box_, "aria-busy", None);
        match done {
            Ok(item) => {
                keeper.show(item.is_some());
                keeper.say(&keeper.word(if item.is_some() { "data-kept" } else { "data-unkept" }), false);
                if let Some(item) = item {
                    keeper.fill(&item);
                }
            }
            Err(_) => keeper.say(&keeper.word("data-failed"), true),
        }
    });
}

fn browser_toggle(keeper: &Keeper, keep: bool) {
    let mut list = stored();
    if !keep {
        storage::write_json(KEPT_KEY, &without(&list, &keeper.id));
        keeper.show(false);
        return keeper.say(&keeper.word("data-dropped"), false);
    }
    if keeps(&list).len() >= 200 {
        return keeper.say(&keeper.word("data-full"), true);
    }
    let Ok(rec) = serde_json::from_str::<Value>(&keeper.word("data-rec")) else {
        return keeper.say(&keeper.word("data-failed"), true);
    };
    let added = String::from(js_sys::Date::new_0().to_iso_string());
    let entry = json!({ "id": keeper.id, "rec": rec, "status": "to_read", "note": "", "tags": [], "page": null, "addedAt": added });
    if let Some(entries) = list.get_mut("d").and_then(Value::as_array_mut) {
        entries.insert(0, entry);
    }
    storage::write_json(KEPT_KEY, &list);
    if !keeps(&stored()).iter().any(|k| k.id == keeper.id) {
        return keeper.say(&keeper.word("data-blocked"), true);
    }
    keeper.show(true);
    keeper.fill(&Shelf::default());
    keeper.say(&keeper.word("data-kept-here"), false);
}

/// The dialog before a paper with highlights is taken out.
fn ask(keeper: &Keeper) {
    let Some(dialog) = find::<Element>(&keeper.page, "[data-rr-confirm]") else { return };
    set_attr(&dialog, "hidden", None);
    if let Some(leave) = find::<web_sys::HtmlElement>(&dialog, "[data-rr-leave]") {
        focus(&leave);
    }
}

fn close(keeper: &Keeper) {
    if let Some(dialog) = find::<Element>(&keeper.page, "[data-rr-confirm]") {
        set_attr(&dialog, "hidden", Some(""));
    }
    let _ = keeper.box_.focus();
}

/// One change of the shelf, written to the account or to this browser.
fn patch(keeper: &Rc<Keeper>, change: Value) {
    let Some(holder) = keeper.shelf() else { return };
    let said = find::<Element>(&holder, "[data-rr-shelf-said]");
    let (saved, failed, here) = (
        holder.get_attribute("data-saved"),
        holder.get_attribute("data-failed"),
        holder.get_attribute("data-kept-here"),
    );
    if keeper.member {
        let mut body = change;
        body["id"] = keeper.id.clone().into();
        spawn_local(async move {
            let ok = api::send::<Value>("PATCH", ITEM, &body).await.is_ok();
            if let Some(said) = said {
                said.set_text_content(if ok { saved.as_deref() } else { failed.as_deref() });
            }
        });
        return;
    }
    let mut list = stored();
    let entry = list
        .get_mut("d")
        .and_then(Value::as_array_mut)
        .and_then(|d| d.iter_mut().find(|e| e.get("id").and_then(Value::as_str) == Some(keeper.id.as_str())));
    if let (Some(entry), Some(change)) = (entry, change.as_object()) {
        for (key, value) in change {
            entry[key] = value.clone();
        }
        storage::write_json(KEPT_KEY, &list);
        if let Some(said) = said {
            said.set_text_content(here.as_deref());
        }
    }
}

fn shelf(keeper: &Rc<Keeper>) {
    let Some(holder) = keeper.shelf() else { return };
    let held = keeper.clone();
    listen(&holder, "change", false, move |event: Event| {
        let Some(control) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Some(holder) = held.shelf() else { return };
        if let Some(radio) = control.dyn_ref::<HtmlInputElement>().filter(|r| r.name() == "rr-shelf-status") {
            patch(&held, json!({ "status": radio.value() }));
        } else if control.has_attribute("data-rr-tag") {
            let tags = tags_of(&holder);
            draw_tags(&holder, &tags);
            patch(&held, json!({ "tags": tags }));
        } else if let Some(note) = control.dyn_ref::<HtmlTextAreaElement>() {
            patch(&held, json!({ "note": note.value() }));
        } else if control.has_attribute("data-rr-add-tag") {
            add_tag(&held);
        }
    });
    let held = keeper.clone();
    listen(&holder, "keydown", false, move |event: Event| {
        let Ok(key) = event.dyn_into::<KeyboardEvent>() else { return };
        if key.key() == "Escape" {
            return close(&held);
        }
        let adding =
            key.target().and_then(|t| t.dyn_into::<Element>().ok()).is_some_and(|e| e.has_attribute("data-rr-add-tag"));
        if adding && matches!(key.key().as_str(), "Enter" | ",") {
            key.prevent_default();
            add_tag(&held);
        }
    });
    let held = keeper.clone();
    listen(&holder, "click", false, move |event: Event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let is = |selector: &str| target.closest(selector).ok().flatten().is_some();
        if is("[data-rr-take-out]") {
            if held.member && held.word("data-highlights").parse::<i64>().unwrap_or(0) > 0 {
                ask(&held);
            } else if held.member {
                account(held.clone(), false);
            } else {
                browser_toggle(&held, false);
            }
        } else if is("[data-rr-take]") {
            close(&held);
            account(held.clone(), false);
        } else if is("[data-rr-leave]") || target.has_attribute("data-rr-confirm") {
            close(&held);
        }
    });
}

fn add_tag(keeper: &Rc<Keeper>) {
    let Some(holder) = keeper.shelf() else { return };
    let Some(field) = find::<HtmlInputElement>(&holder, "[data-rr-add-tag]") else { return };
    let draft = String::from(js_sys::JsString::from(field.value().as_str()).normalize("NFC"));
    field.set_value("");
    let had = tags_of(&holder);
    let mut all_tags = had.clone();
    all_tags.push(draft);
    let tags = tidy_tags(&all_tags);
    if tags == had {
        return;
    }
    draw_tags(&holder, &tags);
    patch(keeper, json!({ "tags": tags }));
}
