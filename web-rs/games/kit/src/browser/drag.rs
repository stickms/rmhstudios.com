//! A thing dragged by a finger or a mouse. `data-drag` holds a message in which `"$drag"` stands: it is sent as the
//! press goes down, for each move and as it is let go, with `{"phase": "down" | "move" | "up", "at": [...]}` in that
//! place: the pointer's x and y, the time in ms, the element's left, top, right and bottom, the window's width and
//! height. A press on a control or a drawing inside is the control's own, unless the element says `data-drag-all`: then
//! only a control inside it keeps its press, and the element may itself be one. Only the main button drags.

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use web_sys::{Element, Event, Node, PointerEvent};

use super::dom::{now, on, window};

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
            let drag = ["{\"phase\":\"", phase, "\",\"at\":", &numbers, "}"].concat();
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
        if !finger.is_primary() || finger.button() != 0 || own.is_some() {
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
