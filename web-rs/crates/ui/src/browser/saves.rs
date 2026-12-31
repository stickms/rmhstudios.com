//! /saves: turning to a folder, searching the notes, writing them, and the reminders.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::json;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, HtmlInputElement, HtmlTextAreaElement, KeyboardEvent};

use super::dom::{all, esc, find, set_attr};
use super::{api, listen};
use crate::address::segment;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::toast;
use crate::ui::button::{DEFAULT_SM, GHOST_SM};

const REMINDERS: &str = "__reminders";

#[derive(Clone)]
struct Saves {
    page: Element,
    folder: Rc<RefCell<String>>,
    asked: Rc<Cell<u32>>,
}

#[derive(Deserialize)]
struct Made {
    folder: Folder,
}

#[derive(Deserialize)]
struct Folder {
    id: String,
    name: String,
}

#[derive(Deserialize)]
struct Noted {
    note: Option<String>,
}

#[derive(Deserialize)]
struct Reminders {
    reminders: Vec<Reminder>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Reminder {
    id: String,
    url: String,
    label: String,
    #[serde(default)]
    note: Option<String>,
    remind_at: String,
}

pub fn attach() {
    let Ok(Some(page)) = document().query_selector("[data-saves]") else { return };
    let held = Saves { page: page.clone(), folder: Rc::default(), asked: Rc::default() };
    let saves = held.clone();
    listen(&page, "click", false, move |event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Ok(Some(button)) = target.closest("button") else { return };
        if let Some(folder) = button.get_attribute("data-folder") {
            return turn(&saves, folder);
        }
        if button.has_attribute("data-more") {
            return load(&saves, Some(button));
        }
        let row = button.closest(".file").ok().flatten();
        match (button.get_attribute("data-act").as_deref(), row) {
            (Some("new"), _) => naming(&saves, true),
            (Some("remove"), Some(row)) => remove(&saves, row),
            (Some("note"), Some(row)) => note(row, button),
            (Some("cancel-reminder"), Some(row)) => cancel_reminder(row),
            _ => {}
        }
    });
    let saves = held.clone();
    let waiting = Rc::new(Cell::new(0u32));
    listen(&page, "input", false, move |event| {
        let typed = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok());
        if typed.is_none_or(|input| !input.has_attribute("data-q")) {
            return;
        }
        waiting.set(waiting.get() + 1);
        let (mine, latest, saves) = (waiting.get(), waiting.clone(), saves.clone());
        set_timeout(
            move || {
                if latest.get() == mine && *saves.folder.borrow() != REMINDERS {
                    load(&saves, None);
                }
            },
            Duration::from_millis(300),
        );
    });
    let saves = held.clone();
    listen(&page, "submit", false, move |event| {
        event.prevent_default();
        new_folder(&saves);
    });
    let saves = held;
    listen(&page, "keydown", false, move |event| {
        let key = event.unchecked_ref::<KeyboardEvent>();
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if key.key() == "Escape" && target.closest("[data-new-folder]").is_ok_and(|f| f.is_some()) {
            naming(&saves, false);
        }
    });
}

fn show(page: &Element, selector: &str, on: bool) {
    if let Some(found) = find::<Element>(page, selector) {
        set_attr(&found, "hidden", (!on).then_some(""));
    }
}

fn naming(saves: &Saves, on: bool) {
    show(&saves.page, "[data-new-folder]", on);
    show(&saves.page, ".box-new", !on);
    let selector = if on { "[data-new-folder] input" } else { ".box-new" };
    if let Some(focus) = find::<HtmlElement>(&saves.page, selector) {
        let _ = focus.focus();
    }
}

fn new_folder(saves: &Saves) {
    let Some(input) = find::<HtmlInputElement>(&saves.page, "[data-new-folder] input") else { return };
    let name = input.value().trim().to_owned();
    if name.is_empty() {
        return;
    }
    let saves = saves.clone();
    spawn_local(async move {
        let t = use_t("c-saves");
        match api::send::<Made>("POST", "/api/saves/folders", &json!({ "name": name })).await {
            Ok(made) => {
                let Folder { id, name } = made.folder;
                let html = [
                    r#"<button type="button" data-folder=""#,
                    &esc(&id),
                    r#"" aria-pressed="false"><span dir="auto">"#,
                    &esc(&name),
                    r#"</span><span class="box-count">0</span></button>"#,
                ]
                .concat();
                if let Some(before) = find::<Element>(&saves.page, "[data-folder='__reminders']") {
                    let _ = before.insert_adjacent_html("beforebegin", &html);
                }
                input.set_value("");
                naming(&saves, false);
                toast::success(t.s("folder-created", "Folder created"));
            }
            Err(_) => {
                toast::error(t.s("folder-error", "Couldn't create the folder"));
            }
        }
    });
}

fn turn(saves: &Saves, folder: String) {
    for tab in all::<Element>(&saves.page, "[data-folder]") {
        let on = tab.get_attribute("data-folder").as_deref() == Some(&folder);
        set_attr(&tab, "aria-pressed", Some(if on { "true" } else { "false" }));
    }
    let reminders = folder == REMINDERS;
    *saves.folder.borrow_mut() = folder;
    show(&saves.page, ".box-find", !reminders);
    if reminders {
        show(&saves.page, "[data-more]", false);
        show(&saves.page, "[data-none]", false);
        remind(saves);
    } else {
        load(saves, None);
    }
}

fn load(saves: &Saves, more: Option<Element>) {
    let cursor = more.as_ref().and_then(|m| m.get_attribute("data-more"));
    if let Some(button) = &more {
        set_attr(button, "disabled", Some(""));
    }
    let folder = saves.folder.borrow().clone();
    let q = find::<HtmlInputElement>(&saves.page, "[data-q]").map(|i| i.value()).unwrap_or_default();
    let mut path = "/api/rs/saves-rows?folder=".to_owned() + &segment(&folder) + "&q=" + &segment(q.trim());
    if let Some(cursor) = &cursor {
        path = [&path, "&cursor=", &segment(cursor)].concat();
    }
    saves.asked.set(saves.asked.get() + 1);
    let (mine, saves) = (saves.asked.get(), saves.clone());
    spawn_local(async move {
        let answer = api::part(&path).await;
        if saves.asked.get() != mine {
            return;
        }
        let holder = document().create_element("template").ok();
        let (Ok(html), Some(holder)) = (answer, holder) else {
            if let Some(button) = more {
                let _ = button.remove_attribute("disabled");
            }
            toast::error(use_t("c-saves").s("load-error", "Couldn't load your saves"));
            return;
        };
        let holder: web_sys::HtmlTemplateElement = holder.unchecked_into();
        holder.set_inner_html(&html);
        let content = holder.content();
        let rows = content.query_selector("[data-rows]").ok().flatten().map(|r| r.inner_html()).unwrap_or_default();
        let next = content.query_selector("[data-next]").ok().flatten().and_then(|n| n.get_attribute("data-next"));
        let Some(list) = find::<Element>(&saves.page, ".files") else { return };
        if cursor.is_some() {
            let _ = list.insert_adjacent_html("beforeend", &rows);
        } else {
            list.set_inner_html(&rows);
        }
        show(&saves.page, "[data-none]", list.child_element_count() == 0);
        match (find::<Element>(&saves.page, "[data-more]"), next) {
            (Some(button), Some(next)) => {
                set_attr(&button, "data-more", Some(&next));
                let _ = button.remove_attribute("disabled");
                let _ = button.remove_attribute("hidden");
            }
            (Some(button), None) => set_attr(&button, "hidden", Some("")),
            (None, Some(next)) => {
                let html = [
                    r#"<button type="button" data-slot="button" data-variant="default" class=""#,
                    crate::ui::button::DEFAULT,
                    r#"" data-more=""#,
                    &esc(&next),
                    "\">",
                    &esc(use_t("c-saves").s("load-more", "Load more")),
                    "</button>",
                ]
                .concat();
                if let Some(held) = find::<Element>(&saves.page, ".box") {
                    let _ = held.insert_adjacent_html("beforeend", &html);
                }
            }
            (None, None) => {}
        }
    });
}

fn remove(saves: &Saves, row: Element) {
    let (kind, id) = (row.get_attribute("data-type"), row.get_attribute("data-id"));
    let wish = find::<Element>(&saves.page, ".files-wish").is_some();
    let path = if wish { "/api/wishlist" } else { "/api/saves" };
    let body = json!({ "entityType": kind, "entityId": id });
    let next = row.next_element_sibling().or_else(|| row.previous_element_sibling());
    let list = row.parent_element();
    row.remove();
    if let Some(link) = next.and_then(|row| find::<HtmlElement>(&row, "a, button")) {
        let _ = link.focus();
    }
    if let Some(list) = list {
        show(&saves.page, "[data-none]", list.child_element_count() == 0);
    }
    spawn_local(async move {
        if api::send::<serde::de::IgnoredAny>("DELETE", path, &body).await.is_err() && wish {
            toast::error(use_t("c-wishlist").s("error", "Couldn't update your wishlist"));
        }
    });
}

/// "Add a note": the words give way to a field, in place.
fn note(row: Element, button: Element) {
    let t = use_t("f-posts-plus");
    let had = button.get_attribute("data-note").unwrap_or_default();
    let html = [
        r#"<form class="file-edit"><textarea data-slot="textarea" rows="2" maxlength="500" aria-label=""#,
        &esc(t.s("note-label", "Private note")),
        r#"" placeholder=""#,
        &esc(t.s("note-placeholder", "Why did you save this? Only you can see it.")),
        "\">",
        &esc(&had),
        r#"</textarea><div><button type="submit" data-slot="button" data-variant="default" class=""#,
        DEFAULT_SM,
        "\">",
        &esc(t.s("note-save", "Save note")),
        r#"</button><button type="button" data-slot="button" data-variant="ghost" class=""#,
        GHOST_SM,
        r#"" data-cancel>"#,
        &esc(t.s("cancel", "Cancel")),
        "</button></div></form>",
    ]
    .concat();
    let Some(form) = super::dom::build(&html) else { return };
    set_attr(&button, "hidden", Some(""));
    let _ = row.append_child(&form);
    let Some(field) = find::<HtmlTextAreaElement>(&form, "textarea") else { return };
    let _ = field.focus();
    let shut = {
        let (form, button) = (form.clone(), button.clone());
        move || {
            form.remove();
            let _ = button.remove_attribute("hidden");
            let _ = button.unchecked_ref::<HtmlElement>().focus();
        }
    };
    let close = shut.clone();
    listen(&form, "click", false, move |event| {
        let at = event.target().and_then(|t| t.dyn_into::<Element>().ok());
        if at.is_some_and(|at| at.closest("[data-cancel]").is_ok_and(|c| c.is_some())) {
            close();
        }
    });
    let close = shut.clone();
    let held = form.clone();
    listen(&form, "keydown", false, move |event| {
        let key = event.unchecked_ref::<KeyboardEvent>();
        if key.key() == "Escape" {
            close();
        } else if key.key() == "Enter" && (key.meta_key() || key.ctrl_key()) {
            event.prevent_default();
            let _ = held.unchecked_ref::<web_sys::HtmlFormElement>().request_submit();
        }
    });
    listen(&form, "submit", false, move |event| {
        event.prevent_default();
        event.stop_propagation();
        let words = field.value().trim().to_owned();
        let body = json!({
            "entityType": row.get_attribute("data-type"),
            "entityId": row.get_attribute("data-id"),
            "note": (!words.is_empty()).then_some(words),
        });
        let (shut, button) = (shut.clone(), button.clone());
        spawn_local(async move {
            let t = use_t("f-posts-plus");
            match api::send::<Noted>("PUT", "/api/saves/note", &body).await {
                Ok(noted) => {
                    let note = noted.note.filter(|n| !n.is_empty());
                    set_attr(&button, "data-note", Some(note.as_deref().unwrap_or_default()));
                    if let Some(said) = find::<Element>(&button, "[data-note-words]") {
                        said.set_text_content(Some(note.as_deref().unwrap_or_else(|| t.s("note-add", "Add a note"))));
                        set_attr(&said, "class", note.is_some().then_some("has"));
                    }
                    shut();
                }
                Err(_) => {
                    toast::error(t.s("note-save-failed", "Could not save the note"));
                }
            }
        });
    });
}

fn when(at: &str) -> String {
    let at = js_sys::Date::new(&at.into());
    let options = js_sys::Object::new();
    for (key, value) in
        [("weekday", "short"), ("month", "short"), ("day", "numeric"), ("hour", "numeric"), ("minute", "2-digit")]
    {
        let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
    }
    at.to_locale_string(super::page_locale().code, &options).into()
}

/// The pending reminders, soonest first, in the reader's own time.
fn remind(saves: &Saves) {
    let Some(list) = find::<Element>(&saves.page, ".files") else { return };
    list.set_inner_html(r#"<li class="wait" style="height:5rem"></li><li class="wait" style="height:5rem"></li>"#);
    saves.asked.set(saves.asked.get() + 1);
    let (mine, saves) = (saves.asked.get(), saves.clone());
    spawn_local(async move {
        let found = api::get::<Reminders>("/api/reminders").await.map(|r| r.reminders).unwrap_or_default();
        if saves.asked.get() != mine {
            return;
        }
        let t = use_t("c-saves");
        let rows: String = found
            .iter()
            .map(|r| {
                let note = r.note.as_deref().filter(|n| !n.is_empty()).map(|n| [" · ", n].concat());
                let meta = [when(&r.remind_at), note.unwrap_or_default()].concat();
                [
                    r#"<li class="file" data-id=""#,
                    &esc(&r.id),
                    r#""><div class="file-top"><a class="file-open" href=""#,
                    &esc(&super::localized(&r.url)),
                    r#""><span class="file-thumb" aria-hidden="true">"#,
                    &markup(Icon::AlarmClock, ""),
                    r#"</span><span class="file-words"><b dir="auto">"#,
                    &esc(&r.label),
                    r#"</b><span class="t-meta" dir="auto">"#,
                    &esc(&meta),
                    r#"</span></span></a><button type="button" data-slot="button" data-variant="ghost" class=""#,
                    GHOST_SM,
                    r#"" data-act="cancel-reminder">"#,
                    &esc(t.s("remind-cancel", "Cancel reminder")),
                    "</button></div></li>",
                ]
                .concat()
            })
            .collect();
        if rows.is_empty() {
            list.set_inner_html(
                &[
                    r#"<li class="box-said"><p class="t-heading">"#,
                    &esc(t.s("reminders-empty-title", "No reminders")),
                    "</p><p>",
                    &esc(t.s(
                        "reminders-empty-desc",
                        "Use \"Remind me\" on a post or notification to bring it back later.",
                    )),
                    "</p></li>",
                ]
                .concat(),
            );
        } else {
            list.set_inner_html(&rows);
        }
    });
}

fn cancel_reminder(row: Element) {
    let id = row.get_attribute("data-id").unwrap_or_default();
    let (list, after) = (row.parent_element(), row.next_element_sibling());
    row.remove();
    spawn_local(async move {
        let path = ["/api/reminders/", &segment(&id)].concat();
        if api::act::<serde::de::IgnoredAny>("DELETE", &path).await.is_err() {
            if let Some(list) = list {
                let _ = list.insert_before(&row, after.as_ref().map(|a| a.unchecked_ref()));
            }
            toast::error(use_t("c-saves").s("remind-cancel-error", "Couldn't cancel the reminder"));
        }
    });
}
