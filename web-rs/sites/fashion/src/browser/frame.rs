//! The menu (`shared.tsx`): focus into it and back, the page behind inert, Escape, no scrolling behind; and the stitch
//! drawn across when one page of the house leads to another.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use brand::{document, later, on, one, set_attr, window, within};

use super::{attr, child, create, focus, set_style};

pub fn start() {
    stitch();
    let (Some(toggle), Some(menu)) = (one(".fx-toggle"), one("#rmhf-menu")) else { return };
    let open = Rc::new(Cell::new(false));
    let before = Rc::new(RefCell::new(String::new()));
    let set = {
        let (toggle, menu, open) = (toggle.clone(), menu.clone(), open.clone());
        Rc::new(move |to: bool| {
            if open.replace(to) == to {
                return;
            }
            let flag = if to { "true" } else { "false" };
            set_attr(&toggle, "aria-expanded", Some(flag));
            toggle.set_text_content(Some(&attr(&toggle, if to { "data-say-close" } else { "data-say-open" })));
            set_attr(&menu, "data-open", Some(flag));
            set_attr(&menu, "hidden", (!to).then_some(""));
            for behind in brand::all(".rmhf-root main, .rmhf-root footer") {
                set_attr(&behind, "inert", to.then_some(""));
            }
            if let Some(body) = document().body() {
                if to {
                    *before.borrow_mut() = body.style().get_property_value("overflow").unwrap_or_default();
                    set_style(&body, "overflow", "hidden");
                } else {
                    set_style(&body, "overflow", &before.borrow());
                }
            }
            if to {
                if let Some(first) = child(&menu, "a") {
                    focus(&first);
                }
            } else {
                focus(&toggle);
            }
        })
    };
    on(&toggle, "click", {
        let (set, open) = (set.clone(), open.clone());
        move |_| set(!open.get())
    });
    for link in within(&menu, "a") {
        let set = set.clone();
        on(&link, "click", move |_| set(false));
    }
    on(&document(), "keydown", {
        let set = set.clone();
        move |e| {
            let key = js_sys::Reflect::get(&e, &"key".into()).ok().and_then(|k| k.as_string());
            if key.as_deref() == Some("Escape") {
                set(false);
            }
        }
    });
    // A page kept for Back comes back closed.
    on(&window(), "pagehide", move |_| set(false));
}

fn stitch() {
    let location = window().location();
    let (Ok(origin), Ok(path)) = (location.origin(), location.pathname()) else { return };
    let referrer = document().referrer();
    let Some(from) = referrer.strip_prefix(&origin) else { return };
    let from = from.split(['?', '#']).next().unwrap_or_default();
    if from == path || !(from == "/rmh-fashion" || from.starts_with("/rmh-fashion/")) {
        return;
    }
    let (Some(main), Some(run)) = (one(".rmhf-root main"), create("div", "fx-run")) else { return };
    let _ = run.set_attribute("aria-hidden", "true");
    if main.before_with_node_1(&run).is_err() {
        return;
    }
    let element = run.clone();
    on(&run, "animationend", move |e| {
        if e.target().is_some_and(|t| js_sys::Object::is(&t, &element)) {
            element.remove();
        }
    });
    later(900, move || run.remove());
}
