//! The house spot on the front page (`useBeam.ts`): the pointer or a finger moves the beam, scrolling walks it down a
//! figure when neither does, and focus parks it at the middle.

use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::Rc;

use brand::{on, one, passive, window, within};
use wasm_bindgen::JsCast;
use web_sys::{Element, PointerEvent};

use super::{coalesced, now, set_style, viewport};

fn set(element: &Element, x: f64, y: f64) {
    set_style(element, "--sx", &format!("{x:.1}%"));
    set_style(element, "--sy", &format!("{y:.1}%"));
}

pub fn start() {
    let Some(root) = one(".ix") else { return };
    let figures = within(&root, "[data-spot]");
    if figures.is_empty() || brand::still() {
        return;
    }
    let figures = Rc::new(figures);
    let pointer_at = Rc::new(Cell::new(f64::NEG_INFINITY));
    // What the next frame does: the latest asked wins.
    let pending: Rc<RefCell<Option<(bool, f64, f64)>>> = Rc::default();
    let draw = coalesced({
        let (figures, pending) = (figures.clone(), pending.clone());
        move || {
            let Some((pointer, cx, cy)) = pending.borrow_mut().take() else { return };
            let vh = viewport().1;
            for el in figures.iter() {
                let r = el.get_bounding_client_rect();
                if r.bottom() < 0.0 || r.top() > vh {
                    continue;
                }
                if pointer {
                    let x = (((cx - r.left()) / r.width()) * 100.0).clamp(-20.0, 120.0);
                    let y = (((cy - r.top()) / r.height()) * 100.0).clamp(-20.0, 120.0);
                    set(el, x, y);
                } else {
                    let p = ((vh - r.top()) / (vh + r.height())).clamp(0.0, 1.0);
                    set(el, 42.0 + 16.0 * (p * PI * 2.0).sin(), 28.0 + 56.0 * p);
                }
            }
        }
    });
    passive(&root, "pointermove", {
        let (pointer_at, pending, draw) = (pointer_at.clone(), pending.clone(), draw.clone());
        move |e| {
            let Some(e) = e.dyn_ref::<PointerEvent>() else { return };
            pointer_at.set(now());
            *pending.borrow_mut() = Some((true, f64::from(e.client_x()), f64::from(e.client_y())));
            draw();
        }
    });
    on(&root, "focusin", |e| {
        let target = e.target().and_then(|t| t.dyn_into::<Element>().ok());
        if let Some(el) = target.and_then(|t| t.closest("[data-spot]").ok().flatten()) {
            set(&el, 50.0, 46.0);
        }
    });
    passive(&window(), "scroll", move |_| {
        if now() - pointer_at.get() < 1800.0 {
            return;
        }
        *pending.borrow_mut() = Some((false, 0.0, 0.0));
        draw();
    });
}
