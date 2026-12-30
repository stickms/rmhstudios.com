//! The saving heart, the save button with its price-drop switch, and the private note (`FavoriteButton.tsx`,
//! `FavoriteNote.tsx`), wherever they are drawn inside `root`.

use std::rc::Rc;

use serde_json::{Value, json};
use site_ui::browser::{api, dom};
use site_ui::islands::dialogs;
use wasm_bindgen::JsCast;
use web_sys::{Element, KeyboardEvent};

use super::{
    attr, confirmed_over, encoded, failed, field, on, pressed, set_hidden, set_text, set_value, value, word, words,
};

fn favorite_path(id: &str) -> String {
    format!("/api/homes/listings/{}/favorite", encoded(id))
}

async fn favorite(id: &str, on: bool) -> Result<(), api::ApiError> {
    api::act::<Value>(if on { "POST" } else { "DELETE" }, &favorite_path(id)).await.map(drop)
}

fn class(element: &Element, names: &[&str], on: bool) {
    let list = element.class_list();
    for name in names {
        let _ = list.toggle_with_force(name, on);
    }
}

fn paint_heart(button: &Element, on: bool) {
    dom::set_attr(button, "aria-pressed", Some(if on { "true" } else { "false" }));
    dom::set_attr(button, "aria-label", Some(&attr(button, if on { "data-unsave" } else { "data-save" })));
    if let Some(svg) = dom::find::<Element>(button, "svg") {
        class(&svg, &["fill-site-danger", "text-site-danger"], on);
    }
}

fn paint_save(button: &Element, on: bool) {
    dom::set_attr(button, "aria-pressed", Some(if on { "true" } else { "false" }));
    class(button, &["border-site-danger/40", "text-site-danger", "hover:bg-site-danger/10"], on);
    set_text(button, "[data-slot=\"button-label\"]", &attr(button, if on { "data-saved" } else { "data-save" }));
    if let Some(svg) = dom::find::<Element>(button, "svg") {
        class(&svg, &["fill-site-danger", "text-site-danger"], on);
    }
}

fn busy(button: &Element, yes: bool) {
    dom::set_attr(button, "disabled", yes.then_some(""));
    dom::set_attr(button, "aria-busy", yes.then_some("true"));
}

/// Called once a listing was saved or unsaved.
pub type Saved = Rc<dyn Fn(&str, bool)>;

pub fn run(root: &Element, saved: Saved) {
    let at = root.clone();
    on(root, "click", move |event| {
        if let Some(button) = pressed(&event, "[data-heart]") {
            event.prevent_default();
            let (id, next) = (attr(&button, "data-heart"), attr(&button, "aria-pressed") != "true");
            paint_heart(&button, next);
            busy(&button, true);
            let saved = saved.clone();
            leptos::task::spawn_local(async move {
                match favorite(&id, next).await {
                    Ok(()) => saved(&id, next),
                    Err(error) => {
                        paint_heart(&button, !next);
                        failed(&error, &attr(&button, "data-failed"));
                    }
                }
                busy(&button, false);
            });
        } else if let Some(button) = pressed(&event, "[data-save-full]") {
            let (id, next) = (attr(&button, "data-save-full"), attr(&button, "aria-pressed") != "true");
            let (at, saved) = (at.clone(), saved.clone());
            leptos::task::spawn_local(async move {
                let noted = dom::find::<Element>(&at, &format!("[data-note=\"{id}\"] [data-note-text]"))
                    .and_then(|p| p.text_content())
                    .is_some_and(|text| !text.is_empty());
                let words = words(&at, "data-words");
                if !next && noted {
                    let question = dialogs::Confirm {
                        title: word(&words, "unsaveTitle"),
                        description: Some(word(&words, "unsaveDesc")),
                        confirm_label: Some(word(&words, "unsaveConfirm")),
                        danger: true,
                        ..Default::default()
                    };
                    if !confirmed_over(&button, question).await {
                        return;
                    }
                }
                paint_save(&button, next);
                busy(&button, true);
                match favorite(&id, next).await {
                    Ok(()) => {
                        if let Some(row) =
                            button.parent_element().and_then(|p| dom::find::<Element>(&p, "[data-alerts-row]"))
                        {
                            set_hidden(&row, !next);
                        }
                        for note in dom::all::<Element>(&at, &format!("[data-note=\"{id}\"]")) {
                            set_hidden(&note, !next);
                            if !next {
                                paint_note(&note, "");
                            }
                        }
                        saved(&id, next);
                    }
                    Err(error) => {
                        paint_save(&button, !next);
                        failed(&error, &attr(&button, "data-failed"));
                    }
                }
                busy(&button, false);
            });
        } else if let Some(button) = pressed(&event, "[data-alerts]") {
            let (id, next) = (attr(&button, "data-alerts"), attr(&button, "aria-checked") != "true");
            paint_switch(&button, next);
            busy(&button, true);
            leptos::task::spawn_local(async move {
                let path = format!("{}/alerts", favorite_path(&id));
                if let Err(error) = api::send::<Value>("PUT", &path, &json!({ "enabled": next })).await {
                    paint_switch(&button, !next);
                    failed(&error, &attr(&button, "data-failed"));
                }
                busy(&button, false);
            });
        } else if let Some(button) = pressed(&event, "[data-note-edit]")
            && let Ok(Some(note)) = button.closest("[data-note]")
        {
            edit(&note);
        }
    });
}

fn paint_switch(button: &Element, on: bool) {
    dom::set_attr(button, "aria-checked", Some(if on { "true" } else { "false" }));
    class(button, &["bg-site-accent"], on);
    if let Some(thumb) = button.first_element_child() {
        class(&thumb, &["translate-x-6", "rtl:-translate-x-6"], on);
        class(&thumb, &["translate-x-0"], !on);
    }
}

fn paint_note(note: &Element, text: &str) {
    set_text(note, "[data-note-text]", text);
    super::show(note, "[data-note-read]", !text.is_empty());
    super::show(note, "[data-note-empty]", text.is_empty());
}

/// Puts the editor where the note is: Enter and leaving save, Shift+Enter adds a line, Escape puts the old one back.
fn edit(note: &Element) {
    let Some(template) = dom::find::<web_sys::HtmlTemplateElement>(note, "[data-note-editor]") else { return };
    let Some(form) = template.content().first_element_child().and_then(|f| f.clone_node_with_deep(true).ok()) else {
        return;
    };
    let form: Element = form.unchecked_into();
    let Some(area) = dom::find::<Element>(&form, "textarea") else { return };
    let was = dom::find::<Element>(note, "[data-note-text]").and_then(|p| p.text_content()).unwrap_or_default();
    super::show(note, "[data-note-read], [data-note-empty]", false);
    let _ = note.append_child(&form);
    set_value(&area, &was);
    let count = {
        let form = form.clone();
        move |text: &str| {
            if let Some(line) = dom::find::<Element>(&form, "[data-note-count]") {
                let said = attr(&line, "data-note-count")
                    .replace("{{count}}", &text.chars().count().to_string())
                    .replace("{{max}}", "1000");
                line.set_text_content(Some(&said));
            }
        }
    };
    count(&was);
    dom::focus(&area);
    let end = was.encode_utf16().count();
    if let Ok(set) = js_sys::Reflect::get(&area, &"setSelectionRange".into()) {
        let _ = js_sys::Function::from(set).call2(&area, &(end as u32).into(), &(end as u32).into());
    }
    // Set once the edit has ended, so that the blur that follows does not write again.
    let done = Rc::new(std::cell::Cell::new(false));
    let close = {
        let (note, form, done) = (note.clone(), form.clone(), done.clone());
        Rc::new(move |text: &str| {
            done.set(true);
            form.remove();
            paint_note(&note, text);
        })
    };
    let save = {
        let (note, area, was, close, done) = (note.clone(), area.clone(), was.clone(), close.clone(), done.clone());
        Rc::new(move || {
            if done.get() || field(&area, "disabled").is_truthy() {
                return;
            }
            let draft = value(&area);
            if draft.trim() == was.trim() {
                close(&was);
                return;
            }
            dom::set_attr(&area, "disabled", Some(""));
            let (note, area, close) = (note.clone(), area.clone(), close.clone());
            let path = format!("{}/note", favorite_path(&attr(&note, "data-note")));
            leptos::task::spawn_local(async move {
                match api::send::<Value>("PUT", &path, &json!({ "note": draft })).await {
                    Ok(said) => close(said["note"].as_str().unwrap_or_default()),
                    Err(error) => {
                        dom::set_attr(&area, "disabled", None);
                        failed(&error, &attr(&note, "data-failed"));
                    }
                }
            });
        })
    };
    let typed = area.clone();
    on(&area, "input", move |_| count(&value(&typed)));
    let leaving = save.clone();
    on(&area, "blur", move |_| leaving());
    on(&area, "keydown", move |event| {
        let key: &KeyboardEvent = event.unchecked_ref();
        if key.key() == "Enter" && !key.shift_key() && !key.is_composing() {
            event.prevent_default();
            save();
        } else if key.key() == "Escape" {
            event.prevent_default();
            // Inside a dialog Escape ends the edit, not the dialog.
            event.stop_propagation();
            close(&was);
        }
    });
}
