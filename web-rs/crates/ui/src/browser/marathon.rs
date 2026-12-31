//! The planner of /marathon: the list being written, saved, shared and taken away, and the schedule drawn again after
//! every change. A shared list's days are written in the reader's own words.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlButtonElement, HtmlInputElement, HtmlSelectElement, KeyboardEvent};

use super::dom::{act, all, esc, find, set_attr};
use super::{api, document, listen};
use crate::calc::marathon::{Item, MAX_ITEMS, day_of, editor, intro, schedule};
use crate::i18n::use_t;
use crate::islands::toast;

#[derive(Deserialize, Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
struct Saved {
    id: String,
    title: String,
    deadline: String,
    items: Vec<Item>,
    share_id: String,
}

#[derive(Deserialize)]
struct Lists {
    lists: Vec<Saved>,
}

#[derive(Deserialize)]
struct Made {
    id: String,
}

#[derive(Serialize)]
struct Payload<'a> {
    title: &'a str,
    deadline: &'a str,
    items: &'a [Item],
}

/// The reader's own day, as days since 1970.
fn today() -> i64 {
    let now = js_sys::Date::new_0();
    let text = format!("{}-{}-{}", now.get_full_year(), now.get_month() + 1, now.get_date());
    day_of(&text).unwrap_or_default()
}

/// Writes each day of the schedule as the reader's language does.
fn days(within: &Element) {
    let lang = crate::i18n::Locale::current().code;
    let options = js_sys::Object::new();
    for (key, value) in [("weekday", "short"), ("month", "short"), ("day", "numeric"), ("timeZone", "UTC")] {
        let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
    }
    for time in all::<Element>(within, "time[data-day]") {
        let Some(at) = time.get_attribute("datetime") else { continue };
        let at = js_sys::Date::new(&at.into());
        time.set_text_content(Some(&String::from(at.to_locale_date_string(lang, &options))));
    }
}

fn draw(within: &Element, items: &[Item], deadline: &str) {
    if let Some(out) = find::<Element>(within, ".mr-out") {
        out.set_inner_html(&schedule(items, deadline, today()));
        days(&out);
    }
}

struct Planner {
    stage: Element,
    saved: RefCell<Vec<Saved>>,
    /// An empty id is a list not saved yet.
    draft: RefCell<Saved>,
    busy: Cell<bool>,
}

fn input(stage: &Element, name: &str) -> Option<HtmlInputElement> {
    find(stage, &["input[name=", name, "]"].concat())
}

impl Planner {
    fn button(&self, name: &str) -> Option<HtmlButtonElement> {
        find(&self.stage, &["[data-act=", name, "]"].concat())
    }

    /// The rows, the schedule and what the buttons allow.
    fn redraw(&self) {
        let draft = self.draft.borrow();
        if let Some(list) = find::<Element>(&self.stage, ".mr-items") {
            list.set_inner_html(&editor(&draft.items));
        }
        if let Some(add) = find::<Element>(&self.stage, ".mr-add") {
            set_attr(&add, "hidden", (draft.items.len() >= MAX_ITEMS).then_some(""));
        }
        draw(&self.stage, &draft.items, &draft.deadline);
        drop(draft);
        self.allow();
    }

    fn allow(&self) {
        let draft = self.draft.borrow();
        if let Some(save) = self.button("save") {
            save.set_disabled(self.busy.get() || draft.items.is_empty() || draft.deadline.is_empty());
        }
        for name in ["delete", "share"] {
            if let Some(button) = self.button(name) {
                set_attr(&button, "hidden", draft.id.is_empty().then_some(""));
            }
        }
    }

    /// Puts the draft into the fields, and the lists into the picker.
    fn show(&self) {
        let draft = self.draft.borrow().clone();
        if let Some(title) = input(&self.stage, "title") {
            title.set_value(&draft.title);
        }
        if let Some(deadline) = input(&self.stage, "deadline") {
            deadline.set_value(&draft.deadline);
        }
        if let Some(select) = find::<HtmlSelectElement>(&self.stage, "select") {
            let option =
                |id: &str, name: &str| [r#"<option value=""#, &esc(id), "\">", &esc(name), "</option>"].concat();
            let mut options = String::new();
            if draft.id.is_empty() {
                options += &option("", use_t("f-tools").s("marathon-unsaved", "Unsaved list"));
            }
            for list in self.saved.borrow().iter() {
                options += &option(&list.id, &list.title);
            }
            select.set_inner_html(&options);
            select.set_value(&draft.id);
        }
        self.redraw();
    }

    fn add(&self) {
        let (Some(title), Some(minutes)) = (input(&self.stage, "item"), input(&self.stage, "minutes")) else { return };
        let name = title.value().trim().to_owned();
        let long = minutes.value_as_number();
        if name.is_empty() || !long.is_finite() || long < 1.0 || self.draft.borrow().items.len() >= MAX_ITEMS {
            return;
        }
        // The most a saved list takes (`marathonItemSchema`); the browser says so beside the field.
        if long > 2000.0 {
            minutes.report_validity();
            return;
        }
        self.draft.borrow_mut().items.push(Item { title: name, minutes: long.round() as u32 });
        title.set_value("");
        self.redraw();
        let _ = title.focus();
    }

    fn change(&self, name: &str, at: usize) {
        {
            let items = &mut self.draft.borrow_mut().items;
            if at >= items.len() {
                return;
            }
            match name {
                "up" if at > 0 => items.swap(at, at - 1),
                "down" if at + 1 < items.len() => items.swap(at, at + 1),
                "remove" => {
                    items.remove(at);
                }
                _ => return,
            }
        }
        self.redraw();
        // Focus stays with the row that moved.
        let row = match name {
            "up" => at - 1,
            "down" => at + 1,
            _ => at,
        };
        let selector = format!("li[data-i=\"{row}\"] [data-act={name}]:not(:disabled), li[data-i=\"{row}\"] button");
        if let Some(button) = find::<web_sys::HtmlElement>(&self.stage, &selector) {
            let _ = button.focus();
        }
    }

    fn save(self: &Rc<Self>) {
        let draft = self.draft.borrow().clone();
        if self.busy.get() || draft.items.is_empty() || draft.deadline.is_empty() {
            return;
        }
        self.busy.set(true);
        self.allow();
        let planner = self.clone();
        spawn_local(async move {
            let t = use_t("f-tools");
            let title = match draft.title.trim() {
                "" => t.s("marathon-untitled", "My marathon"),
                title => title,
            };
            let payload = Payload { title, deadline: &draft.deadline, items: &draft.items };
            let done = planner.write(&draft.id, &payload).await;
            planner.busy.set(false);
            match done {
                Ok(()) => {
                    toast::success(t.s("marathon-saved", "List saved"));
                    planner.show();
                }
                Err(error) => {
                    let words = error.message.filter(|m| !m.is_empty());
                    toast::error(words.unwrap_or_else(|| t.s("marathon-save-failed", "Could not save").to_owned()));
                    planner.allow();
                }
            }
        });
    }

    async fn write(&self, id: &str, payload: &Payload<'_>) -> Result<(), api::ApiError> {
        if id.is_empty() {
            let made = api::send::<Made>("POST", "/api/marathon-lists", payload).await?;
            // The list is made: a second press must change it, not make another.
            self.draft.borrow_mut().id.clone_from(&made.id);
            // The share id is the server's to give; the lists are read again to learn it.
            let lists = api::get::<Lists>("/api/marathon-lists").await?.lists;
            if let Some(mine) = lists.iter().find(|l| l.id == made.id) {
                self.draft.replace(mine.clone());
            }
            self.saved.replace(lists);
        } else {
            let path = ["/api/marathon-lists/", id].concat();
            api::send::<Value>("PUT", &path, payload).await?;
            for list in self.saved.borrow_mut().iter_mut().filter(|l| l.id == id) {
                list.title = payload.title.to_owned();
                list.deadline = payload.deadline.to_owned();
                list.items = payload.items.to_vec();
            }
        }
        Ok(())
    }

    fn delete(self: &Rc<Self>) {
        let id = self.draft.borrow().id.clone();
        if id.is_empty() || self.busy.replace(true) {
            return;
        }
        let planner = self.clone();
        spawn_local(async move {
            let gone = api::act::<Value>("DELETE", &["/api/marathon-lists/", &id].concat()).await.is_ok();
            planner.busy.set(false);
            if !gone {
                toast::error(use_t("f-tools").s("marathon-delete-failed", "Could not delete"));
                return planner.allow();
            }
            planner.saved.borrow_mut().retain(|l| l.id != id);
            let next = planner.saved.borrow().first().cloned().unwrap_or_default();
            planner.draft.replace(next);
            planner.show();
        });
    }

    fn share(&self) {
        let share = self.draft.borrow().share_id.clone();
        if share.is_empty() {
            return;
        }
        let url = [window().location().origin().unwrap_or_default(), "/marathon/".into(), share].concat();
        super::post::copy(&url);
    }
}

fn planner(stage: Element) {
    let saved: Vec<Saved> =
        stage.get_attribute("data-planner").and_then(|d| serde_json::from_str(&d).ok()).unwrap_or_default();
    let draft = saved.first().cloned().unwrap_or_default();
    let planner = Rc::new(Planner {
        stage: stage.clone(),
        saved: RefCell::new(saved),
        draft: RefCell::new(draft),
        busy: Cell::new(false),
    });
    planner.redraw();

    let on = planner.clone();
    listen(&stage, "click", false, move |event: Event| {
        let Some(name) = act(&event) else { return };
        match name.as_str() {
            "new" => {
                on.draft.replace(Saved::default());
                on.show();
            }
            "delete" => on.delete(),
            "add" => on.add(),
            "save" => on.save(),
            "share" => on.share(),
            "up" | "down" | "remove" => {
                let row = event.target().and_then(|t| t.dyn_into::<Element>().ok()?.closest("li[data-i]").ok()?);
                if let Some(at) = row.and_then(|r| r.get_attribute("data-i")?.parse().ok()) {
                    on.change(&name, at);
                }
            }
            _ => {}
        }
    });
    let on = planner.clone();
    listen(&stage, "input", false, move |_| {
        {
            let mut draft = on.draft.borrow_mut();
            if let Some(title) = input(&on.stage, "title") {
                draft.title = title.value();
            }
            let Some(deadline) = input(&on.stage, "deadline") else { return };
            if draft.deadline == deadline.value() {
                return;
            }
            draft.deadline = deadline.value();
        }
        draw(&on.stage, &on.draft.borrow().items, &on.draft.borrow().deadline);
        on.allow();
    });
    let on = planner.clone();
    listen(&stage, "change", false, move |event: Event| {
        let Some(select) = event.target().and_then(|t| t.dyn_into::<HtmlSelectElement>().ok()) else { return };
        let chosen = on.saved.borrow().iter().find(|l| l.id == select.value()).cloned();
        if let Some(chosen) = chosen {
            on.draft.replace(chosen);
            on.show();
        }
    });
    let on = planner.clone();
    listen(&stage, "keydown", false, move |event: Event| {
        let in_item = event
            .target()
            .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
            .is_some_and(|i| i.name() == "item" || i.name() == "minutes");
        let key: &KeyboardEvent = event.unchecked_ref();
        if in_item && key.key() == "Enter" && !key.is_composing() {
            on.add();
        }
    });
}

pub fn attach() {
    let Ok(Some(page)) = document().query_selector(".mr-page") else { return };
    if let Some(stage) = find::<Element>(&page, "[data-planner]") {
        planner(stage);
    }
    if let Some(list) = find::<Element>(&page, "[data-shared]") {
        let items: Vec<Item> =
            list.get_attribute("data-shared").and_then(|d| serde_json::from_str(&d).ok()).unwrap_or_default();
        let deadline = list.get_attribute("data-deadline").unwrap_or_default();
        if let Some(line) = find::<Element>(&list, ".mr-intro") {
            line.set_text_content(Some(&intro(items.len(), &deadline)));
        }
        draw(&list, &items, &deadline);
    }
}
