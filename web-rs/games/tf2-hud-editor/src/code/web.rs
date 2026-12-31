//! The text field itself: what is put in it, what is selected, and the keys it has of its own.

use std::cell::{Cell, RefCell};

use kit::Live;
use kit::browser::{document, on, window};
use serde::Deserialize;
use tf2_ui::page::Say;

use crate::io::put as put_bytes;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{Element, HtmlElement, HtmlTextAreaElement, KeyboardEvent};

#[derive(Default, Deserialize)]
struct Text {
    path: String,
    text: String,
}

thread_local! {
    /// What the field of a file is to hold.
    static TEXT: RefCell<Text> = RefCell::default();
    static BEGUN: Cell<bool> = const { Cell::new(false) };
    /// Where the page was last told that the keyboard is.
    static TOLD: Cell<At> = const { Cell::new(At { from: 0, to: 0 }) };
    /// Escape was the last key: Tab then leaves the field, as it does everywhere.
    static LEAVES: Cell<bool> = const { Cell::new(false) };
}

/// What is selected, in the browser's units.
#[derive(Clone, Copy, Default, PartialEq, serde::Serialize)]
struct At {
    from: u32,
    to: u32,
}

impl At {
    fn of(field: &HtmlTextAreaElement) -> Self {
        let place = |at: Result<Option<u32>, _>| at.ok().flatten().unwrap_or(0);
        Self { from: place(field.selection_start()), to: place(field.selection_end()) }
    }
}

fn tell(say: &Say, name: &str, data: &impl serde::Serialize) {
    if let Some(data) = kit::json::write(data) {
        say(Live::Event(["code:", name].concat(), data));
    }
}

/// When the page shows what the message changed.
fn soon(then: impl FnOnce() + 'static) {
    let then = Closure::once_into_js(then);
    let _ = window().request_animation_frame(then.unchecked_ref());
}

fn field() -> Option<(HtmlElement, HtmlTextAreaElement)> {
    let around: HtmlElement = document().query_selector("[data-code]").ok()??.dyn_into().ok()?;
    let field = around.query_selector("[data-code-field]").ok()??.dyn_into().ok()?;
    Some((around, field))
}

/// The field that has the keyboard, or that a key was pressed in.
fn own(target: Option<Element>) -> Option<HtmlTextAreaElement> {
    target.filter(|el| el.has_attribute("data-code-field"))?.dyn_into().ok()
}

fn fill(say: &Say) {
    let Some((around, field)) = field() else { return };
    TEXT.with_borrow(|has| {
        if around.get_attribute("data-code").as_deref() == Some(&has.path) && field.value() != has.text {
            // Undo of the browser's own ends here: the editor's history goes on.
            let at = field.selection_start().ok().flatten().unwrap_or(0);
            let top = around.scroll_top();
            field.set_value(&has.text);
            let _ = field.set_selection_range(at, at);
            around.set_scroll_top(top);
        }
    });
    seen(say, &around);
}

fn seen(say: &Say, around: &Element) {
    tell(say, "seen", &(f64::from(around.scroll_top()), f64::from(around.client_height())));
}

/// Types for the reader, so that the browser can undo it.
fn put(field: &HtmlTextAreaElement, from: u32, to: u32, text: &str) {
    let _ = field.focus();
    let _ = field.set_selection_range(from, to);
    let page: &web_sys::HtmlDocument = &document().unchecked_into();
    if !page.exec_command_with_show_ui_and_value("insertText", false, text).unwrap_or(false) {
        let _ = field.set_range_text(text);
        if let Ok(event) = web_sys::InputEvent::new("input") {
            let _ = field.dispatch_event(&event);
        }
    }
}

fn begin(say: &Say) {
    if BEGUN.replace(true) {
        return;
    }
    let say_seen = say.clone();
    let scrolled = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
        let around = event.target().and_then(|el| el.dyn_into::<Element>().ok());
        if let Some(around) = around.filter(|el| el.has_attribute("data-code")) {
            seen(&say_seen, &around);
        }
    });
    let _ =
        document().add_event_listener_with_callback_and_bool("scroll", scrolled.into_js_value().unchecked_ref(), true);
    let say_size = say.clone();
    on(&window(), "resize", move |_| {
        if let Some((around, _)) = field() {
            seen(&say_size, &around);
        }
    });
    let say_typed = say.clone();
    on(&document(), "input", move |event| {
        let target = event.target().and_then(|el| el.dyn_into::<Element>().ok());
        if let Some(field) = own(target) {
            put_bytes(super::TYPED, field.value().into_bytes());
            let at = At::of(&field);
            // The browser says it as well, a moment later.
            TOLD.set(at);
            tell(&say_typed, "typed", &at);
        }
    });
    let say_at = say.clone();
    on(&document(), "selectionchange", move |_| {
        let Some(field) = own(document().active_element()) else { return };
        let at = At::of(&field);
        if TOLD.replace(at) != at {
            tell(&say_at, "at", &at);
        }
    });
    let say = say.clone();
    let key = Closure::<dyn FnMut(KeyboardEvent)>::new(move |event: KeyboardEvent| pressed(&say, &event));
    let _ = document().add_event_listener_with_callback_and_bool("keydown", key.into_js_value().unchecked_ref(), true);
}

fn pressed(say: &Say, event: &KeyboardEvent) {
    let target = event.target().and_then(|el| el.dyn_into::<Element>().ok());
    let key = event.key();
    let command = event.ctrl_key() || event.meta_key();
    let stop = || {
        event.prevent_default();
        event.stop_immediate_propagation();
    };
    let within = target.as_ref().is_some_and(|el| el.closest("[data-code], [data-escape]").ok().flatten().is_some());
    if command && !event.shift_key() && key.eq_ignore_ascii_case("f") && within && field().is_some() {
        stop();
        return tell(say, "find", &());
    }
    let Some(field) = own(target) else { return };
    if event.is_composing() {
        return;
    }
    if command && key == " " {
        stop();
        return tell(say, "offer", &());
    }
    let offers = field.closest("[data-offers]").ok().flatten().is_some();
    if offers && !command && matches!(key.as_str(), "ArrowDown" | "ArrowUp" | "Enter" | "Tab" | "Escape") {
        stop();
        return tell(say, "key", &key);
    }
    let leaves = LEAVES.replace(key == "Escape");
    if command || event.alt_key() {
        return;
    }
    let from = field.selection_start().ok().flatten().unwrap_or(0);
    let to = field.selection_end().ok().flatten().unwrap_or(0);
    match key.as_str() {
        "Tab" if !leaves && !event.shift_key() => {
            stop();
            put(&field, from, to, "\t");
        }
        // The next line begins where this one does, and one further in after a brace.
        "Enter" => {
            let units: Vec<u16> = field.value().encode_utf16().take(from as usize).collect();
            let start = units.iter().rposition(|unit| *unit == u16::from(b'\n')).map_or(0, |at| at + 1);
            let line = String::from_utf16_lossy(&units[start..]);
            let mut text: String = "\n".into();
            text.extend(line.chars().take_while(|c| matches!(c, ' ' | '\t')));
            if line.trim_end().ends_with('{') {
                text.push('\t');
            }
            stop();
            put(&field, from, to, &text);
        }
        _ => {}
    }
}

/// The commands of the code pane. Whether it was one.
pub fn command(name: &str, data: &str, say: &Say) -> bool {
    match name {
        "code" => {
            begin(say);
            // Another text, and the place in it is told again.
            TOLD.set(At { from: u32::MAX, to: u32::MAX });
            if let Some(text) = kit::json::read(data) {
                TEXT.set(text);
            }
            let say = say.clone();
            soon(move || fill(&say));
        }
        "code-select" => {
            let Some((from, to, top, take)) = kit::json::read::<(u32, u32, f64, bool)>(data) else { return true };
            let say = say.clone();
            // After the field has its text.
            soon(move || {
                soon(move || {
                    let Some((around, field)) = field() else { return };
                    let _ = field.set_selection_range(from, to);
                    let high = around.client_height();
                    let at = top as i32;
                    if at < around.scroll_top() || at > around.scroll_top() + high - 40 {
                        around.set_scroll_top((at - high / 2).max(0));
                    }
                    if take {
                        let options = web_sys::FocusOptions::new();
                        options.set_prevent_scroll(true);
                        let _ = field.focus_with_options(&options);
                    }
                    seen(&say, &around);
                });
            });
        }
        "code-put" => {
            let Some((from, to, text)) = kit::json::read::<(u32, u32, String)>(data) else { return true };
            soon(move || {
                if let Some((_, field)) = field() {
                    put(&field, from, to, &text);
                }
            });
        }
        _ => return false,
    }
    true
}
