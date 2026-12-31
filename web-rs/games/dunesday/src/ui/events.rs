//! What a window system hears that the kit does not say, by the desktop's own browser code:
//! `data-context` for the other button or a long press (the message, with `"$at"` where `[x,y]` goes), `data-twice`,
//! `data-out`, and `data-listen="enter ctrl+s"` with `data-keydown`, which hears those keys on an element, fields
//! included (the message, with `"$key"` where the key's name goes). Also what was held as a pointer went down, and what
//! is under it, for a drag.

use std::cell::Cell;

/// The view's element by whose `data-do` a message heard here is sent.
pub(crate) const SAY: &str = "ds-say";

thread_local! {
    /// `(touch, ctrl or meta, shift)` of the last pointer event.
    static FLAGS: Cell<(bool, bool, bool)> = const { Cell::new((false, false, false)) };
}

pub(crate) fn flags() -> (bool, bool, bool) {
    FLAGS.get()
}

/// The `data-drop` of what is under a point of the window.
pub(crate) fn drop_under(x: f64, y: f64) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let under = kit::browser::document().element_from_point(x as f32, y as f32)?;
        under.closest("[data-drop]").ok()??.get_attribute("data-drop")
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (x, y);
        None
    }
}

/// Sends a message written as the view writes one, at once: by pressing the view's own [`SAY`], so that the kit takes
/// it as any press. (A job's `send` waits for the next turn, and a key typed meanwhile would overtake it.)
#[cfg(target_arch = "wasm32")]
pub(crate) fn say(message: String) {
    use kit::browser::web_sys::HtmlElement;
    use wasm_bindgen::JsCast;

    let Some(by) = kit::browser::document().get_element_by_id(SAY) else { return };
    let _ = by.set_attribute("data-do", &message);
    by.unchecked_into::<HtmlElement>().click();
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn listen() {
    use kit::browser::web_sys::{Element, Event, KeyboardEvent, MouseEvent, PointerEvent};
    use kit::browser::{document, window};
    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::{Closure, JsValue};

    let Some(root) = document().get_element_by_id("play") else { return };

    // On the way down, so as to come before what acts on the event.
    let on = |kind: &str, heard: Box<dyn FnMut(Event)>| {
        let heard = Closure::<dyn FnMut(Event)>::wrap(heard).into_js_value();
        let _ = window().add_event_listener_with_callback_and_bool(kind, heard.unchecked_ref(), true);
    };
    fn element(event: &Event) -> Option<Element> {
        event.target()?.dyn_into().ok()
    }
    fn field(el: &Element) -> bool {
        matches!(el.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT")
    }

    for kind in ["pointerdown", "pointermove", "pointerup"] {
        on(
            kind,
            Box::new(|event| {
                let finger: &PointerEvent = event.unchecked_ref();
                let ctrl = finger.ctrl_key() || finger.meta_key();
                FLAGS.set((finger.pointer_type() == "touch", ctrl, finger.shift_key()));
            }),
        );
    }

    on(
        "contextmenu",
        Box::new(move |event| {
            let mouse: &MouseEvent = event.unchecked_ref();
            let Some(from) = element(&event) else { return };
            let Ok(Some(asked)) = from.closest("[data-context]") else { return };
            // A field keeps the browser's own menu, unless it is the one that asks.
            if field(&from) && from != asked {
                return;
            }
            let Some(template) = asked.get_attribute("data-context") else { return };
            event.prevent_default();
            let at = [f64::from(mouse.client_x()), f64::from(mouse.client_y())];
            if let Some(at) = kit::json::write(&at[..]) {
                say(template.replace("\"$at\"", &at));
            }
        }),
    );

    for (kind, attribute) in [("dblclick", "data-twice"), ("pointerout", "data-out")] {
        on(
            kind,
            Box::new(move |event| {
                let selector = ["[", attribute, "]"].concat();
                let found = element(&event).and_then(|el| el.closest(&selector).ok()?);
                let Some(found) = found.filter(|el| !el.has_attribute("disabled")) else { return };
                if let Some(msg) = found.get_attribute(attribute) {
                    say(msg);
                }
            }),
        );
    }

    on(
        "keydown",
        Box::new(move |event| {
            let key: &KeyboardEvent = event.unchecked_ref();
            if event.default_prevented() {
                return;
            }
            let mut name = String::new();
            if key.ctrl_key() || key.meta_key() {
                name.push_str("ctrl+");
            }
            if key.alt_key() {
                name.push_str("alt+");
            }
            if key.shift_key() && key.key().len() > 1 {
                name.push_str("shift+");
            }
            match key.key().as_str() {
                " " => name.push_str("space"),
                other => name.push_str(&other.to_lowercase()),
            }
            let target = element(&event);
            let mut from = target.clone();
            // With the keyboard on nothing, the outermost element that listens hears it.
            if from.as_ref().is_none_or(|el| el.closest("[data-listen]").ok().flatten().is_none()) {
                from = root.query_selector("[data-listen]").ok().flatten();
            }
            // What is typed in a field is the field's: only it hears a plain key, though Escape goes up.
            let typing = target.filter(field);
            let own = name != "escape" && !name.starts_with("ctrl+") && !name.starts_with("alt+");
            while let Some(listener) = from.and_then(|el| el.closest("[data-listen]").ok()?) {
                let at: &JsValue = listener.as_ref();
                if own && typing.as_ref().is_some_and(|typing| AsRef::<JsValue>::as_ref(typing) != at) {
                    return;
                }
                let listens = listener.get_attribute("data-listen").unwrap_or_default();
                // `ctrl+shift+z` where it is asked for; elsewhere it is heard as `ctrl+z`, as before.
                let shifted = (key.shift_key() && key.key().len() == 1)
                    .then(|| name.strip_prefix("ctrl+").map(|rest| ["ctrl+shift+", rest].concat()))
                    .flatten()
                    .filter(|shifted| listens.split(' ').any(|wanted| wanted == shifted));
                let heard = shifted.as_deref().unwrap_or(&name);
                if listens.split(' ').any(|wanted| wanted == heard) {
                    let Some(template) = listener.get_attribute("data-keydown") else { return };
                    let Some(said) = kit::json::write(heard) else { return };
                    event.prevent_default();
                    say(template.replace("\"$key\"", &said));
                    return;
                }
                from = listener.parent_element();
            }
        }),
    );
}
