//! The frame's behaviour (`pages/shell.rs`): the menu, the dates and relative times written in the reader's language,
//! and the ladder's confirmation (`ui/confirm-dialog.tsx`, [`confirm`]).
#![allow(unsafe_code)] // `wasm_split`'s: it calls a function of another WebAssembly file.

use std::cell::Cell;
use std::rc::Rc;

use js_sys::{Array, Object, Reflect};
use leptos::prelude::*;
use site_ui::browser::dom::{self, on};
use wasm_bindgen::{JsCast, JsValue};
use wasm_split_helpers::{SplitLoaderError, wasm_split};
use web_sys::{Element, Event, HtmlDialogElement};

pub fn attach() {
    let Ok(Some(root)) = document().query_selector(".lx-root[data-lx]") else { return };
    leptos::task::spawn_local(async move {
        // A part that cannot be fetched leaves the page as the server drew it.
        let _ = load(root).await;
    });
}

#[wasm_split(ladder_shell, fallible)]
fn load(root: Element) -> Result<(), SplitLoaderError> {
    menu(&root);
    tell(&root);
    Ok(())
}

fn dialog_of(root: &Element) -> Option<HtmlDialogElement> {
    dom::find::<HtmlDialogElement>(root, "dialog.lx-menu")
}

fn set_menu(root: &Element, open: bool) {
    let Some(menu) = dialog_of(root) else { return };
    if open && !menu.open() {
        let _ = menu.show_modal();
    }
    if !open && menu.open() {
        menu.close();
    }
    if let Some(button) = dom::find::<Element>(root, "[data-lx-menu=open]") {
        let _ = button.set_attribute("aria-expanded", if open { "true" } else { "false" });
    }
}

fn menu(root: &Element) {
    let held = root.clone();
    std::mem::forget(on(root, "click", move |event: Event| {
        let target = event.target().and_then(|t| t.dyn_into::<Element>().ok());
        let Some(target) = target else { return };
        if let Ok(Some(button)) = target.closest("[data-lx-menu]") {
            set_menu(&held, button.get_attribute("data-lx-menu").as_deref() == Some("open"));
        } else if target.closest(".lx-menu__link").ok().flatten().is_some() {
            set_menu(&held, false);
        }
    }));
    if let Some(menu) = dialog_of(root) {
        let held = root.clone();
        std::mem::forget(on(&menu, "cancel", move |event: Event| {
            event.prevent_default();
            set_menu(&held, false);
        }));
    }
    // A page taken back from the history comes as it was left.
    let held = root.clone();
    let _ = window_event_listener_untyped("pageshow", move |_| set_menu(&held, false));
}

fn lang() -> String {
    document().document_element().and_then(|html| html.get_attribute("lang")).unwrap_or_else(|| "en".to_owned())
}

fn options(pairs: &[(&str, &str)]) -> Object {
    let options = Object::new();
    for (key, value) in pairs {
        let _ = Reflect::set(&options, &(*key).into(), &(*value).into());
    }
    options
}

/// `formatRelativeTime`, from now.
fn relative(at: &str) -> Option<String> {
    let then = js_sys::Date::new(&at.into()).get_time();
    if then.is_nan() {
        return None;
    }
    let seconds = ((then - js_sys::Date::now()) / 1000.0 + 0.5).floor();
    let (value, unit) =
        [("year", 31_536_000.0), ("month", 2_592_000.0), ("day", 86_400.0), ("hour", 3_600.0), ("minute", 60.0)]
            .into_iter()
            .find(|(_, size)| seconds.abs() >= *size)
            .map_or((seconds, "second"), |(unit, size)| ((seconds / size + 0.5).floor(), unit));
    let languages = Array::of1(&lang().into());
    let format = js_sys::Intl::RelativeTimeFormat::new(&languages, &options(&[("numeric", "auto")]));
    Some(format.format(value, unit).into())
}

/// Writes what the server could only write in UTC and English, under `root`.
pub fn tell(root: &Element) {
    for place in dom::all::<Element>(root, "[data-lx-when]") {
        let said = place.get_attribute("data-lx-when").as_deref().and_then(relative);
        if let (Some(said), Some(template)) = (said, place.get_attribute("data-lx-tpl")) {
            place.set_text_content(Some(&template.replace("{{when}}", &said)));
        }
    }
    for place in dom::all::<Element>(root, "[data-today]") {
        let Some(at) = place.get_attribute("data-today") else { continue };
        let date = js_sys::Date::new(&JsValue::from_str(&at));
        let form = options(&[("weekday", "long"), ("day", "numeric"), ("month", "long"), ("timeZone", "UTC")]);
        let said: String = date.to_locale_date_string(&lang(), &form).into();
        place.set_text_content(Some(&said));
    }
}

/// What [`confirm`] asks.
pub struct Question {
    pub title: String,
    pub description: Option<String>,
    /// None takes the frame's "Confirm" and "Cancel".
    pub confirm: Option<String>,
    pub cancel: Option<String>,
    pub danger: bool,
}

/// The ladder's confirmation (`ui/confirm-dialog.tsx`): true on confirm, false on cancel, Escape or a press on the
/// backdrop.
pub async fn confirm(question: Question) -> bool {
    let Ok(Some(root)) = document().query_selector(".lx-root") else { return false };
    let word = |own: Option<String>, attr: &str| own.unwrap_or_else(|| root.get_attribute(attr).unwrap_or_default());
    let button = |answer: &str, variant: &str, label: &str| {
        [
            r#"<button type="button" class="lx-btn" data-slot="lx-button" data-variant=""#,
            variant,
            r#"" data-size="default" data-answer=""#,
            answer,
            r#""><span class="contents">"#,
            &dom::esc(label),
            "</span></button>",
        ]
        .concat()
    };
    let description = question.description.map_or_else(String::new, |text| {
        [r#"<p id="lx-ask-text" class="lx-dialog__description">"#, &dom::esc(&text), "</p>"].concat()
    });
    let html = [
        r#"<dialog class="lx-dialog" aria-labelledby="lx-ask-title" aria-describedby="lx-ask-text"><div class="lx-dialog__plate"><div class="lx-dialog__header"><h2 id="lx-ask-title" class="lx-dialog__title">"#,
        &dom::esc(&question.title),
        "</h2>",
        &description,
        r#"</div><div class="lx-dialog__footer">"#,
        &button("no", "default", &word(question.cancel, "data-cancel")),
        &button("yes", if question.danger { "danger" } else { "primary" }, &word(question.confirm, "data-confirm")),
        "</div></div></dialog>",
    ]
    .concat();
    let Some(dialog) = dom::build(&html) else { return false };
    let dialog: HtmlDialogElement = dialog.unchecked_into();
    if root.append_child(&dialog).is_err() || dialog.show_modal().is_err() {
        dialog.remove();
        return false;
    }
    let yes = Rc::new(Cell::new(false));
    let mut listeners = Vec::new();
    let answered = js_sys::Promise::new(&mut |resolve, _| {
        let (yes, done) = (yes.clone(), resolve.clone());
        let own: Element = dialog.clone().into();
        listeners.push(on(&dialog, "click", move |event: Event| {
            let target = event.target().and_then(|t| t.dyn_into::<Element>().ok());
            let Some(target) = target else { return };
            let answer = target.closest("[data-answer]").ok().flatten().and_then(|b| b.get_attribute("data-answer"));
            if answer.is_none() && target != own {
                return;
            }
            yes.set(answer.as_deref() == Some("yes"));
            let _ = done.call0(&JsValue::NULL);
        }));
        listeners.push(on(&dialog, "cancel", move |event: Event| {
            event.prevent_default();
            let _ = resolve.call0(&JsValue::NULL);
        }));
    });
    let _ = wasm_bindgen_futures::JsFuture::from(answered).await;
    dialog.close();
    dialog.remove();
    yes.get()
}
