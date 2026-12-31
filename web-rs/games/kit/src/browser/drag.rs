//! A thing dragged by a finger or a mouse. `data-drag` holds a message in which `"$drag"` stands: it is sent as the
//! press goes down, for each move and as it is let go, with `{"phase": "down" | "move" | "up", "at": [...]}` in that
//! place: the pointer's x and y, the time in ms, the element's left, top, right and bottom, the window's width and
//! height. A press on a control or a drawing inside is the control's own, unless the element says `data-drag-all`: then
//! only a control inside it keeps its press, and the element may itself be one. Also said: `over`, the `data-drop` of
//! what is under the pointer, and whether it is a `touch`, with `ctrl` (or Meta) or `shift` held.
//! With `data-drag-other` the mouse's other button drags too, and `button` is 2 in what it sends (else 0).

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use web_sys::{Element, Event, Node, PointerEvent};

use super::dom::{document, now, on, window};

/// Hears drags under `root`. `send` is given the element's message.
pub fn listen(root: &Element, send: impl Fn(String) + 'static) {
    let held: Rc<RefCell<Option<(Element, i32)>>> = Rc::default();
    let send = Rc::new(send);
    let told = {
        let send = send.clone();
        move |element: &Element, finger: &PointerEvent, phase: &str| {
            let Some(template) = element.get_attribute("data-drag") else { return };
            let at = element.get_bounding_client_rect();
            let side = |value: Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue>| {
                value.ok().and_then(|v| v.as_f64()).unwrap_or(0.0)
            };
            let numbers = vec![
                f64::from(finger.client_x()),
                f64::from(finger.client_y()),
                now(),
                at.left(),
                at.top(),
                at.right(),
                at.bottom(),
                side(window().inner_width()),
                side(window().inner_height()),
            ];
            // By `json`, which writes numbers with script's own: `{}` of an `f64` is 20 KB.
            let Some(numbers) = crate::json::write(&numbers) else { return };
            let under = document().element_from_point(finger.client_x() as f32, finger.client_y() as f32);
            let over = under.and_then(|el| el.closest("[data-drop]").ok()??.get_attribute("data-drop"));
            let over = over.and_then(|over| crate::json::write(&over)).unwrap_or_else(|| "null".into());
            let flag = |yes: bool| if yes { "true" } else { "false" };
            let drag = [
                "{\"phase\":\"",
                phase,
                "\",\"at\":",
                &numbers,
                ",\"over\":",
                &over,
                ",\"touch\":",
                flag(finger.pointer_type() == "touch"),
                ",\"ctrl\":",
                flag(finger.ctrl_key() || finger.meta_key()),
                ",\"shift\":",
                flag(finger.shift_key()),
                ",\"button\":",
                // Held, not `button`: a move has none of its own.
                if finger.buttons() & 2 != 0 || finger.button() == 2 { "2" } else { "0" },
                "}",
            ]
            .concat();
            send(template.replace("\"$drag\"", &drag));
        }
    };
    let told = Rc::new(told);
    let (holding, tell) = (held.clone(), told.clone());
    on(root, "pointerdown", move |event: Event| {
        let finger: &PointerEvent = event.unchecked_ref();
        let Some(from) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Ok(Some(element)) = from.closest("[data-drag]") else { return };
        let all = element.has_attribute("data-drag-all");
        let what = if all { "button,input,select,textarea,a,form" } else { "button,input,select,textarea,a,form,svg" };
        let own = from.closest(what).ok().flatten().filter(|control| {
            let inside: &Node = control;
            !all || element.contains(Some(inside)) && !element.is_same_node(Some(inside))
        });
        let other = finger.button() == 2 && element.has_attribute("data-drag-other");
        if !finger.is_primary() || finger.button() != 0 && !other || own.is_some() {
            return;
        }
        let _ = element.set_pointer_capture(finger.pointer_id());
        holding.replace(Some((element.clone(), finger.pointer_id())));
        tell(&element, finger, "down");
    });
    for (kind, phase) in [("pointermove", "move"), ("pointerup", "up"), ("pointercancel", "up")] {
        let (held, told) = (held.clone(), told.clone());
        on(&window(), kind, move |event: Event| {
            let finger: &PointerEvent = event.unchecked_ref();
            let element = held.borrow().as_ref().filter(|(_, id)| *id == finger.pointer_id()).map(|(el, _)| el.clone());
            let Some(element) = element else { return };
            if phase == "up" {
                held.replace(None);
            }
            told(&element, finger, phase);
        });
    }
}
