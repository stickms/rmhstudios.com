//! What the screens hear from the page that the kit has no name for: a finger on a surface, the keys a surface takes
//! for itself, a wheel, a scroll, a dropped file, the width of the window.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    AddEventListenerOptions, Document, DragEvent, Element, Event, EventTarget, HtmlElement, HtmlInputElement,
    KeyboardEvent, MouseEvent, PointerEvent, WheelEvent,
};

use super::{Msg, Pad, Phase, takes};
use crate::engine::keybinds::event_to_key_string;

fn document() -> Option<Document> {
    web_sys::window()?.document()
}

fn found(selector: &str) -> Option<Element> {
    document()?.query_selector(selector).ok()?
}

pub fn click(selector: &str) {
    if let Some(element) = found(selector) {
        element.unchecked_into::<HtmlElement>().click();
    }
}

fn hear(target: &EventTarget, kind: &str, capture: bool, heard: impl FnMut(Event) + 'static) {
    let heard = Closure::<dyn FnMut(Event)>::new(heard).into_js_value();
    let options = AddEventListenerOptions::new();
    options.set_passive(false);
    options.set_capture(capture);
    let _ = target.add_event_listener_with_callback_and_add_event_listener_options(kind, heard.unchecked_ref(), &options);
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into().ok()
}

fn closest(event: &Event, selector: &str) -> Option<Element> {
    target(event)?.closest(selector).ok()?
}

/// Where the pointer is on a surface. A divider measures the box it divides.
fn at(element: &Element, name: &str, phase: Phase, event: &MouseEvent) -> Pad {
    let of = if name.starts_with("split") { element.parent_element() } else { None };
    let rect = of.as_ref().unwrap_or(element).get_bounding_client_rect();
    Pad {
        pad: name.to_owned(),
        phase,
        x: f64::from(event.client_x()) - rect.left(),
        y: f64::from(event.client_y()) - rect.top(),
        w: rect.width(),
        h: rect.height(),
        shift: event.shift_key(),
    }
}

/// The surface of a name, as it stands now. A name holds no quote.
fn surface(name: &str) -> Option<Element> {
    found(&["[data-pad=\"", &name.replace(['"', '\\'], ""), "\"]"].concat())
}

pub fn install(send: Rc<dyn Fn(Msg)>) {
    let Some(window) = web_sys::window() else { return };
    let Some(document) = window.document() else { return };
    if let Ok(origin) = window.location().origin() {
        send(Msg::Origin(origin));
    }
    width(&window, send.clone());
    pointers(&document, &window, &send);
    keys(&window, send.clone());
    others(&document, send);
}

/// `useIsMobile`: narrower than 768px.
fn width(window: &web_sys::Window, send: Rc<dyn Fn(Msg)>) {
    let narrow = {
        let window = window.clone();
        move || window.inner_width().ok().and_then(|w| w.as_f64()).is_some_and(|w| w < 768.0)
    };
    let was = Cell::new(narrow());
    send(Msg::Mobile(was.get()));

    hear(window, "resize", false, move |_| {
        let now = narrow();
        if now != was.replace(now) {
            send(Msg::Mobile(now));
        }
    });
}

fn pointers(document: &Document, window: &web_sys::Window, send: &Rc<dyn Fn(Msg)>) {
    // The surface held, and by which pointer.
    let held: Rc<RefCell<Option<(String, i32)>>> = Rc::default();
    let (to, holds) = (send.clone(), held.clone());
    hear(document, "pointerdown", false, move |event| {
        let finger: &PointerEvent = event.unchecked_ref();
        if !finger.is_primary() || finger.button() != 0 || holds.borrow().is_some() {
            return;
        }
        let Some(element) = closest(&event, "[data-pad]") else { return };
        let Some(name) = element.get_attribute("data-pad") else { return };
        let turns = ["fader", "knob", "split"].iter().any(|kind| name.starts_with(kind));
        if turns || name == "grid" {
            event.prevent_default();
            let _ = element.clone().unchecked_into::<HtmlElement>().focus();
            let _ = element.set_pointer_capture(finger.pointer_id());
        }
        holds.replace(Some((name.clone(), finger.pointer_id())));
        to(Msg::Pad(at(&element, &name, Phase::Down, finger)));
    });
    for (kind, phase) in [("pointermove", Phase::Move), ("pointerup", Phase::Up), ("pointercancel", Phase::Cancel)] {
        let (to, holds) = (send.clone(), held.clone());
        hear(window, kind, false, move |event| {
            let finger: &PointerEvent = event.unchecked_ref();
            let Some((name, id)) = holds.borrow().clone() else { return };
            if id != finger.pointer_id() {
                return;
            }
            if phase != Phase::Move {
                holds.replace(None);
            } else if name.starts_with("lane") || name == "ruler" {
                // Nothing there follows the finger.
                return;
            }
            if let Some(element) = surface(&name) {
                to(Msg::Pad(at(&element, &name, phase, finger)));
            }
        });
    }
    let to = send.clone();
    hear(document, "dblclick", false, move |event| {
        let Some(element) = closest(&event, "[data-pad]") else { return };
        let Some(name) = element.get_attribute("data-pad") else { return };
        to(Msg::Pad(at(&element, &name, Phase::Double, event.unchecked_ref())));
    });
}

/// Moves the keyboard along the items of a menu or a tab strip.
fn roves(event: &KeyboardEvent) -> bool {
    let key = event.key();
    let (list, items, back, on) = if closest(event, "[role=menu]").is_some() {
        ("[role=menu]", "[role=menuitem]:not([disabled])", "ArrowUp", "ArrowDown")
    } else if closest(event, "[role=tablist]").is_some() {
        ("[role=tablist]", "[role=tab]", "ArrowLeft", "ArrowRight")
    } else {
        return false;
    };
    if key != back && key != on && key != "Home" && key != "End" {
        return false;
    }
    let Some(all) = closest(event, list).and_then(|list| list.query_selector_all(items).ok()) else { return false };
    let count = all.length();
    if count == 0 {
        return false;
    }
    let active = document().and_then(|d| d.active_element());
    let here = (0..count).find(|i| all.item(*i).is_some_and(|n| active.as_ref().is_some_and(|a| a.is_same_node(Some(&n)))));
    let to = match (key.as_str(), here) {
        ("Home", _) => 0,
        ("End", _) => count - 1,
        (_, None) => 0,
        (k, Some(i)) if k == on => (i + 1) % count,
        (_, Some(i)) => (i + count - 1) % count,
    };
    if let Some(item) = all.item(to).and_then(|n| n.dyn_into::<HtmlElement>().ok()) {
        let _ = item.focus();
        if list == "[role=tablist]" {
            item.click();
        }
    }
    true
}

/// In the capture phase: before the shortcuts hear it.
fn keys(window: &web_sys::Window, send: Rc<dyn Fn(Msg)>) {
    hear(window, "keydown", true, move |event| {
        let key: &KeyboardEvent = event.unchecked_ref();
        let name = key.key();
        let ours = |event: &Event| {
            event.prevent_default();
            event.stop_immediate_propagation();
        };
        if found("[data-rebinding]").is_some() {
            ours(&event);
            if !matches!(name.as_str(), "Control" | "Meta" | "Alt" | "Shift") {
                let bound = event_to_key_string(&name, key.ctrl_key() || key.meta_key(), key.alt_key(), key.shift_key());
                send(Msg::Rebound(bound));
            }
            return;
        }
        if key.ctrl_key() || key.meta_key() {
            return;
        }
        if roves(key) {
            ours(&event);
            return;
        }
        if name == "Enter"
            && let Some(selector) = target(&event).and_then(|t| t.get_attribute("data-enter"))
        {
            ours(&event);
            click(&selector);
            return;
        }
        // The surface itself has the keyboard, not a button on it.
        let Some(pad) = target(&event).and_then(|t| t.get_attribute("data-pad")) else { return };
        let cursor = found("[data-note][style*=\"dashed\"]").is_some();
        if takes(&pad, &name, key.alt_key(), cursor) {
            ours(&event);
            send(Msg::PadKey { pad, key: name, alt: key.alt_key(), shift: key.shift_key() });
        }
    });
}

fn others(document: &Document, send: Rc<dyn Fn(Msg)>) {
    // A clip pressed by keyboard: a pointer's press is the lane's.
    let to = send.clone();
    hear(document, "click", false, move |event| {
        if event.unchecked_ref::<MouseEvent>().detail() == 0
            && let Some(clip) = closest(&event, "[data-clip]").and_then(|c| c.get_attribute("data-clip"))
        {
            to(Msg::ClipOpen(clip));
        }
    });
    let to = send.clone();
    hear(document, "wheel", false, move |event| {
        let wheel: &WheelEvent = event.unchecked_ref();
        if (wheel.ctrl_key() || wheel.meta_key()) && closest(&event, "[data-wheel]").is_some() {
            event.prevent_default();
            to(Msg::Wheel(wheel.delta_y()));
        }
    });
    let to = send.clone();
    hear(document, "scroll", true, move |event| {
        if let Some(scrolled) = target(&event).filter(|t| t.has_attribute("data-scroll")) {
            to(Msg::Scroll(f64::from(scrolled.scroll_left()), f64::from(scrolled.scroll_top())));
        }
    });
    hear(document, "focusin", false, |event| {
        if let Some(field) = closest(&event, "input[data-select]") {
            field.unchecked_into::<HtmlInputElement>().select();
        }
    });
    hear(document, "dragstart", false, |event| {
        let drag: &DragEvent = event.unchecked_ref();
        if let Some(sample) = closest(&event, "[data-sample]").and_then(|s| s.get_attribute("data-sample"))
            && let Some(data) = drag.data_transfer()
        {
            let _ = data.set_data("application/x-studio-sample", &sample);
            data.set_effect_allowed("copy");
        }
    });
    let over = Rc::new(Cell::new(false));
    let (to, is) = (send.clone(), over.clone());
    hear(document, "dragover", false, move |event| {
        if closest(&event, "[data-drop]").is_some() {
            event.prevent_default();
            if !is.replace(true) {
                to(Msg::DragOver(true));
            }
        }
    });
    let (to, is) = (send.clone(), over.clone());
    hear(document, "dragleave", false, move |event| {
        let related = js_sys::Reflect::get(&event, &JsValue::from_str("relatedTarget")).ok();
        let inside = related.and_then(|r| r.dyn_into::<Element>().ok()).and_then(|r| r.closest("[data-drop]").ok()?);
        if inside.is_none() && is.replace(false) {
            to(Msg::DragOver(false));
        }
    });
    hear(document, "drop", false, move |event| {
        let Some(zone) = closest(&event, "[data-drop]") else { return };
        event.prevent_default();
        over.set(false);
        let files = event.unchecked_ref::<DragEvent>().data_transfer().and_then(|d| d.files());
        let input = zone.get_attribute("data-drop").and_then(|selector| found(&selector));
        match (files.filter(|f| f.length() > 0), input) {
            (Some(files), Some(input)) => {
                input.unchecked_into::<HtmlInputElement>().set_files(Some(&files));
                send(Msg::Uploaded);
            }
            _ => send(Msg::DragOver(false)),
        }
    });
}
