//! Swipe to reply (`components/ui/swipe-row.tsx`): a finger draws a message along the line towards its end and lets
//! go. Touch only, and not under Still; the message's menu has the same "Reply".

use std::cell::Cell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use web_sys::{Event, PointerEvent};

use super::{Held, compose, set_attr, target, text_of};
use crate::browser::dom::{self, on, set_style};
use crate::browser::motion::motion_still;
use crate::icons::{Icon, markup};

/// Travel at which letting go replies, past which the message resists, and below which a touch is a tap.
const COMMIT: f64 = 72.0;
const MOST: f64 = 112.0;
const SLOP: f64 = 8.0;

pub fn down(talk: &Held, event: &Event) {
    let Some(pointer) = event.dyn_ref::<PointerEvent>() else { return };
    if pointer.pointer_type() == "mouse" || motion_still() {
        return;
    }
    let Some(at) = target(event) else { return };
    let Ok(Some(row)) = at.closest(".talk-msg[data-id]") else { return };
    let text = text_of(&row);
    // A voice note has its own slider, and a retracted message has nothing to quote.
    if row.has_attribute("data-gone") || row.has_attribute("data-voice") || text.trim().is_empty() {
        return;
    }
    let Some(slip) = row.query_selector(".talk-slip").ok().flatten() else { return };
    // Towards the end of the line: rightwards, or leftwards in a language written from the right.
    let way = if dom::body().is_some_and(|b| b.closest("[dir=rtl]").ok().flatten().is_some()) { -1.0 } else { 1.0 };
    let (start_x, start_y) = (f64::from(pointer.client_x()), f64::from(pointer.client_y()));
    let id = pointer.pointer_id();
    let travel = Rc::new(Cell::new(None::<f64>));
    let (held, moved, far) = (row.clone(), slip.clone(), travel.clone());
    let drag = on(&row, "pointermove", move |event| {
        let Some(pointer) = event.dyn_ref::<PointerEvent>().filter(|p| p.pointer_id() == id) else { return };
        let along = (f64::from(pointer.client_x()) - start_x) * way;
        if far.get().is_none() {
            if along < SLOP || along < (f64::from(pointer.client_y()) - start_y).abs() {
                return;
            }
            let _ = held.set_pointer_capture(id);
            if held.query_selector(".talk-swipe").ok().flatten().is_none()
                && let Some(mark) = dom::build(
                    &["<span class=\"talk-swipe\" aria-hidden=\"true\">", &markup(Icon::Reply, "size-5"), "</span>"]
                        .concat(),
                )
            {
                let _ = held.append_child(&mark);
            }
            set_attr(&held, "data-swiping", Some(""));
        }
        let along = along.max(0.0);
        let shown = if along <= MOST { along } else { MOST + (along - MOST) * 0.25 };
        far.set(Some(shown));
        set_style(&moved, "translate", Some(&[dom::px(shown * way), "0".into()].join(" ")));
        set_attr(&held, "data-armed", (shown >= COMMIT).then_some(""));
    });
    let finish = |replies: bool| {
        let (talk, row, slip, travel, text) = (talk.clone(), row.clone(), slip.clone(), travel.clone(), text.clone());
        move |event: Event| {
            if event.dyn_ref::<PointerEvent>().is_none_or(|p| p.pointer_id() != id) {
                return;
            }
            set_style(&slip, "translate", None);
            set_attr(&row, "data-swiping", None);
            set_attr(&row, "data-armed", None);
            if replies && travel.take().is_some_and(|far| far >= COMMIT) {
                compose::quote(&talk, &text);
            }
        }
    };
    let up = on(&row, "pointerup", finish(true));
    let lost = on(&row, "pointercancel", finish(false));
    // Kept until the next finger lands.
    talk.state.borrow_mut().swipe = vec![drag, up, lost];
}
